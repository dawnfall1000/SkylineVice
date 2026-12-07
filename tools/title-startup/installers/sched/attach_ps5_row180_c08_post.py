"""Row-180 C08 post builder: native sampled alias at `call 014CA270` inside 014CCAA0 (ELF VAs).

One byte-checked cut, no per-caller arm: ELF 014CCBB9 `call 014CA270` (rdi aux, rsi root, rdx range).
The Rust owner `skylinevice_row180_c08_post_view(image, aux, obj, range, rbp)` admits only the C08 call
(return word 040153C1) over the prim_misc-native `0x20000 x 4` root; 0 replays the stock call (its
original INT 41 014CA5DB stays reachable), 1 returns AL=1, anything else is a focused UD2.
Install after install_prim_misc / ph_g5 / typedgrid (they byte-check the 014CCAA0 prologue, not this
window); independent of the triple (0632950E) and the tail anchors (063294F8..06329509).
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
import hashlib

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

SYMBOL = b"skylinevice_row180_c08_post_view"
EXPORTS = (SYMBOL,)
CUT = (sym("sampled_alias_descriptor_pop_cut_014CCAA0"), "e8b2d6ffff")  # call 014CA270
# Check-only anchors: prologue, caller chain, failure arm, root factory call and the embedded cut.
ANCHORS = (
    (sym("Row180C08PostAnchorsAnchor4"), "84c00f8401010000"),  # test al,al; je 014CCCC7 (release aux, return null)
    (sym("Row180C08PostAnchorsAnchor5"), "498b074c89ff"),
    (sym("AssertRetailSlotChildDescriptorPoolCapacity"), "cd41"),  # stock pool-empty assertion, kept reachable
    (sym("Row180C08PostAnchorsAnchor7"), "554889e54156534883ec40"),
    (sym("Row180C08PostAnchorsAnchor8"), "e801464bfd"),  # call 014C9990
    (sym("Row180C08PostAnchorsAnchor9"), "488905"),  # mov [0B3F3DC0], rax
    (sym("Row180C08PostAnchorsAnchor10"), "e8df764bfd"),  # call 014CCAA0 (return 040153C1)
    (sym("Row180C08PostAnchorsAnchor11"), "488905"),  # mov [0B3F3DC8], rax
    (sym("Row180C08PostAnchorsAnchor12"), "e8b1bfcefd"),  # call 040152E0
)
BODY = (sym("CreateRetailBufferViewDescriptor"), sym("PrimMiscBodiesSite28"), "0f797780e543af52")  # sub_14CA270 (stock validation + pool pop)


def install_row180_c08_post(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    def check(elf, raw):
        expected = bytes.fromhex(raw)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected C08 post bytes at ELF {elf:#010x}")

    check(*CUT)
    # Prologue: stock, or the typed-grid/raw-view entry JMP (e9 rel32 + 3 nops) that replays it for unclaimed roots.
    head = read_bytes(_pe(sym("CreateRetailBufferSampledViewAlias")), 8)
    if head != bytes.fromhex("554889e541574156") and not (head[0] == 0xE9 and head[5:] == b"\x90\x90\x90"):
        raise ValueError("Unexpected 014CCAA0 prologue")
    for elf, raw in ANCHORS:
        check(elf, raw)
    lo, hi, digest = BODY
    if hashlib.sha256(read_bytes(_pe(lo), hi - lo)).hexdigest()[:16] != digest:
        raise ValueError("Unexpected 014CA270 body")
    iats = {"post": export_iat_rva(SYMBOL)}
    addr = scene_code_rva + len(scene_code)
    t = _Thunk(addr, _pe(CUT[0]), CUT[1], iats)
    # Stock regs at the call: RDI aux, RSI root, RDX range; RBP = 014CCAA0 frame.
    t.emit("4989e8")  # mov r8, rbp
    t.emit("4889d1")  # mov rcx, rdx
    t.emit("4889f2")  # mov rdx, rsi
    t.emit("4889fe")  # mov rsi, rdi
    t.image()  # rdi = image
    t.call("post")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay(1, 5)  # stock call, relocated, original return word
    t.at("native")
    t.keep_result(low_byte=True)  # AL = 1 for the stock `test al, al`
    t.restore()
    t.resume()
    code = t.finish()
    app_retarget(_pe(CUT[0]), CUT[1], addr, b"\xe9")
    scene_code.extend(code)
