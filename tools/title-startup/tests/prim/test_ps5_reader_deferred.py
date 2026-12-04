"""Original-ELF census, PE preflight, and Windows x64/RTX depth fixture."""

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


import argparse
import collections
import ctypes as C
import mmap
from pathlib import Path
import struct
import subprocess
import tempfile

import capstone
import installers.prim.attach_ps5_reader_deferred as mod
from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes

ROOT = _SV_ROOT
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
DEPS = ROOT / 'target/arena-host/release/deps'
OUT = ROOT / 'target/wk-reader-deferred2'
PE = lambda va: va + 0x10000
I32 = struct.Struct('<i')
U64 = struct.Struct('<Q')
PACKETS = {0x08F690E0: 'CX', 0x08F690D0: 'SH', 0x08F690F0: 'UC'}


def preflight():
    OUT.mkdir(parents=True, exist_ok=True)
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    packet_rows = []
    with ELF.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        for va, raw in mod.WINDOWS + mod.ANCHORS:
            assert elf_bytes(elf, va, len(raw) // 2).hex() == raw, hex(va)
        checked = 0
        for start, end in [(0x227e0, 0x4fa02), (0x8534f70, 0x85359f2)]:
            inst = list(md.disasm(elf_bytes(elf, start, end - start), start))
            assert inst[-1].address + inst[-1].size == end
            checked += len(inst)
            ips = {i.address for i in inst}
            spans = [(va, va + len(raw) // 2) for va, raw in mod.WINDOWS if start <= va < end]
            assert all(lo in ips and hi in ips for lo, hi in spans)
            for i in inst:
                if i.mnemonic != 'call' and not i.mnemonic.startswith('j'):
                    continue
                if not i.op_str.startswith('0x'):
                    continue
                target = int(i.op_str, 16)
                assert not any(lo < target < hi for lo, hi in spans)
                if start == 0x227e0 and i.mnemonic == 'call' and target in PACKETS:
                    packet_rows.append((i.address, i.bytes.hex(), target))
    assert len(packet_rows) == 33
    assert collections.Counter(PACKETS[t] for _, _, t in packet_rows) == {'CX': 18, 'SH': 6, 'UC': 9}
    for stage in ('ps5-boot-current', 'ps5-boot-native-menu-regular-ui-smh-pe'):
        with (ROOT / 'target' / stage / 'retail.exe').open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            read = lambda r, n: pe_bytes(pe, r, n)
            for va, raw, _ in packet_rows:
                assert read(PE(va), 5).hex() == raw, (stage, hex(va))
            def apply(rd):
                scene, patches = bytearray(), []
                iat = lambda n: 0x30000000 + 8 * mod.EXPORTS.index(n)
                return mod.install_reader_deferred(scene, 0x20000000, iat, lambda *p: patches.append(p), rd)
            assert apply(read) == len(mod.WINDOWS)
            for va, _ in mod.WINDOWS + mod.ANCHORS:
                def corrupt(r, n):
                    buf = bytearray(read(r, n))
                    if r == PE(va):
                        buf[0] ^= 0x80
                    return bytes(buf)
                try:
                    apply(corrupt)
                except ValueError:
                    pass
                else:
                    raise AssertionError(f'corrupt byte at {va:#x} admitted')
        print(f'{stage}: all {len(packet_rows)} calls, {len(mod.WINDOWS)} cut windows and {len(mod.ANCHORS)} anchors match; corruption rejected')
    with (OUT / 'packet-census.tsv').open('w', encoding='utf8', newline='\n') as f:
        print('elf_va\tbytes\ttarget_va\tpacket\tempty_list\tmenu_frame', file=f)
        for va, raw, target in packet_rows:
            print(f'{va:08X}\t{raw}\t{target:08X}\t{PACKETS[target]}\texcluded (count=0)\tconditional; admitted opcode unobserved', file=f)
    print(f'ELF: {checked} instructions, 33 indirect register packets, no direct interior branch', flush=True)


FIXTURE = '''
use chokes::startup_reader_deferred::{FrameIdentity, record_on_frame};
use startup_frame_commands::FrameCommands;
thread_local! {
    static FRAME: std::cell::RefCell<Option<(FrameCommands, FrameIdentity)>> = const { std::cell::RefCell::new(None) };
    static LIVE_TLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0x567890) };
    static OPEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
static FRAME_IMAGE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn deferred_recorder(image: usize, ctx: usize, work: &mut dyn FnMut(&mut Recording<'_>) -> Result<()>) -> Result<bool> {
    if ctx == 0x123458 && image == FRAME_IMAGE.load(std::sync::atomic::Ordering::Relaxed) {
        return Ok(false); // fixture's explicitly stock context
    }
    let device = GPU.lock().unwrap().as_ref().context("gpu")?.device.clone();
    FRAME.with_borrow_mut(|frame| {
        let (commands, identity) = frame.as_mut().context("inactive fixture frame")?;
        record_on_frame(commands, &device, *identity, image, ctx, LIVE_TLS.get(), 0x123450, OPEN.get(), work)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_deferred_begin(image: usize) -> u32 {
    let run = || -> Result<()> {
        let mut gpu = GPU.lock().unwrap();
        let gpu = gpu.as_mut().context("gpu")?;
        let family = unsafe { gpu.instance.get_physical_device_queue_family_properties(gpu.physical) }
            .iter().position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS)).unwrap() as u32;
        let mut frames = unsafe { FrameCommands::new(&gpu.device, gpu.queue, family)? };
        let current = frames.begin(0)?.context("begin")?;
        FRAME.set(Some((frames, FrameIdentity::new(image, 0x567890, 0x123450, current.key()))));
        Ok(())
    };
    run().map_or_else(|e| { eprintln!("{e:#}"); 1 }, |_| 0)
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_deferred_state(state: u32) {
    LIVE_TLS.set(if state == 1 { 0x567898 } else { 0x567890 });
    OPEN.set(state == 2);
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_deferred_submit() -> u32 {
    let run = || -> Result<()> {
        FRAME.with_borrow_mut(|frame| {
            let (commands, _) = frame.as_mut().context("fixture frame")?;
            let active = commands.active().context("active frame")?;
            let submitted = unsafe { commands.submit(active.key(), vk::SubmitInfo::default())? };
            anyhow::ensure!(commands.wait_complete(submitted, u64::MAX)?, "fixture fence");
            Ok(())
        })
    };
    run().map_or_else(|e| { eprintln!("{e:#}"); 1 }, |_| 0)
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_deferred_rearm_stale() -> u32 {
    FRAME.with_borrow_mut(|frame| {
        let (commands, _) = frame.as_mut().unwrap();
        u32::from(!matches!(commands.begin(3), Ok(Some(_))))
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_deferred_install(image: usize, backing: usize) -> i64 {
    let run = || -> Result<usize> {
        FRAME_IMAGE.store(image, std::sync::atomic::Ordering::Relaxed);
        chokes::startup_reader_deferred::register_recorder(deferred_recorder)?;
        let mut guard = GPU.lock().unwrap();
        let gpu = guard.as_mut().context("gpu")?;
        let i = create_image(gpu, vk::Format::D32_SFLOAT, true)?;
        chokes::startup_reader_deferred::fixture_root(image, backing, gpu.images[i].0, Arc::new(Handle));
        Ok(i)
    };
    run().map_or_else(|e| { eprintln!("{e:#}"); -1 }, |i| i as i64)
}
'''


def build_dll():
    with tempfile.TemporaryDirectory(prefix='reader-deferred-', dir=OUT) as temp:
        p = Path(temp)
        src = ROOT / 'crates/skylinevice-arena-host/src'
        chokes = (src / 'prim/startup_reader_chokes.rs').read_text(encoding='utf8')
        (p / 'chokes.rs').write_text(chokes + f'\n#[path = "{(src / "prim/startup_reader_deferred.rs").as_posix()}"]\npub(crate) mod startup_reader_deferred;\n', encoding='utf8')
        fixture = (src.parent / 'tests/startup_reader_chokes_fixture.rs').read_text(encoding='utf8')
        frame_commands = (src.parents[1] / 'sv-frame/src/startup_frame_commands.rs').as_posix()
        (p / 'fixture.rs').write_text(fixture.replace('../src/prim/startup_reader_chokes.rs', 'chokes.rs')
            + f'\n#[path = "{frame_commands}"] mod startup_frame_commands;\n' + FIXTURE, encoding='utf8')
        subprocess.run(['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-C', 'opt-level=1',
            '--cfg', 'reader_chokes_fixture', '--cfg', 'reader_deferred_fixture', '--crate-name', 'reader_deferred_fixture',
            str(p / 'fixture.rs'), '--extern', f'ash={DEPS / "libash-1a73d902eb6b27d5.rlib"}',
            '--extern', f'anyhow={DEPS / "libanyhow-f75d33db06c286de.rlib"}', '-L', f'dependency={DEPS}',
            '--out-dir', str(OUT)], check=True)
    return OUT / 'reader_deferred_fixture.dll'


def run_thunks(dll_path):
    k = C.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    k.AddVectoredExceptionHandler.argtypes = [C.c_ulong, C.c_void_p]
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    k.GetProcAddress.argtypes = [C.c_void_p, C.c_char_p]
    k.GetProcAddress.restype = C.c_void_p
    dll = C.CDLL(str(dll_path))
    base = k.VirtualAlloc(None, 0x0A000000, 0x2000, 0x40)
    assert base
    SCENE, IAT, CODE, LAND = 0x09A00000, 0x09B00000, 0x09D00000, 0x09E00000

    def put(rva, data):
        assert k.VirtualAlloc(base + (rva & ~0xFFF), ((rva & 0xFFF) + len(data) + 0xFFF) & ~0xFFF, 0x1000, 0x40)
        C.memmove(base + rva, bytes(data), len(data))

    scene, iats = bytearray(), {}
    for i, name in enumerate(mod.EXPORTS):
        target = k.GetProcAddress(dll._handle, name)
        assert target
        iats[name] = IAT + 8 * i
        put(iats[name], U64.pack(target))
    for va, raw in mod.WINDOWS + mod.ANCHORS:
        put(PE(va), bytes.fromhex(raw))
    def patch(site, raw, target, opcode):
        put(site, (opcode + I32.pack(target - site - 5)).ljust(len(raw) // 2, b'\x90'))
    assert mod.install_reader_deferred(scene, SCENE, iats.__getitem__, patch, lambda r, n: C.string_at(base + r, n)) == 2
    put(SCENE, scene)
    put(PE(mod.DEFERRED_EXIT), bytes.fromhex('b801000000c3'))
    put(PE(mod.CLEAR_EXIT), bytes.fromhex('b801000000c3'))
    # Stock continuations return the loaded first scalar, proving RIP fixup.
    put(PE(mod.DEFERRED) + 9, bytes.fromhex('c5f97ec8c3'))  # vmovd eax,xmm1 ; ret
    put(PE(mod.CLEAR) + 8, bytes.fromhex('c5f97ec8c3'))
    put(PE(0x09AC3CC0), bytes.fromhex('01020304') + bytes(12))
    put(LAND, bytes.fromhex('b802000000c3'))
    traps = []
    veh_t = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_size_t))

    @veh_t
    def veh(info):
        exception, ctx = info[0], info[1]
        if C.c_uint32.from_address(exception).value != 0xC000001D:
            return 0
        ip = C.c_uint64.from_address(ctx + 0xF8)
        if not (base + SCENE <= ip.value < base + SCENE + len(scene)):
            return 0
        traps.append(ip.value)
        ip.value = base + LAND
        return -1

    def call(va, prelude):
        # Reserve a synthetic original frame; its RBP slots and RBX saves are
        # where the same emitted in-function thunks read from in retail.
        code = bytes.fromhex('535541574881ec08070000488dac24000700004889e3') + prelude
        at = CODE + len(code)
        code += b'\xe8' + I32.pack(PE(va) - (at + 5))
        code += bytes.fromhex('4881c408070000415f5d5bc3')
        put(CODE, code)
        return C.CFUNCTYPE(C.c_uint32)(base + CODE)()

    def deferred(ctx, headers):
        records = C.create_string_buffer(b''.join(struct.pack('<6I', flags, 0, 16, 0, 0x10000, 0) for flags in headers))
        code = bytes.fromhex('48b8') + U64.pack(ctx + 0x12610) + bytes.fromhex('4889437849bf')
        code += U64.pack(C.addressof(records)) + bytes.fromhex('41bb') + struct.pack('<I', len(headers))
        return call(0x00022DE7, code)

    backing, ctx = 0x234560, 0x123450
    def clear(ptr, packed, context=ctx):
        code = bytes.fromhex('48b8') + U64.pack(context) + bytes.fromhex('488985a8f9ffff49bf') + U64.pack(ptr)
        code += bytes.fromhex('c785ecf9ffff') + struct.pack('<I', packed)
        return call(mod.CLEAR, code)

    veh_handle = k.AddVectoredExceptionHandler(1, veh)
    assert veh_handle
    try:
        name = C.create_string_buffer(64)
        assert dll.fixture_setup(name, 64) == 0
        assert b'RTX 5080' in name.value, name.value
        dll.fixture_deferred_install.argtypes = [C.c_size_t, C.c_size_t]
        dll.fixture_deferred_install.restype = C.c_int64
        i = dll.fixture_deferred_install(base, backing)
        assert i >= 0
        dll.fixture_read_depth.argtypes = [C.c_size_t, C.POINTER(C.c_float)]
        assert deferred(ctx, []) == 1 and not traps  # original count-zero gate
        assert deferred(ctx + 8, [0x20000003]) == 0x800  # stock relocated constant
        assert clear(backing + 8, 0x210000) == 0x04030201  # stock relocated constant
        assert deferred(ctx, [0x40]) == 2  # no recording
        assert clear(backing, 0x210000) == 2  # no recording
        assert clear(backing, 0x200000) == 1  # zero mip: CPU tail only
        dll.fixture_deferred_begin.argtypes = [C.c_size_t]
        assert dll.fixture_deferred_begin(base) == 0
        assert deferred(ctx + 16, [0x40]) == 2  # unclaimed context, not stock
        dll.fixture_deferred_state(1)
        assert deferred(ctx, [0x40]) == 2  # wrong TLS block
        dll.fixture_deferred_state(2)
        assert deferred(ctx, [0x40]) == 2  # rendering scope open
        dll.fixture_deferred_state(0)
        assert deferred(ctx, [0x40, 0]) == 1
        for op in range(7):
            assert deferred(ctx, [0x40, 0x20000000 | op]) == 2
        assert deferred(ctx, [0x20]) == 1 and deferred(ctx, [0x60, 0x20]) == 1  # r24-g5: acquire-only 0x20/0x60
        for mask in (0x1, 0x2, 0x4, 0x8, 0x10, 0x1f, 0x80, 0x100, 0x200, 0x400, 0x500, 0x560, 0x7ff):
            assert deferred(ctx, [mask]) == 1
        assert deferred(ctx, [0x80, 0x200]) == 1  # range cache actions even without the event bits
        assert deferred(ctx, [0x100, 0x400]) == 1
        assert deferred(ctx, [0x20000007, 0xE00000FF]) == 1  # stock unknown-op continuation
        assert deferred(ctx, [0x100, 0x20000007, 0x400]) == 1
        assert deferred(ctx, [0x1f, 0x20000004]) == 2  # low range bits are not typed work
        assert deferred(ctx, [0x1400]) == 2
        assert deferred(ctx, [0x1040]) == 2
        assert clear(backing, 0x410000) == 2
        assert clear(backing, 0x210000, ctx + 8) == 2
        assert clear(backing, 0x210000) == 1
        assert deferred(ctx, [0x40]) == 1
        assert dll.fixture_deferred_submit() == 0
        assert deferred(ctx, [0x40]) == 2  # submitted generation is no longer active
        assert dll.fixture_deferred_rearm_stale() == 0
        assert deferred(ctx, [0x40]) == 2  # same slot/TLS but stale frame identity
        assert dll.fixture_deferred_submit() == 0
        value = C.c_float()
        assert dll.fixture_read_depth(i, C.byref(value)) == 0
        assert value.value == 0.375, value.value
        assert len(traps) == 17, len(traps)
        print(f'{name.value.decode()}: depth readback {value.value}; stock replay, zero gate, native barrier/clear, {len(traps)} focused traps')
    finally:
        k.RemoveVectoredExceptionHandler(veh_handle)
        k.VirtualFree(base, 0, 0x8000)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--no-gpu', action='store_true')
    args = parser.parse_args()
    preflight()
    if not args.no_gpu:
        run_thunks(build_dll())
