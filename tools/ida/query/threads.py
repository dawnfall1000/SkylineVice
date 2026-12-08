"""Suspend each thread of a running Kyty process and list guest ELF addresses found on its stack.
usage: threads.py <pid> [<hex address prefix filter>]   (guest image base 0x900000000 is hard-coded below)"""
import ctypes, sys, struct
from ctypes import wintypes as w
from collections import Counter
k=ctypes.WinDLL('kernel32',use_last_error=True)
pid=int(sys.argv[1])
class TE(ctypes.Structure):
    _fields_=[('dwSize',w.DWORD),('cnt',w.DWORD),('tid',w.DWORD),('pid',w.DWORD),('pri',w.LONG),('delta',w.LONG),('flags',w.DWORD)]
class CTX(ctypes.Structure):
    _pack_=16
    _fields_=[('pad',ctypes.c_ubyte*0x30),('ContextFlags',w.DWORD),('pad2',ctypes.c_ubyte*(0x78-0x34)),('regs',ctypes.c_uint64*16),('Rip',ctypes.c_uint64),('rest',ctypes.c_ubyte*(0x4d0-0x100))]
k.OpenProcess.restype=w.HANDLE; k.OpenThread.restype=w.HANDLE; k.CreateToolhelp32Snapshot.restype=w.HANDLE
hp=k.OpenProcess(0x10|0x400,False,pid)
snap=k.CreateToolhelp32Snapshot(4,0)
te=TE(); te.dwSize=ctypes.sizeof(TE); tids=[]
ok=k.Thread32First(w.HANDLE(snap),ctypes.byref(te))
while ok:
    if te.pid==pid: tids.append(te.tid)
    ok=k.Thread32Next(w.HANDLE(snap),ctypes.byref(te))
res={}
for t in tids:
    ht=k.OpenThread(0x2|0x8|0x40,False,t)
    if not ht: continue
    k.SuspendThread(w.HANDLE(ht))
    buf=ctypes.create_string_buffer(0x4d0+16)
    addr=(ctypes.addressof(buf)+15)&~15
    c=CTX.from_address(addr); c.ContextFlags=0x10000B
    if k.GetThreadContext(w.HANDLE(ht),ctypes.c_void_p(addr)):
        rsp=c.regs[4]; rip=c.Rip
        data=ctypes.create_string_buffer(0x1000); n=ctypes.c_size_t()
        k.ReadProcessMemory(w.HANDLE(hp),ctypes.c_void_p(rsp),data,0x1000,ctypes.byref(n))
        vals=struct.unpack('<%dQ'%(n.value//8),data.raw[:n.value//8*8])
        g=[v-0x900000000 for v in vals if 0x900001000<=v<0x909000000]
        if 0x900001000<=rip<0x909000000: g.insert(0,rip-0x900000000)
        res[t]=(rsp,g)
    k.ResumeThread(w.HANDLE(ht)); k.CloseHandle(w.HANDLE(ht))
want=sys.argv[2] if len(sys.argv)>2 else None
for t,(rsp,g) in sorted(res.items(), key=lambda x:x[1][0]):
    if g and (not want or any(('%08X'%a).startswith(want) for a in g)):
        print('%5x rsp=%x '%(t,rsp)+' '.join('%08X'%a for a in g[:12]))
