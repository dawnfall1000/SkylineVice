"""Read-only verification of the automatically renamed thunk, outside explicit requests."""
from pathlib import Path
import hashlib
import json
import struct
import ida_auto
import ida_bytes
import ida_funcs
import ida_loader
import ida_name
import ida_pro
import idautils
import idc

ROOT=Path(__file__).resolve().parents[4]
D=ROOT/'target/metadata-reconciliation-t_772cce38'
mode=idc.ARGV[1]
rc=1
try:
    assert mode in ('before','after')
    ida_auto.auto_wait()
    va=0x06389180
    data=(ROOT/'_decomp/ps5-retail/eboot.elf').read_bytes()
    assert hashlib.sha256(data).hexdigest()=='8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
    phoff,=struct.unpack_from('<Q',data,0x20)
    size,n=struct.unpack_from('<HH',data,0x36)
    loads=[p for i in range(n) if (p:=struct.unpack_from('<IIQQQQQQ',data,phoff+i*size))[0]==1]
    p=next(p for p in loads if p[3]<=va<p[3]+p[5])
    off=p[2]+va-p[3]
    expected=data[off:off+16]
    assert bytes(ida_bytes.get_original_byte(va+i) for i in range(16))==expected
    func=ida_funcs.get_func(va)
    assert func and func.start_ea==va
    targets=list(idautils.CodeRefsFrom(va,0))
    assert targets==[0x01C794C0],targets
    name=ida_name.get_name(va)
    if mode=='after':assert name=='j_DestroyAlternateProxyBody',name
    result=dict(va=f'{va:08X}',name=name,original_bytes=expected.hex(),offset=off,targets=[f'{t:08X}' for t in targets],flags=func.flags)
    (D/('derived-thunk-'+mode+'.json')).write_text(json.dumps(result,indent=2)+'\n')
    print(result)
    rc=0
finally:
    ida_loader.set_database_flag(ida_loader.DBFL_KILL)
    ida_pro.qexit(rc)
