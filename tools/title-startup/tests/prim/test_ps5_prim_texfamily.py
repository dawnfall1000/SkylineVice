"""texfamily checks: patch windows vs ELF and both PEs, emitted x64 thunks executed on a synthetic
mapping against the real Rust owner, and created resources on the actual Vulkan device. No boot.

    py -3.12 test_ps5_prim_texfamily.py <eboot.elf> <baseline retail.exe> [staged retail.exe]

Set SKYLINEVICE_TEXFAMILY_FIXTURE_DEPS to a Cargo release deps directory,
or CARGO_TARGET_DIR to the target root used for the release build.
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


import ctypes as C
from pathlib import Path
import json
import os
import struct
import subprocess
import sys

import installers.prim.attach_ps5_prim_texfamily as edge
from tests.sched.test_ps5_row180_nested_subsurface import readers

from tests.prim.prim_fixture_cargo import build_code

ROOT = _SV_ROOT
SRC = ROOT / "crates/skylinevice-arena-host/src"
OUT = Path(os.environ.get("SKYLINEVICE_TEXFAMILY_FIXTURE_OUT", ROOT / "target/wk-prim-texfamily"))
pe = lambda elf: elf + 0x10000
SCENE, IAT, WORK = 0x10010000, 0x10020000, 0x10030000
HEAD = "554889e54157"
EXTRA = {"r12": b"\x49\xbc", "r13": b"\x49\xbd", "r14": b"\x49\xbe", "r15": b"\x49\xbf"}


def preflight(elf_path, images):
    elf = Path(elf_path).read_bytes()
    spans = sorted([(e, e + len(w) // 2) for e, _, w, _, _ in edge.ENTRIES] + [(e, e + len(w) // 2) for e, _, w, _, _, _ in edge.RETIRES] + [(e, e + len(w) // 2) for e, w in edge.BINK_PLANE_MAPS] + [(e, e + len(w) // 2) for e, _, w, _, _ in edge.CPU_LOCKS] + [(e, e + len(w) // 2) for e, _, w, _, _, _ in edge.CONSOLE_STORAGE_BRANCHES])
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), "overlapping windows"
    for image_path in images:
        read_elf, read_pe = readers(elf, Path(image_path).read_bytes())
        for e, _, w, *_ in edge.ENTRIES + edge.RETIRES:
            n = len(w) // 2
            assert read_elf(pe(e), n) == bytes.fromhex(w), hex(e)
            assert read_pe(pe(e), n) == bytes.fromhex(w), (hex(e), image_path)
        for e, w in edge.BINK_PLANE_MAPS + edge.NORMALIZED_ANCHORS + edge.INITIAL_DATA_ANCHORS + edge.BORROWED_CFG_ANCHORS:
            expected = bytes.fromhex(w)
            assert read_elf(pe(e), len(expected)) == expected, hex(e)
            assert read_pe(pe(e), len(expected)) == expected, (hex(e), image_path)
        # ph_g5 anchors the first eight bytes of 01BCBCD0; the hook must leave them stock
        assert read_pe(pe(0x01BCBCD0), 8) == bytes.fromhex("554889e541574156")
    scene, iats, patches = bytearray(), {}, {}

    bink_sites = {pe(e) for e, _ in edge.BINK_PLANE_MAPS}

    def patch(site, stock, entry, opcode):
        assert site not in patches and opcode == (b"\xe8" if site in bink_sites else b"\xe9")
        patches[site] = entry

    reader = readers(elf, Path(images[0]).read_bytes())[1]
    edge.install_prim_texfamily(scene, SCENE, lambda n: iats.setdefault(n, IAT + 8 * len(iats)), patch, reader)
    assert len(patches) == 22 + len(edge.STATE_PROMOTIONS) + len(edge.BINK_PLANE_MAPS) + len(edge.CPU_LOCKS) + len(edge.CONSOLE_STORAGE_BRANCHES) and len(iats) == 2
    assert edge._pe(edge.STATE_PROMOTION_ENTRY[0]) in patches
    assert all(edge._pe(e) in patches for e, *_ in edge.CPU_LOCKS)
    print(f"{len(patches)} windows (9 entry + 12 retire + w2-10 promotion + 5 Bink maps + r225 CPU lock + {len(edge.CONSOLE_STORAGE_BRANCHES)} S1 console storage) match ELF and {len(images)} PE(s); no mutual overlap; {len(scene)} thunk bytes", flush=True)
    return scene, iats, patches


FIXTURE = r"""
#![allow(dead_code, unused_imports)]
mod vk_device {
    use anyhow::{Context, Result};
    use ash::{Device, Entry, Instance, vk};
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering};
    pub(crate) struct Vulkan { pub entry: Entry, pub inst: Instance, pub physical: vk::PhysicalDevice, pub dev: Device, pub family: u32 }
    pub(crate) static DEVICE: OnceLock<Vulkan> = OnceLock::new();
    static DESTROYED: AtomicBool = AtomicBool::new(false);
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
        assert!(DEVICE.set(Vulkan { entry, inst, physical, dev, family }).is_ok());
        sv_prim::register_fixture_device(|| {
            let v = DEVICE.get().expect("texture fixture device");
            assert!(!DESTROYED.load(Ordering::Acquire));
            (&v.inst, v.physical, &v.dev)
        });
        Ok(())
    }
    #[unsafe(no_mangle)]
    pub extern "system" fn fixture_init() -> u32 { init().map(|_| 1).unwrap_or_else(|e| { eprintln!("init: {e:#}"); 0 }) }
    #[unsafe(no_mangle)]
    pub extern "system" fn fixture_shutdown() {
        if let Some(v) = DEVICE.get().filter(|_| !DESTROYED.swap(true, Ordering::AcqRel)) { unsafe { v.dev.device_wait_idle().ok(); v.dev.destroy_device(None); v.inst.destroy_instance(None); } }
    }
}
#[path = "__EXPORTS__"]
mod startup_prim_exports;
use sv_prim::startup_prim_texfamily;
use startup_prim_texfamily::*;
use ash::vk;

