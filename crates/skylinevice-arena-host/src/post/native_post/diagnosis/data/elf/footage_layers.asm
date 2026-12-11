064939E0: 55 push rbp
064939E1: 4889e5 mov rbp, rsp
064939E4: 4157 push r15
064939E6: 4156 push r14
064939E8: 4154 push r12
064939EA: 53 push rbx
064939EB: 4883ec30 sub rsp, 0x30
064939EF: 4c8b3db265f503 mov r15, qword ptr [rip + 0x3f565b2]
064939F6: 4989ce mov r14, rcx
064939F9: 89f1 mov ecx, esi
064939FB: 4889fb mov rbx, rdi
064939FE: 488db220890000 lea rsi, [rdx + 0x8920]
06493A05: 31ff xor edi, edi
06493A07: 498b07 mov rax, qword ptr [r15]
06493A0A: 488945d8 mov qword ptr [rbp - 0x28], rax
06493A0E: 488d82007b0000 lea rax, [rdx + 0x7b00]
06493A15: 4881c210820000 add rdx, 0x8210
06493A1C: 83f901 cmp ecx, 1
06493A1F: 480f45c7 cmovne rax, rdi
06493A23: 480f45d7 cmovne rdx, rdi
06493A27: 480f44f7 cmove rsi, rdi
06493A2B: 48833d8d62f50300 cmp qword ptr [rip + 0x3f5628d], 0
06493A33: 0f8406010000 je 0x6493b3f
06493A39: 83f901 cmp ecx, 1
06493A3C: 0f8500020000 jne 0x6493c42
06493A42: 83b80007000000 cmp dword ptr [rax + 0x700], 0
06493A49: 0f8e9a000000 jle 0x6493ae9
06493A4F: 4c8d4dc0 lea r9, [rbp - 0x40]
06493A53: bf70120000 mov edi, 0x1270
06493A58: c5f857c0 vxorps xmm0, xmm0, xmm0
06493A5C: 48033d3d9ae805 add rdi, qword ptr [rip + 0x5e89a3d]
06493A63: 4989d4 mov r12, rdx
06493A66: 4889c6 mov rsi, rax
06493A69: ba01000000 mov edx, 1
06493A6E: 4d89f0 mov r8, r14
06493A71: c4c1781101 vmovups xmmword ptr [r9], xmm0
06493A76: 488b8b58980000 mov rcx, qword ptr [rbx + 0x9858]
06493A7D: 48c7042400000000 mov qword ptr [rsp], 0
06493A85: e8c6020000 call 0x6493d50
06493A8A: 48898378980000 mov qword ptr [rbx + 0x9878], rax
06493A91: e86ac5b6f9 call 0
06493A96: 488b8358980000 mov rax, qword ptr [rbx + 0x9858]
06493A9D: 488b5008 mov rdx, qword ptr [rax + 8]
06493AA1: 4885d2 test rdx, rdx
06493AA4: 7440 je 0x6493ae6
06493AA6: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
06493AAA: ffc9 dec ecx
06493AAC: 663b0d9d813208 cmp cx, word ptr [rip + 0x832819d]
06493AB3: 7331 jae 0x6493ae6
06493AB5: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
06493ABE: 8b7018 mov esi, dword ptr [rax + 0x18]
06493AC1: 41b883000000 mov r8d, 0x83
06493AC7: 488bb9d8ffffff mov rdi, qword ptr [rcx - 0x28]
06493ACE: 8b481c mov ecx, dword ptr [rax + 0x1c]
06493AD1: 48c1e120 shl rcx, 0x20
06493AD5: c6872421010001 mov byte ptr [rdi + 0x12124], 1
06493ADC: 4809f1 or rcx, rsi
06493ADF: 31f6 xor esi, esi
06493AE1: e8aabddaf9 call 0x23f890
06493AE6: 4c89e2 mov rdx, r12
06493AE9: 83ba0007000000 cmp dword ptr [rdx + 0x700], 0
06493AF0: 0f8e35020000 jle 0x6493d2b
06493AF6: 4c8d4dc0 lea r9, [rbp - 0x40]
06493AFA: bf70120000 mov edi, 0x1270
06493AFF: c5f857c0 vxorps xmm0, xmm0, xmm0
06493B03: 48033d9699e805 add rdi, qword ptr [rip + 0x5e89996]
06493B0A: 4889d6 mov rsi, rdx
06493B0D: ba01000000 mov edx, 1
06493B12: 4d89f0 mov r8, r14
06493B15: c4c1781101 vmovups xmmword ptr [r9], xmm0
06493B1A: 488b8b60980000 mov rcx, qword ptr [rbx + 0x9860]
06493B21: 48c7042400000000 mov qword ptr [rsp], 0
06493B29: e822020000 call 0x6493d50
06493B2E: 48898380980000 mov qword ptr [rbx + 0x9880], rax
06493B35: e8c6c4b6f9 call 0
06493B3A: e9f7000000 jmp 0x6493c36
06493B3F: 83f901 cmp ecx, 1
06493B42: 0f854a010000 jne 0x6493c92
06493B48: 83b80007000000 cmp dword ptr [rax + 0x700], 0
06493B4F: 0f8e95000000 jle 0x6493bea
06493B55: 4c8d4dc0 lea r9, [rbp - 0x40]
06493B59: bf70120000 mov edi, 0x1270
06493B5E: c5f857c0 vxorps xmm0, xmm0, xmm0
06493B62: 48033d3799e805 add rdi, qword ptr [rip + 0x5e89937]
06493B69: 4989d4 mov r12, rdx
06493B6C: 4889c6 mov rsi, rax
06493B6F: ba01000000 mov edx, 1
06493B74: 4d89f0 mov r8, r14
06493B77: c4c1781101 vmovups xmmword ptr [r9], xmm0
06493B7C: 488b8b58980000 mov rcx, qword ptr [rbx + 0x9858]
06493B83: 48c7042400000000 mov qword ptr [rsp], 0
06493B8B: e8c0010000 call 0x6493d50
06493B90: 48898378980000 mov qword ptr [rbx + 0x9878], rax
06493B97: 488b8358980000 mov rax, qword ptr [rbx + 0x9858]
06493B9E: 488b5008 mov rdx, qword ptr [rax + 8]
06493BA2: 4885d2 test rdx, rdx
06493BA5: 7440 je 0x6493be7
06493BA7: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
06493BAB: ffc9 dec ecx
06493BAD: 663b0d9c803208 cmp cx, word ptr [rip + 0x832809c]
06493BB4: 7331 jae 0x6493be7
06493BB6: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
06493BBF: 8b7018 mov esi, dword ptr [rax + 0x18]
06493BC2: 41b883000000 mov r8d, 0x83
06493BC8: 488bb9d8ffffff mov rdi, qword ptr [rcx - 0x28]
06493BCF: 8b481c mov ecx, dword ptr [rax + 0x1c]
06493BD2: 48c1e120 shl rcx, 0x20
06493BD6: c6872421010001 mov byte ptr [rdi + 0x12124], 1
06493BDD: 4809f1 or rcx, rsi
06493BE0: 31f6 xor esi, esi
06493BE2: e8a9bcdaf9 call 0x23f890
06493BE7: 4c89e2 mov rdx, r12
06493BEA: 83ba0007000000 cmp dword ptr [rdx + 0x700], 0
06493BF1: 0f8e34010000 jle 0x6493d2b
06493BF7: 4c8d4dc0 lea r9, [rbp - 0x40]
06493BFB: bf70120000 mov edi, 0x1270
06493C00: c5f857c0 vxorps xmm0, xmm0, xmm0
06493C04: 48033d9598e805 add rdi, qword ptr [rip + 0x5e89895]
06493C0B: 4889d6 mov rsi, rdx
06493C0E: ba01000000 mov edx, 1
06493C13: 4d89f0 mov r8, r14
06493C16: c4c1781101 vmovups xmmword ptr [r9], xmm0
06493C1B: 488b8b60980000 mov rcx, qword ptr [rbx + 0x9860]
06493C22: 48c7042400000000 mov qword ptr [rsp], 0
06493C2A: e821010000 call 0x6493d50
06493C2F: 48898380980000 mov qword ptr [rbx + 0x9880], rax
06493C36: 488b8360980000 mov rax, qword ptr [rbx + 0x9860]
06493C3D: e9a0000000 jmp 0x6493ce2
06493C42: 83be0007000000 cmp dword ptr [rsi + 0x700], 0
06493C49: 0f8edc000000 jle 0x6493d2b
06493C4F: 4c8d4dc0 lea r9, [rbp - 0x40]
06493C53: bf70120000 mov edi, 0x1270
06493C58: c5f857c0 vxorps xmm0, xmm0, xmm0
06493C5C: 48033d3d98e805 add rdi, qword ptr [rip + 0x5e8983d]
06493C63: ba01000000 mov edx, 1
06493C68: 4d89f0 mov r8, r14
06493C6B: c4c1781101 vmovups xmmword ptr [r9], xmm0
06493C70: 488b8b68980000 mov rcx, qword ptr [rbx + 0x9868]
06493C77: 48c7042400000000 mov qword ptr [rsp], 0
06493C7F: e8cc000000 call 0x6493d50
06493C84: 48898388980000 mov qword ptr [rbx + 0x9888], rax
06493C8B: e870c3b6f9 call 0
06493C90: eb49 jmp 0x6493cdb
06493C92: 83be0007000000 cmp dword ptr [rsi + 0x700], 0
06493C99: 0f8e8c000000 jle 0x6493d2b
06493C9F: 4c8d4dc0 lea r9, [rbp - 0x40]
06493CA3: bf70120000 mov edi, 0x1270
06493CA8: c5f857c0 vxorps xmm0, xmm0, xmm0
06493CAC: 48033ded97e805 add rdi, qword ptr [rip + 0x5e897ed]
06493CB3: ba01000000 mov edx, 1
06493CB8: 4d89f0 mov r8, r14
06493CBB: c4c1781101 vmovups xmmword ptr [r9], xmm0
06493CC0: 488b8b68980000 mov rcx, qword ptr [rbx + 0x9868]
06493CC7: 48c7042400000000 mov qword ptr [rsp], 0
06493CCF: e87c000000 call 0x6493d50
06493CD4: 48898388980000 mov qword ptr [rbx + 0x9888], rax
06493CDB: 488b8368980000 mov rax, qword ptr [rbx + 0x9868]
06493CE2: 488b5008 mov rdx, qword ptr [rax + 8]
06493CE6: 4885d2 test rdx, rdx
06493CE9: 7440 je 0x6493d2b
06493CEB: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
06493CEF: ffc9 dec ecx
06493CF1: 663b0d587f3208 cmp cx, word ptr [rip + 0x8327f58]
06493CF8: 7331 jae 0x6493d2b
06493CFA: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
06493D03: 8b7018 mov esi, dword ptr [rax + 0x18]
06493D06: 41b883000000 mov r8d, 0x83
06493D0C: 488bb9d8ffffff mov rdi, qword ptr [rcx - 0x28]
06493D13: 8b481c mov ecx, dword ptr [rax + 0x1c]
06493D16: 48c1e120 shl rcx, 0x20
06493D1A: c6872421010001 mov byte ptr [rdi + 0x12124], 1
06493D21: 4809f1 or rcx, rsi
06493D24: 31f6 xor esi, esi
06493D26: e865bbdaf9 call 0x23f890
06493D2B: 498b07 mov rax, qword ptr [r15]
06493D2E: 483b45d8 cmp rax, qword ptr [rbp - 0x28]
06493D32: 750d jne 0x6493d41
06493D34: 4883c430 add rsp, 0x30
06493D38: 5b pop rbx
06493D39: 415c pop r12
06493D3B: 415e pop r14
06493D3D: 415f pop r15
06493D3F: 5d pop rbp
06493D40: c3 ret
06493D41: e8ba4cad02 call 0x8f68a00
06493D46: 0f0b ud2
