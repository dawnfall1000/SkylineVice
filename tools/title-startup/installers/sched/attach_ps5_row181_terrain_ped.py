"""Row 181: native terrain and PED operations, no callback-level shortcuts."""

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

import struct
from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _Stock
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b'skylinevice_row181_terrain_ped',)
# (site, bytes, owner ordinal, operation): root, alias, guard, retire alias, retire root.
CALLS = (
    (0x643D7C2,'e809e578fb',0,0), (0x643D84C,'e87fe478fb',1,0),
    (0x643DA2A,'e8118b78fb',2,0), (0x643DA99,'e8e2bc78fb',2,1),
    (0x5B9913C,'e8cf2acdfd',3,0), (0x5B99165,'e8d6497cfb',3,1),
    (0x5B991EB,'e8202acdfd',4,0), (0x5B99207,'e834497cfb',4,1),
    # terrain_geometry 02996140: 0386BC10 root, 0135DB40 alias, 025D58D0 root, 0135DB40 alias.
    (0x2996272,'e89959ed00',5,0), (0x29962A4,'e897789cfe',5,1),
    (0x29962D8,'e8f3f5c3ff',6,0), (0x29962FD,'e83e789cfe',6,1),
)
RETIRE = (
    (0x643EC06,'488b3d2be3eb05',0,4),(0x643EC22,'488b3d1fe3eb05',1,4),
    (0x643E7E5,'488b1d5cd2f205',2,3),(0x643E843,'488b3df6d1f205',2,4),
    (0x5B9C018,'488b1d01713606',3,3),(0x5B9C07F,'488b3d92703606',3,4),
    (0x5B9C092,'488b1daf703606',4,3),(0x5B9C0EE,'488b3d4b703606',4,4),
    # 0643E8DF/E93B/E94E/E9AA: alias 18, root 10, alias 28, root 20 (engine order).
    (0x643E8DF,'488b1d32c19805',5,3),(0x643E93B,'488b3dcec09805',5,4),
    (0x643E94E,'488b1dd3c09805',6,3),(0x643E9AA,'488b3d6fc09805',6,4),
)
# Guard at the instruction start, not a RIP scanner's possible prefix in the
# preceding displacement (notably 00055893 is the previous stack offset).
READS = {
    0: '32e7060:488b15d15e0109', # check BOTH seed owners before first dereference
    2: '354a8cd:488b057411e208 354a94c:488b0df510e208 643e35d:488b0de4d6f205 6445ec9:488b05785bf205 6445f48:488b0df95af205 6446180:488b05c158f205',
    3: '131ad62:488b05af83be0a 13533f4:488b351dfdba0a 1353897:488b357af8ba0a 1353fb3:488b355ef1ba0a 13540fd:488b3d14f0ba0a 5c74b5f:488b0db2e52806 5c74b8b:488b1586e52806 55894:488b3585d8ea0b 93460c:488b150deb5c0b 9346cf:48833d49ea5c0b00 9346f3:488b1526ea5c0b',
    5: '91fffc:488b150daa4a0b 920067:488b15a2a94a0b 91fc0c:488b0505ae4a0b 91fc6f:488b15a2ad4a0b',
    6: '92023f:488b35daa74a0b 91f8e7:488b053ab14a0b 91f951:488b0dd0b04a0b 91fb4a:488b05d7ae4a0b 91fbc4:488b0d5dae4a0b 9200be:488b0563a94a0b',
    4: '131ad80:488b05b983be0a 1353420:488b3519fdba0a 13538c3:488b3576f8ba0a 1353fcb:488b356ef1ba0a 1354111:488b3d28f0ba0a 5c74bd8:48833d60e5280600 5c74c0b:488b0d2ee52806 5c74c77:488b0dc2e42806 558b9:488b3588d8ea0b 93464c:488b15f5ea5c0b 934728:48833d18ea5c0b00 934754:488b15ede95c0b',
}
VIEW_STORES = 'c5f8118560ffffffc78570ffffffff0f000048c78574ffffff00000000'
ANCHORS = {
    0x699D071:'bf02000000e88506aaffe8f0be1fff', 0x643D878:'e823000000e8be8855fc44882d9f6ea405',
    0x643D7C7:'4883c4104c8b150e2a10084889055ff7eb05',0x643D842:'4c8915f7f6eb05415453',
    0x643D851:'4883c410bf6e722c92488905e7f6eb05',0x5588F:'488b442440',
    0x643DA2F:'4883c4104889c34885c0746a',0x643DA3B:'c5f810051d326703488b15fedff205'+VIEW_STORES,
    0x643DA67:'0fb643134883f837771448b90000100000018000480fa3c10f822206000083f8760f8419060000488b7b08488db560ffffff',
    0x9AB0C60:'02000000000000000f00000000000000',0x643DA9E:'488905a3dff20548891d94dff205488d1db5dff205ba0008000031f64889dfe86e9db202',
    0x135DB69:'4885ff0f84c6040000',0x135E038:'cd41',
    0x2996248:'4883ec08bf28002800be00001000ba04000000b92a00000041b88800000041b9ff000000ff359e474309e89959ed0048',
    0x29962B0:'4883ec08bf08000000be04000000ba0100000031c941b8900000004531c9ff354c47430941576a27e8f3f5c3ff',
    0x2996282:'488d5dcc49bc00000000ffffffff4889c7488b157e4743094889de4c892344897b08e897789cfe',
    0x29962E8:'488d75cc4889c74c892344897b08488b152b474309e83e789cfe',
    0x2996309:'c6053047430901',
    0x2996140:'554889e5415741564154534883ec204c8b35523e',
}

