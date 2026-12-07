"""Read retained evidence and write only the r56-a3 scheduler census and IDA queue."""
import csv
import hashlib
import json
from collections import Counter

import pefile

from r56_a3_static import ROOT, Elf, Pe, disassembler
from r56_a3_scheduler_probes import witnesses

T = ROOT / 'target'
C = T / 'census'


def load(name):
    with (C / name).open(encoding='utf-8-sig', newline='') as fh:
        return list(csv.DictReader(fh, delimiter='\t'))


def write(path, rows):
    with path.open('w', encoding='utf-8', newline='') as fh:
        w = csv.DictWriter(fh, rows[0].keys(), delimiter='\t', lineterminator='\n')
        w.writeheader()
        w.writerows(rows)


def key(r):
    return tuple(r[k] for k in ('pkg', 'root', 'site_elf', 'function', 'condition'))


def installer_receipts(path, md):
    expected = {
        0x014C9BB4: 'prim_misc_bind_structured_factory', 0x014C9F40: 'prim_misc_bind_view',
        0x002F272C: 'prim_misc_retire', 0x011F7180: 'command_span', 0x0158DA20: 'cmd_recorder_guard',
        0x00022DF0: 'reader_deferred_ranges', 0x0852FE10: 'begin_viewlists', 0x0852FEF2: 'place_transient_slot',
        0x08530BEA: 'finish_viewlists', 0x0852FAC6: 'reset_transient_placement',
        0x08ABF0A2: 'postgroup_p6_row_retire', 0x0449C70B: 'postgroup_map_note',
    }
    image = pefile.PE(str(path), fast_load=True)
    try:
        image.parse_data_directories(directories=[pefile.DIRECTORY_ENTRY['IMAGE_DIRECTORY_ENTRY_IMPORT']])
        imports = {i.address - image.OPTIONAL_HEADER.ImageBase: i.name.decode()
                   for lib in image.DIRECTORY_ENTRY_IMPORT for i in lib.imports if i.name}
        out = []
        for site, owner in expected.items():
            rva = site + 0x10000
            jmp = next(md.disasm(image.get_data(rva, 16), rva, 1))
            assert jmp.mnemonic == 'jmp' and jmp.bytes[0] == 0xE9
            thunk = jmp.operands[0].imm
            call, name = next((i.address, imports[i.address + i.size + i.disp])
                              for i in md.disasm(image.get_data(thunk, 0x200), thunk)
                              if i.mnemonic == 'call' and i.disp and i.address + i.size + i.disp in imports)
            assert name == f'skylinevice_{owner}', (site, name, owner)
            out.append(dict(site_elf=f'{site:08X}', staged_bytes=jmp.bytes.hex(), thunk_rva=f'{thunk:08X}',
                            call_rva=f'{call:08X}', arena_iat_symbol=name))
        return out
    finally:
        image.close()


