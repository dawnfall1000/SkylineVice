"""Byte-check and exercise the emitted engine-default reader thunks."""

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
import ctypes as c
import os
import struct
import subprocess
from pathlib import Path

from installers.sched.attach_ps5_row188_189 import _pe
from installers.prim.attach_ps5_default_readers import ARRAYS, CHECKS, NONEMPTY, RECORD, REFRESH, RETIRE, WINDOWS, install_default_readers
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

OUT = ROOT / 'target/wk-deftex'


def preflight():
    expected = {_pe(va): bytes.fromhex(h) for va, h in (*WINDOWS, *CHECKS)}
    ranges = [(va - 0x10000, len(data)) for va, data in expected.items()]
    for path, is_elf in [('_decomp/ps5-retail/eboot.elf', True),
                         ('target/ps5-boot-current/retail.exe', False),
                         ('target/ps5-boot-current/retail.exe', False)]:
        data = dict(zip(expected, observations(ROOT/path, is_elf, ranges), strict=True))
        scene, patches = bytearray(), []
        install_default_readers(scene, 0x10000000, lambda _: 0x10001000,
                                lambda *p: patches.append(p), lambda va, n: data[va][:n])
        assert len(patches) == len(WINDOWS)
        print(f'{path}: {len(patches)} owned windows, {len(scene)} thunk bytes')
    for bad_site, original in expected.items():
        for byte in {0, len(original)-1}:
            data = expected.copy()
            damaged = bytearray(original)
            damaged[byte] ^= 1
            data[bad_site] = bytes(damaged)
            scene, patches = bytearray(), []
            try:
                install_default_readers(scene, 0x10000000, lambda _: 0x10001000,
                                        lambda *p: patches.append(p), lambda va, n: data[va][:n])
            except ValueError:
                assert not scene and not patches
            else:
                raise AssertionError(f'accepted mismatch at {bad_site:#x}+{byte:#x}')


