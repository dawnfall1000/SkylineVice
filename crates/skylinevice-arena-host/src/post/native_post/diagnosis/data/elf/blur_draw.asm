062A0980: 55 push rbp
062A0981: 4889e5 mov rbp, rsp
062A0984: 4157 push r15
062A0986: 4156 push r14
062A0988: 4155 push r13
062A098A: 4154 push r12
062A098C: 53 push rbx
062A098D: 4883ec28 sub rsp, 0x28
062A0991: 4531ff xor r15d, r15d
062A0994: 807d1800 cmp byte ptr [rbp + 0x18], 0
062A0998: 488b0509961404 mov rax, qword ptr [rip + 0x4149609]
062A099F: 4c894db8 mov qword ptr [rbp - 0x48], r9
062A09A3: 448945c4 mov dword ptr [rbp - 0x3c], r8d
062A09A7: 4989d5 mov r13, rdx
062A09AA: 4889f3 mov rbx, rsi
062A09AD: 4989fe mov r14, rdi
062A09B0: 488b00 mov rax, qword ptr [rax]
062A09B3: 4c0f45f9 cmovne r15, rcx
062A09B7: 48833d0193140400 cmp qword ptr [rip + 0x4149301], 0
062A09BF: 488945d0 mov qword ptr [rbp - 0x30], rax
062A09C3: 7405 je 0x62a09ca
062A09C5: e836f6d5f9 call 0
062A09CA: 64488b042500000000 mov rax, qword ptr fs:[0]
062A09D3: 488d55c8 lea rdx, [rbp - 0x38]
062A09D7: 4c896dc8 mov qword ptr [rbp - 0x38], r13
062A09DB: 4c8ba0d8ffffff mov r12, qword ptr [rax - 0x28]
062A09E2: 4c89e7 mov rdi, r12
062A09E5: 4d85ed test r13, r13
062A09E8: 7411 je 0x62a09fb
062A09EA: be01000000 mov esi, 1
062A09EF: b901000000 mov ecx, 1
062A09F4: e847b3f4fa call 0x11ebd40
062A09F9: eb15 jmp 0x62a0a10
062A09FB: b901000000 mov ecx, 1
062A0A00: 31f6 xor esi, esi
062A0A02: e839b3f4fa call 0x11ebd40
062A0A07: 4d85ff test r15, r15
062A0A0A: 0f859f030000 jne 0x62a0daf
062A0A10: 4c89e7 mov rdi, r12
062A0A13: 4c89fe mov rsi, r15
062A0A16: ba01000000 mov edx, 1
062A0A1B: 31c9 xor ecx, ecx
062A0A1D: e8aeaff4fa call 0x11eb9d0
062A0A22: 488b4db8 mov rcx, qword ptr [rbp - 0x48]
062A0A26: b001 mov al, 1
062A0A28: 8b7510 mov esi, dword ptr [rbp + 0x10]
062A0A2B: 440fb64d18 movzx r9d, byte ptr [rbp + 0x18]
062A0A30: 418884242c220100 mov byte ptr [r12 + 0x1222c], al
062A0A38: 41808c24b223010040 or byte ptr [r12 + 0x123b2], 0x40
062A0A41: 4188842424210100 mov byte ptr [r12 + 0x12124], al
062A0A49: 418a7d13 mov dil, byte ptr [r13 + 0x13]
062A0A4D: 488b11 mov rdx, qword ptr [rcx]
062A0A50: 48c1e604 shl rsi, 4
062A0A54: 488b02 mov rax, qword ptr [rdx]
062A0A57: 488b0c30 mov rcx, qword ptr [rax + rsi]
062A0A5B: 8b45c4 mov eax, dword ptr [rbp - 0x3c]
062A0A5E: 4989c0 mov r8, rax
062A0A61: 49c1e004 shl r8, 4
062A0A65: 4a8b0c01 mov rcx, qword ptr [rcx + r8]
062A0A69: 4a8b0cc9 mov rcx, qword ptr [rcx + r9*8]
062A0A6D: 403a791f cmp dil, byte ptr [rcx + 0x1f]
062A0A71: 7434 je 0x62a0aa7
062A0A73: 488b4a20 mov rcx, qword ptr [rdx + 0x20]
062A0A77: 41c1e103 shl r9d, 3
062A0A7B: 4531d2 xor r10d, r10d
062A0A7E: 488b0c31 mov rcx, qword ptr [rcx + rsi]
062A0A82: 4a8b0c01 mov rcx, qword ptr [rcx + r8]
062A0A86: 4a8b0c09 mov rcx, qword ptr [rcx + r9]
062A0A8A: 403a791f cmp dil, byte ptr [rcx + 0x1f]
062A0A8E: 410f94c2 sete r10b
062A0A92: 41c1e204 shl r10d, 4
062A0A96: 498b4c1210 mov rcx, qword ptr [r10 + rdx + 0x10]
062A0A9B: 488b0c31 mov rcx, qword ptr [rcx + rsi]
062A0A9F: 4a8b0c01 mov rcx, qword ptr [rcx + r8]
062A0AA3: 4a8b0c09 mov rcx, qword ptr [rcx + r9]
062A0AA7: 498b16 mov rdx, qword ptr [r14]
062A0AAA: 450fb644c60c movzx r8d, byte ptr [r14 + rax*8 + 0xc]
062A0AB0: 4531c9 xor r9d, r9d
062A0AB3: 488bba680c0000 mov rdi, qword ptr [rdx + 0xc68]
062A0ABA: 488bb2700c0000 mov rsi, qword ptr [rdx + 0xc70]
062A0AC1: 4889da mov rdx, rbx
062A0AC4: e8279d6dfb call 0x197a7f0
062A0AC9: 64488b042500000000 mov rax, qword ptr fs:[0]
062A0AD2: 448bb8c4f5ffff mov r15d, dword ptr [rax - 0xa3c]
062A0AD9: c780c4f5ffff01000000 mov dword ptr [rax - 0xa3c], 1
062A0AE3: 4883bbd021010000 cmp qword ptr [rbx + 0x121d0], 0
062A0AEB: 7412 je 0x62a0aff
062A0AED: 48c783d021010000000000 mov qword ptr [rbx + 0x121d0], 0
062A0AF8: 808bb223010080 or byte ptr [rbx + 0x123b2], 0x80
062A0AFF: 83bbc023010000 cmp dword ptr [rbx + 0x123c0], 0
062A0B06: 0f848b000000 je 0x62a0b97
062A0B0C: c5f857c0 vxorps xmm0, xmm0, xmm0
062A0B10: c5fc118390230100 vmovups ymmword ptr [rbx + 0x12390], ymm0
062A0B18: c5fc118370230100 vmovups ymmword ptr [rbx + 0x12370], ymm0
062A0B20: c5fc118350230100 vmovups ymmword ptr [rbx + 0x12350], ymm0
062A0B28: c5fc118330230100 vmovups ymmword ptr [rbx + 0x12330], ymm0
062A0B30: c5fc118310230100 vmovups ymmword ptr [rbx + 0x12310], ymm0
062A0B38: c5fc1183f0220100 vmovups ymmword ptr [rbx + 0x122f0], ymm0
062A0B40: c5fc1183d0220100 vmovups ymmword ptr [rbx + 0x122d0], ymm0
062A0B48: c5fc1183b0220100 vmovups ymmword ptr [rbx + 0x122b0], ymm0
062A0B50: c5fc1183c8230100 vmovups ymmword ptr [rbx + 0x123c8], ymm0
062A0B58: c5fc1183e8230100 vmovups ymmword ptr [rbx + 0x123e8], ymm0
062A0B60: c5fc118308240100 vmovups ymmword ptr [rbx + 0x12408], ymm0
062A0B68: c5fc118328240100 vmovups ymmword ptr [rbx + 0x12428], ymm0
062A0B70: c5fc118348240100 vmovups ymmword ptr [rbx + 0x12448], ymm0
062A0B78: c5fc118368240100 vmovups ymmword ptr [rbx + 0x12468], ymm0
062A0B80: c5fc118388240100 vmovups ymmword ptr [rbx + 0x12488], ymm0
062A0B88: c5fc1183a8240100 vmovups ymmword ptr [rbx + 0x124a8], ymm0
062A0B90: 808bb323010020 or byte ptr [rbx + 0x123b3], 0x20
062A0B97: 4889df mov rdi, rbx
062A0B9A: be03000000 mov esi, 3
062A0B9F: 31d2 xor edx, edx
062A0BA1: c783c023010000000000 mov dword ptr [rbx + 0x123c0], 0
062A0BAB: e880dcdcf9 call 0x6e830
062A0BB0: 4c8bb318210100 mov r14, qword ptr [rbx + 0x12118]
062A0BB7: 418b06 mov eax, dword ptr [r14]
062A0BBA: a90000000c test eax, 0xc000000
062A0BBF: 7539 jne 0x62a0bfa
062A0BC1: 8b0561349004 mov eax, dword ptr [rip + 0x4903461]
062A0BC7: 418b0e mov ecx, dword ptr [r14]
062A0BCA: 0fb6cd movzx ecx, ch
062A0BCD: d1e8 shr eax, 1
062A0BCF: 39c1 cmp ecx, eax
062A0BD1: 0f8703020000 ja 0x62a0dda
062A0BD7: 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
062A0BDD: 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
062A0BE3: 31d2 xor edx, edx
062A0BE5: 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
062A0BEB: 0f42d0 cmovb edx, eax
062A0BEE: d1e8 shr eax, 1
062A0BF0: 01d1 add ecx, edx
062A0BF2: 39c1 cmp ecx, eax
062A0BF4: 0f87e0010000 ja 0x62a0dda
062A0BFA: 64488b042500000000 mov rax, qword ptr fs:[0]
062A0C03: 4489b8c4f5ffff mov dword ptr [rax - 0xa3c], r15d
062A0C0A: 488b83d8250100 mov rax, qword ptr [rbx + 0x125d8]
062A0C11: 4885c0 test rax, rax
062A0C14: 7473 je 0x62a0c89
062A0C16: 0fb6400a movzx eax, byte ptr [rax + 0xa]
062A0C1A: a80f test al, 0xf
062A0C1C: 746b je 0x62a0c89
062A0C1E: a801 test al, 1
062A0C20: 0f854b010000 jne 0x62a0d71
062A0C26: a802 test al, 2
062A0C28: 0f8501010000 jne 0x62a0d2f
062A0C2E: a808 test al, 8
062A0C30: 7435 je 0x62a0c67
062A0C32: 8b93e8250100 mov edx, dword ptr [rbx + 0x125e8]
062A0C38: 399318220100 cmp dword ptr [rbx + 0x12218], edx
062A0C3E: 7427 je 0x62a0c67
062A0C40: 899318220100 mov dword ptr [rbx + 0x12218], edx
062A0C46: 488b8bb0230100 mov rcx, qword ptr [rbx + 0x123b0]
062A0C4D: 399388220100 cmp dword ptr [rbx + 0x12288], edx
062A0C53: 0f84c3010000 je 0x62a0e1c
062A0C59: 4881c900000002 or rcx, 0x2000000
062A0C60: 48898bb0230100 mov qword ptr [rbx + 0x123b0], rcx
062A0C67: a804 test al, 4
062A0C69: 741e je 0x62a0c89
062A0C6B: 0fb783e4250100 movzx eax, word ptr [rbx + 0x125e4]
062A0C72: 66398328220100 cmp word ptr [rbx + 0x12228], ax
062A0C79: 740e je 0x62a0c89
062A0C7B: 66898328220100 mov word ptr [rbx + 0x12228], ax
062A0C82: 808bb223010020 or byte ptr [rbx + 0x123b2], 0x20
062A0C89: 48c783d825010000000000 mov qword ptr [rbx + 0x125d8], 0
062A0C94: 4883bbe021010000 cmp qword ptr [rbx + 0x121e0], 0
062A0C9C: 743f je 0x62a0cdd
062A0C9E: 48c783e021010000000000 mov qword ptr [rbx + 0x121e0], 0
062A0CA9: 48b9ffff467ff3ffffff movabs rcx, 0xfffffff37f46ffff
062A0CB3: 48ba0000b98004000000 movabs rdx, 0x480b90000
062A0CBD: 488b83b0230100 mov rax, qword ptr [rbx + 0x123b0]
062A0CC4: 4821c1 and rcx, rax
062A0CC7: 4809c2 or rdx, rax
062A0CCA: 4883bb5022010000 cmp qword ptr [rbx + 0x12250], 0
062A0CD2: 480f44d1 cmove rdx, rcx
062A0CD6: 488993b0230100 mov qword ptr [rbx + 0x123b0], rdx
062A0CDD: 48833ddb8f140400 cmp qword ptr [rip + 0x4148fdb], 0
062A0CE5: 7405 je 0x62a0cec
062A0CE7: e814f3d5f9 call 0
062A0CEC: 64488b042500000000 mov rax, qword ptr fs:[0]
062A0CF5: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
062A0CFC: 80b82c22010001 cmp byte ptr [rax + 0x1222c], 1
062A0D03: 7507 jne 0x62a0d0c
062A0D05: c6802c22010000 mov byte ptr [rax + 0x1222c], 0
062A0D0C: 488b0595921404 mov rax, qword ptr [rip + 0x4149295]
062A0D13: 488b00 mov rax, qword ptr [rax]
062A0D16: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
062A0D1A: 0f85f5000000 jne 0x62a0e15
062A0D20: 4883c428 add rsp, 0x28
062A0D24: 5b pop rbx
062A0D25: 415c pop r12
062A0D27: 415d pop r13
062A0D29: 415e pop r14
062A0D2B: 415f pop r15
062A0D2D: 5d pop rbp
062A0D2E: c3 ret
062A0D2F: 0fb793e2250100 movzx edx, word ptr [rbx + 0x125e2]
062A0D36: 6639931e220100 cmp word ptr [rbx + 0x1221e], dx
062A0D3D: 0f84ebfeffff je 0x62a0c2e
062A0D43: 6689931e220100 mov word ptr [rbx + 0x1221e], dx
062A0D4A: 488b8bb0230100 mov rcx, qword ptr [rbx + 0x123b0]
062A0D51: 6639938e220100 cmp word ptr [rbx + 0x1228e], dx
062A0D58: 0f84ab000000 je 0x62a0e09
062A0D5E: 4881c900001000 or rcx, 0x100000
062A0D65: 48898bb0230100 mov qword ptr [rbx + 0x123b0], rcx
062A0D6C: e9bdfeffff jmp 0x62a0c2e
062A0D71: 8a93e0250100 mov dl, byte ptr [rbx + 0x125e0]
062A0D77: 38931c220100 cmp byte ptr [rbx + 0x1221c], dl
062A0D7D: 0f84a3feffff je 0x62a0c26
062A0D83: 88931c220100 mov byte ptr [rbx + 0x1221c], dl
062A0D89: 488b8bb0230100 mov rcx, qword ptr [rbx + 0x123b0]
062A0D90: 38938c220100 cmp byte ptr [rbx + 0x1228c], dl
062A0D96: 0f848c000000 je 0x62a0e28
062A0D9C: 4881c900000800 or rcx, 0x80000
062A0DA3: 48898bb0230100 mov qword ptr [rbx + 0x123b0], rcx
062A0DAA: e977feffff jmp 0x62a0c26
062A0DAF: 498b4708 mov rax, qword ptr [r15 + 8]
062A0DB3: 8a4041 mov al, byte ptr [rax + 0x41]
062A0DB6: 413884242a220100 cmp byte ptr [r12 + 0x1222a], al
062A0DBE: 0f844cfcffff je 0x62a0a10
062A0DC4: 418884242a220100 mov byte ptr [r12 + 0x1222a], al
062A0DCC: 41808c24b323010080 or byte ptr [r12 + 0x123b3], 0x80
062A0DD5: e936fcffff jmp 0x62a0a10
062A0DDA: 41bc0000000e mov r12d, 0xe000000
062A0DE0: 418b06 mov eax, dword ptr [r14]
062A0DE3: 4421e0 and eax, r12d
062A0DE6: 3d00000002 cmp eax, 0x2000000
062A0DEB: 740a je 0x62a0df7
062A0DED: 4c89f7 mov rdi, r14
062A0DF0: e87b4a07fb call 0x1315870
062A0DF5: ebe9 jmp 0x62a0de0
062A0DF7: 4889df mov rdi, rbx
062A0DFA: be01000000 mov esi, 1
062A0DFF: e87c63f5fa call 0x11f7180
062A0E04: e9f1fdffff jmp 0x62a0bfa
062A0E09: 4881e1ffffefff and rcx, 0xffffffffffefffff
062A0E10: e950ffffff jmp 0x62a0d65
062A0E15: e8e67bcc02 call 0x8f68a00
062A0E1A: 0f0b ud2
062A0E1C: 4881e1fffffffd and rcx, 0xfffffffffdffffff
062A0E23: e938feffff jmp 0x62a0c60
062A0E28: 4881e1fffff7ff and rcx, 0xfffffffffff7ffff
062A0E2F: e96fffffff jmp 0x62a0da3