def main():
    ep = ROOT / '_decomp/ps5-retail/eboot.elf'
    pp = T / 'wk-integ-r21/retail.exe'
    elf, pe, md = Elf(ep), Pe(pp), disassembler()
    installs = installer_receipts(pp, md)
    u7 = {int(r['true_row']): (r['hash'], r['callback'], r['caller'], r['registrar'], 'r52-u7', '')
          for r in load('r52-u7-rows.tsv') if 189 <= int(r['true_row']) <= 222}
    u8 = {int(r['row']): (r['hash'], r['callback_elf'], r['caller_elf'], r['registrar_elf'], 'r52-u8', r['dependency_hash_sites'])
          for r in load('r52-scheduler-rows-u8.tsv')}
    assert all(u7[i][:4] == u8[i][:4] for i in u7.keys() & u8.keys())
    rows = u7 | u8
    assert sorted(rows) == list(range(189, 253)) and len({r[0] for r in rows.values()}) == 64
    gate_summaries = {r['site_elf'] + ':' + r['function'].split('_')[0]: r
                      for r in load('r52-gates-u7.tsv') if r['kind'] == 'row-summary'}
    summary = {int(r['row']): r for r in load('r52-u7-rows-summary.tsv')}
    for i in range(190, 221):
        rows[i] = (*rows[i][:-1], summary[i]['deps'])
    for k, deps in ((189, '64F9373C;2F4335A5'),):
        rows[k] = (*rows[k][:-1], deps)

    def compare(site):
        addr = int(site, 16)
        ins = next(md.disasm(elf.read(addr, 15), addr, count=1))
        orig = bytes(ins.bytes)
        staged = pe.read(addr + 0x10000, len(orig))
        assert staged is not None
        return orig.hex(), staged.hex(), f'{ins.mnemonic} {ins.op_str}'.strip()

    mapped = []
    for i, (h, cb, call, reg, origin, deps) in sorted(rows.items()):
        stock, stage, _ = compare(cb)
        ecall, pcall, op = compare(call)
        assert op in (f'call {int(reg, 16):#x}', f'jmp {int(reg, 16):#x}'), (i, op, reg)
        assert ecall == pcall, (i, call)
        callback_head_status = 'stock'
        if stock != stage:
            # The translated FS load is not replacement of the row callback.
            assert stock == '64488b042500000000' and stage.startswith('e9') and stage.endswith('90909090'), (i, cb)
            callback_head_status = 'guest TLS load detour; compare original continuation at +9'
            assert elf.read(int(cb, 16) + 9, 7) == pe.read(int(cb, 16) + 0x10009, 7)
        mapped.append(dict(row=i, hash=h, callback_elf=cb, registration_call_elf=call, registrar_elf=reg,
                           source=origin, dependency_receipt=deps or 'see source; blank is not proof of no dependencies',
                           elf_head=stock, staged_head=stage, callback_head_status=callback_head_status,
                           callback_receipt=('r53/r54 callback entry; no return' if i == 238 else
                                             'r53 entered mode-2 stage; no row exit' if i == 189 else 'not established'),
                           counted_retire_receipt='not established; match hash and same S, not by ordinal'))

    prior = [r for r in load('r52-gates-u8.tsv') if r['fix_status'] == 'witness']
    assert len(prior) == len({key(r) for r in prior}) == 95
    result = []
    takes = {
        '014C97A0': 'Cold1 g14 call/return records first args; qualify 014C9BB9 factory_return=014D97A5, then actual native aux publication and first bind.',
        '014C98E0': 'Cold1 g14 call/return; qualify 014C9BB9 factory_return=014D98E5, then record +8/+10, first bind and last lease.',
        '014C9F40': 'Cold1 s11 admission+return records args and result, not an owner claim by itself; discriminate exact matched key and prim_misc branch.',
        '014CA090': 'Stock child factory now shares inspected prim_misc and row-189 ring correction only for its claimed shapes; need this caller R8D, source, tag and backing generation.',
        '014CA2C8': 'Preserved stock fallback. Use owner admission/refusal on matching LUT caller before interpreting this as selected legacy path.',
        '014C9CA1': 'Cold1 s11 tag/flags read exists; r54 hits flags 0x108 on other callers, not the LUT cohort. Match factory return and exact slot/generation.',
        '002F272C': 'prim_misc native retirement detour unchanged; match aux and last lease before stock clear, not a scheduler completion alone.',
        '08516B6A': 'This stock path is still conditional; match 014C9D19 caller and deferred slot/provenance before attributing to LUT.',
        '01965527': 'w1/camera_cell + caller-filtered camera_714 and a3/copied_camera_tls_gate. RBX is private stack copy of cell+0x10, not the published camera identity.',
        '01964ED6': 'Wrapper path requires an identity match with its private copy (statically infeasible via ordinary published camera); retain alternate caller witness. Replace w1 rollover read with EAX class (ESI already 1), ctx/cursors, original continuation 01964EDB.',
        '0196D7D6': 'Not implied by copy gate; a3 camera_constant_retire_rollover must correlate caller, prior allocation and same-lane native span retirement.',
        '0196DAF4': 'Still stock. Reuse w1 arguments RDI/ESI/RDX/ECX, qualify alternate camera path and first shader use; 0196DB02 exchanges old retirement reference.',
        '00022DF0': 'reader_deferred detour unchanged; absent a caller-qualified nonempty normalized count the owner admission is unknown. Use a4 typed span and caller receipts if selected.',
        '0158DA20': 'Aggregate guard remains; r54-p10 0131701E owns a separately unresolved child ticket. Need real typed job and same-lane ticket if selected; no raw console payload.',
    }
    for old in prior:
        r = old.copy()
        s, p, _ = compare(r['site_elf'])
        r['stock_evidence'] += f'; r56-a3 shared stage orig={s} staged={p}'
        if r['kind'] == 'callback admission':
            h = r['function'].split()[-1]
            assert sum(x['hash'] == h and x['callback_elf'] == r['site_elf'] for x in mapped) == 1
            m = next(x for x in mapped if x['hash'] == h)
            r['note'] += f' r56: use a3/sched_inline_callback_ret (hash, phase, +70/+F7/+D0, AL) and matching counted decrement; callback head: {m["callback_head_status"]}.'
            if h == '7DEB7A6F':
                r['observed_or_static'] = 'observed'
                r['note'] += ' Exact callback entry retained r53 line 1405 / r54 line 1401: PE return 000F81AC; not a retirement or a camera-helper hit.'
        elif r['site_elf'] in takes:
            r['note'] += ' r56: ' + takes[r['site_elf']]
        else:
            assert r['root'].startswith('0449D8C0 ->')
            if r['site_elf'] == '08530BEA':
                read = 'linked finish status, 08530BF1 mode==1 and same slot/generation; preserve pending enrollment/refusal error'
            elif r['site_elf'] == '01BC992E':
                read = 'late alias key/record and owner generation at enqueue/consumer; first-input status alone cannot retire late alias'
            else:
                read = 'same-worker 0852FEF2 input/rows/list recipe + linked placement status/refusal; do not arm bypassed stock interior as a native witness'
            r['note'] += ' r56: source predicate still present; read ' + read + '.'
        result.append(r)
    assert Counter(map(key, prior)) == Counter(map(key, result))

    def gate(va, name, kind, condition, note, *, root='counted startup rows 189–252', status='witness'):
        site = f'{va:08X}'
        s, p, op = compare(site)
        result.append(dict(zip(prior[0], ('a3', root, site, name, kind, 'stock scheduler / staged observation', condition,
                                         f'{op}; ELF {s}; staged {p}', 'static', status, note), strict=True)))

    for r in mapped[:32]:
        i, h = r['row'], r['hash']
        if i == 189:
            continue
        if r['callback_elf'] == '01914620':
            assert elf.read(0x01914620, 3) == pe.read(0x01924620, 3) == b'\xb0\x01\xc3'
            continue  # existing unconditional CPU no-op; common counted receipt still required
        old = gate_summaries[f'{r["callback_elf"]}:row{i}'].copy()
        old['stock_evidence'] += f'; r56-a3 staged callback entry {r["staged_head"]}'
        old['note'] += (f'; r56: input/claim via a3/sched_inline_callback_ret hash={h}; publication AL then state/phase; '
                        f'witness matching counted row hash={h} before S+0xB0 decrement. No numeric execution order.')
        result.append(old)
    gate(0x081E776B, 'Row 189 CPU exit', 'completion', 'mode-2 03C5E790 returned, scope decrement/unlock executed',
         'a3/row189_cpu_exit AL=1, followed by counted row hash=35EAEE1E on same S. r53 stage lookup 0x71 is not an exit; r54q1 revision has no end-to-end exit receipt.')
    gate(0x000E81AC, 'Inline scheduler callback result', 'completion', 'same startup scheduler and callback return',
         'a3/sched_inline_callback_ret at the actual r54 row238 caller; AL 0 skips counted retirement. Use hash and pointer, not ret ordinal.')
    for w in witnesses():
        if 'sched_counted_' in w.tag:
            gate(w.site, w.tag, 'completion', 'same startup scheduler; locked decrement before successor',
                 f'a3/{w.tag} row/hash and pending_b0 before actual DEC; match existing counted identity; not a GPU fence.')
    gate(0x08ABF098, 'Alternate scheduler retirement path', 'completion', 'phase 3 skips S+0xB0 decrement',
         'Reuse w1/startup_row_retire and pending_zero, separate from inline worker. Keep phase 3 out of count.', root='counted startup rows 189–252')
    gate(0x0449C70B, 'Main-thread group return', 'completion', 'same scheduler and startup main TID with pending and outer accounting drained',
         'Reuse w1/startup_group_main_return (pending_b0/w48/ring); r54 only recorded 0449D655 pending=0x11, w48=1. A saved PC is not a hit.')
    gate(0x01960530, 'Primary camera-list alias publication', 'CPU selector', 'first list member vptr matches 0A2EA0D8',
         'Store R8 to 0DCCA190; 01960523/019605E1 clear on miss/empty and the 036DCA19/036DCB41 XMM stores initialize. Consumer reads actual qword via w1/row238_camera_cell.',
         root='row 238 05449920', status='closed')
    gate(0x01964807, 'Copied camera TLS identity and renderer context', 'conditional camera producer', 'copy==TLS[-0x20] and TLS[-0x28] != 0',
         'a3/row238_copied_camera_tls_gate reads copy/active/ctx; copied source remains private; mismatch follows 01964824 without rollover.', root='row 238 05449920')
    assert len(result) == len({key(r) for r in result})
    write(C / 'r56-gates-a3.tsv', result)
    out = T / 'wk-r56-a3'
    out.mkdir(exist_ok=True)
    write(out / 'rows-189-252.tsv', mapped)
    write(out / 'installer-seams.tsv', installs)
    write(out / 'u8-witness-successors.tsv', [{**dict(zip(('pkg', 'root', 'site_elf', 'function', 'condition'), key(r))),
           'successor_ordinal': i, 'prior': 'witness', 'judgment': r['fix_status'], 'reason': r['note']}
          for i, r in enumerate(result[:95], 1)])

    names = {
        0x01960523: ('ClearPrimaryCameraAliasOnVptrMiss', 'No matching camera-list element; clear 0DCCA190 before scanning alternate alias.'),
        0x01960530: ('PublishPrimaryCameraAliasFromList', 'R8 vptr 0A2EA0D8 selected from list; publish 0DCCA190. 0196055C publishes different alias 0DCCA198.'),
        0x019605E1: ('ClearPrimaryCameraAliasOnEmptyList', 'Empty list route clears 0DCCA190; no runtime claim.'),
        0x036DCA19: ('ClearCameraAliasPairOnEmptyResetPath', 'XMM0 zero stores 16 bytes at 0DCCA190, clearing primary and alternate aliases.'),
        0x036DCB41: ('InitializeCameraAliasPairToNull', 'XMM0 zero stores 16 bytes at 0DCCA190 after CPU camera construction.'),
        0x019654D4: ('ReadPrimaryCameraAliasForPrivateCopy', '0DCCA190 gates 0x730-byte stack copy from alias+0x10; null rejoin 01965A14. Not a row-238 observation.'),
        0x01964807: ('ComparePrivateCameraCopyToActiveTls', 'Checks copy RBX against guest TLS[-0x20] and TLS[-0x28] context; mismatch returns via 01964824.'),
        0x000E81AC: ('ReadInlineSchedulerCallbackReturn', 'R13 row and AL callback result; scheduler [RBP-1F88] before claim clear at E81B3. Historical row238 entry return PE 000F81AC.'),
        0x000E9507: ('DecrementInlineSchedulerCountedRemaining', 'S=RAX, row=[RBP-1EF8]; phase3 bypasses decrement. Zero arm EABA5.'),
        0x081E776B: ('ReturnRetailRow189Mode2CpuComplete', 'AL=1 after original mode-2 body/scope cleanup; separate from actual counted retirement.'),
    }
    queue = [{'va': f'{va:08X}', 'name': name, 'kind': 'code', 'expected_bytes': compare(f'{va:08X}')[0], 'comment': comment}
             for va, (name, comment) in names.items()]
    path = T / 'ida-queue-r56-a3.json'
    path.write_text(json.dumps(queue, indent=2) + '\n', encoding='utf-8')
    print('ELF SHA256', hashlib.sha256(elf.b).hexdigest(), 'PE SHA256', hashlib.sha256(pe.b).hexdigest())
    print('rows', len(mapped), 'successors', len(prior), 'census', dict(Counter(r['fix_status'] for r in result)), 'queue', len(queue))


if __name__ == '__main__':
    main()
