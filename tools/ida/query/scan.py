"""Read-only scan of the running Kyty process for qword values. usage: scan.py <pid> <hex qword> [...]
Also: scan.py <pid> dump <hex addr> <nbytes>"""
import ctypes, sys, struct
from ctypes import wintypes as w
k = ctypes.WinDLL('kernel32', use_last_error=True)
class MBI(ctypes.Structure):
    _fields_ = [('BaseAddress', ctypes.c_ulonglong), ('AllocationBase', ctypes.c_ulonglong), ('AllocationProtect', w.DWORD),
                ('PartitionId', w.WORD), ('RegionSize', ctypes.c_ulonglong), ('State', w.DWORD), ('Protect', w.DWORD), ('Type', w.DWORD)]
k.OpenProcess.restype = w.HANDLE
k.VirtualQueryEx.argtypes = [w.HANDLE, ctypes.c_ulonglong, ctypes.POINTER(MBI), ctypes.c_size_t]
k.VirtualQueryEx.restype = ctypes.c_size_t
k.ReadProcessMemory.argtypes = [w.HANDLE, ctypes.c_ulonglong, ctypes.c_void_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t)]
pid = int(sys.argv[1])
h = k.OpenProcess(0x0410, False, pid)
assert h, ctypes.get_last_error()

def read(addr, n):
    buf = ctypes.create_string_buffer(n); got = ctypes.c_size_t()
    if not k.ReadProcessMemory(h, addr, buf, n, ctypes.byref(got)): return None
    return buf.raw[:got.value]

if sys.argv[2] == 'dump':
    a = int(sys.argv[3], 16); n = int(sys.argv[4])
    d = read(a, n) or b''
    for i in range(0, len(d), 16):
        qs = struct.unpack_from('<' + 'Q' * (len(d[i:i+16]) // 8), d, i)
        print(f'{a+i:012X} ' + ' '.join(f'{q:016X}' for q in qs))
    sys.exit()
pats = [struct.pack('<Q', int(x, 16)) for x in sys.argv[2:]]
addr = 0x1000000000; end = 0x1100000000  # guest heap window
mbi = MBI()
while addr < end and k.VirtualQueryEx(h, addr, ctypes.byref(mbi), ctypes.sizeof(mbi)):
    size = mbi.RegionSize
    if mbi.State == 0x1000 and mbi.Protect in (0x04, 0x02, 0x40, 0x20) :
        off = 0
        while off < size:
            n = min(1 << 24, size - off)
            d = read(mbi.BaseAddress + off, n)
            if d:
                for p in pats:
                    s = 0
                    while True:
                        i = d.find(p, s)
                        if i < 0: break
                        if i % 8 == 0: print(f'{p[::-1].hex()} at {mbi.BaseAddress + off + i:012X}')
                        s = i + 8
            off += n
    addr = mbi.BaseAddress + size
