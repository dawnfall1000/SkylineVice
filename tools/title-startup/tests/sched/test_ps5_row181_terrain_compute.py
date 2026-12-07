"""Original-byte/ABI and real-device checks for row 181 terrain compute.

GPU check uses the terrain5 owner-fixture bodies and the independently built
terrain6 snapshot; it never loads a staged title executable.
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

import argparse
import ctypes as C
import json
import os
from pathlib import Path

import sys as _dump_sys
_dump_sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
from dump_path import optional_shaders_rpf
import shutil
import struct
import subprocess

import installers.sched.attach_ps5_row181_terrain_compute as cut
from tests.sched.test_ps5_row180_nested_subsurface import readers

ROOT = _SV_ROOT
WORK = ROOT / 'target/wk-terrain6'


def preflight(elf, pe):
    rd_elf, rd_pe = readers(elf.read_bytes(), pe.read_bytes())
    scene, iat, entry, result = 0x4010000, 0x4020000, 0x4030000, 0x4040000
    code, patches = bytearray(), []

    def compare(rva, size):
        a, b = rd_elf(rva, size), rd_pe(rva, size)
        assert a == b, f'ELF/PE disagree at RVA {rva:#x}'
        return a

    assert cut.install_row181_terrain_compute(code, scene, lambda _: iat,
                                              lambda *p: patches.append(p), compare) == 6
    anchors = (tuple(w[:2] for w in cut.WINDOWS + cut.FEEDBACK + cut.INDIRECTION)
               + cut.ANCHORS + cut.FEEDBACK_ANCHORS + cut.INDIRECTION_ANCHORS)
    for damaged, _ in anchors:
        writes, emitted = [], bytearray()

        def corrupt(rva, n):
            good = bytes(compare(rva, n))
            return bytes((good[0] ^ 1,)) + good[1:] if rva == damaged + 0x10000 else good

        try:
            cut.install_row181_terrain_compute(emitted, scene, lambda _: iat,
                                               lambda *p: writes.append(p), corrupt)
        except ValueError:
            assert not writes and not emitted
        else:
            raise AssertionError(f'accepted corrupt anchor {damaged:#x}')

    k = C.WinDLL('kernel32', use_last_error=True)
    alloc, free = k.VirtualAlloc, k.VirtualFree
    alloc.argtypes, alloc.restype = (C.c_void_p, C.c_size_t, C.c_uint, C.c_uint), C.c_void_p
    free.argtypes, free.restype = (C.c_void_p, C.c_size_t, C.c_uint), C.c_int
    base = alloc(None, 0x0C38_0000, 0x2000, 0x40)
    assert base

    def put(rva, data):
        for page in range(rva & -0x1000, (rva + len(data) + 0xfff) & -0x1000, 0x1000):
            assert alloc(base + page, 0x1000, 0x1000, 0x40)
        C.memmove(base + rva, bytes(data), len(data))

    def rip(op, at, target):
        op = bytes.fromhex(op)
        return op + struct.pack('<i', target - at - len(op) - 4)

    try:
        put(scene, bytes(code))
        bridge = entry + 0x100
        put(iat, struct.pack('<Q', base + bridge))
        capture = bytearray()
        for i, op in enumerate(('48893d', '488935', '488915')):
            capture.extend(rip(op, bridge + len(capture), result + 8*i))
        put(bridge, capture + rip('8b05', bridge + len(capture), result + 24) + b'\xc3')
        # Win64 entry, original RAX points 0x28 beyond the guest ctx cell.
        prefix = bytes.fromhex('57564883ec084889c8')
        finish = bytes.fromhex('4883c4085e5fc3')
        routine = C.CFUNCTYPE(C.c_uint64, C.c_uint64)(base + entry)
        put(result + 0x40, struct.pack('<Q', 0xABC1234567))
        put(cut._pe(0x0C36BA50), struct.pack('<Q', 0x4477665533))
        put(cut._pe(0x0C36C2B8), struct.pack('<I', 0x1234ABCD))
        for (at, raw, target, _), (_, _, mode, native) in zip(patches[:len(cut.WINDOWS)], cut.WINDOWS, strict=True):
            size = len(bytes.fromhex(raw))
            put(at, rip('e9', at, target) + b'\x90' * (size - 5))
            put(entry, prefix + rip('e9', entry + len(prefix), at))
            stock_ret = bytes.fromhex('4889f0' if mode == 0 else 'c5f97ec0')
            put(at + size, stock_ret + finish)
            native_addr = cut._pe(native)
            if mode:
                put(native_addr, rip('e9', native_addr, entry + 0x200))
                put(entry + 0x200, bytes.fromhex('b8e4ffffff') + finish)
                put(cut._pe(0x0354D6CD), bytes.fromhex('b8e5ffffff') + finish)
            else:
                put(native_addr, bytes.fromhex('b8e4ffffff') + finish)
            expected = (0x1234ABCD if mode else 0x4477665533, 0xFFFFFFE4,
                        0xFFFFFFE5 if mode else 0xFFFFFFE4)
            for status in (0,1,3):
                put(result, bytes(24) + struct.pack('<I', status))
                assert routine(base + result + 0x68) == expected[{0:0,1:1,3:2}[status]]
                args = struct.unpack('<3Q', C.string_at(base + result, 24))
                assert args == (base, 0 if mode else 0xABC1234567, mode)
        assert bytes(code).endswith(b'\x0f\x0b')
    finally:
        assert free(base, 0, 0x8000)
    print(f'{len(anchors)} ELF/PE byte checks and mutation rejects; x64 stock, native, and clear retry continuations executed')


GPU_FIXTURE = r'''
        // Both actual owners are live at this point. Seed the real table and
        // each mip with non-cleared values, then lower the two title dispatches.
        {
            use crate::startup_reader_chokes as rc;
            use crate::startup_row181_terrain_compute as tc;
            use std::{cell::RefCell, sync::Arc};
            let buf = match &write.resource { DescriptorResource::Buffer(b) => b, _ => unreachable!() };
            let addr = |n: u32| g(n as usize);
            let shell = bump(0,0x78,16);
            let mut outer = [0usize;60]; let mut inner = [0usize;36];
            let outer_bp = outer.as_mut_ptr() as usize + 0x100;
            let bp = inner.as_mut_ptr() as usize + 0x80;
            put(addr(0x0C36BA50),shell);
            put(bp,outer_bp); put(bp+8,addr(0x0643DB32)); put(outer_bp+8,addr(0x0643D87D));
            put(bp-0x48,outer_bp-0xa0); put(bp-0x40,4usize);
            put(bp+0x10,2usize); put(bp+0x18,0x2dusize);
            put(outer_bp-0xa0,addr(0x0C36BA68)); put(outer_bp-0x98,0x800usize);
            put(addr(0x0C36BA68)+511*4,0x5EEDabcdu32);
            assert_eq!(unsafe{skylinevice_row181_rest_grid(image,shell,bp,0)},1);
            assert_eq!(unsafe{skylinevice_row181_rest_grid(image,shell,bp,1)},1);
            put(addr(0x0E7BB964),1u32);
            put(shell+0x50,0x80000001u32); // stale tagged selector advances to root two
            let ranges = terrain_grid_ranges(image,shell).unwrap().unwrap();
            let (_,physical,device,family,mp,name) = with_startup_device(|instance, physical, device| unsafe {
                let pi = instance.get_physical_device_properties(physical);
                let name = std::ffi::CStr::from_ptr(pi.device_name.as_ptr()).to_string_lossy().into_owned();
                let family = instance.get_physical_device_queue_family_properties(physical).iter().position(|q|
                    q.queue_flags.contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)).unwrap() as u32;
                Ok((instance.clone(),physical,device.clone(),family,instance.get_physical_device_memory_properties(physical),name))
            }).unwrap();
            assert!(name.contains("RTX 5080"), "unexpected fixture device: {name}");
            let _ = physical;
            let mut all_ctx = vec![0u64; 0x1e6a8 / 8]; let ctx = all_ctx.as_mut_ptr() as usize;
            put(addr(0x0C36C2C0),1u8);
            put(addr(0x0C36B91C),0u32); // no jobs; clear still runs
            type Active = (usize,usize,ash::Device,vk::CommandBuffer,Vec<rc::Lease>);
            thread_local! { static C_REC: RefCell<Option<Active>> = const { RefCell::new(None) }; }
            fn recorder(image: usize, ctx: usize, work: &mut dyn FnMut(&mut rc::Recording<'_>) -> anyhow::Result<()>) -> anyhow::Result<bool> {
                C_REC.with_borrow_mut(|state| {
                    let Some((i,c,d,cmd,holds)) = state else { return Ok(false) };
                    if (image,ctx) != (*i,*c) { return Ok(false) }
                    let mut retain = |lease| { holds.push(lease); Ok(()) };
                    work(&mut rc::Recording { device:d, command:*cmd, frame:1, dynamic_rendering:false, retain:&mut retain })?;
                    Ok(true)
                })
            }
            tc::register_recorder(recorder).unwrap();
            let go = |mode| unsafe { tc::skylinevice_row181_terrain_compute(image,ctx,mode) };
            assert_eq!(go(9),0);
            let mip_cell = addr(0x0C36C2BC);
            let original_mips = get::<u32>(mip_cell);
            assert_eq!(go(0),2); // nonempty dispatch with no owning recording
            put(mip_cell,0u32);
            assert_eq!(go(0),3); // no Z groups; must not take the focused trap
            put(mip_cell,original_mips);
            assert_eq!(get::<u8>(ctx+0x12124),0);
            put(addr(0x0C36C2C0),0u8);
            assert_eq!(go(1),0);
            put(addr(0x0C36C2C0),1u8);
            assert_eq!(go(1),3); // no recording; pending must survive
            assert_eq!(get::<u8>(addr(0x0C36C2C0)),1);
            unsafe {
                let queue = device.get_device_queue(family,0);
                let pool = device.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(family),None).unwrap();
                let cmd = device.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1)).unwrap()[0];
                let mut off = buf.range;
                let image_regions: Vec<_> = (0..paged.mips).map(|m| {
                    let size = paged.side >> m;
                    let loc = off; off += u64::from(size*size*2);
                    vk::BufferImageCopy::default().buffer_offset(loc).image_subresource(
                        vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).mip_level(m).layer_count(1))
                        .image_extent(vk::Extent3D { width:size, height:size, depth:1 })
                }).collect();
                let host = device.create_buffer(&vk::BufferCreateInfo::default().size(off).usage(vk::BufferUsageFlags::TRANSFER_DST),None).unwrap();
                let req = device.get_buffer_memory_requirements(host);
                let mem_type = (0..mp.memory_type_count).find(|i| req.memory_type_bits & (1<<i) != 0 && mp.memory_types[*i as usize]
                    .property_flags.contains(vk::MemoryPropertyFlags::HOST_COHERENT | vk::MemoryPropertyFlags::HOST_VISIBLE)).unwrap();
                let host_mem = device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(mem_type),None).unwrap();
                device.bind_buffer_memory(host,host_mem,0).unwrap();
                device.begin_command_buffer(cmd,&vk::CommandBufferBeginInfo::default()).unwrap();
                device.cmd_fill_buffer(cmd,buf.buffer,buf.offset,buf.range,0xA5A5A5A5);
                let all = vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(paged.mips).layer_count(1);
                let image = image; // title image base is distinct from paged.image
                let seed_bar = [vk::ImageMemoryBarrier2::default().old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL).dst_stage_mask(vk::PipelineStageFlags2::CLEAR)
                    .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE).image(paged.image).subresource_range(all)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED).dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)];
                device.cmd_pipeline_barrier2(cmd,&vk::DependencyInfo::default().image_memory_barriers(&seed_bar));
                device.cmd_clear_color_image(cmd,paged.image,vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &vk::ClearColorValue { uint32:[0xA77A,0,0,0] }, &[all]);
                rc::adopt_layout(image,paged.image,vk::ImageLayout::TRANSFER_DST_OPTIMAL,vk::PipelineStageFlags2::CLEAR,vk::AccessFlags2::TRANSFER_WRITE).unwrap();
                C_REC.set(Some((image,ctx,device.clone(),cmd,vec![])));
                assert_eq!(go(0),1);
                assert_eq!(get::<u32>(shell+0x50),2);
                assert_eq!(go(1),1);
                assert_eq!(get::<u8>(ctx+0x12124),1);
                assert_eq!(get::<usize>(ctx+0x39c0+8*(0x12>>2)),raw);
                assert_eq!(get::<u8>(addr(0x0C36C2C0)),1); // guest continuation owns it
                device.cmd_copy_buffer(cmd,buf.buffer,host,&[vk::BufferCopy::default().src_offset(buf.offset).size(buf.range)]);
                let binding = rc::NativeBinding::Image { owner:"terrain6-readback", role:rc::ImageRole::Sampled,
                    image:paged.image,view:paged.mip_views[0],format:vk::Format::R16_UINT,
                    extent:vk::Extent3D { width:paged.side, height:paged.side, depth:1 },
                    usage:vk::ImageUsageFlags::TRANSFER_SRC,range:all,clear:None,
                    lease:Arc::new(()) }; // fixture itself keeps paged alive
                recorder(image,ctx,&mut |rec| rc::use_image(rec,image,&binding,rc::ImageUse::TransferSrc)).unwrap();
                device.cmd_copy_image_to_buffer(cmd,paged.image,vk::ImageLayout::TRANSFER_SRC_OPTIMAL,host,&image_regions);
                let end = [vk::MemoryBarrier2::default().src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                    .src_access_mask(vk::AccessFlags2::MEMORY_WRITE).dst_stage_mask(vk::PipelineStageFlags2::HOST)
                    .dst_access_mask(vk::AccessFlags2::HOST_READ)];
                device.cmd_pipeline_barrier2(cmd,&vk::DependencyInfo::default().memory_barriers(&end));
                device.end_command_buffer(cmd).unwrap();
                let fence = device.create_fence(&vk::FenceCreateInfo::default(),None).unwrap();
                device.queue_submit(queue,&[vk::SubmitInfo::default().command_buffers(&[cmd])],fence).unwrap();
                device.wait_for_fences(&[fence],true,30_000_000_000).unwrap();
                let ptr = device.map_memory(host_mem,0,off,vk::MemoryMapFlags::empty()).unwrap().cast::<u8>();
                let bytes = std::slice::from_raw_parts(ptr,off as usize);
                assert!(bytes[..buf.range as usize].iter().all(|&b| b==0));
                for (i,m) in image_regions.iter().enumerate() {
                    let p = m.buffer_offset as usize;
                    let len = (m.image_extent.width*m.image_extent.height*2) as usize;
                    assert!(bytes[p..p+len].chunks_exact(2).all(|b| b == [15,0]), "mip {i} did not clear to 15");
                }
                device.unmap_memory(host_mem);
                C_REC.set(None);
                device.destroy_fence(fence,None); device.destroy_command_pool(pool,None);
                device.destroy_buffer(host,None); device.free_memory(host_mem,None);
                println!("{name}: cleared {} BA60 bytes; cleared all {} R16_UINT mips / {} bytes to 15", buf.range, paged.mips, off-buf.range);
            }
            drop(ranges);
            let mut grids = GRIDS.lock().unwrap();
            let mut owned = grids.remove(&image).unwrap();
            owned.aliases = None;
            for (i,buf) in owned.roots.into_iter().enumerate() {
                let mut v = Arc::try_unwrap(buf).ok().unwrap();
                let ptr = unsafe { v.map_coherent() }.unwrap();
                assert_eq!(unsafe { ptr.add(511*4).cast::<u32>().read_unaligned() },if i==2 {0} else {0x5EEDABCD});
            }
            println!("Terrain BA50: dword 511 cleared in the selected native rotation only");
        }
'''


def gpu(crate, source_fixture, archive):
    fixture = WORK / 'test-fixture'
    shutil.copytree(crate / 'src', fixture, dirs_exist_ok=True)
    p = fixture / 'lib.rs'
    baseline = (source_fixture / 'lib.rs').read_text(encoding='utf-8')
    main = baseline[baseline.index('\nfn main() {'):]
    p.write_text(p.read_text(encoding='utf-8') + main, encoding='utf-8')
    p = fixture / 'sched/startup_row181_rest.rs'
    owner = (source_fixture / p.name).read_text(encoding='utf-8')
    owner = owner[owner.index('    pub(crate) fn keyed_terrain_fixture'):]
    tag = '        assert!(retire(image, b));\n        assert!(unsafe { descriptor(image, ctx, 4, 17) }.unwrap().is_none());'
    assert owner.count(tag) == 1
    owner = owner.replace(tag, GPU_FIXTURE + tag)
    tag = '        let readiness = Arc::new(EffectReadiness::build_for_effect(catalog, false, TERRAIN_EFFECT).unwrap());'
    assert owner.count(tag) == 1
    owner = owner.replace(tag, '        let indirection = EffectReadiness::build_for_effect(catalog.clone(), false, "terrain_indirection_texture").unwrap();\n'
                               + tag + '\n        crate::startup_row181_terrain_compute::register_programs(&readiness, &indirection).unwrap();')
    p.write_text(p.read_text(encoding='utf-8') + '\n' + owner, encoding='utf-8')
    release = WORK / 'release'
    fp, deps = release / '.fingerprint', release / 'deps'
    for fingerprint in sorted(fp.glob('skylinevice-arena-host-*/lib-*.json'), key=lambda p: p.stat().st_mtime, reverse=True):
        args = []
        for _, name, _, digest in json.loads(fingerprint.read_text())['deps']:
            matches = [p for p in fp.glob('*/lib-' + name) if p.read_text() == digest.to_bytes(8, 'little').hex()]
            if not matches:
                break
            library = deps / (f'lib{name}-' + matches[0].parent.name.rsplit('-', 1)[1] + '.rlib')
            if not library.exists():
                break
            args.extend(('--extern', f'{name}={library}'))
        else:
            break
    else:
        raise RuntimeError('missing terrain6 Rust dependencies; build the snapshot first')
    native = [f'-Lnative={p.parent}' for name in ('SDL3-static.lib', 'gdeflate.lib') for p in release.glob(f'build/**/{name}')]
    exe = WORK / 'terrain6-vulkan.exe'
    env = dict(os.environ, SKYLINE_TERRAIN_ARCHIVE=str(archive), CARGO_MANIFEST_DIR=str(crate),
               CARGO_BUILD_JOBS='2', CMAKE_BUILD_PARALLEL_LEVEL='1', VK_LOADER_LAYERS_DISABLE='~implicit~')
    subprocess.run(['rustc', '--edition=2024', '-Awarnings', '-Cpanic=abort', f'-Ldependency={deps}',
                    *args, *native, str(fixture / 'lib.rs'), '-o', str(exe)], check=True, env=env)
    subprocess.run([str(exe)], check=True, env=env, timeout=90)


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--elf', type=Path, default=ROOT / '_decomp/ps5-retail/eboot.elf')
    p.add_argument('--pe', type=Path, default=ROOT / 'target/ps5-boot-current/retail.exe')
    p.add_argument('--vulkan', action='store_true')
    p.add_argument('--archive', type=Path)
    p.add_argument('--crate', type=Path, default=WORK / 'crate')
    p.add_argument('--source-fixture', type=Path, default=ROOT / 'target/wk-terrain5/fixture')
    args = p.parse_args()
    preflight(args.elf, args.pe)
    if args.vulkan:
        archive = args.archive or optional_shaders_rpf()
        if archive is not None:
            gpu(args.crate, args.source_fixture, archive)
