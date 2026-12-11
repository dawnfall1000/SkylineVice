"""Offline stage audit: re-run the arena attach under a tracer of app_retarget, then check every
retarget row against the stock ELF bytes and the staged PE bytes. Never executes a PE.

usage: py -3.12 -B stage_audit.py <staged.exe> <label> [armed|default] [--stock-pe P] [--elf P] [--out DIR]
Run with the repo's tools/title-startup on the import path (the script adds it itself).
Writes <out>/<label>-app-windows.tsv and <label>-owners.tsv; exits 1 on any mismatch,
unallowlisted overlap or ELF-unmapped window. Allowlisted chains still require exact
ordered replay and final composed PE bytes.
"""
from collections import Counter
import argparse
import hashlib
import mmap
from pathlib import Path
import struct
import sys

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / 'tools' / 'title-startup'))
from installers.symbols import select_cli  # noqa: E402
if __name__ == '__main__':
    select_cli()
from installers.abi import attach_ps5_arena as arena  # noqa: E402

MAIN = Path('D:/SkylineVice')


def sections(pe):
    p, = struct.unpack_from('<I', pe, 60)
    n, = struct.unpack_from('<H', pe, p + 6)
    opt, = struct.unpack_from('<H', pe, p + 20)
    return {name.rstrip(b'\0').decode(): (virt, va, raw_size, off) for name, virt, va, raw_size, off in
            (struct.unpack_from('<8sIIII', pe, p + 24 + opt + 40 * i) for i in range(n))}


def read_rva(pe, rva, size):
    for _, va, raw_size, off in sections(pe).values():
        if va <= rva and rva + size <= va + raw_size:
            return bytes(pe[off + rva - va:off + rva - va + size])
    raise AssertionError(f'not file-backed: {rva:08X}+{size}')


def elf_reader(path):
    raw = path.read_bytes()
    phoff, = struct.unpack_from('<Q', raw, 0x20)
    phentsize, phnum = struct.unpack_from('<HH', raw, 0x36)
    loads = []
    for i in range(phnum):
        p_type, _, p_offset, p_vaddr, _, p_filesz = struct.unpack_from('<IIQQQQ', raw, phoff + i * phentsize)
        if p_type == 1 and p_filesz:
            loads.append((p_vaddr, p_offset, p_filesz))

    def read(va, n):
        for vaddr, off, size in loads:
            if vaddr <= va and va + n <= vaddr + size:
                return raw[off + va - vaddr: off + va - vaddr + n]
        return None
    return read


def iter_frames(f):
    while f is not None:
        yield f
        f = f.f_back


def owner(f):
    while f.f_code.co_name in {'retarget', 'retarget_reader', 'retarget_load'}:
        f = f.f_back
    if f.f_code.co_name == '<lambda>':
        for parent in iter_frames(f.f_back):
            if parent.f_code.co_name.startswith('install_'):
                return parent.f_code.co_name
        return Path(f.f_code.co_filename).stem + ':lambda'
    return f.f_code.co_name


def trace(stock_pe, staged, **kwargs):
    rows = []
    calls = []

    def profile(frame, event, _):
        if event == 'call' and frame.f_code.co_name.startswith('install_'):
            calls.append(frame.f_code.co_name)
        if event == 'call' and frame.f_code.co_name == 'app_retarget':
            a = frame.f_locals
            rows.append((a['site'], bytes.fromhex(a['original']), a['target'], a['opcode'], owner(frame.f_back)))

    data = bytearray(stock_pe.read_bytes())
    try:
        sys.setprofile(profile)
        image = arena.attach(data, **kwargs)
    finally:
        sys.setprofile(None)
    assert image is data
    check_install_order(calls, arena.CHECKED_PROLOGUE_DEPENDENCIES)
    with staged.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as mm:
        assert len(mm) == len(image) and mm[:] == image, f'{staged} is not the exact attach reconstruction'
    print(staged.name, 'exact reconstruction', hashlib.sha256(image).hexdigest())
    return image, rows


# Keys are exact trace rows (site, stock bytes, target, opcode, owner), never
# address-only exemptions. A chain key is the ordered pair of trace rows.
# Add only with a checked replay/final-byte regression and a cited reason.
VERIFIED_CHAINS = {}
VERIFIED_UNMAPPED = {}
# Entry-owner chains keyed by (ELF VA, earlier owner, later owner). The later row must replay the
# earlier row's exact jump bytes (its expected window == the earlier patch), so only a deliberate
# chain in front of that one owner passes; thunk RVAs shift with every installer and are not keyed.
# te3ff render-state publishers chain their state-block thunk in front of the integ entry owners
# (attach_ps5_render_state_publish.existing_entry_jump; declined contexts jump to the earlier owner).
VERIFIED_OWNER_CHAINS = {
    (0x00090520, 'install_transient_constants', 'install_render_state_publish'): 'te3ff block publisher -> t_74ef6494 owner',
    (0x00090C10, 'install_boundary_constant_upload', 'install_render_state_publish'): 'te3ff block publisher -> CN-G owner',
    (0x0023F890, 'install_resource_access', 'install_render_state_publish'): 'te3ff block bookkeeping -> bc-access owner',
}


