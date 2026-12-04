import struct,re,subprocess,sys,glob
DP=__import__('os').environ.get('DUMP_PROG','dump_prog.exe')
def enc(w):
    if w>>23==0x17d: return 'SOP1',(w>>8)&0xff
    if w>>23==0x17e: return 'SOPC',(w>>16)&0x7f
    if w>>23==0x17f: return 'SOPP',(w>>16)&0x7f
    if w>>28==0xb: return 'SOPK',(w>>23)&0x1f
    if w>>30==2: return 'SOP2',(w>>23)&0x7f
    if w>>25==0x3e: return 'VOPC',(w>>17)&0xff
    if w>>25==0x3f: return 'VOP1',(w>>9)&0xff
    if w>>31==0: return 'VOP2',(w>>25)&0x3f
    t6=w>>26
    if t6==0x35: return 'VOP3',(w>>16)&0x3ff
    if t6==0x33: return 'VOP3P',(w>>16)&0x7f
    if t6==0x36: return 'DS',(w>>18)&0xff
    if t6==0x37: return 'FLAT',(w>>18)&0x7f
    if t6==0x38: return 'MUBUF',(w>>18)&0x7f
    if t6==0x3a: return 'MTBUF',(w>>16)&7
    if t6==0x3c: return 'MIMG',((w>>18)&0x7f)
    if t6==0x3d: return 'SMEM',(w>>18)&0xff
    if t6==0x3e: return 'EXP',0
    if t6==0x32: return 'VINTRP',(w>>16)&3
    return '?',0
for f in sys.argv[1:]:
    out=subprocess.run([DP,f],capture_output=True,text=True).stdout.strip().splitlines()
    last=out[-1].split(); pc=int(last[0],16)
    ws=[x for x in last[2:] if re.fullmatch('[0-9a-f]{8}',x)]
    nxt=pc+4*len(ws); b=open(f,'rb').read()
    if nxt+8>len(b): print(f,'END'); continue
    w=struct.unpack_from('<II',b,nxt)
    e,op=enc(w[0])
    print(f.split('/')[-1][:20], hex(nxt), '%08x %08x'%w, e, hex(op), '| last', last[1])
