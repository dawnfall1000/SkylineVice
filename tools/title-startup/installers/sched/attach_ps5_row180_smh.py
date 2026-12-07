"""Cold/empty SMH ownership at the retail row 180 call and frame capacity cut."""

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
from installers.sched.attach_ps5_row180_hair_recipes import _original_call
from installers.sched.attach_ps5_row180_post_depth_mode7 import _frame
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "prepare": b"skylinevice_prepare_row180_smh",
    "capacity": b"skylinevice_row180_smh_empty_capacity",
    "native": b"skylinevice_row180_smh_native",
    "recipes": b"skylinevice_row180_hair_recipe_native",
}
EXPORTS = tuple(_SYMBOLS.values())


def _register(t):
    t.test_mask("native", 1)
    t.rel("0f85", "reject")  # a second registration is unported recreation
    t.test_mask("recipes", 3)
    t.rel("0f84", "stock")
    _frame(t)  # pinned guest TLS frame selection; r8d carries frame
    t.emit("4489c6")  # esi = frame, rdi = image
    t.call("prepare")
    t.emit("83f801")
    t.rel("0f85", "reject")  # no stock retry once a native recipe selected this path
    t.restore()
    t.resume(sym("Row180SmhRow180SmhAnchor19"))
    t.at("stock")
    t.restore()
    _original_call(t, sym("Row180SmhRegisterSite2"))


def _capacity(t):
    t.image()
    t.call("capacity")
    t.emit("4883f8ff")  # MAX = guarded refusal
    t.rel("0f84", "reject")


def _before_resets(t):
    # The TLS-selected history path reads the previous active lists before
    # 0626E69B clears the counts. Validate the original inputs here, not only
    # at the later pool read. Preserve the TLS base in RAX.
    _capacity(t)
    t.restore()
    t.replay()


def _pool_read(t):
    _capacity(t)
    t.emit("4885c0")
    t.rel("0f84", "stock")
    t.emit("89c0")  # discard the native discriminator, retain capacity in EAX
    t.keep_result()
    t.restore()
    # Replay every intervening stock publication and live-in. Replace only
    # the pool pointer +0xC read. The guest allocator at 0626E71E still owns
    # its transient allocation, even for zero bytes. No host scratch pointer
    # is published into the stock arena or passed to the later key-bank code.
    t.emit("c5f857c0")
    t.rel("c5f81105", _pe(sym("Row180SmhPoolReadGlobal14")))
    t.rel("c5f81105", _pe(sym("Row180SmhPoolReadGlobal15")))
    t.emit("b900200000ba01000000be0400000041bf01000000")
    t.resume(sym("Row180SmhRow180SmhAnchor22"))
    t.at("stock")
    t.restore()
    t.replay(3, 7)


def _guard(t, disp):
    t.test_mask("native", 1)
    t.rel("0f85", "reject")
    t.restore()
    t.replay(*(disp or ()))


# Guard the selected operations, not their unconditional wrappers. The real
# 0628A6C2 zero-active branch and 0628A8F0 mask publication stay stock.
_GUARDS = (
    (sym("Row180SmhGuardsAnchor4"), "4c8b25c0be3e08", (3, 7)),   # first nonempty mask-list read
    (sym("Row180SmhGuardsAnchor5"), "488b155ab8430a", (3, 7)),    # instance insertion
    (sym("Row180SmhGuardsAnchor6"), "8b15dbae430a", (2, 6)),      # selected nonempty alias queue
    (sym("Row180SmhGuardsAnchor7"), "488b35b9a34c0d", (3, 7)),    # instance release A
    (sym("Row180SmhGuardsAnchor8"), "488b358aa44b0d", (3, 7)),    # instance release B
    (sym("Row180SmhGuardsAnchor9"), "f00fc10debcbae05", (4, 8)),  # nonempty scratch reservation
    (sym("Row180SmhGuardsAnchor10"), "488b1561774008", (3, 7)),    # migration with live records
    (sym("Row180SmhGuardsAnchor11"), "8b05ca754008", (2, 6)),      # migration backing request
    (sym("Row180SmhGuardsAnchor12"), "554889e54157", None),        # unported recreation
    (sym("Row180SmhGuardsAnchor13"), "8b1d7c7d1908", (2, 6)),      # first SMH-specific teardown read
)


def install_row180_smh(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Install as one unit; remove 0647E19C from the old recipe installer first."""
    specs = [
        (sym("Row180SmhSpecsAnchor16"), "e87f9c4cfd", _register),
        (sym("Row180SmhSpecsAnchor17"), "f68010ffffff06", _before_resets),
        (sym("Row180SmhSpecsAnchor18"), "488b05c07c4008", _pool_read),
        *((elf, raw, lambda t, disp=disp: _guard(t, disp)) for elf, raw, disp in _GUARDS),
    ]
    for elf, stock in (
        *((elf, stock) for elf, stock, _ in specs),
        (sym("Row180SmhRow180SmhAnchor19"), "8b1de95dc904"),
        (sym("Row180SmhRow180SmhAnchor20"), "31c08905117f40088905eb7e40088905f57e4008"),
        (sym("Row180SmhRow180SmhAnchor21"), "c5f857c0c5f811052c7f4008c5f81105307f4008b900200000ba01000000be0400000041bf010000008b400c"),
        (sym("Row180SmhRow180SmhAnchor22"), "3d002000000f42c8"),
        (sym("Row180SmhRow180SmhAnchor23"), "e8fd9d23fb"),
        (sym("Row180SmhRow180SmhAnchor24"), "0000003f"),
        (sym("Row180NamedScopesRow180NamedScopesAnchor86"), "8b05ccbe3e084885c00f841f020000"),
        (sym("Row180NamedScopesRow180NamedScopesAnchor87"), "31db4531f64c893504bd3e0848891d05bd3e08"),
    ):
        raw = bytes.fromhex(stock)
        if read_bytes(_pe(elf), len(raw)) != raw:
            raise ValueError(f"Unexpected row 180 SMH instructions at ELF {elf:#x}")

    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}
    base, fragment, pending = scene_code_rva + len(scene_code), bytearray(), []
    for elf, stock, build in specs:
        address = base + len(fragment)
        thunk = _Thunk(address, _pe(elf), stock, iats)
        build(thunk)
        fragment.extend(thunk.finish())
        pending.append((_pe(elf), bytes.fromhex(stock).hex(), address, b"\xe9"))
    for args in pending:
        app_retarget(*args)
    scene_code.extend(fragment)
