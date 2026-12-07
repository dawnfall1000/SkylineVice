"""Ambient reader byte checks, exact x64 stock replay, and optional full attach."""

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
import ctypes as C
import hashlib
import mmap
import os
from pathlib import Path
import struct
import subprocess
import sys

import installers.post.attach_ps5_ambient_compute as compute
import installers.post.attach_ps5_ambient_readers as mod
import installers.prim.attach_ps5_prim_bindreaders as bindreaders
from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes

ROOT = _SV_ROOT
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
BASE = ROOT / 'target/ps5-boot-current/retail.exe'
R4 = ROOT / 'target/wk-integ-r4/retail.exe'
SHIFT = 0x10000
WINDOWS = mod.WINDOWS
# r60: the list access (02D75983) belongs to the compute installer, never to the reader guards.
LIST = compute.LIST_ACCESS
assert all(site != LIST[0] for site, _ in WINDOWS) and not hasattr(mod, 'LIST')
FACTS = (
    (0x02D75ABA, 'ff90a0000000'), (0x062F4190, 'ff90a0000000'),
    (0x02D75B28, 'ff9098000000'), (0x02D75B51, '803dadfa330a01'),
    (0x02D7608E, '480f45c3'), (0x02D7614C, '480f45d8'),
    (0x02D760CF, 'ff90d8000000'), (0x02D7618E, 'ff90d8000000'),
    (0x062F424B, 'ff90d8000000'),
    (0x0164EC06, '488b44c238'), (0x0164EC52, '4e896ce340'),
    (0x01207C32, '4d896cde40'), (0x01208E51, '488d35e89de20a'),
    (0x0164F22C, '488d15eddb7e0a'), (0x0164F236, 'ff90a0000000'),
    (0x0164F81D, '488b0504627f0a'), (0x0164F839, 'ff90d8000000'),
    (0x06418AEA, 'c74106011aff00'),
    (0x01BC4F04, '41c74706010aff00'), (0x01BC4F13, '6641c747040700'),
    (0x01BC4F3C, 'e8bf470000'), (0x01BC4F41, '488905d8054f0b'),
)


def combined(read, scene_rva=0x10000000):
    """Run compute + readers + prim_bindreaders against one PE view with one shared retarget log."""
    patches = []
    app = lambda *p: patches.append(p)
    iat = lambda _: 0x10010000
    code = bytearray()
    n_compute = compute.install_ambient_compute(code, scene_rva, iat, app, read)
    n_readers = mod.install_ambient_readers(code, scene_rva, iat, app, read, enable=True)
    n_bind = bindreaders.install_prim_bindreaders(code, scene_rva, iat, app, read)
    return patches, (n_compute, n_readers, n_bind)


def check_combined(read):
    patches, (n_compute, n_readers, n_bind) = combined(read)
    assert (n_compute, n_readers, n_bind) == (4, len(WINDOWS), len(bindreaders.WINDOWS))
    sites = [p[0] for p in patches]
    assert len(sites) == len(set(sites)), 'two installers retarget one window'
    assert sites.count(LIST[0] + SHIFT) == 1, 'list access must have exactly one retarget (compute)'
    list_patch = next(p for p in patches if p[0] == LIST[0] + SHIFT)
    assert list_patch[1] == LIST[1] and list_patch[3] == b'\xe9'
    # No two patched windows may overlap (each installer byte-checks its own stock window).
    spans = sorted((p[0], p[0] + len(bytes.fromhex(p[1]))) for p in patches)
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), 'overlapping retargets'
    # prim_bindreaders stock anchors are untouched by reader/compute windows and still retarget once each.
    for elf, original in bindreaders.WINDOWS:
        assert sites.count(elf + SHIFT) == 1
        assert (elf + SHIFT, original) in [(p[0], p[1]) for p in patches]
        for site, raw in (*WINDOWS, *compute_windows()):
            assert not (site <= elf < site + len(bytes.fromhex(raw))), hex(elf)
    return len(patches)


def compute_windows():
    return (compute.WINDOW, compute.ARGS_ACCESS, compute.LIVE_WINDOW, compute.LIST_ACCESS)


