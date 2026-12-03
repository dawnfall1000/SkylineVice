"""Retail byte preflight + isolated Win64 Vulkan fixture; never launch the title."""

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
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from tests.sched.test_ps5_row180_nested_subsurface import readers

HERE = _SV_START
ROOT = HERE.parents[1]
SRC = _SV_ROOT / "crates/skylinevice-arena-host/src"
RT_SRC = _SV_ROOT / "crates/sv-rt/src"


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--elf', type=Path, default=ROOT / '_decomp/ps5-retail/eboot.elf')
    p.add_argument('--pe', type=Path, default=ROOT / 'target/ps5-boot-current/retail.exe')
    p.add_argument('--scratch', required=True, type=Path)
    p.add_argument('--vulkan', type=Path)
    p.add_argument('--attach', action='store_true')
    args = p.parse_args()
    from installers.rt.attach_ps5_rt_build_seam import STOCK, VA_TO_RVA, preflight

    elf = args.elf.read_bytes()
    original, raw = readers(elf, args.pe.read_bytes())
    for reader in original, raw:
        preflight(reader)
        for va in STOCK:
            def corrupt(rva, size):
                b = reader(rva, size)
                return bytes([b[0] ^ 1]) + b[1:] if rva == va + VA_TO_RVA else b
            try:
                preflight(corrupt)
            except ValueError:
                pass
            else:
                raise AssertionError(f'corrupt window {va:08x} accepted')
    print(f'ELF + baseline PE: {len(STOCK)} matched windows each; corruptions refused', flush=True)
    if sys.platform == 'win32':
        witness(original)
    args.scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='rt-build-seam-', dir=args.scratch) as out:
        verify(args, Path(out), elf)


def witness(read):
    import ctypes as c
    import struct
    from installers.rt.attach_ps5_rt_build_seam import CALLERS, ENTRIES, EXPORTS, VA_TO_RVA, install_rt_build_seam
    from installers.rt.attach_ps5_rt_scene_hooks import EXPORTS as ABI, install_rt_scene_hooks
    from installers.sched.attach_ps5_row180_gpu_scratch import EXPORTS as SCRATCH, install_row180_gpu_scratch

    scene, observer, receipt, shim = 0x9000000, 0x9002100, 0x9002200, 0x9002300
    iat = {name: 0x9002000 + i * 8 for i, name in enumerate(EXPORTS + ABI + SCRATCH)}
    code, patches = bytearray(), {}

    def rel(op, site, target):
        return op + struct.pack('<i', target - site - len(op) - 4)

    def stage(site, original, target, opcode):
        n = len(bytes.fromhex(original))
        assert read(site, n).hex() == original
        assert all(site + n <= pos or pos + len(b) <= site for pos, b in patches.items())
        patches[site] = rel(opcode, site, target) + b'\x90' * (n - 5)

    install_rt_build_seam(code, scene, iat.__getitem__, stage, read)
    install_rt_scene_hooks(code, scene, iat.__getitem__, stage, read)
    install_row180_gpu_scratch(code, scene, iat.__getitem__, stage, read)
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    k32.FlushInstructionCache.argtypes = [c.c_void_p, c.c_void_p, c.c_size_t]
    k32.GetCurrentProcess.restype = c.c_void_p
    size = 0x9010000
    base = k32.VirtualAlloc(None, size, 0x3000, 0x40)
    if not base:
        raise c.WinError(c.get_last_error())
    try:
        def put(rva, data):
            c.memmove(base + rva, bytes(data), len(data))

        put(scene, code)
        put(iat[EXPORTS[0]], struct.pack('<Q', base + observer))
        put(observer, rel(bytes.fromhex('488d05'), observer, receipt) + bytes.fromhex(
            '48893848897008488950108948184489401c31ff31f631d231c94531c0c3'))
        for entry in ENTRIES:
            site = entry + VA_TO_RVA
            put(site, patches[site])
            # Replay pushes RBP/RBX/R12-R15 and aligns RSP. Check R8/count,
            # other args, original stack arg, and recover the original frame.
            put(site + len(patches[site]), bytes.fromhex('8d040a4401c0034510488d65d85b415c415d415e415f5dc3'))
            for call in (*CALLERS, 0x100000):
                point = call + VA_TO_RVA
                put(point - 2, bytes.fromhex('6a6d90') + rel(b'\xe8', point + 1, site) + bytes.fromhex('4883c408c3'))
                setup = bytes.fromhex('57bfefcdab00ba17000000b92c00000041b844330000')
                put(shim, setup + rel(b'\xe8', shim + len(setup), point - 2) + bytes.fromhex('5fc3'))
                assert k32.FlushInstructionCache(k32.GetCurrentProcess(), base, size)
                put(receipt, bytes(32))
                assert c.CFUNCTYPE(c.c_uint32)(base + shim)() == 0x17 + 0x2C + 0x6D + 0x3344
                actual = struct.unpack('<QQQII', c.string_at(base + receipt, 32))
                # A six-byte indirect CALL has the same return PC as a 1-byte
                # NOP plus a five-byte relative CALL in this synthetic image.
                if call in CALLERS:
                    assert actual == (base, base + point + 6, 0xABCDEF, entry, 0x3344), actual
                else:
                    assert actual == (0,) * 5, actual
    finally:
        assert k32.VirtualFree(base, 0, 0x8000)
    print(f'Win64 x64: {len(patches)} disjoint RT/ABI/scratch detours; both recorders replay stock', flush=True)


