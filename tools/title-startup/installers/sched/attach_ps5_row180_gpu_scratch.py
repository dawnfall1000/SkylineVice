"""Checked owner, retirement and reader guards for the 063EF5E0 GPU scratch reservation.

ELF VAs; PE RVA = VA + 0x10000. The producer thunk replaces the reservation
block 063F02D2..063F0317 (cmp/alloc/publish/02E854F0) and keeps the stock CPU
tail of 02E854F0 by recreating its frame and resuming at 02E8557F.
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


from installers.symbols import sym
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_PREPARE = b"skylinevice_prepare_row180_gpu_scratch"
_RETIRE = b"skylinevice_retire_row180_gpu_scratch"
_GUARD = b"skylinevice_guard_row180_gpu_scratch"
EXPORTS = (_PREPARE, _RETIRE, _GUARD)

PRODUCER = sym("Row180GpuScratchProducer")
CONTINUATION = sym("Row180GpuScratchContinuation")
ALLOCATOR_FAILURE = sym("Row180GpuScratchAllocatorFailure")
TAIL_ENTRY = sym("Row180GpuScratchTailEntry")
TAIL_RESUME = sym("Row180GpuScratchTailResume")
COMMAND_STORAGE_ALLOCATOR = sym("Row180GpuScratchCommandStorageAllocator")
STACK_GUARD_SLOT = sym("PrimTextureviewGuardSlot")
RETIRE = sym("Row180GpuScratchRetire")
READS = (sym("Row180GpuScratchWindowsAnchor11"), sym("Row180GpuScratchWindowsAnchor12"))

# Patched windows (ELF VA, original bytes).
WINDOWS = (
    (PRODUCER, "48833d06a79d0500"),
    (RETIRE, "488b3dd10ec507"),
    (sym("Row180GpuScratchWindowsAnchor11"), "4c8b0d80519d05"),
    (sym("Row180GpuScratchWindowsAnchor12"), "4c8b0d3b519d05"),
)

# Byte-checked only: the semantics the thunks rely on.
_CHECKS = (
    # Reservation block: one-shot jnz, 0x4000000/0x100 allocation, failure
    # path, publication to 0BDCA9E0 and the call to 02E854F0.
    (sym("Row180GpuScratchChecksAnchor13"), "753b488b1ddd0e3a08be00000004ba00010000488b034889dfff104885c0750e"
                 "807b18010f84c6060000cd4131c04889c7488905cea69d05e8d951a9fc"),
    (CONTINUATION, "c5f857c0"),
    # 02E854F0 frame: push rbp; mov rbp,rsp; push r14; push rbx; sub rsp,50h;
    # mov r14,[guard slot]; vxorps; mov rax,[r14]; mov [rbp-18h],rax.
    (TAIL_ENTRY, "554889e54156534883ec504c8b35a64a5607c5f857c0498b06488945e8"),
    # The descriptor publication that faults on the null global table.
    (sym("Row180GpuScratchChecksAnchor14"), "488b05b69b530bc5f8114010c5f81003c5f81100"),
    # Stock CPU tail through the epilogue and its two release blocks.
    (TAIL_RESUME, "c605baeb4f0b01488b3593eb4f0b4885f6757f488b3d17bc900bbe00a01e00"
                  "ba10000000e8d81a010048890571eb4f0b48c70576eb4f0b00000000488b35"
                  "67eb4f0b4885f6755d488b3de3bb900bbe00a01e00ba10000000e8a41a0100"
                  "48890545eb4f0b48c7054aeb4f0b00000000c7054ceb4f0b00000000498b06"
                  "483b45e875094883c4505b415e5dc3e8f1330e060f0b488b3d98bb900b488b"
                  "07ff5010e96fffffff488b3d86bb900b488b07ff5010eb94"),
    # Teardown continuation after the cell read.
    (sym("Row180GpuScratchChecksAnchor15"), "48c705aeabc307000000004885ff0f8583030000"),
)


def _rip_target(elf, encoded, disp_offset, length):
    """ELF VA addressed by a RIP-relative instruction at `elf`."""
    disp = struct.unpack_from("<i", bytes.fromhex(encoded), disp_offset)[0]
    return elf + length + disp


def install_row180_gpu_scratch(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Verify every window first; patches are applied only if all checks pass."""
    iats = {
        "prepare": export_iat_rva(_PREPARE),
        "retire": export_iat_rva(_RETIRE),
        "guard": export_iat_rva(_GUARD),
    }

    def check(site, original):
        blob = bytes.fromhex(original)
        if read_bytes(_pe(site), len(blob)) != blob:
            raise ValueError(f"Unexpected GPU scratch bytes at ELF {site:#x}")

    for site, original in WINDOWS + _CHECKS:
        check(site, original)
    if _rip_target(PRODUCER, WINDOWS[0][1], 3, 8) != sym("Row180GpuScratchRow180GpuScratchGlobal16"):
        raise ValueError("GPU scratch cell moved")
    if _rip_target(sym("Row180GpuScratchRow180GpuScratchAnchor17"), "488b1ddd0e3a08", 3, 7) != COMMAND_STORAGE_ALLOCATOR:
        raise ValueError("GPU scratch allocator moved")
    if _rip_target(sym("Row180GpuScratchRow180GpuScratchAnchor18"), "4c8b35a64a5607", 3, 7) != STACK_GUARD_SLOT:
        raise ValueError("GPU scratch tail guard slot moved")
    for site, original in WINDOWS[1:]:
        if _rip_target(site, original, 3, 7) != sym("Row180GpuScratchRow180GpuScratchGlobal16"):
            raise ValueError(f"GPU scratch reader at ELF {site:#x} reads another cell")

    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []

    def begin(site, original):
        addr = base + len(fragment)
        patches.append((_pe(site), original, addr, b"\xe9"))
        return _Thunk(addr, _pe(site), original, iats)

    t = begin(*WINDOWS[0])
    t.image()
    t.call("prepare")
    t.emit("83f801")
    t.rel("0f84", "created")
    t.emit("83f804")
    t.rel("0f84", "present")
    t.emit("83f803")
    t.rel("0f84", "exhausted")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay(3, 8)  # Stock cmp; the original jnz decides.
    t.at("created")
    t.restore()
    t.rel("e8", "tail")  # Same RSP as the original 063F0312 call.
    t.rel("e9", _pe(CONTINUATION))
    t.at("present")
    t.restore()
    t.rel("e9", _pe(CONTINUATION))
    t.at("exhausted")
    t.restore()
    t.rel("488b1d", _pe(COMMAND_STORAGE_ALLOCATOR))  # RBX as at 063F02DC.
    t.emit("31c0")
    t.rel("e9", _pe(ALLOCATOR_FAILURE))
    t.at("tail")
    t.emit("554889e54156534883ec50")
    t.rel("4c8b35", _pe(STACK_GUARD_SLOT))
    t.emit("498b06488945e8")
    t.rel("e9", _pe(TAIL_RESUME))
    fragment.extend(t.finish())

    t = begin(*WINDOWS[1])
    t.image()
    t.call("retire")
    t.emit("84c0")
    t.rel("0f84", "reject")
    t.restore()
    t.replay(3, 7)
    fragment.extend(t.finish())

    for site, original in WINDOWS[2:]:
        t = begin(site, original)
        t.emit(b"\xbe" + struct.pack("<I", site))
        t.image()
        t.call("guard")
        t.emit("84c0")
        t.rel("0f84", "reject")
        t.restore()
        t.replay(3, 7)
        fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(patches)