def preflight():
    with R4.open('rb') as f:
        assert hashlib.file_digest(f, 'sha256').hexdigest() == '175a7ed7d795cfbc7fba2df6ff208b50031550be353fa5e399e3118e22c25c92'
    with ELF.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as img:
        for site, raw in (*WINDOWS, *FACTS):
            b = bytes.fromhex(raw)
            assert elf_bytes(img, site, len(b)) == b, hex(site)
    for path in (BASE, R4):
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as img:
            read = lambda r, n: pe_bytes(img, r, n)
            patches = []
            assert mod.install_ambient_readers(bytearray(), 0, None, None, None) == 0
            assert mod.install_ambient_readers(bytearray(), 0x10000000, lambda _: 0x10010000,
                                              lambda *p: patches.append(p), read, enable=True) == len(WINDOWS)
            assert [x[0] for x in patches] == [site + SHIFT for site, _ in WINDOWS]
            assert all(x[3] == b'\xe8' for x in patches)
            if path == BASE:  # the r4 stage already patched the compute/prim sites
                total = check_combined(read)
                assert total == 4 + len(WINDOWS) + len(bindreaders.WINDOWS)
                # A wrong byte in any compute/prim window refuses the combined install before app writes.
                for site, raw in (*compute_windows(), *bindreaders.WINDOWS):
                    try:
                        combined(lambda r, n: b'\xcc' * n if r == site + SHIFT else read(r, n))
                    except ValueError:
                        pass
                    else:
                        raise AssertionError(hex(site))
            for site, _ in WINDOWS:
                patches.clear()
                try:
                    mod.install_ambient_readers(bytearray(), 0, lambda _: 0, lambda *p: patches.append(p),
                                                lambda r, n: b'\xcc' * n if r == site + SHIFT else read(r, n), enable=True)
                except ValueError:
                    assert not patches, 'one bad window must refuse before any write'
                else:
                    raise AssertionError(hex(site))
    print(f'preflight: {len(FACTS) + len(WINDOWS)} ELF facts; {len(WINDOWS)} windows unchanged on baseline/r4; atomic refusal')


def x64(dll):
    k32 = C.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_uint32, C.c_uint32]
    k32.VirtualAlloc.restype = C.c_void_p
    k32.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_uint32]
    k32.VirtualFree.restype = C.c_int
    stop = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    k32.AddVectoredExceptionHandler.argtypes = [C.c_uint32, stop]
    k32.AddVectoredExceptionHandler.restype = C.c_void_p
    k32.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    k32.RemoveVectoredExceptionHandler.restype = C.c_uint32
    pe_max = max(site for site, _ in mod.WINDOWS) + SHIFT
    image = k32.VirtualAlloc(None, pe_max + 0x10000, 0x3000, 0x40)
    assert image
    write = lambda off, b: C.memmove(image + off, b, len(b))
    i32 = lambda v: struct.pack('<i', v)
    u64 = lambda v: struct.pack('<Q', v)
    invoke = C.WINFUNCTYPE(C.c_uint32)(image + 0x1000)
    expected_rip = 0
    traps = []

    @stop
    def handler(info):
        code = C.c_uint32.from_address(info[0]).value
        rip = C.c_uint64.from_address(info[1] + 248)
        if code != 0xC000001D or rip.value != expected_rip:
            return 0
        traps.append(rip.value)
        rip.value = image + 0x1E00
        return -1

    handle = k32.AddVectoredExceptionHandler(1, handler)
    assert handle
    try:
        write(0x1E00, bytes.fromhex('488d642408b844332211c3'))  # discard the synthetic E8 return, return sentinel
        bridge = None if not dll else C.WinDLL(str(dll.resolve())).skylinevice_ambient_reader_guard
        for i, (site, raw) in enumerate(mod.WINDOWS):
            target = site + SHIFT
            code = mod.guard_thunk(0x4000, site, raw, 0x6000)
            write(0x4000, bytes(code))
            write(target, b'\xe8' + i32(0x4000 - target - 5) + b'\xcc\xc3')  # poison site+5, RET at +6
            # Test stock target: return address must be the exact original
            # +6; also verify an untouched Win64 incoming stack sentinel.
            write(0x2000, b'\x48\xb8' + u64(image + target + 6) + bytes.fromhex('48390424750d817c2410785634127503b05ac30f0b'))
            disp = int.from_bytes(bytes.fromhex(raw)[2:], 'little')
            write(0x3000 + disp, u64(image + 0x2000))
            write(0x1000, bytes.fromhex('c74424087856341248b8') + u64(image + 0x3000) + b'\x48\xb9' + u64(image + target) + b'\xff\xe1')
            for val in (0, 2):
                # SysV ABI fixture: check exact ELF site and image pointer.
                fixture_guard = b'\x48\xb8' + u64(image) + bytes.fromhex('4839c7750e81fe') + struct.pack('<I', site) + b'\x75\x06\xb8' + struct.pack('<I', val) + b'\xc3\x0f\x0b'
                write(0x1800, fixture_guard)
                write(0x6000, u64(image + 0x1800))
                expected_rip = image + 0x4000 + len(code) - 2
                assert invoke() == 0x11223344 if val else invoke() & 0xFF == 0x5A
            if bridge:
                write(0x6000, u64(C.cast(bridge, C.c_void_p).value))
                assert invoke() & 0xFF == 0x5A
        assert len(traps) == len(mod.WINDOWS)
    finally:
        assert k32.RemoveVectoredExceptionHandler(handle)
        assert k32.VirtualFree(image, 0, 0x8000)
    print(f'x64: {len(traps)} exact focused stops; exact stock return and stack for every window' + ('; real DLL off replay' if dll else ''))


