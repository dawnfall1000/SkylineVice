"""Byte preflight, executed x64 continuations, and RTX 5080 terrain page readback."""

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
from pathlib import Path
import struct

import installers.sched.attach_ps5_row181_terrain_copy as cut
from tests.sched.test_ps5_row180_nested_subsurface import readers

ROOT = _SV_ROOT
WORK = ROOT / 'target/wk-terrain5'


def run(elf, pe):
    rd_elf, rd_pe = readers(elf.read_bytes(), pe.read_bytes())
    scene, iat, entry, result = 0x4010000, 0x4020000, 0x4030000, 0x4040000
    code, patches = bytearray(), []

    def compare(rva, size):
        a, b = rd_elf(rva, size), rd_pe(rva, size)
        assert a == b, f'ELF/PE disagree at RVA {rva:#x}'
        return a

    assert cut.install_row181_terrain_copy(code, scene, lambda _: iat,
                                           lambda *p: patches.append(p), compare) == 5
                                               for damaged, _ in cut.WINDOWS + cut.ANCHORS + cut.COMPRESSION:
        writes, emitted = [], bytearray()

        def corrupt(rva, n):
            good = bytes(compare(rva, n))
            return bytes((good[0] ^ 1,)) + good[1:] if rva == damaged + 0x10000 else good

        try:
            cut.install_row181_terrain_copy(emitted, scene, lambda _: iat,
                                           lambda *p: writes.append(p), corrupt)
        except ValueError:
            assert not writes and not emitted
        else:
            raise AssertionError(f'accepted corrupt anchor {damaged:#x}')

    k = C.WinDLL('kernel32', use_last_error=True)
    alloc, free = k.VirtualAlloc, k.VirtualFree
    alloc.argtypes, alloc.restype = (C.c_void_p, C.c_size_t, C.c_uint, C.c_uint), C.c_void_p
    free.argtypes, free.restype = (C.c_void_p, C.c_size_t, C.c_uint), C.c_int
    base = alloc(None, result + 0x1000, 0x2000, 0x40)
    assert base

    def put(rva, data):
        for page in range(rva & -0x1000, (rva + len(data) + 0xfff) & -0x1000, 0x1000):
            assert alloc(base + page, 0x1000, 0x1000, 0x40)
        C.memmove(base + rva, data, len(data))

    def rip(op, at, target):
        return bytes.fromhex(op) + struct.pack('<i', target - at - len(bytes.fromhex(op)) - 4)

    def stores(at, targets, ops):
        out = bytearray()
        for target, op in zip(targets, ops, strict=True):
            out.extend(rip(op, at + len(out), target))
        return bytes(out)

    try:
        put(scene, bytes(code))
        bridge, callee = entry + 0x100, 0x0027A900
        put(iat, struct.pack('<Q', base + bridge))
        capture = stores(bridge, range(result, result + 40, 8),
                         ('48893d', '488935', '488915', '48890d', '4c8905'))
        put(bridge, capture + rip('8b05', bridge + len(capture), result + 80) + b'\xc3')
        stub = bytes.fromhex('488b0424')
        stub += stores(callee + len(stub), range(result + 40, result + 72, 8),
                       ('488905', '48893d', '488935', '488915'))
        put(callee, stub + b'\xc3')
        # Win64 entry preserves RDI/RSI and aligns stack as at a SysV CALL site.
        start = bytes.fromhex('57564883ec084889cf4889d64c89c2b812340000')
        tail = bytes.fromhex('4883c4085e5fc3')
        routine = C.CFUNCTYPE(C.c_uint64, C.c_uint64, C.c_uint64, C.c_uint64)(base + entry)
        for at, original, to, op in patches[:len(cut.WARMUP)]:
            assert op == b'\xe9' and len(bytes.fromhex(original)) == 5
            put(at, rip('e9', at, to) + tail)
            put(entry, start + rip('e9', entry + len(start), at))
            for status in (0, 1):
                put(result, bytes(80) + struct.pack('<I', status))
                value = routine(0x123456, 0x876543, 0xFD1122)
                data = struct.unpack('<9Q', C.string_at(base + result, 72))
                assert data[:5] == (base, at - 0x10000 + 5, 0x123456, 0x876543, 0xFD1122)
                if status == 0:
                    assert value == base + at + 5 and data[5:] == (value, 0x123456, 0x876543, 0xFD1122)
                else:
                    assert value == 0x3412 and data[5:] == (0, 0, 0, 0)
        assert bytes(code).endswith(b'\x0f\x0b')
    finally:
        assert free(base, 0, 0x8000)
    print(f'{len(cut.WINDOWS + cut.ANCHORS + cut.COMPRESSION)} ELF/PE windows/anchors reject corruption; both x64 call sites preserve exact stock return and native rejoin')


