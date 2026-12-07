"""Round 51 s12 exact-image probe catalog for r25_witness_gen --r51-s12."""
from __future__ import annotations

import csv
import re
import struct
from pathlib import Path


def populate(em, row252_js=None):
    if row252_js is not None:
        path = row252_js.as_posix()
        if not row252_js.is_file() or any(ch.isspace() or ch in ';"' for ch in path):
            raise ValueError('row252 decoder needs a debugger-safe path with no spaces')
        em.lines.extend((f'.scriptload {path}', 'dx @$row252Check()'))
    rows = load_specs()
    for row in rows:
        extra = 'dx @$row252Input()' if row252_js is not None and row['site_elf'] == '0852FEF2' else None
        add_exact(em, row, extra)
    add_row252_status(em)
    return rows


# No import of the CLI module here: it can be either __main__ or an import.
def load_specs():
    p = Path(__file__).with_name('r51-s12-witness-spec.tsv')
    with p.open(encoding='ascii', newline='') as f:
        rows = list(csv.DictReader(f, delimiter='\t'))
    return rows


def add_exact(em, row, extra=None):
    # Lazy import so the CLI also works when called with py -I.
    from r25_witness_gen import G, PE_DELTA, decode, guard_levels, q

    va = int(row['site_elf'], 16)
    stock = bytes.fromhex(row['elf_bytes'])
    ins = decode(em.elf, va)
    if ins is None or bytes(ins.bytes) != stock:
        em.errors.append(f"s12 {va:08X}: expected original {stock.hex()}, got {ins and ins.bytes.hex()}")
        return
    fields = [tuple(f.split('=', 2)) for f in row['fields'].split(';') if f]
    fields = [(name, expr, fmt) for name, fmt, expr in fields]
    note = row['instruction']

    def emit(at, tag, fields, op, role, allow_cut):
        if at in em.used:
            raise ValueError(f's12 probe collides at ELF {at:08X}')
        status, _ = em.classify(at, op.size)
        addr = at + PE_DELTA
        head = f'pkg=s12 site={va:08X} tag={tag}' + (f' at={at:08X}' if va != at else '')
        names = ';'.join(n for n, _, _ in fields)
        if status != 'stock' and not (status == 'patch-start' and allow_cut):
            # Never slide a sample backwards across a deleted instruction.
            em.lines.append(f'.echo R25W_NOT_ARMED {head} reason=staged-site-drift')
            em.manifest.append(['s12', f'{va:08X}', tag, f'{at:08X}', hex(addr), '', role, '1',
                                'inside-patch', '', names, note])
            return
        actual = em.pe.read(addr, op.size if status == 'stock' else max(op.size, 5))
        if not actual:
            em.errors.append(f's12 missing PE sample bytes at ELF {at:08X}')
            return
        bid = em.bp_id()
        em.used[at] = (str(bid), tag)
        bp_addr = G(at)
        body = em.guarded(head, fields)
        if role == 'site' and extra is not None:
            body += f'; {extra}'
        body += f'; bc {bid}'
        if role == 'site' and (cond := row['condition']):
            body = f'.if ({cond}) {{ {body} }}'
            # MASM bitwise and is not a short-circuit memory guard.
            for level in reversed(guard_levels([cond])):
                body = f'.if ({" and ".join(level)}) {{ {body} }}'
        em.lines.append(f'.if ({em.byte_check(bp_addr, actual)}) {{ bp{bid} {bp_addr} "{body}; gc" }}'
                        f' .else {{ .echo R25W_NOT_ARMED {head} reason=bytes }}')
        em.manifest.append(['s12', f'{va:08X}', tag, f'{at:08X}', hex(addr), str(bid), role, '1',
                            status, '', names, note])

    emit(va, row['tag'], fields, ins, 'site', row['allow_cut'] == '1')
    if row['return'] == '1':
        if ins.mnemonic != 'call':
            em.errors.append(f's12 {va:08X}: return probe requires a call')
            return
        ret = va + ins.size
        post = decode(em.elf, ret)
        if post is None:
            em.errors.append(f's12 {ret:08X}: cannot decode call continuation')
            return
        emit(ret, row['tag'] + '_ret', [q('rax', '@rax')], post, 'return', False)


def add_row252_status(em):
    from r25_witness_gen import d, q

    def emit(source, rva, tag, fields):
        head = f'pkg=s12 site={source:08X} tag={tag}'
        names = ';'.join(n for n, _, _ in fields)
        code = em.pe.read(rva, 8) if rva is not None else None
        if not code:
            em.lines.append(f'.echo R25W_NOT_ARMED {head} reason=owner-abi-not-present')
            em.manifest.append(['s12', f'{source:08X}', tag, '', '', '', 'owner-return', '1',
                                'inside-patch', '', names, 'unknown linked owner signature'])
            return
        addr = f'retail+0x{rva:x}'
        bid = em.bp_id()
        em.lines.append(f'.if ({em.byte_check(addr, code)}) {{ bp{bid} {addr} '
                        f'"{em.guarded(head, fields)}; bc {bid}; gc" }}'
                        f' .else {{ .echo R25W_NOT_ARMED {head} reason=bytes }}')
        em.manifest.append(['s12', f'{source:08X}', tag, '', hex(rva), str(bid), 'owner-return',
                            '1', 'patch-start', '', names, 'EAX before thunk restore'])

    placement, status_rva = row252_status_rvas(em.elf, em.pe)
    emit(0x0852FEF2, placement, 'row252_native_status',
         [d('status', '@eax'), q('frame', '@rbp'), q('slot', 'poi(@rbx+0x18)')])
    emit(0x08530BEA, status_rva, 'row252_finish_status', [d('status', '@eax'), q('frame', '@rbp')])


def row252_status_rvas(elf, pe):
    """Resolve exact pre-restore status instructions on the staged image."""
    from r25_witness_gen import PE_DELTA
    from r36_c2_witness import placement_status

    try:
        placement = placement_status(pe)
    except (ValueError, TypeError):
        placement = None
    finish = 0x08530BEA
    cut = pe.read(finish + PE_DELTA, 7)
    status_rva = None
    if cut and cut[:1] == b'\xe9' and cut[5:] == b'\x90\x90':
        thunk = finish + PE_DELTA + 5 + struct.unpack_from('<i', cut, 1)[0]
        code = pe.read(thunk, 0x200)
        # call [rip+IAT]; test status; je commit; cmp status,3;
        # jne reject. Commit must replay the original ready store.
        if code:
            matches = list(re.finditer(rb'\xff\x15.{4}\x85\xc0\x0f\x84(.{4})\x83\xf8\x03\x0f\x85', code, re.S))
            if len(matches) == 1:
                m = matches[0]
                commit = thunk + m.start() + 14 + struct.unpack('<i', m[1])[0]
                replay = pe.read(commit, 0xc0)
                if replay and elf.read(finish, 7)[:2] == b'\xc6\x05':
                    for i in range(len(replay) - 6):
                        if replay[i:i+2] != b'\xc6\x05' or replay[i+6] != 1:
                            continue
                        target = commit + i + 7 + struct.unpack_from('<i', replay, i+2)[0]
                        if target == 0x0E384158 + PE_DELTA:
                            status_rva = thunk + m.start() + 6
                            break
    return placement, status_rva
