"""Inventory retail ELF import relocations and unwind-rooted direct PLT callers."""

import csv
import hashlib
import re
import struct
import sys
from pathlib import Path

from iced_x86 import Decoder, FlowControl

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "external/AnyPS5/tools"))
import nid_names

def inventory():
    data = (root / "_decomp/ps5-retail/eboot.elf").read_bytes()
    if hashlib.sha256(data).hexdigest() != "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a":
        raise ValueError("unexpected build")
    names = nid_names.load_db(nid_names.DEFAULT_CACHE)
    ph = list(struct.iter_unpack("<IIQQQQQQ", data[64:64+56*14]))
    def offset(va):
        for kind, _, pos, start, _, size, _, _ in ph:
            if kind == 1 and start <= va < start+size:
                return pos + va-start
        raise ValueError(hex(va))
    _, _, pos, _, _, size, _, _ = next(p for p in ph if p[0]==2)
    entries = list(struct.iter_unpack("<QQ", data[pos:pos+size]))
    tags = dict(entries)
    def string(idx):
        p = offset(tags[5])+idx
        return data[p:data.index(0,p)].decode()
    alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+-"
    libraries = {v>>48:string(v & 0xffffffff) for k,v in entries if k==0x61000049}
    modules = {v>>48:string(v & 0xffffffff) for k,v in entries if k==0x61000045}
    source_names = {}
    rows = []
    stubs = {}
    for addr,length in [(23,2),(7,8)]:
        pos = offset(tags[addr])
        for slot, info, addend in struct.iter_unpack("<QQq",memoryview(data)[pos:pos+tags[length]]):
            sym = info>>32
            if not sym:
                continue
            idx, _, _, section, _, _ = struct.unpack_from("<IBBHQQ",data,offset(tags[6])+24*sym)
            if section:
                continue
            nid,lib,mod = string(idx).split("#")
            name = names.get(nid,"")
            if name and nid_names.compute_nid(name)!=nid:
                name = ""
            module = modules[alphabet.index(mod)]
            if not name:
                if module not in source_names:
                    tokens = set()
                    for path in nid_names.source_files(nid_names.PRX/module):
                        tokens.update(re.findall(r"[A-Za-z_][A-Za-z0-9_]*",path.read_text(encoding="utf-8")))
                    source_names[module] = {nid_names.compute_nid(t):t for t in tokens}
                name = source_names[module].get(nid,"")
            common = [libraries[alphabet.index(lib)],modules[alphabet.index(mod)],nid,name]
            rows.append(["slot",slot,slot,*common])
    text = data[ph[0][2]:ph[0][2]+ph[0][5]]
    slots = {ea:fields for _,ea,_,*fields in rows}
    for match in re.finditer(rb"\xff\x25",text):
        stub = match.start()
        slot = stub+6+struct.unpack_from("<i",text,stub+2)[0]
        if slot in slots and text[stub+6:stub+7]==b"\x68" and text[stub+11]==0xe9:
            stubs[stub] = slots[slot]
            rows.append(["plt",stub,slot,*slots[slot]])
    _,_,p,va,_,_,_,_ = ph[2]
    count = struct.unpack_from("<I",data,p+8)[0]
    starts = [va+x for x,_ in struct.iter_unpack("<ii",data[p+12:p+12+8*count])]
    for i in range(len(starts)):
        lo = starts[i]
        hi = starts[i+1] if i+1<len(starts) else len(text)
        block = text[lo:hi]
        decoder = Decoder(64,block,ip=lo)
        pending = [lo]
        visited = set()
        while pending:
            ea = pending.pop()
            if not lo<=ea<hi or ea in visited:
                continue
            decoder.position = ea-lo
            decoder.ip = ea
            for ins in decoder:
                if ins.ip in visited or ins.is_invalid:
                    break
                visited.add(ins.ip)
                flow = ins.flow_control
                if flow in (FlowControl.CALL,FlowControl.UNCONDITIONAL_BRANCH):
                    target = ins.near_branch_target
                    if target in stubs:
                        kind = "call" if flow==FlowControl.CALL else "tail_jump"
                        rows.append([kind,ins.ip,target,*stubs[target]])
                if ins.is_ip_rel_memory_operand and ins.ip not in stubs:
                    target = ins.ip_rel_memory_address
                    symbol = slots.get(target) or stubs.get(target)
                    if symbol:
                        kind = {FlowControl.INDIRECT_CALL:"indirect_call",FlowControl.INDIRECT_BRANCH:"indirect_jump"}.get(flow,"reference")
                        rows.append([kind,ins.ip,target,*symbol])
                if flow in (FlowControl.CONDITIONAL_BRANCH,FlowControl.UNCONDITIONAL_BRANCH):
                    pending.append(ins.near_branch_target)
                if flow not in (FlowControl.NEXT,FlowControl.CALL,FlowControl.INDIRECT_CALL,FlowControl.CONDITIONAL_BRANCH):
                    break
    out = root/"evidence/ps5-library-sites.tsv"
    with out.open("w",newline="",encoding="utf-8") as f:
        writer=csv.writer(f,delimiter="\t",lineterminator="\n")
        writer.writerow(["kind","elf_va","target_va","library","module","nid","verified_name"])
        for kind,ea,target,*rest in sorted(rows):
            writer.writerow([kind,hex(ea),hex(target),*rest])

if __name__=="__main__":
    inventory()

