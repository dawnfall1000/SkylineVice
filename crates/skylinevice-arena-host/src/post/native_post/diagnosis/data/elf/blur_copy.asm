062A0E40: 55 push rbp
062A0E41: 4889e5 mov rbp, rsp
062A0E44: 4157 push r15
062A0E46: 4156 push r14
062A0E48: 4155 push r13
062A0E4A: 4154 push r12
062A0E4C: 53 push rbx
062A0E4D: 50 push rax
062A0E4E: 4989cc mov r12, rcx
062A0E51: 488b4a30 mov rcx, qword ptr [rdx + 0x30]
062A0E55: 4c89c3 mov rbx, r8
062A0E58: 4989d5 mov r13, rdx
062A0E5B: 4989f6 mov r14, rsi
062A0E5E: 4989ff mov r15, rdi
062A0E61: 4889c8 mov rax, rcx
062A0E64: 4885c9 test rcx, rcx
062A0E67: 7504 jne 0x62a0e6d
062A0E69: 498b4500 mov rax, qword ptr [r13]
062A0E6D: 488b5008 mov rdx, qword ptr [rax + 8]
062A0E71: 4885d2 test rdx, rdx
062A0E74: 7438 je 0x62a0eae
062A0E76: 0fb77212 movzx esi, word ptr [rdx + 0x12]
062A0E7A: ffce dec esi
062A0E7C: 663b35cdad5108 cmp si, word ptr [rip + 0x851adcd]
062A0E83: 7329 jae 0x62a0eae
062A0E85: 8b481c mov ecx, dword ptr [rax + 0x1c]
062A0E88: 8b7018 mov esi, dword ptr [rax + 0x18]
062A0E8B: 4c89f7 mov rdi, r14
062A0E8E: 41b883000000 mov r8d, 0x83
062A0E94: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
062A0E9C: 48c1e120 shl rcx, 0x20
062A0EA0: 4809f1 or rcx, rsi
062A0EA3: 31f6 xor esi, esi
062A0EA5: e8e6e9f9f9 call 0x23f890
062A0EAA: 498b4d30 mov rcx, qword ptr [r13 + 0x30]
062A0EAE: 410fb787a6010000 movzx eax, word ptr [r15 + 0x1a6]
062A0EB6: 4885c9 test rcx, rcx
062A0EB9: 740a je 0x62a0ec5
062A0EBB: 488b4908 mov rcx, qword ptr [rcx + 8]
062A0EBF: 488b4928 mov rcx, qword ptr [rcx + 0x28]
062A0EC3: eb09 jmp 0x62a0ece
062A0EC5: 498b4d10 mov rcx, qword ptr [r13 + 0x10]
062A0EC9: 4885c9 test rcx, rcx
062A0ECC: 7477 je 0x62a0f45
062A0ECE: 4885c0 test rax, rax
062A0ED1: 743b je 0x62a0f0e
062A0ED3: 4189c5 mov r13d, eax
062A0ED6: 41c1ed02 shr r13d, 2
062A0EDA: 4b394cee40 cmp qword ptr [r14 + r13*8 + 0x40], rcx
062A0EDF: 742d je 0x62a0f0e
062A0EE1: 4b894cee40 mov qword ptr [r14 + r13*8 + 0x40], rcx
062A0EE6: 2403 and al, 3
062A0EE8: b901000000 mov ecx, 1
062A0EED: 4c89f7 mov rdi, r14
062A0EF0: 4c89ee mov rsi, r13
062A0EF3: 31d2 xor edx, edx
062A0EF5: c4e2f9f7c1 shlx rax, rcx, rax
062A0EFA: 49094620 or qword ptr [r14 + 0x20], rax
062A0EFE: e8cdd168fa call 0x92e0d0
062A0F03: 6643c7846e006200000000 mov word ptr [r14 + r13*2 + 0x6200], 0
062A0F0E: 498b542430 mov rdx, qword ptr [r12 + 0x30]
062A0F13: 4885d2 test rdx, rdx
062A0F16: 7504 jne 0x62a0f1c
062A0F18: 498b1424 mov rdx, qword ptr [r12]
062A0F1C: 4c89ff mov rdi, r15
062A0F1F: 4c89f6 mov rsi, r14
062A0F22: 31c9 xor ecx, ecx
062A0F24: 41b830000000 mov r8d, 0x30
062A0F2A: 4989d9 mov r9, rbx
062A0F2D: 6a00 push 0
062A0F2F: 6a01 push 1
062A0F31: e84afaffff call 0x62a0980
062A0F36: 4883c418 add rsp, 0x18
062A0F3A: 5b pop rbx
062A0F3B: 415c pop r12
062A0F3D: 415d pop r13
062A0F3F: 415e pop r14
062A0F41: 415f pop r15
062A0F43: 5d pop rbp
062A0F44: c3 ret
062A0F45: 498b4d00 mov rcx, qword ptr [r13]
062A0F49: e96dffffff jmp 0x62a0ebb