# This fixture uses the same Vulkan setup, synchronization and readback as the
# scene-owner fixture, but all BLAS geometry comes from the actual row join.
FIXTURE_BATCH = r'''
        use crate::startup_rt_build_seam as seam;
        struct FixtureDecoder;
        impl seam::BakedDecoder for FixtureDecoder {
            fn decode(&self, packed: &[u8], f: &mut dyn FnMut(seam::Primitive) -> Result<()>) -> Result<()> {
                for p in packed[28..].chunks_exact(4) {
                    f(seam::Primitive { geometry: p[0].into(), primitive: p[1].into(),
                        index_triple: p[2].into(), opaque: p[3] != 0 })?;
                }
                Ok(())
            }
        }
        let mut packed = *b"PSR_BVHL\0\0\0\0\0\0\0\0\0\x02\0\0\0\0\0\0\x40\0\0\0\x02\x01\0\0\x01\x02\0\x01\x01\x02\0\x01\x01\x01\x02\0";
        let base: [[f32; 3]; 3] = [[-1., -1., 0.], [1., -1., 0.], [0., 1., 0.]];
        let ints = |a: &[u32]| a.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>();
        let indices = ints(&[0, 1, 2, 0, 1, 2, 3, 4, 9999]);
        let static_half = [0xbc00_u16, 0xbc00, 0, 0, 0x3c00, 0xbc00, 0, 0, 0, 0x3c00, 0, 0,
            0x4500, 0xbc00, 0, 0, 0x4700, 0xbc00, 0, 0, 0x4600, 0x3c00, 0, 0]
            .into_iter().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        let static_snorm = [-32768_i16, -32768, 0, 0, 32767, -32768, 0, 0, 0, 32767, 0, 0]
            .into_iter().flat_map(i16::to_le_bytes).collect::<Vec<_>>();
        let inactive = seam::Raster { vertices: &[], vertex_offset: 0, vertex_stride: 8, vertex_count: 0,
            xyz: seam::Xyz::Float16x4, indices: &[], index_triple_count: 0, primitive_count: 0, index: seam::IndexTriple::U32,
            opaque: false, transform: seam::IDENTITY };
        let mut xform = seam::IDENTITY;
        xform[0][3] = 3.;
        let raster = [inactive,
            seam::Raster { vertices: &static_half, vertex_count: 6, indices: &indices, index_triple_count: 3, primitive_count: 3, ..inactive },
            seam::Raster { vertices: &static_snorm, vertex_count: 3, indices: &indices, index_triple_count: 2, primitive_count: 2,
                xyz: seam::Xyz::Snorm16x4, transform: xform, ..inactive }];
        let mut slot = seam::IDENTITY;
        slot[2][3] = 1.;
        ensure!(seam::baked_header(&packed, 511).is_err());
        packed[0] = 0;
        ensure!(seam::baked_header(&packed, 512).is_err());
        packed[0] = b'P';
        let answer = seam::SizeAnswer::new(700, 512, 0)?;
        ensure!(answer.magic == *b"PSR_BVHL" && answer.reservation == 768 && answer.flags == 0x40);
        let probe_base = 0x140000000;
        let probe_pc = probe_base + 0x06405879;
        let probe = seam::ProbeScope::arm(probe_base, 0x111, seam::Recorder::Compute, probe_pc)?;
        seam::skylinevice_observe_rt_build_batch(probe_base, probe_pc, 0x112, 0x0286E940, 100);
        seam::skylinevice_observe_rt_build_batch(probe_base, probe_pc, 0x111, 0x0286E940, 17);
        ensure!(probe.totals() == Some((1, 17)));
        drop(probe);
        for (frame_num, z) in [(1, 0.), (2, 1.), (3, 1.), (4, 1.)] {
            let vertices = base.into_iter().flat_map(|[x, y, _]| [99.0, x, y, z])
                .flat_map(f32::to_le_bytes).collect::<Vec<_>>();
            let dynamic = [seam::Raster { vertices: &vertices, vertex_offset: 4, vertex_stride: 16,
                vertex_count: 3, xyz: seam::Xyz::Float32x3, indices: &indices, index_triple_count: 1, primitive_count: 1,
                opaque: true, ..inactive }];
            let rows = [seam::Row { key, revision: frame_num.min(2), material: 11, raster: &dynamic, input: seam::Input::Dynamic },
                seam::Row { key: static_key, revision: 1, material: 12, raster: &raster,
                    input: seam::Input::Baked { packed: &packed, reservation: 512, slot_transform: slot } }];
            let obs = seam::observe(&rows);
            ensure!((obs.baked, obs.dynamic, obs.geometries, obs.formats.len()) == (1, 1, 4, 3));
            ensure!(seam::join_batch(&rows, &[key].into(), &FixtureDecoder)?.is_none());
            let joined = seam::join_batch(&rows, &[key, static_key].into(), &FixtureDecoder)?.context("unclaimed fixture")?;
            ensure!(joined[1].groups == [(0, true), (3, true), (2, false)]);
            ensure!(joined[1].geometry().triangles[1] == [0; 3]); // out-of-range triple
            ensure!(joined[1].geometry().positions[0][0].is_nan());
            let geom = joined.iter().map(seam::Joined::geometry).collect::<Vec<_>>();
            let groups = joined.iter().map(|j| j.groups.as_slice()).collect::<Vec<_>>();
            let pre = registry.prebuild_ordered(&geom[1], groups[1])?;
            let logical = seam::SizeAnswer::new(pre.acceleration_structure_size, 512, 0x40)?;
            ensure!(logical.reservation >= pre.acceleration_structure_size && registry.geometry_size(static_key).is_none() == (frame_num == 1));
'''