def owner_chain(earlier, row, owner_chains=None):
    owner_chains = VERIFIED_OWNER_CHAINS if owner_chains is None else owner_chains
    # The later window may be shorter (6-byte block thunk over an 8-byte entry cut: jmp + nops).
    return (earlier[0] == row[0] and 5 <= len(row[1]) <= len(earlier[1])
            and bool(owner_chains.get((row[0] - 0x10000, earlier[4], row[4])))
            and row[1] == patch_bytes(earlier)[:len(row[1])])


def patch_bytes(row):
    site, raw, target, op, _ = row
    if len(op) != 1 or len(raw) < 5:
        raise ValueError(f"invalid retarget window: {row!r}")
    return (op + struct.pack('<i', target - site - 5)).ljust(len(raw), b'\x90')


def audit_windows(image, rows, elf, chains=None, unmapped=None):
    chains = VERIFIED_CHAINS if chains is None else chains
    unmapped = VERIFIED_UNMAPPED if unmapped is None else unmapped
    failures = {k: [] for k in ('overlaps', 'unmapped', 'elf_bad', 'pe_bad')}
    overlay = {}
    prior = []
    for row in rows:
        site, raw, _, _, own = row
        for earlier in prior:
            if site < earlier[0] + len(earlier[1]) and earlier[0] < site + len(raw):
                if not chains.get((earlier, row)) and not owner_chain(earlier, row):
                    failures['overlaps'].append((hex(earlier[0]), hex(site), earlier[4], own))
        prior.append(row)
        stock = elf(site - 0x10000, len(raw))
        if stock is None:
            if not unmapped.get(row):
                failures['unmapped'].append((hex(site), own))
        else:
            expected = bytes(overlay.get(site + i, byte) for i, byte in enumerate(stock))
            if raw != expected:
                failures['elf_bad'].append((hex(site), own))
        overlay.update((site + i, byte) for i, byte in enumerate(patch_bytes(row)))
    # Check every final window, including allowlisted chains. Later writes must
    # compose exactly; overlaps never exempt final-PE verification.
    for site, raw, _, _, own in rows:
        expected = bytes(overlay[site + i] for i in range(len(raw)))
        try:
            actual = read_rva(image, site, len(raw))
        except AssertionError:
            actual = None
        if actual != expected:
            failures['pe_bad'].append((hex(site), own))
    return failures


def check_install_order(calls, dependencies):
    """Dependencies are (stock-byte reader, subsequent prologue writer)."""
    positions = {}
    for i, name in enumerate(calls):
        positions.setdefault(name, []).append(i)
    for reader, writer in dependencies:
        if writer not in positions or reader not in positions:
            raise AssertionError(f'missing installer for dependency {reader} -> {writer}')
        if max(positions[reader]) >= min(positions[writer]):
            raise AssertionError(f'checked-prologue order violated: {reader} -> {writer}')


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('staged', type=Path)
    ap.add_argument('label')
    ap.add_argument('mode', nargs='?', default='armed', choices=['armed', 'default'])
    ap.add_argument('--symbols', type=Path, help='resolved ELF symbols (default: retail 1.0 carrier)')
    ap.add_argument('--symbols-dir', type=Path, help='search this directory for <eboot SHA-256>.tsv')
    ap.add_argument('--stock-pe', type=Path, default=MAIN / 'target/ps5-boot-current/retail.exe')
    ap.add_argument('--stock-pe-sha256', default=arena.EXPECTED_PE, help='verified stock conversion digest')
    ap.add_argument('--elf', type=Path, default=MAIN / '_decomp/ps5-retail/eboot.elf')
    ap.add_argument('--out', type=Path, default=None, help='default: directory of the staged exe')
    a = ap.parse_args()
    out = a.out or a.staged.resolve().parent
    out.mkdir(parents=True, exist_ok=True)
    armed = a.mode == 'armed'
    image, rows = trace(a.stock_pe, a.staged, arm_c11_aliases=armed, arm_p2_c11_cont=armed, arm_input=armed,
                        stock_pe_sha256=a.stock_pe_sha256.lower())
    with (out / f'{a.label}-app-windows.tsv').open('w', encoding='utf-8') as f:
        print('pe_rva\tbytes\tstock\ttarget\topcode\tcaller', file=f)
        for site, raw, target, op, own in sorted(rows):
            print(f'{site:08X}\t{len(raw)}\t{raw.hex()}\t{target:08X}\t{op.hex()}\t{own}', file=f)
    owners = Counter(r[4] for r in rows)
    with (out / f'{a.label}-owners.tsv').open('w', encoding='utf-8') as f:
        print('owner\trows', file=f)
        for name, n in sorted(owners.items(), key=lambda kv: (-kv[1], kv[0])):
            print(f'{name}\t{n}', file=f)
    print('owners:', len(owners), dict(owners.most_common(8)), '...')

    failures = audit_windows(image, rows, elf_reader(a.elf))
    print(f'retarget rows {len(rows)}')
    for name, items in failures.items():
        print(f'{name}: {len(items)} {items[:5]}')
    sys.exit(1 if any(failures.values()) else 0)


if __name__ == '__main__':
    main()
