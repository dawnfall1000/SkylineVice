"""Exact ELF C01 reader/recorder edges. No console view pointers are made."""

from installers.symbols import sym
import struct

# (stock load length, verified original span through old callback or rejoin).
_WINDOWS = {
    sym("Row180PhG1ReadersSelectSite28"): (9, "488b4cc1684c8b7128"),
    sym("Row180PhG1ReadersLaneSite104"): (9, "488b44ca684c8b6028"),
    sym("Row180PhG1ReadersSelectSite30"): (9, "488b54c1684c8b6a28"),
    sym("Row180PhG1ReadersLaneSite105"): (9, "488b44d1684c8b6028"),
    sym("Row180PhG1ReadersBuildC01ReadersSite101"): (5, "488b44c168488b4028c6051089c70500488905ea88c705"),
    sym("Row180PhG1ReadersRecordedSite51"): (5, "488b54c178488b03ff9098000000"),
    sym("Row180PhG1ReadersRecordedSite52"): (5, "488b54c378498b4500ff9098000000"),
    sym("Row180PhG1ReadersRecordedSite53"): (5, "488b74c378498b4500ff90b0010000"),
    sym("Row180PhG1ReadersRecordedSite54"): (5, "488b74c378498b4500ff90b0010000"),
    sym("Row180PhG1ReadersRecordedSite55"): (5, "488b44c1780fb750168b4812488b700848c1e2204809cab901000000e858790d00"),
    sym("Row180PhG1ReadersRecordedSite56"): (5, "488b44c368488b40280fb750168b4812488b700848c1e2204809cab901000000e8add2ffff"),
    sym("Row180PhG1ReadersRecordedSite57"): (5, "488b44c368488b40280fb750168b4812488b700848c1e2204809cab901000000e857d2ffff"),
    sym("Row180PhG1ReadersKeepSite108"): (5, "498b44c4684c897708488b40280fb750168b4812488b700848c1e2204809cab901000000e88c5c0f00"),
    sym("Row180PhG1ReadersRecordedSite59"): (5, "498b44c468488b40280fb750168b4812488b700848c1e2204809cab901000000e8365c0f00"),
    sym("Row180PhG1ReadersForwardedSite40"): (7, "488b05bebedd0b488d7d9041b8010000004889370fb750168b4812488b700848c1e2204809cab901000000e8fdc0ffff"),
    sym("Row180PhG1ReadersForwardedSite41"): (7, "488b054ebedd0b488d7d9041b8010000004c89374c897f080fb750168b4812488b700848c1e2204809cab901000000e869110e00"),
    sym("Row180PhG1ReadersForwardedSite42"): (7, "488b056107e1084c893f4c8977080fb750168b4812488b700848c1e2204809cab901000000e816da12fd"),
    sym("Row180PhG1ReadersForwardedSite43"): (7, "488b059fd1e0084c893f4c8977080fb750168b4812488b700848c1e2204809cab901000000e854a412fd"),
    sym("Row180PhG1ReadersRecordedSite64"): (5, "498b44c668488b40280fb750168b4812488b7008488b430848c1e2204809ca4885ff747cb90100000041b801000000ffd0"),
    sym("Row180PhG1ReadersRecordedSite65"): (5, "498b44c668488b40280fb750168b4812488b7008488b430848c1e2204809ca4885ff743cb90100000041b8010000005b415e5dffe0"),
    sym("Row180PhG1ReadersRecordedSite66"): (5, "488b44c1780fb750168b4812488b7008488b430848c1e2204809ca4885ff0f8491020000b9050000004531c0ffd0"),
    sym("Row180PhG1ReadersRecordedSite67"): (5, "488b44c1780fb750168b4812488b7008488b430848c1e2204809ca4885ff7413b90100000041b8010000004883c4085b5dffe04889f74889d6ba01000000b9010000004883c4085b5dffe0"),
    sym("Row180PhG1ReadersRecordedSite68"): (5, "488b44c168488b40280fb750168b4812488b7008488b430848c1e2204809ca4885ff740fb90100000041b801000000ffd0eb124889f74889d6ba01000000b901000000ffd0"),
    sym("Row180PhG1ReadersForwardedSite45"): (7, "488b0d91f9aa054889f80fb751168b7912488b710848c1e2204809fa488b38488b40084885ff740db90100000041b801000000ffe04889f74889d6ba01000000b901000000ffe0"),
    sym("Row180PhG1ReadersForwardedSite46"): (7, "488b054cf1aa05488b3b0fb750168b4812488b7008488b430848c1e2204809ca4885ff7414b9010000004531c04883c4085b415e415f5dffe04889f74889d6ba0100000031c94883c4085b415e415f5dffe0"),
    sym("Row180PhG1ReadersBuildC01ReadersSite103"): (7, "488b0dd9955c0b4189c641c1ee024a394cf340742d4a894cf3402403b9010000004889df4c89f631d2c4e2f9f7c148094320e8a143ffff6642c78473006200000000"),
    sym("Row180PhG1ReadersBuildC01ReadersSite100"): (5, "488b4cca68"),
}

