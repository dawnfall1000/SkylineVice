# ELF SHA256 8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a
02993ECD: 488d8d52faffff                   lea rcx, [rbp - 0x5ae]
02993ED4: 4c8d8580fbffff                   lea r8, [rbp - 0x480]
02993EDB: c5f857c0                         vxorps xmm0, xmm0, xmm0
02993EDF: 31ff                             xor edi, edi
02993EE1: 31f6                             xor esi, esi
02993EE3: 4531c9                           xor r9d, r9d
02993EE6: c6410729                         mov byte ptr [rcx + 7], 0x29
02993EEA: 488b9350030000                   mov rdx, qword ptr [rbx + 0x350]
02993EF1: c4c1781100                       vmovups xmmword ptr [r8], xmm0
02993EF6: 6a00                             push 0
02993EF8: 6888010000                       push 0x188
02993EFD: e83e2623ff                       call 0x1bc6540
02993F02: 4883c410                         add rsp, 0x10
02993F06: 4989c7                           mov r15, rax
02993F09: 4885c0                           test rax, rax
02993F0C: 7416                             je 0x2993f24
02993F0E: 488bb358030000                   mov rsi, qword ptr [rbx + 0x358]
02993F15: 4c89ff                           mov rdi, r15
02993F18: e8e35723ff                       call 0x1bc9700
02993F1D: 48898358030000                   mov qword ptr [rbx + 0x358], rax
02993F24: 4c89bb50030000                   mov qword ptr [rbx + 0x350], r15
02993F2B: e952f8ffff                       jmp 0x2993782
02993F30: 488b9360030000                   mov rdx, qword ptr [rbx + 0x360]
02993F37: 4c8d8580fbffff                   lea r8, [rbp - 0x480]
02993F3E: c5f857c0                         vxorps xmm0, xmm0, xmm0
02993F42: 488d8d52faffff                   lea rcx, [rbp - 0x5ae]
02993F49: 31ff                             xor edi, edi
02993F4B: 31f6                             xor esi, esi
02993F4D: 4531c9                           xor r9d, r9d
02993F50: c4c1781100                       vmovups xmmword ptr [r8], xmm0
02993F55: 6a00                             push 0
02993F57: 6888010000                       push 0x188
02993F5C: e8df2523ff                       call 0x1bc6540
02993F61: 4883c410                         add rsp, 0x10
02993F65: 4989c7                           mov r15, rax
02993F68: 4885c0                           test rax, rax
02993F6B: 7416                             je 0x2993f83
02993F6D: 488bb368030000                   mov rsi, qword ptr [rbx + 0x368]
02993F74: 4c89ff                           mov rdi, r15
02993F77: e8845723ff                       call 0x1bc9700
02993F7C: 48898368030000                   mov qword ptr [rbx + 0x368], rax
02993F83: 4c89bb60030000                   mov qword ptr [rbx + 0x360], r15
02993F8A: e9f7f8ffff                       jmp 0x2993886
