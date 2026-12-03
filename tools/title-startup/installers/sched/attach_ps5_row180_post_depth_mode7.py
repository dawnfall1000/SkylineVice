"""Caller-qualified row-180 mode-7 owner, CPU write edges and legacy ingress guards.

ELF VAs below move by 0x10000 in the PE. This installer owns call sites,
not the shared 02F3FB60/0133E600 entry points or the title CPU queues.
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


import struct

from installers.sched.attach_ps5_row188_189 import _Thunk

_BASE = 0x10000
_OWNER = 0x0E63EFC8
_MAPPED = 0x0E63EFD0
_LANE_BYTES = 0x280000
_FACTORY = (0x025CEE5D, "e8fe0c9700")
_RETIRE = (0x064DE81D, "498b3e4885ff")
_MAPS = (
    (0x06221529, "e8d2d011fb", 0x0622154F),
    (0x06AAD1B8, "e8431489fa", 0x06AAD1DE),
)
_CLOSES = (
    (0x06221415, "e8e6eb5102"),
    (0x08B7F936, "e8c506bcff"),
)
_RANGE = (0x08B48B25, "488b15a464af05478b44810c")
# Guard at owner ingress where it flows to unresolved guest bind/record work.
# Pure CPU selector paths 01353AEE and 08B48C25 remain untouched.
_INGRESS = (
    (0x013532AA, "4c8b3517bd2e0d"),
    (0x0135370A, "4c8b35b7b82e0d"),
    (0x01353E5B, "4c8b3566b12e0d"),
    (0x063F457B, "4c8b3546aa2408"),
    (0x06405BE6, "4c8b35db932308"),
)
# Cut before loading the indexed child, after the stock CPU selector. Modes
# 0/1 reach the same loads via different selector arms. The first two windows
# include a second owner load, which is expressly relocated on stock replay.
_CHILDREN = (
    (0x00050F73, "498b04d64c8b2d4ae05e0e", "4c89f6", 7),  # r14
    (0x000523FF, "498b44c5004c8b6828", "4c89ee", None),    # r13, previous
    (0x0032FA5D, "488b04d04c8b7028", "4889c6", None),      # rax
    (0x003E8D87, "498b44d5004c8b153562250e", "4c89ee", 8),  # r13
    (0x003E8EF6, "498b04c24c8b7028", "4c89d6", None),      # r10, previous
    (0x02604691, "498b04d74c8b6828", "4c89fe", None),      # r15
    (0x0628A9B2, "488b04d3488b4028", "4889de", None),      # rbx
)
_CACHE = (
    (0x00939D46, "488b0d83955c0b"),
    (0x029C3DD0, "488b05f9f45309"),
    (0x06453E05, "488b05c4f4aa05"),
)
_ANCHORS = (
    (0x025CED87, "554889e5"),
    (0x025CF020, "554889e5"),
    (0x025CF03A, "e811fdffff488d3d5aff060c"),
    (0x064D3D98, "e883b20ffce85e074cfc"),
    (0x025CEE62, "4883c42084c0752a"),
    (0x025CEE94, "48891d2d01070cc6056a01070c02"),
    (0x0622152E, "84c0746a488b030fb7480c81e1ff0f00000faf4808890d93da4108890d89da4108eb4b"),
    (0x0622159C, "800d9d4a450801"),
    (0x06AAD1BD, "84c0741d488b030fb7480c81e1ff0f00000faf4808890d041eb907890dfa1db90780255b8ebc07fe"),
    (0x0622140A, "48c705bbdb410800000000"),
    (0x08B7F92B, "48c7059af6ab0500000000"),
    (0x08B48B22, "4489d6"),
    (0x08B48B31, "c1e6044801d64885d2480f44f24529d0"),
    (0x08B48B70, "e88b69e5ff"),
    (0x064DE806, "4c8b35bb071608"),
    (0x064DE85D, "4c89f7e85b350602be400000004c89f7e82e64ecf9"),
    (0x064DE882, "48c7053b07160800000000"),
)
# SysV, status codes 0 stock / 1 admitted / 2 guard. Prepare and map also
# return 3 for native false; owner returns 3 for the null-allocation shell.
# In addition to the constructor and retire exports, the integration layer
# supplies owner(image,shell), map(image,shell,out,return_pc,frame:u32),
# range(image,shell,mapped,first:u32,end:u32), and close(image,shell,return_pc).
# Only Rust holds the write lease and publishes the cursor/map base. Close
# runs after the stock clear at sites which require CPU writer quiescence.
_SYMBOLS = {
    "prepare": b"skylinevice_prepare_row180_post_depth_mode7",
    "owner": b"skylinevice_row180_post_depth_mode7_owner",
    "map": b"skylinevice_map_row180_post_depth_mode7",
    "range": b"skylinevice_validate_row180_post_depth_mode7_range",
    "close": b"skylinevice_close_row180_post_depth_mode7",
    "retire": b"skylinevice_retire_row180_post_depth_mode7",
}
EXPORTS = tuple(_SYMBOLS.values())


def _imm32(word):
    return struct.pack("<I", word)


def _stock_call(t):
    """Tail-enter the original callee with exact return PC, RAX and stack args."""
    ret = t.site + 5
    callee = ret + struct.unpack_from("<i", t.original, 1)[0]
    t.emit("50")                         # push rax
    t.rel("488d05", ret)                 # lea rax, [return]
    t.emit("48870424")                  # xchg [rsp], rax
    t.rel("e9", callee)


def _owner_global(t):
    t.rel("488b35", _OWNER + _BASE)


def _owner_call(t):
    t.image()
    t.call("owner")


def _frame(t):
    # Match the generated .gtcode helper: Windows static TLS index from the
    # PE32+ directory, TLS vector from TEB+0x58, guest FS base = block+0x1340.
    # Only the confirmed zero callback mode is supported. Never skip a nonzero
    # original 0133EC84 callback and then claim a successful mapping.
    t.rel("48833d", 0x0A3E9C98 + _BASE - 1)
    t.emit("00")
    t.rel("0f85", "reject")
    t.image()
    t.emit("8b473c8b8407d000000085c0")   # TLS directory RVA from NT headers
    t.rel("0f84", "reject")
    t.emit("488b4407108b00654c8b1425580000004d85d2")
    t.rel("0f84", "reject")
    t.emit("498b04c24885c0")
    t.rel("0f84", "reject")
    t.emit("f6805012000006")             # native block + 0x1340 - 0xf0
    t.rel("0f84", "main_frame")
    t.rel("488b05", 0x0E7C53C8 + _BASE)
    t.emit("4885c0")
    t.rel("0f84", "reject")
    t.rel("e9", "read_frame")
    t.at("main_frame")
    t.rel("488d05", 0x0E7C53BC + _BASE)
    t.at("read_frame")
    t.emit("448b00")                     # r8d = exact TLS-selected frame


def install_row180_post_depth_mode7(scene_code, scene_code_rva, export_iat_rva,
                                    app_retarget, read_bytes):
    """Append byte-checked mode-7 thunks as one unit; no shared entry hooks."""
    for elf, original in (_FACTORY, _RETIRE, _RANGE, *_CLOSES, *_INGRESS, *_CACHE,
                          *((a, b) for a, b, _ in _MAPS),
                          *((a, b) for a, b, _, _ in _CHILDREN), *_ANCHORS):
        expected = bytes.fromhex(original)
        if read_bytes(elf + _BASE, len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 mode-7 instructions at ELF {elf:#x}")

    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}
    base = scene_code_rva + len(scene_code)
    fragment, pending = bytearray(), []

    def install(entry, build):
        elf, original = entry
        t = _Thunk(base + len(fragment), elf + _BASE, original, iats)
        build(t)
        fragment.extend(t.finish())
        pending.append((t.site, original, t.base, b"\xe9"))

    def prepare(t):
        t.emit("488b4d08")                # actual [rbp+8], not a baked return word
        t.rel("488d05", 0x025CF03F + _BASE)
        t.emit("4839c1")
        t.rel("0f85", "stock")
        t.emit("488b45004c8b5008")         # saved parent rbp -> original row return
        # All eight u64s after shell. _SAVE's pre-alignment spill pointer R11
        # is guest pre-call RSP - 0xd0. Keep the 64-byte argument array separate
        # from the YMM saves. Preserve the padding fourth stack slot as given.
        t.emit("4883ec40488934244889542408")
        # RCX currently holds owner_return; recover original argument 3 from
        # its spill cell.
        t.emit("498b433848894424104c894424184c894c2420")
        for offset, index in ((0xd0, 0x28), (0xd8, 0x30), (0xe0, 0x38)):
            t.emit("498b83" + _imm32(offset).hex() + "48894424" + bytes((index,)).hex())
        t.emit("4889fe4889e24d89d0")       # rsi=shell, rdx=args, r8=row return
        t.image()
        t.call("prepare")
        t.emit("4883c44085c0")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f84", "factory_result")
        t.emit("83f803")
        t.rel("0f85", "reject")
        t.emit("31c0")
        t.at("factory_result")
        t.keep_result(low_byte=True)
        t.restore()
        t.resume()
        t.at("stock")
        t.restore()
        _stock_call(t)

    def mapper(t, success):
        t.emit("4889fe")
        _owner_call(t)
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f84", "check_map_args")
        t.emit("83f803")                  # nullable native constructor: no lane exists
        t.rel("0f85", "reject")
        t.at("check_map_args")
        t.emit("4c8b9c2400020000498b7320498b5328")  # original shell/output
        t.rel("483b35", _OWNER + _BASE)
        t.rel("0f85", "reject")
        t.rel("488d0d", _MAPPED + _BASE)
        t.emit("4839ca")
        t.rel("0f85", "reject")
        t.emit("83f803")
        t.rel("0f84", "map_false")
        _frame(t)
        t.emit("4c8b9c2400020000498b7320498b5328")  # shell/output from pre-bridge saves
        t.rel("488d0d", t.site + 5)
        t.image()
        t.call("map")
        t.emit("83f803")
        t.rel("0f84", "map_false")
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        # Stock mapper wrote mode byte and +0x18 lane size; the caller then
        # wrote both +8/+12 size counters. Deliberately never write +0x30
        # (guest child) or any fabricated descriptor/cache token.
        t.emit("b001b9" + _imm32(_LANE_BYTES).hex())
        t.rel("c605", _MAPPED + 0x3c + _BASE - 1)
        t.emit("02")
        for delta in (0x18, 0xc, 8):
            t.rel("890d", _MAPPED + delta + _BASE)
        t.resume(success)
        t.at("map_false")
        t.restore()
        t.emit("b000")
        t.resume()                        # run original test/JZ/false arm
        t.at("stock")
        t.restore()
        _stock_call(t)

    def writable(t):
        _owner_global(t)
        t.rel("488b15", _MAPPED + _BASE)   # exact map base before the 32-bit shift
        t.emit("4489d1478b44810c")         # ecx=first, r8d=end
        t.emit("4883ec10488914244c89442408")
        t.image()
        t.call("range")
        t.emit("488b14244c8b4424084883c41083f801")
        t.rel("0f87", "reject")
        t.rel("0f82", "stock")
        # Replay the original arithmetic using these *same* validated
        # snapshots, rather than loading either shared source a second time.
        t.emit("4c8b9c2400020000498953304d894318")
        t.restore()
        t.resume()
        t.at("stock")
        t.restore()
        t.rel("488b15", _MAPPED + _BASE)
        t.emit("478b44810c")
        t.resume()

    def close(t):
        # Original clear is BEFORE this cut; the Rust lease closes before
        # the stock compaction/recycle call, whose actual return is retained.
        _owner_global(t)
        t.rel("488d15", t.site + 5)
        t.image()
        t.call("close")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        _stock_call(t)

    def retire(t):
        t.emit("4c89f6")                  # r14 = verified title shell
        t.image()
        t.call("retire")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        t.replay()                        # stock null checks, free, owner clear retained

    def guard(t, *, candidate=None, split=None):
        if candidate is None:
            _owner_global(t)
        else:
            t.emit(candidate)
        _owner_call(t)
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        if split is not None:
            t.replay(split, len(t.original))
        elif candidate is None:
            t.replay(3, 7)
        else:
            t.replay()

    install(_FACTORY, prepare)
    for elf, original, success in _MAPS:
        install((elf, original), lambda t: mapper(t, success))
    install(_RANGE, writable)
    for entry in _CLOSES:
        install(entry, close)
    install(_RETIRE, retire)
    for entry in (*_INGRESS, *_CACHE):
        install(entry, guard)
    for elf, original, candidate, split in _CHILDREN:
        install((elf, original), lambda t: guard(t, candidate=candidate, split=split))
    for args in pending:
        app_retarget(*args)
    scene_code.extend(fragment)
