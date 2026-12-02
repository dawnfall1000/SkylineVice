"""Apply or verify the PS5 ELF library-site inventory in IDA batch mode."""
import csv
import hashlib
import os
import re
import traceback
from pathlib import Path
import ida_bytes
import ida_loader
import ida_diskio
import ida_name
import ida_nalt
import idc

root = Path(__file__).resolve().parents[2]
verify = os.getenv("SKYLINE_VERIFY_SITES") == "1"
receipt = root/"target"/("ps5-sites-verify.txt" if verify else "ps5-sites-write.txt")

def run():
    digest = ida_nalt.retrieve_input_file_sha256().hex()
    if digest != "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a":
        raise ValueError(digest)
    image = (root/"_decomp/ps5-retail/eboot.elf").read_bytes()
    if not verify and os.getenv("SKYLINE_MAP_ELF") == "1":
        import struct
        import ida_segment
        import ida_ida
        import ida_entry
        if ida_segment.get_segm_qty()!=1 or ida_segment.get_segm_name(ida_segment.getnseg(0))!="seg000":
            raise ValueError("expected fresh binary-loader database")
        ida_segment.del_segm(ida_segment.getnseg(0).start_ea,ida_segment.SEGMOD_KILL)
        ida_ida.inf_set_app_bitness(64)
        source = ida_diskio.open_linput(str(root/"_decomp/ps5-retail/eboot.elf"),False)
        for i,(typ,flags,pos,va,_,size,mem,_) in enumerate(struct.iter_unpack("<IIQQQQQQ",image[64:64+56*14])):
            if typ!=1:
                continue
            seg=ida_segment.segment_t()
            seg.start_ea,seg.end_ea,seg.bitness=va,va+mem,2
            seg.perm=(4 if flags&4 else 0)|(2 if flags&2 else 0)|(1 if flags&1 else 0)
            if not ida_segment.add_segm_ex(seg,f"load{i}","CODE" if flags&1 else "DATA",ida_segment.ADDSEG_QUIET):
                raise ValueError(("segment",i))
            ida_loader.file2base(source,pos,va,va+size,1)
        if ida_bytes.get_bytes(0x4366790,4)!=bytes.fromhex("554889e5"):
            raise ValueError("entry mapping")
        ida_entry.add_entry(0x4366790,0x4366790,"ps5_title_entry",True)
        ida_ida.inf_set_start_ea(0x4366790)
    base = ida_nalt.get_imagebase()
    count = 0
    with (root/"evidence/ps5-library-sites.tsv").open(encoding="utf-8") as f:
        for r in csv.DictReader(f,delimiter="\t"):
            va = int(r["elf_va"],16)
            ea = base+va
            off = ida_loader.get_fileregion_offset(ea)
            if off<0 or ida_bytes.get_bytes(ea,5)!=image[off:off+5]:
                raise ValueError(("bytes",hex(ea)))
            kind = r["kind"]
            symbol = r["verified_name"] or r["nid"]
            label = re.sub(r"[^a-zA-Z0-9_]","_",f"{kind}_{symbol}")[:180]+f"_{va:x}"
            info = f'{kind} {r["module"]}/{r["library"]} {symbol}, NID {r["nid"]}, target ELF VA {r["target_va"]}'
            old = ida_bytes.get_cmt(ea,True) or ""
            current = ida_name.get_name(ea)
            if verify:
                if not current or info not in old:
                    raise ValueError(("missing",hex(ea)))
            else:
                old_label = re.sub(r"[^a-zA-Z0-9_]","_",f"{kind}_{r['nid']}")+f"_{va:x}"
                if not current or current==old_label or ida_bytes.has_dummy_name(ida_bytes.get_flags(ea)):
                    if not ida_name.set_name(ea,label,ida_name.SN_NOWARN):
                        raise ValueError(("name",hex(ea),label))
                if info not in old and not ida_bytes.set_cmt(ea,(old+"\n"+info).strip(),True):
                    raise ValueError(("comment",hex(ea)))
            count += 1
    if not verify and not ida_loader.save_database(ida_loader.get_path(ida_loader.PATH_TYPE_IDB),0):
        raise ValueError("save")
    receipt.write_text(f"{count} verified={verify}")
try:
    run()
except Exception:
    receipt.write_text(traceback.format_exc())
    idc.qexit(1)
idc.qexit(0)



