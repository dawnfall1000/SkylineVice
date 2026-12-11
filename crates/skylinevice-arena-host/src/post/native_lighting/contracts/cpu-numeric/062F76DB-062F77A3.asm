062F76DB 83c108                         add ecx, 8
062F76DE 4c39ce                         cmp rsi, r9
062F76E1 7583                           jne 0x62f7666
062F76E3 488dbc1340320000               lea rdi, [rbx + rdx + 0x3240]
062F76EB 418bb780000000                 mov esi, dword ptr [r15 + 0x80]
062F76F2 4189ca                         mov r10d, ecx
062F76F5 448b4704                       mov r8d, dword ptr [rdi + 4]
062F76F9 4189f1                         mov r9d, esi
062F76FC 4181e100002000                 and r9d, 0x200000
062F7703 4489c2                         mov edx, r8d
062F7706 f7d2                           not edx
062F7708 4109d1                         or r9d, edx
062F770B 486315daf83b08                 movsxd rdx, dword ptr [rip + 0x83bf8da]
062F7712 41b901000000                   mov r9d, 1
062F7718 0f954330                       setne byte ptr [rbx + 0x30]
062F771C 41c1ea05                       shr r10d, 5
062F7720 c44271f7e1                     shlx r12d, r9d, ecx
062F7725 4c8d1c52                       lea r11, [rdx + rdx*2]
062F7729 488d153000b805                 lea rdx, [rip + 0x5b80030]
062F7730 4d89de                         mov r14, r11
062F7733 49c1e604                       shl r14, 4
062F7737 4c01f2                         add rdx, r14
062F773A 428b1492                       mov edx, dword ptr [rdx + r10*4]
062F773E 0fa3ca                         bt edx, ecx
062F7741 0f8258030000                   jb 0x62f7a9f
062F7747 488d15b2ffb705                 lea rdx, [rip + 0x5b7ffb2]
062F774E 4c01f2                         add rdx, r14
062F7751 46852492                       test dword ptr [rdx + r10*4], r12d
062F7755 0f944350                       sete byte ptr [rbx + 0x50]
062F7759 803da000b80501                 cmp byte ptr [rip + 0x5b800a0], 1
062F7760 41b9ffffffff                   mov r9d, 0xffffffff
062F7766 4c896b70                       mov qword ptr [rbx + 0x70], r13
062F776A 7531                           jne 0x62f779d
062F776C 488d158dffb705                 lea rdx, [rip + 0x5b7ff8d]
062F7773 4901d6                         add r14, rdx
062F7776 47852496                       test dword ptr [r14 + r10*4], r12d
062F777A 7421                           je 0x62f779d
062F777C 49c1e308                       shl r11, 8
062F7780 488d1579f9b705                 lea rdx, [rip + 0x5b7f979]
062F7787 41b601                         mov r14b, 1
062F778A 4c8d2d5f830f05                 lea r13, [rip + 0x50f835f]
062F7791 4901d3                         add r11, rdx
062F7794 450fbf0c4b                     movsx r9d, word ptr [r11 + rcx*2]
062F7799 b101                           mov cl, 1
062F779B eb0d                           jmp 0x62f77aa
062F779D 448a7330                       mov r14b, byte ptr [rbx + 0x30]
062F77A1 31c9                           xor ecx, ecx
