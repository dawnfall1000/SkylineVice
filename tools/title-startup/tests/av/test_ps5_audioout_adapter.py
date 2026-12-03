#!/usr/bin/env python3
"""Windows fixture for the audio/video adapter patches against the pinned AnyPS5 revision.

Checks, without editing the pinned tree or booting the title:
  1. both patches apply to the pristine pinned blobs (read from git) and add no comments;
  2. the patched sources still compile as the provider is built;
  3. the patched legacy AudioOut routing, extracted verbatim from the patched file, drives a mock
     host bridge (the six skylinevice_audio_out_* exports) and falls back to SDL2 (dummy driver)
     when the bridge is absent or ANYPS5_AUDIO_DEVICE is set;
  4. the original sceVideoOutClose, extracted verbatim, constructs the driver and throws for the
     unopened handle 0 that the native startup path leaves in 0E3BD530, and the patched one returns
     VIDEO_OUT_ERROR_INVALID_HANDLE without constructing it;
  5. with --cargo, the Rust SDL3 stream adapter round-trips PCM on the SDL3 dummy driver.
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
import difflib
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = _SV_ROOT
ANYPS5 = REPO / "external" / "AnyPS5"
PIN = "184c5100c16702818cf09639a47ff1b17024943a"
BUILD = REPO / "target" / "anyps5-current-full"
GXX = Path("C:/msys64/ucrt64/bin/g++.exe")
AUDIO = "core/libs/prx/libSceAudioOut/src/AudioOut.cpp"
VIDEO = "core/libs/prx/libSceVideoOut/src/Output.cpp"
PATCHES = {
    AUDIO: REPO / "tools/title-startup/audio-out-sdl3-anyps5.patch",
    VIDEO: REPO / "tools/title-startup/videoout-close-anyps5.patch",
}

failures = []


def check(condition, message):
    print(("ok   " if condition else "FAIL ") + message)
    if not condition:
        failures.append(message)


def env():
    value = dict(os.environ)
    value["PATH"] = str(GXX.parent) + os.pathsep + value["PATH"]
    return value


def git_blob(relative):
    return subprocess.run(
        ["git", "-C", str(ANYPS5), "show", f"HEAD:{relative}"], capture_output=True, check=True
    ).stdout.decode("utf-8")


def apply_patch(root, relative):
    patch = PATCHES[relative]
    result = subprocess.run(
        ["git", "apply", "--no-index", "--check", str(patch)],
        cwd=root,
        capture_output=True,
        text=True,
        env={**os.environ, "GIT_CEILING_DIRECTORIES": str(root.parent)},
    )
    if result.returncode != 0:
        return result.stderr
    subprocess.run(
        ["git", "apply", "--no-index", str(patch)],
        cwd=root,
        check=True,
        env={**os.environ, "GIT_CEILING_DIRECTORIES": str(root.parent)},
    )
    return ""


def compile_flags(root, provider=True):
    forced = ["-include", f"{ANYPS5}/core/libs/prx/libc/include/HostStandardStreams.hpp"] if provider else []
    return [
        "-DAPS5_ENABLE_TIMING_LOG=0",
        "-std=gnu++20",
        *forced,
        f"-I{root}/core/libs",
        f"-I{ANYPS5}/core/libs",
        f"-I{ANYPS5}/3rdparty/SDL2/include",
        f"-I{BUILD}/3rdparty/SDL2/include",
        f"-I{BUILD}/3rdparty/SDL2/include/SDL2",
        f"-I{BUILD}/3rdparty/SDL2/include-config-release/SDL2",
    ]


def run(command, cwd=None, extra_env=None):
    merged = env()
    merged.update(extra_env or {})
    return subprocess.run(command, capture_output=True, text=True, cwd=cwd, env=merged)


def region(text, start, end):
    begin = text.index(start)
    return text[begin : text.index(end, begin)]


MOCK_DLL = r"""
#include <cstdint>
#include <cstring>
#include <vector>
#define EXPORT extern "C" __declspec(dllexport)
static std::uint32_t g_freq, g_channels, g_format, g_opens, g_closes, g_closed_id, g_clears;
static int g_queued, g_running = 1, g_fail_open;
static std::vector<unsigned char> g_pcm;
EXPORT std::uint32_t skylinevice_audio_out_open(std::uint32_t freq, std::uint32_t channels, std::uint32_t format) {
    if (g_fail_open) return 0;
    g_freq = freq; g_channels = channels; g_format = format; ++g_opens;
    return 7;
}
EXPORT int skylinevice_audio_out_put(std::uint32_t id, const void* data, std::uint32_t bytes) {
    if (id != 7 || data == nullptr) return 0;
    const auto* raw = static_cast<const unsigned char*>(data);
    g_pcm.insert(g_pcm.end(), raw, raw + bytes);
    g_queued += static_cast<int>(bytes);
    return 1;
}
EXPORT int skylinevice_audio_out_queued(std::uint32_t id) { return id == 7 ? g_queued : -1; }
EXPORT int skylinevice_audio_out_clear(std::uint32_t id) { if (id != 7) return 0; g_queued = 0; ++g_clears; return 1; }
EXPORT int skylinevice_audio_out_running(std::uint32_t id) { return id == 7 ? g_running : 0; }
EXPORT void skylinevice_audio_out_close(std::uint32_t id) { ++g_closes; g_closed_id = id; }
EXPORT std::uint32_t mock_opens() { return g_opens; }
EXPORT std::uint32_t mock_closes() { return g_closes; }
EXPORT std::uint32_t mock_closed_id() { return g_closed_id; }
EXPORT std::uint32_t mock_clears() { return g_clears; }
EXPORT std::uint32_t mock_freq() { return g_freq; }
EXPORT std::uint32_t mock_channels() { return g_channels; }
EXPORT std::uint32_t mock_format() { return g_format; }
EXPORT std::uint32_t mock_pcm_size() { return static_cast<std::uint32_t>(g_pcm.size()); }
EXPORT unsigned char mock_pcm_byte(std::uint32_t index) { return g_pcm[index]; }
EXPORT void mock_consume(int bytes) { g_queued = g_queued > bytes ? g_queued - bytes : 0; }
EXPORT void mock_set_running(int value) { g_running = value; }
EXPORT void mock_set_fail_open(int value) { g_fail_open = value; }
"""

AUDIO_HARNESS = r"""
#define SDL_MAIN_HANDLED
#include "SDL.h"
#include <windows.h>
#include <atomic>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <mutex>
#include <stdexcept>
#include <string>
#include <vector>
#include "prx/libSceAudioOut/include/OutputDevice.hpp"
#include "prx/libSceAudioOut/include/AudioOutSdl.hpp"

