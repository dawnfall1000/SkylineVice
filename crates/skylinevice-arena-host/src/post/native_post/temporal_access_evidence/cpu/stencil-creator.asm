0386A0E0: 55 push rbp
0386A0E1: 4889e5 mov rbp, rsp
0386A0E4: 4157 push r15
0386A0E6: 4156 push r14
0386A0E8: 4155 push r13
0386A0EA: 4154 push r12
0386A0EC: 53 push rbx
0386A0ED: 4883ec58 sub rsp, 0x58
0386A0F1: 488b05b0feb706 mov rax, qword ptr [rip + 0x6b7feb0]
0386A0F8: 4989fe mov r14, rdi
0386A0FB: 488b00 mov rax, qword ptr [rax]
0386A0FE: 488945d0 mov qword ptr [rbp - 0x30], rax
0386A102: e8e9300000 call 0x386d1f0
0386A107: 4c89f7 mov rdi, r14
0386A10A: 89c3 mov ebx, eax
0386A10C: e82f300000 call 0x386d140
0386A111: 8b0d4952e909 mov ecx, dword ptr [rip + 0x9e95249]
0386A117: 488b350252e909 mov rsi, qword ptr [rip + 0x9e95202]
0386A11E: 4c8d65a2 lea r12, [rbp - 0x5e]
0386A122: 41b713 mov r15b, 0x13
0386A125: 4c8d75b0 lea r14, [rbp - 0x50]
0386A129: c5f857c0 vxorps xmm0, xmm0, xmm0
0386A12D: 895d8c mov dword ptr [rbp - 0x74], ebx
0386A130: 894590 mov dword ptr [rbp - 0x70], eax
0386A133: 6641891c24 mov word ptr [r12], bx
0386A138: 664189442402 mov word ptr [r12 + 2], ax
0386A13E: 6641c74424040100 mov word ptr [r12 + 4], 1
0386A146: 41c644240a01 mov byte ptr [r12 + 0xa], 1
0386A14C: 41c7442406011cff00 mov dword ptr [r12 + 6], 0xff1c01
0386A155: 6641c744240b0000 mov word ptr [r12 + 0xb], 0
0386A15D: 45887c240d mov byte ptr [r12 + 0xd], r15b
0386A162: c4c1781106 vmovups xmmword ptr [r14], xmm0
0386A167: 894d84 mov dword ptr [rbp - 0x7c], ecx
0386A16A: 8b0df451e909 mov ecx, dword ptr [rip + 0x9e951f4]
0386A170: 894d88 mov dword ptr [rbp - 0x78], ecx
0386A173: 4883ec08 sub rsp, 8
0386A177: 41bd01000000 mov r13d, 1
0386A17D: 31db xor ebx, ebx
0386A17F: b8a8000000 mov eax, 0xa8
0386A184: bf83009200 mov edi, 0x920083
0386A189: 4c89e2 mov rdx, r12
0386A18C: 4c89f1 mov rcx, r14
0386A18F: 41b801000000 mov r8d, 1
0386A195: 4531c9 xor r9d, r9d
0386A198: 53 push rbx
0386A199: 53 push rbx
0386A19A: 50 push rax
0386A19B: e8f0040000 call 0x386a690
0386A1A0: 4883c420 add rsp, 0x20
0386A1A4: 488b35f57a6608 mov rsi, qword ptr [rip + 0x8667af5]
0386A1AB: 4889c7 mov rdi, rax
0386A1AE: 4889056b51e909 mov qword ptr [rip + 0x9e9516b], rax
0386A1B5: e846f535fe call 0x1bc9700
0386A1BA: 488b35673b7008 mov rsi, qword ptr [rip + 0x8703b67]
0386A1C1: 41c644240731 mov byte ptr [r12 + 7], 0x31
0386A1C7: c5f857c0 vxorps xmm0, xmm0, xmm0
0386A1CB: 488905ce7a6608 mov qword ptr [rip + 0x8667ace], rax
0386A1D2: 45887c240d mov byte ptr [r12 + 0xd], r15b
0386A1D7: c4c1781106 vmovups xmmword ptr [r14], xmm0
0386A1DC: 4883ec08 sub rsp, 8
0386A1E0: bf8300aa00 mov edi, 0xaa0083
0386A1E5: 4c89e2 mov rdx, r12
0386A1E8: 4c89f1 mov rcx, r14
0386A1EB: 41b801000000 mov r8d, 1
0386A1F1: 4531c9 xor r9d, r9d
0386A1F4: 53 push rbx
0386A1F5: 53 push rbx
0386A1F6: b8a8000000 mov eax, 0xa8
0386A1FB: 50 push rax
0386A1FC: e88f040000 call 0x386a690
0386A201: 4883c420 add rsp, 0x20
0386A205: 488b359c7a6608 mov rsi, qword ptr [rip + 0x8667a9c]
0386A20C: 4889c7 mov rdi, rax
0386A20F: 488905123b7008 mov qword ptr [rip + 0x8703b12], rax
0386A216: e8e5f435fe call 0x1bc9700
0386A21B: 488b358e7a6608 mov rsi, qword ptr [rip + 0x8667a8e]
0386A222: 41c64424071c mov byte ptr [r12 + 7], 0x1c
0386A228: c5f857c0 vxorps xmm0, xmm0, xmm0
0386A22C: 488905757a6608 mov qword ptr [rip + 0x8667a75], rax
0386A233: 45887c240d mov byte ptr [r12 + 0xd], r15b
0386A238: c4c1781106 vmovups xmmword ptr [r14], xmm0
0386A23D: 4883ec08 sub rsp, 8
0386A241: 488d4db0 lea rcx, [rbp - 0x50]
0386A245: bf83008400 mov edi, 0x840083
0386A24A: 4c89e2 mov rdx, r12
0386A24D: 41b801000000 mov r8d, 1
0386A253: 4531c9 xor r9d, r9d
0386A256: 53 push rbx
0386A257: 53 push rbx
0386A258: b8a8000000 mov eax, 0xa8
0386A25D: 50 push rax
0386A25E: e82d040000 call 0x386a690
0386A263: 4883c420 add rsp, 0x20
0386A267: 488b354a7a6608 mov rsi, qword ptr [rip + 0x8667a4a]
0386A26E: 4889c7 mov rdi, rax
0386A271: 488905387a6608 mov qword ptr [rip + 0x8667a38], rax
0386A278: e883f435fe call 0x1bc9700
0386A27D: 4531ff xor r15d, r15d
0386A280: 488905317a6608 mov qword ptr [rip + 0x8667a31], rax
0386A287: c4e212f7458c sarx eax, dword ptr [rbp - 0x74], r13d
0386A28D: c4e212f74d90 sarx ecx, dword ptr [rbp - 0x70], r13d
0386A293: 488d1d267a6608 lea rbx, [rip + 0x8667a26]
0386A29A: c5f857c0 vxorps xmm0, xmm0, xmm0
0386A29E: c5f81145b0 vmovups xmmword ptr [rbp - 0x50], xmm0
0386A2A3: 498b341f mov rsi, qword ptr [r15 + rbx]
0386A2A7: 66894594 mov word ptr [rbp - 0x6c], ax
0386A2AB: 66894d96 mov word ptr [rbp - 0x6a], cx
0386A2AF: 66c745980100 mov word ptr [rbp - 0x68], 1
0386A2B5: c6459e01 mov byte ptr [rbp - 0x62], 1
0386A2B9: c7459a011cff00 mov dword ptr [rbp - 0x66], 0xff1c01
0386A2C0: 66c7459f0000 mov word ptr [rbp - 0x61], 0
0386A2C6: c645a110 mov byte ptr [rbp - 0x5f], 0x10
0386A2CA: 4883ec08 sub rsp, 8
0386A2CE: 4c8d75b0 lea r14, [rbp - 0x50]
0386A2D2: 4531e4 xor r12d, r12d
0386A2D5: bf83008400 mov edi, 0x840083
0386A2DA: 488d5594 lea rdx, [rbp - 0x6c]
0386A2DE: 41b801000000 mov r8d, 1
0386A2E4: 4531c9 xor r9d, r9d
0386A2E7: 4c89f1 mov rcx, r14
0386A2EA: 4154 push r12
0386A2EC: 4154 push r12
0386A2EE: b8a8000000 mov eax, 0xa8
0386A2F3: 50 push rax
0386A2F4: e897030000 call 0x386a690
0386A2F9: 4883c420 add rsp, 0x20
0386A2FD: 4989041f mov qword ptr [r15 + rbx], rax
0386A301: 488d1de8796608 lea rbx, [rip + 0x86679e8]
0386A308: 4889c7 mov rdi, rax
0386A30B: 498b341f mov rsi, qword ptr [r15 + rbx]
0386A30F: e8ecf335fe call 0x1bc9700
0386A314: 4989041f mov qword ptr [r15 + rbx], rax
0386A318: 488d1d017a6608 lea rbx, [rip + 0x8667a01]
0386A31F: c5f857c0 vxorps xmm0, xmm0, xmm0
0386A323: c6459b31 mov byte ptr [rbp - 0x65], 0x31
0386A327: c5f81145b0 vmovups xmmword ptr [rbp - 0x50], xmm0
0386A32C: 498b341f mov rsi, qword ptr [r15 + rbx]
0386A330: 4883ec08 sub rsp, 8
0386A334: bf83008400 mov edi, 0x840083
0386A339: 488d5594 lea rdx, [rbp - 0x6c]
0386A33D: 4c89f1 mov rcx, r14
0386A340: 41b801000000 mov r8d, 1
0386A346: 4531c9 xor r9d, r9d
0386A349: 4154 push r12
0386A34B: 4154 push r12
0386A34D: b8a8000000 mov eax, 0xa8
0386A352: 50 push rax
0386A353: e838030000 call 0x386a690
0386A358: 4883c420 add rsp, 0x20
0386A35C: 4989041f mov qword ptr [r15 + rbx], rax
0386A360: 488d1de9796608 lea rbx, [rip + 0x86679e9]
0386A367: 4889c7 mov rdi, rax
0386A36A: 498b341f mov rsi, qword ptr [r15 + rbx]
0386A36E: e88df335fe call 0x1bc9700
0386A373: 4989041f mov qword ptr [r15 + rbx], rax
0386A377: 488d1d027a6608 lea rbx, [rip + 0x8667a02]
0386A37E: c5f857c0 vxorps xmm0, xmm0, xmm0
0386A382: c6459b36 mov byte ptr [rbp - 0x65], 0x36
0386A386: c5f81145b0 vmovups xmmword ptr [rbp - 0x50], xmm0
0386A38B: 498b341f mov rsi, qword ptr [r15 + rbx]
0386A38F: 4883ec08 sub rsp, 8
0386A393: bf83008400 mov edi, 0x840083
0386A398: 488d5594 lea rdx, [rbp - 0x6c]
0386A39C: 4c89f1 mov rcx, r14
0386A39F: 41b801000000 mov r8d, 1
0386A3A5: 4531c9 xor r9d, r9d
0386A3A8: 4154 push r12
0386A3AA: 4154 push r12
0386A3AC: b8a8000000 mov eax, 0xa8
0386A3B1: 50 push rax
0386A3B2: e8d9020000 call 0x386a690
0386A3B7: 4883c420 add rsp, 0x20
0386A3BB: 4989041f mov qword ptr [r15 + rbx], rax
0386A3BF: 488d1dea796608 lea rbx, [rip + 0x86679ea]
0386A3C6: 4889c7 mov rdi, rax
0386A3C9: 498b341f mov rsi, qword ptr [r15 + rbx]
0386A3CD: e82ef335fe call 0x1bc9700
0386A3D2: 4989041f mov qword ptr [r15 + rbx], rax
0386A3D6: 4983c708 add r15, 8
0386A3DA: 41ffc5 inc r13d
0386A3DD: 4983ff28 cmp r15, 0x28
0386A3E1: 0f85a0feffff jne 0x386a287
0386A3E7: 448b7584 mov r14d, dword ptr [rbp - 0x7c]
0386A3EB: 448b6d88 mov r13d, dword ptr [rbp - 0x78]
0386A3EF: 4c8d7da2 lea r15, [rbp - 0x5e]
0386A3F3: 66b80100 mov ax, 1
0386A3F7: 488b35223b7008 mov rsi, qword ptr [rip + 0x8703b22]
0386A3FE: 4c8d65b0 lea r12, [rbp - 0x50]
0386A402: c5f857c0 vxorps xmm0, xmm0, xmm0
0386A406: 31db xor ebx, ebx
0386A408: c4c178110424 vmovups xmmword ptr [r12], xmm0
0386A40E: 66458937 mov word ptr [r15], r14w
0386A412: 6645896f02 mov word ptr [r15 + 2], r13w
0386A417: 6641894704 mov word ptr [r15 + 4], ax
0386A41C: b001 mov al, 1
0386A41E: 4188470a mov byte ptr [r15 + 0xa], al
0386A422: b010 mov al, 0x10
0386A424: 41c74706011cff00 mov dword ptr [r15 + 6], 0xff1c01
0386A42C: 6641895f0b mov word ptr [r15 + 0xb], bx
0386A431: 4188470d mov byte ptr [r15 + 0xd], al
0386A435: 4883ec08 sub rsp, 8
0386A439: b8a8000000 mov eax, 0xa8
0386A43E: 4c89fa mov rdx, r15
0386A441: bf9100ac00 mov edi, 0xac0091
0386A446: 4c89e1 mov rcx, r12
0386A449: 41b801000000 mov r8d, 1
0386A44F: 4531c9 xor r9d, r9d
0386A452: 53 push rbx
0386A453: 53 push rbx
0386A454: 50 push rax
0386A455: e836020000 call 0x386a690
0386A45A: 4883c420 add rsp, 0x20
0386A45E: 488b35c33a7008 mov rsi, qword ptr [rip + 0x8703ac3]
0386A465: 4889c7 mov rdi, rax
0386A468: 488905b13a7008 mov qword ptr [rip + 0x8703ab1], rax
0386A46F: e88cf235fe call 0x1bc9700
0386A474: 488905ad3a7008 mov qword ptr [rip + 0x8703aad], rax
0386A47B: 66b80100 mov ax, 1
0386A47F: 488b35aa3a7008 mov rsi, qword ptr [rip + 0x8703aaa]
0386A486: 66458937 mov word ptr [r15], r14w
0386A48A: 6645896f02 mov word ptr [r15 + 2], r13w
0386A48F: c5f857c0 vxorps xmm0, xmm0, xmm0
0386A493: c4c178110424 vmovups xmmword ptr [r12], xmm0
0386A499: 6641894704 mov word ptr [r15 + 4], ax
0386A49E: b001 mov al, 1
0386A4A0: 4188470a mov byte ptr [r15 + 0xa], al
0386A4A4: b010 mov al, 0x10
0386A4A6: 41c747060131ff00 mov dword ptr [r15 + 6], 0xff3101
0386A4AE: 6641895f0b mov word ptr [r15 + 0xb], bx
0386A4B3: 4188470d mov byte ptr [r15 + 0xd], al
0386A4B7: 4883ec08 sub rsp, 8
0386A4BB: 4c8d65a2 lea r12, [rbp - 0x5e]
0386A4BF: 4c8d7db0 lea r15, [rbp - 0x50]
0386A4C3: bf9100ac00 mov edi, 0xac0091
0386A4C8: 41b801000000 mov r8d, 1
0386A4CE: 4531c9 xor r9d, r9d
0386A4D1: 4c89e2 mov rdx, r12
0386A4D4: 4c89f9 mov rcx, r15
0386A4D7: 53 push rbx
0386A4D8: 53 push rbx
0386A4D9: b8a8000000 mov eax, 0xa8
0386A4DE: 50 push rax
0386A4DF: e8ac010000 call 0x386a690
0386A4E4: 4883c420 add rsp, 0x20
0386A4E8: 488b35493a7008 mov rsi, qword ptr [rip + 0x8703a49]
0386A4EF: 4889c7 mov rdi, rax
0386A4F2: 488905373a7008 mov qword ptr [rip + 0x8703a37], rax
0386A4F9: e802f235fe call 0x1bc9700
0386A4FE: 448b758c mov r14d, dword ptr [rbp - 0x74]
0386A502: 448b6d90 mov r13d, dword ptr [rbp - 0x70]
0386A506: 488b351b4ee909 mov rsi, qword ptr [rip + 0x9e94e1b]
0386A50D: 488905243a7008 mov qword ptr [rip + 0x8703a24], rax
0386A514: 66b80100 mov ax, 1
0386A518: b101 mov cl, 1
0386A51A: 488d55a2 lea rdx, [rbp - 0x5e]
0386A51E: bf8300ac00 mov edi, 0xac0083
0386A523: 41b800010000 mov r8d, 0x100
0386A529: 49891f mov qword ptr [r15], rbx
0386A52C: 6645893424 mov word ptr [r12], r14w
0386A531: 6645896c2402 mov word ptr [r12 + 2], r13w
0386A537: 664189442404 mov word ptr [r12 + 4], ax
0386A53D: 41884c240a mov byte ptr [r12 + 0xa], cl
0386A542: 4c89f9 mov rcx, r15
0386A545: 41c74424060114ff00 mov dword ptr [r12 + 6], 0xff1401
0386A54E: 6641c744240b0101 mov word ptr [r12 + 0xb], 0x101
0386A556: 41c644240d02 mov byte ptr [r12 + 0xd], 2
0386A55C: e8ef000000 call 0x386a650
0386A561: c5f81005f7662406 vmovups xmm0, xmmword ptr [rip + 0x62466f7]
0386A569: 488b15d0397008 mov rdx, qword ptr [rip + 0x87039d0]
0386A570: 4489f3 mov ebx, r14d
0386A573: 48b90000000002001400 movabs rcx, 0x14000200000000
0386A57D: 4589ee mov r14d, r13d
0386A580: 488905a14de909 mov qword ptr [rip + 0x9e94da1], rax
0386A587: c4c1781107 vmovups xmmword ptr [r15], xmm0
0386A58C: 41c74710ff0f0000 mov dword ptr [r15 + 0x10], 0xfff
0386A594: 49894f14 mov qword ptr [r15 + 0x14], rcx
0386A598: 4885c0 test rax, rax
0386A59B: 0f849c000000 je 0x386a63d
0386A5A1: 488b7808 mov rdi, qword ptr [rax + 8]
0386A5A5: 4c89fe mov rsi, r15
0386A5A8: e8e3fe35fe call 0x1bca490
0386A5AD: 488b3594377008 mov rsi, qword ptr [rip + 0x8703794]
0386A5B4: 488d55a2 lea rdx, [rbp - 0x5e]
0386A5B8: c5f857c0 vxorps xmm0, xmm0, xmm0
0386A5BC: 4889057d397008 mov qword ptr [rip + 0x870397d], rax
0386A5C3: c4c1781107 vmovups xmmword ptr [r15], xmm0
0386A5C8: 66891a mov word ptr [rdx], bx
0386A5CB: 6644897202 mov word ptr [rdx + 2], r14w
0386A5D0: 66c742040100 mov word ptr [rdx + 4], 1
0386A5D6: c6420a01 mov byte ptr [rdx + 0xa], 1
0386A5DA: c74206013dff00 mov dword ptr [rdx + 6], 0xff3d01
0386A5E1: 66c7420b0000 mov word ptr [rdx + 0xb], 0
0386A5E7: c6420d00 mov byte ptr [rdx + 0xd], 0
0386A5EB: 4883ec08 sub rsp, 8
0386A5EF: 488d4db0 lea rcx, [rbp - 0x50]
0386A5F3: bf83008400 mov edi, 0x840083
0386A5F8: 41b801000000 mov r8d, 1
0386A5FE: 4531c9 xor r9d, r9d
0386A601: 6a00 push 0
0386A603: 6a00 push 0
0386A605: 6a28 push 0x28
0386A607: e884000000 call 0x386a690
0386A60C: 4883c420 add rsp, 0x20
0386A610: 488b0d91f9b706 mov rcx, qword ptr [rip + 0x6b7f991]
0386A617: 4889052a377008 mov qword ptr [rip + 0x870372a], rax
0386A61E: 488b01 mov rax, qword ptr [rcx]
0386A621: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
0386A625: 750f jne 0x386a636
0386A627: 4883c458 add rsp, 0x58
0386A62B: 5b pop rbx
0386A62C: 415c pop r12
0386A62E: 415d pop r13
0386A630: 415e pop r14
0386A632: 415f pop r15
0386A634: 5d pop rbp
0386A635: c3 ret
0386A636: e8c5e36f05 call 0x8f68a00
0386A63B: 0f0b ud2
0386A63D: cd41 int 0x41
0386A63F: e95dffffff jmp 0x386a5a1
