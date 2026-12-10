"""GPU-free removal gate; never loads a DLL, opens a device or boots a title.

Historical identifiers below are a negative regression inventory, not providers.
Use --build to inspect a freshly configured Ninja graph as well as tracked files.
"""
from pathlib import Path
import argparse
import json
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
VENDOR = ROOT / "third_party/KytyPS5"
REMOVED = (
    "acm.cpp", "acm.h", "ajm.cpp", "audio.cpp", "audio.h", "audio_internal.h",
    "audio3d.cpp", "audio3d.h", "audioSpeakerArray.cpp", "spatialRenderer.cpp",
    "spatialRenderer.h", "avPlayer.cpp", "libAudio.cpp", "libAudio2.cpp", "libVoice.cpp",
    "ngs2.cpp", "ngs2.h", "dualSenseHaptics.cpp", "dualSenseHaptics.h",
    "dualSenseBluetooth.cpp", "dualSenseBluetooth.h", "ajm", "retired_audio_tests",
)
TARGETS = (
    "kyty_spatial_audio", "audio_propagation_tests", "avplayer_file_tests",
    "audio_out2_port_tests", "audio_out_timing_tests", "ajm_resample_tests",
    "ngs2_sampler_tests", "voice_tests", "pad_haptics_tests",
)
DEPS = ("OpenAL", "openal-soft", "LibAtrac9", "opus_SOURCE_DIR", "FetchContent_Declare(opus")
OPTIONS = ("audio_input_device", "audio_output", "audio_3d_enabled", "Audio3dEnabled",
           "GetAudioInputDevice", "GetAudioOutput", "AudioUnderruns")
SOURCE_PATTERN = re.compile(
    r"\bLibs::(?:(?:Audio|Ajm|Acm|AvPlayer|Ngs2)|Controller::DualSense(?:Haptics|Bluetooth))\b"
    r"|\bInit(?:Audio_1\w*|Voice_1)\b"
    r'|#include\s+["<](?:libs/)?(?:audio(?:_internal|3d)?\.h|ajm/|acm\.h|avPlayer|spatialRenderer\.h|ngs2\.h|dualSense(?:Haptics|Bluetooth)\.h)'
)


def tracked_files():
    data = subprocess.check_output(["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"], cwd=ROOT)
    return sorted({ROOT / p.decode("utf-8") for p in data.split(b"\0") if p})


def check(build=None):
    errors = []
    for name in REMOVED:
        if (VENDOR / "src/libs" / name).exists():
            errors.append(f"retired source exists: {name}")
    scanned = 0
    for path in tracked_files():
        if not path.is_file():
            continue
        rel = path.relative_to(ROOT).as_posix()
        # Patch series must still reproduce upstream -> migrated -> removed.
        # Audit/history pages and this negative inventory intentionally name deletions.
        if rel.startswith("third_party/KytyPS5/"):
            if path.suffix not in {".cpp", ".h", ".hpp", ".c", ".cc", ".txt", ".ui", ".cmake", ".yml", ".yaml"} and path.name not in {"PINNED", ".gitmodules"}:
                continue
            scanned += 1
            for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                if SOURCE_PATTERN.search(line) or any(t in line for t in TARGETS + DEPS + OPTIONS) or (path.suffix in {".txt", ".cmake"} and re.search(r"\bopus\b", line)):
                    errors.append(f"{rel}:{number}: {line.strip()}")
        elif rel.startswith((".github/", "third_party/KytyPS5/.github/")):
            for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                if any(t in line for t in TARGETS + DEPS) or re.search(r"\bopus\b", line):
                    errors.append(f"{rel}:{number}: {line.strip()}")
    for source in ("SDL3", "ffmpeg-core"):
        if f"submodule 3rdparty/{source} " not in (VENDOR / "PINNED").read_text():
            errors.append(f"required shared dependency missing from PINNED: {source}")
    cmake = (VENDOR / "CMakeLists.txt").read_text()
    if "SDL3::SDL3-static" not in cmake or "FFmpeg::ffmpeg" not in cmake:
        errors.append("required shared SDL3/FFmpeg linkage missing")
    result = {"retired_inventory_paths_absent": len(REMOVED), "retired_targets_absent": len(TARGETS),
              "tracked_vendor_files_scanned": scanned, "kept_dependencies": ["SDL3", "FFmpeg"],
              "device_or_title_executed": False}
    if build:
        build = build.resolve()
        cache = (build / "CMakeCache.txt").read_text(encoding="utf-8")
        ninja = next(line.split("=", 1)[1] for line in cache.splitlines() if line.startswith("CMAKE_MAKE_PROGRAM:"))
        for args in (("targets", "all"), ("commands", "kyty_emulator")):
            graph = subprocess.check_output([ninja, "-C", str(build), "-t", *args], text=True, encoding="utf-8")
            if re.search(r"\bopus\b", graph):
                errors.append("generated build graph contains retired C Opus dependency")
            for name in TARGETS + DEPS:
                if name in graph:
                    errors.append(f"generated build graph contains {name}")
            for name in REMOVED:
                if name not in {"ajm", "retired_audio_tests"} and f"/libs/{name}" in graph.replace("\\", "/"):
                    errors.append(f"generated build graph contains retired source {name}")
        result["ninja_graph"] = "no retired sources, targets or dependencies"
        result["build"] = str(build)
    if errors:
        raise SystemExit("\n".join(errors))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--build", type=Path)
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    result = check(args.build)
    output = json.dumps(result, indent=2) + "\n"
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(output, encoding="utf-8")
    print(output, end="")


if __name__ == "__main__":
    main()
