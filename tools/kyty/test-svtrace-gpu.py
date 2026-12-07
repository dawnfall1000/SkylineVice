# Build and run the title-free test using the already configured Windows Ninja build.
import argparse
import json
from pathlib import Path
import subprocess
import os
import re

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("build", type=Path, help="configured Kyty Release Ninja build directory")
args = parser.parse_args()
build = args.build.resolve()
repo = Path(__file__).resolve().parents[2]
kyty = repo / "third_party/KytyPS5"
ninja = (build / "build.ninja").read_text(encoding="utf-8")
entry = re.search(r"^build CMakeFiles/kyty_emulator_core\.dir/src/trace/svtraceGpu\.cpp\.obj:.*\n((?:  .+\n)+)", ninja, re.M)
assert entry, "configure the Kyty emulator first"
settings = dict(re.findall(r"^  (DEFINES|INCLUDES|FLAGS) = (.+)$", entry[1], re.M))
compile_rsp = build / "svtrace-gpu-test.rsp"
compile_rsp.write_text(" ".join(settings.values()) + " /Gy -DFMT_HEADER_ONLY -DKYTY_SVTRACE_GPU_SELF_TEST", encoding="utf-8")
vswhere = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft Visual Studio/Installer/vswhere.exe"
vs = Path(subprocess.check_output([vswhere, "-latest", "-prerelease", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"], text=True).strip())
vcvars = vs / "VC/Auxiliary/Build/vcvars64.bat"
batch = build / "svtrace-gpu-vcvars.cmd"
batch.write_text(f'@call "{vcvars}" >nul\n@set\n', encoding="utf-8")
vc_env = dict(os.environ)
for line in subprocess.check_output(["cmd.exe", "/c", batch.name], cwd=build, text=True).splitlines():
    if "=" in line:
        k, v = line.split("=", 1)
        if k:
            vc_env[k] = v
llvm = next(p for p in (vs / "VC/Tools/Llvm/x64/bin", Path(os.environ["ProgramFiles"]) / "LLVM/bin") if (p / "clang-cl.exe").is_file())
obj = build / "svtrace-gpu-test.obj"
exe = build / "svtrace-gpu-test.exe"
subprocess.run([llvm / "clang-cl.exe", "/nologo", "@" + str(compile_rsp), "/Fo" + str(obj), "-c", "--", kyty / "src/trace/svtraceGpu.cpp"], cwd=build, env=vc_env, check=True)
subprocess.run([llvm / "lld-link.exe", "/nologo", "/opt:ref", "/out:" + str(exe), obj, "kernel32.lib"], cwd=build, env=vc_env, check=True)
lines = subprocess.check_output([exe, kyty / "src/graphics/guest_gpu/pm4.h"], cwd=build, text=True).splitlines()
snapshot = json.loads(lines[0])
golden = {
    "k": "gpu.draw", "rt": [{"slot": 0, "addr": "1055c20000", "w": 3840, "h": 2160,
    "fmt": 10, "vk_fmt": 37, "mip": 0, "slice": 0, "layers": 1,
    "mask": 15, "vk_mask": 15, "tile": 0, "samples": 1}],
    "blend": [{"slot": 0, "enable": False, "src": 0, "dst": 0, "op": 0,
    "separate_alpha": False, "alpha_src": 0, "alpha_dst": 0, "alpha_op": 0}],
    "depth": None, "viewport": [{"x": 0, "y": 2160, "w": 3840, "h": -2160, "min_z": 0, "max_z": 1}],
    "scissor": [{"x": 0, "y": 0, "w": 3840, "h": 2160}],
    "raster": {"topology": 3, "polygon": 0, "cull": 0, "front_face": 0,
    "line_width": 1, "provoking_last": False, "depth_clip": True, "negative_one_to_one": False,
    "restart": False, "patch_points": 0, "samples": 1, "sample_shading": False,
    "alpha_to_coverage": False, "blend_constants": [0, 0, 0, 0], "depth_bias": False, "bias": [0, 0, 0]},
    "ds": {"depth_test": False, "depth_write": False, "compare": 0, "bounds_test": False,
    "bounds": [0, 0], "stencil_test": False,
    **{face: {"fail": 0, "pass": 0, "depth_fail": 0, "compare": 0, "ref": 0,
              "write_mask": 0, "compare_mask": 0} for face in ("front", "back")}}}
assert snapshot == golden, (snapshot, golden)
print("Synthetic target snapshot matches golden JSON")
print(lines[1])
