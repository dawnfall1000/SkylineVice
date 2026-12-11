"""Generate a native numeric-only reference, never invoke original C90510.
Original arithmetic/CFG retained; resource extraction removed at source, N1
mixed stores emitted as scalar words. No guest addresses or TLS in result.
"""
from pathlib import Path
import json,re,struct
from capstone import Cs,CS_ARCH_X86,CS_MODE_64
from elftools.elf.elffile import ELFFile
R=Path(__file__).parent
with Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf').open('rb') as f:
 e=ELFFile(f);segs=list(e.iter_segments())
 def rd(a,n):
  for s in segs:
   if s['p_type']=='PT_LOAD' and s['p_vaddr']<=a and a+n<=s['p_vaddr']+s['p_filesz']:
    f.seek(s['p_offset']+a-s['p_vaddr']);return f.read(n)
  raise ValueError(hex(a))
 cs=Cs(CS_ARCH_X86,CS_MODE_64);cs.detail=True
 ins=list(cs.disasm(rd(0xC90510,0xC933B6-0xC90510),0xC90510));by={i.address:i for i in ins}
 # Explicit original-site edits. Each is documented in edits.tsv.
 edits={
  0xC9051D:['sub rsp, 0x1b8','mov qword ptr [rbp - 0x1d0], rcx','vmovups xmm0, xmmword ptr [rcx]'],
  0xC913F8:['vmovshdup xmm3, xmm1','vmovaps xmmword ptr [rbp - 0xb0], xmm11','jmp L_00C914DE'],
  # SSE4a INSERTQ low16->bits16..31; downstream reads only low64.
  0xC90E92:['push rax','vmovd eax, xmm2','vpinsrw xmm6, xmm6, eax, 1','pop rax'],
  0xC9105D:[],0xC91062:[],0xC910D7:[],
  0xC912C1:[],0xC912C6:[],0xC91314:[],0xC9158B:[],
  0xC91135:['shr ecx, 24','mov dword ptr [rbx + 0x30], ecx'],
  # Alternate out+30 store: preserve CF from BT at C928E1 through JB C92907.
  0xC928E5:['rorx ecx, ecx, 24','mov dword ptr [rdi + 0x30], ecx'],
  0xC9131E:['shr edi, 24','mov dword ptr [rbx + 0x4c], edi'],
  0xC915C4:['shr ecx, 24','mov dword ptr [rbx + 0x60], ecx'],
 }
 # All callback markers are zero in non-relocated RELRO, no publisher/address
 # escape found in original. No callback target is installed in this build.
 for n,i in enumerate(ins):
  if i.mnemonic=='cmp' and any(o.type==3 and i.reg_name(o.mem.base)=='rip' and i.address+i.size+o.mem.disp==0xA3E9C98 for o in i.operands):
   j=ins[n+1]
   # C906AD has a mov between compare and conditional branch.
   while not j.mnemonic.startswith('j'):
    j=ins[ins.index(j)+1]
   target=j.operands[0].imm if j.mnemonic=='je' else j.address+j.size
   edits[i.address]=[];edits[j.address]=[f'jmp L_{target:08X}']
 # Ordinary CPU TLS flag reads become explicit per-call input, not a fake TLS.
 for i in ins:
  if 'fs:' in i.op_str:edits[i.address]=[]
  if i.mnemonic=='add' and i.op_str=='rsp, 0x198':edits[i.address]=['add rsp, 0x1b8']
 # Root loads only feed the five scalar CPU auxiliary-state reads below.
 root_reads={0xC9073C:(26,'byte'),0xC91C4C:(26,'byte'),0xC91C59:(27,'byte'),0xC91C6A:(32,'dword'),0xC92021:(28,'byte')}
 globals={0xA90E4B0:20,0xA912620:36,0xB3F073C:21,0xB3F073D:22,0xB4237F0:23,0xC167119:24,0xC16711A:25,0xBE4CC40:80,0xD8269A0:96}
 leas={0xC15F300:48-0x740,0xD6FF4F0:64-0x740}
 bank_fields={0xD799580:-0x3d0,0xD799948:16,0xD79994C:20,0xD7999C0:24,0xD7999C4:28,0xD7999BC:32,0xD7999B4:36,0xD7999A0:40,0xD7999A4:44,0xD7999A8:48}
 for a,o in bank_fields.items():leas[a]=112+o;leas[a+0x16c0]=176+o
 def scratch(i):
  used=set(i.reg_name(x) for x in sum((list(z) for z in i.regs_access()),[]))
  for reg in ['r10','r9','r8','rcx','rdx','rsi','rdi','rax','r11']:
   alias={'r10':['r10','r10d','r10w','r10b'],'r9':['r9','r9d','r9w','r9b'],'r8':['r8','r8d','r8w','r8b'],'rcx':['rcx','ecx','cx','cl','ch'],'rdx':['rdx','edx','dx','dl','dh'],'rsi':['rsi','esi','si','sil'],'rdi':['rdi','edi','di','dil'],'rax':['rax','eax','ax','al','ah'],'r11':['r11','r11d','r11w','r11b']}[reg]
   if not used.intersection(alias):return reg
  raise ValueError(i.op_str)
 constants={};translations={};edges={}
 for idx,i in enumerate(ins):
  a=i.address;nexta=i.address+i.size
  if a in edits:
   lines=edits[a]
  else:
   text=f'{i.mnemonic} {i.op_str}'.strip()
   if i.mnemonic.startswith('j'):
    text=f'{i.mnemonic} L_{i.operands[0].imm:08X}'
   if a in root_reads:
    off,w=root_reads[a];rg=scratch(i)
    text=re.sub(r'\[[^]]+\]',f'[{rg} + {off}]',text)
    lines=[f'push {rg}',f'mov {rg}, qword ptr [rbp - 0x1d0]',text,f'pop {rg}']
   elif '[rax - 0xf0]' in text:
    rg=scratch(i);text=text.replace('[rax - 0xf0]',f'[{rg} + 16]')
    lines=[f'push {rg}',f'mov {rg}, qword ptr [rbp - 0x1d0]',text,f'pop {rg}']
   else:
    lines=[text]
    for o in i.operands:
     if o.type==3 and i.reg_name(o.mem.base)=='rip':
      target=i.address+i.size+o.mem.disp
      if target==0xCC360C0:
       lines=[];break
      if 0x9000000<=target<0xA000000:
       size=1024 if target==0x9E5C470 else max(o.size,4)
       constants[target]=rd(target,size)
       lines=[re.sub(r'\[rip[^]]*\]',f'[rip + K_{target:08X}]',text)];break
      rg=scratch(i)
      if target in leas:
       text=re.sub(r'\[rip[^]]*\]',f'[{rg} + {leas[target]}]',text)
      elif target in globals:
       text=re.sub(r'\[rip[^]]*\]',f'[{rg} + {globals[target]}]',text)
      else:
       # Unreachable console extraction/debug blocks are dropped by CFG below.
       lines=['UNRESOLVED '+hex(target)];break
      lines=[f'push {rg}',f'mov {rg}, qword ptr [rbp - 0x1d0]',text,f'pop {rg}']

  translations[a]=lines
  if lines and lines[-1].startswith('jmp L_'):edges[a]=[int(lines[-1].split('_')[1],16)]
  elif i.mnemonic=='ret':edges[a]=[]
  elif i.mnemonic.startswith('j') and a not in edits:edges[a]=[i.operands[0].imm,nexta]
  else:edges[a]=[nexta] if nexta in by else []
 live=set();todo=[0xC90510]
 while todo:
  a=todo.pop()
  if a in live:continue
  live.add(a);todo+=edges[a]
 out=['# Native numeric-only N1 reference. Generated by make_recipe.py.','# SysV64: RDI=512-byte out, RSI=976-byte light, RDX=NumericArgs, RCX=NumericEnvironment.','.intel_syntax noprefix','.text','.globl sv_c90510_numeric_recipe','sv_c90510_numeric_recipe:']
 audit=[]
 for i in ins:
  if i.address not in live:continue
  lines=translations[i.address]
  assert all(not x.startswith(('UNRESOLVED','call ')) and 'fs:' not in x for x in lines),(hex(i.address),lines)
  out += [f'L_{i.address:08X}: # {i.mnemonic} {i.op_str}']+['  '+s for s in lines]
  if i.address in edits:audit.append([f'{i.address:08X}',i.bytes.hex(),f'{i.mnemonic} {i.op_str}',' ; '.join(lines) or 'removed'])
 out+=['.section .rdata,"dr"','.p2align 5']
 # Include only constants referenced by live generated lines.
 for a,b in sorted(constants.items()):
  if not any(f'K_{a:08X}' in s for s in out):continue
  out += [f'K_{a:08X}:','.byte '+','.join(str(x) for x in b)]
 (R/'numeric_recipe.S').write_text('\n'.join(s.rstrip() for s in out)+'\n')
 (R/'edits.tsv').write_text('va\toriginal_bytes\toriginal\treplacement\n'+'\n'.join('\t'.join(x) for x in audit)+'\n')
 (R/'recipe-coverage.json').write_text(json.dumps({'original_instructions':len(ins),'retained_cfg_sites':len(live),'dropped_sites':len(ins)-len(live),'source_edits':len(audit),'arithmetic_instruction_reordering':False,'original_calls_retained':False,'console_descriptor_inputs':False,'guest_TLS_retained':False},indent=2)+'\n')
 print('native numeric recipe sites',len(live),'of',len(ins),'edits',len(audit))
