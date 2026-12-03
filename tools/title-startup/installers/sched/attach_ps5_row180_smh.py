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
    t.resume(0x0647E1A1)
    t.at("stock")
    t.restore()
    _original_call(t, 0x03947E20)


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
    t.rel("c5f81105", _pe(0x0E676600))
    t.rel("c5f81105", _pe(0x0E67660C))
    t.emit("b900200000ba01000000be0400000041bf01000000")
    t.resume(0x0626E6F4)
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
    (0x0628A6D1, "4c8b25c0be3e08", (3, 7)),   # first nonempty mask-list read
    (0x0423AB27, "488b155ab8430a", (3, 7)),    # instance insertion
    (0x0423B6EF, "8b15dbae430a", (2, 6)),      # selected nonempty alias queue
    (0x011ABFC8, "488b35b9a34c0d", (3, 7)),    # instance release A
    (0x011BBEF7, "488b358aa44b0d", (3, 7)),    # instance release B
    (0x08B89A35, "f00fc10debcbae05", (4, 8)),  # nonempty scratch reservation
    (0x0626EC20, "488b1561774008", (3, 7)),    # migration with live records
    (0x0626EF80, "8b05ca754008", (2, 6)),      # migration backing request
    (0x0647E7C0, "554889e54157", None),        # unported recreation
    (0x064DE872, "8b1d7c7d1908", (2, 6)),      # first SMH-specific teardown read
)


def install_row180_smh(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Install as one unit; remove 0647E19C from the old recipe installer first."""
    specs = [
        (0x0647E19C, "e87f9c4cfd", _register),
        (0x0626E3F7, "f68010ffffff06", _before_resets),
        (0x0626E6C1, "488b05c07c4008", _pool_read),
        *((elf, raw, lambda t, disp=disp: _guard(t, disp)) for elf, raw, disp in _GUARDS),
    ]
    for elf, stock in (
        *((elf, stock) for elf, stock, _ in specs),
        (0x0647E1A1, "8b1de95dc904"),
        (0x0626E69B, "31c08905117f40088905eb7e40088905f57e4008"),
        (0x0626E6C8, "c5f857c0c5f811052c7f4008c5f81105307f4008b900200000ba01000000be0400000041bf010000008b400c"),
        (0x0626E6F4, "3d002000000f42c8"),
        (0x0626E71E, "e8fd9d23fb"),
        (0x09C7B784, "0000003f"),
        (0x0628A6C2, "8b05ccbe3e084885c00f841f020000"),
        (0x0628A8F0, "31db4531f64c893504bd3e0848891d05bd3e08"),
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
