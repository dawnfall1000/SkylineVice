"""Seed the retail title entry in the open IDA database. Run via File > Script file."""
import json
import traceback
from pathlib import Path

import ida_auto
import ida_bytes
import ida_entry
import ida_funcs
import ida_ida
import ida_kernwin
import ida_loader
import ida_name
import ida_nalt
import ida_segment
import ida_ua

ROOT = Path(__file__).resolve().parents[2]
RECEIPT = ROOT / "target" / "ida-ps5-entry.json"
ENTRY_VA = 0x4366790
ENTRY_BYTES = bytes.fromhex("55 48 89 e5 41 57 41 56 53 50 44 8b 37 48 89 f3")
INPUTS = {
    "4a8b2d1dc72d7f8320b98a61293cd9a0aad3a99d61b375e4a99e436afc13f3b1": 0x43aed60,
    "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a": 0x436a790,
}


def record(**fields):
    RECEIPT.parent.mkdir(parents=True, exist_ok=True)
    RECEIPT.write_text(json.dumps(fields, indent=2), encoding="utf-8")
    print("[SkylineVice]", fields)


def start():
    digest = ida_nalt.retrieve_input_file_sha256().hex()
    if digest not in INPUTS or ida_ida.inf_get_procname() != "metapc":
        raise ValueError(f"Unexpected input or processor: {digest}, {ida_ida.inf_get_procname()}")
    image_base = ida_nalt.get_imagebase()
    ea = ida_loader.get_fileregion_ea(INPUTS[digest])
    if ida_bytes.get_bytes(ea, len(ENTRY_BYTES)) != ENTRY_BYTES:
        ea = image_base + ENTRY_VA
    if ida_bytes.get_bytes(ea, len(ENTRY_BYTES)) != ENTRY_BYTES:
        raise ValueError("The mapped entry does not contain the verified x86-64 prologue")
    seg = ida_segment.getseg(ea)
    if not seg or seg.bitness != 2:
        raise ValueError("Entry segment needs a 64-bit x86 mapping")
    func = ida_funcs.get_func(ea)
    if func and func.start_ea != ea:
        raise ValueError("An existing function covers the entry internally")
    if not ida_bytes.is_code(ida_bytes.get_flags(ea)) and not ida_ua.create_insn(ea):
        raise ValueError("IDA could not define the first instruction")
    original = ida_name.get_name(ea)
    name = original if original and not ida_bytes.has_dummy_name(ida_bytes.get_flags(ea)) else "ps5_title_entry"
    if not ida_entry.add_entry(ea, ea, name, True):
        raise ValueError("IDA could not register the entry")
    ida_ida.inf_set_start_ea(ea)
    note = "PS5 retail executable entry. ELF VA 0x04366790; original SELF file offset 0x043AED60."
    old = ida_bytes.get_cmt(ea, True) or ""
    if note not in old and not ida_bytes.set_cmt(ea, (old + "\n" + note).strip(), True):
        raise ValueError("Could not annotate entry")
    ida_ida.inf_set_auto_enabled(True)
    ida_auto.enable_auto(True)
    ida_auto.auto_make_proc(ea)
    ida_auto.plan_ea(ea)
    ida_kernwin.jumpto(ea)
    details = dict(database=ida_loader.get_path(ida_loader.PATH_TYPE_IDB),
                   sha256=digest, entry_ea=hex(ea), elf_va=hex(ENTRY_VA),
                   start_ea=hex(ida_ida.inf_get_start_ea()), segment=ida_segment.get_segm_name(seg),
                   auto_enabled=ida_ida.inf_is_auto_enabled(), name=ida_name.get_name(ea))
    record(status="queued", **details)

    def observe():
        function = ida_funcs.get_func(ea)
        record(status="entry function defined" if function and function.start_ea == ea else "queued",
               queues_empty=ida_auto.auto_is_ok(), **details)
        return -1

    ida_kernwin.register_timer(1500, observe)


try:
    start()
except Exception:
    record(status="error", error=traceback.format_exc())
    raise
