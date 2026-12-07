"""One hook for both retail CPU heap slab destructor entries.

Install only with the native heap slab claim hook. The destructor's nine
slots are an engine object, not the physical-offset ABI. Other receivers
replay the stock prologue. The native singleton never reaches console free.
"""

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_retire_engine_heap_slabs",)
CUT = (sym("ReleaseRetailEngineHeapSlabPairs"), "554889e54157")
ANCHORS = (
    (sym("DestroyRetailEngineHeapSlabOwner"), "488d05e9d6e001488907e901000000"),
    (sym("HeapSlabRetireAnchorsAnchor3"), "41564154534c8b77084889fb"),
)


def install_heap_slab_retire(scene_code, scene_code_rva, export_iat_rva,
                             app_retarget, read_instructions):
    for elf, stock in (CUT, *ANCHORS):
        expected = bytes.fromhex(stock)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected heap slab destructor instructions at ELF {elf:#x}")
    elf, stock = CUT
    entry = scene_code_rva + len(scene_code)
    t = _Thunk(entry, _pe(elf), stock, {"retire": export_iat_rva(EXPORTS[0])})
    t.emit("4889fe")  # RSI = stock receiver
    t.image()          # RDI = mapped PE base
    t.call("retire")
    t.emit("83f801")
    t.rel("0f82", "stock")
    t.rel("0f87", "fatal")
    t.restore()
    t.emit("c3")      # both stock callers still have their original return word
    t.at("stock")
    t.restore()
    t.replay()
    t.at("fatal")
    t.restore()
    t.emit("cd410f0b")
    fragment = t.finish()
    app_retarget(_pe(elf), stock, entry, b"\xe9")
    scene_code.extend(fragment)
