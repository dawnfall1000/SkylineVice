"""Row 181 river/water tile owner: byte preflight (ELF + both PEs), static caller proof,
overlap check against the full integrated installer set and attach_ps5_row181_rest.py, executed
x64 thunks, and a Rust/RTX fixture that drives the REAL texfamily + textureview owners with the
exact argument frames 062C5FB0 produces. No title execution.
Run: py -3.12 tools/title-startup/tests/sched/test_ps5_row181_river.py
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import ctypes as C, json, mmap, os, re, shutil, struct, subprocess, sys
from pathlib import Path
sys.path.insert(0, str(_SV_START))
from installers.sched.attach_ps5_row181_river import ANCHORS, WINDOWS, install_row181_river
from installers.sched.attach_ps5_row188_189 import _pe

ROOT = _SV_ROOT
OUT = ROOT / 'target/wk-r181river'
SRC = ROOT / 'crates/skylinevice-arena-host/src'
RELEASE = ROOT / 'target/arena-host/release'
STAGES = ('ps5-boot-current', 'ps5-boot-native-menu-regular-ui-smh-pe')
# Every direct call to 062C5FB0 in the ELF (IDA xrefs; re-derived from bytes below).
FACTORY = 0x62C5FB0
CALLS = (0x386f574, 0x386f5db, 0x386f928, 0x386f94d, 0x386f97f, 0x386f9a1, 0x386f9c3, 0x386f9e9,
         0x386fa14, 0x386fad7, 0x386fb53, 0x386fbdb, 0x386fc46, 0x386fcc7, 0x386fd39, 0x386fdbd,
         0x386fe39, 0x3870055, 0x387007c, 0x38700a3, 0x38700c8, 0x38700f3, 0x4192782)


def elf_reader():
    data = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
    phoff, = struct.unpack_from('<Q', data, 32)
    step, n = struct.unpack_from('<HH', data, 54)
    maps = []
    for i in range(n):
        typ, _, off, va, _, size, _, _ = struct.unpack_from('<II6Q', data, phoff + i * step)
        if typ == 1:
            maps.append((va, size, off))
    def read(va, length):
        for v, s, o in maps:
            if v <= va and va + length <= v + s:
                return data[o + va - v:o + va - v + length]
        raise ValueError(hex(va))
    return read, data, maps


def pe_reader_bytes(pe):
    nt, = struct.unpack_from('<I', pe, 60)
    n, = struct.unpack_from('<H', pe, nt + 6)
    opt, = struct.unpack_from('<H', pe, nt + 20)
    secs = [struct.unpack_from('<IIII', pe, nt + 24 + opt + 40 * i + 8) for i in range(n)]
    def read(rva, length):
        for _, va, size, off in secs:
            if va <= rva and rva + length <= va + size:
                return pe[off + rva - va:off + rva - va + length]
        raise ValueError(hex(rva))
    return read


def pe_reader(stage):
    f = (ROOT / 'target' / stage / 'retail.exe').open('rb')
    return pe_reader_bytes(mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ))


def static_callers():
    """Byte proof: the direct callers of 062C5FB0 are exactly CALLS; their families by function."""
    elf, data, maps = elf_reader()
    text = elf(0, 0x08F692DC)
    found = []
    for m in re.finditer(b'\xe8', text):
        p = m.start()
        if p + 5 > len(text):
            break
        if p + 5 + struct.unpack_from('<i', text, p + 1)[0] == FACTORY:
            found.append(p)
    assert tuple(found) == CALLS, [hex(x) for x in found]
    # Every RIP-relative `lea` of the water producers that targets .bss tile storage lies inside
    # the cell regions adopt_water_cell accepts.
    regions = ((0xbf68980, 0xbf68e00), (0xbf6e058, 0xbf6e300))
    seen = 0
    for lo, hi in ((0x386f520, 0x386f854), (0x386f8e0, 0x386fa22), (0x386fa30, 0x3870128)):
        blob = text[lo:hi]
        for m in re.finditer(rb'[\x48\x4c]\x8d[\x05\x0d\x15\x1d\x25\x2d\x35\x3d]', blob):
            p = m.end()
            t = lo + p + 4 + struct.unpack_from('<i', blob, p)[0]
            if 0xbf60000 <= t < 0xbf70000:
                assert any(a <= t < b for a, b in regions), hex(t)
                seen += 1
    assert seen >= 10, seen
    print(f'static: {len(found)} direct 062C5FB0 callers = river loop + 0386F520/0386F8E0/0386FA30; '
          f'{seen} tile-cell leas inside the water regions')


def misc_sibling():
    """080F9BE0 -> ... -> 014C9D40: the LUT builder's own `call 014CA270` (014C9F40) has the exact
    ABI of the misc cut 014C9BB4 (rdi=aux, rsi=object, rdx=range); verify bytes in ELF + PEs."""
    elf = elf_reader()[0]
    want = {0x14c9f40: 'e82b030000', 0x14c9bb4: 'e8b7060000'}
    for va, h in want.items():
        assert elf(va, 5) == bytes.fromhex(h)
        assert struct.unpack('<i', elf(va + 1, 4))[0] + va + 5 == 0x14ca270
    follow = elf(0x14c9f45, 8)
    for stage in STAGES:
        read = pe_reader(stage)
        for va, h in want.items():
            assert read(_pe(va), 5) == bytes.fromhex(h) or (stage != STAGES[0] and va == 0x14c9bb4)
        assert read(_pe(0x14c9f45), 8) == follow
    print('misc sibling: 014C9F40 call 014CA270 identical in ELF and both PEs; follow-up', follow.hex())


def preflight():
    elf = elf_reader()[0]
    for site, h in (*ANCHORS.items(), *((s, b) for s, b, _, _ in WINDOWS)):
        assert elf(site, len(bytes.fromhex(h))) == bytes.fromhex(h), hex(site)
    results = []
    for stage in STAGES:
        read = pe_reader(stage)
        code, patches, base = bytearray(), [], 0x18000000
        install_row181_river(code, base, lambda _: base - 8, lambda *p: patches.append(p), read)
        spans = []
        for rva, old, target, op in patches:
            length = len(bytes.fromhex(old))
            assert read(rva, length) == bytes.fromhex(old) and op == b'\xe9'
            spans.append((rva, rva + length))
            assert base <= target < base + len(code)
        spans.sort()
        assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), 'own windows overlap'
        bad = bytearray(); pend = []
        for anchor in (0x4192791, 0x62c6102, 0x1355138):
            try:
                install_row181_river(bad, base, lambda _: base - 8, lambda *p: pend.append(p),
                                     lambda r, n, a=anchor: bytes(n) if r == _pe(a) else read(r, n))
            except ValueError:
                pass
            else:
                raise AssertionError('corrupt anchor accepted')
            assert not bad and not pend
        results.append((patches, bytes(code)))
        print(stage, len(patches), 'windows;', len(code), 'fragment bytes; ELF/PE bytes equal; corrupt anchors rejected')
    assert results[0][1] == results[1][1]
    return results[0]


def rest_overlap(patches):
    """attach_ps5_row181_rest.py windows (other owner) must not overlap mine."""
    import installers.sched.attach_ps5_row181_rest as rest
    theirs = []
    for name in ('LOOKUPS', 'SCANS', 'EFFECT_READS', 'SCOPE_CALLS', 'SCOPE_READS', 'SCOPE_RETIRE', 'GRID'):
        for row in getattr(rest, name):
            for item in row[:2]:
                pass
            if isinstance(row[1], str):
                theirs.append((row[0], row[0] + len(bytes.fromhex(row[1])), name))
    assert len(theirs) >= 30, len(theirs)
    for rva, old, _, _ in patches:
        mine = (rva - 0x10000, rva - 0x10000 + len(bytes.fromhex(old)))
        for a, b, name in theirs:
            assert mine[1] <= a or b <= mine[0], (hex(mine[0]), name, hex(a))
    print(f'no overlap with {len(theirs)} attach_ps5_row181_rest windows (incl. SCOPE_RETIRE 06510118)')


def integrated_overlap():
    """Run the full attach on a scratch copy with the installer added."""
    OUT.mkdir(parents=True, exist_ok=True)
    text = (ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py').read_text()
    if 'install_row181_river(' not in text:
        text = text.replace('from installers.sched.attach_ps5_row181_terrain_ped import',
                            'from installers.sched.attach_ps5_row181_river import EXPORTS as ROW181_RIVER, install_row181_river\nfrom attach_ps5_row181_terrain_ped import', 1)
        text = text.replace('+ ROW181_TERRAIN_PED', '+ ROW181_TERRAIN_PED + ROW181_RIVER', 1)
        marker = '    install_row181_terrain_ped(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
        assert marker in text and 'ROW181_RIVER' in text
        text = text.replace(marker, marker + '    install_row181_river(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n', 1)
    scratch = ROOT / 'tools/title-startup/_scratch_attach_arena_river.py'
    scratch.write_text(text)
    try:
        out = OUT / 'combined.exe'
        out.unlink(missing_ok=True)
        env = dict(os.environ, PYTHONPATH=str(_SV_START))
        subprocess.run([sys.executable, str(scratch), str(ROOT / 'target/ps5-boot-current/retail.exe'), str(out)],
                       check=True, env=env, cwd=ROOT)
        read = pe_reader_bytes(out.read_bytes())
        for site, _, _, _ in WINDOWS:
            assert read(_pe(site), 1) == b'\xe9', hex(site)
        print('full integrated attach with river installer: ok; all', len(WINDOWS), 'windows are JMPs in combined.exe')
        assert all(read(_pe(site), 1) == b'\xe9' for site in (0x014C9BB4, 0x014C9F40))
        print('integrated PE: prim_misc owns both structured-view calls')
    finally:
        scratch.unlink(missing_ok=True)


def execute_thunks(patches, fragment):
    k = C.WinDLL('kernel32')
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    scene = 0x18000000
    work = scene + 0x10000
    base = k.VirtualAlloc(None, work + 0x4000, 0x2000, 0x40)
    assert base
    pages = set()
    def put(r, b):
        b = bytes.fromhex(b) if isinstance(b, str) else bytes(b)
        for p in range(r & -4096, (r + len(b) + 4095) & -4096, 4096):
            if p not in pages:
                assert k.VirtualAlloc(base + p, 4096, 4096, 0x40)
                pages.add(p)
        C.memmove(base + r, b, len(b))
    def number(r):
        return C.c_uint64.from_address(base + r).value
    def rip(src_end, dst):
        return struct.pack('<i', dst - src_end)
    try:
        data = work + 0x1000; done = work + 0x600; spy = work + 0x700; stub = work + 0x780
        put(scene, fragment); put(scene - 8, struct.pack('<Q', base + spy)); put(data, bytes(4096))
        put(done, '415f415e415d5f5e5b5dc3')
        spots = {int(r): t for r, _, t, _ in patches}
        routes = 0
        for site, h, op, ripdisp in WINDOWS:
            rva = _pe(site); entry = spots[rva]; length = len(bytes.fromhex(h))
            for status in ((0, 1, 2) if op == 2 else (0, 2)):
                for z in range(0, 0x80, 8):
                    put(data + 0x400 + z, bytes(8))
                put(data + 0x500, struct.pack('<Q', 0xD00D))            # [backing+0x18]
                put(data + 0x300, struct.pack('<QQQ', 0, 0, 0))
                put(data + 0x100, struct.pack('<Q', 0x1111)); put(data + 0x108, struct.pack('<Q', 0x2222))
                # vtable for `call [rax+30h]` (rax = [rdi] = vt): slot 6 -> stub
                vt = data + 0x200
                put(vt, bytes(0x40)); put(vt + 0x30, struct.pack('<Q', base + stub))
                put(data + 0x2c0, struct.pack('<Q', base + vt))          # object whose [0] = vt
                put(stub, b'\x48\xff\x05' + rip(stub + 7, data + 56) + b'\xc3')  # inc qword [data+56]; ret
                put(data + 56, bytes(8))
                recv = data + 0x100
                code = bytes.fromhex('55535657415541564157')
                code += b'\x48\xbb' + struct.pack('<Q', base + recv)           # rbx = cell
                code += b'\x49\xbd' + struct.pack('<Q', 0x290)                 # r13 = offset
                code += b'\x49\xbe' + struct.pack('<Q', 7)                     # r14 = ordinal
                code += b'\x49\xbf' + struct.pack('<Q', 0x10)                  # r15
                code += b'\x48\xbd' + struct.pack('<Q', base + data + 0x800)   # rbp
                if op == 2:
                    code += b'\x48\xb8' + struct.pack('<Q', base + data + 0x4e8)   # rax = backing (+0x18 -> data+0x500)
                    code += b'\x48\xbe' + struct.pack('<Q', 0x5678)               # rsi = CPU source
                    code += b'\x48\xbf' + struct.pack('<Q', base + data + 0x2c0)  # rdi = object
                elif ripdisp is not None:
                    code += b'\x31\xc0\x31\xf6'
                    # target of `mov rax,[rip+disp]`
                    disp = struct.unpack_from('<i', bytes.fromhex(h), ripdisp)[0]
                    put(rva + length + disp, struct.pack('<Q', 0xA6A8))
                elif op == 3:
                    code += b'\x48\xb8' + struct.pack('<Q', base + data + 0x100 - 0x290)  # rax = table
                    put(data + 0x100 + 0x10 - 0x10, struct.pack('<Q', 0x1111))
                else:
                    code += b'\x48\xb8' + struct.pack('<Q', base + recv - 0x280) + b'\x31\xc9'
                def jmp(frm, to):
                    return b'\xe9' + struct.pack('<i', to - frm - 5)
                at = work + 0x100
                put(at, code + jmp(at + len(code), entry))
                # continuation after the window: record rax, rdx, rsi, r13
                cont = (b'\x48\x89\x05' + struct.pack('<i', (data + 16) - (rva + length + 7)) +
                        b'\x48\x89\x15' + struct.pack('<i', (data + 24) - (rva + length + 14)) +
                        b'\x48\x89\x35' + struct.pack('<i', (data + 48) - (rva + length + 21)) +
                        b'\x4c\x89\x2d' + struct.pack('<i', (data + 64) - (rva + length + 28)) +
                        b'\xb8\x77\x00\x00\x00' + jmp(rva + length + 33, work + 0x600))
                put(rva, bytes([0x90]) * 0); put(rva + length, cont)
                spy_code = (b'\x48\x89\x3d' + struct.pack('<i', data - (spy + 7)) +        # rdi
                            b'\x48\x89\x35' + struct.pack('<i', data + 8 - (spy + 14)) +   # rsi
                            b'\x48\x89\x15' + struct.pack('<i', data + 32 - (spy + 21)) +  # rdx
                            b'\x48\x89\x0d' + struct.pack('<i', data + 40 - (spy + 28)) +  # rcx
                            b'\xb8' + struct.pack('<I', status) + b'\xc3')
                put(spy, spy_code)
                traps = []
                handler_t = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
                @handler_t
                def handler(p):
                    ip = C.c_uint64.from_address(p[1] + 0xf8)
                    if C.c_uint32.from_address(p[0]).value != 0xc000001d or C.string_at(ip.value, 2) != b'\x0f\x0b':
                        return 0
                    traps.append(ip.value); ip.value = base + done; return -1
                k.AddVectoredExceptionHandler.argtypes = [C.c_ulong, handler_t]
                k.AddVectoredExceptionHandler.restype = C.c_void_p
                veh = k.AddVectoredExceptionHandler(1, handler)
                try:
                    r = C.CFUNCTYPE(C.c_uint64)(base + at)()
                finally:
                    k.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
                    k.RemoveVectoredExceptionHandler(veh)
                where = (hex(site), status)
                assert number(data) == base and number(data + 8) == op, where
                if op == 0:
                    assert number(data + 32) == base + recv and number(data + 40) == 0x290, where
                elif op == 1:
                    assert number(data + 32) == 7, where
                elif op == 2:
                    assert number(data + 32) == base + data + 0x4e8 and number(data + 40) == 0x5678, where
                else:
                    assert number(data + 32) == 0 and number(data + 40) == 0, where
                if status == 0:
                    assert len(traps) == 0 and r == 0x77, where
                    if op == 0:
                        assert number(data + 16) == 0x1111 and number(data + 64) == 0x290 * 0 + 0x520, where
                    if op == 2:
                        assert number(data + 56) == 1 and number(data + 24) == 0xD00D, ('stock call replayed', where)
                    if op == 3 and ripdisp is not None:
                        assert number(data + 16) == 0xA6A8, where
                elif status == 1:
                    assert len(traps) == 0 and r == 0x77 and number(data + 56) == 0, ('stock call skipped', where)
                else:
                    assert len(traps) == 1 and r != 0x77, where
                routes += 1
        print(routes, 'x64 thunk routes passed: replay (incl. replayed vcall and RIP-relative window), native skip, UD2; args verified')
    finally:
        assert k.VirtualFree(base, 0, 0x8000)


HARNESS = r'''
pub(crate) fn fixture() {
    use crate::startup_prim_texfamily as tf;
    assert_eq!(tile_footprint(64, 64, 0x32), Some(8192));
    assert_eq!(tile_footprint(64, 64, 0x2a), Some(16384));
    assert_eq!(tile_footprint(64, 64, 0x50), None, "BC4 stays with stock query");
    assert_eq!(tile_footprint(64, 64, 0x14), None, "depth stays with stock query");
    // ---- pure first-use derivation from engine evidence
    let all = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::TRANSFER_DST
        | vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::COLOR_ATTACHMENT;
    let fu = first_use_for(0xa8, all, 1, 1, [0.0; 4]).unwrap();
    assert_eq!(fu.layout, vk::ImageLayout::GENERAL);
    assert!(fu.clear.is_some() && fu.range.level_count == 1 && fu.range.layer_count == 1);
    assert!(first_use_for(0xa8, vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST, 1, 1, [0.0; 4]).is_err());
    let s = first_use_for(0x08, vk::ImageUsageFlags::SAMPLED, 3, 1, [0.0; 4]).unwrap();
    assert_eq!((s.layout, s.clear.is_none(), s.range.level_count), (vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, true, 3));
    let c = first_use_for(0x28, all, 1, 1, [0.0; 4]).unwrap();
    assert_eq!(c.layout, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
    assert!(first_use_for(0x01, all, 1, 1, [0.0; 4]).is_err() && first_use_for(0xa8, all, 0, 1, [0.0; 4]).is_err());
    assert!(clear_value(vk::Format::R8G8_UINT, [1.0, 0.0, 0.0, 0.0]).is_err());
    assert!(clear_value(vk::Format::R8G8B8A8_UNORM, [1.0, 0.0, 0.0, 1.0]).is_ok());

    // ---- synthetic guest image carrying only the title data texfamily/river read
    const PE: usize = 0x10000;
    let mut mem = vec![0u8; PE + 0x0e80_0000];
    let base = mem.as_mut_ptr() as usize;
    let put64 = |p: usize, v: usize| unsafe { (p as *mut usize).write_unaligned(v) };
    let put32 = |p: usize, v: u32| unsafe { (p as *mut u32).write_unaligned(v) };
    let g = |elf: usize| base + PE + elf;
    for (fmt, bits) in [(16usize, 64u32), (36, 32), (41, 32), (42, 32), (50, 16), (57, 16), (62, 8)] {
        put32(g(0x09e8_dc40) + 4 * (fmt - 1), bits); // real 09E8DC40 entries (ELF)
    }
    for k in 0..24usize {
        put32(g(0x09e8_0880) + 4 * k, k as u32); // real 09E80880 table (identity in the ELF image)
    }
    unsafe extern "sysv64" fn fx_alloc(_c: usize, size: usize, _a: usize) -> usize {
        let l = std::alloc::Layout::from_size_align(size.max(16), 16).unwrap();
        unsafe { std::alloc::alloc_zeroed(l) as usize }
    }
    let vt = Box::leak(Box::new([fx_alloc as usize]));
    let obj = Box::leak(Box::new([vt.as_ptr() as usize]));
    put64(g(0x0e79_11a8), obj.as_ptr() as usize);
    assert!(crate::renderer_resources::skylinevice_initialize_renderer_pool(16));

    // 062C5FB0 -> 0386A690(key 0) -> 01BC7E10 -> 01BC71C0 -> [cell]; 01BC9780 -> [cell+8].
    // Returns Err(status) when texfamily/textureview declines (stock/console path).
    let make = |cell: usize, fmt: u8, w: u16, h: u16, extra: u32, nonzero_cfg: bool| -> Result<usize, String> {
        let mut desc = Box::new([0u8; 16]); // 062C5FB0 desc: w h 1 kind=1 fmt 0 0 mips=1 0 0 opt=0x10
        desc[0..2].copy_from_slice(&w.to_le_bytes());
        desc[2..4].copy_from_slice(&h.to_le_bytes());
        desc[4] = 1;
        desc[6] = 1;
        desc[7] = fmt;
        desc[10] = 1;
        desc[13] = 0x10;
        let cfg = Box::leak(Box::new([0u64; 5])); // 062C5FB0's zeroed 0x25-byte layout block
        if nonzero_cfg {
            cfg[2] = 0x1000; // explicit data address at cfg+16
        }
        let clear = Box::leak(Box::new([0f32; 4]));
        let mut fr = vec![0u64; 64];
        fr[26] = (g(0x0386_a788)) as u64; // return word of the 01BC7E10 call inside 0386A690
        fr[4] = 0; // key 0 -> tag 0
        fr[5] = desc.as_ptr() as u64;
        fr[6] = 1; // a3 = r9b of 062C5FB0
        fr[7] = 2; // plus76
        fr[3] = cfg.as_ptr() as u64; // r8 = non-null all-zero layout block
        fr[2] = u64::from(extra | 0xa8); // flags a8|0xA8 (|0x28 already inside)
        fr[27] = 3; // b8 = 3 * (key == 0)
        fr[28] = clear.as_ptr() as u64;
        let st = unsafe { tf::skylinevice_prim_texfamily(base, fr.as_mut_ptr(), 6) };
        if st != 1 {
            return Err(format!("texfamily 01BC7E10 status {st}"));
        }
        let backing = fr[8] as usize;
        let req = Box::leak(Box::new([0u8; 32])); // 0386A690 builds {0, 0xFFF, 0} for 01BC71C0
        req[8..12].copy_from_slice(&0xfffu32.to_le_bytes());
        let mut fr2 = vec![0u64; 64];
        fr2[26] = g(0x0386_a7b9) as u64;
        fr2[4] = backing as u64;
        fr2[5] = req.as_ptr() as u64;
        fr2[6] = 0;
        let st = unsafe { tf::skylinevice_prim_texfamily(base, fr2.as_mut_ptr(), 4) };
        if st != 1 {
            return Err(format!("texfamily 01BC71C0 status {st}"));
        }
        put64(cell, fr2[8] as usize); // 062C60D5 `mov [rbx], rax`
        let mut r = [0u8; 28]; // PrimaryCompanionViewRequestSeed {2,0,15,0}, +0x10 = 0xFFF, +0x1A = format
        r[0..4].copy_from_slice(&2u32.to_le_bytes());
        r[8..12].copy_from_slice(&15u32.to_le_bytes());
        r[16..20].copy_from_slice(&0xfffu32.to_le_bytes());
        r[0x1a] = fmt;
        let old = word(cell + 8);
        let rec = unsafe {
            crate::startup_prim_textureview::skylinevice_prim_textureview(
                base, backing, (&mut r) as *mut [u8; 28], old, g(0x062c_6107),
            )
        };
        if rec <= 2 {
            return Err(format!("textureview 01BC9780 status {rec}"));
        }
        put64(cell + 8, rec); // 062C610E `mov [rbx+8], rax`
        Ok(backing)
    };

    // ---- river table (32 x 0x290) and owner footprint, exactly as 04192660 lays them out
    let mut table = vec![0u8; TILES * RECORD];
    let tb = table.as_mut_ptr() as usize;
    put64(g(TABLE_CELL), tb);
    let mut owner = vec![0usize; 0x400 / 8];
    put64(g(OWNER_CELL), owner.as_mut_ptr() as usize);
    owner[0x360 / 8] = 8192;
    unsafe { ((owner.as_mut_ptr() as usize + 0x37c) as *mut u32).write_unaligned(1) };
    let go = |op: u32, a: usize, b: usize| unsafe { skylinevice_row181_river(base, op, a, b) };
    let rec = |i: usize| tb + i * RECORD + ROOT_SLOT;

    // admission negative: a non-zero layout block must stay with stock (texfamily predicate)
    assert!(make(rec(0), 0x32, 64, 64, 0, true).is_err(), "explicit-address layout block must replay stock");
    let mut backing = [0usize; TILES];
    for i in 0..TILES {
        backing[i] = make(rec(i), 0x32, 64, 64, 0, false).unwrap_or_else(|e| panic!("tile {i}: {e}"));
    }
    // identity and admission rejects (nothing may be tracked by a rejected call)
    assert_eq!(go(0, rec(0) + 8, 0), 2, "wrong record");
    assert_eq!(go(0, rec(0), 0x290 + 1), 2, "misaligned offset");
    assert_eq!(go(0, rec(0), TILES * RECORD), 2, "tile out of range");
    owner[0x360 / 8] = 4096;
    assert_eq!(go(0, rec(0), 0), 2, "footprint mismatch");
    owner[0x360 / 8] = 8192;
    assert!(river_tile(base, 0).is_none() && !has_tiles(base));
    // keyed/legacy backing that texfamily does not own -> untracked, no fabrication
    let (mut wr, mut bk) = ([0usize; 4], [0usize; 8]);
    wr[1] = bk.as_mut_ptr() as usize;
    let alien = rec(0) + 0; // reuse tile 0's slot temporarily
    let (w0, a0) = (word(alien), word(alien + 8));
    put64(alien, wr.as_mut_ptr() as usize);
    assert_eq!(go(0, alien, 0), 0);
    assert!(!has_tiles(base), "legacy backing must not be tracked");
    put64(alien, w0);
    put64(alien + 8, 0);
    assert_eq!(go(0, alien, 0), 2, "native backing without an alias record");
    put64(alien + 8, a0);
    // publish all 32 tiles
    for i in 0..TILES {
        assert_eq!(go(0, rec(i), i * RECORD), 0, "tile {i}");
        let t = river_tile(base, i).unwrap();
        assert_eq!(t.backing, backing[i]);
        assert_eq!(tile_for_backing(base, t.backing).unwrap().0, rec(i));
        assert!(Arc::ptr_eq(&t.alias_image, &t.root.image), "ONE image per tile");
        assert_eq!((t.root.image.format, t.root.image.mips, t.root.image.layers), (vk::Format::R8G8_UINT, 1, 1));
        assert_eq!(t.first_use.layout, vk::ImageLayout::GENERAL);
        assert!(t.first_use.clear.is_some() && t.alias_view != vk::ImageView::null());
    }
    let distinct: std::collections::BTreeSet<_> =
        (0..TILES).map(|i| river_tile(base, i).unwrap().root.image.image.as_raw_for_test()).collect();
    assert_eq!(distinct.len(), TILES, "32 distinct native images, none created by the river owner");
    // re-publication of the same cell (heap reuse) replaces, never duplicates
    assert_eq!(go(0, rec(3), 3 * RECORD), 0);
    assert_eq!(bank().unwrap().keys().filter(|(i, _)| *i == base).count(), TILES);

    // ---- water: every 062C5FB0 format of 0386F520/0386F8E0/0386FA30 through the same owner
    let water_cell = |k: usize| g(0xbf6_e060 + 0x30 * k);
    let mut rows = Vec::new();
    for (k, (fmt, w, h, extra)) in [(41u8, 128u16, 128u16, 0u32), (16, 64, 64, 0), (36, 128, 128, 0), (62, 2048, 128, 0),
        (57, 4096, 64, 0), (42, 1, 1, 0x100), (41, 512, 512, 0)].into_iter().enumerate()
    {
        let cell = water_cell(k);
        match make(cell, fmt, w, h, extra, false) {
            Ok(bk) => {
                let t = adopt_water_cell(base, cell).unwrap().unwrap();
                assert_eq!((t.family, t.backing), (Family::Water, bk));
                assert!(Arc::ptr_eq(&t.alias_image, &t.root.image));
                assert_eq!(t.root.image.mips, 1);
                rows.push(format!("{fmt}:{w}x{h} native {:?}", t.root.image.format));
            }
            Err(e) => rows.push(format!("{fmt}:{w}x{h} declined ({e})")),
        }
    }
    println!("water 062C5FB0 formats on this device:\n  {}", rows.join("\n  "));
    assert!(adopt_water_cell(base, rec(1)).unwrap().is_none(), "river cell is not a water cell");
    put64(water_cell(8), wr.as_mut_ptr() as usize);
    assert!(adopt_water_cell(base, water_cell(8)).unwrap().is_none(), "keyed/legacy water backing stays untracked");

    // ---- first use + CPU upload, real queue submission, readback
    let pat: Vec<u8> = (0..8192usize).map(|i| (i * 7 + 3) as u8).collect();
    assert_eq!(go(2, backing[0], pat.as_ptr() as usize), 1, "tracked tile: stock copy skipped");
    assert_eq!(go(2, 0xdead0, pat.as_ptr() as usize), 0, "unknown backing replays stock");
    let mut fc = crate::renderer_resources::create_startup_frame_commands().unwrap();
    let run = |fc: &mut crate::startup_frame_commands::FrameCommands, epoch: u32,
               work: &dyn Fn(vk::CommandBuffer) -> Vec<Arc<Staging>>| {
        let frame = fc.begin(epoch).unwrap().unwrap();
        let leases = work(frame.command_buffer());
        for l in leases {
            fc.retain(frame.key(), l).unwrap();
        }
        let sub = unsafe { fc.submit(frame.key(), vk::SubmitInfo::default()) }.unwrap();
        assert!(fc.wait_complete(sub, 20_000_000_000).unwrap());
    };
    run(&mut fc, 0, &|cmd| record_pending(base, cmd).unwrap());
    assert!(river_tile(base, 0).is_some());
    let read = |fc: &mut crate::startup_frame_commands::FrameCommands, epoch: u32, ord: usize| -> Vec<u8> {
        let t = river_tile(base, ord).unwrap();
        assert!(t.root.image.usage.contains(vk::ImageUsageFlags::TRANSFER_SRC));
        let (buf, mem) = with_startup_device(|inst, phys, dev| unsafe {
            let b = dev.create_buffer(&vk::BufferCreateInfo::default().size(8192).usage(vk::BufferUsageFlags::TRANSFER_DST), None)?;
            let rq = dev.get_buffer_memory_requirements(b);
            let p = inst.get_physical_device_memory_properties(phys);
            let want = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let ty = (0..p.memory_type_count).find(|&k| rq.memory_type_bits & (1 << k) != 0 && p.memory_types[k as usize].property_flags.contains(want)).unwrap();
            let m = dev.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(rq.size).memory_type_index(ty), None)?;
            dev.bind_buffer_memory(b, m, 0)?;
            Ok((b, m))
        }).unwrap();
        let frame = fc.begin(epoch).unwrap().unwrap();
        with_startup_device(|_, _, dev| unsafe {
            let cmd = frame.command_buffer();
            let fu = t.first_use;
            barrier(dev, cmd, t.root.image.image, fu.range, fu.layout, vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                (fu.stages, fu.access), (vk::PipelineStageFlags::TRANSFER, vk::AccessFlags::TRANSFER_READ));
            let region = vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).layer_count(1))
                .image_extent(vk::Extent3D { width: 64, height: 64, depth: 1 });
            dev.cmd_copy_image_to_buffer(cmd, t.root.image.image, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, buf, &[region]);
            let m = vk::MemoryBarrier::default().src_access_mask(vk::AccessFlags::TRANSFER_WRITE).dst_access_mask(vk::AccessFlags::HOST_READ);
            dev.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::HOST, vk::DependencyFlags::empty(), &[m], &[], &[]);
            Ok(())
        }).unwrap();
        let sub = unsafe { fc.submit(frame.key(), vk::SubmitInfo::default()) }.unwrap();
        assert!(fc.wait_complete(sub, 20_000_000_000).unwrap());
        let out = with_startup_device(|_, _, dev| unsafe {
            let p = dev.map_memory(mem, 0, 8192, vk::MemoryMapFlags::empty())?;
            let v = std::slice::from_raw_parts(p.cast::<u8>(), 8192).to_vec();
            dev.unmap_memory(mem);
            dev.destroy_buffer(buf, None);
            dev.free_memory(mem, None);
            Ok(v)
        }).unwrap();
        out
    };
    assert_eq!(read(&mut fc, 1, 0), pat, "engine CPU tile reached the native image");
    assert!(read(&mut fc, 2, 1).iter().all(|&b| b == 0), "untouched tile = engine clear colour (zero)");
    // a later CPU update re-uploads from the first-use layout
    let pat2: Vec<u8> = pat.iter().map(|b| b ^ 0x5a).collect();
    assert_eq!(go(2, backing[1], pat2.as_ptr() as usize), 1);
    run(&mut fc, 3, &|cmd| record_pending(base, cmd).unwrap());
    assert_eq!(read(&mut fc, 4, 1), pat2);

    // ---- alias-bind guard, retirement order, drain
    assert_eq!(go(3, 0, 0), 2, "alias-bind reader traps while native river tiles exist");
    let held = river_tile(base, 5).unwrap();
    assert_eq!(go(1, 5, 0), 0);
    assert!(river_tile(base, 5).is_none());
    assert_eq!(go(1, 5, 0), 0, "retire is idempotent");
    assert_eq!(go(1, TILES, 0), 2);
    drop(held); // in-flight lease outlives retirement
    drain();
    assert!(!has_tiles(base) && river_tile(base, 0).is_none());
    assert_eq!(go(3, 0, 0), 0, "no native tiles: guard replays stock");
    tf::retire_all(base);
    println!("river: ONE texfamily image per tile (32 river + water formats), identity/admission rejects, first-use clear+barrier, CPU upload readback, guard, ordered retire passed");
}
'''


def rust_fixture():
    work = OUT / 'src'
    shutil.rmtree(work, ignore_errors=True)
    shutil.copytree(SRC, work)
    child = 'startup_row181_river'
    # Scratch-only texfamily edit = the integration line of the handoff: 0386A690's key-0 arm
    # passes 062C5FB0's all-zero 0x25-byte layout block as `cfg`; qwords +0 (initial data) and
    # +16 (explicit data address) both zero is "no cfg" (01BC7E10 -> 01BCC4E0 only reads those).
    tf = work / 'prim/startup_prim_texfamily.rs'
    text = tf.read_text()
    old = 'if a.existing != 0 || a.cfg != 0 {'
    cfg_noop = '(a.cfg != 0 && !(rd::<u64>(a.cfg) == 0 && rd::<u64>(a.cfg + 16) == 0))'
    # Round 4 split the same cfg gate into prepare_backing, separate from existing-root admission.
    if f'if {cfg_noop[1:-1]} {{' not in text and cfg_noop not in text:
        assert text.count(old) == 1
        tf.write_text(text.replace(old, f'if a.existing != 0 || {cfg_noop} {{'))
    with (work / (child + '.rs')).open('a') as f:
        f.write(HARNESS.replace('.as_raw_for_test()', '.as_raw()').replace('use crate::startup_prim_texfamily as tf;',
                'use crate::startup_prim_texfamily as tf;\n    use ash::vk::Handle;'))
    targets = work / 'vkcore/startup_targets.rs'
    if f'mod {child};' not in targets.read_text():
        with targets.open('a') as f:
            f.write(f'\n#[path="{child}.rs"] pub(crate) mod {child};\n')
    with (work / 'lib.rs').open('a') as f:
        f.write(f'\nfn main(){{startup_targets::{child}::fixture()}}\n')
    fp = RELEASE / '.fingerprint'; deps = RELEASE / 'deps'; exe = OUT / 'river.exe'
    for c in sorted(fp.glob('skylinevice-arena-host-*/lib-*.json'), key=lambda p: p.stat().st_mtime, reverse=True):
        args = []
        for _, name, _, h in json.loads(c.read_text())['deps']:
            m = [p for p in fp.glob('*/lib-' + name) if p.read_text() == h.to_bytes(8, 'little').hex()]
            if not m:
                break
            lib = deps / ('lib' + name + '-' + m[0].parent.name.rsplit('-', 1)[1] + '.rlib')
            if not lib.exists():
                break
            args += ['--extern', f'{name}={lib}']
        else:
            break
    else:
        raise RuntimeError('no complete pinned arena dependency set')
    cmd = ['rustc', '--edition=2024', '--crate-name', 'river_fixture', '-Awarnings', '-C', 'panic=abort',
           '-L', f'dependency={deps}', *args, str(work / 'lib.rs'), '-o', str(exe)]
    for name in ['SDL3-static.lib', 'gdeflate.lib']:
        for path in RELEASE.glob('build/**/' + name):
            cmd += ['-L', f'native={path.parent}']
    env = dict(os.environ, CARGO_MANIFEST_DIR=str(SRC.parent), VK_LOADER_LAYERS_DISABLE='~implicit~')
    subprocess.run(cmd, check=True, env=env)
    subprocess.run([str(exe)], check=True, env=env, timeout=300)


if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    static_callers()
    misc_sibling()
    patches, fragment = preflight()
    rest_overlap(patches)
    integrated_overlap()
    execute_thunks(patches, fragment)
    rust_fixture()
    print('ALL PASS')