def scratch_attach():
    source = (ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')
    def replace_one(before, after):
        nonlocal source
        assert source.count(before) == 1, before
        source = source.replace(before, after, 1)
    at = 'from installers.prim.attach_ps5_prim_agcdirect import EXPORTS as PRIM_AGCDIRECT, install_prim_agcdirect'
    replace_one(at, at + '\nfrom attach_ps5_default_readers import EXPORTS as DEFAULT_READERS, install_default_readers')
    replace_one('+ PRIM_TEXFAMILY + PRIM_MISC + PRIM_AGCDIRECT + ROW180_GPU_SCRATCH',
                '+ PRIM_TEXFAMILY + PRIM_MISC + PRIM_AGCDIRECT + ROW180_GPU_SCRATCH + DEFAULT_READERS')
    at = '    install_prim_agcdirect(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
    replace_one(at, at + '\n    install_default_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)')
    script = OUT/'attach_ps5_arena_deftex.py'
    script.write_text(source, encoding='utf-8')
    staged = OUT/'retail.exe'
    staged.unlink(missing_ok=True)
    subprocess.run(['py', '-3.12', str(script), str(ROOT/'target/ps5-boot-current/retail.exe'), str(staged)],
                   cwd=ROOT, check=True, env={**os.environ, 'PYTHONPATH': str(ROOT/'tools/title-startup')})
    assert staged.is_file()
    patch_bytes = observations(staged, False, [(va, len(bytes.fromhex(h))) for va, h in WINDOWS])
    assert all(data.startswith(b'\xe9') and data[5:] == b'\x90' * (len(data)-5) for data in patch_bytes)
    print(f'full current scratch attach: {len(WINDOWS)} JMPs verified by reading the staged PE')


def fixture():
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    k32.AddVectoredExceptionHandler.argtypes = [c.c_ulong, c.c_void_p]
    k32.AddVectoredExceptionHandler.restype = c.c_void_p
    k32.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
    image = k32.VirtualAlloc(None, 0x0F000000, 0x2000, 0x04)
    assert image
    def emit(rva, data, prot=0x40):
        assert k32.VirtualAlloc(image+rva, len(data), 0x1000, prot)
        c.memmove(image+rva, bytes(data), len(data))
    def qword(rva, value):
        emit(rva, struct.pack('<Q', value), 0x04)
    def run(rva):
        return c.WINFUNCTYPE(c.c_uint64)(image+rva)()
    def jump(there, at):
        return b'\xe9'+struct.pack('<i', there-at-5)

    scene, iat, mock = 0x0EE00000, 0x0EE10000, 0x0EE20000
    cell, view, words, record = 0x0EE30000, 0x0EE31000, 0x0EE32000, 0x0EE33000
    return_stock, return_trap = 0x0EE40000, 0x0EE40100
    scene_code = bytearray()
    traps = {}
    def patch(rva, h, tgt):
        emit(rva, jump(tgt, rva)+b'\x90'*(len(bytes.fromhex(h))-5))
    from installers.prim.attach_ps5_default_readers import emit_reader
    for window in WINDOWS:
        addr = scene + len(scene_code)
        original = _pe(window[0])
        code = emit_reader(addr, window, iat)
        patch(original, window[1], addr)
        trap = image+addr+len(code)-2
        assert bytes(code[-2:]) == b'\x0f\x0b'
        trap_suffix = 0x100 if window == ARRAYS else 0x200 if window == NONEMPTY[1] else 0
        traps[trap] = return_trap + trap_suffix
        scene_code.extend(code)
    emit(scene, scene_code)
    qword(iat, image+mock)
    qword(_pe(0x0E77D1F8), image+cell)
    qword(_pe(0x0E7911F8), image+words)
    qword(cell+0x28, image+view)
    qword(view+0x18, image+words+0x20*43)
    qword(record+0x18, 0xF1A2B3C4D5E60718)
    record_entry = return_stock+0x800
    r = _pe(RECORD[0])+len(bytes.fromhex(RECORD[1]))
    emit(r, bytes.fromhex('8b411cc3'))
    # Windows caller keeps RBX/RDI/RSI untouched. RCX/EAX are record/ordinal.
    data = bytes.fromhex('48b9')+struct.pack('<Q',image+record)+bytes.fromhex('b823000000')
    emit(record_entry, data+jump(_pe(RECORD[0]),record_entry+len(data)))
    a = _pe(ARRAYS[0])+len(bytes.fromhex(ARRAYS[1]))
    emit(a, bytes.fromhex('5e5fc3'))  # restore Windows ABI after the array block
    array_entry = return_stock+0x900
    emit(array_entry, bytes.fromhex('5756')+jump(_pe(ARRAYS[0]),array_entry+2))
    array = _pe(0x0BF20EF0)
    emit(array, b'\xCC' * (0xa000+4), 0x04)
    qword(_pe(0x0BF2AFA8), image+record)
    retire_entry = return_stock+0x9c0
    emit(retire_entry, b'\x57'+jump(_pe(RETIRE[0]),retire_entry+1))
    emit(_pe(RETIRE[0])+len(bytes.fromhex(RETIRE[1])), bytes.fromhex('4889f85fc3'))
    # Preserve the exact stock CALL return word with the original stack, and
    # keep the descriptor store on both routes (R15 is Win64 nonvolatile).
    refresh_entry = return_stock+0xa00
    data = bytes.fromhex('415741bf422100004889ca')
    emit(refresh_entry, data+jump(_pe(REFRESH[0]),refresh_entry+len(data)))
    emit(_pe(0x011F5FB4), bytes.fromhex('415fc3'))
    emit(_pe(0x0026A900), bytes.fromhex('488b0424c3'))
    emit(return_trap, bytes.fromhex('b84e000000c3'))
    emit(return_trap+0x100, bytes.fromhex('b84f0000005e5fc3'))
    emit(return_trap+0x200, bytes.fromhex('b84e0000005ec3'))
    guard_entries = []
    for i, (site, hexbytes) in enumerate(NONEMPTY):
        save = b'\x56' if i == 1 else b''  # CF6B writes RSI; preserve Win64 caller state.
        restore = b'\x5e' if save else b''
        ent = return_stock+0xb00+0x40*i
        emit(ent, save+jump(_pe(site),ent+len(save)))
        emit(_pe(site)+len(bytes.fromhex(hexbytes)), bytes.fromhex('b840000000')+restore+b'\xc3')
        guard_entries.append(ent)
    hits = []

    @c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
    def handle(info):
        exception, context = info[0], info[1]
        code = c.c_uint32.from_address(exception).value
        rip = c.c_uint64.from_address(context+0xF8)
        if code != 0xc000001d or rip.value not in traps:
            return 0
        hits.append(rip.value)
        rip.value = image+traps[rip.value]
        return -1
    cookie = k32.AddVectoredExceptionHandler(1, handle)
    assert cookie
    try:
        emit(mock, b'\x31\xc0\xc3')  # stock
        assert run(retire_entry) == image+record
        assert run(record_entry) == 43
        assert (c.c_uint32*3).from_address(image+record+0x1C)[:] == [43]*3
        assert run(array_entry) == image+cell
        assert set((c.c_uint32*0x2800).from_address(image+array)) == {43}
        assert c.c_uint32.from_address(image+array+0xa000).value == 0xcccccccc
        assert c.WINFUNCTYPE(c.c_uint64,c.c_void_p)(image+refresh_entry)(image+record) == image+_pe(0x011F5FB4)
        assert c.c_uint64.from_address(image+record+0x18).value == 0x2142
        for ent in guard_entries:
            assert run(ent) == 0x40
        # SysV ABI check at the native record edge: image, site, RCX snapshot,
        # and EAX ordinal must be distinct and exact. Other readers need only
        # image/site and explicitly zero the unused arguments.
        abi_miss = bytes.fromhex('31c0c3')
        abi = bytearray(bytes.fromhex('48b8')+struct.pack('<Q',image)+bytes.fromhex('4839c7'))
        skips = []
        for chunk in [bytes.fromhex('81fede8f5003'),
                      bytes.fromhex('48b8')+struct.pack('<Q',image+record)+bytes.fromhex('4839c2'),
                      bytes.fromhex('83f923')]:
            skips.append(len(abi)+1)
            abi.extend(b'\x75\0'+chunk)
        skips.append(len(abi)+1)
        abi.extend(bytes.fromhex('7500b801000000c3'))
        for offset in skips:
            abi[offset] = len(abi)-offset-1
        emit(mock, abi+abi_miss)
        qword(record+0x18, 0xF1A2B3C4D5E60718)
        assert run(record_entry) == 0xF1A2B3C4
        emit(mock, bytes.fromhex('b801000000c3'))  # other native routes
        qword(_pe(0x0E77D1F8), 0)
        assert run(array_entry) == 0
        assert set((c.c_uint32*0x2800).from_address(image+array)) == {43}
        c.WINFUNCTYPE(c.c_uint64,c.c_void_p)(image+refresh_entry)(image+record)
        assert c.c_uint64.from_address(image+record+0x18).value == 0x2142
        emit(mock, bytes.fromhex('b802000000c3'))  # focused reject
        assert run(record_entry) == 0x4e and run(array_entry) == 0x4f and len(hits) == 2
        for ent in guard_entries:
            assert run(ent) == 0x4e
        assert len(hits) == 5
    finally:
        k32.RemoveVectoredExceptionHandler(cookie)
        k32.VirtualFree(image, 0, 0x8000)
    print('x64: stock record + arrays indices and refresh return; native untouched publications; focused rejection')


def vulkan_fixture():
    deps = ROOT/'target/arena-host/release/deps'
    src = ROOT/'crates/skylinevice-arena-host/src'
    harness = OUT/'default-reader-device.rs'
    harness.write_text(r'''
#![allow(dead_code)]
use anyhow::{Context, Result};
use ash::{Entry, vk};
use std::sync::{Arc, Mutex};

mod startup_font_atlas {
    pub(crate) struct AtlasUploadContext<'a> {
        pub instance: &'a ash::Instance,
        pub physical_device: ash::vk::PhysicalDevice,
        pub device: &'a ash::Device,
        pub graphics_queue: ash::vk::Queue,
        pub graphics_family: u32,
    }
}
#[path = "@SRC@/startup_default_textures.rs"]
mod startup_default_textures;
use startup_default_textures::{DefaultTexture, SampledDefaultTextureInput,
                               SampledDefaultTextureShape, upload_sampled_default_textures};
#[path = "@SRC@/startup_default_readers.rs"]
mod reader;

// Only the surrounding owner metadata is synthetic. The bridge, sampled
// image upload, GPU fence, lease and VkImageView are production code.
#[derive(Copy, Clone, PartialEq)]
struct DefaultViewId { renderer: u64, slot: usize }
struct Effects { renderer: u64 }
struct Spec { guest_slot: usize }
const SAMPLED_DEFAULTS: [Spec; 1] = [Spec {guest_slot: 0x0e78d1f8}];
struct Views(DefaultViewId);
impl Views {
    fn view(&self, cell: u32) -> Option<&DefaultViewId> { (cell == 0x0e3d1cc4).then_some(&self.0) }
}
struct Prepared { textures: Views }
struct Tail { reader_state: reader::DefaultReaderState, prepared: Prepared }
struct Archive {
    default_tail: Option<Tail>, effects: Option<Effects>, default_textures: Vec<Arc<DefaultTexture>>,
}
static ARCHIVE_STARTUP: Mutex<Option<Archive>> = Mutex::new(None);

#[test]
fn billboard_default_leases_the_uploaded_rtx_5080_view() -> Result<()> {
    unsafe {
        let entry = Entry::load()?;
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
        let instance = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)?;
        let physical = instance.enumerate_physical_devices()?.into_iter().find(|&p| {
            let props = instance.get_physical_device_properties(p);
            props.device_name_as_c_str().is_ok_and(|s| s.to_bytes() == b"NVIDIA GeForce RTX 5080")
        }).context("RTX 5080 required")?;
        let family = instance.get_physical_device_queue_family_properties(physical).iter().position(|q| {
            q.queue_flags.contains(vk::QueueFlags::GRAPHICS) && q.queue_count != 0
        }).context("graphics queue required")? as u32;
        let queue = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])];
        let device = instance.create_device(physical, &vk::DeviceCreateInfo::default().queue_create_infos(&queue), None)?;
        let ctx = startup_font_atlas::AtlasUploadContext {
            instance: &instance, physical_device: physical, device: &device,
            graphics_queue: device.get_device_queue(family, 0), graphics_family: family,
        };
        let texture = Arc::new(upload_sampled_default_textures(&ctx, &[SampledDefaultTextureInput {
            shape: SampledDefaultTextureShape::D2, format: vk::Format::R8G8B8A8_UNORM,
            extent: vk::Extent3D { width: 1, height: 1, depth: 1 }, pixels: &[0; 4],
        }])?.wait()?.pop().context("missing uploaded image")?);
        assert_ne!(texture.sampled_view(), vk::ImageView::null());
        let mut guest = vec![0u8; 0x0e78d200];
        let image = guest.as_mut_ptr() as usize;
        let write = |rva: usize, n: u64| ((image+rva) as *mut u64).write_unaligned(n);
        let array = 0x03509a7b;
        let record = 0x03508fde;
        let refresh = 0x011f5fab;
        let acquire = |selector| reader::acquire_billboard_default(image, selector);
        let apply = |site, ptr, idx| reader::skylinevice_apply_default_reader(image, site, ptr, idx);
        assert_eq!(apply(array, 0, 0), 2);
        write(0x0e78d1f8, 0x10203040);
        assert_eq!(apply(array, 0, 0), 0);
        write(0x0e78d1f8, 0);
        write(0x0e77d1f8, 0x1234); // raw ELF VA decoy; must not choose stock
        *ARCHIVE_STARTUP.lock().unwrap() = Some(Archive {
            effects: Some(Effects { renderer: 19 }), default_textures: vec![texture.clone()],
            default_tail: Some(Tail { reader_state: reader::DefaultReaderState::new(image),
                prepared: Prepared { textures: Views(DefaultViewId { renderer: 19, slot: 0 }) } }),
        });
        assert_eq!(apply(refresh, 0, 0), 2);
        assert_eq!(apply(array, 0, 0), 1);
        assert_eq!(apply(refresh, 0, 0), 1);
        assert!(acquire(reader::BillboardDefault::ColdWord { index: 0x2800 }).is_none());
        for selector in [reader::BillboardDefault::ColdWord { index: 0 },
                         reader::BillboardDefault::ColdWord { index: 0x27ff },
                         reader::BillboardDefault::FallbackTexture { lane: 2 }] {
            assert!(Arc::ptr_eq(&acquire(selector).unwrap(), &texture));
        }
        write(0x0bf3afa0, (2u64 << 32) | 9); // count / capacity
        write(0x0bf3afa8, 0x43210000);
        assert_eq!(apply(record, 0x43210039, 1), 2);
        assert_eq!(apply(record, 0x43210038, 1), 1);
        let lease = acquire(reader::BillboardDefault::Record { ordinal: 1, lane: 2 }).unwrap();
        assert!(Arc::ptr_eq(&lease, &texture));
        write(0x0bf3af94, 1);
        assert_eq!(apply(refresh, 0, 0), 2);
        write(0x0e78d1f8, 0x10203040);
        assert_eq!(apply(array, 0, 0), 2);
        write(0x0e78d1f8, 0);
        assert_eq!(apply(0x061acf6b, 0, 0), 2);
        assert_eq!(apply(0x0699ec2b, 0, 0), 0);
        assert!(acquire(reader::BillboardDefault::Record { ordinal: 1, lane: 2 }).is_none());
        assert!(acquire(reader::BillboardDefault::ColdWord { index: 0 }).is_none());
        for selector in [reader::SampledDefaultSource::Backing(0x0e77d1f8),
                         reader::SampledDefaultSource::TailView(0x0e3d1cc4)] {
            assert!(Arc::ptr_eq(&reader::acquire_sampled_default(image, selector).unwrap(), &lease));
            assert!(reader::acquire_sampled_default(image+0x10000, selector).is_none());
        }
        drop(ARCHIVE_STARTUP.lock().unwrap().take());
        drop(texture);
        assert_ne!(lease.sampled_view(), vk::ImageView::null());
        drop(lease);
        device.destroy_device(None);
        instance.destroy_instance(None);
    }
    eprintln!("RTX 5080: transparent-black sampled upload and C28 generation lease with no guest descriptor indices");
    Ok(())
}
'''.replace('@SRC@', src.as_posix()), encoding='utf-8')
    path = OUT/'default-reader-device.exe'
    subprocess.run(['rustc', '--edition=2024', '--test', '-A', 'dead_code', str(harness), '-L', f'dependency={deps}',
                    '--extern', f'ash={deps / "libash-1a73d902eb6b27d5.rlib"}',
                    '--extern', f'anyhow={deps / "libanyhow-f75d33db06c286de.rlib"}', '-o', str(path)], check=True)
    subprocess.run([str(path), '--nocapture'], check=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--attach', action='store_true')
    p.add_argument('--vulkan', action='store_true')
    args = p.parse_args()
    OUT.mkdir(exist_ok=True)
    preflight()
    fixture()
    if args.attach:
        scratch_attach()
    if args.vulkan:
        vulkan_fixture()
