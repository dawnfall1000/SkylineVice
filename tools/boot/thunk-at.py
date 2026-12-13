"""Name what sits around a crash pc inside our thunk section of the staged PE:\n  py -3.12 tools/boot/thunk-at.py 0x90ff62181   (run from the repo root)\nPrints nearby jumps back into the title (ELF VA) and imported host functions."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import sys

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("pc", type=lambda x: int(x, 16))
parser.add_argument("--plan", type=Path, help="exported .svkp for this boot")
parser.add_argument("--stage", type=Path, help="staged retail.exe")
args = parser.parse_args()
if args.plan:
    summary = args.plan.with_suffix(".json")
    if not summary.is_file():
        sys.exit(f"Missing plan summary {summary}, cannot identify the staged PE")
    expected = json.loads(summary.read_text(encoding="utf-8"))["attached_pe_sha256"]
    choices = [args.stage, Path("target") / (args.plan.stem + "-stage") / "retail.exe",
               Path("target/stage/retail.exe")]
    for path in dict.fromkeys(choices):
        if path and path.is_file():
            d = path.read_bytes()
            if hashlib.sha256(d).hexdigest() == expected:
                break
    else:
        sys.exit(f"No staged PE matched {expected} for {args.plan}, omitting thunk attribution")
    print(f"verified {path} against {summary}")
else:
    d = (args.stage or Path("target/stage/retail.exe")).read_bytes()
pe=struct.unpack_from('<I',d,0x3c)[0]; nsec=struct.unpack_from('<H',d,pe+6)[0]; opt=pe+24; optsz=struct.unpack_from('<H',d,pe+20)[0]
secs=[]
for i in range(nsec):
    o=opt+optsz+i*40; vs,va,rs,ro=struct.unpack_from('<IIII',d,o+8); secs.append((d[o:o+8].rstrip(b'\0'),va,vs,ro,rs))
def off(rva):
    for n,va,vs,ro,rs in secs:
        if va<=rva<va+max(vs,rs): return ro+rva-va
impdir=struct.unpack_from('<II',d,opt+112+8)[0]
names={}; io=off(impdir)
while True:
    ilt,_,_,nm,iat=struct.unpack_from('<IIIII',d,io)
    if not nm: break
    k=0; lo=off(ilt or iat)
    while True:
        v=struct.unpack_from('<Q',d,lo+8*k)[0]
        if not v: break
        if not v>>63:
            no=off(v&0x7fffffff); names[iat+8*k]=d[no+2:d.index(b'\0',no+2)].decode()
        k+=1
    io+=20
rva=args.pc-0x900000000+0x10000
o=off(rva)
if o is None:
    sys.exit("PC outside staged PE")
# The shared job dispatcher has several register restore paths. Its named
# refusal can be more than 1 KiB after the call. Verify the actual branch
# target and the straight-line restore before attributing the UD2.
if d[o:o+2] == b"\x0f\x0b":
    restore = b"".join(
        bytes((0xc5, 0xfe if n < 8 else 0x7e, 0x6f, 0x84 + 8*(n % 8), 0x24))
        + struct.pack("<I", 32*n) for n in range(16)
    ) + bytes.fromhex("0fae942408020000488ba42400020000415b415a415941585f5e5a59589d488da42480000000")
    for i in range(max(0, o-0x1000), o-15):
        if d[i:i+2] != b"\xff\x15" or d[i+6:i+11] != bytes.fromhex("83f8010f87"):
            continue
        slot = rva + i - o + 6 + struct.unpack_from("<i", d, i+2)[0]
        dest = i + 15 + struct.unpack_from("<i", d, i+11)[0]
        if names.get(slot) == "skylinevice_dispatch_render_job" and d[dest:o] == restore:
            print("skylinevice_dispatch_render_job returned a named stop (ELF 08BD23B0), check the failed job in stderr")
            sys.exit(0)
for i in range(max(0, o-0x400),min(o+0x40, len(d)-6)):
    if d[i:i+2]==b'\xff\x15':
        disp=struct.unpack_from('<i',d,i+2)[0]; tr=rva-(o-i)+6+disp
        if tr in names: print('call at rva %x (%+d) -> %s'%(rva-(o-i),i-o,names[tr]))
    if d[i]==0xe9:
        disp=struct.unpack_from('<i',d,i+1)[0]; tr=rva-(o-i)+5+disp
        if 0x10000<tr<0x9000000 and abs(i-o)<0x200: print('jmp at %+d -> ELF %08X'%(i-o,tr-0x10000))
