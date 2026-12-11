062C5990: 55 push rbp
062C5991: 4889e5 mov rbp, rsp
062C5994: 4157 push r15
062C5996: 4156 push r14
062C5998: 4154 push r12
062C599A: 53 push rbx
062C599B: 48833d1d43120400 cmp qword ptr [rip + 0x412431d], 0
062C59A3: 4989fe mov r14, rdi
062C59A6: 7405 je 0x62c59ad
062C59A8: e853a6d3f9 call 0
062C59AD: 64488b042500000000 mov rax, qword ptr fs:[0]
062C59B6: 8b0df4514307 mov ecx, dword ptr [rip + 0x74351f4]
062C59BC: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
062C59C3: 3b0d97994307 cmp ecx, dword ptr [rip + 0x7439997]
062C59C9: 7576 jne 0x62c5a41
062C59CB: 8b0593994307 mov eax, dword ptr [rip + 0x7439993]
062C59D1: 3905dd514307 cmp dword ptr [rip + 0x74351dd], eax
062C59D7: 7568 jne 0x62c5a41
062C59D9: 498b4670 mov rax, qword ptr [r14 + 0x70]
062C59DD: 488b5008 mov rdx, qword ptr [rax + 8]
062C59E1: 4885d2 test rdx, rdx
062C59E4: 0f845c010000 je 0x62c5b46
062C59EA: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062C59EE: ffc9 dec ecx
062C59F0: 663b0d59624f08 cmp cx, word ptr [rip + 0x84f6259]
062C59F7: 0f8349010000 jae 0x62c5b46
062C59FD: 8b481c mov ecx, dword ptr [rax + 0x1c]
062C5A00: 8b7018 mov esi, dword ptr [rax + 0x18]
062C5A03: 4889df mov rdi, rbx
062C5A06: 41b883000000 mov r8d, 0x83
062C5A0C: c6832421010001 mov byte ptr [rbx + 0x12124], 1
062C5A13: 4531e4 xor r12d, r12d
062C5A16: 48c1e120 shl rcx, 0x20
062C5A1A: 4809f1 or rcx, rsi
062C5A1D: 31f6 xor esi, esi
062C5A1F: e86c9ef7f9 call 0x23f890
062C5A24: 498b4670 mov rax, qword ptr [r14 + 0x70]
062C5A28: 488b5008 mov rdx, qword ptr [rax + 8]
062C5A2C: 0fb70511d71005 movzx eax, word ptr [rip + 0x510d711]
062C5A33: 4885d2 test rdx, rdx
062C5A36: 0f8511010000 jne 0x62c5b4d
062C5A3C: e910010000 jmp 0x62c5b51
062C5A41: 488b0538d71005 mov rax, qword ptr [rip + 0x510d738]
062C5A48: 488b5008 mov rdx, qword ptr [rax + 8]
062C5A4C: 4885d2 test rdx, rdx
062C5A4F: 744f je 0x62c5aa0
062C5A51: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062C5A55: ffc9 dec ecx
062C5A57: 663b0df2614f08 cmp cx, word ptr [rip + 0x84f61f2]
062C5A5E: 7340 jae 0x62c5aa0
062C5A60: 8b481c mov ecx, dword ptr [rax + 0x1c]
062C5A63: 8b7018 mov esi, dword ptr [rax + 0x18]
062C5A66: 4889df mov rdi, rbx
062C5A69: 41b883000000 mov r8d, 0x83
062C5A6F: c6832421010001 mov byte ptr [rbx + 0x12124], 1
062C5A76: 4531ff xor r15d, r15d
062C5A79: 48c1e120 shl rcx, 0x20
062C5A7D: 4809f1 or rcx, rsi
062C5A80: 31f6 xor esi, esi
062C5A82: e8099ef7f9 call 0x23f890
062C5A87: 488b05f2d61005 mov rax, qword ptr [rip + 0x510d6f2]
062C5A8E: 488b5008 mov rdx, qword ptr [rax + 8]
062C5A92: 0fb705abd61005 movzx eax, word ptr [rip + 0x510d6ab]
062C5A99: 4885d2 test rdx, rdx
062C5A9C: 7509 jne 0x62c5aa7
062C5A9E: eb0b jmp 0x62c5aab
062C5AA0: 0fb7059dd61005 movzx eax, word ptr [rip + 0x510d69d]
062C5AA7: 4c8b7a28 mov r15, qword ptr [rdx + 0x28]
062C5AAB: 6685c0 test ax, ax
062C5AAE: 743c je 0x62c5aec
062C5AB0: 440fb7f0 movzx r14d, ax
062C5AB4: 41c1ee02 shr r14d, 2
062C5AB8: 4e397cf340 cmp qword ptr [rbx + r14*8 + 0x40], r15
062C5ABD: 742d je 0x62c5aec
062C5ABF: 2403 and al, 3
062C5AC1: b901000000 mov ecx, 1
062C5AC6: 4e897cf340 mov qword ptr [rbx + r14*8 + 0x40], r15
062C5ACB: 4889df mov rdi, rbx
062C5ACE: 4c89f6 mov rsi, r14
062C5AD1: 31d2 xor edx, edx
062C5AD3: c4e2f9f7c1 shlx rax, rcx, rax
062C5AD8: 48094320 or qword ptr [rbx + 0x20], rax
062C5ADC: e8ef8566fa call 0x92e0d0
062C5AE1: 6642c78473006200000000 mov word ptr [rbx + r14*2 + 0x6200], 0
062C5AEC: 488b059dd61005 mov rax, qword ptr [rip + 0x510d69d]
062C5AF3: 488b5008 mov rdx, qword ptr [rax + 8]
062C5AF7: 4885d2 test rdx, rdx
062C5AFA: 0f84f1000000 je 0x62c5bf1
062C5B00: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062C5B04: ffc9 dec ecx
062C5B06: 663b0d43614f08 cmp cx, word ptr [rip + 0x84f6143]
062C5B0D: 0f83de000000 jae 0x62c5bf1
062C5B13: 8b481c mov ecx, dword ptr [rax + 0x1c]
062C5B16: 8b7018 mov esi, dword ptr [rax + 0x18]
062C5B19: 4889df mov rdi, rbx
062C5B1C: 41b883000000 mov r8d, 0x83
062C5B22: c6832421010001 mov byte ptr [rbx + 0x12124], 1
062C5B29: 4531ff xor r15d, r15d
062C5B2C: 48c1e120 shl rcx, 0x20
062C5B30: 4809f1 or rcx, rsi
062C5B33: 31f6 xor esi, esi
062C5B35: e8569df7f9 call 0x23f890
062C5B3A: 488b054fd61005 mov rax, qword ptr [rip + 0x510d64f]
062C5B41: e999000000 jmp 0x62c5bdf
062C5B46: 0fb705f7d51005 movzx eax, word ptr [rip + 0x510d5f7]
062C5B4D: 4c8b6228 mov r12, qword ptr [rdx + 0x28]
062C5B51: 6685c0 test ax, ax
062C5B54: 743c je 0x62c5b92
062C5B56: 440fb7f8 movzx r15d, ax
062C5B5A: 41c1ef02 shr r15d, 2
062C5B5E: 4e3964fb40 cmp qword ptr [rbx + r15*8 + 0x40], r12
062C5B63: 742d je 0x62c5b92
062C5B65: 2403 and al, 3
062C5B67: b901000000 mov ecx, 1
062C5B6C: 4e8964fb40 mov qword ptr [rbx + r15*8 + 0x40], r12
062C5B71: 4889df mov rdi, rbx
062C5B74: 4c89fe mov rsi, r15
062C5B77: 31d2 xor edx, edx
062C5B79: c4e2f9f7c1 shlx rax, rcx, rax
062C5B7E: 48094320 or qword ptr [rbx + 0x20], rax
062C5B82: e8498566fa call 0x92e0d0
062C5B87: 6642c7847b006200000000 mov word ptr [rbx + r15*2 + 0x6200], 0
062C5B92: 498b8688000000 mov rax, qword ptr [r14 + 0x88]
062C5B99: 488b5008 mov rdx, qword ptr [rax + 8]
062C5B9D: 4885d2 test rdx, rdx
062C5BA0: 744f je 0x62c5bf1
062C5BA2: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062C5BA6: ffc9 dec ecx
062C5BA8: 663b0da1604f08 cmp cx, word ptr [rip + 0x84f60a1]
062C5BAF: 7340 jae 0x62c5bf1
062C5BB1: 8b481c mov ecx, dword ptr [rax + 0x1c]
062C5BB4: 8b7018 mov esi, dword ptr [rax + 0x18]
062C5BB7: 4889df mov rdi, rbx
062C5BBA: 41b883000000 mov r8d, 0x83
062C5BC0: c6832421010001 mov byte ptr [rbx + 0x12124], 1
062C5BC7: 4531ff xor r15d, r15d
062C5BCA: 48c1e120 shl rcx, 0x20
062C5BCE: 4809f1 or rcx, rsi
062C5BD1: 31f6 xor esi, esi
062C5BD3: e8b89cf7f9 call 0x23f890
062C5BD8: 498b8688000000 mov rax, qword ptr [r14 + 0x88]
062C5BDF: 488b5008 mov rdx, qword ptr [rax + 8]
062C5BE3: 0fb70564d51005 movzx eax, word ptr [rip + 0x510d564]
062C5BEA: 4885d2 test rdx, rdx
062C5BED: 7509 jne 0x62c5bf8
062C5BEF: eb0b jmp 0x62c5bfc
062C5BF1: 0fb70556d51005 movzx eax, word ptr [rip + 0x510d556]
062C5BF8: 4c8b7a28 mov r15, qword ptr [rdx + 0x28]
062C5BFC: 6685c0 test ax, ax
062C5BFF: 743c je 0x62c5c3d
062C5C01: 440fb7f0 movzx r14d, ax
062C5C05: 41c1ee02 shr r14d, 2
062C5C09: 4e397cf340 cmp qword ptr [rbx + r14*8 + 0x40], r15
062C5C0E: 742d je 0x62c5c3d
062C5C10: 2403 and al, 3
062C5C12: b901000000 mov ecx, 1
062C5C17: 4e897cf340 mov qword ptr [rbx + r14*8 + 0x40], r15
062C5C1C: 4889df mov rdi, rbx
062C5C1F: 4c89f6 mov rsi, r14
062C5C22: 31d2 xor edx, edx
062C5C24: c4e2f9f7c1 shlx rax, rcx, rax
062C5C29: 48094320 or qword ptr [rbx + 0x20], rax
062C5C2D: e89e8466fa call 0x92e0d0
062C5C32: 6642c78473006200000000 mov word ptr [rbx + r14*2 + 0x6200], 0
062C5C3D: 488b0524d51005 mov rax, qword ptr [rip + 0x510d524]
062C5C44: 488b5008 mov rdx, qword ptr [rax + 8]
062C5C48: 4885d2 test rdx, rdx
062C5C4B: 743e je 0x62c5c8b
062C5C4D: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062C5C51: ffc9 dec ecx
062C5C53: 663b0df65f4f08 cmp cx, word ptr [rip + 0x84f5ff6]
062C5C5A: 732f jae 0x62c5c8b
062C5C5C: 0fb74816 movzx ecx, word ptr [rax + 0x16]
062C5C60: 8b7012 mov esi, dword ptr [rax + 0x12]
062C5C63: 4889df mov rdi, rbx
062C5C66: 41b885000000 mov r8d, 0x85
062C5C6C: c6832421010001 mov byte ptr [rbx + 0x12124], 1
062C5C73: 48c1e120 shl rcx, 0x20
062C5C77: 4809f1 or rcx, rsi
062C5C7A: be01000000 mov esi, 1
062C5C7F: e80c9cf7f9 call 0x23f890
062C5C84: 488b05ddd41005 mov rax, qword ptr [rip + 0x510d4dd]
062C5C8B: 0fb70db8d41005 movzx ecx, word ptr [rip + 0x510d4b8]
062C5C92: 4885c9 test rcx, rcx
062C5C95: 7428 je 0x62c5cbf
062C5C97: 89ca mov edx, ecx
062C5C99: c1ea02 shr edx, 2
062C5C9C: 483984d3c0390000 cmp qword ptr [rbx + rdx*8 + 0x39c0], rax
062C5CA4: 7419 je 0x62c5cbf
062C5CA6: 488984d3c0390000 mov qword ptr [rbx + rdx*8 + 0x39c0], rax
062C5CAE: 80e103 and cl, 3
062C5CB1: b810000000 mov eax, 0x10
062C5CB6: c4e2f1f7c0 shlx rax, rax, rcx
062C5CBB: 48094320 or qword ptr [rbx + 0x20], rax
062C5CBF: 488b05b2d41005 mov rax, qword ptr [rip + 0x510d4b2]
062C5CC6: 488b5008 mov rdx, qword ptr [rax + 8]
062C5CCA: 4885d2 test rdx, rdx
062C5CCD: 743e je 0x62c5d0d
062C5CCF: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062C5CD3: ffc9 dec ecx
062C5CD5: 663b0d745f4f08 cmp cx, word ptr [rip + 0x84f5f74]
062C5CDC: 732f jae 0x62c5d0d
062C5CDE: 0fb74816 movzx ecx, word ptr [rax + 0x16]
062C5CE2: 8b7012 mov esi, dword ptr [rax + 0x12]
062C5CE5: 4889df mov rdi, rbx
062C5CE8: 41b885000000 mov r8d, 0x85
062C5CEE: c6832421010001 mov byte ptr [rbx + 0x12124], 1
062C5CF5: 48c1e120 shl rcx, 0x20
062C5CF9: 4809f1 or rcx, rsi
062C5CFC: be01000000 mov esi, 1
062C5D01: e88a9bf7f9 call 0x23f890
062C5D06: 488b056bd41005 mov rax, qword ptr [rip + 0x510d46b]
062C5D0D: 0fb70d40d41005 movzx ecx, word ptr [rip + 0x510d440]
062C5D14: 4885c9 test rcx, rcx
062C5D17: 7428 je 0x62c5d41
062C5D19: 89ca mov edx, ecx
062C5D1B: c1ea02 shr edx, 2
062C5D1E: 483984d3c0390000 cmp qword ptr [rbx + rdx*8 + 0x39c0], rax
062C5D26: 7419 je 0x62c5d41
062C5D28: 488984d3c0390000 mov qword ptr [rbx + rdx*8 + 0x39c0], rax
062C5D30: 80e103 and cl, 3
062C5D33: b810000000 mov eax, 0x10
062C5D38: c4e2f1f7c0 shlx rax, rax, rcx
062C5D3D: 48094320 or qword ptr [rbx + 0x20], rax
062C5D41: 5b pop rbx
062C5D42: 415c pop r12
062C5D44: 415e pop r14
062C5D46: 415f pop r15
062C5D48: 5d pop rbp
062C5D49: c3 ret
