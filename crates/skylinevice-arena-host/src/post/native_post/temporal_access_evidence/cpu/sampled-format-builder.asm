08516CB0: 55 push rbp
08516CB1: 4889e5 mov rbp, rsp
08516CB4: 4157 push r15
08516CB6: 4156 push r14
08516CB8: 4155 push r13
08516CBA: 4154 push r12
08516CBC: 53 push rbx
08516CBD: 4881ec98000000 sub rsp, 0x98
08516CC4: 4c8b25dd32ed01 mov r12, qword ptr [rip + 0x1ed32dd]
08516CCB: 4889bd48ffffff mov qword ptr [rbp - 0xb8], rdi
08516CD2: 4989f6 mov r14, rsi
08516CD5: 4883c638 add rsi, 0x38
08516CD9: 498b0424 mov rax, qword ptr [r12]
08516CDD: 488945d0 mov qword ptr [rbp - 0x30], rax
08516CE1: 410fb74e0e movzx ecx, word ptr [r14 + 0xe]
08516CE6: 4d8b6e18 mov r13, qword ptr [r14 + 0x18]
08516CEA: 8a5a18 mov bl, byte ptr [rdx + 0x18]
08516CED: 84db test bl, bl
08516CEF: 7479 je 0x8516d6a
08516CF1: 80fb02 cmp bl, 2
08516CF4: 0f87a2010000 ja 0x8516e9c
08516CFA: 4c8dbd70ffffff lea r15, [rbp - 0x90]
08516D01: 4c8da560ffffff lea r12, [rbp - 0xa0]
08516D08: 488d8568ffffff lea rax, [rbp - 0x98]
08516D0F: 89ca mov edx, ecx
08516D11: 4c8d8d58ffffff lea r9, [rbp - 0xa8]
08516D18: 4c89ff mov rdi, r15
08516D1B: 4889c1 mov rcx, rax
08516D1E: 4d89e0 mov r8, r12
08516D21: e84af9d3f7 call 0x256670
08516D26: 498b0424 mov rax, qword ptr [r12]
08516D2A: 4d892f mov qword ptr [r15], r13
08516D2D: 4d896f08 mov qword ptr [r15 + 8], r13
08516D31: 4885c0 test rax, rax
08516D34: 7412 je 0x8516d48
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
08516D7B: 751d jne 0x8516d9a
08516D7D: 488b9d48ffffff mov rbx, qword ptr [rbp - 0xb8]
08516D84: 458b07 mov r8d, dword ptr [r15]
08516D87: 0fb6d0 movzx edx, al
08516D8A: 4889df mov rdi, rbx
08516D8D: e8de29d0f7 call 0x219770
08516D92: 4c892b mov qword ptr [rbx], r13
08516D95: e9dd000000 jmp 0x8516e77
08516D9A: 488d9d50ffffff lea rbx, [rbp - 0xb0]
08516DA1: 4c8da570ffffff lea r12, [rbp - 0x90]
08516DA8: 4c8d9558ffffff lea r10, [rbp - 0xa8]
08516DAF: 0fb6d0 movzx edx, al
08516DB2: 4c8d8568ffffff lea r8, [rbp - 0x98]
08516DB9: 4c8d8d60ffffff lea r9, [rbp - 0xa0]
08516DC0: 4c89e7 mov rdi, r12
08516DC3: 53 push rbx
08516DC4: 4152 push r10
08516DC6: e885fbd3f7 call 0x256950
08516DCB: 4883c410 add rsp, 0x10
08516DCF: 48833b00 cmp qword ptr [rbx], 0
08516DD3: 4d892c24 mov qword ptr [r12], r13
08516DD7: 7407 je 0x8516de0
08516DD9: 41f6464502 test byte ptr [r14 + 0x45], 2
08516DDE: 754f jne 0x8516e2f
08516DE0: 48c745c000000000 mov qword ptr [rbp - 0x40], 0
08516DE8: eb5e jmp 0x8516e48
08516DEA: 4c03ad68ffffff add r13, qword ptr [rbp - 0x98]
08516DF1: 4901c5 add r13, rax
08516DF4: 4c896d90 mov qword ptr [rbp - 0x70], r13
08516DF8: 31d2 xor edx, edx
08516DFA: 80fb01 cmp bl, 1
08516DFD: 488b9d48ffffff mov rbx, qword ptr [rbp - 0xb8]
08516E04: 4c8b259d31ed01 mov r12, qword ptr [rip + 0x1ed319d]
08516E0B: 488db570ffffff lea rsi, [rbp - 0x90]
08516E12: 0f95c2 setne dl
08516E15: 31c9 xor ecx, ecx
08516E17: 4889df mov rdi, rbx
08516E1A: e861eda000 call 0x8f25b80
08516E1F: 41807e3e02 cmp byte ptr [r14 + 0x3e], 2
08516E24: 7576 jne 0x8516e9c
08516E26: c743100b000000 mov dword ptr [rbx + 0x10], 0xb
08516E2D: eb6d jmp 0x8516e9c
08516E2F: 4c03ad68ffffff add r13, qword ptr [rbp - 0x98]
08516E36: 4c03ad60ffffff add r13, qword ptr [rbp - 0xa0]
08516E3D: 4c03ad58ffffff add r13, qword ptr [rbp - 0xa8]
08516E44: 4c896d88 mov qword ptr [rbp - 0x78], r13
08516E48: 488b9d48ffffff mov rbx, qword ptr [rbp - 0xb8]
08516E4F: 488db570ffffff lea rsi, [rbp - 0x90]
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
08516E9C: 498b0424 mov rax, qword ptr [r12]
08516EA0: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
08516EA4: 7512 jne 0x8516eb8
08516EA6: 4881c498000000 add rsp, 0x98
08516EAD: 5b pop rbx
08516EAE: 415c pop r12
08516EB0: 415d pop r13
08516EB2: 415e pop r14
08516EB4: 415f pop r15
08516EB6: 5d pop rbp
08516EB7: c3 ret
08516EB8: e8431ba500 call 0x8f68a00
08516EBD: 0f0b ud2