GPU_COPY = r'''
            let (mut dst, mut src) = ([0u64; 8], [0u64; 8]);
            dst[1] = get::<usize>(g(BC_CELLS[0])) as u64;
            src[1] = ab as u64;
            dst[3] = u64::MAX; src[3] = u64::MAX;
            let d = dst.as_ptr() as usize;
            let s = src.as_ptr() as usize;
            put(d + 0x20, [264u32, 528, 0, 528, 792, 1]);
            put(s + 0x20, [0u32, 0, 0, 66, 66, 1]);
            use crate::startup_reader_chokes as rc;
            use crate::startup_row181_terrain_copy as t5;
            use std::cell::RefCell;
            type Capture = (usize, usize, ash::Device, vk::CommandBuffer, Vec<rc::Lease>);
            thread_local! { static ACTIVE: RefCell<Option<Capture>> = const { RefCell::new(None) }; }
            fn frame(image: usize, ctx: usize, f: &mut dyn FnMut(&mut rc::Recording<'_>) -> Result<()>) -> Result<bool> {
                ACTIVE.with_borrow_mut(|state| {
                    let Some((i, c, device, command, leases)) = state else { return Ok(false); };
                    if (image, ctx) != (*i, *c) { return Ok(false); }
                    f(&mut rc::Recording { device, command: *command, frame: 1, dynamic_rendering: true,
                        retain: &mut |lease| { leases.push(lease); Ok(()) } })?;
                    Ok(true)
                })
            }
            let ctx_bytes = vec![0u8; 0x1e698];
            let ctx = ctx_bytes.as_ptr() as usize;
            t5::register_recorder(frame)?;
            ACTIVE.set(Some((image, ctx, device.clone(), cmd, Vec::new())));
            let run = t5::skylinevice_row181_terrain_copy;
            assert_eq!(run(image, 0x03745725, ctx, d, s), 0);
            assert_eq!(run(image, 0x03745726, ctx, d, s), 2); // atlas unproduced
            assert_eq!(get::<u8>(ctx + 0x12124), 0);
            put(ctx + 0x1e690, 1u32);
            assert_eq!(run(image, 0x03745726, ctx, d, s), 2); // deferred list nonempty
            put(ctx + 0x1e690, 0u32);
            let raw = vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers::default().layer_count(1).aspect_mask(vk::ImageAspectFlags::COLOR))
                .image_extent(vk::Extent3D { width: 66, height: 66, depth: 1 });
            let atlas = terrain_atlas(image)?.unwrap();
            let dst_layout = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
            device.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::TOP_OF_PIPE, stage, vk::DependencyFlags::empty(), &[], &[],
                &[barrier(vk::ImageLayout::UNDEFINED, dst_layout, vk::AccessFlags::empty(), vk::AccessFlags::TRANSFER_WRITE).image(atlas.image)]);
            device.cmd_copy_buffer_to_image(cmd, up, atlas.image, dst_layout, &[raw]);
            rc::adopt_layout(image, atlas.image, dst_layout, vk::PipelineStageFlags2::COPY, vk::AccessFlags2::TRANSFER_WRITE)?;
            assert_eq!(run(image, 0x03745726, ctx, d, s), 1);
            assert_eq!(get::<u8>(ctx + 0x12124), 1);
            assert_eq!(run(image, 0x03745CA9, ctx, d, s), 1);
            assert_eq!(ACTIVE.with_borrow(|a| a.as_ref().unwrap().4.len()), 4);
            let copy = t4::bc_copy_region(0, size, 0, [side, side], [264, 528], [264, 264])?;
'''

