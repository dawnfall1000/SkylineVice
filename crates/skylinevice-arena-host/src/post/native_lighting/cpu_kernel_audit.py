"""Audit/regenerate the native kernel's limited production ABI adaptations.
Does not execute the kernel, original helpers or tests. Source recipe is pinned
in contracts/cpu-numeric and remains the numerical authority.
"""
from pathlib import Path
import hashlib, json, re, sys
ROOT = Path(__file__).resolve().parent

def expected_kernel():
    s=(ROOT/'contracts/cpu-numeric/numeric_recipe.S').read_text()
    s=s.replace('.intel_syntax noprefix\n','').replace('sv_c90510_numeric_recipe','sv_lighting_numeric_n1')
    s=s.replace('.globl sv_lighting_numeric_n1\n','.globl sv_lighting_numeric_n1\n.seh_proc sv_lighting_numeric_n1\n')
    for r in ['rbp','r15','r14','r13','r12','rbx']:
        s=s.replace('  push '+r+'\n','  push '+r+'\n  .seh_pushreg '+r+'\n',1)
    s=s.replace('  sub rsp, 0x1b8\n','  sub rsp, 0x1b8\n  .seh_stackalloc 0x1b8\n  .seh_endprologue\n',1)
    for r in ['r10','rax']:
        s=s.replace('  push '+r+'\n','  mov qword ptr [rbp - 0x1d8], '+r+'\n')
        s=s.replace('  pop '+r+'\n','  mov '+r+', qword ptr [rbp - 0x1d8]\n')
    s=s.replace('.section .rdata,"dr"','.seh_endproc\n.section .rdata,"dr"')
    # Private labels cannot collide with another global_asm object in the host.
    s=s.replace('L_00','.Lsv_light_00').replace('K_09','.Lsv_light_K09')
    return '# Production N1 kernel; source and adaptations: numeric_kernel.md.\n'+s+'\n.text\n'

def main():
    expected=expected_kernel()
    if '--write' in sys.argv:
        (ROOT/'numeric_kernel.S').write_text(expected)
    actual=(ROOT/'numeric_kernel.S').read_text()
    assert actual==expected,'production kernel differs from documented ABI-only adaptation'
    source=(ROOT/'contracts/cpu-numeric/numeric_recipe.S').read_text()
    original_offsets=[int(n,16) for n in re.findall(r'\[rbp - 0x([0-9a-f]+)\]',source)]
    assert all(n<=0x1b0 or n==0x1d0 for n in original_offsets),'scratch alias to recipe stack'
    instructions=[x.strip() for x in actual.splitlines() if x.startswith('  ') and not x.strip().startswith('.')]
    assert not any(re.match(r'(call|syscall|int|ud2)\b',x) or 'fs:' in x or 'gs:' in x for x in instructions)
    stack_ops=[x for x in instructions if re.match(r'(push|pop)\b',x) or re.match(r'(add|sub|mov|lea) rsp\b',x)]
    assert stack_ops==['push rbp','push r15','push r14','push r13','push r12','push rbx','sub rsp, 0x1b8','add rsp, 0x1b8','pop rbx','pop r12','pop r13','pop r14','pop r15','pop rbp'],stack_ops
    assert source.split('.section .rdata,"dr"')[1].replace('K_09','.Lsv_light_K09')==actual.split('.section .rdata,"dr"')[1].removesuffix('\n.text\n')
    targets=re.findall(r'^  j\w+ (\S+)',actual,re.M)
    labels=set(re.findall(r'^(\S+):',actual,re.M))
    assert set(targets)<=labels
    print(json.dumps({'audit':'pass','kernel_sha256':hashlib.sha256(actual.encode()).hexdigest(),
        'source_labels':len(re.findall(r'^L_00',source,re.M)),
        'native_instruction_lines':len(instructions),'branches':len(targets),
        'native_SEH_stack_allocation':0x1b8,'scratch_rbp_offset':-0x1d8,
        'source_constant_bytes_equal':True,'tests_executed':False},indent=2))
if __name__=='__main__':main()
