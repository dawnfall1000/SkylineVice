# ELF SHA256 8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a
0384288F: 48630d26126c08                   movsxd rcx, dword ptr [rip + 0x86c1226]
03842896: ba01000000                       mov edx, 1
0384289B: 488d05860e6c08                   lea rax, [rip + 0x86c0e86]
038428A2: 4829ca                           sub rdx, rcx
038428A5: 488b54d038                       mov rdx, qword ptr [rax + rdx*8 + 0x38]
038428AA: 4885d2                           test rdx, rdx
038428AD: 743d                             je 0x38428ec
038428AF: 0fb74212                         movzx eax, word ptr [rdx + 0x12]
038428B3: ffc8                             dec eax
038428B5: 663b059493f70a                   cmp ax, word ptr [rip + 0xaf79394]
038428BC: 732e                             jae 0x38428ec
038428BE: 64488b042500000000               mov rax, qword ptr fs:[0]
038428C7: 48b9ffffffffffff0000             movabs rcx, 0xffffffffffff
038428D1: 41b883000000                     mov r8d, 0x83
038428D7: 31f6                             xor esi, esi
038428D9: 488bb8d8ffffff                   mov rdi, qword ptr [rax - 0x28]
038428E0: c6872421010001                   mov byte ptr [rdi + 0x12124], 1
038428E7: e8a4cf9ffc                       call 0x23f890
038428EC: 8a8c24cc0d0000                   mov cl, byte ptr [rsp + 0xdcc]
038428F3: 488b353ef8b807                   mov rsi, qword ptr [rip + 0x7b8f83e]
038428FA: c5f857c0                         vxorps xmm0, xmm0, xmm0
038428FE: c5fc118424c0090000               vmovups ymmword ptr [rsp + 0x9c0], ymm0
03842907: c5fc118424d8090000               vmovups ymmword ptr [rsp + 0x9d8], ymm0
03842910: 880d2af8b807                     mov byte ptr [rip + 0x7b8f82a], cl
03842916: 488b06                           mov rax, qword ptr [rsi]
03842919: 84c9                             test cl, cl
0384291B: 742e                             je 0x384294b
0384291D: 4889f7                           mov rdi, rsi
03842920: ff9080000000                     call qword ptr [rax + 0x80]
03842926: 488b050bf8b807                   mov rax, qword ptr [rip + 0x7b8f80b]
0384292D: c5fc104058                       vmovups ymm0, ymmword ptr [rax + 0x58]
03842932: c5fc104870                       vmovups ymm1, ymmword ptr [rax + 0x70]
03842937: c5fc118424c0090000               vmovups ymmword ptr [rsp + 0x9c0], ymm0
03842940: c5fc118c24d8090000               vmovups ymmword ptr [rsp + 0x9d8], ymm1
03842949: eb13                             jmp 0x384295e
0384294B: 488dbc24c0090000                 lea rdi, [rsp + 0x9c0]
03842953: 488d9424900d0000                 lea rdx, [rsp + 0xd90]
0384295B: ff5068                           call qword ptr [rax + 0x68]
