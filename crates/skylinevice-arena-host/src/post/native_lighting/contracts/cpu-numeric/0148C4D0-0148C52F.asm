0148C4D0 55                             push rbp
0148C4D1 4889e5                         mov rbp, rsp
0148C4D4 4157                           push r15
0148C4D6 4156                           push r14
0148C4D8 53                             push rbx
0148C4D9 50                             push rax
0148C4DA 4889fb                         mov rbx, rdi
0148C4DD bf20000000                     mov edi, 0x20
0148C4E2 e819f2bdfe                     call 0x6b700
0148C4E7 4989c6                         mov r14, rax
0148C4EA 488d0defc8f008                 lea rcx, [rip + 0x8f0c8ef]
0148C4F1 4531ff                         xor r15d, r15d
0148C4F4 49890e                         mov qword ptr [r14], rcx
0148C4F7 4d897e08                       mov qword ptr [r14 + 8], r15
0148C4FB 6641c74610c402                 mov word ptr [r14 + 0x10], 0x2c4
0148C502 6641c74616ffff                 mov word ptr [r14 + 0x16], 0xffff
0148C509 41c74612ffffffff               mov dword ptr [r14 + 0x12], 0xffffffff
0148C511 e8da3ac9fe                     call 0x11fff0
0148C516 49894618                       mov qword ptr [r14 + 0x18], rax
0148C51A 488918                         mov qword ptr [rax], rbx
0148C51D 4c897808                       mov qword ptr [rax + 8], r15
0148C521 4c89f0                         mov rax, r14
0148C524 4883c408                       add rsp, 8
0148C528 5b                             pop rbx
0148C529 415e                           pop r14
0148C52B 415f                           pop r15
0148C52D 5d                             pop rbp
0148C52E c3                             ret