#define APS5_LOG_OUT(...) std::fprintf(stderr, __VA_ARGS__)

int InitializeSdlAudio_nid_no_patch() {
    if ((SDL_WasInit(SDL_INIT_AUDIO) & SDL_INIT_AUDIO) != 0) return 0;
    return SDL_InitSubSystem(SDL_INIT_AUDIO);
}
bool WasapiDefaultOutputAbsent_nid_no_patch() { return false; }

@FORMAT@
@BRIDGE@
@SELECTED@
@SETTINGS@
@OPEN@
@CLOSE@

static int failures = 0;
#define CHECK(condition) do { if (!(condition)) { std::printf("HARNESS FAIL line %d: %s\n", __LINE__, #condition); ++failures; } } while (0)

using U32Fn = std::uint32_t (*)();
using VoidI = void (*)(int);
static HMODULE g_mock = nullptr;
template <typename T> static T mock(const char* name) { return reinterpret_cast<T>(reinterpret_cast<void*>(GetProcAddress(g_mock, name))); }

int main() {
    DeviceSettings settings{48000, Format::F32Stereo, 2, 1024};
    std::vector<float> pcm(1024 * 2, 0.25f);
    const auto bytes = static_cast<std::uint32_t>(pcm.size() * sizeof(float));

    _putenv("SDL_AUDIODRIVER=dummy");
    _putenv("ANYPS5_AUDIO_DEVICE=nonexistent-endpoint");
    CHECK(!bridgeAvailable());
    SDL_AudioSpec obtained{};
    SDL_AudioDeviceID stock = openOutputDevice(settings, obtained);
    CHECK(stock != 0 && !bridgeDevice(stock));
    CHECK(obtained.channels == 2);
    CHECK(queueDevice(stock, pcm.data(), bytes));
    CHECK(deviceQueuedBytes(stock) <= bytes);
    clearDeviceQueue(stock);
    CHECK(deviceQueuedBytes(stock) == 0);
    CHECK(!deviceStopped(stock));
    closeHostDevice(stock);

    _putenv("ANYPS5_AUDIO_DEVICE=");
    CHECK(!bridgeAvailable());
    stock = openOutputDevice(settings, obtained);
    CHECK(stock != 0 && !bridgeDevice(stock));
    closeHostDevice(stock);

    g_mock = LoadLibraryA("skylinevice_arena.dll");
    CHECK(g_mock != nullptr);
    if (g_mock == nullptr) return 2;

    _putenv("ANYPS5_AUDIO_DEVICE=nonexistent-endpoint");
    CHECK(!bridgeAvailable());
    _putenv("ANYPS5_AUDIO_DEVICE=");
    CHECK(bridgeAvailable());

    mock<VoidI>("mock_set_fail_open")(1);
    SDL_AudioDeviceID fallback = openOutputDevice(settings, obtained);
    CHECK(fallback != 0 && !bridgeDevice(fallback));
    closeHostDevice(fallback);
    mock<VoidI>("mock_set_fail_open")(0);
    CHECK(mock<U32Fn>("mock_opens")() == 0);

    SDL_AudioDeviceID device = openOutputDevice(settings, obtained);
    CHECK(bridgeDevice(device));
    CHECK((device & ~BRIDGE_DEVICE_FLAG) == 7);
    CHECK(mock<U32Fn>("mock_opens")() == 1);
    CHECK(mock<U32Fn>("mock_freq")() == 48000);
    CHECK(mock<U32Fn>("mock_channels")() == 2);
    CHECK(mock<U32Fn>("mock_format")() == 1);
    CHECK(obtained.freq == 48000 && obtained.channels == 2 && obtained.samples == 1024);

    CHECK(queueDevice(device, pcm.data(), bytes));
    CHECK(mock<U32Fn>("mock_pcm_size")() == bytes);
    float first = 0;
    unsigned char raw[4];
    for (int i = 0; i < 4; ++i) raw[i] = mock<unsigned char (*)(std::uint32_t)>("mock_pcm_byte")(i);
    std::memcpy(&first, raw, 4);
    CHECK(first == 0.25f);
    CHECK(deviceQueuedBytes(device) == bytes);
    mock<VoidI>("mock_consume")(1000);
    CHECK(deviceQueuedBytes(device) == bytes - 1000);
    clearDeviceQueue(device);
    CHECK(deviceQueuedBytes(device) == 0);
    CHECK(mock<U32Fn>("mock_clears")() == 1);
    CHECK(!deviceStopped(device));
    mock<VoidI>("mock_set_running")(0);
    CHECK(deviceStopped(device));
    mock<VoidI>("mock_set_running")(1);
    CHECK(queueFailure(device) == "SDL3 audio stream put failed");
    closeHostDevice(device);
    CHECK(mock<U32Fn>("mock_closes")() == 1);
    CHECK(mock<U32Fn>("mock_closed_id")() == 7);
    std::printf("AUDIO HARNESS %s\n", failures == 0 ? "PASS" : "FAIL");
    return failures == 0 ? 0 : 1;
}
"""

VIDEO_HARNESS = r"""
#include <atomic>
#include <cstdio>
#include <stdexcept>
#include <string>