def install_row181_terrain_ped(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    base=scene_code_rva+len(scene_code); pending=[]; fragment=bytearray()
    iats={'op':export_iat_rva(EXPORTS[0])}
    def check(s,h):
        if read_bytes(_pe(s),len(bytes.fromhex(h)))!=bytes.fromhex(h):
            raise ValueError(f'row181 terrain/ped unexpected bytes at ELF {s:08x}')
    def invoke(t,idx,op):
        t.emit('4c8b8424000200004889e9') # R8=original spill, RCX=frame pointer
        t.emit(b'\xbe'+struct.pack('<I',idx)+b'\xba'+struct.pack('<I',op));t.image();t.call('op')
    guards=[(int(a,16),h,i,2) for i,sites in READS.items() for a,h in (s.split(':') for s in sites.split())]
    for s,h in ANCHORS.items():check(s,h)
    for site,h,idx,op in (*CALLS,*RETIRE,*guards):
        check(site,h); at=base+len(fragment);t=_Thunk(at,_pe(site),h,iats)
        invoke(t,idx,op)
        if op<2:
            t.emit('85c0');t.rel('0f84','stock');t.emit('83f803');t.rel('0f84','null');t.emit('83f801');t.rel('0f85','reject')
            if site==0x643DA2A:
                # Native R32_UINT selects the ordinary color arm; no fake guest
                # shell to satisfy +13/+8. Replay CPU descriptor stores exactly.
                t.restore();t.emit('4883c41031db');t.rel('c5f81005',_pe(0x9AB0C60));t.rel('488b15',_pe(0xC36BA48));t.emit(VIEW_STORES);t.emit('31ff');t.resume(0x643DA92)
            t.at('null');t.restore();t.emit('b800000000');t.resume()
            t.at('stock');t.restore();stock=_Stock(at+len(t.code));stock.stock_call(site,t.original);t.emit(stock.code)
        else:
            if op==2:
                t.emit('85c0');t.rel('0f85','reject')
                if idx==0:invoke(t,1,2);t.emit('85c0');t.rel('0f85','reject')
            else:t.emit('83f801');t.rel('0f87','reject')
            t.restore();t.replay(3,len(t.original))
        fragment.extend(t.finish());pending.append((_pe(site),h,at,b'\xe9'))
    for p in pending:app_retarget(*p)
    scene_code.extend(fragment)
