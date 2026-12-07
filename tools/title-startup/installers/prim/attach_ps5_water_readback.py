"""CS 1409 water readback producer and result-ring read receipt (``startup_ctx_water_readback``).

Three cuts in ``02846300`` (the water readback owner; ring = ``[owner+220740h]``):

1. Entry ``02846300`` (keyed-target entry ABI, ``skylinevice_water_readback_producer``). The
   owner computes the stage ``0284687C`` will select. Not a published native CS 1409 stage:
   0, the stock prologue replays unchanged. Native: it opens ``with_readback_scope`` and runs
   the stock body once through the emitted trampoline (1). Anything else traps.

2. The eight SRT bind calls (``skylinevice_water_readback_bind``)::

    02846510  ff90b8000000  call [rax+B8h]   ; constants 0x70   -> binding 0
    02846573  ff90b8000000  call [rax+B8h]   ; constants 0x10   -> binding 2
    028466A5  ff9048010000  call [rax+148h]  ; grid [owner+100] -> binding 1
    028466BC  ff9040010000  call [rax+140h]  ; grid r12         -> binding 5
    028466D3  ff9040010000  call [rax+140h]  ; grid r15         -> binding 6
    0284671D  ff9098000000  call [rax+98h]   ; result raw view  -> binding 7
    02846811  ff9018010000  call [rax+118h]  ; query rows 0x20  -> binding 4
    02846832  ff90b8000000  call [rax+B8h]   ; count block 0x10 -> binding 3

   Outside a producer interval on this thread: 0, the stock call replays. Inside: 1, the
   bind is captured natively and the stock call is skipped. Anything else traps.

3. Read receipt at ``028465B4``::

    028465B4  e8 97 64 af fe    call 0133CA50      ; stock slot selector (rotation, stamp rule)
    028465B9  84 c0             test al, al
    028465BB  74 43             je   02846600      ; not ready: no copy, no frame stamp
    028465BD  ...                                  ; stock copy of [out+0] (record +18h) -> owner+220340h

   The thunk calls the stock selector unchanged. Only when it returned ready does it ask
   ``skylinevice_water_readback_receipt(image, ring, out)``: 1 continues at the stock copy
   ``028465BD`` (the bytes are read through the verified coherent G5 mapping), 0 takes the
   stock not-ready branch ``02846600``, anything else traps. A stock (non-native) record
   always answers 1, so non-native rings keep the stock behaviour.
"""

from installers.prim.attach_ps5_prim_keyedtarget import entry_thunk
from installers.prim.attach_ps5_txd_views import _SAVE
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

RECEIPT_EXPORTS = (b"skylinevice_water_readback_receipt",)
PRODUCER_EXPORTS = (
    b"skylinevice_water_readback_producer",
    b"skylinevice_water_readback_bind",
)
EXPORTS = RECEIPT_EXPORTS + PRODUCER_EXPORTS
SITE = 0x028465B4
ORIGINAL = "e89764affe84c07443"
SELECT = 0x0133CA50
COPY = 0x028465BD
NOT_READY = 0x02846600
CHECKS = (
    (0x028465AA, "4d8bae400722004c89ef"),  # r13 = [r14+220740h] (ring) ; rdi = r13
    (0x028465BD, "498b4500498dbe40032200ba00040000"),  # mov rax,[r13] ; lea rdi,[r14+220340h] ; mov edx,400h
    (0x028465E7, "488bb5d0feffffe84d127206"),  # rsi = [rbp-130h] (out+0) ; call 08F67840 (memcpy)
    (0x02846600, "488b9dc0feffff"),  # not-ready join
    (0x0133CC7B, "895f4c"),  # 0133CA50 stores the chosen cursor [ring+4Ch]
    # 0133CD12..18 (rax = [ring+8*slot] ; rdi = out) is the G2 inline cut (attach_ps5_row180_ph_g2,
    # installed earlier; it replays those bytes for shells it does not own), so only the
    # unpatched store after it is checked here.
    (0x0133CD19, "48894630"),  # [out+30h] = rax (selected record)
    (0x0133CD36, "e9f5040000"),  # success tail: jmp 0133D230
    (0x0133D252, "4c8b6f30410fb7450c"),  # 0133D230: r13 = [out+30h] (root) ; movzx eax,[r13+0Ch]
    (0x0133D28C, "498b4518"),  # plain tag path: rax = [root+18h] -> [out]
)

