"""Preflight and native x64 test for the terrain shell return window."""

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
import importlib.util
from pathlib import Path
import struct

from tests.sched.test_ps5_row180_nested_subsurface import readers

ROOT = _SV_ROOT


def run(elf, pe):
    assert importlib.util.find_spec('installers.sched.attach_ps5_row181_terrain_consumers'), 'terrain shell installer missing'
    cut = importlib.import_module('installers.sched.attach_ps5_row181_terrain_consumers')
    read_elf, read_pe = readers(elf.read_bytes(), pe.read_bytes())
    scene, iat, entry, result = 0x10100000, 0x10110000, 0x10120000, 0x10130000
    code, patches, checked = bytearray(), [], set()

    def compare(rva, size):
        a, b = read_elf(rva, size), read_pe(rva, size)
        assert a == b, f'ELF/PE disagree at RVA {rva:#x}'
        checked.add(rva)
        return a

    cut.install_row181_terrain_consumers(code, scene, lambda _: iat,
                                         lambda *p: patches.append(p), compare)
    assert len(patches) == 3 and len(checked) >= 20
    for damaged in checked:
        writes, emitted = [], bytearray()
        def corrupt(rva, n):
            good = bytes(read_elf(rva, n))
            return bytes((good[0] ^ 1,)) + good[1:] if rva == damaged else good
        try:
            cut.install_row181_terrain_consumers(emitted, scene, lambda _: iat,
                                                 lambda *p: writes.append(p), corrupt)
        except ValueError:
            assert not writes and not emitted
        else:
            raise AssertionError(f'accepted corrupt anchor {damaged:#x}')

    kernel = C.WinDLL('kernel32', use_last_error=True)
    alloc, free = kernel.VirtualAlloc, kernel.VirtualFree
    alloc.argtypes, alloc.restype = (C.c_void_p, C.c_size_t, C.c_uint, C.c_uint), C.c_void_p
    free.argtypes, free.restype = (C.c_void_p, C.c_size_t, C.c_uint), C.c_int
    base = alloc(None, result + 0x1000, 0x2000, 0x40)
    assert base

    def put(rva, data):
        for page in range(rva & -0x1000, (rva + len(data) + 0xfff) & -0x1000, 0x1000):
            assert alloc(base + page, 0x1000, 0x1000, 0x40)
        C.memmove(base + rva, data, len(data))

    def rip(op, at, target):
        return op + struct.pack('<i', target - at - len(op) - 4)

    try:
        site, raw, target, opcode = patches[0]
        assert opcode == b'\xe9'
        size = len(bytes.fromhex(raw))
        put(scene, bytes(code))
        for at, original, to, op in patches:
            put(at, rip(op, at, to) + b'\x90' * (len(bytes.fromhex(original)) - 5))
        # Return the stock RCX RIP load and ensure original RAX survives the hook.
        put(site + size, bytes.fromhex('4831c8c3'))
        put(cut.DEFAULT_A + 0x10000, struct.pack('<Q', 0x12121212))
        put(iat, struct.pack('<Q', base + entry + 0x100))
        # Synthetic SysV bridge captures image base and shell argument, then
        # returns a configurable status in EAX. The callsite is Win64 callable.
        bridge = rip(b'\x48\x89\x3d', entry + 0x100, result)
        bridge += rip(b'\x48\x89\x35', entry + 0x100 + len(bridge), result + 8)
        bridge += rip(b'\x8b\x05', entry + 0x100 + len(bridge), result + 16) + b'\xc3'
        put(entry + 0x100, bridge)
        start = bytes.fromhex('48b8') + struct.pack('<Q', 0xCAFED00D)
        # The checked stock cut receives the shell in RAX.
        start += rip(b'\xe9', entry + len(start), site)
        put(entry, start)
        # The thunk enters from a SysV site; the synthetic callback only changes
        # volatile GPRs. The shim itself preserves Win64 nonvolatiles as well.
        for status in (0, 1):
            put(result + 16, struct.pack('<I', status))
            assert C.CFUNCTYPE(C.c_uint64)(base + entry)() == (0xCAFED00D ^ 0x12121212)
            assert struct.unpack('<QQ', C.string_at(base + result, 16)) == (base, 0xCAFED00D)
        # The mounted-default arm bypasses raw guest indexes but restores the
        # preset/input compare consumed by the original E041 cmov.
        put(cut.PRESET + 0x10000, struct.pack('<I', 1))
        put(0x10000 + cut.DEFAULT_RESUME, bytes.fromhex('b9020000000f42ca89c8c3'))
        put(result + 16, struct.pack('<I', 3))
        assert C.CFUNCTYPE(C.c_uint64)(base + entry)() == 1
        for va, original, resume, root, value, mode in (
            (cut.FIVE_WAY, cut.FIVE_WAY_ORIGINAL, cut.FIVE_WAY_RESUME, 0xC36BA08, 0x3344, 0),
            (cut.RESTORE_DEFAULT, cut.RESTORE_DEFAULT_ORIGINAL, cut.RESTORE_DEFAULT_RESUME, cut.DEFAULT_A, 0x12121212, 1),
        ):
            vao = 0x10000 + va
            put(root + 0x10000, struct.pack('<Q', value))
            put(vao + len(bytes.fromhex(original)), b'\xc3')
            put(0x10000 + resume, b'\xc3')
            put(entry, start[:10] + rip(b'\xe9', entry + 10, vao))
            for status, expected in ((0, value), (1, 0xCAFED00D)):
                put(result + 16, struct.pack('<I', status))
                assert C.CFUNCTYPE(C.c_uint64)(base + entry)() == expected
                assert struct.unpack('<QQ', C.string_at(base + result, 16)) == (base, mode)
    finally:
        assert free(base, 0, 0x8000)
    print(f'{len(checked)} ELF/PE anchors reject corruption; x64 shell ABI and stock continuation passed')


