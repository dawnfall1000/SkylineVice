"""texfamily checks: patch windows vs ELF and both PEs, emitted x64 thunks executed on a synthetic
mapping against the real Rust owner, and created resources on the actual Vulkan device. No boot.

    py -3.12 test_ps5_prim_texfamily.py <eboot.elf> <baseline retail.exe> [staged retail.exe]
"""

import ctypes as C
from pathlib import Path
import struct
import subprocess
import sys

import attach_ps5_prim_texfamily as edge
from test_ps5_row180_nested_subsurface import readers

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "tools/title-startup/arena-host/src"
OUT = ROOT / "target/wk-prim-texfamily"
DEPS = ROOT / "target/arena-host/release/deps"
ASH = DEPS / "libash-1a73d902eb6b27d5.rlib"
ANYHOW = DEPS / "libanyhow-f75d33db06c286de.rlib"
pe = lambda elf: elf + 0x10000
SCENE, IAT, WORK = 0x10010000, 0x10020000, 0x10030000
HEAD = "554889e54157"


def preflight(elf_path, images):
    elf = Path(elf_path).read_bytes()
    spans = sorted((e, e + len(w) // 2) for e, _, w, _, _ in edge.ENTRIES)
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), "overlapping windows"
    for image_path in images:
        read_elf, read_pe = readers(elf, Path(image_path).read_bytes())
        for e, _, w, _, _ in edge.ENTRIES:
            n = len(w) // 2
            assert read_elf(pe(e), n) == bytes.fromhex(w), hex(e)
            assert read_pe(pe(e), n) == bytes.fromhex(w), (hex(e), image_path)
        # ph_g5 anchors the first eight bytes of 01BCBCD0; the hook must leave them stock
        assert read_pe(pe(0x01BCBCD0), 8) == bytes.fromhex("554889e541574156")
    scene, iats, patches = bytearray(), {}, {}

    def patch(site, stock, entry, opcode):
        assert site not in patches and opcode == b"\xe9"
        patches[site] = entry

    reader = readers(elf, Path(images[0]).read_bytes())[1]
    edge.install_prim_texfamily(scene, SCENE, lambda n: iats.setdefault(n, IAT + 8 * len(iats)), patch, reader)
    assert len(patches) == 7 and len(iats) == 1
    print(f"7 windows (6 bytes; 01BCBCD0 at entry+8, 5 bytes) match ELF and {len(images)} PE(s); no mutual overlap; {len(scene)} thunk bytes", flush=True)
    return scene, iats, patches


FIXTURE = r"""
#![allow(dead_code, unused_imports)]
mod renderer_memory {
    use anyhow::{Context, Result};
    use ash::{Device, Entry, Instance, vk};
    use std::sync::Mutex;
    pub(crate) struct Vulkan { pub entry: Entry, pub inst: Instance, pub physical: vk::PhysicalDevice, pub dev: Device, pub family: u32 }
    pub(crate) static DEVICE: Mutex<Option<Vulkan>> = Mutex::new(None);
    pub(crate) fn with_startup_device<T>(f: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> Result<T>) -> Result<T> {
        let d = DEVICE.lock().unwrap();
        let v = d.as_ref().context("missing renderer device")?;
        f(&v.inst, v.physical, &v.dev)
    }
    fn init() -> Result<()> {
        let entry = unsafe { Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let inst = unsafe { entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)? };
        let physical = unsafe { inst.enumerate_physical_devices()? }[0];
        let props = unsafe { inst.get_physical_device_properties(physical) };
        eprintln!("fixture device {:?}", props.device_name_as_c_str()?);
        let family = unsafe { inst.get_physical_device_queue_family_properties(physical) }.iter().position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS)).context("queue")? as u32;
        let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.])];
        let dev = unsafe { inst.create_device(physical, &vk::DeviceCreateInfo::default().queue_create_infos(&queues), None)? };
        *DEVICE.lock().unwrap() = Some(Vulkan { entry, inst, physical, dev, family });
        Ok(())
    }
    #[unsafe(no_mangle)]
    pub extern "system" fn fixture_init() -> u32 { init().map(|_| 1).unwrap_or_else(|e| { eprintln!("init: {e:#}"); 0 }) }
    #[unsafe(no_mangle)]
    pub extern "system" fn fixture_shutdown() {
        if let Some(v) = DEVICE.lock().unwrap().take() { unsafe { v.dev.device_wait_idle().ok(); v.dev.destroy_device(None); v.inst.destroy_instance(None); } }
    }
}
#[path = "__FORMATS__"]
mod startup_prim_formats;
#[path = "__OWNER__"]
mod startup_prim_texfamily;
use startup_prim_texfamily::*;
use ash::vk;

static mut CURSOR: usize = 0;
static mut LIMIT: usize = 0;
static mut FAIL_ALLOC: bool = false;
#[unsafe(no_mangle)]
pub extern "system" fn fixture_set_heap(p: usize, n: usize) { unsafe { CURSOR = p; LIMIT = p + n; } }
#[unsafe(no_mangle)]
pub extern "system" fn fixture_fail_alloc(on: u32) { unsafe { FAIL_ALLOC = on != 0; } }
extern "sysv64" fn bump(_this: usize, size: usize, align: usize) -> usize {
    unsafe {
        if FAIL_ALLOC { return 0; }
        let a = CURSOR.next_multiple_of(align.max(1));
        if a + size > LIMIT { return 0; }
        CURSOR = a + size;
        a
    }
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_allocator() -> usize { bump as usize }

#[unsafe(no_mangle)]
pub extern "system" fn fixture_pure() -> u32 {
    let mut bad = 0u32;
    let d = Desc { w: 256, h: 256, cnt: 1, kind: 1, fmt: 28, tile: 0, samples: 0, mips: 9, f11: 0, f13: 0 };
    if root_bits(&d) != (0x0021_0000, 0x9001, 0) { bad |= 1; }
    let df = Desc { fmt: 20, f13: 2, f11: 1, ..d };
    if root_bits(&df) != (0x0031_0000, 0x9001, 0) { bad |= 2; }
    let one = Desc { mips: 1, ..d };
    if root_bits(&one) != (0xFFFF_FFFF, 0xFFFF, 0) { bad |= 4; }
    let mut r = ViewReq { w0: 0, first_mip: 0, mips: 0xF, first_layer: 0, layers: 0xFFF, w5: 0, b24: 0, ty: 0, fmt: 0 };
    if normalize_view_request(&d, &mut r) != (0xFFFF_FFFF, 0xFFFF) || r.mips != 9 || r.layers != 1 || r.fmt != 28 { bad |= 8; }
    let mut r = ViewReq { w0: 0, first_mip: 1, mips: 3, first_layer: 0, layers: 1, w5: 0, b24: 0, ty: 0, fmt: 0 };
    if normalize_view_request(&d, &mut r) != (0x0023_0001, 0x9001) { bad |= 16; }
    if view_type_kind(&d, 0) != (4, 1) || view_type_kind(&Desc { cnt: 4, ..d }, 0) != (6, 1) { bad |= 32; }
    if view_type_kind(&Desc { kind: 2, cnt: 6, ..d }, 0) != (8, 2) || view_type_kind(&Desc { kind: 3, ..d }, 0) != (10, 3) { bad |= 64; }
    if bytes_per_element(28, 32) != 4 || bytes_per_element(75, 32) != 64 { bad |= 128; }
    if linear_elements(&Desc { w: 4, h: 4, cnt: 1, mips: 3, ..d }) != Some(16 + 4 + 1) { bad |= 256; }
    if !desc_valid(&d) || desc_valid(&Desc { w: 0, ..d }) || desc_valid(&Desc { f13: 2, fmt: 28, ..d }) || !desc_valid(&Desc { f13: 2, fmt: 20, f11: 1, ..d }) { bad |= 512; }
    let mut m = 3u32; let mut s0 = 5u32; let mut n = 9u32; let mut f = 0u8;
    let (lo, hi) = view_bits(&Desc { cnt: 2, ..d }, &mut m, &mut s0, &mut n, &mut f);
    if (lo, hi) != ((0x10_0000 | 3 | (1 << 5) | (1 << 21) | 0x1_0000) ^ 0x10_0000, (9 << 12) | 2) { bad |= 1024; }
    // clamped request: mip 3 stays, slice 5 -> 1, count 9 -> 1
    if (m, s0, n, f) != (3, 1, 1, 28) { bad |= 2048; }
    bad
}

#[unsafe(no_mangle)]
pub extern "system" fn fixture_info(base: usize, rec: usize, out: *mut u64) -> u32 {
    match resolve_view(base, rec) {
        Some((role, view, image, range)) => unsafe {
            use ash::vk::Handle;
            *out = view.as_raw();
            *out.add(1) = image.format.as_raw() as u64;
            *out.add(2) = (range.base_mip_level as u64) | (range.level_count as u64) << 16 | (range.base_array_layer as u64) << 32 | (range.layer_count as u64) << 48;
            *out.add(3) = range.aspect_mask.as_raw() as u64;
            *out.add(4) = image.usage.as_raw() as u64;
            role as u32 + 1
        },
        None => 0,
    }
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_state(base: usize, backing: usize, out: *mut u32) -> u32 {
    match resolve_state(base, backing) { Some(v) => { unsafe { *out = v[0]; } v.len() as u32 } None => 0 }
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_backing(base: usize, backing: usize, out: *mut u64) -> u32 {
    match resolve_backing(base, backing) {
        Some(b) => unsafe { *out = b.image.extent.width as u64 | (b.image.mips as u64) << 32 | (b.image.layers as u64) << 48; *out.add(1) = b.image.format.as_raw() as u64; 1 }
        None => 0,
    }
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_is_token(p: usize) -> u32 { is_token(p) as u32 }
#[unsafe(no_mangle)]
pub extern "system" fn fixture_retire(base: usize, backing: usize) -> u32 { unsafe { skylinevice_prim_texfamily_retire(base, backing) } }
"""


def compile_fixture():
    OUT.mkdir(parents=True, exist_ok=True)
    rs, dll = OUT / "texfamily_fixture.rs", OUT / "texfamily_fixture.dll"
    rs.write_text(FIXTURE.replace("__OWNER__", (SRC / "startup_prim_texfamily.rs").as_posix()).replace("__FORMATS__", (SRC / "startup_prim_formats.rs").as_posix()), encoding="utf-8")
    subprocess.run(["rustc", "--edition=2024", "--crate-type=cdylib", "-C", "panic=unwind", "-O", str(rs),
                    "-L", f"dependency={DEPS}", "--extern", f"ash={ASH}", "--extern", f"anyhow={ANYHOW}",
                    "-o", str(dll)], check=True)
    return dll


def execute(scene, iats, patches, dll_path):
    dll = C.WinDLL(str(dll_path))
    dll.fixture_allocator.restype = C.c_size_t
    dll.fixture_set_heap.argtypes = [C.c_size_t, C.c_size_t]
    dll.fixture_info.argtypes = [C.c_size_t, C.c_size_t, C.c_void_p]
    dll.fixture_state.argtypes = [C.c_size_t, C.c_size_t, C.c_void_p]
    dll.fixture_backing.argtypes = [C.c_size_t, C.c_size_t, C.c_void_p]
    dll.fixture_is_token.argtypes = [C.c_size_t]
    dll.fixture_retire.argtypes = [C.c_size_t, C.c_size_t]
    dll.fixture_fail_alloc.argtypes = [C.c_uint32]
    bad = dll.fixture_pure()
    assert bad == 0, f"pure engine math mismatches: {bad:#x}"
    print("pure engine math (root bits, view normalisation, type bytes, bytes/element): pass", flush=True)
    assert dll.fixture_init() == 1, "no Vulkan device"
    k = C.WinDLL("kernel32", use_last_error=True)
    k.VirtualAlloc.argtypes = C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong
    k.VirtualAlloc.restype = C.c_void_p
    k.GetProcAddress.argtypes = C.c_void_p, C.c_char_p
    k.GetProcAddress.restype = C.c_void_p
    k.AddVectoredExceptionHandler.argtypes = C.c_ulong, C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    size = 0x1_0000_0000 if False else 0x1400_0000
    base = k.VirtualAlloc(None, size, 0x3000, 0x40)
    assert base, "VirtualAlloc"
    G = lambda elf: pe(elf)  # guest rva of an ELF VA
    # --- guest data the owner reads
    def put(rva, data):
        C.memmove(base + rva, bytes(data), len(data))
    def q(rva, v): put(rva, struct.pack("<Q", v))
    def u32(rva): return C.c_uint32.from_address(base + rva).value
    def u16(rva): return C.c_uint16.from_address(base + rva).value
    def u8(rva): return C.c_uint8.from_address(base + rva).value
    def u64(rva): return C.c_uint64.from_address(base + rva).value
    heap = 0x0F00_0000
    dll.fixture_set_heap(base + heap, 0xF0_0000)
    ALLOC_OBJ, VT = 0x0A00_0000, 0x0A00_0100
    q(VT, dll.fixture_allocator()); q(ALLOC_OBJ, base + VT); q(G(0x0E7911A8), base + ALLOC_OBJ)
    bits = [128, 128, 128, 128, 96, 96, 96, 96, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 0, 64, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32]
    put(G(0x09E8DC40), struct.pack(f"<{len(bits)}I", *bits))
    put(G(0x09E80880), struct.pack("<16I", *range(16)))
    # --- thunks, IAT, entry patches, stock bodies
    k.VirtualAlloc(base + SCENE, 0x20000, 0x1000, 0x40)
    put(SCENE, scene)
    export = k.GetProcAddress(dll._handle, b"skylinevice_prim_texfamily")
    assert export
    q(iats[edge.EXPORT], export)
    STOCK_MARK = 0x57C0
    for elf, which, window, _, _ in edge.ENTRIES:
        rva = pe(elf)
        marker = b"\xb8" + struct.pack("<I", STOCK_MARK | which) + b"\xc3"
        if which == 5:
            # full stock prologue to entry+13, then unwind the six pushes and return the marker
            head = rva - 8  # `rva` is the patch site, entry+8
            put(head, bytes.fromhex("554889e541574156" + window))
            put(head + 13, bytes.fromhex("5b415c415d415e415f5d") + marker)
            put(rva, b"\xe9" + struct.pack("<i", patches[rva] - rva - 5))
            continue
        put(rva, bytes.fromhex(HEAD))
        put(rva + 6, bytes.fromhex("415f5d") + marker)  # stock body: pop r15; pop rbp; marker
        put(rva, b"\xe9" + struct.pack("<i", patches[rva] - rva - 5) + b"\x90")
    traps = []
    handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    @handler_type
    def handler(pointers):
        record, context = pointers[0], pointers[1]
        code = C.c_uint32.from_address(record).value
        rip = C.c_uint64.from_address(context + 0xF8)
        if code == 0xC000001D and base + SCENE <= rip.value < base + SCENE + len(scene):
            traps.append(rip.value)
            rip.value = base + WORK + 0x2F0  # -> mov eax,0xDEAD; ret
            return -1
        return 0
    veh = k.AddVectoredExceptionHandler(1, handler)
    put(WORK + 0x2F0, b"\xb8\xad\xde\x00\x00\xc3")
    # Synthetic retail callers live in ELF text (08000000, unused here): the
    # integrated owner admits only retail return words (census owner rule).
    codepos = [pe(0x0800_0000)]

    def call(elf, regs, stack=(), ret_elf=None, host=False):
        a = WORK + 0x400 if host else codepos[0]
        if ret_elf is not None:
            # place the stub so its CALL returns exactly to ELF `ret_elf`
            body = 8 + 15 * len(stack) + 60
            a = pe(ret_elf) - body - 5
        code = bytearray(b"\x55\x48\x89\xe5\x48\x83\xec\x30")
        for i, v in enumerate(stack):
            code += b"\x48\xb8" + struct.pack("<Q", v) + b"\x48\x89\x44\x24" + bytes([8 * i])
        for name, op in (("rdi", b"\x48\xbf"), ("rsi", b"\x48\xbe"), ("rdx", b"\x48\xba"), ("rcx", b"\x48\xb9"), ("r8", b"\x49\xb8"), ("r9", b"\x49\xb9")):
            code += op + struct.pack("<Q", regs.get(name, 0))
        if ret_elf is not None:
            assert a + len(code) + 5 == pe(ret_elf), "stub layout"
        code += b"\xe8" + struct.pack("<i", pe(elf) - (a + len(code)) - 5) + b"\xc9\xc3"
        put(a, code)
        if ret_elf is None and not host:
            codepos[0] = (a + len(code) + 0x20) & ~0xF
        return C.CFUNCTYPE(C.c_uint64)(base + a)()
    return dll, k, base, G, put, q, u8, u16, u32, u64, call, traps, STOCK_MARK, heap


def run_cases(env):
    dll, k, base, G, put, q, u8, u16, u32, u64, call, traps, MARK, heap = env
    B = lambda r: base + r
    DESC, REQ, CLR, U32 = 0x0B00_0000, 0x0B00_0100, 0x0B00_0200, 0x0B00_0300
    def desc(w, h, cnt, kind, fmt, mips, f11=0, f13=0, tile=0, samples=0):
        return struct.pack("<HHHBBBBBHB", w, h, cnt, kind, fmt, tile, samples, mips, f11, f13)
    # ---- 01BC7E10 / 01BCBCD0 backing constructors, 256x256 R8G8B8A8, 9 mips, flags 8 (inline view)
    put(DESC, desc(256, 256, 1, 1, 28, 9))
    put(CLR, struct.pack("<4f", 0.25, 0.5, 0.75, 1.0))
    tag = 0x0B00_0400
    b1 = call(0x01BCBCD0, dict(rdi=tag, rsi=B(DESC), rdx=1, rcx=0, r8=0x8, r9=0), (0, 0))
    assert b1 >= base + heap and b1 != MARK, hex(b1)
    rb = b1 - base
    assert u64(rb) == B(G(0x0A398C50)), "backing vtable"
    assert (u16(rb + 56), u16(rb + 58), u16(rb + 60), u8(rb + 62), u8(rb + 63), u8(rb + 66)) == (256, 256, 1, 1, 28, 9), "description copy +56/+62"
    assert u32(rb + 8) == sum((256 >> m) ** 2 for m in range(9)), 'texel count at +8'
    assert u16(rb + 70) == 1 and u16(rb + 76) == 2 and u16(rb + 12) & 0xFFF == 4
    inline = u64(rb + 40)
    assert inline == b1 + 96 and u64(inline - base) == B(G(0x0A398DE0)) and u64(inline - base + 8) == b1
    tok = u64(inline - base + 24)
    assert dll.fixture_is_token(tok) == 1, "inline view carries a native token, not a console descriptor"
    assert u8(inline - base + 16) == 0x41, hex(u8(inline - base + 16))  # type 4, 2D
    assert u64(rb + 24) == 0 and u16(rb + 18) == 0, "no console data pointer, no legacy registry id"
    node = u64(rb + 48)
    assert u64(node - base) == 5 and u64(node - base + 8) == tag, "tag-5 entry"
    out = (C.c_uint64 * 8)()
    assert dll.fixture_backing(base, b1, out) == 1 and out[0] & 0xFFFFFFFF == 256 and (out[0] >> 32) & 0xFFFF == 9
    st = C.c_uint32()
    assert dll.fixture_state(base, b1, C.byref(st)) == 9 and st.value == (0x10000000 | 1), (st.value)  # flags 8 -> state kind 1
    info = (C.c_uint64 * 8)()
    assert dll.fixture_info(base, inline, info) == 1 and info[2] == (0 | 9 << 16 | 0 | 1 << 48), hex(info[2])
    print("01BCBCD0 backing: guest fields, tag-5 entry, inline view token, state block, Vulkan image created", flush=True)
    # ---- 01BC7E10 same shape (args shifted)
    # Census owner rule: an existing arm's caller (return 01BC4466, patched
    # call site 01BC4461) and a thunk/host return word both replay stock.
    assert call(0x01BC7E10, dict(rdi=0, rsi=B(DESC), rdx=1, rcx=2, r8=0, r9=0x28), (0, B(CLR), 0, 0),
                ret_elf=0x01BC4466) == MARK | 6, "existing-arm caller must replay stock"
    assert call(0x01BC7E10, dict(rdi=0, rsi=B(DESC), rdx=1, rcx=2, r8=0, r9=0x28), (0, B(CLR), 0, 0),
                host=True) == MARK | 6, "thunk/host return word must replay stock"
    print("census owner rule: existing-arm and host callers replay stock", flush=True)
    b2 = call(0x01BC7E10, dict(rdi=0, rsi=B(DESC), rdx=1, rcx=2, r8=0, r9=0x28), (0, B(CLR), 0, 0))
    assert b2 >= base + heap and b2 != b1
    assert u16(b2 - base + 76) == 2 and u32(b2 - base + 72) == 0
    # ---- 01BCA490 sampled view: mips 1..3 of b1
    put(REQ, struct.pack("<IIIIIIBBB", 0, 1, 3, 0, 1, 0, 0, 0, 0) + b"\0")
    v1 = call(0x01BCA490, dict(rdi=b1, rsi=B(REQ), rdx=0))
    assert v1 >= base + heap, hex(v1)
    rv = v1 - base
    assert u64(rv) == B(G(0x0A398DE0)) and u64(rv + 8) == b1 and u8(rv + 16) == 0x41
    assert u32(rv + 18) == 0x230001 and u16(rv + 22) == 0x9001, (hex(u32(rv + 18)), hex(u16(rv + 22)))
    assert dll.fixture_is_token(u64(rv + 24)) == 1
    assert dll.fixture_info(base, v1, info) == 1 and info[2] == (1 | 3 << 16 | 0 | 1 << 48), hex(info[2])
    # re-use of an existing record releases the old token and rebuilds in place
    v1b = call(0x01BCA490, dict(rdi=b1, rsi=B(REQ), rdx=v1))
    assert v1b == v1
    print("01BCA490 sampled view: record layout, normalised bits +18/+22, Vulkan view range, in-place reuse", flush=True)
    # ---- STOCK replays keep the stock return contract (marker from the stock body)
    assert call(0x01BCA490, dict(rdi=0x0B00_0900 + base, rsi=B(REQ), rdx=0)) == MARK | 1, "unknown (legacy) backing"
    # transient arm: backing +16 bit2 clear, tag-2 entry present with +17 != FF -> stock
    TB = 0x0B01_0000
    put(TB, b"\0" * 128)
    put(TB + 0x30, struct.pack("<Q", 0))
    E = TB + 0x80
    put(E, struct.pack("<Q", 2) + b"\0" * 8 + bytes([0, 1, 0, 0]))
    put(TB + 48, struct.pack("<Q", B(E)))
    assert call(0x01BCA490, dict(rdi=B(TB), rsi=B(REQ), rdx=0)) == MARK | 1, "transient arm must replay stock"
    assert call(0x01BCA250, dict(rdi=B(TB), rsi=B(REQ), rdx=0)) == MARK | 2
    assert call(0x01BC71C0, dict(rdi=B(TB), rsi=B(REQ), rdx=0)) == MARK | 4
    assert call(0x01BC6540, dict(rdi=0x00010002, rsi=0, rdx=0, rcx=B(DESC), r8=B(CLR), r9=0), (0, 0)) == MARK | 0, "keyed (transient) root"
    assert call(0x01BC71C0, dict(rdi=0, rsi=B(REQ), rdx=0)) == MARK | 4, "NULL backing -> stock INT41 path"
    assert call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC), rdx=1, rcx=0, r8=8, r9=0), (0, 0x0B00_0500)) == MARK | 5, "existing backing re-init"
    put(DESC + 0x100, desc(0, 64, 1, 1, 28, 1))
    assert call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC + 0x100), rdx=1, rcx=0, r8=8, r9=0), (0, 0)) == MARK | 5, "invalid description returns stock NULL path"
    put(DESC + 0x120, desc(64, 64, 1, 1, 0x1B, 1))
    assert call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC + 0x120), rdx=1, rcx=0, r8=8, r9=0), (0, 0)) == MARK | 5, "format with no native mapping"
    assert call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC), rdx=1, rcx=0xDEAD, r8=8, r9=0), (0, 0)) == MARK | 5, "initial-data config arg"
    dll.fixture_fail_alloc(1)
    assert call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC), rdx=1, rcx=0, r8=8, r9=0), (0, 0)) == MARK | 5, "allocator failure -> stock failure path"
    dll.fixture_fail_alloc(0)
    print("stock replays: legacy backing, transient arm (3 view entries), keyed root, NULL, invalid desc, unmapped format, cfg arg, alloc failure", flush=True)
    # ---- 01BC6540 immediate root
    r1 = call(0x01BC6540, dict(rdi=0, rsi=0, rdx=0, rcx=B(DESC), r8=B(CLR), r9=0), (0, 0))
    assert r1 >= base + heap and r1 != MARK
    rr = r1 - base
    assert u64(rr) == B(G(0x0A398DB8)) and u16(rr + 16) == 1 and u32(rr + 20) == 0 and u8(rr + 18) == 0
    assert u32(rr + 24) == 0x210000 and u16(rr + 28) == 0x9001 and u8(rr + 19) == 28, (hex(u32(rr + 24)), hex(u16(rr + 28)))
    rb2 = u64(rr + 8) - base
    assert u64(rb2) == B(G(0x0A398C50)) and u16(rb2 + 70) == 1 and u16(rb2 + 76) == 2 and u16(rb2 + 14) == 0x88
    assert dll.fixture_backing(base, rb2 + base, out) == 1
    print("01BC6540 immediate root: root record bits, backing flags|0x88, native image", flush=True)
    # ---- depth class backing (fmt 20 + gate bit) and 01BCA250 depth view
    put(DESC + 0x140, desc(128, 128, 1, 1, 20, 1, 1, 2))
    db = call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC + 0x140), rdx=1, rcx=0, r8=0x20, r9=0), (B(CLR), 0))
    assert db >= base + heap and db != MARK, hex(db)
    put(REQ, struct.pack("<IIIB", 0, 0, 1, 20) + b"\x01\x00\x00")
    dv = call(0x01BCA250, dict(rdi=db, rsi=B(REQ), rdx=0))
    assert dv >= base + heap and dv != MARK, hex(dv)
    rd_ = dv - base
    assert u64(rd_) == B(G(0x0A398D78)) and u64(rd_ + 8) == db and u16(rd_ + 16) == 1
    assert u32(rd_ + 24) == 0xFFFFFFFF and u16(rd_ + 28) == 0xFFFF and u8(rd_ + 19) == 20
    assert u8(rd_ + 18) & 0x20 and dll.fixture_is_token(u64(rd_ + 32)) == 1
    assert u16(db - base + 70) == 2, "backing reference taken by the new depth record"
    r_ = dll.fixture_info(base, dv, info); assert r_ == 2 and info[3] & 2, (r_, list(info))
    # depth view of a colour-class backing -> stock
    assert call(0x01BCA250, dict(rdi=b1, rsi=B(REQ), rdx=0)) == MARK | 2
    # ---- 01BC71C0 aux colour view of the colour backing
    put(REQ, struct.pack("<IIIB", 2, 0, 1, 0) + b"\0\0\0")
    cv = call(0x01BC71C0, dict(rdi=b1, rsi=B(REQ), rdx=0))
    assert cv >= base + heap and cv != MARK, hex(cv)
    rc = cv - base
    assert u64(rc) == B(G(0x0A398CF8)) and u8(rc + 18) == 5 and u16(rc + 16) == 1
    assert u32(rc + 24) != 0 and u8(rc + 19) == 28 and dll.fixture_is_token(u64(rc + 32)) == 1
    assert dll.fixture_info(base, cv, info) == 3 and info[2] == (2 | 1 << 16 | 0 | 1 << 48), hex(info[2])
    print("01BCA250 depth view and 01BC71C0 colour view: header, ref count, bits, token body, Vulkan views", flush=True)
    # ---- 01BCB3A0 state block (freelist null) and stock when freelist is published
    other = 0x0B02_0000
    put(other, b"\0" * 128)
    assert call(0x01BCB3A0, dict(rdi=B(other), rsi=3, rdx=2, rcx=0x20, r8=B(DESC))) == 0
    assert dll.fixture_state(base, B(other), C.byref(st)) == 6 and st.value == 0x1000000E
    q(G(0x0E3B51E0), 0x1234)
    assert call(0x01BCB3A0, dict(rdi=B(other), rsi=3, rdx=2, rcx=0x20, r8=B(DESC))) == MARK | 3
    q(G(0x0E3B51E0), 0)
    print("01BCB3A0: native state block while the stock id freelist is unpublished, stock replay after", flush=True)
    # ---- retire order: backing drops its records; ids keep resolving nowhere
    assert dll.fixture_retire(base, b1) == 1 and dll.fixture_info(base, v1, info) == 0 and dll.fixture_info(base, inline, info) == 0
    assert dll.fixture_backing(base, b1, out) == 0 and dll.fixture_retire(base, b1) == 0
    dll.fixture_retire(base, 0)
    assert dll.fixture_backing(base, b2, out) == 0
    print("retire: views and state before backing, double retire refused, retire_all empties the bank", flush=True)
    assert not traps, traps


def main():
    elf, baseline, *staged = sys.argv[1:]
    scene, iats, patches = preflight(elf, [baseline, *staged])
    dll = compile_fixture()
    env = execute(scene, iats, patches, dll)
    run_cases(env)
    env[0].fixture_shutdown()
    print("texfamily: all checks passed", flush=True)


if __name__ == "__main__":
    main()