# Selector loads: set no fake guest pointer. Keep the CPU branch/flags and
# pass the exact selected generation to the corresponding semantic cache cuts.
_SELECT = {
    sym("Row180PhG1ReadersSelectSite28"): "49be0000000000000000",  # r14 = null; stock next copies r14 to r12
    sym("Row180PhG1ReadersLaneSite104"): "49bc0000000000000000",  # previous r12 = null
    sym("Row180PhG1ReadersSelectSite30"): "49bd0000000000000000",  # r13 = null; keep table in rcx
    sym("Row180PhG1ReadersLaneSite105"): "49bc0000000000000000",
}
# Captured automatic current/previous selections at the actual cache context.
# Once recorded, replay stock with the null view so a prior stock binding is
# unbound normally. Distinguish the two guest TLS recorder contexts by RBX.
_CACHE = {
    sym("Row180PhG1ReadersCacheSite32"): "4e3974eb40", sym("Row180PhG1ReadersCacheSite33"): "4e3964eb40",
    sym("Row180PhG1ReadersCacheSite34"): "4e3974eb40", sym("Row180PhG1ReadersCacheSite35"): "4e3964eb40",
    sym("Row180PhG1ReadersCacheSite36"): "4e396cf340", sym("Row180PhG1ReadersCacheSite37"): "4e3964f340",
    sym("Row180PhG1ReadersCacheSite38"): "4e396cf340", sym("Row180PhG1ReadersCacheSite39"): "4e3964f340",
}

_FORWARDED = {sym("Row180PhG1ReadersForwardedSite40"), sym("Row180PhG1ReadersForwardedSite41"), sym("Row180PhG1ReadersForwardedSite42"), sym("Row180PhG1ReadersForwardedSite43"),
              sym("Row180PhG1ReadersBuildC01ReadersSite103"), sym("Row180PhG1ReadersForwardedSite45"), sym("Row180PhG1ReadersForwardedSite46")}
_TAIL_RETURN = {sym("Row180PhG1ReadersRecordedSite65"): "5b415e5dc3", sym("Row180PhG1ReadersRecordedSite67"): "4883c4085b5dc3",
                sym("Row180PhG1ReadersForwardedSite45"): "c3", sym("Row180PhG1ReadersForwardedSite46"): "4883c4085b415e415f5dc3"}