PRODUCER = 0x02846300
PROLOGUE = "554889e541574156"  # push rbp; mov rbp,rsp; push r15; push r14 (position independent)
# (call site, original call, preceding semantic-word load ELF, its bytes)
BIND_SITES = (
    (0x02846510, "ff90b8000000", 0x02846470, "0fb73595119308"),
    (0x02846573, "ff90b8000000", 0x02846523, "0fb735e4109308"),
    (0x028466A5, "ff9048010000", 0x02846690, "0fb7359f0f9308"),
    (0x028466BC, "ff9040010000", 0x028466AB, "0fb735a60f9308"),
    (0x028466D3, "ff9040010000", 0x028466C2, "0fb735910f9308"),
    (0x0284671D, "ff9098000000", 0x028466E0, "0fb735890f9308"),
    (0x02846811, "ff9018010000", 0x028467F1, "0fb7355e0e9308"),
    (0x02846832, "ff90b8000000", 0x0284681E, "0fb735ed0d9308"),
)
# Producer facts the Rust owner reads (check-only).
PRODUCER_CHECKS = (
    (0x0284638B, "4c8d2dfe8fb80b"),  # r13 = &0E3CF390 (wrapper table)
    (0x02846392, "4c8bb0d8ffffff"),  # r14 = [fs:0 - 28h] (thread ctx)
    (0x02846399, "418b9e10210100"),  # ebx = [ctx+12110h]
    (0x02846672, "4c8badc0feffff"),  # r13 = wrapper ([rbp-140h])
    (0x02846679, "488b74d658"),  # rsi = [ring+58h+8*slot] (write view, +1B0)
    (0x0284670E, "488b54d758"),  # rdx = [ring+58h+8*slot] (write view, +98)
    (0x0284682D, "891a"),  # [count block] = ebx (rows)
    (0x02846838, "488b05b90d9308"),  # rax = [0B1775F8] (effect)
    (0x0284683F, "0fb60df0520b08"),  # ecx = byte [0A8FBB36] (selector)
    (0x0284684B, "488bb0680c0000488b90600c0000488b80700c0000c4e240f70c8e"),  # tables ; bextr 0x90F
    (0x0284686D, "0fb684c855010000488b34c2"),  # pass byte +155h ; stage = [stages+8*idx]
    (0x0284687C, "ff5068"),  # +68 (ctx interface, SELECT_RETURN 0284687F)
    (0x02846894, "ff9068010000"),  # +168 (ctx interface, RETURN 0284689A)
    (0x025D351B, "48894358"),  # 025D3360: [ring+58h] = raw view of [ring+0]
    (0x025D3541, "48894360"),  # [ring+60h] = raw view of [ring+8]
    (0x025D3567, "48894368"),  # [ring+68h] = raw view of [ring+10h]
)


def receipt_thunk(base, iat):
    t = _Thunk(base, _pe(SITE), ORIGINAL, {"receipt": iat})
    t.code = bytearray()  # the stock selector runs before any register save
    t.rel("e8", _pe(SELECT))
    t.emit("84c0")                      # test al, al
    t.rel("0f84", _pe(NOT_READY))       # stock not-ready: unchanged
    t.emit(_SAVE)
    t.emit("4c89ee")                    # rsi = r13 (ring, callee-saved across 0133CA50)
    t.emit("488d95d0feffff")            # rdx = rbp-0x130 (selector output)
    t.image()                           # rdi = PE image base
    t.call("receipt")
    t.emit("83f801")
    t.rel("0f84", "ready")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.rel("e9", _pe(NOT_READY))
    t.at("ready")
    t.restore()
    t.rel("e9", _pe(COPY))              # stock copy continuation (AL = 1 restored)
    return t.finish()


def bind_thunk(base, site, original, iat):
    t = _Thunk(base, _pe(site), original, {"bind": iat})
    t.emit("488b942400020000")          # rdx = _SAVE spill pointer
    t.image()                           # rdi = PE image base
    t.emit(b"\xbe" + site.to_bytes(4, "little"))  # esi = site (ELF)
    t.call("bind")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()                          # stock call [rax+slot] (RAX restored), then resume
    t.at("native")
    t.restore()
    t.resume()                          # captured natively: skip the stock bind
    return t.finish()


def windows():
    """Every byte window the three cuts depend on (patched and check-only)."""
    out = [(SITE, ORIGINAL), *CHECKS, (PRODUCER, PROLOGUE), *PRODUCER_CHECKS]
    out += [(site, call) for site, call, _, _ in BIND_SITES]
    out += [(load, raw) for _, _, load, raw in BIND_SITES]
    return tuple(out)


def install_water_readback(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Byte-check every window first, then append the receipt, producer and bind thunks."""
    for elf, raw in windows():
        expected = bytes.fromhex(raw)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"unexpected CS 1409 readback bytes at ELF {elf:#010x}")
    receipt, producer, bind = (export_iat_rva(name) for name in EXPORTS)
    code, patches = bytearray(), []

    def add(site, original, build):
        base = scene_code_rva + len(scene_code) + len(code)
        code.extend(build(base))
        patches.append((_pe(site), original, base, b"\xe9"))

    add(SITE, ORIGINAL, lambda base: receipt_thunk(base, receipt))
    add(PRODUCER, PROLOGUE, lambda base: entry_thunk(base, PRODUCER, producer, PROLOGUE))
    for site, call, _, _ in BIND_SITES:
        add(site, call, lambda base, site=site, call=call: bind_thunk(base, site, call, bind))
    scene_code.extend(code)
    for patch in patches:
        app_retarget(*patch)
    return len(patches)