def vulkan_fixture():
    import json
    import os
    import shutil
    import subprocess
    import tests.sched.test_ps5_row181_rest as prior

    source = ROOT / 'crates/skylinevice-arena-host/src'
    work = ROOT / 'target/wk-terrain4/fixture'
    shutil.copytree(source, work, dirs_exist_ok=True)
    family = work / 'prim/startup_prim_texfamily.rs'
    family_src = family.read_text(encoding='utf-8')
    if '0x47, 0x55' not in family_src:
        family_src = prior.bc_texfamily(family_src)
        family.write_text(family_src, encoding='utf-8')
    assert '0x47, 0x55' in family_src and 'let block = if is_block_compressed(d.fmt)' in family_src
    fixture_lib = work / 'lib.rs'
    lib_src = fixture_lib.read_text(encoding='utf-8')
    assert 'mod startup_row181_terrain_consumers;' in lib_src
    assert 'startup_row181_terrain_consumers::is_page_table_root(image, root)' in lib_src
    with fixture_lib.open('a', encoding='utf-8') as file:
        file.write('\nfn main() {\n' + prior.RUST_FIXTURE + '\n}\n')
    fixture = prior.T3_FIXTURE
    edits = (
        ('let size = u64::from(bc_blocks(side, side).0) * u64::from(bc_blocks(side, side).1) * 8;',
         '''let size = 66u64 * 66 * 8;
        let c = crate::startup_row181_terrain_consumers::bc_copy_region;
        let err = |o, n, x, y, w, h| c(o, n, 0, [side, side], [x, y], [w, h]).is_err();
        assert!(err(1, size, 264, 528, 264, 264));
        assert!(err(0, size - 1, 264, 528, 264, 264));
        assert!(err(0, size, 266, 528, 264, 264));
        assert!(err(0, size, side, 528, 264, 264));
        assert!(err(0, size, 0, 0, 5, 264));
        let edge = c(0, 16, 1, [19, 15], [4, 4], [5, 3]).unwrap();
        assert_eq!((edge.image_subresource.mip_level, edge.buffer_row_length, edge.buffer_image_height), (1, 8, 4));'''),
        ('let copy = bc_buffer_image_copy(0, 0, side, side);\n            assert_eq!((copy.buffer_row_length, copy.buffer_image_height), (side, side));\n            device.cmd_copy_buffer_to_image(cmd, up, root.image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &[copy]);',
         '''let scratch = crate::startup_font_atlas::OwnedBuffer::allocate(device, &mem, size,
                vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST,
                vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
            let (mut dst, mut src) = ([0u64; 8], [0u64; 8]);
            dst[1] = get::<usize>(g(BC_CELLS[0])) as u64;
            src[1] = ab as u64;
            dst[3] = u64::MAX; src[3] = u64::MAX;
            let d = dst.as_ptr() as usize;
            let s = src.as_ptr() as usize;
            put(d + 0x20, [264u32, 528, 0, 528, 792, 1]);
            put(s + 0x20, [0u32, 0, 0, 66, 66, 1]);
            let decode = t4::decode_atlas_page_copy;
            assert!(decode(image, 0x03745725, 0x22, d, s).unwrap().is_none());
            assert!(decode(image, 0x03745726, 0x24, d, s).is_err());
            let recipe = decode(image, 0x03745726, 0x22, d, s).unwrap().unwrap();
            assert_eq!(recipe.page, [1, 2]);
            let raw = vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers::default().layer_count(1).aspect_mask(vk::ImageAspectFlags::COLOR))
                .image_extent(vk::Extent3D { width: 66, height: 66, depth: 1 });
            let atlas_barrier = |old, new, from, to| barrier(old, new, from, to).image(recipe.shell.atlas.image);
            let uninit = vk::AccessFlags::empty();
            let write = vk::AccessFlags::TRANSFER_WRITE;
            let read = vk::AccessFlags::TRANSFER_READ;
            let dst_layout = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
            let src_layout = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
            device.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::TOP_OF_PIPE, stage, vk::DependencyFlags::empty(), &[], &[],
                &[atlas_barrier(vk::ImageLayout::UNDEFINED, dst_layout, uninit, write)]);
            device.cmd_copy_buffer_to_image(cmd, up, recipe.shell.atlas.image, dst_layout, &[raw]);
            device.cmd_pipeline_barrier(cmd, stage, stage, vk::DependencyFlags::empty(), &[], &[],
                &[atlas_barrier(dst_layout, src_layout, write, read)]);
            let copy = t4::record_atlas_bc_page(device, cmd, scratch.handle(), size, &recipe).unwrap();
            assert_eq!((copy.buffer_row_length, copy.buffer_image_height), (264, 264));
            assert_eq!((copy.image_offset.x, copy.image_offset.y), (264, 528));'''),
        ('println!("BC roots {:?}: 3 native BC1 images, block count == stock element count, 4224^2 block upload/readback exact", roots.iter().map(|r| r.extent.width).collect::<Vec<_>>());',
         'println!("Terrain BC1 page (1,2), 264x264 texels: 34848 bytes transferred/read back exactly");'),
        ('assert!(retire(image, b)); // root retired: the alias route stops resolving...',
         '''let route = crate::startup_row181_terrain_consumers::binding;
        let raw = bump(0, 0x40, 16);
        put(raw, g(0x0a29_5f50));
        put(raw + 8, b);
        put(raw + 0x10, 0x14u8);
        // Late bridge runs after the original constructor clamps UINT32_MAX.
        let desc = [0u32, 393216, 0, 0, 0, 0, 0];
        let mut args = [0usize; 16];
        args[0x20 / 8] = b;
        args[0x28 / 8] = desc.as_ptr() as usize;
        args[0x40 / 8] = raw;
        assert!(crate::prim_row252_root(image, b).is_none(), "generic resolver must decline BA58");
        assert!(terrain_page_root(image, b).is_some(), "specialized resolver must claim BA58");
        assert_eq!(unsafe { crate::startup_prim_rawview::skylinevice_prim_rawview_late(image, args.as_ptr() as usize) }, 1);
        put(g(0x0C36_BA60), raw);
        use crate::startup_reader_chokes::NativeBinding;
        let native = unsafe { route(image, raw) }.unwrap().unwrap();
        assert!(matches!(native, NativeBinding::Buffer { offset: 0, range: 393216, .. }));
        assert!(unsafe { route(image, usize::MAX) }.unwrap().is_none());
        assert!(unsafe { route(image, get::<usize>(vector + 3 * 8)) }.unwrap().is_some());
        assert!(retire(image, b));
        assert!(unsafe { route(image, raw) }.unwrap().is_none());
        drop(native);
        println!("Terrain bind ownership: one BA58 resolver, raw BA60 acquire/retire, paged-mip identity, unrelated integer refused");'''),
        ('assert_eq!(skylinevice_row181_rest_atlas_retire(image), 0);\n        assert!(terrain_atlas(image).unwrap().is_none());',
         '''use crate::startup_row181_terrain_consumers as t4;
        let shell = bump(0, 0x60, 16);
        put(g(0x0C36_BA20), shell);
        put(shell, [0x528u16, 0x528, 1]);
        put(shell + 6, 1u8); put(shell + 0x0a, 1u8);
        put(shell + 0x20, ab); put(shell + 0x38, table_ptr.as_ptr() as usize);
        put(shell + 0x40, 1u32); put(shell + 0x58, 1u8); put(shell + 0x59, 1u8);
        assert_eq!(unsafe { t4::skylinevice_row181_terrain_shell(image, shell + 8) }, 0);
        assert_eq!(unsafe { t4::skylinevice_row181_terrain_shell(image, shell) }, 1);
        assert_eq!(unsafe { t4::shell_recipe(image, shell, 0x22) }.unwrap().unwrap().atlas.image, handle.image);
        assert!(unsafe { t4::shell_recipe(image, shell, 0x24) }.is_err());
        assert_eq!(unsafe { t4::skylinevice_row181_terrain_index_mode(image, 0) }, 1);
        assert_eq!(unsafe { t4::skylinevice_row181_terrain_index_mode(image, 1) }, 0);
        assert_eq!(get::<u8>(g(0x0C36_F578)), 0);
        put(g(0x0C36_F348), 0x7f7f7f7fu32);
        put(g(0x09C7_A2DC), 0x3E800000u32);
        put(g(0x09C7_BE34), 0x40800000u32);
        put(g(0x09AA_C210), 0x0102030405060708u64);
        put(g(0x09AB_69B0), [11u32, 12, 13, 14]);
        unsafe { t4::publish_default_scalars(image) };
        assert_eq!(get::<u32>(g(0x0C36_F348)), 0x7f7f7f7f);
        assert_eq!(get::<[u64; 2]>(g(0x0C36_F4E0)), [0x0102030405060708, 0]);
        assert_eq!(get::<[u32; 4]>(g(0x0C36_F4F0)), [0x3E800000; 4]);
        assert_eq!(get::<[u32; 4]>(g(0x0C36_F520)), [11, 12, 13, 14]);
        assert_eq!(get::<[u32; 4]>(g(0x0C36_F530)), [0x40800000, 0, 0, 0]);
        assert!(t4::retire_shell(image));
        assert!(unsafe { t4::shell_recipe(image, shell, 0x22) }.unwrap().is_none());
        assert_eq!(unsafe { t4::skylinevice_row181_terrain_shell(image, shell) }, 1);
        assert_eq!(skylinevice_row181_rest_atlas_retire(image), 0);
        assert!(unsafe { t4::shell_recipe(image, shell, 0x22) }.unwrap().is_none());
        assert!(terrain_atlas(image).unwrap().is_none());
        println!("Terrain shell: owner/pass qualification, native index-mode flag, and retirement checked");'''),
    )
    for old, new in edits:
        assert fixture.count(old) == 1, old
        fixture = fixture.replace(old, new)
    # The transfer now uses the real atlas lease. Move its initialization up,
    # keeping retirement at the original fixture end.
    a = fixture.index('        let (mut backing, mut anode, mut alias)')
    z = fixture.index('        assert!(t4::retire_shell(image));', a)
    setup = fixture[a:z]
    fixture = fixture[:a] + fixture[z:]
    transfer = fixture.index('        // Block-exact transfer round trip')
    fixture = fixture[:transfer] + setup + fixture[transfer:]
    with (work / 'sched/startup_row181_rest.rs').open('a', encoding='utf-8') as file:
        file.write(prior.ARCHIVE_FIXTURE + fixture)
    release = ROOT / 'target/arena-host/release'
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
        raise RuntimeError('missing pinned Rust dependencies')
    native = [f'-Lnative={p.parent}' for name in ('SDL3-static.lib', 'gdeflate.lib') for p in release.glob(f'build/**/{name}')]
    exe = work / 'terrain4-vulkan.exe'
    env = dict(os.environ, CARGO_MANIFEST_DIR=str(source.parent), CARGO_BUILD_JOBS='2', CMAKE_BUILD_PARALLEL_LEVEL='1', VK_LOADER_LAYERS_DISABLE='~implicit~')
    subprocess.run(['rustc', '--edition=2024', '-Awarnings', '-Cpanic=abort', f'-Ldependency={deps}', *args, *native, str(fixture_lib), '-o', str(exe)], check=True, env=env)
    subprocess.run([str(exe)], check=True, env=env, timeout=90)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--elf', type=Path, default=ROOT / '_decomp/ps5-retail/eboot.elf')
    parser.add_argument('--pe', type=Path, default=ROOT / 'target/ps5-boot-current/retail.exe')
    parser.add_argument('--vulkan', action='store_true')
    args = parser.parse_args()
    run(args.elf, args.pe)
    if args.vulkan:
        vulkan_fixture()