_RECORDED = {
    # Site: (context register/word, extra argument). For inline wrappers,
    # pass the two stock recorder payloads, not an ephemeral stack address.
    sym("Row180PhG1ReadersRecordedSite51"): ("rdi", "rsi"), sym("Row180PhG1ReadersRecordedSite52"): ("rdi", "rsi"),
    sym("Row180PhG1ReadersRecordedSite53"): ("rdi", "rdx"), sym("Row180PhG1ReadersRecordedSite54"): ("rdi", "rdx"),
    sym("Row180PhG1ReadersRecordedSite55"): ("rdi", 0),
    sym("Row180PhG1ReadersRecordedSite56"): ("[rdi]", 0), sym("Row180PhG1ReadersRecordedSite57"): ("[rdi]", 0),
    sym("Row180PhG1ReadersKeepSite108"): ("[rdi]", "r14"), sym("Row180PhG1ReadersRecordedSite59"): ("[rdi]", "[rdi+8]"),
    sym("Row180PhG1ReadersForwardedSite40"): ("rsi", 0), sym("Row180PhG1ReadersForwardedSite41"): ("r14", "r15"),
    sym("Row180PhG1ReadersForwardedSite42"): ("r15", "r14"), sym("Row180PhG1ReadersForwardedSite43"): ("r15", "r14"),
    sym("Row180PhG1ReadersRecordedSite64"): ("rdi", "[rbx+8]"), sym("Row180PhG1ReadersRecordedSite65"): ("rdi", "[rbx+8]"),
    sym("Row180PhG1ReadersRecordedSite66"): ("rdi", "[rbx+8]"), sym("Row180PhG1ReadersRecordedSite67"): ("rdi", "[rbx+8]"),
    sym("Row180PhG1ReadersRecordedSite68"): ("rdi", "[rbx+8]"), sym("Row180PhG1ReadersForwardedSite45"): ("[rdi]", "[rdi+8]"),
    sym("Row180PhG1ReadersForwardedSite46"): ("[rbx]", "[rbx+8]"), sym("Row180PhG1ReadersBuildC01ReadersSite103"): ("rbx", "rax"),
}

# Verify the other stock/null callback branches and the type-6 live record
# predicate before admitting the sole deferred work guard (legacy GPU VA).
_ANCHORS = {
    sym("Row180PhG1ReadersAnchorsSite72"): "83f9067457",
    sym("Row180PhG1ReadersAnchorsSite73"): "390d7d99400b0f86f1110000488b157499400bc1e10466833c0a000f84dc110000",
    sym("Row180PhG1ReadersAnchorsSite74"): "488b4928488b5118488b0dc4d0550b4829cac4e2c8f7d2c4e1f22ac289fac5fa118380000000",
    sym("Row180PhG1ReadersAnchorsSite75"): "4889f74889d6ba0500000031c9ffd0e965fdffff",
    sym("Row180PhG1ReadersAnchorsSite76"): "4889f74889d6ba01000000b901000000ffd0e97affffff4889f74889d6ba01000000b9010000005b415e5dffe0",
}

_REG = {name: n for n, name in enumerate(
    "rax rcx rdx rbx rsp rbp rsi rdi r8 r9 r10 r11 r12 r13 r14 r15".split())}


def _arg(thunk, dest, source):
    dst = _REG[dest]
    if isinstance(source, int):
        thunk.emit(bytes((0x48 | (dst >= 8), 0xb8 | (dst & 7))) + struct.pack("<Q", source))
        return
    mem = source.startswith("[")
    offset = 0
    if mem:
        source, _, disp = source[1:-1].partition("+")
        offset = int(disp or 0)
    src = _REG[source]
    rex = 0x48 | ((dst >> 3) << 2) | (src >> 3)
    if mem:
        assert (src & 7) not in (4, 5)
        mod = 0x40 if offset else 0
        thunk.emit(bytes((rex, 0x8b, mod | ((dst & 7) << 3) | (src & 7)))
                   + (bytes((offset,)) if offset else b""))
    else:
        thunk.emit(bytes((rex, 0x8b, 0xc0 | ((dst & 7) << 3) | (src & 7))))


def _read_args(t, site, lane, context, arg):
    # Sources are original registers. Move lane to R10 before touching RDX;
    # args may refer to RSI/RDI or RDX but never RCX.
    _arg(t, "r10", lane)
    _arg(t, "r8", arg)
    _arg(t, "rcx", context)
    _arg(t, "rdx", "r10")
    _arg(t, "rsi", site)
    t.image()
    t.call("read")


