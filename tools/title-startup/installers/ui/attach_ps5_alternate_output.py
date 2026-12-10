"""r436: native owner of the UI-only output frame callback 05308C40 (S8 cuts K0..K9).

Spec: ``docs/engine/native-renderer-spec/S8-alternate-output`` (spec.md, cuts.tsv). ELF VAs;
PE RVA = VA + 0x10000. Every window is byte-checked (``app_retarget``) and none touches a
converter TLS shim (``mov reg, fs:[0]``, 9 bytes); every thunk is entered by ``jmp`` from the
callback body, where rsp is 16-byte aligned (prologue: 6 pushes + ``sub rsp,0x28``).

| cut | window (len) | rejoin | native |
|-----|--------------|--------|--------|
| K0  | 05308CE4 ``call 011F5120`` (5) | 05308CE9 | ``skylinevice_set_regular_frame_mode(image, ctx, 0xBB)`` (same thunk as 0113C9EA) |
| K1  | 05308D82 presets (6) | 05308E5D | op PRESETS (logs the ids; ctx-only block skipped) |
| K2a | 05308F15 ``E7BBB58[E7BB968]`` address (17) | 05308F26 | ``skylinevice_regular_primary_color_token(image)`` -> ``[rbp-0x40]``, ``rax = &[rbp-0x40]`` |
| K2  | 05308F72 (8) | 05309092 | op ATTACHMENTS(r15, rbx, r12b): offscreen UI colour + depth, title clear |
| K3  | 053090BC (7) | 0530927D | op SECOND_TARGET (log, block O skipped) |
| K5  | 053092AE ``call 011EE4D0`` (5) | 053092B3 | op END_OF_PASS(tls): C353120=0, A96CC44=1, frame floats +0/+0xC |
| K7  | 053093BE flag clear (23) | 053093D5 | op CLOSE_UI(tls): restore + composite of the offscreen UI colour |
| K9  | 053093F1 IM slot (12) | 05309453 | op IM_SLOT (log when nonzero, block U skipped) |
| K8a | 05309677 ``call 02F5F0C0`` (5) | 0530967C | op HDR_BLEND (log, call skipped) |
| K8b | 05309686 ``call 064FDA40`` (5) | 0530968B | op HDR_TO_PRIMARY (log, call skipped) |

K2a is not in the spec's cut table: the stock colour load at 05308F15..05308F2E is the inlined SDR
arm of ``064AA3C0`` and reads ``[[E7BBB58] + 8*[E7BB968]]``; the table pointer ``E7BBB58``
(``WitnessR36C2WitnessG55``) is null natively (every regular owner requires it), so stock would
fault at 05308F2E before K2. The regular route's native owner of the identical arm (0113D77B,
``attach_ps5_regular_mode1``) supplies the selected primary token instead.

Selection probes (decision 10, log only, stock instruction replayed): 05308C40 entry
(``push rbp; mov rbp,rsp; push r15``) and the three queue sites ``lea r12/r14, 05308C40`` at
0411735B, 04117591, 06AAC405. Every volatile GPR, rflags and xmm0..15 are preserved.

Not cut (stock): begin and entry-cut calls (B..F), camera pick and activation (I, J), depth and
colour selection (L, M), the E76B1F8 gate (P), the frame-scheduler once-guard and ordered-UI walk
053092B3..05309373 (record draws ``call [vt+0x30]`` reach the native ordered-UI owners), the
E76B1F8 release (S), the HDR selection branches (T) and the tail jump 05309475.
"""

from pathlib import Path as _SV_Path
import struct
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

from installers.symbols import ANYPS5_TLS_INDEX_RVA, sym
from installers.vkcore.attach_ps5_row181_mirror import _Thunk

_PE = 0x10000
EXPORT = b"skylinevice_alternate_output"
PROBE_EXPORT = b"skylinevice_alternate_output_probe"
EXPORTS = (EXPORT, PROBE_EXPORT)
FRAME_MODE_EXPORT = b"skylinevice_set_regular_frame_mode"   # existing (0113C9EA)
COLOR_TOKEN_EXPORT = b"skylinevice_regular_primary_color_token"  # existing (0113D77B)

