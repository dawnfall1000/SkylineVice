"""Producer-local hooks for the B2–B5 transient attachment outputs."""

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
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_CHECK = b"skylinevice_check_b2_b5_transient_create"
_PUBLISH = b"skylinevice_publish_b2_b5_transient_attachment"
EXPORTS = (_CHECK, _PUBLISH)


def install_transient_b2_b5(scene_code, scene_code_rva, export_iat_rva,
                            app_retarget, read_bytes):
    """Keep title factories and their stores, then realize the witnessed output."""
    iats = {"check": export_iat_rva(_CHECK), "publish": export_iat_rva(_PUBLISH)}
    fragment = bytearray()
    patches = []
    base = scene_code_rva + len(scene_code)

    def verify(elf, original):
        if read_bytes(_pe(elf), len(original) // 2).hex() != original:
            raise ValueError(f"Unexpected B2–B5 producer instructions at ELF {elf:#x}")

    def begin(elf, original):
        verify(elf, original)
        target = base + len(fragment)
        patches.append((_pe(elf), original, target, b"\xe9"))
        return _Thunk(target, _pe(elf), original, iats)

    def admit(thunk, symbol):
        thunk.image()
        thunk.call(symbol)
        thunk.emit("84c0")
        thunk.rel("0f84", "reject")
        thunk.restore()

    # Fixed/dynamic argument setup, dynamic peer, and actual depth-view bind.
    for elf, original in (
        (sym("SelectRetailB2B5TransientPassInterval"), "bab200b300be9ae95d62b9e203000041b870020000"),
        (sym("TransientB2B5TransientB2B5Anchor2"), "e9115d2801"),
        (sym("TransientB2B5TransientB2B5Anchor3"), "e908fcffff"),
        (sym("TransientB2B5TransientB2B5Anchor4"), "49894718"),
        (sym("site_B2B5DepthView"), "e83bc989fc"),
        (sym("TransientB2B5TransientB2B5Anchor6"), "e8d2f7c3fd"),  # Ordered two-color bind.
        (sym("TransientB2B5TransientB2B5Anchor7"), "488b93a0070000"),
        (sym("TransientB2B5TransientB2B5Anchor8"), "488b93a8070000"),
    ):
        verify(elf, original)

    for elf, original in (
        (sym("CreateRetailB2B5FirstColorResource"), "e896ce53fe"),
        (sym("TransientB2B5TransientB2B5Anchor10"), "e861ce53fe"),
        (sym("TransientB2B5TransientB2B5Anchor11"), "e818ce53fe"),
        (sym("TransientB2B5TransientB2B5Anchor12"), "e8abcd53fe"),
        (sym("TransientB2B5TransientB2B5Anchor13"), "e81fcd53fe"),
    ):
        t = begin(elf, original)
        t.emit("4889f28b758c")  # RDX = prior wrapper, ESI = original hash.
        admit(t, "check")
        t.replay(1, 5)
        fragment.extend(t.finish())

    for elf, original, prefix, factory, descriptor, clear in (
        (sym("PublishRetailB2B5FirstColorWrapper"), "49890741c6450d00", 3, sym("CreateRetailB2B5FirstColorResource"), -0x82, -0x50),
        (sym("PublishRetailB2B5SecondaryColorWrapper"), "49894728b800000000", 4, sym("TransientB2B5TransientB2B5Anchor10"), -0x82, -0x50),
        (sym("PublishRetailB2B5AdditionalColorWrapper"), "49894708488d9570ffffff", 4, sym("TransientB2B5TransientB2B5Anchor11"), -0x82, -0x50),
        (sym("PublishRetailB2B5SampledDepthCompanion"), "49894720c5f9efc0", 4, None, -0x90, -0x60),
        (sym("PublishRetailB2B5FinalColorWrapper"), "4883c42049894730", 8, sym("TransientB2B5TransientB2B5Anchor13"), -0xAE, -0x70),
    ):
        t = begin(elf, original)
        t.code[:0] = t.original[:prefix]  # Keep the actual CPU publication.
        t.emit("498d77f8")  # RSI = hash entry, R15 points at its first output.
        if factory is None:
            t.emit("498b57184889c1")  # RDX = depth wrapper, RCX = sampled wrapper.
        else:
            t.emit("4889c2b9")  # RDX = color wrapper, ECX = factory ELF address.
            t.emit(struct.pack("<I", factory))
        t.emit("4c8d85")  # R8/R9 = descriptor and clear.
        t.emit(struct.pack("<i", descriptor))
        t.emit(bytes((0x4c, 0x8d, 0x4d, clear & 0xff)))
        admit(t, "publish")
        t.emit(t.original[prefix:])
        t.resume()
        fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