def build_c01_readers(begin, check, code, pe):
    for site, original in _ANCHORS.items():
        check(site, original)
    for site, (n, original) in _WINDOWS.items():
        check(site, original)
        t = begin(site, original[:2*n])
        if site == sym("Row180PhG1ReadersBuildC01ReadersSite100"):
            # This is an encoded console VA for a live type-6 record, not a
            # byte offset/count. No address encoding into the title push data.
            _read_args(t, site, "rcx", 0, 0)
            t.emit("85c0")
            t.rel("0f85", "reject")
        else:
            lane = 2 if site in _FORWARDED else {
                sym("Row180PhG1ReadersLaneSite104"): "rcx", sym("Row180PhG1ReadersLaneSite105"): "rdx",
            }.get(site, "rax")
            context, arg = _RECORDED.get(site, (0, 0))
            _read_args(t, site, lane, context, arg)
            t.emit("85c0")
            t.rel("0f84", "stock")
            t.emit("83f801")
            t.rel("0f85", "reject")
            t.restore()
            if site in _SELECT:
                t.emit(_SELECT[site]); t.resume()
            elif site == sym("Row180PhG1ReadersBuildC01ReadersSite101"):
                # Preserve the flags from 0628A9D0 and the independent byte
                # store. The forwarded qword remains null for native owners.
                t.emit("b800000000")
                t.rel("c605", pe(sym("Row180PhG1ReadersBuildC01ReadersGlobal107")) - 1); t.emit("00")
                t.rel("488905", pe(sym("Row180PhG1ReadersBuildC01ReadersGlobal106"))); t.resume(sym("Row180PhG1ReadersBuildC01ReadersSite102"))
            elif site == sym("Row180PhG1ReadersBuildC01ReadersSite103"):
                # Preserve the stock cache comparison and unbind any previous
                # stock view; the descriptor receipt is authoritative natively.
                _arg(t, "rcx", 0); t.resume()
            elif site in _TAIL_RETURN:
                t.emit(_TAIL_RETURN[site])
            else:
                # These CPU publications are independent of the legacy view.
                keep = {
                    sym("Row180PhG1ReadersKeepSite108"): "4c897708",
                    sym("Row180PhG1ReadersForwardedSite40"): "488d7d90488937",
                    sym("Row180PhG1ReadersForwardedSite41"): "488d7d904c89374c897f08",
                    sym("Row180PhG1ReadersForwardedSite42"): "4c893f4c897708",
                    sym("Row180PhG1ReadersForwardedSite43"): "4c893f4c897708",
                }.get(site, "")
                t.emit(keep)
                t.resume(site + len(bytes.fromhex(original)))
        t.at("stock")
        t.restore()
        if site in _FORWARDED:
            t.replay(3, 7)
        else:
            t.replay()
        code.extend(t.finish())
    for site, original in _CACHE.items():
        t = begin(site, original)
        _read_args(t, site, 3, "rbx", "rax")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        t.replay()
        code.extend(t.finish())
    return frozenset(_WINDOWS) | _CACHE.keys()