CALLBACK = sym("FinishRetailAlternateOutputRenderCallback")  # 05308C40

(OP_PRESETS, OP_ATTACHMENTS, OP_SECOND_TARGET, OP_END_OF_PASS, OP_CLOSE_UI,
 OP_HDR_BLEND, OP_HDR_TO_PRIMARY, OP_IM_SLOT) = range(8)

# name -> (ELF VA, stock bytes, rejoin ELF VA, kind, op)
CUTS = {
    "K0": (sym("AltOutputCutK0FrameMode"), "e837c4eefb", 0x05308CE9, "frame_mode", None),
    "K1": (sym("AltOutputCutK1Presets"), "8a0d3a044609", 0x05308E5D, "op", OP_PRESETS),
    "K2a": (sym("AltOutputCutK2aColorSelect"), "8b054d2a4b0948c1e003480305322c4b09", 0x05308F26, "color_token", None),
    "K2": (sym("AltOutputCutK2Attachments"), "488d55c04c897dc0", 0x05309092, "op", OP_ATTACHMENTS),
    "K3": (sym("AltOutputCutK3SecondTarget"), "4c8bb0d8ffffff", 0x0530927D, "op", OP_SECOND_TARGET),
    "K5": (sym("AltOutputCutK5EndOfPass"), "e81d52eefb", 0x053092B3, "op", OP_END_OF_PASS),
    "K7": (sym("AltOutputCutK7CloseUi"), "488b80d8ffffff80b82c220100017507c6802c22010000", 0x053093D5, "op", OP_CLOSE_UI),
    "K9": (sym("AltOutputCutK9ImSlot"), "0fb7053a1dc1064885c07456", 0x05309453, "op", OP_IM_SLOT),
    "K8a": (sym("AltOutputCutK8aHdrBlend"), "e8445ac5fd", 0x0530967C, "op", OP_HDR_BLEND),
    "K8b": (sym("AltOutputCutK8bHdrToPrimary"), "e8b5431f01", 0x0530968B, "op", OP_HDR_TO_PRIMARY),
}
# Operand loads (before rdi/esi are overwritten): p0 = rdx, p1 = rcx, p2 = r8.
ARGS = {
    "K2": "4c89fa" "4889d9" "450fb6c4",  # mov rdx,r15 ; mov rcx,rbx ; movzx r8d,r12b
    "K8a": "4889fa" "4889f1",            # mov rdx,rdi ; mov rcx,rsi
    "K8b": "4889f1",                     # mov rcx,rsi
}
# Selection probes: ELF VA -> (stock bytes, replay kind).
PROBES = {
    CALLBACK: ("554889e54157", "entry"),
    sym("AltOutputProbeQueueSite1"): ("4c8d25de181f01", "lea_r12"),
    sym("AltOutputProbeQueueSite2"): ("4c8d25a8161f01", "lea_r12"),
    sym("AltOutputProbeQueueSite3"): ("4c8d3534c885fe", "lea_r14"),
}
VOLATILE = ("50", "51", "52", "56", "57", "4150", "4151", "4152", "4153")  # rax rcx rdx rsi rdi r8..r11


def _image(t):
    t.rel("488d3d", 0)  # lea rdi, [PE base]


def _checked_call(t, iat, test):
    t.rel("ff15", iat)
    t.raw(test)          # test al,al / test eax,eax
    ok = t.branch("0f85")
    t.raw("0f0b")        # ud2: the export already logged its refusal
    t.bind([ok])