def attach(scratch):
    src = ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py'
    text = src.read_text(encoding='utf-8')
    imp = 'from installers.post.attach_ps5_ambient_compute import '
    text = text.replace(imp, 'from installers.post.attach_ps5_ambient_readers import EXPORTS as AMBIENT_READERS, install_ambient_readers\n' + imp, 1)
    assert text.count(' + AMBIENT_COMPUTE') == 1
    text = text.replace(' + AMBIENT_COMPUTE', ' + AMBIENT_COMPUTE + AMBIENT_READERS', 1)
    anchor = '    install_ambient_compute(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
    assert text.count(anchor) == 1
    text = text.replace(anchor, anchor + '    install_ambient_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions, enable=True)\n')
    script = scratch / "installers/abi/attach_ps5_arena.py"
    # __file__ determines other paths in the installer. Preserve its original
    # value while executing the modified script from our separate directory.
    script.write_text(text, encoding='utf-8')
    out = scratch / 'guarded-readers.exe'
    assert not out.exists(), out
    env = dict(os.environ, PYTHONPATH=str(_SV_START))
    command = f'__file__ = {str(src)!r}; exec(compile(open({str(script)!r}, encoding="utf-8").read(), __file__, "exec"))'
    with (scratch / 'attach.log').open('w', encoding='utf-8') as log:
        subprocess.run([sys.executable, '-c', command, str(BASE), str(out)], env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
    with out.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as img:
        for site, raw in mod.WINDOWS:
            rva = site + SHIFT
            patched = pe_bytes(img, rva, 6)
            assert patched[0] == 0xE8 and patched[5] == 0x90
            entry = rva + 5 + struct.unpack_from('<i', patched, 1)[0]
            expected_tail = bytes.fromhex('488944240858ffa0') + bytes.fromhex(raw)[2:]
            assert expected_tail in pe_bytes(img, entry, 0x220), hex(site)
        # Exactly one compute retarget at the list window; stock-anchor sites of prim_bindreaders stay E9 retargets.
        rva = LIST[0] + SHIFT
        patched = pe_bytes(img, rva, len(bytes.fromhex(LIST[1])))
        assert patched[0] == 0xE9 and patched[5:] == b'\x90' * 6
        entry = rva + 5 + struct.unpack_from('<i', patched, 1)[0]
        code = pe_bytes(img, entry, 0x400)
        assert any(byte == 0xE9 and entry + index + 5 + struct.unpack_from('<i', code, index + 1)[0] == compute.ARGS_ACCESS[0] + SHIFT
                   for index, byte in enumerate(code[:-4])), 'native list join must be the args window'
        assert any(byte == 0xE9 and entry + index + 5 + struct.unpack_from('<i', code, index + 1)[0] == rva + len(bytes.fromhex(LIST[1]))
                   for index, byte in enumerate(code[:-4])), 'stock list continuation must be the original +11'
        for elf, _ in bindreaders.WINDOWS:
            assert pe_bytes(img, elf + SHIFT, 1) == b'\xe9', hex(elf)
    print(f'full scratch attach: {len(mod.WINDOWS)} E8 guards; list access retargeted once by compute; prim_bindreaders anchors intact')


def vulkan(scratch):
    """Exercise the new typed view/buffer lease in the complete Sky arm fixture.

    This checks the seven-layer output by transfer and the input range via the
    reader callback; it does not pretend a retail downstream shader ran.
    """
    arena = scratch / 'snapshot/crates/skylinevice-arena-host/src'
    deps = scratch / 'release/deps'
    src = (arena / 'post/startup_ambient_compute.rs').read_text(encoding='utf-8')
    src = src.replace('| vk::ImageUsageFlags::TRANSFER_SRC,',
                      '| vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::SAMPLED,')
    # Keep one extra Arc to the exact live uniform selected by the writer.
    # Capture it before any dispatch ownership is moved.
    line = 'let a8_buffer = Arc::new(a8_buffer);'
    assert src.count(line) == 1
    src = src.replace(line, line + '\n        let reader_uniform = a8_buffer.clone();')
    key = '        assert!(weak_clear.upgrade().is_some(), "pipelines retained by the generation");'
    assert src.count(key) == 1
    src = src.replace(key, key + r'''
        let mut reader_leases = Vec::new();
        let mut retain = |lease| { reader_leases.push(lease); Ok(()) };
        let mut rec = crate::startup_reader_chokes::Recording {
            device, command: cb, frame: 17, dynamic_rendering: false, retain: &mut retain,
        };
        let output = crate::startup_reader_chokes::NativeBinding::Image {
            image: uav.image, format: vk::Format::R16G16B16A16_SFLOAT,
            usage: vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::SAMPLED,
            extent: vk::Extent3D { width: uw, height: uh, depth: 1 },
            range: vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1).layer_count(ul), lease: Arc::new(()),
        };
        let reader = unsafe {
            crate::startup_ambient_readers::ClassifiedRead::after_writer(&rec, 0x101, 0x202,
                reader_uniform.clone(), output)?
        };
        let not_called = |_: &Device, _: vk::CommandBuffer, _: vk::DescriptorBufferInfo,
                          _: vk::DescriptorImageInfo| -> Result<()> { panic!("wrong recording accepted") };
        rec.frame = 18;
        assert!(unsafe { reader.record_sampled_compute(&mut rec, 0x101, 0x202, not_called) }.is_err());
        rec.frame = 17;
        assert!(unsafe { reader.record_sampled_compute(&mut rec, 0x101, 0x203, not_called) }.is_err());
        unsafe { reader.record_sampled_compute(&mut rec, 0x101, 0x202, |_, cmd, uniform, image| {
            assert_eq!(cmd, cb);
            assert_eq!(uniform.buffer, reader_uniform.handle());
            assert_eq!((uniform.offset, uniform.range), (0, 0x120));
            assert_ne!(image.image_view, vk::ImageView::null());
            assert_eq!(image.image_layout, vk::ImageLayout::GENERAL);
            Ok(())
        })? };
        assert_eq!(reader_leases.len(), 3);  // kept until the ensuing readback fence
        eprintln!("ambient typed reader: exact live A8 and seven-layer view; stale frame/context refused");
''')
    generated = scratch / 'ambient_compute_fixture.rs'
    generated.write_text(src, encoding='utf-8')
    modules = ('startup_font_atlas', 'startup_frame_commands', 'startup_frame_completion',
        'startup_cmd_recorders', 'startup_prim_typedgrid', 'startup_effect_db',
        'startup_effect_readiness', 'startup_ambient_sky', 'startup_ambient_compute', 'startup_ambient_readers')
    fixture = r'''#![allow(dead_code)]
mod renderer_memory {
    pub(crate) fn with_startup_device<T>(
        _: impl FnOnce(&ash::Instance, ash::vk::PhysicalDevice, &ash::Device) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> { anyhow::bail!("production device registry not used by standalone fixture") }
}
mod startup_reader_chokes {
    use ash::{Device, vk};
    use std::sync::Arc;
    type Lease = Arc<dyn Send + Sync>;
    pub(crate) fn with_recording(_: usize, _: &mut dyn FnMut(&mut Recording<'_>) -> anyhow::Result<()>) -> anyhow::Result<()> {
        anyhow::bail!("production list recorder not used by standalone fixture")
    }
    pub(crate) enum NativeBinding {
        Image { image: vk::Image, format: vk::Format, usage: vk::ImageUsageFlags,
                extent: vk::Extent3D, range: vk::ImageSubresourceRange, lease: Lease },
        Buffer,
    }
    pub(crate) struct Recording<'a> {
        pub device: &'a Device, pub command: vk::CommandBuffer, pub frame: u64,
        pub dynamic_rendering: bool, pub retain: &'a mut dyn FnMut(Lease) -> anyhow::Result<()>,
    }
}
''' + ''.join(f'#[path = "{(generated if m == "startup_ambient_compute" else arena / (m + ".rs")).as_posix()}"]\nmod {m};\n' for m in modules)
    driver = scratch / 'reader_fixture.rs'
    driver.write_text(fixture, encoding='utf-8')
    binary = scratch / 'reader_fixture.exe'
    subprocess.run(['rustc', '--edition=2024', '--test', str(driver), '-o', str(binary),
        '-C', 'opt-level=2', '-L', f'dependency={deps}',
        '--extern', f'ash={deps / "libash-1a73d902eb6b27d5.rlib"}',
        '--extern', f'anyhow={deps / "libanyhow-f75d33db06c286de.rlib"}'], check=True)
    result = subprocess.run([str(binary), '--ignored', '--nocapture', '--test-threads=1',
        'rtx5080_whole_ambient_arm_matches_cpu_references'], env=dict(os.environ, VK_LOADER_LAYERS_DISABLE='~implicit~'),
        check=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=300)
    print(result.stdout)
    assert result.stdout.count('ambient typed reader: exact live A8') == 2, 'missing either classifier GPU receipt'


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--attach', type=Path)
    p.add_argument('--dll', type=Path)
    p.add_argument('--vulkan', type=Path, help='isolated target directory with snapshot and built release/deps')
    args = p.parse_args()
    preflight()
    x64(args.dll)
    if args.vulkan:
        vulkan(args.vulkan.resolve())
    if args.attach:
        args.attach.mkdir(parents=True, exist_ok=True)
        attach(args.attach)


if __name__ == '__main__':
    main()
