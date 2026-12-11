012DE6D0: 55 push rbp
012DE6D1: 4889e5 mov rbp, rsp
012DE6D4: 4157 push r15
012DE6D6: 4156 push r14
012DE6D8: 4155 push r13
012DE6DA: 4154 push r12
012DE6DC: 53 push rbx
012DE6DD: 4883ec28 sub rsp, 0x28
012DE6E1: 4c894dc8 mov qword ptr [rbp - 0x38], r9
012DE6E5: 448945d4 mov dword ptr [rbp - 0x2c], r8d
012DE6E9: 4889cb mov rbx, rcx
012DE6EC: 4989d7 mov r15, rdx
012DE6EF: 4989f4 mov r12, rsi
012DE6F2: 4989fd mov r13, rdi
012DE6F5: e8b6020000 call 0x12de9b0
012DE6FA: c5f96e4338 vmovd xmm0, dword ptr [rbx + 0x38]
012DE6FF: c4e279180dd4bb9908 vbroadcastss xmm1, dword ptr [rip + 0x899bbd4]
012DE708: 48833db0b5100900 cmp qword ptr [rip + 0x910b5b0], 0
012DE710: c4e27933c0 vpmovzxwd xmm0, xmm0
012DE715: c5f85bc0 vcvtdq2ps xmm0, xmm0
012DE719: c5f05ec0 vdivps xmm0, xmm1, xmm0
012DE71D: c5fa7ec0 vmovq xmm0, xmm0
012DE721: c4c17a7f442440 vmovdqu xmmword ptr [r12 + 0x40], xmm0
012DE728: 0f85f8000000 jne 0x12de826
012DE72E: 64488b042500000000 mov rax, qword ptr fs:[0]
012DE737: 4c8bb0d8ffffff mov r14, qword ptr [rax - 0x28]
012DE73E: 4d85f6 test r14, r14
012DE741: 0f8489000000 je 0x12de7d0
012DE747: 4885db test rbx, rbx
012DE74A: 0f8480000000 je 0x12de7d0
012DE750: 833da9ffc20a02 cmp dword ptr [rip + 0xac2ffa9], 2
012DE757: 7577 jne 0x12de7d0
012DE759: 8b0d89ffc20a mov ecx, dword ptr [rip + 0xac2ff89]
012DE75F: 85c9 test ecx, ecx
012DE761: 746d je 0x12de7d0
012DE763: 488b3576ffc20a mov rsi, qword ptr [rip + 0xac2ff76]
012DE76A: b8ed4f18e2 mov eax, 0xe2184fed
012DE76F: 31d2 xor edx, edx
012DE771: f7f1 div ecx
012DE773: 488b04d6 mov rax, qword ptr [rsi + rdx*8]
012DE777: 4885c0 test rax, rax
012DE77A: 7454 je 0x12de7d0
012DE77C: 8138ed4f18e2 cmp dword ptr [rax], 0xe2184fed
012DE782: 7406 je 0x12de78a
012DE784: 488b4008 mov rax, qword ptr [rax + 8]
012DE788: ebed jmp 0x12de777
012DE78A: 0fb74004 movzx eax, word ptr [rax + 4]
012DE78E: 4885c0 test rax, rax
012DE791: 743d je 0x12de7d0
012DE793: 488b4b28 mov rcx, qword ptr [rbx + 0x28]
012DE797: 89c3 mov ebx, eax
012DE799: c1eb02 shr ebx, 2
012DE79C: 49394cde40 cmp qword ptr [r14 + rbx*8 + 0x40], rcx
012DE7A1: 742d je 0x12de7d0
012DE7A3: 49894cde40 mov qword ptr [r14 + rbx*8 + 0x40], rcx
012DE7A8: 2403 and al, 3
012DE7AA: b901000000 mov ecx, 1
012DE7AF: 4c89f7 mov rdi, r14
012DE7B2: 4889de mov rsi, rbx
012DE7B5: 31d2 xor edx, edx
012DE7B7: c4e2f9f7c1 shlx rax, rcx, rax
012DE7BC: 49094620 or qword ptr [r14 + 0x20], rax
012DE7C0: e80bf964ff call 0x92e0d0
012DE7C5: 6641c7845e006200000000 mov word ptr [r14 + rbx*2 + 0x6200], 0
012DE7D0: 64488b042500000000 mov rax, qword ptr fs:[0]
012DE7D9: 488b1510b7480d mov rdx, qword ptr [rip + 0xd48b710]
012DE7E0: befda0b8d5 mov esi, 0xd5b8a0fd
012DE7E5: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
012DE7EC: e8affcffff call 0x12de4a0
012DE7F1: 0fb60de2e46309 movzx ecx, byte ptr [rip + 0x963e4e2]
012DE7F8: c5f9efc0 vpxor xmm0, xmm0, xmm0
012DE7FC: c5fa7f0424 vmovdqu xmmword ptr [rsp], xmm0
012DE801: 4c89ef mov rdi, r13
012DE804: 4c89e6 mov rsi, r12
012DE807: 4c89fa mov rdx, r15
012DE80A: 448b45d4 mov r8d, dword ptr [rbp - 0x2c]
012DE80E: 4c8b4dc8 mov r9, qword ptr [rbp - 0x38]
012DE812: e839000000 call 0x12de850
012DE817: 4883c428 add rsp, 0x28
012DE81B: 5b pop rbx
012DE81C: 415c pop r12
012DE81E: 415d pop r13
012DE820: 415e pop r14
012DE822: 415f pop r15
012DE824: 5d pop rbp
012DE825: c3 ret
012DE826: e8d517d2fe call 0
012DE82B: 64488b042500000000 mov rax, qword ptr fs:[0]
012DE834: beed4f18e2 mov esi, 0xe2184fed
012DE839: 4889da mov rdx, rbx
012DE83C: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
012DE843: e81806fc04 call 0x629ee60
012DE848: e8b317d2fe call 0
012DE84D: eb81 jmp 0x12de7d0
