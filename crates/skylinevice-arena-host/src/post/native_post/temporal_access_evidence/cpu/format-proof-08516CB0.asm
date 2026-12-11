08516D36: 488b8d68ffffff mov rcx, qword ptr [rbp - 0x98]
08516D3D: 4c01e9 add rcx, r13
08516D40: 48894d80 mov qword ptr [rbp - 0x80], rcx
08516D44: 48894d88 mov qword ptr [rbp - 0x78], rcx
08516D48: 4883bd58ffffff00 cmp qword ptr [rbp - 0xa8], 0
08516D50: 740b je 0x8516d5d
08516D52: 41f6464502 test byte ptr [r14 + 0x45], 2
08516D57: 0f858d000000 jne 0x8516dea
08516D5D: 48c745b800000000 mov qword ptr [rbp - 0x48], 0
08516D65: e98e000000 jmp 0x8516df8
08516D6A: 8a421a mov al, byte ptr [rdx + 0x1a]
08516D6D: 4989d7 mov r15, rdx
08516D70: 84c0 test al, al
08516D72: 7504 jne 0x8516d78
08516D74: 418a463f mov al, byte ptr [r14 + 0x3f]
08516D78: f6c120 test cl, 0x20
08516E56: 31d2 xor edx, edx
08516E58: 31c9 xor ecx, ecx
08516E5A: 4889df mov rdi, rbx
08516E5D: e8be38bcfb call 0x40da720
08516E62: 41807e3e02 cmp byte ptr [r14 + 0x3e], 2
08516E67: 4c8b253a31ed01 mov r12, qword ptr [rip + 0x1ed313a]
08516E6E: 7507 jne 0x8516e77
08516E70: c743100b000000 mov dword ptr [rbx + 0x10], 0xb
08516E77: 41807f1b01 cmp byte ptr [r15 + 0x1b], 1
08516E7C: 751e jne 0x8516e9c
08516E7E: 418a464b mov al, byte ptr [r14 + 0x4b]
08516E82: 84c0 test al, al
08516E84: 7416 je 0x8516e9c
08516E86: 418b37 mov esi, dword ptr [r15]
08516E89: 0fb6f8 movzx edi, al
08516E8C: e8ffc0e2f8 call 0x1342f90
08516E91: 488b8d48ffffff mov rcx, qword ptr [rbp - 0xb8]
08516E98: 48894128 mov qword ptr [rcx + 0x28], rax
