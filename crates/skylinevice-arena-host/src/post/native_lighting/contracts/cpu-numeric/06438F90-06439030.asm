06438F90 4c63f2                         movsxd r14, edx
06438F93 4d39f0                         cmp r8, r14
06438F96 7d24                           jge 0x6438fbc
06438F98 4589c7                         mov r15d, r8d
06438F9B 4d89cd                         mov r13, r9
06438F9E 478b74a500                     mov r14d, dword ptr [r13 + r12*4]
06438FA3 41ffc7                         inc r15d
06438FA6 478974a5f0                     mov dword ptr [r13 + r12*4 - 0x10], r14d
06438FAB 4d8b7508                       mov r14, qword ptr [r13 + 8]
06438FAF 4d8975f8                       mov qword ptr [r13 - 8], r14
06438FB3 4983c510                       add r13, 0x10
06438FB7 4439fa                         cmp edx, r15d
06438FBA 7fe2                           jg 0x6438f9e
06438FBC 4d8d70ff                       lea r14, [r8 - 1]
06438FC0 4983c1f0                       add r9, -0x10
06438FC4 4d85c0                         test r8, r8
06438FC7 4d89f0                         mov r8, r14
06438FCA 0f8f0dffffff                   jg 0x6438edd
06438FD0 85f6                           test esi, esi
06438FD2 7e3b                           jle 0x643900f
06438FD4 89f0                           mov eax, esi
06438FD6 4a8d0ca500000000               lea rcx, [r12*4]
06438FDE 4a8d54a358                     lea rdx, [rbx + r12*4 + 0x58]
06438FE3 488d3d26e8a305                 lea rdi, [rip + 0x5a3e826]
06438FEA 31f6                           xor esi, esi
06438FEC 48c1e004                       shl rax, 4
06438FF0 448b0432                       mov r8d, dword ptr [rdx + rsi]
06438FF4 4c8d0c31                       lea r9, [rcx + rsi]
06438FF8 4689040f                       mov dword ptr [rdi + r9], r8d
06438FFC 4c8b4c3360                     mov r9, qword ptr [rbx + rsi + 0x60]
06439001 4c894c3e08                     mov qword ptr [rsi + rdi + 8], r9
06439006 4883c610                       add rsi, 0x10
0643900A 4839f0                         cmp rax, rsi
0643900D 75e1                           jne 0x6438ff0
0643900F 4c89e1                         mov rcx, r12
06439012 4c8d2d47e0a305                 lea r13, [rip + 0x5a3e047]
06439019 48c1e104                       shl rcx, 4
0643901D 428b7c2904                     mov edi, dword ptr [rcx + r13 + 4]
06439022 4189ff                         mov r15d, edi
06439025 41d1ef                         shr r15d, 1
06439028 44893dd5e7a305                 mov dword ptr [rip + 0x5a3e7d5], r15d
