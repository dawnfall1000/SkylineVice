"""Trial: apply the ELF RELA R_X86_64_RELATIVE relocations to a PRIVATE copy of the retail database.

The canonical retail.i64 data segments hold unrelocated zeros (621,613 R_X86_64_RELATIVE
relocations, see target/census/cha/ and tools/ida/ps5_indirect_cha.py). This script patches each
relocated qword (r_offset <- r_addend; base 0 for the ET_DYN-at-0 PS5 image) and reports the
vtable / function-pointer-table runs that become visible. It is NOT part of the wave scripts and
refuses the canonical database path.

Headless arguments: apply <private-copy.i64> <report.json> [offsets]
  apply   patches the qwords, optionally (third argument `offsets`) marks each as a 64-bit offset
          item, saves the private copy once, and writes the report. The input ELF digest is checked.
  The report holds counts, vtable-run statistics and a sample of discoveries; it never edits names.
"""

EXPECTED_ELF_SHA256 = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
R_X86_64_RELATIVE = 8
MIN_RUN = 3


def parse_relatives(elf_path):
    """Return ([(r_offset, r_addend)], other_type_counts) from the dynamic RELA table."""
    import hashlib
    import mmap
    import struct

    with open(elf_path, 'rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        if hashlib.sha256(elf).hexdigest() != EXPECTED_ELF_SHA256:
            raise ValueError('Unexpected disk ELF digest')
        header = struct.unpack_from('<16sHHIQQQIHHHHHH', elf)
        phdrs = [struct.unpack_from('<IIQQQQQQ', elf, header[5] + i*header[9]) for i in range(header[10])]
        loads = [p for p in phdrs if p[0] == 1]

        def va_to_off(va):
            for _, _, off, v, _, filesz, _, _ in loads:
                if v <= va < v + filesz:
                    return off + va - v
            raise ValueError(f'VA {va:#x} is not file backed')

        dyn = next(p for p in phdrs if p[0] == 2)
        tags = {}
        for i in range(dyn[5] // 16):
            tag, val = struct.unpack_from('<qQ', elf, dyn[2] + i*16)
            if tag == 0:
                break
            tags.setdefault(tag, val)
        rela, size, ent = tags[7], tags[8], tags.get(9, 24)
        base = va_to_off(rela)
        relatives = []
        others = {}
        for i in range(size // ent):
            r_offset, r_info, r_addend = struct.unpack_from('<QQq', elf, base + i*ent)
            kind = r_info & 0xffffffff
            if kind == R_X86_64_RELATIVE:
                relatives.append((r_offset, r_addend & 0xffffffffffffffff))
            else:
                others[kind] = others.get(kind, 0) + 1
        return relatives, others


def run(mode, database_arg, report_arg, *options):
    import json
    from pathlib import Path

    import ida_auto
    import ida_bytes
    import ida_funcs
    import ida_loader
    import ida_nalt
    import ida_name
    import ida_offset
    import ida_segment

    if mode != 'apply':
        raise ValueError(f'Unsupported mode {mode}')
    database = Path(ida_loader.get_path(ida_loader.PATH_TYPE_IDB)).resolve()
    if database != Path(database_arg).resolve():
        raise ValueError(f'Unexpected database {database}')
    root = Path(__file__).resolve().parents[2]
    if database == (root / '_decomp/ps5-retail/retail.i64').resolve():
        raise ValueError('Refusing to relocate the canonical database; use a private copy')
    ida_auto.auto_wait()
    if ida_nalt.retrieve_input_file_sha256().hex() != EXPECTED_ELF_SHA256:
        raise ValueError('Unexpected IDA input ELF digest')
    relatives, others = parse_relatives(root / '_decomp/ps5-retail/eboot.elf')
    make_offsets = 'offsets' in options

    patched = skipped_unmapped = already = 0
    for r_offset, r_addend in relatives:
        if not ida_segment.getseg(r_offset) or not ida_bytes.is_loaded(r_offset):
            skipped_unmapped += 1
            continue
        if ida_bytes.get_qword(r_offset) == r_addend:
            already += 1
            continue
        ida_bytes.put_qword(r_offset, r_addend)
        patched += 1
        if make_offsets and ida_bytes.create_qword(r_offset, 8, True):
            ida_offset.op_offset(r_offset, 0, ida_offset.REF_OFF64)

    # Vtable / function-pointer-table discovery over the relocated pointer slots.
    texts = [(s.start_ea, s.end_ea) for s in (ida_segment.getnseg(i) for i in range(ida_segment.get_segm_qty()))
             if s.perm & ida_segment.SEGPERM_EXEC]

    def in_text(a):
        return any(lo <= a < hi for lo, hi in texts)

    def is_func_start(a):
        fn = ida_funcs.get_func(a)
        return bool(fn and fn.start_ea == a)

    ordered = sorted(relatives)
    runs, cur = [], None
    for r_offset, value in ordered:
        if in_text(value) and not in_text(r_offset) and cur and r_offset == cur[0] + 8*len(cur[1]):
            cur[1].append(value)
        elif in_text(value) and not in_text(r_offset):
            if cur:
                runs.append(cur)
            cur = (r_offset, [value])
        else:
            if cur:
                runs.append(cur)
            cur = None
    if cur:
        runs.append(cur)
    runs = [r for r in runs if len(r[1]) >= MIN_RUN]
    func_runs = [r for r in runs if sum(is_func_start(v) for v in r[1]) * 2 >= len(r[1])]
    named = [r for r in func_runs if (ida_name.get_name(r[0]) and
                                       not ida_bytes.has_dummy_name(ida_bytes.get_flags(r[0])))]
    # Slot-0 candidates: a vtable usually has a 2-qword prefix (offset-to-top, RTTI); report the
    # run start and the pointer slots only, without claiming a class.
    sample = [{'start': f'{s:#x}', 'slots': len(t), 'first_targets': [f'{v:#x}' for v in t[:3]],
               'existing_name': ida_name.get_name(s) or ''}
              for s, t in sorted(func_runs, key=lambda r: -len(r[1]))[:40]]
    stats = {
        'relative_relocs_in_elf': len(relatives),
        'other_reloc_types': {str(k): v for k, v in others.items()},
        'patched_qwords': patched,
        'already_equal': already,
        'skipped_unmapped': skipped_unmapped,
        'offset_items_made': make_offsets,
        'pointer_runs_min3_to_text': len(runs),
        'runs_majority_function_starts': len(func_runs),
        'runs_with_existing_name': len(named),
        'largest_runs': sample,
    }
    if not ida_loader.save_database(str(database), 0):
        raise RuntimeError(f'Unable to save {database}')
    Path(report_arg).write_text(json.dumps(stats, indent=2) + '\n', encoding='utf-8')
    print(f'Relocs applied to private copy: {patched} patched, {len(func_runs)} function-pointer runs')


def main():
    import traceback

    import ida_loader
    import ida_pro
    import idc

    status = 1
    try:
        run(*idc.ARGV[1:])
        status = 0
    except Exception:
        traceback.print_exc()
    finally:
        ida_loader.set_database_flag(ida_loader.DBFL_KILL if status else 0)
        ida_pro.qexit(status)


if __name__ == '__main__':
    main()