def emit_cut(base, name, iats):
    """Thunk for cut `name` at RVA `base` (see the module table)."""
    site, _, rejoin, kind, operation = CUTS[name]
    t = _Thunk(base)
    if kind == "frame_mode":
        t.raw("89f2" "4889fe")  # edx = mode, rsi = original context
        _image(t)
        _checked_call(t, iats[FRAME_MODE_EXPORT], "84c0")
    elif kind == "color_token":
        _image(t)
        t.rel("ff15", iats[COLOR_TOKEN_EXPORT])
        t.raw("488945c0")       # mov [rbp-0x40], rax (stock stores r15 there at 05308F76)
        t.raw("488d45c0")       # lea rax, [rbp-0x40]: 05308F2E loads r15 = [rax]
    else:
        t.raw(ARGS.get(name, ""))
        if operation in (OP_END_OF_PASS, OP_CLOSE_UI):
            t.raw("65488b042558000000")        # mov rax, gs:[58h]
            t.rel("8b0d", ANYPS5_TLS_INDEX_RVA)  # mov ecx, [title TLS index]
            t.raw("488b14c8" "4881c240130000")  # rdx = TLS block + 0x1340 (fs:0 view)
        t.raw("be" + struct.pack("<I", operation).hex())
        _image(t)
        _checked_call(t, iats[EXPORT], "85c0")
    t.rel("e9", rejoin + _PE)
    return t


def emit_probe(base, site, kind, probe_iat, length):
    """Log-only probe; restores every volatile register, flags and xmm0..15, replays stock."""
    t = _Thunk(base)
    t.raw("9c")
    for push in VOLATILE:
        t.raw(push)
    t.raw("53" "4889e3" "4883e4f0")        # push rbx ; mov rbx,rsp ; and rsp,-16
    t.raw("4881ec00010000")                # sub rsp, 0x100
    for reg in range(16):
        t.raw(("f3440f7f" if reg >= 8 else "f30f7f") + f"{0x84 | (reg & 7) << 3:02x}24" + struct.pack("<I", reg * 16).hex())
    t.raw("4889c2")                        # rdx = original rax
    t.raw("be" + struct.pack("<I", site).hex())
    _image(t)
    t.rel("ff15", probe_iat)
    for reg in range(16):
        t.raw(("f3440f6f" if reg >= 8 else "f30f6f") + f"{0x84 | (reg & 7) << 3:02x}24" + struct.pack("<I", reg * 16).hex())
    t.raw("4889dc" "5b")                   # mov rsp,rbx ; pop rbx
    for push in reversed(VOLATILE):
        t.raw(_pop(push))
    t.raw("9d")
    if kind == "entry":
        t.raw("554889e54157")
    else:
        t.rel("4c8d25" if kind == "lea_r12" else "4c8d35", CALLBACK + _PE)
    t.rel("e9", site + _PE + length)
    return t


def _pop(push):
    """pop counterpart of a one/two-byte push encoding (50+r / 41 50+r)."""
    return push[:-2] + f"{int(push[-2:], 16) + 8:02x}"


def install_alternate_output(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Byte-checked cuts and probes; returns {name or probe VA: thunk RVA}."""
    iats = {name: export_iat_rva(name) for name in (EXPORT, FRAME_MODE_EXPORT, COLOR_TOKEN_EXPORT)}
    thunks = {}
    for name, (site, original, *_rest) in CUTS.items():
        if read_instructions(site + _PE, len(original) // 2) != bytes.fromhex(original):
            raise ValueError(f"Unexpected alternate-output bytes at {name} {site:08X}")
        thunk = emit_cut(scene_code_rva + len(scene_code), name, iats)
        app_retarget(site + _PE, original, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)
        thunks[name] = thunk.base
    probe_iat = export_iat_rva(PROBE_EXPORT)
    for site, (original, kind) in PROBES.items():
        if read_instructions(site + _PE, len(original) // 2) != bytes.fromhex(original):
            raise ValueError(f"Unexpected alternate-output probe bytes at {site:08X}")
        thunk = emit_probe(scene_code_rva + len(scene_code), site, kind, probe_iat, len(original) // 2)
        app_retarget(site + _PE, original, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)
        thunks[site] = thunk.base
    return thunks
