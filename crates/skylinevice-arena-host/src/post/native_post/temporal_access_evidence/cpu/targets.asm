062E9890: 55 push rbp
062E9891: 4889e5 mov rbp, rsp
062E9894: 4157 push r15
062E9896: 4156 push r14
062E9898: 4155 push r13
062E989A: 4154 push r12
062E989C: 53 push rbx
062E989D: 4883ec68 sub rsp, 0x68
062E98A1: 488b0500071004 mov rax, qword ptr [rip + 0x4100700]
062E98A8: 4889f3 mov rbx, rsi
062E98AB: 488d35070fae03 lea rsi, [rip + 0x3ae0f07]
062E98B2: 41ba2a000000 mov r10d, 0x2a
062E98B8: 6641bb0100 mov r11w, 1
062E98BD: 488b00 mov rax, qword ptr [rax]
062E98C0: 488945d0 mov qword ptr [rbp - 0x30], rax
062E98C4: 44894d88 mov dword ptr [rbp - 0x78], r9d
062E98C8: 4489458c mov dword ptr [rbp - 0x74], r8d
062E98CC: 4889bd78ffffff mov qword ptr [rbp - 0x88], rdi
062E98D3: 894d80 mov dword ptr [rbp - 0x80], ecx
062E98D6: 895584 mov dword ptr [rbp - 0x7c], edx
062E98D9: 448baf20010000 mov r13d, dword ptr [rdi + 0x120]
062E98E0: c745bc00000043 mov dword ptr [rbp - 0x44], 0x43000000
062E98E7: 4863879c000000 movsxd rax, dword ptr [rdi + 0x9c]
062E98EE: 6644894592 mov word ptr [rbp - 0x6e], r8w
062E98F3: 6644894d94 mov word ptr [rbp - 0x6c], r9w
062E98F8: 66c7459aff00 mov word ptr [rbp - 0x66], 0xff
062E98FE: 66c745960100 mov word ptr [rbp - 0x6a], 1
062E9904: 4585ed test r13d, r13d
062E9907: 0fb63430 movzx esi, byte ptr [rax + rsi]
062E990B: 440f44d6 cmove r10d, esi
062E990F: 40b601 mov sil, 1
062E9912: 44885599 mov byte ptr [rbp - 0x67], r10b
062E9916: 450fb6d2 movzx r10d, r10b
062E991A: 4088759c mov byte ptr [rbp - 0x64], sil
062E991E: 40887598 mov byte ptr [rbp - 0x68], sil
062E9922: 4180fa37 cmp r10b, 0x37
062E9926: 7710 ja 0x62e9938
062E9928: 48be0000100000018000 movabs rsi, 0x80010000100000
062E9932: 4c0fa3d6 bt rsi, r10
062E9936: 7209 jb 0x62e9941
062E9938: 4183fa76 cmp r10d, 0x76
062E993C: 7403 je 0x62e9941
062E993E: 4531db xor r11d, r11d
062E9941: 4531f6 xor r14d, r14d
062E9944: 85c0 test eax, eax
062E9946: 488d4d92 lea rcx, [rbp - 0x6e]
062E994A: 4c8d65bc lea r12, [rbp - 0x44]
062E994E: 4c8d45c0 lea r8, [rbp - 0x40]
062E9952: c5f857c0 vxorps xmm0, xmm0, xmm0
062E9956: 410f94c6 sete r14b
062E995A: 664489590b mov word ptr [rcx + 0xb], r11w
062E995F: c6410d00 mov byte ptr [rcx + 0xd], 0
062E9963: 31c0 xor eax, eax
062E9965: 41c1e608 shl r14d, 8
062E9969: 488b5350 mov rdx, qword ptr [rbx + 0x50]
062E996D: c4c1781100 vmovups xmmword ptr [r8], xmm0
062E9972: 4181ce88000000 or r14d, 0x88
062E9979: 4585ed test r13d, r13d
062E997C: 4c0f44e0 cmove r12, rax
062E9980: 31ff xor edi, edi
062E9982: 31f6 xor esi, esi
062E9984: 4531c9 xor r9d, r9d
062E9987: 4154 push r12
062E9989: 4156 push r14
062E998B: e8b0cb8dfb call 0x1bc6540
062E9990: 4883c410 add rsp, 0x10
062E9994: 4989c7 mov r15, rax
062E9997: 4885c0 test rax, rax
062E999A: 7459 je 0x62e99f5
062E999C: c5f81005bc727c03 vmovups xmm0, xmmword ptr [rip + 0x37c72bc]
062E99A4: 488b5360 mov rdx, qword ptr [rbx + 0x60]
062E99A8: c5f81145a0 vmovups xmmword ptr [rbp - 0x60], xmm0
062E99AD: c745b0ff0f0000 mov dword ptr [rbp - 0x50], 0xfff
062E99B4: 48c745b400000000 mov qword ptr [rbp - 0x4c], 0
062E99BC: 410fb64713 movzx eax, byte ptr [r15 + 0x13]
062E99C1: 4883f837 cmp rax, 0x37
062E99C5: 7714 ja 0x62e99db
062E99C7: 48b90000100000018000 movabs rcx, 0x80010000100000
062E99D1: 480fa3c1 bt rcx, rax
062E99D5: 0f82fa040000 jb 0x62e9ed5
062E99DB: 83f876 cmp eax, 0x76
062E99DE: 0f84f1040000 je 0x62e9ed5
062E99E4: 498b7f08 mov rdi, qword ptr [r15 + 8]
062E99E8: 488d75a0 lea rsi, [rbp - 0x60]
062E99EC: e88ffd8dfb call 0x1bc9780
062E99F1: 48894360 mov qword ptr [rbx + 0x60], rax
062E99F5: 4c897b50 mov qword ptr [rbx + 0x50], r15
062E99F9: 4c8d45c0 lea r8, [rbp - 0x40]
062E99FD: c5f857c0 vxorps xmm0, xmm0, xmm0
062E9A01: 488d4d92 lea rcx, [rbp - 0x6e]
062E9A05: 31ff xor edi, edi
062E9A07: 31f6 xor esi, esi
062E9A09: 4531c9 xor r9d, r9d
062E9A0C: 488b5358 mov rdx, qword ptr [rbx + 0x58]
062E9A10: c4c1781100 vmovups xmmword ptr [r8], xmm0
062E9A15: 4154 push r12
062E9A17: 4156 push r14
062E9A19: e822cb8dfb call 0x1bc6540
062E9A1E: 4883c410 add rsp, 0x10
062E9A22: 448b7580 mov r14d, dword ptr [rbp - 0x80]
062E9A26: 448b6584 mov r12d, dword ptr [rbp - 0x7c]
062E9A2A: 4989c7 mov r15, rax
062E9A2D: 4885c0 test rax, rax
062E9A30: 7459 je 0x62e9a8b
062E9A32: c5f8100526727c03 vmovups xmm0, xmmword ptr [rip + 0x37c7226]
062E9A3A: 488b5368 mov rdx, qword ptr [rbx + 0x68]
062E9A3E: c5f81145a0 vmovups xmmword ptr [rbp - 0x60], xmm0
062E9A43: c745b0ff0f0000 mov dword ptr [rbp - 0x50], 0xfff
062E9A4A: 48c745b400000000 mov qword ptr [rbp - 0x4c], 0
062E9A52: 410fb64713 movzx eax, byte ptr [r15 + 0x13]
062E9A57: 4883f837 cmp rax, 0x37
062E9A5B: 7714 ja 0x62e9a71
062E9A5D: 48b90000100000018000 movabs rcx, 0x80010000100000
062E9A67: 480fa3c1 bt rcx, rax
062E9A6B: 0f826d040000 jb 0x62e9ede
062E9A71: 83f876 cmp eax, 0x76
062E9A74: 0f8464040000 je 0x62e9ede
062E9A7A: 498b7f08 mov rdi, qword ptr [r15 + 8]
062E9A7E: 488d75a0 lea rsi, [rbp - 0x60]
062E9A82: e8f9fc8dfb call 0x1bc9780
062E9A87: 48894368 mov qword ptr [rbx + 0x68], rax
062E9A8B: 4c897b58 mov qword ptr [rbx + 0x58], r15
062E9A8F: 64488b042500000000 mov rax, qword ptr fs:[0]
062E9A98: 80b8f8ffffff00 cmp byte ptr [rax - 8], 0
062E9A9F: 0f8408040000 je 0x62e9ead
062E9AA5: 64488b042500000000 mov rax, qword ptr fs:[0]
062E9AAE: 488b80f0ffffff mov rax, qword ptr [rax - 0x10]
062E9AB5: 4883f8ff cmp rax, -1
062E9AB9: 7479 je 0x62e9b34
062E9ABB: 4585ed test r13d, r13d
062E9ABE: 7454 je 0x62e9b14
062E9AC0: c5f8100598717c03 vmovups xmm0, xmmword ptr [rip + 0x37c7198]
062E9AC8: 4c8d7da0 lea r15, [rbp - 0x60]
062E9ACC: 4c89fe mov rsi, r15
062E9ACF: c4c1781107 vmovups xmmword ptr [r15], xmm0
062E9AD4: 49c74710ff0f0000 mov qword ptr [r15 + 0x10], 0xfff
062E9ADC: 41c7471700000000 mov dword ptr [r15 + 0x17], 0
062E9AE4: 41c6471b01 mov byte ptr [r15 + 0x1b], 1
062E9AE9: 488b4350 mov rax, qword ptr [rbx + 0x50]
062E9AED: 488b5370 mov rdx, qword ptr [rbx + 0x70]
062E9AF1: 488b7808 mov rdi, qword ptr [rax + 8]
062E9AF5: e896098efb call 0x1bca490
062E9AFA: 48894370 mov qword ptr [rbx + 0x70], rax
062E9AFE: 4c89fe mov rsi, r15
062E9B01: 488b4358 mov rax, qword ptr [rbx + 0x58]
062E9B05: 488b5378 mov rdx, qword ptr [rbx + 0x78]
062E9B09: 488b7808 mov rdi, qword ptr [rax + 8]
062E9B0D: e87e098efb call 0x1bca490
062E9B12: eb1c jmp 0x62e9b30
062E9B14: 488b4350 mov rax, qword ptr [rbx + 0x50]
062E9B18: 488b4b58 mov rcx, qword ptr [rbx + 0x58]
062E9B1C: 488b4008 mov rax, qword ptr [rax + 8]
062E9B20: 488b4028 mov rax, qword ptr [rax + 0x28]
062E9B24: 48894370 mov qword ptr [rbx + 0x70], rax
062E9B28: 488b4108 mov rax, qword ptr [rcx + 8]
062E9B2C: 488b4028 mov rax, qword ptr [rax + 0x28]
062E9B30: 48894378 mov qword ptr [rbx + 0x78], rax
062E9B34: 488d4d92 lea rcx, [rbp - 0x6e]
062E9B38: 4c8d45c0 lea r8, [rbp - 0x40]
062E9B3C: c5f857c0 vxorps xmm0, xmm0, xmm0
062E9B40: 31ff xor edi, edi
062E9B42: 31f6 xor esi, esi
062E9B44: 4531c9 xor r9d, r9d
062E9B47: 66448921 mov word ptr [rcx], r12w
062E9B4B: 6644897102 mov word ptr [rcx + 2], r14w
062E9B50: 66c741040100 mov word ptr [rcx + 4], 1
062E9B56: c6410a01 mov byte ptr [rcx + 0xa], 1
062E9B5A: c74106013dff00 mov dword ptr [rcx + 6], 0xff3d01
062E9B61: 66c7410b0000 mov word ptr [rcx + 0xb], 0
062E9B67: c6410d00 mov byte ptr [rcx + 0xd], 0
062E9B6B: 488b5310 mov rdx, qword ptr [rbx + 0x10]
062E9B6F: c4c1781100 vmovups xmmword ptr [r8], xmm0
062E9B74: 6a00 push 0
062E9B76: 6888000000 push 0x88
062E9B7B: e8c0c98dfb call 0x1bc6540
062E9B80: 4883c410 add rsp, 0x10
062E9B84: 4989c7 mov r15, rax
062E9B87: 4885c0 test rax, rax
062E9B8A: 7459 je 0x62e9be5
062E9B8C: c5f81005cc707c03 vmovups xmm0, xmmword ptr [rip + 0x37c70cc]
062E9B94: 488b5320 mov rdx, qword ptr [rbx + 0x20]
062E9B98: c5f81145a0 vmovups xmmword ptr [rbp - 0x60], xmm0
062E9B9D: c745b0ff0f0000 mov dword ptr [rbp - 0x50], 0xfff
062E9BA4: 48c745b400000000 mov qword ptr [rbp - 0x4c], 0
062E9BAC: 410fb64713 movzx eax, byte ptr [r15 + 0x13]
062E9BB1: 4883f837 cmp rax, 0x37
062E9BB5: 7714 ja 0x62e9bcb
062E9BB7: 48b90000100000018000 movabs rcx, 0x80010000100000
062E9BC1: 480fa3c1 bt rcx, rax
062E9BC5: 0f821c030000 jb 0x62e9ee7
062E9BCB: 83f876 cmp eax, 0x76
062E9BCE: 0f8413030000 je 0x62e9ee7
062E9BD4: 498b7f08 mov rdi, qword ptr [r15 + 8]
062E9BD8: 488d75a0 lea rsi, [rbp - 0x60]
062E9BDC: e89ffb8dfb call 0x1bc9780
062E9BE1: 48894320 mov qword ptr [rbx + 0x20], rax
062E9BE5: 4c897b10 mov qword ptr [rbx + 0x10], r15
062E9BE9: 4c8d45c0 lea r8, [rbp - 0x40]
062E9BED: c5f857c0 vxorps xmm0, xmm0, xmm0
062E9BF1: 488d4d92 lea rcx, [rbp - 0x6e]
062E9BF5: 31ff xor edi, edi
062E9BF7: 31f6 xor esi, esi
062E9BF9: 4531c9 xor r9d, r9d
062E9BFC: 488b5318 mov rdx, qword ptr [rbx + 0x18]
062E9C00: c4c1781100 vmovups xmmword ptr [r8], xmm0
062E9C05: 6a00 push 0
062E9C07: 6888000000 push 0x88
062E9C0C: e82fc98dfb call 0x1bc6540
062E9C11: 4883c410 add rsp, 0x10
062E9C15: 4989c7 mov r15, rax
062E9C18: 4885c0 test rax, rax
062E9C1B: 7459 je 0x62e9c76
062E9C1D: c5f810053b707c03 vmovups xmm0, xmmword ptr [rip + 0x37c703b]
062E9C25: 488b5328 mov rdx, qword ptr [rbx + 0x28]
062E9C29: c5f81145a0 vmovups xmmword ptr [rbp - 0x60], xmm0
062E9C2E: c745b0ff0f0000 mov dword ptr [rbp - 0x50], 0xfff
062E9C35: 48c745b400000000 mov qword ptr [rbp - 0x4c], 0
062E9C3D: 410fb64713 movzx eax, byte ptr [r15 + 0x13]
062E9C42: 4883f837 cmp rax, 0x37
062E9C46: 7714 ja 0x62e9c5c
062E9C48: 48b90000100000018000 movabs rcx, 0x80010000100000
062E9C52: 480fa3c1 bt rcx, rax
062E9C56: 0f8294020000 jb 0x62e9ef0
062E9C5C: 83f876 cmp eax, 0x76
062E9C5F: 0f848b020000 je 0x62e9ef0
062E9C65: 498b7f08 mov rdi, qword ptr [r15 + 8]
062E9C69: 488d75a0 lea rsi, [rbp - 0x60]
062E9C6D: e80efb8dfb call 0x1bc9780
062E9C72: 48894328 mov qword ptr [rbx + 0x28], rax
062E9C76: 488d4d92 lea rcx, [rbp - 0x6e]
062E9C7A: 4c897b18 mov qword ptr [rbx + 0x18], r15
062E9C7E: 4c8d45c0 lea r8, [rbp - 0x40]
062E9C82: c5f857c0 vxorps xmm0, xmm0, xmm0
062E9C86: bf91009200 mov edi, 0x920091
062E9C8B: 31f6 xor esi, esi
062E9C8D: 4531c9 xor r9d, r9d
062E9C90: 66448921 mov word ptr [rcx], r12w
062E9C94: 6644897102 mov word ptr [rcx + 2], r14w
062E9C99: 66c741040100 mov word ptr [rcx + 4], 1
062E9C9F: c6410a01 mov byte ptr [rcx + 0xa], 1
062E9CA3: c74106011cff00 mov dword ptr [rcx + 6], 0xff1c01
062E9CAA: 66c7410b0000 mov word ptr [rcx + 0xb], 0
062E9CB0: c6410d00 mov byte ptr [rcx + 0xd], 0
062E9CB4: 488b13 mov rdx, qword ptr [rbx]
062E9CB7: c4c1781100 vmovups xmmword ptr [r8], xmm0
062E9CBC: 6a00 push 0
062E9CBE: 6888000000 push 0x88
062E9CC3: e878c88dfb call 0x1bc6540
062E9CC8: 4883c410 add rsp, 0x10
062E9CCC: 4989c6 mov r14, rax
062E9CCF: 4885c0 test rax, rax
062E9CD2: 7459 je 0x62e9d2d
062E9CD4: c5f81005846f7c03 vmovups xmm0, xmmword ptr [rip + 0x37c6f84]
062E9CDC: 488b5308 mov rdx, qword ptr [rbx + 8]
062E9CE0: c5f81145a0 vmovups xmmword ptr [rbp - 0x60], xmm0
062E9CE5: c745b0ff0f0000 mov dword ptr [rbp - 0x50], 0xfff
062E9CEC: 48c745b400000000 mov qword ptr [rbp - 0x4c], 0
062E9CF4: 410fb64613 movzx eax, byte ptr [r14 + 0x13]
062E9CF9: 4883f837 cmp rax, 0x37
062E9CFD: 7714 ja 0x62e9d13
062E9CFF: 48b90000100000018000 movabs rcx, 0x80010000100000
062E9D09: 480fa3c1 bt rcx, rax
062E9D0D: 0f82e6010000 jb 0x62e9ef9
062E9D13: 83f876 cmp eax, 0x76
062E9D16: 0f84dd010000 je 0x62e9ef9
062E9D1C: 498b7e08 mov rdi, qword ptr [r14 + 8]
062E9D20: 488d75a0 lea rsi, [rbp - 0x60]
062E9D24: e857fa8dfb call 0x1bc9780
062E9D29: 48894308 mov qword ptr [rbx + 8], rax
062E9D2D: 488b8578ffffff mov rax, qword ptr [rbp - 0x88]
062E9D34: 4c8933 mov qword ptr [rbx], r14
062E9D37: 83b85c01000000 cmp dword ptr [rax + 0x15c], 0
062E9D3E: 0f844a010000 je 0x62e9e8e
062E9D44: 8b458c mov eax, dword ptr [rbp - 0x74]
062E9D47: 488d4d92 lea rcx, [rbp - 0x6e]
062E9D4B: 4c8d45c0 lea r8, [rbp - 0x40]
062E9D4F: c5f857c0 vxorps xmm0, xmm0, xmm0
062E9D53: 31ff xor edi, edi
062E9D55: 31f6 xor esi, esi
062E9D57: 4531c9 xor r9d, r9d
062E9D5A: 668901 mov word ptr [rcx], ax
062E9D5D: 8b4588 mov eax, dword ptr [rbp - 0x78]
062E9D60: 66894102 mov word ptr [rcx + 2], ax
062E9D64: 66c741040100 mov word ptr [rcx + 4], 1
062E9D6A: c6410a01 mov byte ptr [rcx + 0xa], 1
062E9D6E: c74106013dff00 mov dword ptr [rcx + 6], 0xff3d01
062E9D75: 66c7410b0000 mov word ptr [rcx + 0xb], 0
062E9D7B: c6410d00 mov byte ptr [rcx + 0xd], 0
062E9D7F: 488b5330 mov rdx, qword ptr [rbx + 0x30]
062E9D83: c4c1781100 vmovups xmmword ptr [r8], xmm0
062E9D88: 6a00 push 0
062E9D8A: 6888000000 push 0x88
062E9D8F: e8acc78dfb call 0x1bc6540
062E9D94: 4883c410 add rsp, 0x10
062E9D98: 4989c6 mov r14, rax
062E9D9B: 4885c0 test rax, rax
062E9D9E: 7459 je 0x62e9df9
062E9DA0: c5f81005b86e7c03 vmovups xmm0, xmmword ptr [rip + 0x37c6eb8]
062E9DA8: 488b5340 mov rdx, qword ptr [rbx + 0x40]
062E9DAC: c5f81145a0 vmovups xmmword ptr [rbp - 0x60], xmm0
062E9DB1: c745b0ff0f0000 mov dword ptr [rbp - 0x50], 0xfff
062E9DB8: 48c745b400000000 mov qword ptr [rbp - 0x4c], 0
062E9DC0: 410fb64613 movzx eax, byte ptr [r14 + 0x13]
062E9DC5: 4883f837 cmp rax, 0x37
062E9DC9: 7714 ja 0x62e9ddf
062E9DCB: 48b90000100000018000 movabs rcx, 0x80010000100000
062E9DD5: 480fa3c1 bt rcx, rax
062E9DD9: 0f8223010000 jb 0x62e9f02
062E9DDF: 83f876 cmp eax, 0x76
062E9DE2: 0f841a010000 je 0x62e9f02
062E9DE8: 498b7e08 mov rdi, qword ptr [r14 + 8]
062E9DEC: 488d75a0 lea rsi, [rbp - 0x60]
062E9DF0: e88bf98dfb call 0x1bc9780
062E9DF5: 48894340 mov qword ptr [rbx + 0x40], rax
062E9DF9: 4c897330 mov qword ptr [rbx + 0x30], r14
062E9DFD: 4c8d45c0 lea r8, [rbp - 0x40]
062E9E01: c5f857c0 vxorps xmm0, xmm0, xmm0
062E9E05: 488d4d92 lea rcx, [rbp - 0x6e]
062E9E09: 31ff xor edi, edi
062E9E0B: 31f6 xor esi, esi
062E9E0D: 4531c9 xor r9d, r9d
062E9E10: 488b5338 mov rdx, qword ptr [rbx + 0x38]
062E9E14: c4c1781100 vmovups xmmword ptr [r8], xmm0
062E9E19: 6a00 push 0
062E9E1B: 6888000000 push 0x88
062E9E20: e81bc78dfb call 0x1bc6540
062E9E25: 4883c410 add rsp, 0x10
062E9E29: 4989c6 mov r14, rax
062E9E2C: 4885c0 test rax, rax
062E9E2F: 7459 je 0x62e9e8a
062E9E31: c5f81005276e7c03 vmovups xmm0, xmmword ptr [rip + 0x37c6e27]
062E9E39: 488b5348 mov rdx, qword ptr [rbx + 0x48]
062E9E3D: c5f81145a0 vmovups xmmword ptr [rbp - 0x60], xmm0
062E9E42: c745b0ff0f0000 mov dword ptr [rbp - 0x50], 0xfff
062E9E49: 48c745b400000000 mov qword ptr [rbp - 0x4c], 0
062E9E51: 410fb64613 movzx eax, byte ptr [r14 + 0x13]
062E9E56: 4883f837 cmp rax, 0x37
062E9E5A: 7714 ja 0x62e9e70
062E9E5C: 48b90000100000018000 movabs rcx, 0x80010000100000
062E9E66: 480fa3c1 bt rcx, rax
062E9E6A: 0f829b000000 jb 0x62e9f0b
062E9E70: 83f876 cmp eax, 0x76
062E9E73: 0f8492000000 je 0x62e9f0b
062E9E79: 498b7e08 mov rdi, qword ptr [r14 + 8]
062E9E7D: 488d75a0 lea rsi, [rbp - 0x60]
062E9E81: e8faf88dfb call 0x1bc9780
062E9E86: 48894348 mov qword ptr [rbx + 0x48], rax
062E9E8A: 4c897338 mov qword ptr [rbx + 0x38], r14
062E9E8E: 488b0513011004 mov rax, qword ptr [rip + 0x4100113]
062E9E95: 488b00 mov rax, qword ptr [rax]
062E9E98: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
062E9E9C: 7530 jne 0x62e9ece
062E9E9E: 4883c468 add rsp, 0x68
062E9EA2: 5b pop rbx
062E9EA3: 415c pop r12
062E9EA5: 415d pop r13
062E9EA7: 415e pop r14
062E9EA9: 415f pop r15
062E9EAB: 5d pop rbp
062E9EAC: c3 ret
062E9EAD: e8ced7c702 call 0x8f67680
062E9EB2: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
062E9EBB: 488981f0ffffff mov qword ptr [rcx - 0x10], rax
062E9EC2: c681f8ffffff01 mov byte ptr [rcx - 8], 1
062E9EC9: e9e7fbffff jmp 0x62e9ab5
062E9ECE: e82debc702 call 0x8f68a00
062E9ED3: 0f0b ud2
062E9ED5: c645b801 mov byte ptr [rbp - 0x48], 1
062E9ED9: e906fbffff jmp 0x62e99e4
062E9EDE: c645b801 mov byte ptr [rbp - 0x48], 1
062E9EE2: e993fbffff jmp 0x62e9a7a
062E9EE7: c645b801 mov byte ptr [rbp - 0x48], 1
062E9EEB: e9e4fcffff jmp 0x62e9bd4
062E9EF0: c645b801 mov byte ptr [rbp - 0x48], 1
062E9EF4: e96cfdffff jmp 0x62e9c65
062E9EF9: c645b801 mov byte ptr [rbp - 0x48], 1
062E9EFD: e91afeffff jmp 0x62e9d1c
062E9F02: c645b801 mov byte ptr [rbp - 0x48], 1
062E9F06: e9ddfeffff jmp 0x62e9de8
062E9F0B: c645b801 mov byte ptr [rbp - 0x48], 1
062E9F0F: e965ffffff jmp 0x62e9e79