GPU_BIND = r'''
        use crate::startup_reader_draws::DescriptorResource;
        let mut ctx_bytes = vec![0u64; 0x5540 / 8];
        let ctx = ctx_bytes.as_mut_ptr() as usize;
        let descriptor = crate::startup_row181_terrain_copy::page_table_descriptor;
        assert!(unsafe { descriptor(image, ctx, 4, 17) }?.is_none());
        put(g(0x0C36_C2A6), 0x12u16);
        assert!(unsafe { descriptor(image, ctx, 4, 17) }.is_err());
        put(ctx + 0x39c0 + 8 * (0x12 >> 2), raw);
        let write = unsafe { descriptor(image, ctx, 4, 17) }?.unwrap();
        assert_eq!((write.set, write.binding, write.ty), (4, 17, vk::DescriptorType::STORAGE_BUFFER));
        assert!(matches!(write.resource, DescriptorResource::Buffer(ref slice) if slice.offset == 0 && slice.range == 393216));
'''


def vulkan_fixture():
    # Reuse the terrain4 factory, raw-keyed and shell fixture setup; replace
    # its standalone transfer by the real terrain5 bridge on the same primary.
    source = ((_SV_START / "tests/sched/test_ps5_row181_terrain_consumers.py")).read_text(encoding='utf-8')
    start = source.index("         '''let scratch =")
    end = source.index("'''),", start)
    source = source[:start] + "         '''" + GPU_COPY + source[end:]
    source = source.replace("        assert!(retire(image, b));\n        assert!(unsafe { route(image, raw) }", GPU_BIND.replace(' }?', ' }.unwrap()') + "        assert!(retire(image, b));\n        assert!(unsafe { descriptor(image, ctx, 4, 17) }.unwrap().is_none());\n        assert!(unsafe { route(image, raw) }")
    source = source.replace("ROOT / 'crates/skylinevice-arena-host/src'", "ROOT / 'target/wk-terrain5/crate/src'")
    source = source.replace("target/wk-terrain4/fixture", "target/wk-terrain5/fixture")
    source = source.replace("shutil.copytree(source, work, dirs_exist_ok=True)", "shutil.rmtree(work, ignore_errors=True)\n    shutil.copytree(source, work, dirs_exist_ok=True)")
    source = source.replace("target/arena-host/release", "target/wk-terrain5/release")
    source = source.replace("terrain4-vulkan.exe", "terrain5-vulkan.exe")
    source = source.replace("    # The transfer now uses", '''    previous = """            device.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::TOP_OF_PIPE, stage, vk::DependencyFlags::empty(), &[], &[],
                &[barrier(vk::ImageLayout::UNDEFINED, vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::AccessFlags::empty(), vk::AccessFlags::TRANSFER_WRITE)]);"""
    assert fixture.count(previous) == 1
    fixture = fixture.replace(previous, "")
    fixture = fixture.replace('device.wait_for_fences(&[fence], true, 30_000_000_000)?;', 'device.wait_for_fences(&[fence], true, 30_000_000_000)?; ACTIVE.set(None);')
    # The transfer now uses''')
    sandbox: dict[str, object] = {'__name__': 'terrain4_fixture_support', '__file__': str(Path(__file__))}
    exec(compile(source, str((_SV_START / "tests/sched/test_ps5_row181_terrain_consumers.py")), 'exec'), sandbox)
    run_vulkan = sandbox['vulkan_fixture']
    assert callable(run_vulkan)
    run_vulkan()


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--elf', type=Path, default=ROOT / '_decomp/ps5-retail/eboot.elf')
    p.add_argument('--pe', type=Path, default=ROOT / 'target/ps5-boot-current/retail.exe')
    p.add_argument('--vulkan', action='store_true')
    args = p.parse_args()
    run(args.elf, args.pe)
    if args.vulkan:
        vulkan_fixture()