def verify(args, out, elf):
    from installers.rt.attach_ps5_rt_build_seam import ENTRIES, STOCK, VA_TO_RVA, preflight

    if args.attach:
        installer = out / 'attach_rt_build_seam.py'
        script = (HERE / "installers/abi/attach_ps5_arena.py").read_text(encoding='utf-8')
        marker = '    install_row180_gpu_scratch(scene_code,'
        assert script.count(marker) == 1 and script.count('+ ROW180_GPU_SCRATCH') == 1
        script = ('from installers.rt.attach_ps5_rt_build_seam import EXPORTS as RT_BUILD_SEAM, install_rt_build_seam\n' +
                  script.replace('+ ROW180_GPU_SCRATCH', '+ RT_BUILD_SEAM\n        + ROW180_GPU_SCRATCH')
                        .replace(marker, '    install_rt_build_seam(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n' + marker))
        installer.write_text(script, encoding='utf-8')
        staged = out / 'retail.exe'
        env = dict(os.environ, PYTHONPATH=str(HERE) + os.pathsep + os.environ.get('PYTHONPATH', ''))
        subprocess.run([sys.executable, str(installer), str(args.pe), str(staged)], env=env, check=True, timeout=300)
        _, read = readers(elf, staged.read_bytes())
        for va, window in STOCK.items():
            b = read(va + VA_TO_RVA, len(bytes.fromhex(window)))
            assert (b[0] == 0xE9 if va in ENTRIES else b.hex() == window), hex(va)
        print('scratch full attach: both and only recorder anchors detoured', flush=True)
    if not args.vulkan:
        return
    from tests.rt.test_ps5_rt_scene import GLSL
    src = out / 'query.comp'
    shader = out / 'query.spv'
    glsl = GLSL.replace('x == 3 ? 1u : x', 'x == 0 ? 0u : 1u')
    glsl = glsl.replace('x == 3 ? 3.0 : 0.0', 'x == 3 ? 3.0 : (x == 2 ? 6.0 : 0.0)')
    glsl = glsl.replace('while (rayQueryProceedEXT(q)) {}',
        'while (rayQueryProceedEXT(q)) { if (x == 3u && '
        'rayQueryGetIntersectionGeometryIndexEXT(q, false) == 2u) rayQueryConfirmIntersectionEXT(q); }')
    glsl = glsl.replace('uint source = remap[lane] * 100u + remap[lane+1u];',
        'uint g = rayQueryGetIntersectionGeometryIndexEXT(q, true);\n'
        '    uint source = remap[lane] == g && remap[lane+1u] == p ? g*100u+p : 0xffffffffu;')
    src.write_text(glsl, encoding='utf-8')
    subprocess.run([str(args.vulkan), '-V', '--target-env', 'vulkan1.3', '-o', str(shader), str(src)], check=True)
    import shutil
    rel = SRC.relative_to(ROOT)
    dst = out / rel
    dst.mkdir(parents=True)
    (dst / 'rt').mkdir(parents=True)
    for name in ('startup_rt_scene.rs', 'startup_rt_build_seam.rs'):  # moved to crates/sv-rt/src (w2-rt)
        shutil.copyfile(RT_SRC / name, dst / 'rt' / name)
    # Stream owner moved to crates/sv-stream-bridge (its vk_* imports are now sv_vkcore::).
    (dst / 'stream').mkdir()
    shutil.copyfile(_SV_ROOT / 'crates/sv-stream-bridge/src/stream_upload.rs', dst / 'stream/stream_upload.rs')
    shutil.copytree(_SV_ROOT / 'crates/sv-stream-bridge/src/stream_upload', dst / 'stream_upload')
    # Exclude only the independent eager-texture adapter from the isolated crate.
    uploader = dst / 'stream/stream_upload.rs'
    uploader.write_text(uploader.read_text().split('#[path = "stream_upload/eager_texture.rs"]', 1)[0])
    subprocess.run(['git', 'apply', str(ROOT / 'target/rt-build-seam-scene.diff')], cwd=out, check=True)
    fixture = (RT_SRC / 'startup_rt_scene_fixture.rs').read_text(encoding='utf-8')
    a, b = fixture.index('        let base ='), fixture.index('            let instance =')
    fixture = (fixture[:a] + FIXTURE_BATCH + fixture[b:]).replace('BakedTriangleAttributes, Geometry, GeometryKey, Mutability,', 'GeometryKey,')
    fixture = fixture.replace('static_key,\n                    4.,', 'static_key,\n                    3.,')
    fixture = fixture.replace('.record(', '.record_ordered(')
    fixture = fixture.replace('&geom,\n                            &scene', '&geom,\n                            &groups,\n                            &scene')
    fixture = fixture.replace('{ &geom },\n                if', '{ &geom },\n                if frame_num == 4 { &[] } else { &groups },\n                if')
    fixture = fixture.replace('vk::GeometryInstanceFlagsKHR::FORCE_OPAQUE', 'vk::GeometryInstanceFlagsKHR::empty()')
    fixture = fixture.replace('12192', '12102').replace('12276', '12201')
    fixture = fixture.replace('println!("frame {frame_num} static allocation/build/update: {sizes:?}");',
        'if frame_num == 1 { ensure!(sizes.0 == pre.acceleration_structure_size); }\n'
        '            println!("frame {frame_num} static allocation/build/update: {sizes:?}");')
    (dst / 'rt/startup_rt_scene_fixture.rs').write_text(fixture, encoding='utf-8')
    (dst / 'lib.rs').write_text('mod startup_rt_scene;\nmod startup_rt_build_seam;\nmod stream_upload;\n#[cfg(test)] mod startup_rt_scene_fixture;\n')
    manifest = dst / 'Cargo.toml'
    manifest.write_text('[package]\nname="rt-build-seam-fixture"\nversion="0.0.0"\nedition="2024"\n'
        '[lib]\npath="lib.rs"\n[dependencies]\nanyhow="1"\nash="0.38"\n'
        f'skylinevice-native-streaming={{path="{(ROOT / "crates/skylinevice-native-streaming").as_posix()}"}}\n')
    env = dict(os.environ, SKYLINEVICE_RT_FIXTURE_SPV=str(shader), CARGO_BUILD_JOBS='2', CMAKE_BUILD_PARALLEL_LEVEL='1', RUSTFLAGS='-Awarnings')
    subprocess.run(['cargo', 'test', '--offline', '--release', '--manifest-path', str(manifest),
        '--target-dir', str(ROOT / 'target/wk-rtseam'), 'rtx_scene', '--', '--include-ignored', '--nocapture'],
        env=env, check=True, timeout=600)


if __name__ == '__main__':
    main()