#define APS5_VABI
struct ProcessShutdown {};
[[noreturn]] static void LibcAwaitExit_nid_postfix() { std::terminate(); }
static constexpr int VIDEO_OUT_ERROR_INVALID_HANDLE = -2144796661;
static constexpr int VIDEO_OUT_NUM_MAX = 4;

struct VideoOutDriver {
    static int constructed;
    static int closes;
    static VideoOutDriver& Get() {
        static VideoOutDriver instance = (++constructed, VideoOutDriver{});
        return instance;
    }
    bool HasConfig(int handle) { return handle == 2; }
    bool Close(int handle) {
        if (!(handle > 0 && handle < VIDEO_OUT_NUM_MAX && handle == 2)) throw std::runtime_error("invalid close handle");
        ++closes;
        return true;
    }
};
int VideoOutDriver::constructed = 0;
int VideoOutDriver::closes = 0;

@FLAG@
extern "C" {
@CLOSE@
}

static int failures = 0;
#define CHECK(condition) do { if (!(condition)) { std::printf("HARNESS FAIL line %d: %s\n", __LINE__, #condition); ++failures; } } while (0)

int main(int argc, char** argv) {
    const bool patched = argc > 1 && std::string(argv[1]) == "patched";
    bool threw = false;
    int result = 0;
    try { result = sceVideoOutClose(0); } catch (const std::runtime_error&) { threw = true; }
    if (patched) {
        CHECK(!threw);
        CHECK(result == VIDEO_OUT_ERROR_INVALID_HANDLE);
        CHECK(VideoOutDriver::constructed == 0);
        for (int handle : {-1, 0, 4, 1, 2, 100}) CHECK(sceVideoOutClose(handle) == VIDEO_OUT_ERROR_INVALID_HANDLE);
        CHECK(VideoOutDriver::constructed == 0);
        g_videoOutEverOpened.store(true);
        CHECK(sceVideoOutClose(0) == VIDEO_OUT_ERROR_INVALID_HANDLE);
        CHECK(sceVideoOutClose(1) == VIDEO_OUT_ERROR_INVALID_HANDLE);
        CHECK(VideoOutDriver::closes == 0);
        CHECK(sceVideoOutClose(2) == 0);
        CHECK(VideoOutDriver::closes == 1);
    } else {
        CHECK(threw);
        CHECK(VideoOutDriver::constructed == 1);
    }
    std::printf("VIDEO HARNESS %s %s\n", patched ? "patched" : "original", failures == 0 ? "PASS" : "FAIL");
    return failures == 0 ? 0 : 1;
}
"""


def build_audio_harness(work, tree, source):
    text = source
    pieces = {
        "@FORMAT@": region(text, "enum class Format {", "static std::uint32_t bytesPerSample"),
        "@BRIDGE@": region(text, "static constexpr SDL_AudioDeviceID BRIDGE_DEVICE_FLAG", "static const char* selectedOutputDevice"),
        "@SELECTED@": region(text, "static const char* selectedOutputDevice", "struct DeviceSettings {"),
        "@SETTINGS@": region(text, "struct DeviceSettings {", "static DeviceSettings deviceSettings("),
        "@OPEN@": region(text, "static SDL_AudioDeviceID openOutputDevice", "static bool openDevice(Port& port)"),
        "@CLOSE@": region(text, "static void closeHostDevice", "static void closeDevice(Port& port)"),
    }
    harness = AUDIO_HARNESS
    for key, value in pieces.items():
        harness = harness.replace(key, value)
    (work / "audio_harness.cpp").write_text(harness, encoding="utf-8", newline="\n")
    (work / "mock_arena.cpp").write_text(MOCK_DLL, encoding="utf-8", newline="\n")
    flags = compile_flags(tree, provider=False)
    dll = run([str(GXX), "-shared", "-O1", "-std=gnu++20", "-o", str(work / "skylinevice_arena.dll"), str(work / "mock_arena.cpp"), "-static-libgcc", "-static-libstdc++"])
    check(dll.returncode == 0, "mock skylinevice_arena.dll builds " + dll.stderr[:300])
    exe = run(
        [str(GXX), "-O1", *flags, "-o", str(work / "audio_harness.exe"), str(work / "audio_harness.cpp"),
         str(BUILD / "3rdparty/SDL2/libSDL2.a"), "-lm", "-ldinput8", "-ldxguid", "-luser32", "-lgdi32", "-lwinmm",
         "-limm32", "-lole32", "-loleaut32", "-lshell32", "-lsetupapi", "-lversion", "-luuid", "-lcfgmgr32",
         "-static-libgcc", "-static-libstdc++"]
    )
    check(exe.returncode == 0, "audio harness builds " + exe.stderr[:1200])
    return exe.returncode == 0 and dll.returncode == 0


def build_video_harness(work, source, label):
    flag = "static std::atomic<bool> g_videoOutEverOpened{false};"
    close_text = region(source, "int APS5_VABI sceVideoOutClose(int handle) try {", "int APS5_VABI sceVideoOutGetDeviceCapabilityInfo_")
    harness = VIDEO_HARNESS.replace("@FLAG@", flag).replace("@CLOSE@", close_text)
    path = work / f"video_{label}.cpp"
    path.write_text(harness, encoding="utf-8", newline="\n")
    exe = run([str(GXX), "-O1", "-std=gnu++20", "-o", str(work / f"video_{label}.exe"), str(path), "-static-libgcc", "-static-libstdc++"])
    check(exe.returncode == 0, f"video {label} harness builds " + exe.stderr[:800])
    return exe.returncode == 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--cargo", action="store_true")
    parser.add_argument("--keep", action="store_true")
    args = parser.parse_args()

    head = subprocess.run(["git", "-C", str(ANYPS5), "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    check(head == PIN, f"pinned AnyPS5 revision {head}")

    scratch = REPO / "target" / "wk-avadapters"
    scratch.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix="fx-", dir=scratch))
    try:
        orig = work / "orig"
        patched = work / "patched"
        for relative in (AUDIO, VIDEO):
            for root in (orig, patched):
                destination = root / relative
                destination.parent.mkdir(parents=True, exist_ok=True)
                destination.write_text(git_blob(relative), encoding="utf-8", newline="\n")
        for library in ("libSceAudioOut", "libSceVideoOut"):
            archive = subprocess.run(["git", "-C", str(ANYPS5), "archive", "HEAD", f"core/libs/prx/{library}"], capture_output=True, check=True).stdout
            for root in (orig, patched):
                subprocess.run(["tar", "-x", "-k", "-C", str(root)], input=archive, check=True)
        for relative in (AUDIO, VIDEO):
            message = apply_patch(patched, relative)
            check(message == "", f"{PATCHES[relative].name} applies to the pinned blob {message[:200]}")
        for relative in (AUDIO, VIDEO):
            before = (orig / relative).read_text(encoding="utf-8").splitlines()
            after = (patched / relative).read_text(encoding="utf-8").splitlines()
            added = [l[1:] for l in difflib.ndiff(before, after) if l.startswith("+ ")]
            comments = [l for l in added if re.search(r"(^|\s)//|/\*", l)]
            check(not comments, f"{Path(relative).name}: patch adds no comments {comments[:2]}")

        for name, relative in (("AudioOut", AUDIO), ("Output", VIDEO)):
            result = run([str(GXX), "-fsyntax-only", *compile_flags(patched), str(patched / relative)])
            check(result.returncode == 0, f"patched {name}.cpp compiles {result.stderr[:600]}")

        audio_text = (patched / AUDIO).read_text(encoding="utf-8")
        if build_audio_harness(work, patched, audio_text):
            result = run([str(work / "audio_harness.exe")], cwd=work)
            print(result.stdout.strip(), result.stderr.strip()[-400:])
            check(result.returncode == 0 and "AUDIO HARNESS PASS" in result.stdout, "audio routing harness passes")

        for label, root in (("original", orig), ("patched", patched)):
            if build_video_harness(work, (root / VIDEO).read_text(encoding="utf-8"), label):
                result = run([str(work / f"video_{label}.exe"), label])
                print(result.stdout.strip())
                check(result.returncode == 0 and "PASS" in result.stdout, f"sceVideoOutClose {label} behaves as specified")

        if args.cargo:
            fixture = REPO / "target/wk-avadapters/fixture"
            cargo = subprocess.run(
                ["cargo", "test", "--release", "--", "--include-ignored"],
                cwd=fixture,
                capture_output=True,
                text=True,
                env={**os.environ, "CARGO_TARGET_DIR": str(REPO / "target/wk-avadapters/cargo"), "CARGO_BUILD_JOBS": "2", "CMAKE_BUILD_PARALLEL_LEVEL": "1"},
            )
            print(cargo.stdout[-600:])
            check(cargo.returncode == 0 and "3 passed" in cargo.stdout, "Rust SDL3 adapter fixture passes")
    finally:
        if not args.keep:
            shutil.rmtree(work, ignore_errors=True)
    print("FAILURES:" if failures else "ALL PASS", *failures, sep="\n" if failures else " ")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