fn initial_upload(_: usize, target: &std::sync::Arc<NativeImage>, source: usize, len: usize) -> anyhow::Result<()> {
    anyhow::ensure!(target.format == vk::Format::R16G16B16A16_SFLOAT && target.extent.height == 4 && len == 512);
    let pixels = unsafe { std::slice::from_raw_parts(source as *const u8, len) };
    anyhow::ensure!(pixels[0] == 0x37 && pixels[511] == 0xd1, "fixture upload refusal");
    Ok(())
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_arm_initial_upload() { register_initial_upload(initial_upload); }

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
pub extern "system" fn fixture_guard(tex: usize, aux: usize, token: usize, op: u32) -> i32 { txd_guard(tex, aux, token, op).unwrap_or(2) }
#[unsafe(no_mangle)]
pub extern "system" fn fixture_resolve_token(token: usize, out: *mut u64) -> u32 {
    match resolve_token(token) { Some((img, rec, bk, role, ..)) => unsafe { *out = img as u64; *out.add(1) = rec as u64; *out.add(2) = bk as u64; role as u32 + 1 }, None => 0 }
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_is_token(p: usize) -> u32 { is_token(p) as u32 }
#[unsafe(no_mangle)]
pub extern "system" fn fixture_release_guard(base: usize, rec: usize, token: usize) -> u32 { release_guard(base, rec, token) as u32 }
#[unsafe(no_mangle)]
pub extern "system" fn fixture_retire(base: usize, backing: usize) -> u32 { unsafe { skylinevice_prim_texfamily_retire(base, backing) } }

// CPU-only admission ABI fixture. No image, descriptor or Vulkan handle is fabricated.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn fixture_normalized_abi(image: usize, frame: *mut u64, selector: u32) -> u32 {
    unsafe {
        if selector != 7 || *frame.add(26) as usize != image + 0x0301_6321 ||
            *frame.add(4) != 0x5511223344 || *frame.add(5) != 0x6611223344 || *frame.add(6) != 0x7711223344 {
            return 2;
        }
        *frame.add(8) = 0x1234_5678_89AB_CDEF;
        1
    }
}
"""


def find_rlib(deps: Path, crate: str, features: set[str]) -> Path:
    candidates = []
    for rlib in deps.glob(f"lib{crate}-*.rlib"):
        if not rlib.is_file():
            continue
        fingerprint = deps.parent / ".fingerprint" / rlib.stem[3:] / f"lib-{crate}.json"
        try:
            enabled = set(json.loads(json.loads(fingerprint.read_text(encoding="utf-8"))["features"]))
        except FileNotFoundError:
            enabled = None  # An explicitly supplied deps directory may have been copied alone.
        if enabled is None or features <= enabled:
            candidates.append((enabled is not None, rlib))
    if not candidates or (len(candidates) > 1 and not any(known for known, _ in candidates)):
        raise FileNotFoundError(
            f"no unambiguous lib{crate}-*.rlib with features {sorted(features)} in {deps}"
        )
    # Prefer Cargo-confirmed features, then the newest build in this profile.
    return max(candidates, key=lambda pair: (pair[0], pair[1].stat().st_mtime_ns, pair[1].name))[1]


def fixture_rlibs() -> tuple[Path, Path, Path]:
    override = os.environ.get("SKYLINEVICE_TEXFAMILY_FIXTURE_DEPS")
    cargo_target = os.environ.get("CARGO_TARGET_DIR")
    if override:
        dirs = [Path(override)]
    elif cargo_target:
        dirs = [Path(cargo_target) / "release/deps"]
    else:
        targets = [ROOT / "target"]
        try:
            common = subprocess.check_output(
                ["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
                cwd=ROOT, stderr=subprocess.DEVNULL, text=True,
            ).strip()
        except (FileNotFoundError, subprocess.CalledProcessError):
            pass  # The fixture can also run from an exported source tree.
        else:
            common_git = Path(common)
            if common_git.name == ".git":
                targets.append(common_git.parent / "target")
        dirs = [target / layout for layout in ("wk-r21/release/deps", "release/deps", "arena-host/release/deps")
                for target in targets]

    errors = []
    for deps in dict.fromkeys(path.resolve() for path in dirs):
        try:
            return deps, find_rlib(deps, "ash", {"loaded", "debug"}), find_rlib(deps, "anyhow", {"std"})
        except FileNotFoundError as exc:
            errors.append(str(exc))
    raise FileNotFoundError(
        "Build the arena host in release mode, then set SKYLINEVICE_TEXFAMILY_FIXTURE_DEPS "
        "to its release/deps directory or CARGO_TARGET_DIR to its target root.\n"
        + "\n".join(errors)
    )


def compile_fixture():
    return build_code(ROOT, OUT, 'texfamily_fixture', FIXTURE.replace('__EXPORTS__', (ROOT / 'crates/skylinevice-arena-host/src/abi/startup_prim_exports.rs').as_posix()))

def execute(scene, iats, patches, dll_path, *, init_vulkan=True):
    dll = C.WinDLL(str(dll_path))
    dll.fixture_allocator.restype = C.c_size_t
    dll.fixture_set_heap.argtypes = [C.c_size_t, C.c_size_t]
    dll.fixture_info.argtypes = [C.c_size_t, C.c_size_t, C.c_void_p]
    dll.fixture_state.argtypes = [C.c_size_t, C.c_size_t, C.c_void_p]
    dll.fixture_backing.argtypes = [C.c_size_t, C.c_size_t, C.c_void_p]
    dll.fixture_is_token.argtypes = [C.c_size_t]
    dll.fixture_release_guard.argtypes = [C.c_size_t, C.c_size_t, C.c_size_t]
    dll.fixture_retire.argtypes = [C.c_size_t, C.c_size_t]
    dll.fixture_guard.argtypes = [C.c_size_t, C.c_size_t, C.c_size_t, C.c_uint32]
    dll.fixture_guard.restype = C.c_int32
    dll.fixture_resolve_token.argtypes = [C.c_size_t, C.c_void_p]
    dll.fixture_fail_alloc.argtypes = [C.c_uint32]
    bad = dll.fixture_pure()
    assert bad == 0, f"pure engine math mismatches: {bad:#x}"
    print("pure engine math (root bits, view normalisation, type bytes, bytes/element): pass", flush=True)
    if init_vulkan:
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
    free_export = k.GetProcAddress(dll._handle, b"skylinevice_prim_texfamily_free")
    assert free_export
    q(iats[edge.EXPORT_FREE], free_export)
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
    for elf, which, window, _, _, done in edge.RETIRES:
        rva, n = pe(elf), len(window) // 2
        put(rva, bytes.fromhex(window) + (bytes.fromhex("415f5d") if window == HEAD else b"") + b"\xb8" + struct.pack("<I", STOCK_MARK | 0x10 | which) + b"\xc3")
        put(rva, b"\xe9" + struct.pack("<i", patches[rva] - rva - 5))
        if done is not None:  # DONE continuation (stock tail the guard jumps to)
            put(pe(done[1]), b"\xb8" + struct.pack("<I", STOCK_MARK | 0x20 | which) + b"\xc3")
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
    assert veh
    dll._fixture_veh = (veh, handler)  # ctypes callback must outlive execute()
    put(WORK + 0x2F0, b"\xb8\xad\xde\x00\x00\xc3")
    # Synthetic retail callers live in ELF text (08000000, unused here): the
    # integrated owner admits only retail return words (census owner rule).
    codepos = [pe(0x0800_0000)]

    def call(elf, regs, stack=(), ret_elf=None, host=False, rejoin=b""):
        a = WORK + 0x400 if host else codepos[0]
        if ret_elf is not None:
            # place the stub so its CALL returns exactly to ELF `ret_elf`
            body = 31 + 15 * len(stack) + 10 * (6 + ("rbx" in regs) + sum(k in regs for k in EXTRA))
            a = pe(ret_elf) - body - 5
        # push rbp; mov rbp,rsp; sub rsp,0x600; save rbx,r12-r15 (windows hold inlined stock instructions)
        code = bytearray(b"\x55\x48\x89\xe5\x48\x81\xec\x00\x06\x00\x00\x48\x89\x5d\xf8\x4c\x89\x65\xf0\x4c\x89\x6d\xe8\x4c\x89\x75\xe0\x4c\x89\x7d\xd8")
        for i, v in enumerate(stack):
            code += b"\x48\xb8" + struct.pack("<Q", v) + b"\x48\x89\x44\x24" + bytes([8 * i])
        for name, op in (("rdi", b"\x48\xbf"), ("rsi", b"\x48\xbe"), ("rdx", b"\x48\xba"), ("rcx", b"\x48\xb9"), ("r8", b"\x49\xb8"), ("r9", b"\x49\xb9")):
            code += op + struct.pack("<Q", regs.get(name, 0))
        if "rbx" in regs:
            code += b"\x48\xbb" + struct.pack("<Q", regs["rbx"])
        for name, op in EXTRA.items():
            if name in regs:
                code += op + struct.pack("<Q", regs[name])
        if ret_elf is not None:
            assert a + len(code) + 5 == pe(ret_elf), "stub layout"
        code += b"\xe8" + struct.pack("<i", pe(elf) - (a + len(code)) - 5) + rejoin + b"\x48\x8b\x5d\xf8\x4c\x8b\x65\xf0\x4c\x8b\x6d\xe8\x4c\x8b\x75\xe0\x4c\x8b\x7d\xd8\xc9\xc3"
        put(a, code)
        if ret_elf is None and not host:
            codepos[0] = (a + len(code) + 0x20) & ~0xF
        return C.CFUNCTYPE(C.c_uint64)(base + a)()
    return dll, k, base, G, put, q, u8, u16, u32, u64, call, traps, STOCK_MARK, heap


def run_bink_mapper_machine_code(env, iats, patches):
    _, _, base, _, put, q, _, _, _, _, call, traps, _, _ = env
    # The export observer executes in the actual thunk's SysV ABI. Distinct
    # RCX/RDX/R8/R14/RSP values expose swapped register/spill marshalling.
    data = WORK + 0x1700
    saved = C.c_uint64.from_address(base + iats[edge.EXPORT]).value
    observer = WORK + 0x1800
    # Store args image/frame/which/movie/set, copy saved RDI, supply result RAX
    # via the same spill slot as the Rust owner. Status load is fixture-selected.
    put(observer, bytes.fromhex(
        '48b8') + struct.pack('<Q', base + data) + bytes.fromhex(
        '4889384889700848895010488948184c894020488b4e2048894828'
        '48c74640785634128b4030c3'))
    stock = pe(edge.sym('UiTextureMapTarget'))
    # Return the original call's return word as the stock marker.
    put(stock, bytes.fromhex('488b0424c3'))
    q(iats[edge.EXPORT], base + observer)
    try:
        for plane, (elf, _) in enumerate(edge.BINK_PLANE_MAPS):
            site = pe(elf)
            # Call an equivalent isolated wrapper: CALL thunk, RET.
            put(site, b'\xe8' + struct.pack('<i', patches[site] - site - 5) + b'\xc3')
            regs = dict(rdi=0x7890, rcx=0x67, rdx=0x34, r8=0x98, rbx=0x112233, r14=0x778899)
            for status, value in [(0, base + site + 5), (1, 0x12345678)]:
                put(data + 0x30, struct.pack('<I', status))
                assert call(elf, regs) == value
                values = (C.c_uint64 * 6).from_address(base + data)
                assert values[0] == base and values[1] != 0
                assert tuple(values[2:]) == (9 + plane, 0x112233, 0x778899, 0x7890)
        assert not traps
    finally:
        q(iats[edge.EXPORT], saved)
    print('Bink mapper: all five emitted thunks marshal movie/set/map and preserve stock return', flush=True)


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
    # The normalized helper must return a token, not a record, and the original
    # caller's store must publish it in the exact inline cell at 03006321.
    put(REQ, struct.pack("<IIIIIIBBB", 2, 0, 9, 0, 1, 0, 0, 0, 28) + b"\0")
    norm_regs = dict(rdi=b1, rsi=B(REQ), rdx=0, rbx=inline)
    assert call(0x01BCADB0, norm_regs) == MARK | 7, "unrelated caller must replay"
    assert call(0x01BCADB0, dict(norm_regs, rdi=B(DESC)), ret_elf=0x03006321) == MARK | 7, "legacy backing must replay"
    assert call(0x01BCADB0, dict(norm_regs, rdx=1), ret_elf=0x03006321) == 0xDEAD
    assert len(traps) == 1 and u64(inline - base + 24) == tok
    traps.clear()
    store = bytes.fromhex("488943184885c0")  # actual MOV / TEST at 03006321
    assert call(0x01BCADB0, norm_regs, ret_elf=0x03006321, rejoin=store) == tok
    assert call(0x01BCBABA, dict(rdi=inline)) == MARK | 0x22
    assert not dll.fixture_info(base, inline, info)
    q(inline - base + 24, 0)  # stock release-tail store; executed in run_chain_cases
    rebuilt = call(0x01BCADB0, norm_regs, ret_elf=0x03006321, rejoin=store)
    assert rebuilt == u64(inline - base + 24) and dll.fixture_is_token(rebuilt) == 1
    assert dll.fixture_info(base, inline, info) == 1 and info[2] == (9 << 16 | 1 << 48)
    print("01BCADB0: emitted native reuse/rebuild, stock publication, foreign replay, and reject", flush=True)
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
    cfg = 0x0B02_0000
    put(cfg, bytes(0x25))
    cfg_args = dict(rdi=0, rsi=B(DESC), rdx=1, rcx=B(cfg), r8=8, r9=0)
    empty_cfg_backing = call(0x01BCBCD0, cfg_args, (0, 0))
    assert empty_cfg_backing >= base + heap and empty_cfg_backing != MARK | 5
    assert dll.fixture_retire(base, empty_cfg_backing) == 1
    for offset in (0, 16):
        q(cfg + offset, B(CLR))
        assert call(0x01BCBCD0, cfg_args, (0, 0)) == MARK | 5, "initial/explicit data must replay stock"
        q(cfg + offset, 0)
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


def run_retire_cases(env):
    dll, k, base, G, put, q, u8, u16, u32, u64, call, traps, MARK, heap = env
    B = lambda r: base + r
    DESC, CLR, REQ = 0x0B10_0000, 0x0B10_0100, 0x0B10_0200
    desc = lambda w, h, cnt, kind, fmt, mips, f11=0, f13=0: struct.pack("<HHHBBBBBHB", w, h, cnt, kind, fmt, 0, 0, mips, f11, f13)
    put(DESC, desc(64, 64, 1, 1, 28, 3))
    put(DESC + 0x40, desc(64, 64, 1, 1, 20, 1, 1, 2))
    put(CLR, struct.pack("<4f", 0, 0, 0, 1))
    info = (C.c_uint64 * 8)()
    b = call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC), rdx=1, rcx=0, r8=0x8, r9=0), (0, 0))
    inline = u64(b - base + 40)
    tok = u64(inline - base + 24)
    assert dll.fixture_is_token(tok) == 1
    out = (C.c_uint64 * 4)()
    assert dll.fixture_resolve_token(tok, out) == 1 and out[1] == inline and out[2] == b and out[0] == base, list(out)
    # reader guard (op 0): token-only and (backing, record) -> 1 (focused trap in the thunk); mismatch -> -1
    assert dll.fixture_guard(0, 0, tok, 0) == 1 and dll.fixture_guard(b, inline, tok, 0) == 1
    assert dll.fixture_guard(b + 8, inline, tok, 0) == -1 and dll.fixture_guard(b, inline + 8, tok, 0) == -1
    assert dll.fixture_guard(b, inline, 0x0B10_0300, 0) == 2, "unowned word falls through to the txd/stock rules"
    # depth + colour records and the sampled-view record, freed through the three sized-free entries
    db = call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC + 0x40), rdx=1, rcx=0, r8=0x20, r9=0), (B(CLR), 0))
    put(REQ, struct.pack("<IIIB", 0, 0, 1, 20) + b"\x01\x00\x00")
    dv = call(0x01BCA250, dict(rdi=db, rsi=B(REQ), rdx=0))
    put(REQ, struct.pack("<IIIB", 2, 0, 1, 0) + b"\0\0\0")
    cv = call(0x01BC71C0, dict(rdi=b, rsi=B(REQ), rdx=0))
    put(REQ, struct.pack("<IIIB", 0, 0, 1, 28) + b"\0\0\0")
    sv = call(0x01BCA490, dict(rdi=b, rsi=B(REQ), rdx=0))
    for rec in (dv, cv, sv):
        assert rec >= base + heap and dll.fixture_info(base, rec, info) != 0, hex(rec)
    assert call(0x03645520, dict(rdi=dv)) == MARK | 0x10 and dll.fixture_info(base, dv, info) == 0
    assert call(0x0306AA20, dict(rdi=cv)) == MARK | 0x10 and dll.fixture_info(base, cv, info) == 0
    assert call(0x003A4C90, dict(rdi=sv)) == MARK | 0x10 and dll.fixture_info(base, sv, info) == 0
    assert call(0x003A4C90, dict(rdi=0x0B10_0400)) == MARK | 0x10, "unknown pointer: replay only"
    assert dll.fixture_backing(base, b, out) == 1 and dll.fixture_backing(base, db, out) == 1, "records die before backings"
    # backing destructor: txd release guard (op 1) retires the inline view and the backing, then
    # the stale token is recognised (-1) and never reaches a stock T# read
    assert dll.fixture_guard(b, inline, tok, 1) == 1
    assert dll.fixture_backing(base, b, out) == 0 and dll.fixture_info(base, inline, info) == 0
    assert dll.fixture_guard(b, inline, tok, 0) == -1 and dll.fixture_guard(0, 0, tok, 0) == -1
    assert dll.fixture_guard(b, inline, tok, 1) == 1, "destructor after an earlier retire skips the pool release"
    # 002F2630 entry cut (every route of the shared backing destructor body) retires the backing and
    # its records before the stock body runs
    assert call(0x002F2630, dict(rdi=db)) == MARK | 0x11
    assert dll.fixture_backing(base, db, out) == 0 and dll.fixture_info(base, db, info) == 0
    dll.fixture_retire(base, 0)
    assert not traps, traps
    print("retire cuts 003A4C90/03645520/0306AA20/002F2630 + txd guard op 0/1 (resolve_token, stale = -1): pass", flush=True)


def run_gap_cases(env):
    """Retirement gaps: backing without inline view, direct-free routes, inlined body copies, the
    inline-view destructor tail and the 01BCBAB0 release."""
    dll, k, base, G, put, q, u8, u16, u32, u64, call, traps, MARK, heap = env
    B = lambda r: base + r
    DESC, CLR, REQ = 0x0B20_0000, 0x0B20_0100, 0x0B20_0200
    put(DESC, struct.pack("<HHHBBBBBHB", 64, 64, 1, 1, 28, 0, 0, 3, 0, 0))
    info, out = (C.c_uint64 * 8)(), (C.c_uint64 * 4)()
    # (1) backing WITHOUT inline view (flags 0): complete destructor / direct body callers retire it
    b0 = call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC), rdx=1, rcx=0, r8=0x0, r9=0), (0, 0))
    assert b0 >= base + heap and u64(b0 - base + 40) == 0, "no inline view"
    assert dll.fixture_backing(base, b0, out) == 1
    assert call(0x002F2630, dict(rdi=b0)) == MARK | 0x11
    assert dll.fixture_backing(base, b0, out) == 0 and dll.fixture_state(base, b0, C.byref(C.c_uint32())) == 0
    assert call(0x002F2630, dict(rdi=0x0B20_0900)) == MARK | 0x11, "unknown object: replay only"
    # (2) the five inlined copies of the body retire through their own object register
    for elf, reg in ((0x002EF2FB, "r14"), (0x002EF718, "r15"), (0x00C8E5C8, "r15"), (0x00C94B85, "r14"), (0x0626D2B1, "rbx")):
        b = call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC), rdx=1, rcx=0, r8=0x8, r9=0), (0, 0))
        inline = u64(b - base + 40)
        assert dll.fixture_backing(base, b, out) == 1 and dll.fixture_info(base, inline, info) == 1
        assert call(elf, {reg: b}) == MARK | 0x11, hex(elf)
        assert dll.fixture_backing(base, b, out) == 0 and dll.fixture_info(base, inline, info) == 0, hex(elf)
    # (3) inline-view destructor tail (002F2738+): flag byte +0x11 bit 1 selects slot 1 (the 003A4C90
    # sized free, cut above), the record header is guest data, and the token word is only ever
    # compared against the stock pools by 002F267E, which `txd_guard` answers first.
    b = call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC), rdx=1, rcx=0, r8=0x8, r9=0), (0, 0))
    inline = u64(b - base + 40)
    tok = u64(inline - base + 24)
    assert u8(inline - base + 17) & 2, "002F2738 takes the slot-1 arm"
    assert call(0x002F2630, dict(rdi=b)) == MARK | 0x11          # cut runs before the body
    assert dll.fixture_guard(b, inline, tok, 1) == 1, "002F267E: retired token -> skip pool release"
    assert dll.fixture_guard(0, 0, tok, 0) == -1, "reads of a retired token never reach a T# read"
    assert call(0x003A4C90, dict(rdi=inline)) == MARK | 0x10, "slot-1 free of the (already retired) record"
    # (4) 01BCBAB0: a re-initialised record whose +0x18 is a native token skips the pool release
    b = call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC), rdx=1, rcx=0, r8=0x8, r9=0), (0, 0))
    put(REQ, struct.pack("<IIIIIIBBB", 0, 1, 2, 0, 1, 0, 0, 0, 0) + b"\0")
    sv = call(0x01BCA490, dict(rdi=b, rsi=B(REQ), rdx=0))
    tok = u64(sv - base + 24)
    assert dll.fixture_is_token(tok) == 1 and dll.fixture_info(base, sv, info) == 1
    assert dll.fixture_release_guard(base, sv + 8, tok) == 0, "token owned by another record"
    assert call(0x01BCBABA, dict(rdi=sv)) == MARK | 0x22, "native token: DONE jumps to the stock tail"
    assert dll.fixture_info(base, sv, info) == 0 and dll.fixture_backing(base, b, out) == 1, "record retired, backing kept"
    assert call(0x01BCBABA, dict(rdi=sv)) == MARK | 0x22, "retired token word is still skipped"
    q(sv - base + 24, 0x0B20_0500)  # a console pool descriptor word
    assert call(0x01BCBABA, dict(rdi=sv)) == MARK | 0x12, "stock word replays the stock release"
    q(sv - base + 24, 0)
    assert call(0x01BCBABA, dict(rdi=sv)) == MARK | 0x12, "empty word replays stock"
    # drainB: the inlined releases use R12 and R13, not the formal RDI argument.
    for elf, reg in ((0x00C890B5, "r12"), (0x00C94B92, "r13")):
        view = call(0x01BCA490, dict(rdi=b, rsi=B(REQ), rdx=0))
        token = u64(view - base + 24)
        assert dll.fixture_is_token(token) == 1 and dll.fixture_info(base, view, info) == 1
        assert call(elf, dict(rdi=sv, **{reg: view})) == MARK | 0x22
        assert dll.fixture_info(base, view, info) == 0 and dll.fixture_backing(base, b, out) == 1
        assert call(elf, dict(rdi=sv, **{reg: view})) == MARK | 0x22, "retired token before stock clear"
        q(view - base + 24, 0x0B20_0500)
        assert call(elf, dict(rdi=sv, **{reg: view})) == MARK | 0x12, "stock descriptor word"
        q(view - base + 24, 0)
        assert call(elf, dict(rdi=sv, **{reg: view})) == MARK | 0x12, "null descriptor word"
    dll.fixture_retire(base, 0)
    assert not traps, traps
    print("gap cuts: no-inline-view backing, 5 inlined body copies, unknown object replay, inline-view dtor tail contract, 01BCBAB0 token skip: pass", flush=True)


REG = {"rax": 0, "rcx": 1, "rdx": 2, "rbx": 3, "rbp": 5, "rsi": 6, "rdi": 7, "r8": 8, "r9": 9, "r12": 12, "r13": 13, "r14": 14, "r15": 15}
SAVED = ("rbx", "rbp", "rsi", "r12", "r13", "r14", "r15")  # callee-saved in the stock contract


def run_chain_cases(env, patches, read_elf):
    """Chained thunks in 01BCBAB0: the raw-view hook's entry window (01BCBAB0..B8, retire thunk of
    attach_ps5_prim_rawview) replays into 01BCBAB8 `push rbx; push rax`, then the texfamily cut
    (01BCBABA..C4). Both emitted thunks run against a byte-exact stock function body; every outcome is
    compared register-for-register with the same body unpatched at another address."""
    import installers.prim.attach_ps5_prim_rawview as raw
    dll, k, base, G, put, q, u8, u16, u32, u64, call, traps, MARK, heap = env
    B = lambda r: base + r
    FN, MODEL = pe(0x01BCBAB0), 0x0C00_0000
    head, tail = read_elf(FN, 0x1A), read_elf(pe(0x01BCBB6B), 0x13)
    assert head.hex() == "554889e54157415653504c8b77184889fb4d85f60f84a1000000", head.hex()
    assert tail.hex() == "48c7431800000000" + "4883c4085b415e415f5dc3", tail.hex()
    assert pe(0x01BCBB6B) - FN == 0xBB and pe(0x01BCBABA) - FN == 0xA and pe(0x01BCBAC4) - FN == 0x14

    def layout(at):  # stock body: B0..CA head, rest arm (marks cell, clobbers rax/rcx) at CA, tail at BB6B
        rest = b"\xff\x05" + struct.pack("<i", (at + 0x80) - (at + 0x1A + 6)) + b"\xb8\x34\x12\x00\x00\x48\xc7\xc1\x77\x00\x00\x00"
        rest += b"\xe9" + struct.pack("<i", (at + 0xBB) - (at + 0x1A + len(rest) + 5))
        put(at, head + rest)
        put(at + 0x80, b"\0" * 8)
        put(at + 0xBB, tail)
    layout(FN)
    layout(MODEL)
    # rawview retire thunk, emitted by its installer, with a sysv stub as the native `retire` export
    STUB, SIAT, CELL, RAWT = WORK + 0x2000, WORK + 0x2100, WORK + 0x2200, WORK + 0x3000
    # eax = [status]; inc [count]; [last_rsi] = rsi; [last_rdi] = rdi; ret
    stub = b"\x8b\x05" + struct.pack("<i", CELL - (STUB + 6))
    stub += b"\xff\x05" + struct.pack("<i", CELL + 8 - (STUB + len(stub) + 6))
    stub += b"\x48\x89\x35" + struct.pack("<i", CELL + 16 - (STUB + len(stub) + 7))
    stub += b"\x48\x89\x3d" + struct.pack("<i", CELL + 24 - (STUB + len(stub) + 7)) + b"\xc3"
    put(STUB, stub)
    q(SIAT, B(STUB))
    thunk = raw.retire_thunk(RAWT, FN, {"retire": SIAT})
    assert len(thunk) < 0x1000
    put(RAWT, bytes(thunk))
    put(FN, b"\xe9" + struct.pack("<i", RAWT - FN - 5) + b"\x90" * 3)           # raw-view window
    put(FN + 0xA, b"\xe9" + struct.pack("<i", patches[FN + 0xA] - (FN + 0xA) - 5) + b"\x90" * 5)  # texfamily cut
    # harness: save the Windows-callee-saved set, load sentinels, call, capture, restore
    CODE, RES = WORK + 0x2400, WORK + 0x2800
    sent = {r: 0x1100_0000_0000_0000 * (1 + i % 7) + 0x0123_4567_0000 + i for i, r in enumerate(REG)}

    def harness(fn, rec):
        c = bytearray()

        def mov_imm(r, v):
            c.extend(bytes([0x48 | (r >= 8), 0xB8 + (r & 7)]) + struct.pack("<Q", v))

        def store(r, slot):
            c.extend(bytes([0x48 | 4 * (r >= 8), 0x89, 0x05 | ((r & 7) << 3)]) + struct.pack("<i", RES + 8 * slot - (CODE + len(c) + 7)))
        for r in (5, 3, 12, 13, 14, 15, 6, 7):
            c.extend(bytes([0x41, 0x50 + (r & 7)]) if r >= 8 else bytes([0x50 + r]))
        c.extend(b"\x48\x83\xec\x08")
        for n, r in REG.items():
            mov_imm(r, rec if n == "rdi" else sent[n])
        c.extend(b"\x48\x89\xe0")        # mov rax, rsp
        store(0, 20)                     # rsp before call
        mov_imm(0, sent["rax"])
        c.extend(b"\xe8" + struct.pack("<i", fn - (CODE + len(c)) - 5))
        for i, n in enumerate(REG):
            store(REG[n], i)
        c.extend(b"\x48\x89\xe0")
        store(0, 21)                     # rsp after call
        c.extend(b"\x48\x83\xc4\x08")
        for r in (7, 6, 15, 14, 13, 12, 3, 5):
            c.extend(bytes([0x41, 0x58 + (r & 7)]) if r >= 8 else bytes([0x58 + r]))
        c.extend(b"\xc3")
        put(CODE, c)
        return C.CFUNCTYPE(C.c_uint64)(base + CODE)

    def run(fn, rec, word, status, cell_of):
        q(rec + 0x18, word)
        put(CELL, struct.pack("<IIQQ", status, 0, 0, 0))
        put(cell_of, b"\0" * 8)
        harness(fn, B(rec))()
        res = {n: u64(RES + 8 * i) for i, n in enumerate(REG)}
        assert u64(RES + 8 * 20) == u64(RES + 8 * 21), "rsp not restored"
        for n in SAVED:
            assert res[n] == sent[n], (n, hex(res[n]))
        assert res["rdi"] == B(rec) and res["rdx"] == sent["rdx"]
        return res, u32(cell_of), u32(CELL + 8), u64(CELL + 16), u64(rec + 0x18)
    REC, POOL = 0x0B30_0000, 0x0B30_0500
    put(REC, b"\0" * 0x40)
    # (A) stock records: word 0 and a console pool word, raw-view stub status 0 and 1 (owned view)
    for word, rest in ((0, 0), (B(POOL), 1)):
        for status in (0, 1):
            got = run(FN, REC, word, status, FN + 0x80)
            want = run(MODEL, REC, word, 0, MODEL + 0x80)
            assert got[0] == want[0] and got[1] == want[1] == rest and got[4] == want[4], (word, status, got, want)
            assert got[2] == 1 and got[3] == B(REC), "raw-view retire runs once on the record, before the texfamily cut"
    print("chain: stock word 0 / pool word x raw-view status 0/1 -> both thunks replay stock, registers+stack+return match", flush=True)
    # (B) native texfamily token: record descriptor of a sampled view of a native backing
    DESC, RQ = 0x0B30_1000, 0x0B30_1100
    put(DESC, struct.pack("<HHHBBBBBHB", 64, 64, 1, 1, 28, 0, 0, 3, 0, 0))
    b = call(0x01BCBCD0, dict(rdi=0, rsi=B(DESC), rdx=1, rcx=0, r8=0x8, r9=0), (0, 0))
    put(RQ, struct.pack("<IIIIIIBBB", 0, 1, 2, 0, 1, 0, 0, 0, 0) + b"\0")
    info, out = (C.c_uint64 * 8)(), (C.c_uint64 * 4)()
    want = run(MODEL, REC, 0, 0, MODEL + 0x80)   # stock tail with the word already clear
    sv = call(0x01BCA490, dict(rdi=b, rsi=B(RQ), rdx=0))
    tok = u64(sv - base + 24)
    assert dll.fixture_is_token(tok) == 1 and dll.fixture_info(base, sv, info) == 1
    rec = sv - base
    for live in (True, False):                   # live token, then the retired token word
        got = run(FN, rec, tok, 0, FN + 0x80)
        assert {n: v for n, v in got[0].items() if n != "rdi"} == {n: v for n, v in want[0].items() if n != "rdi"} and got[1] == 0 and got[4] == 0, ("token: pool release skipped, [+0x18] cleared, stock tail regs", {n: (hex(got[0][n]), hex(want[0][n])) for n in REG if got[0][n] != want[0][n]}, got[1:], want[1:])
        assert got[2] == 1 and got[3] == sv
        assert dll.fixture_info(base, sv, info) == 0 and dll.fixture_backing(base, b, out) == 1, "record retired, backing kept"
    print("chain: live and retired texfamily token -> pool release skipped to 01BCBB6B, tail+registers match stock tail", flush=True)
    # (C) native raw-view view: retire stub reports 1; its +0x18 is not a texfamily token -> stock release
    for word in (0, B(POOL)):
        got = run(FN, REC, word, 1, FN + 0x80)
        want = run(MODEL, REC, word, 0, MODEL + 0x80)
        assert got[0] == want[0] and got[1] == want[1] and got[4] == want[4] == 0 and got[2] == 1, (word, got, want)
    dll.fixture_retire(base, 0)
    assert not traps, traps
    print("chain: native raw-view view (status 1) then texfamily replay -> stock continuation exact", flush=True)


def run_normalized_cpu(env, iats):
    dll, k, base, _, _, q, _, _, _, u64, call, traps, mark, _ = env
    rec = 0x0B00_0100
    regs = dict(rdi=0x5511223344, rsi=0x6611223344, rdx=0x7711223344, rbx=base + rec)
    # Real Rust bridge: admitted caller with foreign backing, and unrelated caller.
    assert call(0x01BCADB0, regs, ret_elf=0x03006321) == mark | 7
    # The unrelated route reads the request type at RSI+0x19 to select
    # the stock descriptor pool. Only the ABI mock accepts sentinel RSI.
    request = 0x0B00_0200
    q(request + 0x18, 0)
    assert call(0x01BCADB0, dict(regs, rsi=base + request)) == mark | 7
    mock = k.GetProcAddress(dll._handle, b"fixture_normalized_abi")
    assert mock
    q(iats[edge.EXPORT], mock)
    sentinel = 0x1234567889ABCDEF
    assert call(0x01BCADB0, regs, ret_elf=0x03006321, rejoin=bytes.fromhex("488943184885c0")) == sentinel
    assert u64(rec + 24) == sentinel
    assert call(0x01BCADB0, dict(regs, rdx=0), ret_elf=0x03006321) == 0xDEAD
    assert len(traps) == 1 and u64(rec + 24) == sentinel
    print("normalized x64: real stock replay; mocked ABI success, original publication and reject", flush=True)


def run_initial_data(env):
    dll, _, base, g, put, q, _, _, _, u64, call, _, mark, heap = env
    slot = g(0x0D42BEC0)
    desc, cfg, pixels = 0x0B00_0000, 0x0B00_0100, 0x0B00_0200
    put(g(0x0D42BCBC), struct.pack("<I", 3))
    put(desc, struct.pack("<HHHBBBBBHB", 16, 4, 1, 1, 0x0A, 0, 0, 1, 0, 0))
    put(cfg, struct.pack("<QQQ", base + pixels, 512, 0))
    put(pixels, b"\x37" + bytes(510) + b"\xd1")
    regs = dict(rdi=0, rsi=base + desc, rdx=0, rcx=base + cfg, r8=8)
    dll.fixture_arm_initial_upload()
    # The exact stock RIP-relative global store at the return, not a second store in Rust.
    publish = bytes.fromhex("488905373a7d09")
    assert call(0x01BCBCD0, regs, (0, 0)) == mark | 5
    first = call(0x01BCBCD0, regs, (0, 0), ret_elf=0x03C5847E, rejoin=b"\x90" * 4 + publish)
    assert first >= base + heap and first == u64(slot)
    assert u64(first - base + 0x18) == 0
    token = u64(first - base + 0x78)
    assert dll.fixture_is_token(token) == 1
    assert call(0x01BCBCD0, regs, (0, first), ret_elf=0x03C5847E) == first
    assert token != u64(first - base + 0x78)
    assert call(0x002F2630, dict(rdi=first)) == mark | 0x11
    assert dll.fixture_backing(base, first, (C.c_uint64 * 2)()) == 0
    q(cfg + 0x10, base + pixels)  # borrowed is not a CPU payload
    assert call(0x01BCBCD0, regs, (0, 0), ret_elf=0x03C5847E) == mark | 5
    q(cfg + 0x10, 0)
    put(pixels + 511, b"\x00")
    assert call(0x01BCBCD0, regs, (0, 0), ret_elf=0x03C5847E, rejoin=b"\x90" * 4 + publish) == 0
    assert u64(slot) == 0  # same NULL publication and source cleanup continuation as stock


def run_borrowed_cfg(env):
    _, _, base, _, put, _, _, _, _, _, call, traps, mark, _ = env
    desc, cfg, source = 0x0B00_0000, 0x0B00_0100, 0x0B00_0200
    # Valid shape deliberately admissible on the generic immediate-image arm.
    put(desc, struct.pack("<HHHBBBBBHB", 16, 4, 1, 1, 0x0A, 0, 0, 1, 0, 0))
    regs = dict(rdi=0, rsi=base + desc, rdx=2, rcx=base + cfg, r8=0x108, r9=1)
    before = len(traps)
    for pointer in (0, base + source):
        put(cfg, struct.pack("<QQQQQ", 0, 0, pointer, 512, 0))
        for ret in (0x03005995, 0x03FB04DF, 0x081A249D, 0x08D4E9FD):
            assert call(0x01BCBCD0, regs, (0, 0), ret_elf=ret) == mark | 5
    assert len(traps) == before


def main():
    args = sys.argv[1:]
    cpu_only = "--cpu-only" in args
    bink_only = "--bink-mapper-only" in args
    if cpu_only:
        args.remove("--cpu-only")
    if bink_only:
        args.remove("--bink-mapper-only")
    elf, baseline, *staged = args
    scene, iats, patches = preflight(elf, [baseline, *staged])
    dll = compile_fixture()
    env = execute(scene, iats, patches, dll, init_vulkan=not (cpu_only or bink_only))
    run_bink_mapper_machine_code(env, iats, patches)
    if bink_only:
        return
    run_borrowed_cfg(env)
    if cpu_only:
        run_normalized_cpu(env, iats)
        return
    run_initial_data(env)
    run_cases(env)
    run_retire_cases(env)
    run_gap_cases(env)
    run_chain_cases(env, patches, readers(Path(elf).read_bytes(), Path(baseline).read_bytes())[0])
    env[0].fixture_shutdown()
    print("texfamily: all checks passed", flush=True)


if __name__ == "__main__":
    main()