# ---------------------------------------------------------------------------
# C23 (0D6634B0/B8 roots, 0x60000 x 16 and 0x18040 x 16 storage ranges).
#
# These are the only readers of the two root cells outside the producer, the
# retirement and the two nonempty-work guards (whole-image IDA xref list of
# 0D6634B0/B8/C0/C8 plus the rel32 scan in test_ps5_row180_ph_g1.py). All eight
# execute without any frame work, so each is lowered natively:
#   access   sub_23CC20 (0023CC3F/0023CCD6): `test rdx,rdx; jz` is the engine's
#            own no-resource path; the native record keeps the access mode 0x81
#            over the whole range and replays that null test.
#   bind     sub_925430: writes root+0x28 (embedded view) into the per-thread
#            semantic table slot (semantic id = u16 at 0D6634A8/AA). The
#            native record keeps (context, semantic, lane/generation) and
#            skips to the engine's own "slot already current" continuation, so
#            neither the dirty mask nor the console view table is touched.
#   enumerate sub_6405850 (06405B51/06405B80): the stock callback pair
#            ([rbx], [rbx+8]) is opaque; the native record keeps its identity
#            and execution rejoins where the stock call returns.
# (site) -> (pair index, stock load, kind, native continuation ELF)
_C23 = {
    sym("Row180PhG1ReadersC23Site77"): (3, "488b156a68420d", "access", None),
    sym("Row180PhG1ReadersC23Site78"): (4, "488b15db67420d", "access", None),
    sym("Row180PhG1ReadersC23Site79"): (3, "488b154ee0d30c", "bind_tls28", sym("Row180PhG1ReadersC23ResumeSite85")),
    sym("Row180PhG1ReadersC23Site80"): (4, "488b15e5dfd30c", "bind_tls28", sym("Row180PhG1ReadersC23ResumeSite86")),
    sym("Row180PhG1ReadersC23Site81"): (3, "488b0d2edfd30c", "bind_rbx", sym("Row180PhG1ReadersC23ResumeSite87")),
    sym("Row180PhG1ReadersC23Site82"): (4, "488b15ccded30c", "bind_tls3f0", sym("Row180PhG1ReadersC23ResumeSite88")),
    sym("Row180PhG1ReadersC23Site83"): (3, "488b3558d92507", "enumerate", sym("Row180PhG1ReadersC23ResumeSite89")),
    sym("Row180PhG1ReadersC23ResumeSite89"): (4, "488b3531d92507", "enumerate", sym("Row180PhG1ReadersC23ResumeSite90")),
}
# Continuations the native arms jump to (checked, not patched).
_C23_RESUME = {
    sym("Row180PhG1ReadersC23ResumeSite85"): "48833d1048ac0900", sym("Row180PhG1ReadersC23ResumeSite86"): "48833d4748ac0900",
    sym("Row180PhG1ReadersC23ResumeSite87"): "48833d9f47ac0900", sym("Row180PhG1ReadersC23ResumeSite88"): "5b415e5dc3",
    sym("Row180PhG1ReadersC23ResumeSite89"): "488b3531d9250748", sym("Row180PhG1ReadersC23ResumeSite90"): "4889dfe8b941e1f9",
    sym("Row180PhG1ReadersC23ResumeSite91"): "4885d2", sym("Row180PhG1ReadersC23ResumeSite92"): "4885d2", sym("Row180PhG1ReadersC23ResumeSite93"): "488b4a28",
}
_C23_ARGS = {
    "access": "",
    "bind_tls28": "4c8b51d8" "4889c1" "4c89d2",        # r10=[rcx-28h]; rcx=rax; rdx=r10
    "bind_rbx": "4889c1" "4889da",                       # rcx=rax; rdx=rbx
    "bind_tls3f0": "4c8b9110fcffff" "4889c1" "4c89d2",   # r10=[rcx-3F0h]
    "enumerate": "488b5308" "488b0b",                    # rdx=[rbx+8]; rcx=[rbx]
}


def build_c23_readers(begin, check, code, pe):
    for site, expected in _C23_RESUME.items():
        check(site, expected)
    for site, (pair, original, kind, resume) in _C23.items():
        check(site, original)
        t = begin(site, original)
        t.emit(_C23_ARGS[kind])
        t.emit(b"\xbe" + struct.pack("<I", site))
        t.image()
        t.call("read_c23")
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        if kind == "access":
            t.emit("31d2")  # the stock null arm: flags come from the next TEST
            t.resume()
        else:
            t.resume(resume)
        t.at("stock")
        t.restore()
        t.replay(3, 7)
        code.extend(t.finish())
    return frozenset(_C23)
