"""r63-toolkit: native owner of PrepareSelectedRenderTargets' depth/stencil clear arm.

ELF VAs; PE RVA = VA + 0x10000. Bridge: skylinevice_reader_choke_depth_arm in
startup_reader_chokes.rs; 0 stock, 1 native, anything else -> focused UD2 with
every register restored.

  DEPTH-ARM 01989CBF  `mov rbx,[r12+12510h]` (8 bytes), the first instruction of
            the arm selected by `cmp byte [rbp-8DCh],0; jz 01989EDA` at 01989CAB.
            The arm's first call is the lazy Toolkit bank 01989CDA -> 00001340;
            it dominates every HTILE fill (031DD2E0, 02CF6030) and clearTexture
            (03149700) call of the arm. Inputs: r12 = ctx (reloaded at 01989CB2),
            byte [rbp-894h] = depth-clear request (caller DL, 019895C3), byte
            [rbp-8A0h] = stencil-clear selection (rewritten at 01989956/0198999B,
            read by the arm at 01989DD5).
            stock  -> replay the 8-byte load, continue the original arm.
            native -> resume 01989EDA (stock CPU invalidations: ctx+123B8 |=
                      0x700002F0FF, ctx+18 = 0, ctx+1E728 = 0; r15d untouched as
                      on the arm's own early exits 01989CE1/01989DCC/01989DE3).

Independent of install_reader_chokes (SELECT at 01989580 entry, MATERIALIZE at
01989C88); no other installer byte-checks this window. The export is appended
at the end of the arena IAT (existing ordinals unchanged).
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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

DEPTH_ARM = sym("ReaderDepthArmDepthArm")
DEPTH_ARM_BYTES = "498b9c2410250100"      # mov rbx, [r12+0x12510]
DEPTH_ARM_RESUME = sym("ReaderDepthArmDepthArmResume")             # mov rax, 0x700002F0FF; or [r12+123B8h], rax ...
ANCHORS = (
    (sym("ReaderDepthArmAnchorsAnchor3"), "80bd24f7ffff00"),       # cmp byte [rbp-8DCh], 0
    (sym("ReaderDepthArmAnchorsAnchor4"), "4c8ba598f7ffff"),       # mov r12, [rbp-868h]  (ctx)
    (sym("ReaderDepthArmAnchorsAnchor5"), "0f841b020000"),         # jz 01989EDA
    (sym("ReaderDepthArmAnchorsAnchor6"), "e8617667fe"),           # call InitAgcToolkitProgramBank (dominated by the cut)
    (sym("ReaderDepthArmAnchorsAnchor7"), "848d6cf7ffff"),         # test [rbp-894h], cl   (depth request)
    (sym("ReaderDepthArmAnchorsAnchor8"), "8b8d60f7ffff"),         # mov ecx, [rbp-8A0h]  (stencil selection)
    (DEPTH_ARM_RESUME, "48b8fff0020070000000"),
    (DEPTH_ARM_RESUME + 10, "8bb540f7ffff"),
)
WINDOWS = ((DEPTH_ARM, DEPTH_ARM_BYTES),)
SYMBOL = b"skylinevice_reader_choke_depth_arm"
EXPORTS = (SYMBOL,)


def depth_arm_thunk(base, iats):
    t = _Thunk(base, _pe(DEPTH_ARM), DEPTH_ARM_BYTES, iats)
    t.emit("4c89e6")          # rsi = ctx (r12)
    t.emit("0fb6956cf7ffff")  # edx = byte [rbp-0x894]  depth-clear request
    t.emit("0fb68d60f7ffff")  # ecx = byte [rbp-0x8a0]  stencil-clear selection
    t.image()                 # rdi = image base
    t.call("depth_arm")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()                # no RIP-relative operand in the window
    t.at("native")
    t.restore()
    t.resume(DEPTH_ARM_RESUME)
    return t.finish()


def install_reader_depth_arm(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """All byte checks precede the retarget. Returns the number of cuts."""
    for elf, original in WINDOWS + ANCHORS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected reader depth-arm bytes at ELF {elf:#010x}")
    iats = {"depth_arm": export_iat_rva(SYMBOL)}
    address = scene_code_rva + len(scene_code)
    code = depth_arm_thunk(address, iats)
    app_retarget(_pe(DEPTH_ARM), DEPTH_ARM_BYTES, address, b"\xe9")
    scene_code.extend(code)
    return 1
