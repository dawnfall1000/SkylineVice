"""Native owner of the raw-view pool 0E3BEC80 consumers 01356D80, 01357CF0 and
01375960 (ELF VAs; PE RVA = VA + 0x10000).

Five byte-checked cuts, none per caller. Each replaces only the console half
(the pool pop plus the V# words); the CPU object fix-up, the auxiliary record
and every other stock instruction stay:

* ``01357E72`` inside 01357CF0 (placement of one buffer root): the block that
  pops a slot of 0E3BEC80 and encodes the view. 1 skips to ``013582B5`` (the
  stock epilogue join), 3 takes the stock INT 41 at ``01358007`` (stock
  descriptor validation failure), 0 replays the two displaced instructions.
* ``0135712D`` inside 01356D80 (placement of a bank of roots, one raw
  byte view per root): same block shape. 1 skips to ``0135723B``, 3 takes the
  stock pool assertion at ``01357C38``.
* ``01375960`` entry (index-buffer view, RDI=aux RSI=root RDX=&{first,count});
  its direct callers are 01375740 (call 01375859, owned by prim_misc, which
  intercepts first) and 084E59A0 (call 084E5A2A). 1 returns, 0 replays.
* ``00AC4841`` inside 00AC46D0 (w2-10; one serialized raw-buffer root, class
  0A3DB270): the inlined copy of the 01356D80 block, same ``array`` export with
  RBX = root. 1 skips to ``00AC4933``, 3 takes the pool INT 41 at ``00AC4A71``.
* ``002F2734`` in the shared root destructor 02F2630 (vtable 0A295CD0 slot 0):
  retire the alias before stock frees the auxiliary record. It sits directly
  behind the prim_misc cut at 002F272C (that cut returns "not mine" for these
  records, replays its store and falls into this window).

Status 2 from the Rust owner traps (UD2). Install this LAST: prim_misc
byte-checks the whole body of 01375960 and the 002F2734 anchor.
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

_SYMBOLS = {
    "place": b"skylinevice_rawview_pool_place",
    "array": b"skylinevice_rawview_pool_array",
    "index": b"skylinevice_rawview_pool_index",
    "retire": b"skylinevice_rawview_pool_retire",
}
# Reader guard (a plain export for IAT consumers): 1 when aux carries a native alias.
IS_NATIVE = b"skylinevice_rawview_pool_is_native"
EXPORTS = tuple(_SYMBOLS.values()) + (IS_NATIVE,)

PLACE = sym("RawviewPoolPlace")  # inside 01357CF0
PLACE_ORIGINAL = "0fb7730c8b4308"  # movzx esi,[rbx+0Ch]; mov eax,[rbx+8]
PLACE_JOIN = sym("RawviewPoolPlaceJoin")  # mov rax,[r14]; jmp epilogue (stock success join)
PLACE_FAIL = sym("RawviewPoolPlaceFail")  # stock INT 41 (descriptor validation failure)
ARRAY = sym("RawviewPoolArray")  # inside 01356D80
ARRAY_ORIGINAL = "410fb7750c"  # movzx esi,[r13+0Ch]
ARRAY_JOIN = sym("RawviewPoolArrayJoin")  # lea rax,[A3DB230]: stock continuation after the block
ARRAY_FAIL = sym("RawviewPoolArrayFail")  # stock pool-exhaustion INT 41 + UD2
INDEX = sym("RawviewPoolIndex")
INDEX_PROLOGUE = "554889e541574156"
RETIRE = sym("RawviewPoolRetire")  # inside 02F2630, behind the prim_misc store cut at 002F272C
RETIRE_ORIGINAL = "4c8b732841f6461102"  # mov r14,[rbx+28h]; test byte [r14+11h],2

# w2-10: 00AC46D0 (fix-up of one serialized raw-buffer root, class 0A3DB270; callers 0227409D
# in 02274090 -> billboard banks, and the tail jmp 00AC45EC of 00AC44F0) inlines the same block
# as 01356D80: aux publish 00AC480B..00AC4823 (0A398DE0, +8 = root, +0x10 = 0x14), then a pop
# from the legacy buffer pool 0E3BEC80 and a stride-1 raw V# of count * stride bytes
# (`[slot+0xC] = 0x30005004`, 00AC4882..00AC492E). Same owner/export as ARRAY with RBX = root.
# 1 skips to the epilogue 00AC4933 (stock join of the null-aux and success paths), 3 takes the
# stock pool INT 41 at 00AC4A71, 0 replays the two displaced instructions.
ROOT_RAW = sym("RawviewPoolRootRaw")  # inside 00AC46D0
ROOT_RAW_ORIGINAL = "0fb7730c8b4308"  # movzx esi,[rbx+0Ch]; mov eax,[rbx+8]
ROOT_RAW_JOIN = sym("RawviewPoolRootRawJoin")
ROOT_RAW_FAIL = sym("RawviewPoolRootRawFail")

WINDOWS = (
    (PLACE, PLACE_ORIGINAL),
    (ARRAY, ARRAY_ORIGINAL),
    (INDEX, INDEX_PROLOGUE),
    (RETIRE, RETIRE_ORIGINAL),
    (ROOT_RAW, ROOT_RAW_ORIGINAL),  # w2-10
)

# Stock edges the contract relies on (check-only).
ANCHORS = (
    (sym("RawviewPoolAnchorsAnchor58"), "488b4b284889034885c90f8443040000"),  # rcx=[rbx+28h]; [rbx]=vt; test rcx; jz join
    (PLACE_JOIN, "498b06e956fdffff"),
    (PLACE_FAIL, "cd41488b05"),
    (sym("RawviewPoolArrayFail"), "cd410f0b"),
    (sym("RawviewPoolAnchorsAnchor60"), "498b4d28498945004885c90f840e010000"),  # rcx=[r13+28h]; [r13]=vt; test; jz join
    (ARRAY_JOIN, "488d05ee3f0809"),
    (sym("RawviewPoolAnchorsAnchor61"), "4c8b2d906d060d"),  # 01357CF0 pool-table base read
    (sym("RawviewPoolAnchorsAnchor62"), "4c8b25ce7a060d"),  # 01356D80 pool-table base read
    (sym("RawviewPoolAnchorsAnchor63"), "488b1dcc92040d"),  # 01375960 pool-table base read
    (sym("RawviewPoolRetire") + 9, "498b06"),
    (sym("RawviewPoolAnchorsAnchor64"), "e831ffe8f8"),  # call 01375960 in the index constructor 084E59A0
    (sym("RawviewPoolAnchorsAnchor65"), "4c89f85b41"),  # after the prim_misc-owned call at 01375859
    # direct callers of 01357CF0 / 01356D80 (every one reaches the cuts)
    (sym("RawviewPoolAnchorsAnchor66"), "e89c150000"),
    (sym("RawviewPoolAnchorsAnchor67"), "e872070000"),
    (sym("RawviewPoolAnchorsAnchor68"), "e8d0f5eafa"),
    (sym("RawviewPoolAnchorsAnchor69"), "e8544ae7f8"),
    (sym("RawviewPoolAnchorsAnchor70"), "e8b2e079f8"),
    (sym("RawviewPoolAnchorsAnchor71"), "e840030000"),
    (sym("RawviewPoolAnchorsAnchor72"), "e89a3ce7f8"),
    (sym("RawviewPoolAnchorsAnchor73"), "e8d439e7f8"),
    # w2-10: 00AC46D0 raw-root block (aux publish, guard, pool read, V# words, join, failure).
    (sym("RawviewPoolAnchorsAnchor74"), "488d0dce458d0948890848895808c640101466c74016ffffc74012ffffffff"),
    (sym("RawviewPoolAnchorsAnchor75"), "488b4b284889034885c90f84f2000000"),  # rcx=[rbx+28h]; [rbx]=vt; test; jz join
    (sym("RawviewPoolAnchorsAnchor76"), "488b0dcfa38f0d"),  # 00AC46D0 pool-table base read
    (sym("RawviewPoolAnchorsAnchor77"), "41c744240c04500030"),  # [slot+0Ch] = 30005004h (raw, as 01357215)
    (ROOT_RAW_JOIN, "4883c4085b415c415d415e415f5dc3"),
    (ROOT_RAW_FAIL, "cd410f0b"),
    (sym("RawviewPoolAnchorsAnchor78"), "e82e0685fe"),  # call 00AC46D0 in 02274090
    (sym("RawviewPoolAnchorsAnchor79"), "e9df000000"),  # tail jmp 00AC46D0 in 00AC44F0
)
# The 18 INT 41 sites of the three bodies (stock assertions that stay reachable).
INT41_SITES = (
    sym("RawviewPoolInt41SitesSite12"), sym("RawviewPoolInt41SitesSite13"), sym("RawviewPoolInt41SitesSite14"), sym("RawviewPoolInt41SitesSite15"), sym("RawviewPoolInt41SitesSite16"), sym("RawviewPoolInt41SitesSite17"), sym("RawviewPoolInt41SitesSite18"),
    sym("RawviewPoolInt41SitesSite19"), sym("RawviewPoolInt41SitesSite20"), sym("RawviewPoolInt41SitesSite21"), sym("RawviewPoolArrayFail"), sym("RawviewPoolInt41SitesSite23"), sym("RawviewPoolInt41SitesSite24"), sym("RawviewPoolPlaceFail"),
    sym("RawviewPoolInt41SitesSite26"), sym("RawviewPoolInt41SitesSite27"), sym("RawviewPoolInt41SitesSite28"), sym("RawviewPoolInt41SitesSite29"),
)
ANCHORS += tuple((va, "cd41") for va in INT41_SITES if va not in (sym("RawviewPoolArrayFail"), sym("RawviewPoolPlaceFail")))

# Whole stock bodies the Rust port mirrors (ELF SHA-256 prefixes).
BODIES = (
    (sym("RawviewPoolBodiesSite80"), sym("RawviewPoolBodiesSite81"), "70ca0bcc70002ce0"),  # 01357CF0 root placement
    (sym("RawviewPoolIndex"), sym("PrimMiscBodiesSite30"), "2c58ff28f91399d4"),  # 01375960 index view (same pin as prim_misc)
)
# 01356D80 reads the guest TLS (`mov reg, fs:0`, 9 bytes) at 26 sites that the staged PE replaces
# with a 5-byte jmp to its TLS shim plus nops. Everything else must be byte-identical.
MASKED_BODY = (sym("RawviewPoolMaskedBodySite30"), sym("RawviewPoolMaskedBodySite31"), "fc4643872fd32104")
TLS_SITES = (
    sym("RawviewPoolTlsSitesSite32"), sym("RawviewPoolTlsSitesSite33"), sym("RawviewPoolTlsSitesSite34"), sym("RawviewPoolTlsSitesSite35"), sym("RawviewPoolTlsSitesSite36"), sym("RawviewPoolTlsSitesSite37"), sym("RawviewPoolTlsSitesSite38"),
    sym("RawviewPoolTlsSitesSite39"), sym("RawviewPoolTlsSitesSite40"), sym("RawviewPoolTlsSitesSite41"), sym("RawviewPoolTlsSitesSite42"), sym("RawviewPoolTlsSitesSite43"), sym("RawviewPoolTlsSitesSite44"), sym("RawviewPoolTlsSitesSite45"),
    sym("RawviewPoolTlsSitesSite46"), sym("RawviewPoolTlsSitesSite47"), sym("RawviewPoolTlsSitesSite48"), sym("RawviewPoolTlsSitesSite49"), sym("RawviewPoolTlsSitesSite50"), sym("RawviewPoolTlsSitesSite51"), sym("RawviewPoolTlsSitesSite52"),
    sym("RawviewPoolTlsSitesSite53"), sym("RawviewPoolTlsSitesSite54"), sym("RawviewPoolTlsSitesSite55"), sym("RawviewPoolTlsSitesSite56"), sym("RawviewPoolTlsSitesSite57"),
)


def masked_body(body):
    """01356D80 with each TLS window zeroed; None if a window is neither stock nor a shim jmp."""
    lo = MASKED_BODY[0]
    out = bytearray(body)
    for site in TLS_SITES:
        at = site - lo
        if out[at] not in (0x64, 0xE9):
            return None
        out[at:at + 9] = bytes(9)
    return bytes(out)
# Title tables read at runtime (identity pinned by head bytes), shared with prim_misc.
TABLES = (
    (sym("ClearFormatNumericConversionTable"), "000000000000000001000000"),
    (sym("ClearAliasFormatTable"), "000000000000000000000001"),
    (sym("RetailEngineSelectorStrideBits"), "800000008000000080000000"),
)


def _place_thunk(base, iats):
    t = _Thunk(base, _pe(PLACE), PLACE_ORIGINAL, iats)
    t.emit("4889de")  # mov rsi,rbx  (root)
    t.image()
    t.call("place")
    t.emit("83f803")
    t.rel("0f87", "reject")  # > 3
    t.rel("0f84", "failure")  # 3
    t.emit("83f801")
    t.rel("0f84", "served")
    t.emit("85c0")
    t.rel("0f85", "reject")  # 2
    t.restore()
    t.replay()  # 0: displaced instructions, continue the stock block
    t.at("served")
    t.restore()
    t.resume(PLACE_JOIN)
    t.at("failure")
    t.restore()
    t.resume(PLACE_FAIL)
    return t.finish()


def _array_thunk(base, iats):
    t = _Thunk(base, _pe(ARRAY), ARRAY_ORIGINAL, iats)
    t.emit("4c89ee")  # mov rsi,r13  (root)
    t.image()
    t.call("array")
    t.emit("83f803")
    t.rel("0f87", "reject")
    t.rel("0f84", "failure")
    t.emit("83f801")
    t.rel("0f84", "served")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    t.at("served")
    t.restore()
    t.resume(ARRAY_JOIN)
    t.at("failure")
    t.restore()
    t.resume(ARRAY_FAIL)
    return t.finish()


def _root_raw_thunk(base, iats):
    # w2-10: same contract as _array_thunk; the root lives in RBX here.
    t = _Thunk(base, _pe(ROOT_RAW), ROOT_RAW_ORIGINAL, iats)
    t.emit("4889de")  # mov rsi,rbx  (root)
    t.image()
    t.call("array")
    t.emit("83f803")
    t.rel("0f87", "reject")
    t.rel("0f84", "failure")
    t.emit("83f801")
    t.rel("0f84", "served")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    t.at("served")
    t.restore()
    t.resume(ROOT_RAW_JOIN)
    t.at("failure")
    t.restore()
    t.resume(ROOT_RAW_FAIL)
    return t.finish()


def _index_thunk(base, iats):
    t = _Thunk(base, _pe(INDEX), INDEX_PROLOGUE, iats)
    # RDI=aux RSI=root RDX=range  ->  RDI=image RSI=aux RDX=root RCX=range
    t.emit("4889d1")  # mov rcx,rdx
    t.emit("4889f2")  # mov rdx,rsi
    t.emit("4889fe")  # mov rsi,rdi
    t.image()
    t.call("index")
    t.emit("83f801")
    t.rel("0f84", "served")
    t.emit("85c0")
    t.rel("0f85", "reject")  # 2 or more
    t.restore()
    t.replay()  # 0: original prologue, stock body (its pool assertion stays reachable)
    t.at("served")
    t.restore()
    t.emit("31c0c3")  # void return; callers ignore RAX
    return t.finish()


def _retire_thunk(base, iats):
    t = _Thunk(base, _pe(RETIRE), RETIRE_ORIGINAL, iats)
    t.emit("4c89ee")  # mov rsi,r13  (aux)
    t.image()
    t.call("retire")
    t.emit("83f801")
    t.rel("0f87", "reject")  # 2: leased alias or error
    t.restore()
    t.replay()  # 0 not ours / 1 retired: stock frees the record
    return t.finish()


def install_rawview_pool(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append checked thunks. All byte checks precede any retarget."""

    def check(elf, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected raw-view pool bytes at ELF {elf:#010x}")

    for elf, original in WINDOWS + ANCHORS + TABLES:
        check(elf, original)
    for lo, hi, digest in BODIES:
        if hashlib.sha256(read_bytes(_pe(lo), hi - lo)).hexdigest()[:16] != digest:
            raise ValueError(f"Unexpected raw-view pool body {lo:#010x}")
    lo, hi, digest = MASKED_BODY
    masked = masked_body(read_bytes(_pe(lo), hi - lo))
    if masked is None or hashlib.sha256(masked).hexdigest()[:16] != digest:
        raise ValueError(f"Unexpected raw-view pool body {lo:#010x}")
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}
    code, patches = bytearray(), []
    for site, original, build in (
        (PLACE, PLACE_ORIGINAL, _place_thunk),
        (ARRAY, ARRAY_ORIGINAL, _array_thunk),
        (INDEX, INDEX_PROLOGUE, _index_thunk),
        (RETIRE, RETIRE_ORIGINAL, _retire_thunk),
        (ROOT_RAW, ROOT_RAW_ORIGINAL, _root_raw_thunk),  # w2-10
    ):
        address = scene_code_rva + len(scene_code) + len(code)
        code.extend(build(address, iats))
        patches.append((_pe(site), original, address, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
