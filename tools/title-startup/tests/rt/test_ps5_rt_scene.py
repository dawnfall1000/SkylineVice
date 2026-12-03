"""Offline ELF/PE preflight, scratch attach and optional Windows RTX fixture."""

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

from installers.rt.attach_ps5_rt_scene import preflight, STOCK, SCRATCH_OWNER, VA_TO_RVA
from tests.sched.test_ps5_row180_nested_subsurface import readers

HERE = _SV_START
ROOT = HERE.parents[1]
GLSL = """#version 460
#extension GL_EXT_ray_query : require
layout(local_size_x=1) in;
layout(set=0,binding=0) uniform accelerationStructureEXT scene;
layout(set=0,binding=1,std430) buffer Out { uvec4 hits[]; };
layout(set=0,binding=2,std430) readonly buffer Inst { uvec4 instances[]; };
layout(set=0,binding=3,std430) readonly buffer Geom { uvec4 geometries[]; };
void main() {
    uint x = gl_GlobalInvocationID.x;
    rayQueryEXT q;
    rayQueryInitializeEXT(q, scene, gl_RayFlagsCullBackFacingTrianglesEXT, 1u << (x == 3 ? 1u : x), vec3(x == 3 ? 3.0 : 0.0,0,0), 0.001, vec3(0,0,1), 100.0);
    while (rayQueryProceedEXT(q)) {}
    hits[x] = uvec4(0, 0xffffffffu, 0, 0);
    if (rayQueryGetIntersectionTypeEXT(q, true) == gl_RayQueryCommittedIntersectionTriangleEXT) {
        uvec4 i = instances[rayQueryGetIntersectionInstanceIdEXT(q, true)];
        uvec4 mesh = geometries[i.z];
        uvec4 group = geometries[mesh.w + rayQueryGetIntersectionGeometryIndexEXT(q, true)];
        uint p = rayQueryGetIntersectionPrimitiveIndexEXT(q, true);
        uvec4 remap = group.x == 0xffffffffu ? uvec4(0,p,0,p) : geometries[group.x + p/2u];
        uint lane = (p%2u)*2u;
        uint source = remap[lane] * 100u + remap[lane+1u];
        hits[x] = uvec4(floatBitsToUint(rayQueryGetIntersectionTEXT(q, true)),
            rayQueryGetIntersectionInstanceCustomIndexEXT(q, true), i.y, 1000u * mesh.x + source);
    }
}
"""


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    p.add_argument("--pe", type=Path, default=ROOT / "target/ps5-boot-current/retail.exe")
    p.add_argument("--scratch", type=Path, required=True)
    p.add_argument("--attach", action="store_true")
    p.add_argument("--vulkan", type=Path, metavar="GLSLANG")
    p.add_argument("--manifest", type=Path)
    args = p.parse_args()
    args.scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="rt-scene-", dir=args.scratch) as out:
        out = Path(out)
        elf = args.elf.read_bytes()
        original, raw = readers(elf, args.pe.read_bytes())
        for read in (original, raw):
            assert not preflight(read)
            for va in STOCK:
                point = va + VA_TO_RVA
                def bad(rva, size):
                    value = read(rva, size)
                    return bytes([value[0] ^ 1]) + value[1:] if rva == point else value
                try:
                    preflight(bad)
                except ValueError:
                    pass
                else:
                    raise AssertionError(f"corruption accepted at {va:08X}")
        print(f"ELF and PE: {len(STOCK)} matched windows each; corruption refused", flush=True)
        if args.attach:
            script = (HERE / "installers/abi/attach_ps5_arena.py").read_text(encoding="utf-8")
            marker = "    install_row180_gpu_scratch(scene_code,"
            assert script.count(marker) == 1
            script = script.replace(marker, "    from installers.rt.attach_ps5_rt_scene import preflight as preflight_rt_scene\n"
                                    "    preflight_rt_scene(read_instructions)\n" + marker)
            installer = out / "attach_ps5_arena_rt_check.py"
            installer.write_text(script, encoding="utf-8")
            staged = out / "retail.exe"
            env = dict(os.environ, PYTHONPATH=str(HERE) + os.pathsep + os.environ.get("PYTHONPATH", ""))
            subprocess.run([sys.executable, str(installer), str(args.pe), str(staged)], env=env, check=True, timeout=300)
            _, staged_read = readers(elf, staged.read_bytes())
            owned = preflight(staged_read, staged=True)
            assert owned == SCRATCH_OWNER, f"unexpected staged scratch coverage {owned}"
            print("full staged attach: five RT candidate windows unchanged; three existing scratch detours")
        if args.vulkan:
            assert args.manifest, "--manifest must name the arena-host snapshot manifest"
            src = out / "query.comp"
            shader = out / "query.spv"
            src.write_text(GLSL, encoding="utf-8")
            subprocess.run([str(args.vulkan), "-V", "--target-env", "vulkan1.3", "-o", str(shader), str(src)], check=True)
            env = dict(os.environ, SKYLINEVICE_RT_FIXTURE_SPV=str(shader), CARGO_BUILD_JOBS="2", CMAKE_BUILD_PARALLEL_LEVEL="1")
            subprocess.run(["cargo", "test", "--locked", "--release", "--manifest-path", str(args.manifest),
                            "--target-dir", str(ROOT / "target/wk-rtscene"), "--lib", "startup_rt_scene_fixture::rtx_scene",
                            "--", "--nocapture", "--include-ignored"], env=env, check=True, timeout=600)


if __name__ == "__main__":
    main()
