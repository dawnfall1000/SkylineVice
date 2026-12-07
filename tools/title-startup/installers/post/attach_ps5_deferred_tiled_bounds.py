"""Checked cuts for deferred_tiled 1/3 (CS 5-278) and its selected alias.

One native owner serves every in-job reader of job+108 inside 062F6D30:

- 062F89AD publishes AD30[dword 0B9AAE58] into job+108. Selector 0 with a
  native owner publishes the null guest cell (replayed load); otherwise stock.
  Replaces the mode-two index-18 read check at this site.
- 062F8A5E first whole-range 0x85 access of job+108; native rejoin 062F8AA6.
- 062F9B83 nonzero dispatch after the stock CPU formatting at 062F9B7E;
  native rejoin 062F9DD1 after the legacy compute command, budget checks and
  console barrier. Replaces the deferred_tiled consumer guard at this site.
- 062F9D8D shared tail (zero count from 062F9B54 and the stock nonzero paths
  062F9D4E/062F9D87/062FB82D); native rejoin 062F9DD1 without a dispatch.

Every cut replays stock on 0, rejoins on 1 and traps on anything else. Run
before the mode-two and deferred_tiled_cpu installers, and pass SITES to them
as their exclusion set.
"""

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

PUBLISH = b"skylinevice_publish_tiled_bounds_alias"
RANGE = b"skylinevice_tiled_bounds_range"
DISPATCH = b"skylinevice_dispatch_tiled_screen_bounds"
EXPORTS = (DISPATCH, PUBLISH, RANGE)

SITE = sym("SelectRetailTiledResetShadowMaskScreenBounds")
STOCK = "488b05fe5e0f05"
REJOIN = sym("DeferredTiledBoundsRejoin")
ALIAS_SITE = sym("DeferredTiledBoundsAliasSite")
ALIAS_STOCK = "488b0cca488b1558216b05"  # load AD30[rcx]; load 0B9AAB10
FIRST_RANGE = sym("DeferredTiledBoundsFirstRange")
FIRST_RANGE_REJOIN = sym("DeferredTiledBoundsFirstRangeRejoin")
TAIL = sym("DeferredTiledBoundsTail")
JOB_ALIAS_LOAD = "488b8308010000"  # mov rax, [rbx+108]
SITES = (ALIAS_SITE, FIRST_RANGE, SITE, TAIL)

ANCHORS = (
    (sym("DeferredTiledBoundsAnchorsAnchor7"), "488d15b0236b05"),  # rdx = &0B9AAD30
    (sym("DeferredTiledBoundsAnchorsAnchor8"), "8b0db9246b05"),  # ecx = dword 0B9AAE58
    (sym("PublishSelectedTiledScreenBoundsAlias"), "48898b08010000"),  # job+108 = selected alias
    (sym("DeferredTiledBoundsAnchorsAnchor10"), "488b50084885d27438"),  # backing test -> 062F8AA6
    (sym("DeferredTiledBoundsAnchorsAnchor11"), "e8ea6df4f9"),  # 0x85 call, returns to 062F8AA6
    (sym("DeferredTiledBoundsAnchorsAnchor12"), "837b28004c8b6b080f842b0200004c8b7328"),
    (sym("DeferredTiledBoundsAnchorsAnchor13"), "e8ddfe5dfa"),
    (sym("DeferredTiledBoundsAnchorsAnchor14"), "488b8b08010000"),
    (sym("DeferredTiledBoundsAnchorsAnchor15"), "e8426e62fa"),
    (sym("DeferredTiledBoundsAnchorsAnchor16"), "753d"),  # header bypass -> tail
    (sym("DeferredTiledBoundsAnchorsAnchor17"), "488b50084885d27434"),  # backing test -> 062F9DD1
    (sym("DeferredTiledBoundsAnchorsAnchor18"), "e8bf5af4f9"),
    (REJOIN, "448a3df55c0f05"),
    (sym("DeferredTiledBoundsAnchorsAnchor19"), "e95be5ffff"),  # budget flush -> tail
)


def install_tiled_screen_bounds(scene_code, scene_code_rva, export_iat_rva,
                                app_retarget, read_bytes, *, enable=False):
    if not enable:
        return
    for site, hexbytes in ANCHORS + ((ALIAS_SITE, ALIAS_STOCK), (FIRST_RANGE, JOB_ALIAS_LOAD),
                                     (SITE, STOCK), (TAIL, JOB_ALIAS_LOAD)):
        expected = bytes.fromhex(hexbytes)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"deferred tiled bounds anchor drift at ELF {site:#x}")
    iats = {key: export_iat_rva(name) for key, name in
            (("publish", PUBLISH), ("range", RANGE), ("dispatch", DISPATCH))}

    def install_tiled_bounds_site(site, stock, build):
        base = scene_code_rva + len(scene_code)
        t = _Thunk(base, _pe(site), stock, iats)
        build(t)
        code = t.finish()
        app_retarget(_pe(site), stock, base, b"\xe9")
        scene_code.extend(code)

    def outcome(t, rejoin, replay):
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.rel("0f82", "stock")
        t.restore()
        if rejoin is None:
            t.replay(*replay)  # Native publication still performs the load.
        else:
            t.resume(rejoin)
        t.at("stock")
        t.restore()
        t.replay(*replay)

    def publish(t):
        t.emit("89ce")  # ESI = selector (RCX zero-extended dword).
        t.image()
        t.call("publish")
        outcome(t, None, (7, 11))

    def alias_range(site, rejoin):
        def build(t):
            # SysV (image, job RBX, ctx R13, site).
            t.emit("4889de4c89ea")
            t.emit(b"\xb9" + site.to_bytes(4, "little"))
            t.image()
            t.call("range")
            outcome(t, rejoin, ())
        return build

    def dispatch(t):
        # SysV (image, job RBX, ctx R13, count R14D).
        t.emit("4889de4c89ea4489f1")
        t.image()
        t.call("dispatch")
        outcome(t, REJOIN, (3, 7))

    install_tiled_bounds_site(ALIAS_SITE, ALIAS_STOCK, publish)
    install_tiled_bounds_site(FIRST_RANGE, JOB_ALIAS_LOAD, alias_range(FIRST_RANGE, FIRST_RANGE_REJOIN))
    install_tiled_bounds_site(SITE, STOCK, dispatch)
    install_tiled_bounds_site(TAIL, JOB_ALIAS_LOAD, alias_range(TAIL, REJOIN))
