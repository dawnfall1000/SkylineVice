0113C130: 55 push rbp
0113C131: 4889e5 mov rbp, rsp
0113C134: 4157 push r15
0113C136: 4156 push r14
0113C138: 4155 push r13
0113C13A: 4154 push r12
0113C13C: 53 push rbx
0113C13D: 4883ec78 sub rsp, 0x78
0113C141: 4c8b2560de2a09 mov r12, qword ptr [rip + 0x92ade60]
0113C148: 498b0424 mov rax, qword ptr [r12]
0113C14C: 488945d0 mov qword ptr [rbp - 0x30], rax
0113C150: c605c1afc70901 mov byte ptr [rip + 0x9c7afc1], 1
0113C157: 803d9714e70900 cmp byte ptr [rip + 0x9e71497], 0
0113C15E: 8a059014e709 mov al, byte ptr [rip + 0x9e71490]
0113C164: 0f84d6000000 je 0x113c240
0113C16A: a801 test al, 1
0113C16C: 0f8412030000 je 0x113c484
0113C172: 48833de6db2a0900 cmp qword ptr [rip + 0x92adbe6], 0
0113C17A: 7405 je 0x113c181
0113C17C: e87f3eecfe call 0
0113C181: 64488b042500000000 mov rax, qword ptr fs:[0]
0113C18A: c6807aedffff01 mov byte ptr [rax - 0x1286], 1
0113C191: 8b05bd30630d mov eax, dword ptr [rip + 0xd6330bd]
0113C197: a9ffffff7f test eax, 0x7fffffff
0113C19C: 0f8459050000 je 0x113c6fb
0113C1A2: e819a4e207 call 0x8f665c0
0113C1A7: c4e1e32ac0 vcvtsi2sd xmm0, xmm3, rax
0113C1AC: c5fb59054cb4fa0c vmulsd xmm0, xmm0, qword ptr [rip + 0xcfab44c]
0113C1B4: 48bbdb34b6d782de1b43 movabs rbx, 0x431bde82d7b634db
0113C1BE: c4e1fb2cc0 vcvttsd2si rax, xmm0
0113C1C3: c5fb5c05958bb508 vsubsd xmm0, xmm0, qword ptr [rip + 0x8b58b95]
0113C1CB: 4889c1 mov rcx, rax
0113C1CE: 48c1f93f sar rcx, 0x3f
0113C1D2: c4e1fb2cd0 vcvttsd2si rdx, xmm0
0113C1D7: 4821ca and rdx, rcx
0113C1DA: 4809c2 or rdx, rax
0113C1DD: c4e2fbf6c3 mulx rax, rax, rbx
0113C1E2: 48c1e812 shr rax, 0x12
0113C1E6: 2b050014e709 sub eax, dword ptr [rip + 0x9e71400]
0113C1EC: 0f8586000000 jne 0x113c278
0113C1F2: bfe8030000 mov edi, 0x3e8
0113C1F7: e8e4aee207 call 0x8f670e0
0113C1FC: 8b055230630d mov eax, dword ptr [rip + 0xd633052]
0113C202: a9ffffff7f test eax, 0x7fffffff
0113C207: 0f8425040000 je 0x113c632
0113C20D: e8aea3e207 call 0x8f665c0
0113C212: c4e1e32ac0 vcvtsi2sd xmm0, xmm3, rax
0113C217: c5fb5905e1b3fa0c vmulsd xmm0, xmm0, qword ptr [rip + 0xcfab3e1]
0113C21F: c4e1fb2cc0 vcvttsd2si rax, xmm0
0113C224: c5fb5c05348bb508 vsubsd xmm0, xmm0, qword ptr [rip + 0x8b58b34]
0113C22C: 4889c1 mov rcx, rax
0113C22F: 48c1f93f sar rcx, 0x3f
0113C233: c4e1fb2cd0 vcvttsd2si rdx, xmm0
0113C238: 4821ca and rdx, rcx
0113C23B: 4809c2 or rdx, rax
0113C23E: eb9d jmp 0x113c1dd
0113C240: a801 test al, 1
0113C242: 0f843c020000 je 0x113c484
0113C248: 488b3da913e709 mov rdi, qword ptr [rip + 0x9e713a9]
0113C24F: be01000000 mov esi, 1
0113C254: 31db xor ebx, ebx
0113C256: 881d01ae570d mov byte ptr [rip + 0xd57ae01], bl
0113C25C: 881d9213e709 mov byte ptr [rip + 0x9e71392], bl
0113C262: e869b5e207 call 0x8f677d0
0113C267: 381d8713e709 cmp byte ptr [rip + 0x9e71387], bl
0113C26D: 0f85fffeffff jne 0x113c172
0113C273: e90c020000 jmp 0x113c484
0113C278: 89c0 mov eax, eax
0113C27A: c4e1e22ac0 vcvtsi2ss xmm0, xmm3, rax
0113C27F: c5fa118560ffffff vmovss dword ptr [rbp - 0xa0], xmm0
0113C287: e8f4190000 call 0x113dc80
0113C28C: e80f210000 call 0x113e3a0
0113C291: 488d1d18ccc709 lea rbx, [rip + 0x9c7cc18]
0113C298: 4889df mov rdi, rbx
0113C29B: e8e0c2ffff call 0x1138580
0113C2A0: c5fa108560ffffff vmovss xmm0, dword ptr [rbp - 0xa0]
0113C2A8: e8531c0000 call 0x113df00
0113C2AD: 4889df mov rdi, rbx
0113C2B0: e83bc1ffff call 0x11383f0
0113C2B5: 803dfc62c30b00 cmp byte ptr [rip + 0xbc362fc], 0
0113C2BC: 750a jne 0x113c2c8
0113C2BE: e84d1e7100 call 0x184e110
0113C2C3: e8d8abb501 call 0x2c96ea0
0113C2C8: 488b3db9b52a0b mov rdi, qword ptr [rip + 0xb2ab5b9]
0113C2CF: 4885ff test rdi, rdi
0113C2D2: 7461 je 0x113c335
0113C2D4: c5fa108560ffffff vmovss xmm0, dword ptr [rbp - 0xa0]
0113C2DC: e87f8d7dff call 0x915060
0113C2E1: 488b1da0b52a0b mov rbx, qword ptr [rip + 0xb2ab5a0]
0113C2E8: 4c8db3e0010000 lea r14, [rbx + 0x1e0]
0113C2EF: 4c89f7 mov rdi, r14
0113C2F2: e8594decfe call 0x1050
0113C2F7: 4c8dbd70ffffff lea r15, [rbp - 0x90]
0113C2FE: 4c89ff mov rdi, r15
0113C301: 41c7472000000000 mov dword ptr [r15 + 0x20], 0
0113C309: e8221a0000 call 0x113dd30
0113C30E: 4889df mov rdi, rbx
0113C311: 4c89fe mov rsi, r15
0113C314: e8c7d07dff call 0x9193e0
0113C319: 4c89f7 mov rdi, r14
0113C31C: e8df4cecfe call 0x1000
0113C321: c5fa108560ffffff vmovss xmm0, dword ptr [rbp - 0xa0]
0113C329: 488b3d58b52a0b mov rdi, qword ptr [rip + 0xb2ab558]
0113C330: e87b150100 call 0x114d8b0
0113C335: 8a05fd12e709 mov al, byte ptr [rip + 0x9e712fd]
0113C33B: 84c0 test al, al
0113C33D: 0f8493000000 je 0x113c3d6
0113C343: 8a05b7d1e609 mov al, byte ptr [rip + 0x9e6d1b7]
0113C349: 84c0 test al, al
0113C34B: 0f846f030000 je 0x113c6c0
0113C351: 488b1dc031630d mov rbx, qword ptr [rip + 0xd6331c0]
0113C358: c60511c5dc0901 mov byte ptr [rip + 0x9dcc511], 1
0113C35F: 66837b2800 cmp word ptr [rbx + 0x28], 0
0113C364: 747d je 0x113c3e3
0113C366: 4883c318 add rbx, 0x18
0113C36A: 4531f6 xor r14d, r14d
0113C36D: 488b4308 mov rax, qword ptr [rbx + 8]
0113C371: 4489f1 mov ecx, r14d
0113C374: 48c1e104 shl rcx, 4
0113C378: 488b7c0808 mov rdi, qword ptr [rax + rcx + 8]
0113C37D: 488b07 mov rax, qword ptr [rdi]
0113C380: ff5038 call qword ptr [rax + 0x38]
0113C383: 80782202 cmp byte ptr [rax + 0x22], 2
0113C387: 7423 je 0x113c3ac
0113C389: 0fb74310 movzx eax, word ptr [rbx + 0x10]
0113C38D: 41ffc6 inc r14d
0113C390: 4139c6 cmp r14d, eax
0113C393: 7c05 jl 0x113c39a
0113C395: 31db xor ebx, ebx
0113C397: 4531f6 xor r14d, r14d
0113C39A: 4585f6 test r14d, r14d
0113C39D: 0f95c0 setne al
0113C3A0: 4885db test rbx, rbx
0113C3A3: 0f95c1 setne cl
0113C3A6: 08c1 or cl, al
0113C3A8: 75c3 jne 0x113c36d
0113C3AA: eb37 jmp 0x113c3e3
0113C3AC: 488b3d9d39ee09 mov rdi, qword ptr [rip + 0x9ee399d]
0113C3B3: 488db570ffffff lea rsi, [rbp - 0x90]
0113C3BA: 488d058775fa08 lea rax, [rip + 0x8fa7587]
0113C3C1: c7460811000000 mov dword ptr [rsi + 8], 0x11
0113C3C8: 488906 mov qword ptr [rsi], rax
0113C3CB: 66c7460c0100 mov word ptr [rsi + 0xc], 1
0113C3D1: e8ca350000 call 0x113f9a0
0113C3D6: c5fa108560ffffff vmovss xmm0, dword ptr [rbp - 0xa0]
0113C3DE: e85df7ffff call 0x113bb40
0113C3E3: 488d3dc6cac709 lea rdi, [rip + 0x9c7cac6]
0113C3EA: e891c1ffff call 0x1138580
0113C3EF: 8a056bc8020a mov al, byte ptr [rip + 0xa02c86b]
0113C3F5: 89c1 mov ecx, eax
0113C3F7: 80e102 and cl, 2
0113C3FA: d0e9 shr cl, 1
0113C3FC: 84c1 test cl, al
0113C3FE: 0f8597040000 jne 0x113c89b
0113C404: 89c1 mov ecx, eax
0113C406: d0e8 shr al, 1
0113C408: 80f101 xor cl, 1
0113C40B: f6d1 not cl
0113C40D: 08c1 or cl, al
0113C40F: f6c101 test cl, 1
0113C412: 751b jne 0x113c42f
0113C414: 488b0d2dac570d mov rcx, qword ptr [rip + 0xd57ac2d]
0113C41B: 480b0d16ac570d or rcx, qword ptr [rip + 0xd57ac16]
0113C422: b8000000ff mov eax, 0xff000000
0113C427: 7506 jne 0x113c42f
0113C429: 8905a911e709 mov dword ptr [rip + 0x9e711a9], eax
0113C42F: 488b0523c8020a mov rax, qword ptr [rip + 0xa02c823]
0113C436: 488d3d73cac709 lea rdi, [rip + 0x9c7ca73]
0113C43D: 48890525c8020a mov qword ptr [rip + 0xa02c825], rax
0113C444: 488b0509c8020a mov rax, qword ptr [rip + 0xa02c809]
0113C44B: 48890512c8020a mov qword ptr [rip + 0xa02c812], rax
0113C452: e899bfffff call 0x11383f0
0113C457: 803d5e89c50901 cmp byte ptr [rip + 0x9c5895e], 1
0113C45E: 7505 jne 0x113c465
0113C460: e82b290000 call 0x113ed90
0113C465: 48833df3d82a0900 cmp qword ptr [rip + 0x92ad8f3], 0
0113C46D: 7405 je 0x113c474
0113C46F: e88c3becfe call 0
0113C474: 64488b042500000000 mov rax, qword ptr fs:[0]
0113C47D: c6807aedffff00 mov byte ptr [rax - 0x1286], 0
0113C484: 448b3d6511e709 mov r15d, dword ptr [rip + 0x9e71165]
0113C48B: 418d47fe lea eax, [r15 - 2]
0113C48F: 83f804 cmp eax, 4
0113C492: 0f83cb000000 jae 0x113c563
0113C498: 8b05b62d630d mov eax, dword ptr [rip + 0xd632db6]
0113C49E: a9ffffff7f test eax, 0x7fffffff
0113C4A3: 0f8441020000 je 0x113c6ea
0113C4A9: e812a1e207 call 0x8f665c0
0113C4AE: c4e1e32ac0 vcvtsi2sd xmm0, xmm3, rax
0113C4B3: c5fb590545b1fa0c vmulsd xmm0, xmm0, qword ptr [rip + 0xcfab145]
0113C4BB: c4e1fb2cc0 vcvttsd2si rax, xmm0
0113C4C0: c5fb5c059888b508 vsubsd xmm0, xmm0, qword ptr [rip + 0x8b58898]
0113C4C8: 4889c1 mov rcx, rax
0113C4CB: 48c1f93f sar rcx, 0x3f
0113C4CF: c4e1fb2cd0 vcvttsd2si rdx, xmm0
0113C4D4: 4821ca and rdx, rcx
0113C4D7: 4809c2 or rdx, rax
0113C4DA: 48b8db34b6d782de1b43 movabs rax, 0x431bde82d7b634db
0113C4E4: c4e2fbf6c0 mulx rax, rax, rax
0113C4E9: 48c1e812 shr rax, 0x12
0113C4ED: 8905f910e709 mov dword ptr [rip + 0x9e710f9], eax
0113C4F3: 448b3df610e709 mov r15d, dword ptr [rip + 0x9e710f6]
0113C4FA: 4585ff test r15d, r15d
0113C4FD: 7440 je 0x113c53f
0113C4FF: 8a052311e709 mov al, byte ptr [rip + 0x9e71123]
0113C505: 3c01 cmp al, 1
0113C507: 0f85c0030000 jne 0x113c8cd
0113C50D: 8a05edcfe609 mov al, byte ptr [rip + 0x9e6cfed]
0113C513: 84c0 test al, al
0113C515: 0f84ed000000 je 0x113c608
0113C51B: 488b1dee55e709 mov rbx, qword ptr [rip + 0x9e755ee]
0113C522: c60547c3dc0901 mov byte ptr [rip + 0x9dcc347], 1
0113C529: 80bbd800000001 cmp byte ptr [rbx + 0xd8], 1
0113C530: 750d jne 0x113c53f
0113C532: f683d900000001 test byte ptr [rbx + 0xd9], 1
0113C539: 0f8567030000 jne 0x113c8a6
0113C53F: c605d2abc70900 mov byte ptr [rip + 0x9c7abd2], 0
0113C546: 498b0424 mov rax, qword ptr [r12]
0113C54A: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
0113C54E: 0f85ad000000 jne 0x113c601
0113C554: 4883c478 add rsp, 0x78
0113C558: 5b pop rbx
0113C559: 415c pop r12
0113C55B: 415d pop r13
0113C55D: 415e pop r14
0113C55F: 415f pop r15
0113C561: 5d pop rbp
0113C562: c3 ret
0113C563: 4183ff01 cmp r15d, 1
0113C567: 7591 jne 0x113c4fa
0113C569: 8b05e52c630d mov eax, dword ptr [rip + 0xd632ce5]
0113C56F: a9ffffff7f test eax, 0x7fffffff
0113C574: 0f8493020000 je 0x113c80d
0113C57A: e841a0e207 call 0x8f665c0
0113C57F: c4e1e32ac0 vcvtsi2sd xmm0, xmm3, rax
0113C584: c5fb590574b0fa0c vmulsd xmm0, xmm0, qword ptr [rip + 0xcfab074]
0113C58C: c4e1fb2cc0 vcvttsd2si rax, xmm0
0113C591: c5fb5c05c787b508 vsubsd xmm0, xmm0, qword ptr [rip + 0x8b587c7]
0113C599: 4889c1 mov rcx, rax
0113C59C: 48c1f93f sar rcx, 0x3f
0113C5A0: c4e1fb2cd0 vcvttsd2si rdx, xmm0
0113C5A5: 4821ca and rdx, rcx
0113C5A8: 4809c2 or rdx, rax
0113C5AB: 48b8db34b6d782de1b43 movabs rax, 0x431bde82d7b634db
0113C5B5: c4e2fbf6c0 mulx rax, rax, rax
0113C5BA: 48c1e812 shr rax, 0x12
0113C5BE: 803d1810e70900 cmp byte ptr [rip + 0x9e71018], 0
0113C5C5: 89052110e709 mov dword ptr [rip + 0x9e71021], eax
0113C5CB: 0f8522ffffff jne 0x113c4f3
0113C5D1: 8b3d1910e709 mov edi, dword ptr [rip + 0x9e71019]
0113C5D7: 83ff02 cmp edi, 2
0113C5DA: 7414 je 0x113c5f0
0113C5DC: be02000000 mov esi, 2
0113C5E1: e8faa9ee01 call 0x3026fe0
0113C5E6: c7050010e70902000000 mov dword ptr [rip + 0x9e71000], 2
0113C5F0: 488d3d49e7be0b lea rdi, [rip + 0xbbee749]
0113C5F7: e804270000 call 0x113ed00
0113C5FC: e9f2feffff jmp 0x113c4f3
0113C601: e8fac3e207 call 0x8f68a00
0113C606: 0f0b ud2
0113C608: 488d3df1cee609 lea rdi, [rip + 0x9e6cef1]
0113C60F: e81c9fe207 call 0x8f66530
0113C614: 85c0 test eax, eax
0113C616: 0f84fffeffff je 0x113c51b
0113C61C: e84f73d102 call 0x3e53970
0113C621: 488d3dd8cee609 lea rdi, [rip + 0x9e6ced8]
0113C628: e8139fe207 call 0x8f66540
0113C62D: e9e9feffff jmp 0x113c51b
0113C632: e809afe207 call 0x8f67540
0113C637: 4885c0 test rax, rax
0113C63A: 7807 js 0x113c643
0113C63C: c4e1e22ac0 vcvtsi2ss xmm0, xmm3, rax
0113C641: eb17 jmp 0x113c65a
0113C643: 89c2 mov edx, eax
0113C645: 4889c1 mov rcx, rax
0113C648: 48d1e9 shr rcx, 1
0113C64B: 83e201 and edx, 1
0113C64E: 4809ca or rdx, rcx
0113C651: c4e1e22ac2 vcvtsi2ss xmm0, xmm3, rdx
0113C656: c5fa58c0 vaddss xmm0, xmm0, xmm0
0113C65A: c5fa100d7adcb308 vmovss xmm1, dword ptr [rip + 0x8b3dc7a]
0113C662: c5fb10155677b508 vmovsd xmm2, qword ptr [rip + 0x8b57756]
0113C66A: c5f25ec0 vdivss xmm0, xmm1, xmm0
0113C66E: c5fa590d16dab308 vmulss xmm1, xmm0, dword ptr [rip + 0x8b3da16]
0113C676: c5fa110d1aba610d vmovss dword ptr [rip + 0xd61ba1a], xmm1
0113C67E: c5fa590de600b408 vmulss xmm1, xmm0, dword ptr [rip + 0x8b400e6]
0113C686: c5fa110dc2a0410d vmovss dword ptr [rip + 0xd41a0c2], xmm1
0113C68E: c4e1f96ec8 vmovq xmm1, rax
0113C693: c5f1620d251d9708 vpunpckldq xmm1, xmm1, xmmword ptr [rip + 0x8971d25]
0113C69B: c5f15c0d3ddb9608 vsubpd xmm1, xmm1, xmmword ptr [rip + 0x896db3d]
0113C6A3: c5f17cc9 vhaddpd xmm1, xmm1, xmm1
0113C6A7: c5eb5ec9 vdivsd xmm1, xmm2, xmm1
0113C6AB: c5fb110d4daffa0c vmovsd qword ptr [rip + 0xcfaaf4d], xmm1
0113C6B3: c5fa1105992b630d vmovss dword ptr [rip + 0xd632b99], xmm0
0113C6BB: e94dfbffff jmp 0x113c20d
0113C6C0: 488d3d39cee609 lea rdi, [rip + 0x9e6ce39]
0113C6C7: e8649ee207 call 0x8f66530
0113C6CC: 85c0 test eax, eax
0113C6CE: 0f847dfcffff je 0x113c351
0113C6D4: e89772d102 call 0x3e53970
0113C6D9: 488d3d20cee609 lea rdi, [rip + 0x9e6ce20]
0113C6E0: e85b9ee207 call 0x8f66540
0113C6E5: e967fcffff jmp 0x113c351
0113C6EA: e851aee207 call 0x8f67540
0113C6EF: 4885c0 test rax, rax
0113C6F2: 781f js 0x113c713
0113C6F4: c4e1e22ac0 vcvtsi2ss xmm0, xmm3, rax
0113C6F9: eb2f jmp 0x113c72a
0113C6FB: e840aee207 call 0x8f67540
0113C700: 4885c0 test rax, rax
0113C703: 0f8887000000 js 0x113c790
0113C709: c4e1fa2ac0 vcvtsi2ss xmm0, xmm0, rax
0113C70E: e994000000 jmp 0x113c7a7
0113C713: 89c2 mov edx, eax
0113C715: 4889c1 mov rcx, rax
0113C718: 48d1e9 shr rcx, 1
0113C71B: 83e201 and edx, 1
0113C71E: 4809ca or rdx, rcx
0113C721: c4e1e22ac2 vcvtsi2ss xmm0, xmm3, rdx
0113C726: c5fa58c0 vaddss xmm0, xmm0, xmm0
0113C72A: c5fa100daadbb308 vmovss xmm1, dword ptr [rip + 0x8b3dbaa]
0113C732: c5fb10158676b508 vmovsd xmm2, qword ptr [rip + 0x8b57686]
0113C73A: c5f25ec0 vdivss xmm0, xmm1, xmm0
0113C73E: c5fa590d46d9b308 vmulss xmm1, xmm0, dword ptr [rip + 0x8b3d946]
0113C746: c5fa110d4ab9610d vmovss dword ptr [rip + 0xd61b94a], xmm1
0113C74E: c5fa590d1600b408 vmulss xmm1, xmm0, dword ptr [rip + 0x8b40016]
0113C756: c5fa110df29f410d vmovss dword ptr [rip + 0xd419ff2], xmm1
0113C75E: c4e1f96ec8 vmovq xmm1, rax
0113C763: c5f1620d551c9708 vpunpckldq xmm1, xmm1, xmmword ptr [rip + 0x8971c55]
0113C76B: c5f15c0d6dda9608 vsubpd xmm1, xmm1, xmmword ptr [rip + 0x896da6d]
0113C773: c5f17cc9 vhaddpd xmm1, xmm1, xmm1
0113C777: c5eb5ec9 vdivsd xmm1, xmm2, xmm1
0113C77B: c5fb110d7daefa0c vmovsd qword ptr [rip + 0xcfaae7d], xmm1
0113C783: c5fa1105c92a630d vmovss dword ptr [rip + 0xd632ac9], xmm0
0113C78B: e919fdffff jmp 0x113c4a9
0113C790: 89c2 mov edx, eax
0113C792: 4889c1 mov rcx, rax
0113C795: 48d1e9 shr rcx, 1
0113C798: 83e201 and edx, 1
0113C79B: 4809ca or rdx, rcx
0113C79E: c4e1fa2ac2 vcvtsi2ss xmm0, xmm0, rdx
0113C7A3: c5fa58c0 vaddss xmm0, xmm0, xmm0
0113C7A7: c5fa100d2ddbb308 vmovss xmm1, dword ptr [rip + 0x8b3db2d]
0113C7AF: c5fb10150976b508 vmovsd xmm2, qword ptr [rip + 0x8b57609]
0113C7B7: c5f25ec0 vdivss xmm0, xmm1, xmm0
0113C7BB: c5fa590dc9d8b308 vmulss xmm1, xmm0, dword ptr [rip + 0x8b3d8c9]
0113C7C3: c5fa110dcdb8610d vmovss dword ptr [rip + 0xd61b8cd], xmm1
0113C7CB: c5fa590d99ffb308 vmulss xmm1, xmm0, dword ptr [rip + 0x8b3ff99]
0113C7D3: c5fa110d759f410d vmovss dword ptr [rip + 0xd419f75], xmm1
0113C7DB: c4e1f96ec8 vmovq xmm1, rax
0113C7E0: c5f1620dd81b9708 vpunpckldq xmm1, xmm1, xmmword ptr [rip + 0x8971bd8]
0113C7E8: c5f15c0df0d99608 vsubpd xmm1, xmm1, xmmword ptr [rip + 0x896d9f0]
0113C7F0: c5f17cc9 vhaddpd xmm1, xmm1, xmm1
0113C7F4: c5eb5ec9 vdivsd xmm1, xmm2, xmm1
0113C7F8: c5fb110d00aefa0c vmovsd qword ptr [rip + 0xcfaae00], xmm1
0113C800: c5fa11054c2a630d vmovss dword ptr [rip + 0xd632a4c], xmm0
0113C808: e995f9ffff jmp 0x113c1a2
0113C80D: e82eade207 call 0x8f67540
0113C812: 4885c0 test rax, rax
0113C815: 7807 js 0x113c81e
0113C817: c4e1e22ac0 vcvtsi2ss xmm0, xmm3, rax
0113C81C: eb17 jmp 0x113c835
0113C81E: 89c2 mov edx, eax
0113C820: 4889c1 mov rcx, rax
0113C823: 48d1e9 shr rcx, 1
0113C826: 83e201 and edx, 1
0113C829: 4809ca or rdx, rcx
0113C82C: c4e1e22ac2 vcvtsi2ss xmm0, xmm3, rdx
0113C831: c5fa58c0 vaddss xmm0, xmm0, xmm0
0113C835: c5fa100d9fdab308 vmovss xmm1, dword ptr [rip + 0x8b3da9f]
0113C83D: c5fb10157b75b508 vmovsd xmm2, qword ptr [rip + 0x8b5757b]
0113C845: c5f25ec0 vdivss xmm0, xmm1, xmm0
0113C849: c5fa590d3bd8b308 vmulss xmm1, xmm0, dword ptr [rip + 0x8b3d83b]
0113C851: c5fa110d3fb8610d vmovss dword ptr [rip + 0xd61b83f], xmm1
0113C859: c5fa590d0bffb308 vmulss xmm1, xmm0, dword ptr [rip + 0x8b3ff0b]
0113C861: c5fa110de79e410d vmovss dword ptr [rip + 0xd419ee7], xmm1
0113C869: c4e1f96ec8 vmovq xmm1, rax
0113C86E: c5f1620d4a1b9708 vpunpckldq xmm1, xmm1, xmmword ptr [rip + 0x8971b4a]
0113C876: c5f15c0d62d99608 vsubpd xmm1, xmm1, xmmword ptr [rip + 0x896d962]
0113C87E: c5f17cc9 vhaddpd xmm1, xmm1, xmm1
0113C882: c5eb5ec9 vdivsd xmm1, xmm2, xmm1
0113C886: c5fb110d72adfa0c vmovsd qword ptr [rip + 0xcfaad72], xmm1
0113C88E: c5fa1105be29630d vmovss dword ptr [rip + 0xd6329be], xmm0
0113C896: e9dffcffff jmp 0x113c57a
0113C89B: 8b05bbc3020a mov eax, dword ptr [rip + 0xa02c3bb]
0113C8A1: e983fbffff jmp 0x113c429
0113C8A6: e8159de207 call 0x8f665c0
0113C8AB: 482b83a8000000 sub rax, qword ptr [rbx + 0xa8]
0113C8B2: c4e1e22ac0 vcvtsi2ss xmm0, xmm3, rax
0113C8B7: c5fa59059529630d vmulss xmm0, xmm0, dword ptr [rip + 0xd632995]
0113C8BF: c5f82e055ddeb308 vucomiss xmm0, dword ptr [rip + 0x8b3de5d]
0113C8C7: 0f8372fcffff jae 0x113c53f
0113C8CD: 8a052d0de709 mov al, byte ptr [rip + 0x9e70d2d]
0113C8D3: 84c0 test al, al
0113C8D5: 0f8464fcffff je 0x113c53f
0113C8DB: b902000000 mov ecx, 2
0113C8E0: b801000000 mov eax, 1
0113C8E5: f00fb10d0325e709 lock cmpxchg dword ptr [rip + 0x9e72503], ecx
0113C8ED: 0f84880c0000 je 0x113d57b
0113C8F3: e8e8170000 call 0x113e0e0
0113C8F8: 84c0 test al, al
0113C8FA: 0f853ffcffff jne 0x113c53f
0113C900: 8a051325e709 mov al, byte ptr [rip + 0x9e72513]
0113C906: a801 test al, 1
0113C908: 0f8531fcffff jne 0x113c53f
0113C90E: b904000000 mov ecx, 4
0113C913: 31c0 xor eax, eax
0113C915: f00fb10dd324e709 lock cmpxchg dword ptr [rip + 0x9e724d3], ecx
0113C91D: 0f851cfcffff jne 0x113c53f
0113C923: e848ff0402 call 0x318c870
0113C928: 84c0 test al, al
0113C92A: 0f8429090000 je 0x113d259
0113C930: e8ab8cf7fe call 0xb55e0
0113C935: 488b1d9452e30a mov rbx, qword ptr [rip + 0xae35294]
0113C93C: 4885db test rbx, rbx
0113C93F: 742f je 0x113c970
0113C941: 803d6bf2670d01 cmp byte ptr [rip + 0xd67f26b], 1
0113C948: 7509 jne 0x113c953
0113C94A: 803d0778240d01 cmp byte ptr [rip + 0xd247807], 1
0113C951: 751d jne 0x113c970
0113C953: b101 mov cl, 1
0113C955: 31c0 xor eax, eax
0113C957: f00fb08b94060000 lock cmpxchg byte ptr [rbx + 0x694], cl
0113C95F: 750f jne 0x113c970
0113C961: 4889df mov rdi, rbx
0113C964: e83772a701 call 0x2bb3ba0
0113C969: c6839406000000 mov byte ptr [rbx + 0x694], 0
0113C970: 803dc5ed860a00 cmp byte ptr [rip + 0xa86edc5], 0
0113C977: 0f84fd080000 je 0x113d27a
0113C97D: 8a055515870a mov al, byte ptr [rip + 0xa871555]
0113C983: 84c0 test al, al
0113C985: 7405 je 0x113c98c
0113C987: e8b4ad12ff call 0x267740
0113C98C: 4183ff05 cmp r15d, 5
0113C990: 740a je 0x113c99c
0113C992: 48833d5615e30a00 cmp qword ptr [rip + 0xae31556], 0
0113C99A: 7405 je 0x113c9a1
0113C99C: e85f420000 call 0x1140c00
0113C9A1: 64488b042500000000 mov rax, qword ptr fs:[0]
0113C9AA: b101 mov cl, 1
0113C9AC: c78050edffff00000000 mov dword ptr [rax - 0x12b0], 0
0113C9B6: 31c0 xor eax, eax
0113C9B8: f00fb00d38e8620d lock cmpxchg byte ptr [rip + 0xd62e838], cl
0113C9C0: 7505 jne 0x113c9c7
0113C9C2: e8b9ade207 call 0x8f67780
0113C9C7: 48833df1d22a0900 cmp qword ptr [rip + 0x92ad2f1], 0
0113C9CF: 0f85d40c0000 jne 0x113d6a9
0113C9D5: 64488b042500000000 mov rax, qword ptr fs:[0]
0113C9DE: bebb000000 mov esi, 0xbb
0113C9E3: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0113C9EA: e831870b00 call 0x11f5120
0113C9EF: c5fa1005e5d8b308 vmovss xmm0, dword ptr [rip + 0x8b3d8e5]
0113C9F7: c5fa5e05ad287f09 vdivss xmm0, xmm0, dword ptr [rip + 0x97f28ad]
0113C9FF: 48833db9d22a0900 cmp qword ptr [rip + 0x92ad2b9], 0
0113CA07: c5fa1105f996be0b vmovss dword ptr [rip + 0xbbe96f9], xmm0
0113CA0F: 0f859e0c0000 jne 0x113d6b3
0113CA15: 64488b042500000000 mov rax, qword ptr fs:[0]
0113CA1E: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0113CA25: e876dea901 call 0x2bda8a0
0113CA2A: 488b3dbf295c0c mov rdi, qword ptr [rip + 0xc5c29bf]
0113CA31: 4885ff test rdi, rdi
0113CA34: 740a je 0x113ca40
0113CA36: be01000000 mov esi, 1
0113CA3B: e86009eb00 call 0x1fed3a0
0113CA40: 488b3da914e30a mov rdi, qword ptr [rip + 0xae314a9]
0113CA47: 4885ff test rdi, rdi
0113CA4A: 7405 je 0x113ca51
0113CA4C: e85f467301 call 0x28710b0
0113CA51: 408a355cf1670d mov sil, byte ptr [rip + 0xd67f15c]
0113CA58: 4088b56fffffff mov byte ptr [rbp - 0x91], sil
0113CA5F: 4183ff05 cmp r15d, 5
0113CA63: 0f84540c0000 je 0x113d6bd
0113CA69: 4084f6 test sil, sil
0113CA6C: 0f85800c0000 jne 0x113d6f2
0113CA72: 803ddf76240d01 cmp byte ptr [rip + 0xd2476df], 1
0113CA79: 0f854c090000 jne 0x113d3cb
0113CA7F: 488d0542dbdd0a lea rax, [rip + 0xadddb42]
0113CA86: 8b0d8c62f00a mov ecx, dword ptr [rip + 0xaf0628c]
0113CA8C: 3b0d1ee15b0c cmp ecx, dword ptr [rip + 0xc5be11e]
0113CA92: 751b jne 0x113caaf
0113CA94: 8b0d1ae15b0c mov ecx, dword ptr [rip + 0xc5be11a]
0113CA9A: 390db07dc30b cmp dword ptr [rip + 0xbc37db0], ecx
0113CAA0: 750d jne 0x113caaf
0113CAA2: 833d8fdbdd0a00 cmp dword ptr [rip + 0xadddb8f], 0
0113CAA9: 0f840e100000 je 0x113dabd
0113CAAF: 4c8b30 mov r14, qword ptr [rax]
0113CAB2: 803dffdadd0a01 cmp byte ptr [rip + 0xadddaff], 1
0113CAB9: 0f85a70b0000 jne 0x113d666
0113CABF: 8a059376240d mov al, byte ptr [rip + 0xd247693]
0113CAC5: 8a0de1ef670d mov cl, byte ptr [rip + 0xd67efe1]
0113CACB: 89c2 mov edx, eax
0113CACD: 08ca or dl, cl
0113CACF: f6c201 test dl, 1
0113CAD2: 0f8434090000 je 0x113d40c
0113CAD8: a801 test al, 1
0113CADA: 0f849d0b0000 je 0x113d67d
0113CAE0: f6c101 test cl, 1
0113CAE3: 0f85940b0000 jne 0x113d67d
0113CAE9: 31db xor ebx, ebx
0113CAEB: 803dc1f0670d00 cmp byte ptr [rip + 0xd67f0c1], 0
0113CAF2: 488b0dc7dadd0a mov rcx, qword ptr [rip + 0xadddac7]
0113CAF9: 480f44d9 cmove rbx, rcx
0113CAFD: a801 test al, 1
0113CAFF: 480f45d9 cmovne rbx, rcx
0113CB03: 4084f6 test sil, sil
0113CB06: 0f85680c0000 jne 0x113d774
0113CB0C: 48899d60ffffff mov qword ptr [rbp - 0xa0], rbx
0113CB13: 4885db test rbx, rbx
0113CB16: 0f845f0c0000 je 0x113d77b
0113CB1C: 4183ff05 cmp r15d, 5
0113CB20: 0f84970c0000 je 0x113d7bd
0113CB26: 803d87f0670d01 cmp byte ptr [rip + 0xd67f087], 1
0113CB2D: 0f84bd0c0000 je 0x113d7f0
0113CB33: 48833d85d12a0900 cmp qword ptr [rip + 0x92ad185], 0
0113CB3B: 0f85ee0c0000 jne 0x113d82f
0113CB41: 8b0521ee670d mov eax, dword ptr [rip + 0xd67ee21]
0113CB47: 48c1e003 shl rax, 3
0113CB4B: 48030506f0670d add rax, qword ptr [rip + 0xd67f006]
0113CB52: 488b8d60ffffff mov rcx, qword ptr [rbp - 0xa0]
0113CB59: 483b08 cmp rcx, qword ptr [rax]
0113CB5C: 0f84c4000000 je 0x113cc26
0113CB62: 803d4bf0670d01 cmp byte ptr [rip + 0xd67f04b], 1
0113CB69: 0f84ca0c0000 je 0x113d839
0113CB6F: 48833d49d12a0900 cmp qword ptr [rip + 0x92ad149], 0
0113CB77: 0f85010d0000 jne 0x113d87e
0113CB7D: 8b05e5ed670d mov eax, dword ptr [rip + 0xd67ede5]
0113CB83: 4d89e5 mov r13, r12
0113CB86: 48c1e003 shl rax, 3
0113CB8A: 480305c7ef670d add rax, qword ptr [rip + 0xd67efc7]
0113CB91: 48833d27d12a0900 cmp qword ptr [rip + 0x92ad127], 0
0113CB99: 4c8b20 mov r12, qword ptr [rax]
0113CB9C: 0f85e60c0000 jne 0x113d888
0113CBA2: 64488b042500000000 mov rax, qword ptr fs:[0]
0113CBAB: 31f6 xor esi, esi
0113CBAD: 4d85e4 test r12, r12
0113CBB0: 488d9570ffffff lea rdx, [rbp - 0x90]
0113CBB7: b901000000 mov ecx, 1
0113CBBC: 400f95c6 setne sil
0113CBC0: 4c8922 mov qword ptr [rdx], r12
0113CBC3: 4c8bb8d8ffffff mov r15, qword ptr [rax - 0x28]
0113CBCA: 4c89ff mov rdi, r15
0113CBCD: e86ef10a00 call 0x11ebd40
0113CBD2: 4c89ff mov rdi, r15
0113CBD5: ba01000000 mov edx, 1
0113CBDA: 31f6 xor esi, esi
0113CBDC: 31c9 xor ecx, ecx
0113CBDE: e8eded0a00 call 0x11eb9d0
0113CBE3: b001 mov al, 1
0113CBE5: 4c89ff mov rdi, r15
0113CBE8: beff000000 mov esi, 0xff
0113CBED: 31d2 xor edx, edx
0113CBEF: 31c9 xor ecx, ecx
0113CBF1: 4188872c220100 mov byte ptr [r15 + 0x1222c], al
0113CBF8: 41808fb223010040 or byte ptr [r15 + 0x123b2], 0x40
0113CC00: 41888724210100 mov byte ptr [r15 + 0x12124], al
0113CC07: e874c98400 call 0x1989580
0113CC0C: 64488b042500000000 mov rax, qword ptr fs:[0]
0113CC15: 4d89ec mov r12, r13
0113CC18: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0113CC1F: c6802c22010000 mov byte ptr [rax + 0x1222c], 0
0113CC26: 803d7fee670d01 cmp byte ptr [rip + 0xd67ee7f], 1
0113CC2D: 448aad6fffffff mov r13b, byte ptr [rbp - 0x91]
0113CC34: 0f848d0c0000 je 0x113d8c7
0113CC3A: 48833d7ed02a0900 cmp qword ptr [rip + 0x92ad07e], 0
0113CC42: 0f85da0c0000 jne 0x113d922
0113CC48: 64488b042500000000 mov rax, qword ptr fs:[0]
0113CC51: 488bbd60ffffff mov rdi, qword ptr [rbp - 0xa0]
0113CC58: 488d9570ffffff lea rdx, [rbp - 0x90]
0113CC5F: be01000000 mov esi, 1
0113CC64: b901000000 mov ecx, 1
0113CC69: 4c8bb8d8ffffff mov r15, qword ptr [rax - 0x28]
0113CC70: 48893a mov qword ptr [rdx], rdi
0113CC73: 4c89ff mov rdi, r15
0113CC76: e8c5f00a00 call 0x11ebd40
0113CC7B: 4c89ff mov rdi, r15
0113CC7E: 4c89f6 mov rsi, r14
0113CC81: ba01000000 mov edx, 1
0113CC86: 31c9 xor ecx, ecx
0113CC88: e843ed0a00 call 0x11eb9d0
0113CC8D: b001 mov al, 1
0113CC8F: 4188872c220100 mov byte ptr [r15 + 0x1222c], al
0113CC96: 41808fb223010040 or byte ptr [r15 + 0x123b2], 0x40
0113CC9E: 41888724210100 mov byte ptr [r15 + 0x12124], al
0113CCA5: 64488b042500000000 mov rax, qword ptr fs:[0]
0113CCAE: 488d157b4cbd08 lea rdx, [rip + 0x8bd4c7b]
0113CCB5: beff000000 mov esi, 0xff
0113CCBA: c5f857c0 vxorps xmm0, xmm0, xmm0
0113CCBE: 31c9 xor ecx, ecx
0113CCC0: 4531c0 xor r8d, r8d
0113CCC3: 4531c9 xor r9d, r9d
0113CCC6: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0113CCCD: c6872421010001 mov byte ptr [rdi + 0x12124], 1
0113CCD4: e8b70e1b01 call 0x22edb90
0113CCD9: 488b3db8d4b80c mov rdi, qword ptr [rip + 0xcb8d4b8]
0113CCE0: 4885ff test rdi, rdi
0113CCE3: 740e je 0x113ccf3
0113CCE5: 4883c710 add rdi, 0x10
0113CCE9: be01000000 mov esi, 1
0113CCEE: e8ed9dfffe call 0x136ae0
0113CCF3: 4584ed test r13b, r13b
0113CCF6: 0f85660c0000 jne 0x113d962
0113CCFC: 48833dbccf2a0900 cmp qword ptr [rip + 0x92acfbc], 0
0113CD04: 0f8484070000 je 0x113d48e
0113CD0A: e8f132ecfe call 0
0113CD0F: 64488b042500000000 mov rax, qword ptr fs:[0]
0113CD18: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0113CD1F: 80b82c22010001 cmp byte ptr [rax + 0x1222c], 1
0113CD26: 7507 jne 0x113cd2f
0113CD28: c6802c22010000 mov byte ptr [rax + 0x1222c], 0
0113CD2F: e8cc32ecfe call 0
0113CD34: 488b8560ffffff mov rax, qword ptr [rbp - 0xa0]
0113CD3B: 488b5008 mov rdx, qword ptr [rax + 8]
0113CD3F: 4885d2 test rdx, rdx
0113CD42: 7447 je 0x113cd8b
0113CD44: 0fb74212 movzx eax, word ptr [rdx + 0x12]
0113CD48: ffc8 dec eax
0113CD4A: 663b05ffee670d cmp ax, word ptr [rip + 0xd67eeff]
0113CD51: 7338 jae 0x113cd8b
0113CD53: 64488b042500000000 mov rax, qword ptr fs:[0]
0113CD5C: 488b8d60ffffff mov rcx, qword ptr [rbp - 0xa0]
0113CD63: 41b883000000 mov r8d, 0x83
0113CD69: 31f6 xor esi, esi
0113CD6B: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0113CD72: 8b4118 mov eax, dword ptr [rcx + 0x18]
0113CD75: 8b491c mov ecx, dword ptr [rcx + 0x1c]
0113CD78: 48c1e120 shl rcx, 0x20
0113CD7C: c6872421010001 mov byte ptr [rdi + 0x12124], 1
0113CD83: 4809c1 or rcx, rax
0113CD86: e8052b10ff call 0x23f890
0113CD8B: 8b055b4ce709 mov eax, dword ptr [rip + 0x9e74c5b]
0113CD91: 488d0d484ce709 lea rcx, [rip + 0x9e74c48]
0113CD98: 448b3c81 mov r15d, dword ptr [rcx + rax*4]
0113CD9C: 4585ff test r15d, r15d
0113CD9F: 0f8fce0b0000 jg 0x113d973
0113CDA5: 48833d13cf2a0900 cmp qword ptr [rip + 0x92acf13], 0
0113CDAD: 7405 je 0x113cdb4
0113CDAF: e84c32ecfe call 0
0113CDB4: 64488b042500000000 mov rax, qword ptr fs:[0]
0113CDBD: 488d358cbcdd0a lea rsi, [rip + 0xaddbc8c]
0113CDC4: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0113CDCB: 8b8810210100 mov ecx, dword ptr [rax + 0x12110]
0113CDD1: 408ab82c220100 mov dil, byte ptr [rax + 0x1222c]
0113CDD8: 4869d188020000 imul rdx, rcx, 0x288
0113CDDF: 488d0c16 lea rcx, [rsi + rdx]
0113CDE3: 8b943280020000 mov edx, dword ptr [rdx + rsi + 0x280]
0113CDEA: 488d3492 lea rsi, [rdx + rdx*4]
0113CDEE: 48c1e604 shl rsi, 4
0113CDF2: 4080ff01 cmp dil, 1
0113CDF6: 7507 jne 0x113cdff
0113CDF8: c6802c22010000 mov byte ptr [rax + 0x1222c], 0
0113CDFF: 448b801c250100 mov r8d, dword ptr [rax + 0x1251c]
0113CE06: 4801ce add rsi, rcx
0113CE09: 4d85c0 test r8, r8
0113CE0C: 7417 je 0x113ce25
0113CE0E: 4531c9 xor r9d, r9d
0113CE11: 4e8b94c8d0240100 mov r10, qword ptr [rax + r9*8 + 0x124d0]
0113CE19: 4e8914ce mov qword ptr [rsi + r9*8], r10
0113CE1D: 49ffc1 inc r9
0113CE20: 4d39c8 cmp r8, r9
0113CE23: 75ec jne 0x113ce11
0113CE25: 40887e4c mov byte ptr [rsi + 0x4c], dil
0113CE29: ffc2 inc edx
0113CE2B: 803d86d7dd0a01 cmp byte ptr [rip + 0xaddd786], 1
0113CE32: 408ab818250100 mov dil, byte ptr [rax + 0x12518]
0113CE39: 40887e4d mov byte ptr [rsi + 0x4d], dil
0113CE3D: 44894648 mov dword ptr [rsi + 0x48], r8d
0113CE41: 488b8010250100 mov rax, qword ptr [rax + 0x12510]
0113CE48: 48894640 mov qword ptr [rsi + 0x40], rax
0113CE4C: 899180020000 mov dword ptr [rcx + 0x280], edx
0113CE52: 0f8515080000 jne 0x113d66d
0113CE58: 8a05fa72240d mov al, byte ptr [rip + 0xd2472fa]
0113CE5E: 8a0d48ec670d mov cl, byte ptr [rip + 0xd67ec48]
0113CE64: 89c2 mov edx, eax
0113CE66: 08ca or dl, cl
0113CE68: f6c201 test dl, 1
0113CE6B: 0f84dc050000 je 0x113d44d
0113CE71: a801 test al, 1
0113CE73: 0f841a080000 je 0x113d693
0113CE79: f6c101 test cl, 1
0113CE7C: 0f8511080000 jne 0x113d693
0113CE82: 8a0d2bed670d mov cl, byte ptr [rip + 0xd67ed2b]
0113CE88: f6d1 not cl
0113CE8A: 08c8 or al, cl
0113CE8C: a801 test al, 1
0113CE8E: 0f84c30b0000 je 0x113da57
0113CE94: 4c8b2d25d7dd0a mov r13, qword ptr [rip + 0xaddd725]
0113CE9B: 803db672240d01 cmp byte ptr [rip + 0xd2472b6], 1
0113CEA2: 0f85b20b0000 jne 0x113da5a
0113CEA8: 488d0519d7dd0a lea rax, [rip + 0xaddd719]
0113CEAF: 8b0d635ef00a mov ecx, dword ptr [rip + 0xaf05e63]
0113CEB5: 3b0df5dc5b0c cmp ecx, dword ptr [rip + 0xc5bdcf5]
0113CEBB: 751b jne 0x113ced8
0113CEBD: 8b0df1dc5b0c mov ecx, dword ptr [rip + 0xc5bdcf1]
0113CEC3: 390d8779c30b cmp dword ptr [rip + 0xbc37987], ecx
0113CEC9: 750d jne 0x113ced8
0113CECB: 833d66d7dd0a00 cmp dword ptr [rip + 0xaddd766], 0
0113CED2: 0f84c70b0000 je 0x113da9f
0113CED8: 4c8b30 mov r14, qword ptr [rax]
0113CEDB: 48833dddcd2a0900 cmp qword ptr [rip + 0x92acddd], 0
0113CEE3: 7405 je 0x113ceea
0113CEE5: e81631ecfe call 0
0113CEEA: 64488b042500000000 mov rax, qword ptr fs:[0]
0113CEF3: 488d9570ffffff lea rdx, [rbp - 0x90]
0113CEFA: 4c89ad70ffffff mov qword ptr [rbp - 0x90], r13
0113CF01: 4c8bb8d8ffffff mov r15, qword ptr [rax - 0x28]
0113CF08: 4c89ff mov rdi, r15
0113CF0B: 4d85ed test r13, r13
0113CF0E: 0f84a3050000 je 0x113d4b7
0113CF14: be01000000 mov esi, 1
0113CF19: b901000000 mov ecx, 1
0113CF1E: e81dee0a00 call 0x11ebd40
0113CF23: 448aad6fffffff mov r13b, byte ptr [rbp - 0x91]
0113CF2A: 4c89ff mov rdi, r15
0113CF2D: 4c89f6 mov rsi, r14
0113CF30: ba01000000 mov edx, 1
0113CF35: 31c9 xor ecx, ecx
0113CF37: e894ea0a00 call 0x11eb9d0
0113CF3C: 41808fb223010040 or byte ptr [r15 + 0x123b2], 0x40
0113CF44: 48833d74cd2a0900 cmp qword ptr [rip + 0x92acd74], 0
0113CF4C: b001 mov al, 1
0113CF4E: c5f857c0 vxorps xmm0, xmm0, xmm0
0113CF52: 4188872c220100 mov byte ptr [r15 + 0x1222c], al
0113CF59: 41888724210100 mov byte ptr [r15 + 0x12124], al
0113CF60: c5fc118570ffffff vmovups ymmword ptr [rbp - 0x90], ymm0
0113CF68: c5fc114590 vmovups ymmword ptr [rbp - 0x70], ymm0
0113CF6D: c5fc1145a0 vmovups ymmword ptr [rbp - 0x60], ymm0
0113CF72: 7405 je 0x113cf79
0113CF74: e88730ecfe call 0
0113CF79: 64488b042500000000 mov rax, qword ptr fs:[0]
0113CF82: 0fb70d37e8670d movzx ecx, word ptr [rip + 0xd67e837]
0113CF89: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0113CF90: 6639881e220100 cmp word ptr [rax + 0x1221e], cx
0113CF97: 742e je 0x113cfc7
0113CF99: 6689881e220100 mov word ptr [rax + 0x1221e], cx
0113CFA0: 31d2 xor edx, edx
0113CFA2: 6639888e220100 cmp word ptr [rax + 0x1228e], cx
0113CFA9: 48c7c1ffffefff mov rcx, 0xffffffffffefffff
0113CFB0: 0f95c2 setne dl
0113CFB3: 482388b0230100 and rcx, qword ptr [rax + 0x123b0]
0113CFBA: c1e214 shl edx, 0x14
0113CFBD: 4809ca or rdx, rcx
0113CFC0: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
0113CFC7: 488dbd70ffffff lea rdi, [rbp - 0x90]
0113CFCE: be0f000000 mov esi, 0xf
0113CFD3: 31d2 xor edx, edx
0113CFD5: e896f90a00 call 0x11ec970
0113CFDA: 48833ddecc2a0900 cmp qword ptr [rip + 0x92accde], 0
0113CFE2: 7405 je 0x113cfe9
0113CFE4: e81730ecfe call 0
0113CFE9: 64488b042500000000 mov rax, qword ptr fs:[0]
0113CFF2: 4c8bb0d8ffffff mov r14, qword ptr [rax - 0x28]
0113CFF9: 488b0578e8670d mov rax, qword ptr [rip + 0xd67e878]
0113D000: 493986d0210100 cmp qword ptr [r14 + 0x121d0], rax
0113D007: 740f je 0x113d018
0113D009: 498986d0210100 mov qword ptr [r14 + 0x121d0], rax
0113D010: 41808eb223010080 or byte ptr [r14 + 0x123b2], 0x80
0113D018: 4180be2d22010011 cmp byte ptr [r14 + 0x1222d], 0x11
0113D020: 7430 je 0x113d052
0113D022: 41c6862d22010011 mov byte ptr [r14 + 0x1222d], 0x11
0113D02A: 31c0 xor eax, eax
0113D02C: 48c7c1fffffbff mov rcx, 0xfffffffffffbffff
0113D033: 4180be9d22010011 cmp byte ptr [r14 + 0x1229d], 0x11
0113D03B: 0f95c0 setne al
0113D03E: 49238eb0230100 and rcx, qword ptr [r14 + 0x123b0]
0113D045: c1e012 shl eax, 0x12
0113D048: 4809c8 or rax, rcx
0113D04B: 498986b0230100 mov qword ptr [r14 + 0x123b0], rax
0113D052: 458bbe10210100 mov r15d, dword ptr [r14 + 0x12110]
0113D059: 488d0d80e8670d lea rcx, [rip + 0xd67e880]
0113D060: 488d3d49e8670d lea rdi, [rip + 0xd67e849]
0113D067: 488d0512e8670d lea rax, [rip + 0xd67e812]
0113D06E: ba01000000 mov edx, 1
0113D073: be03000000 mov esi, 3
0113D078: 4a8d0cb9 lea rcx, [rcx + r15*4]
0113D07C: 42c704bf03000000 mov dword ptr [rdi + r15*4], 3
0113D084: 428914b8 mov dword ptr [rax + r15*4], edx
0113D088: 418996c0230100 mov dword ptr [r14 + 0x123c0], edx
0113D08F: 4c89f7 mov rdi, r14
0113D092: ba18000000 mov edx, 0x18
0113D097: e874f2fbfe call 0xfc310
0113D09C: 488d0d6de8670d lea rcx, [rip + 0xd67e86d]
0113D0A3: c5fb100575de9608 vmovsd xmm0, qword ptr [rip + 0x896de75]
0113D0AB: c5f8100dbd3a9808 vmovups xmm1, xmmword ptr [rip + 0x8983abd]
0113D0B3: 48be00000000ffffffff movabs rsi, 0xffffffff00000000
0113D0BD: c5f910150bee9608 vmovupd xmm2, xmmword ptr [rip + 0x896ee0b]
0113D0C5: 4a8904f9 mov qword ptr [rcx + r15*8], rax
0113D0C9: 418b8610210100 mov eax, dword ptr [r14 + 0x12110]
0113D0D0: 488b14c1 mov rdx, qword ptr [rcx + rax*8]
0113D0D4: c5fb1102 vmovsd qword ptr [rdx], xmm0
0113D0D8: 48897208 mov qword ptr [rdx + 8], rsi
0113D0DC: c5f8114a10 vmovups xmmword ptr [rdx + 0x10], xmm1
0113D0E1: c4e279180df2d1b308 vbroadcastss xmm1, dword ptr [rip + 0x8b3d1f2]
0113D0EA: 488d7a48 lea rdi, [rdx + 0x48]
0113D0EE: 48897220 mov qword ptr [rdx + 0x20], rsi
0113D0F2: 48893cc1 mov qword ptr [rcx + rax*8], rdi
0113D0F6: 4c89f7 mov rdi, r14
0113D0F9: c5f9115228 vmovupd xmmword ptr [rdx + 0x28], xmm2
0113D0FE: 48897238 mov qword ptr [rdx + 0x38], rsi
0113D102: c5f9134a40 vmovlpd qword ptr [rdx + 0x40], xmm1
0113D107: e894020b00 call 0x11ed3a0
0113D10C: 488dbd70ffffff lea rdi, [rbp - 0x90]
0113D113: e818040b00 call 0x11ed530
0113D118: e8839a0702 call 0x31b6ba0
0113D11D: e8fe190000 call 0x113eb20
0113D122: 48833d96cb2a0900 cmp qword ptr [rip + 0x92acb96], 0
0113D12A: 7405 je 0x113d131
0113D12C: e8cf2eecfe call 0
0113D131: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D13A: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0113D141: 80bf2c22010001 cmp byte ptr [rdi + 0x1222c], 1
0113D148: 7507 jne 0x113d151
0113D14A: c6872c22010000 mov byte ptr [rdi + 0x1222c], 0
0113D151: 48833d67cb2a0900 cmp qword ptr [rip + 0x92acb67], 0
0113D159: 7415 je 0x113d170
0113D15B: e8a02eecfe call 0
0113D160: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D169: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0113D170: e84bd80900 call 0x11da9c0
0113D175: 48833d4bcb2a0900 cmp qword ptr [rip + 0x92acb4b], 0
0113D17D: 0f8517080000 jne 0x113d99a
0113D183: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D18C: 48833d3ccb2a0900 cmp qword ptr [rip + 0x92acb3c], 0
0113D194: 4c8bb0e0ffffff mov r14, qword ptr [rax - 0x20]
0113D19B: 0f8503080000 jne 0x113d9a4
0113D1A1: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D1AA: 48833d26cb2a0900 cmp qword ptr [rip + 0x92acb26], 0
0113D1B2: 440fb6b808fcffff movzx r15d, byte ptr [rax - 0x3f8]
0113D1BA: 0f85ee070000 jne 0x113d9ae
0113D1C0: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D1C9: 4983fe01 cmp r14, 1
0113D1CD: 488d0d9c31290d lea rcx, [rip + 0xd29319c]
0113D1D4: be01000000 mov esi, 1
0113D1D9: 4183dfff sbb r15d, -1
0113D1DD: 0fb680bcfeffff movzx eax, byte ptr [rax - 0x144]
0113D1E4: 4401f8 add eax, r15d
0113D1E7: c1e003 shl eax, 3
0113D1EA: 488b3c08 mov rdi, qword ptr [rax + rcx]
0113D1EE: e8ed98fffe call 0x136ae0
0113D1F3: 4584ed test r13b, r13b
0113D1F6: 0f85bc070000 jne 0x113d9b8
0113D1FC: 4885db test rbx, rbx
0113D1FF: 7417 je 0x113d218
0113D201: 803da4e8670d00 cmp byte ptr [rip + 0xd67e8a4], 0
0113D208: 750e jne 0x113d218
0113D20A: 488bbd60ffffff mov rdi, qword ptr [rbp - 0xa0]
0113D211: 31f6 xor esi, esi
0113D213: e8a81ee201 call 0x2f5f0c0
0113D218: 4584ed test r13b, r13b
0113D21B: 0f85b8070000 jne 0x113d9d9
0113D221: e8fa128e00 call 0x1a1e520
0113D226: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D22F: 8b8050edffff mov eax, dword ptr [rax - 0x12b0]
0113D235: 4883f801 cmp rax, 1
0113D239: 770b ja 0x113d246
0113D23B: 488d0db6df620d lea rcx, [rip + 0xd62dfb6]
0113D242: c6040800 mov byte ptr [rax + rcx], 0
0113D246: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D24F: c78050edffffffffffff mov dword ptr [rax - 0x12b0], 0xffffffff
0113D259: 31db xor ebx, ebx
0113D25B: b804000000 mov eax, 4
0113D260: f00fb11d881be709 lock cmpxchg dword ptr [rip + 0x9e71b88], ebx
0113D268: 0f84d1f2ffff je 0x113c53f
0113D26E: bfe8030000 mov edi, 0x3e8
0113D273: e8689ee207 call 0x8f670e0
0113D278: ebe1 jmp 0x113d25b
0113D27A: 488b05df687d09 mov rax, qword ptr [rip + 0x97d68df]
0113D281: 4883f8ff cmp rax, -1
0113D285: 0f8470020000 je 0x113d4fb
0113D28B: 4885c0 test rax, rax
0113D28E: 0f88e9f6ffff js 0x113c97d
0113D294: 8b0dcae6670d mov ecx, dword ptr [rip + 0xd67e6ca]
0113D29A: 488b3da7e4860a mov rdi, qword ptr [rip + 0xa86e4a7]
0113D2A1: 4829c1 sub rcx, rax
0113D2A4: 4883f903 cmp rcx, 3
0113D2A8: 0f9cc0 setl al
0113D2AB: 4885ff test rdi, rdi
0113D2AE: 0f94c1 sete cl
0113D2B1: 08c1 or cl, al
0113D2B3: 0f85c4f6ffff jne 0x113c97d
0113D2B9: 48833dffc92a0900 cmp qword ptr [rip + 0x92ac9ff], 0
0113D2C1: 740c je 0x113d2cf
0113D2C3: e8382decfe call 0
0113D2C8: 488b3d79e4860a mov rdi, qword ptr [rip + 0xa86e479]
0113D2CF: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D2D8: 4c89bd60ffffff mov qword ptr [rbp - 0xa0], r15
0113D2DF: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0113D2E6: c6802421010001 mov byte ptr [rax + 0x12124], 1
0113D2ED: 66837f0800 cmp word ptr [rdi + 8], 0
0113D2F2: 745f je 0x113d353
0113D2F4: 4c8d2555e4860a lea r12, [rip + 0xa86e455]
0113D2FB: 4531ed xor r13d, r13d
0113D2FE: 31db xor ebx, ebx
0113D300: 66837f0a00 cmp word ptr [rdi + 0xa], 0
0113D305: 7442 je 0x113d349
0113D307: 4531f6 xor r14d, r14d
0113D30A: 478d7c3500 lea r15d, [r13 + r14]
0113D30F: 89de mov esi, ebx
0113D311: 4489f2 mov edx, r14d
0113D314: 31c9 xor ecx, ecx
0113D316: 4531c0 xor r8d, r8d
0113D319: 6a00 push 0
0113D31B: 6a02 push 2
0113D31D: e89e793c00 call 0x1504cc0
0113D322: 4883c410 add rsp, 0x10
0113D326: 488b3d1be4860a mov rdi, qword ptr [rip + 0xa86e41b]
0113D32D: 4963c7 movsxd rax, r15d
0113D330: 41ffc6 inc r14d
0113D333: 48c1e004 shl rax, 4
0113D337: c4a178110420 vmovups xmmword ptr [rax + r12], xmm0
0113D33D: 0fb7470a movzx eax, word ptr [rdi + 0xa]
0113D341: 4139c6 cmp r14d, eax
0113D344: 72c4 jb 0x113d30a
0113D346: 4501f5 add r13d, r14d
0113D349: 0fb74708 movzx eax, word ptr [rdi + 8]
0113D34D: ffc3 inc ebx
0113D34F: 39c3 cmp ebx, eax
0113D351: 72ad jb 0x113d300
0113D353: 48833d65c92a0900 cmp qword ptr [rip + 0x92ac965], 0
0113D35B: 740c je 0x113d369
0113D35D: e89e2cecfe call 0
0113D362: 488b3ddfe3860a mov rdi, qword ptr [rip + 0xa86e3df]
0113D369: 807f4802 cmp byte ptr [rdi + 0x48], 2
0113D36D: 4c8b2534cc2a09 mov r12, qword ptr [rip + 0x92acc34]
0113D374: 4c8bbd60ffffff mov r15, qword ptr [rbp - 0xa0]
0113D37B: 4889fb mov rbx, rdi
0113D37E: 0f848c070000 je 0x113db10
0113D384: 488d05bdba2509 lea rax, [rip + 0x925babd]
0113D38B: 488907 mov qword ptr [rdi], rax
0113D38E: 807f4901 cmp byte ptr [rdi + 0x49], 1
0113D392: 0f8495070000 je 0x113db2d
0113D398: 488b7f38 mov rdi, qword ptr [rdi + 0x38]
0113D39C: 4885ff test rdi, rdi
0113D39F: 7406 je 0x113d3a7
0113D3A1: 488b07 mov rax, qword ptr [rdi]
0113D3A4: ff5008 call qword ptr [rax + 8]
0113D3A7: be50000000 mov esi, 0x50
0113D3AC: 4889df mov rdi, rbx
0113D3AF: e8ec7826ff call 0x3a4ca0
0113D3B4: 48c70589e3860a00000000 mov qword ptr [rip + 0xa86e389], 0
0113D3BF: c60576e3860a01 mov byte ptr [rip + 0xa86e376], 1
0113D3C6: e9b2f5ffff jmp 0x113c97d
0113D3CB: 8b051f1ae709 mov eax, dword ptr [rip + 0x9e71a1f]
0113D3D1: 83f804 cmp eax, 4
0113D3D4: 0f859b020000 jne 0x113d675
0113D3DA: 803d776d240d00 cmp byte ptr [rip + 0xd246d77], 0
0113D3E1: 0f858e020000 jne 0x113d675
0113D3E7: 488b05221ae709 mov rax, qword ptr [rip + 0x9e71a22]
0113D3EE: 4885c0 test rax, rax
0113D3F1: 0f847e020000 je 0x113d675
0113D3F7: 8b0d6f89410d mov ecx, dword ptr [rip + 0xd41896f]
0113D3FD: 83c103 add ecx, 3
0113D400: 874820 xchg dword ptr [rax + 0x20], ecx
0113D403: 4c8b7008 mov r14, qword ptr [rax + 8]
0113D407: e9a6f6ffff jmp 0x113cab2
0113D40C: 8b05de19e709 mov eax, dword ptr [rip + 0x9e719de]
0113D412: 83f804 cmp eax, 4
0113D415: 0f854b020000 jne 0x113d666
0113D41B: 803d366d240d00 cmp byte ptr [rip + 0xd246d36], 0
0113D422: 0f853e020000 jne 0x113d666
0113D428: 488b05c919e709 mov rax, qword ptr [rip + 0x9e719c9]
0113D42F: 4885c0 test rax, rax
0113D432: 0f842e020000 je 0x113d666
0113D438: 8b0d2e89410d mov ecx, dword ptr [rip + 0xd41892e]
0113D43E: 83c103 add ecx, 3
0113D441: 874820 xchg dword ptr [rax + 0x20], ecx
0113D444: 488b5808 mov rbx, qword ptr [rax + 8]
0113D448: e9b6f6ffff jmp 0x113cb03
0113D44D: 8b059d19e709 mov eax, dword ptr [rip + 0x9e7199d]
0113D453: 83f804 cmp eax, 4
0113D456: 0f8511020000 jne 0x113d66d
0113D45C: 803df56c240d00 cmp byte ptr [rip + 0xd246cf5], 0
0113D463: 0f852e060000 jne 0x113da97
0113D469: 488b058819e709 mov rax, qword ptr [rip + 0x9e71988]
0113D470: 4885c0 test rax, rax
0113D473: 0f84f4010000 je 0x113d66d
0113D479: 8b0ded88410d mov ecx, dword ptr [rip + 0xd4188ed]
0113D47F: 83c103 add ecx, 3
0113D482: 874820 xchg dword ptr [rax + 0x20], ecx
0113D485: 4c8b6808 mov r13, qword ptr [rax + 8]
0113D489: e90dfaffff jmp 0x113ce9b
0113D48E: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D497: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0113D49E: 80b82c22010001 cmp byte ptr [rax + 0x1222c], 1
0113D4A5: 0f8589f8ffff jne 0x113cd34
0113D4AB: c6802c22010000 mov byte ptr [rax + 0x1222c], 0
0113D4B2: e97df8ffff jmp 0x113cd34
0113D4B7: b901000000 mov ecx, 1
0113D4BC: 31f6 xor esi, esi
0113D4BE: e87de80a00 call 0x11ebd40
0113D4C3: 448aad6fffffff mov r13b, byte ptr [rbp - 0x91]
0113D4CA: 4d85f6 test r14, r14
0113D4CD: 0f8457faffff je 0x113cf2a
0113D4D3: 498b4608 mov rax, qword ptr [r14 + 8]
0113D4D7: 8a4041 mov al, byte ptr [rax + 0x41]
0113D4DA: 4138872a220100 cmp byte ptr [r15 + 0x1222a], al
0113D4E1: 0f8443faffff je 0x113cf2a
0113D4E7: 4188872a220100 mov byte ptr [r15 + 0x1222a], al
0113D4EE: 41808fb323010080 or byte ptr [r15 + 0x123b3], 0x80
0113D4F6: e92ffaffff jmp 0x113cf2a
0113D4FB: 8b1d37e2860a mov ebx, dword ptr [rip + 0xa86e237]
0113D501: 89df mov edi, ebx
0113D503: e8288255ff call 0x695730
0113D508: 84c0 test al, al
0113D50A: 0f846df4ffff je 0x113c97d
0113D510: 48bedd24bb299fc5a9c4 movabs rsi, 0xc4a9c59f29bb24dd
0113D51A: 89df mov edi, ebx
0113D51C: e86fa655ff call 0x697b90
0113D521: 4889c7 mov rdi, rax
0113D524: 48890515e2860a mov qword ptr [rip + 0xa86e215], rax
0113D52B: e84041bb02 call 0x3cf1670
0113D530: 48890511e2860a mov qword ptr [rip + 0xa86e211], rax
0113D537: 4885c0 test rax, rax
0113D53A: 0f841a010000 je 0x113d65a
0113D540: 48833d78c72a0900 cmp qword ptr [rip + 0x92ac778], 0
0113D548: 7405 je 0x113d54f
0113D54A: e8b12aecfe call 0
0113D54F: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D558: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0113D55F: c6802421010001 mov byte ptr [rax + 0x12124], 1
0113D566: 8b0df8e3670d mov ecx, dword ptr [rip + 0xd67e3f8]
0113D56C: 4889c8 mov rax, rcx
0113D56F: 48890dea657d09 mov qword ptr [rip + 0x97d65ea], rcx
0113D576: e91ffdffff jmp 0x113d29a
0113D57B: 4c89bd60ffffff mov qword ptr [rbp - 0xa0], r15
0113D582: 4531ed xor r13d, r13d
0113D585: 4531f6 xor r14d, r14d
0113D588: 31db xor ebx, ebx
0113D58A: 4d89e7 mov r15, r12
0113D58D: 4c872d6418e709 xchg qword ptr [rip + 0x9e71864], r13
0113D594: 4c87357518e709 xchg qword ptr [rip + 0x9e71875], r14
0113D59B: 48871d6618e709 xchg qword ptr [rip + 0x9e71866], rbx
0113D5A2: 448b25c3e3670d mov r12d, dword ptr [rip + 0xd67e3c3]
0113D5A9: 4585e4 test r12d, r12d
0113D5AC: 7411 je 0x113d5bf
0113D5AE: 48c7c7ffffffff mov rdi, 0xffffffffffffffff
0113D5B5: e856a6ca01 call 0x2de7c10
0113D5BA: 41ffcc dec r12d
0113D5BD: 75ef jne 0x113d5ae
0113D5BF: 4d85ed test r13, r13
0113D5C2: 741d je 0x113d5e1
0113D5C4: 4c89ef mov rdi, r13
0113D5C7: 41c7452000000080 mov dword ptr [r13 + 0x20], 0x80000000
0113D5CF: e82c178902 call 0x39ced00
0113D5D4: be28000000 mov esi, 0x28
0113D5D9: 4c89ef mov rdi, r13
0113D5DC: e8bf7626ff call 0x3a4ca0
0113D5E1: 4d85f6 test r14, r14
0113D5E4: 741d je 0x113d603
0113D5E6: 4c89f7 mov rdi, r14
0113D5E9: 41c7462000000080 mov dword ptr [r14 + 0x20], 0x80000000
0113D5F1: e80a178902 call 0x39ced00
0113D5F6: be28000000 mov esi, 0x28
0113D5FB: 4c89f7 mov rdi, r14
0113D5FE: e89d7626ff call 0x3a4ca0
0113D603: 4885db test rbx, rbx
0113D606: 0f8551050000 jne 0x113db5d
0113D60C: e88f178902 call 0x39ceda0
0113D611: bb03000000 mov ebx, 3
0113D616: b802000000 mov eax, 2
0113D61B: f00fb11dcd17e709 lock cmpxchg dword ptr [rip + 0x9e717cd], ebx
0113D623: 0f8555050000 jne 0x113db7e
0113D629: 8b05c117e709 mov eax, dword ptr [rip + 0x9e717c1]
0113D62F: 4d89fc mov r12, r15
0113D632: 4c8bbd60ffffff mov r15, qword ptr [rbp - 0xa0]
0113D639: 85c0 test eax, eax
0113D63B: 0f84b2f2ffff je 0x113c8f3
0113D641: bfe8030000 mov edi, 0x3e8
0113D646: e8959ae207 call 0x8f670e0
0113D64B: 8b059f17e709 mov eax, dword ptr [rip + 0x9e7179f]
0113D651: 85c0 test eax, eax
0113D653: 75ec jne 0x113d641
0113D655: e999f2ffff jmp 0x113c8f3
0113D65A: 488b05ff647d09 mov rax, qword ptr [rip + 0x97d64ff]
0113D661: e925fcffff jmp 0x113d28b
0113D666: 31db xor ebx, ebx
0113D668: e996f4ffff jmp 0x113cb03
0113D66D: 4531ed xor r13d, r13d
0113D670: e926f8ffff jmp 0x113ce9b
0113D675: 4531f6 xor r14d, r14d
0113D678: e935f4ffff jmp 0x113cab2
0113D67D: 488b05e4e4670d mov rax, qword ptr [rip + 0xd67e4e4]
0113D684: 8b0ddee2670d mov ecx, dword ptr [rip + 0xd67e2de]
0113D68A: 488b1cc8 mov rbx, qword ptr [rax + rcx*8]
0113D68E: e970f4ffff jmp 0x113cb03
0113D693: 488b05cee4670d mov rax, qword ptr [rip + 0xd67e4ce]
0113D69A: 8b0dc8e2670d mov ecx, dword ptr [rip + 0xd67e2c8]
0113D6A0: 4c8b2cc8 mov r13, qword ptr [rax + rcx*8]
0113D6A4: e9f2f7ffff jmp 0x113ce9b
0113D6A9: e85229ecfe call 0
0113D6AE: e922f3ffff jmp 0x113c9d5
0113D6B3: e84829ecfe call 0
0113D6B8: e958f3ffff jmp 0x113ca15
0113D6BD: 8a05dd06e709 mov al, byte ptr [rip + 0x9e706dd]
0113D6C3: 84c0 test al, al
0113D6C5: 0f84c2040000 je 0x113db8d
0113D6CB: 488d3d9effe609 lea rdi, [rip + 0x9e6ff9e]
0113D6D2: be01000000 mov esi, 1
0113D6D7: e80494fffe call 0x136ae0
0113D6DC: bfffffffff mov edi, 0xffffffff
0113D6E1: e81aa66f02 call 0x3837d00
0113D6E6: 408ab56fffffff mov sil, byte ptr [rbp - 0x91]
0113D6ED: e980f3ffff jmp 0x113ca72
0113D6F2: 803db3e3670d01 cmp byte ptr [rip + 0xd67e3b3], 1
0113D6F9: 0f8573f3ffff jne 0x113ca72
0113D6FF: 488b0562e4670d mov rax, qword ptr [rip + 0xd67e462]
0113D706: 8b0d5ce2670d mov ecx, dword ptr [rip + 0xd67e25c]
0113D70C: 48833dacc52a0900 cmp qword ptr [rip + 0x92ac5ac], 0
0113D714: 488b1cc8 mov rbx, qword ptr [rax + rcx*8]
0113D718: 0f84bd030000 je 0x113dadb
0113D71E: e8dd28ecfe call 0
0113D723: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D72C: 31f6 xor esi, esi
0113D72E: 4885db test rbx, rbx
0113D731: 488d9570ffffff lea rdx, [rbp - 0x90]
0113D738: 41b801000000 mov r8d, 1
0113D73E: 400f95c6 setne sil
0113D742: 48891a mov qword ptr [rdx], rbx
0113D745: 31c9 xor ecx, ecx
0113D747: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0113D74E: e88dad1c04 call 0x53084e0
0113D753: e8a828ecfe call 0
0113D758: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D761: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0113D768: c6802c22010000 mov byte ptr [rax + 0x1222c], 0
0113D76F: e972ffffff jmp 0x113d6e6
0113D774: e827ae1c04 call 0x53085a0
0113D779: eb07 jmp 0x113d782
0113D77B: 31ff xor edi, edi
0113D77D: e83ecc3605 call 0x64aa3c0
0113D782: 48898560ffffff mov qword ptr [rbp - 0xa0], rax
0113D789: 4883bd60ffffff00 cmp qword ptr [rbp - 0xa0], 0
0113D791: 0f8585f3ffff jne 0x113cb1c
0113D797: e8840d8e00 call 0x1a1e520
0113D79C: 31db xor ebx, ebx
0113D79E: b804000000 mov eax, 4
0113D7A3: f00fb11d4516e709 lock cmpxchg dword ptr [rip + 0x9e71645], ebx
0113D7AB: 0f8489040000 je 0x113dc3a
0113D7B1: bfe8030000 mov edi, 0x3e8
0113D7B6: e82599e207 call 0x8f670e0
0113D7BB: ebe1 jmp 0x113d79e
0113D7BD: 48833dfbc42a0900 cmp qword ptr [rip + 0x92ac4fb], 0
0113D7C5: 7405 je 0x113d7cc
0113D7C7: e83428ecfe call 0
0113D7CC: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D7D5: 488b8d60ffffff mov rcx, qword ptr [rbp - 0xa0]
0113D7DC: 488d9570ffffff lea rdx, [rbp - 0x90]
0113D7E3: be01000000 mov esi, 1
0113D7E8: 4531c0 xor r8d, r8d
0113D7EB: e914010000 jmp 0x113d904
0113D7F0: 803d6169240d01 cmp byte ptr [rip + 0xd246961], 1
0113D7F7: 0f8536f3ffff jne 0x113cb33
0113D7FD: 48833db3c52a0900 cmp qword ptr [rip + 0x92ac5b3], 0
0113D805: 7405 je 0x113d80c
0113D807: e8f427ecfe call 0
0113D80C: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D815: 4883b8e8fbffff00 cmp qword ptr [rax - 0x418], 0
0113D81D: 0f8410f3ffff je 0x113cb33
0113D823: 488d0586cddd0a lea rax, [rip + 0xaddcd86]
0113D82A: e923f3ffff jmp 0x113cb52
0113D82F: e8cc27ecfe call 0
0113D834: e908f3ffff jmp 0x113cb41
0113D839: 803d1869240d01 cmp byte ptr [rip + 0xd246918], 1
0113D840: 0f8529f3ffff jne 0x113cb6f
0113D846: 48833d6ac52a0900 cmp qword ptr [rip + 0x92ac56a], 0
0113D84E: 4d89e5 mov r13, r12
0113D851: 7405 je 0x113d858
0113D853: e8a827ecfe call 0
0113D858: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D861: 4d89ec mov r12, r13
0113D864: 4883b8e8fbffff00 cmp qword ptr [rax - 0x418], 0
0113D86C: 0f84fdf2ffff je 0x113cb6f
0113D872: 488d0537cddd0a lea rax, [rip + 0xaddcd37]
0113D879: e913f3ffff jmp 0x113cb91
0113D87E: e87d27ecfe call 0
0113D883: e9f5f2ffff jmp 0x113cb7d
0113D888: e87327ecfe call 0
0113D88D: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D896: 31f6 xor esi, esi
0113D898: 4d85e4 test r12, r12
0113D89B: 488d9570ffffff lea rdx, [rbp - 0x90]
0113D8A2: 41b801000000 mov r8d, 1
0113D8A8: 400f95c6 setne sil
0113D8AC: 4c8922 mov qword ptr [rdx], r12
0113D8AF: 31c9 xor ecx, ecx
0113D8B1: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0113D8B8: e823ac1c04 call 0x53084e0
0113D8BD: e83e27ecfe call 0
0113D8C2: e945f3ffff jmp 0x113cc0c
0113D8C7: 4584ed test r13b, r13b
0113D8CA: 7407 je 0x113d8d3
0113D8CC: 4c8b3555cbdd0a mov r14, qword ptr [rip + 0xaddcb55]
0113D8D3: 48833de5c32a0900 cmp qword ptr [rip + 0x92ac3e5], 0
0113D8DB: 7405 je 0x113d8e2
0113D8DD: e81e27ecfe call 0
0113D8E2: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D8EB: 488b8d60ffffff mov rcx, qword ptr [rbp - 0xa0]
0113D8F2: 488d9570ffffff lea rdx, [rbp - 0x90]
0113D8F9: be01000000 mov esi, 1
0113D8FE: 41b801000000 mov r8d, 1
0113D904: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0113D90B: 48890a mov qword ptr [rdx], rcx
0113D90E: 4c89f1 mov rcx, r14
0113D911: e8caab1c04 call 0x53084e0
0113D916: 448aad6fffffff mov r13b, byte ptr [rbp - 0x91]
0113D91D: e9b7f3ffff jmp 0x113ccd9
0113D922: e8d926ecfe call 0
0113D927: 64488b042500000000 mov rax, qword ptr fs:[0]
0113D930: 488b8d60ffffff mov rcx, qword ptr [rbp - 0xa0]
0113D937: 488d9570ffffff lea rdx, [rbp - 0x90]
0113D93E: be01000000 mov esi, 1
0113D943: 4531c0 xor r8d, r8d
0113D946: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0113D94D: 48890a mov qword ptr [rdx], rcx
0113D950: 4c89f1 mov rcx, r14
0113D953: e888ab1c04 call 0x53084e0
0113D958: e8a326ecfe call 0
0113D95D: e943f3ffff jmp 0x113cca5
0113D962: 488bbd60ffffff mov rdi, qword ptr [rbp - 0xa0]
0113D969: e872ac1c04 call 0x53085e0
0113D96E: e902f8ffff jmp 0x113d175
0113D973: 4869c060010000 imul rax, rax, 0x160
0113D97A: 4c8d353f3ce709 lea r14, [rip + 0x9e73c3f]
0113D981: 4901c6 add r14, rax
0113D984: 4c89f7 mov rdi, r14
0113D987: e8846d0a04 call 0x51e4710
0113D98C: 4983c658 add r14, 0x58
0113D990: 49ffcf dec r15
0113D993: 75ef jne 0x113d984
0113D995: e90bf4ffff jmp 0x113cda5
0113D99A: e86126ecfe call 0
0113D99F: e9dff7ffff jmp 0x113d183
0113D9A4: e85726ecfe call 0
0113D9A9: e9f3f7ffff jmp 0x113d1a1
0113D9AE: e84d26ecfe call 0
0113D9B3: e908f8ffff jmp 0x113d1c0
0113D9B8: 803dede0670d00 cmp byte ptr [rip + 0xd67e0ed], 0
0113D9BF: 0f8537f8ffff jne 0x113d1fc
0113D9C5: e8e6b11c04 call 0x5308bb0
0113D9CA: 488bb560ffffff mov rsi, qword ptr [rbp - 0xa0]
0113D9D1: 4889c7 mov rdi, rax
0113D9D4: e8e716e201 call 0x2f5f0c0
0113D9D9: 48833ddfc22a0900 cmp qword ptr [rip + 0x92ac2df], 0
0113D9E1: 7405 je 0x113d9e8
0113D9E3: e81826ecfe call 0
0113D9E8: 488b8560ffffff mov rax, qword ptr [rbp - 0xa0]
0113D9EF: 488b5008 mov rdx, qword ptr [rax + 8]
0113D9F3: 4885d2 test rdx, rdx
0113D9F6: 7447 je 0x113da3f
0113D9F8: 0fb74212 movzx eax, word ptr [rdx + 0x12]
0113D9FC: ffc8 dec eax
0113D9FE: 663b054be2670d cmp ax, word ptr [rip + 0xd67e24b]
0113DA05: 7338 jae 0x113da3f
0113DA07: 64488b042500000000 mov rax, qword ptr fs:[0]
0113DA10: 488b8d60ffffff mov rcx, qword ptr [rbp - 0xa0]
0113DA17: 41b883000000 mov r8d, 0x83
0113DA1D: 31f6 xor esi, esi
0113DA1F: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0113DA26: 8b4118 mov eax, dword ptr [rcx + 0x18]
0113DA29: 8b491c mov ecx, dword ptr [rcx + 0x1c]
0113DA2C: 48c1e120 shl rcx, 0x20
0113DA30: c6872421010001 mov byte ptr [rdi + 0x12124], 1
0113DA37: 4809c1 or rcx, rax
0113DA3A: e8511e10ff call 0x23f890
0113DA3F: 488bb560ffffff mov rsi, qword ptr [rbp - 0xa0]
0113DA46: bf01000000 mov edi, 1
0113DA4B: 31d2 xor edx, edx
0113DA4D: e8eeff3b05 call 0x64fda40
0113DA52: e9caf7ffff jmp 0x113d221
0113DA57: 4531ed xor r13d, r13d
0113DA5A: 8b059013e709 mov eax, dword ptr [rip + 0x9e71390]
0113DA60: 83f804 cmp eax, 4
0113DA63: 752a jne 0x113da8f
0113DA65: 803dec66240d00 cmp byte ptr [rip + 0xd2466ec], 0
0113DA6C: 7521 jne 0x113da8f
0113DA6E: 488b059b13e709 mov rax, qword ptr [rip + 0x9e7139b]
0113DA75: 4885c0 test rax, rax
0113DA78: 7415 je 0x113da8f
0113DA7A: 8b0dec82410d mov ecx, dword ptr [rip + 0xd4182ec]
0113DA80: 83c103 add ecx, 3
0113DA83: 874820 xchg dword ptr [rax + 0x20], ecx
0113DA86: 4c8b7008 mov r14, qword ptr [rax + 8]
0113DA8A: e94cf4ffff jmp 0x113cedb
0113DA8F: 4531f6 xor r14d, r14d
0113DA92: e944f4ffff jmp 0x113cedb
0113DA97: 4531ed xor r13d, r13d
0113DA9A: e909f4ffff jmp 0x113cea8
0113DA9F: 803d06e0670d00 cmp byte ptr [rip + 0xd67e006], 0
0113DAA6: 488d0d1bcbdd0a lea rcx, [rip + 0xaddcb1b]
0113DAAD: 488d0574c9dd0a lea rax, [rip + 0xaddc974]
0113DAB4: 480f45c1 cmovne rax, rcx
0113DAB8: e91bf4ffff jmp 0x113ced8
0113DABD: 803de8df670d00 cmp byte ptr [rip + 0xd67dfe8], 0
0113DAC4: 488d0dfdcadd0a lea rcx, [rip + 0xaddcafd]
0113DACB: 488d0556c9dd0a lea rax, [rip + 0xaddc956]
0113DAD2: 480f45c1 cmovne rax, rcx
0113DAD6: e9d4efffff jmp 0x113caaf
0113DADB: 64488b042500000000 mov rax, qword ptr fs:[0]
0113DAE4: 31f6 xor esi, esi
0113DAE6: 4885db test rbx, rbx
0113DAE9: 488d9570ffffff lea rdx, [rbp - 0x90]
0113DAF0: 41b801000000 mov r8d, 1
0113DAF6: 400f95c6 setne sil
0113DAFA: 48891a mov qword ptr [rdx], rbx
0113DAFD: 31c9 xor ecx, ecx
0113DAFF: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0113DB06: e8d5a91c04 call 0x53084e0
0113DB0B: e948fcffff jmp 0x113d758
0113DB10: 488b4718 mov rax, qword ptr [rdi + 0x18]
0113DB14: 4885c0 test rax, rax
0113DB17: 0f8467f8ffff je 0x113d384
0113DB1D: 4889c7 mov rdi, rax
0113DB20: e87b7126ff call 0x3a4ca0
0113DB25: 4889df mov rdi, rbx
0113DB28: e957f8ffff jmp 0x113d384
0113DB2D: 488b7f18 mov rdi, qword ptr [rdi + 0x18]
0113DB31: 4885ff test rdi, rdi
0113DB34: 7405 je 0x113db3b
0113DB36: e8657126ff call 0x3a4ca0
0113DB3B: 4c8b2566c42a09 mov r12, qword ptr [rip + 0x92ac466]
0113DB42: 4c8bbd60ffffff mov r15, qword ptr [rbp - 0xa0]
0113DB49: 4889df mov rdi, rbx
0113DB4C: 48c7431800000000 mov qword ptr [rbx + 0x18], 0
0113DB54: c6434900 mov byte ptr [rbx + 0x49], 0
0113DB58: e93bf8ffff jmp 0x113d398
0113DB5D: 4889df mov rdi, rbx
0113DB60: c7432000000080 mov dword ptr [rbx + 0x20], 0x80000000
0113DB67: e894118902 call 0x39ced00
0113DB6C: be28000000 mov esi, 0x28
0113DB71: 4889df mov rdi, rbx
0113DB74: e8277126ff call 0x3a4ca0
0113DB79: e98efaffff jmp 0x113d60c
0113DB7E: bfe8030000 mov edi, 0x3e8
0113DB83: e85895e207 call 0x8f670e0
0113DB88: e989faffff jmp 0x113d616
0113DB8D: 488d3d0c02e709 lea rdi, [rip + 0x9e7020c]
0113DB94: e89789e207 call 0x8f66530
0113DB99: 85c0 test eax, eax
0113DB9B: 0f842afbffff je 0x113d6cb
0113DBA1: 48833d1fc12a0900 cmp qword ptr [rip + 0x92ac11f], 0
0113DBA9: 7405 je 0x113dbb0
0113DBAB: e85024ecfe call 0
0113DBB0: 64488b042500000000 mov rax, qword ptr fs:[0]
0113DBB9: 48833d0fc12a0900 cmp qword ptr [rip + 0x92ac10f], 0
0113DBC1: 488b98e0ffffff mov rbx, qword ptr [rax - 0x20]
0113DBC8: 7405 je 0x113dbcf
0113DBCA: e83124ecfe call 0
0113DBCF: 64488b042500000000 mov rax, qword ptr fs:[0]
0113DBD8: 48833df8c02a0900 cmp qword ptr [rip + 0x92ac0f8], 0
0113DBE0: 440fb6b008fcffff movzx r14d, byte ptr [rax - 0x3f8]
0113DBE8: 7405 je 0x113dbef
0113DBEA: e81124ecfe call 0
0113DBEF: 64488b042500000000 mov rax, qword ptr fs:[0]
0113DBF8: 4883fb01 cmp rbx, 1
0113DBFC: 488d0d6d27290d lea rcx, [rip + 0xd29276d]
0113DC03: 488d3d66fae609 lea rdi, [rip + 0x9e6fa66]
0113DC0A: ba30070000 mov edx, 0x730
0113DC0F: 4183deff sbb r14d, -1
0113DC13: 0fb680bcfeffff movzx eax, byte ptr [rax - 0x144]
0113DC1A: 4401f0 add eax, r14d
0113DC1D: c1e003 shl eax, 3
0113DC20: 488b3408 mov rsi, qword ptr [rax + rcx]
0113DC24: e8179ce207 call 0x8f67840
0113DC29: 488d3d7001e709 lea rdi, [rip + 0x9e70170]
0113DC30: e80b89e207 call 0x8f66540
0113DC35: e991faffff jmp 0x113d6cb
0113DC3A: 64488b042500000000 mov rax, qword ptr fs:[0]
0113DC43: 8b8050edffff mov eax, dword ptr [rax - 0x12b0]
0113DC49: 4883f801 cmp rax, 1
0113DC4D: 770b ja 0x113dc5a
0113DC4F: 488d0da2d5620d lea rcx, [rip + 0xd62d5a2]
0113DC56: c6040800 mov byte ptr [rax + rcx], 0
0113DC5A: 64488b042500000000 mov rax, qword ptr fs:[0]
0113DC63: c78050edffffffffffff mov dword ptr [rax - 0x12b0], 0xffffffff
0113DC6D: e9cde8ffff jmp 0x113c53f
0113DC72: cc int3
0113DC73: cc int3
0113DC74: cc int3
0113DC75: cc int3
0113DC76: cc int3
0113DC77: cc int3
0113DC78: cc int3
0113DC79: cc int3
0113DC7A: cc int3
0113DC7B: cc int3
0113DC7C: cc int3
0113DC7D: cc int3
0113DC7E: cc int3
0113DC7F: cc int3
0113DC80: 55 push rbp
0113DC81: 4889e5 mov rbp, rsp
0113DC84: 53 push rbx
0113DC85: 50 push rax
0113DC86: 488d1d635b230b lea rbx, [rip + 0xb235b63]
0113DC8D: 4889df mov rdi, rbx
0113DC90: e8bb33ecfe call 0x1050
0113DC95: 4889df mov rdi, rbx
0113DC98: e8b333ecfe call 0x1050
0113DC9D: 488b1d7463a609 mov rbx, qword ptr [rip + 0x9a66374]
0113DCA4: 4883fbff cmp rbx, -1
0113DCA8: 0f95c0 setne al
0113DCAB: 22058f0e280d and al, byte ptr [rip + 0xd280e8f]
0113DCB1: 3c01 cmp al, 1
0113DCB3: 751b jne 0x113dcd0
0113DCB5: 83e30f and ebx, 0xf
0113DCB8: e80389e207 call 0x8f665c0
0113DCBD: 488d0cdb lea rcx, [rbx + rbx*8]
0113DCC1: 488d156805280d lea rdx, [rip + 0xd280568]
0113DCC8: c1e104 shl ecx, 4
0113DCCB: 4889441128 mov qword ptr [rcx + rdx + 0x28], rax
0113DCD0: e8ab1a2d07 call 0x840f780
0113DCD5: 488d1d145b230b lea rbx, [rip + 0xb235b14]
0113DCDC: 4889df mov rdi, rbx
0113DCDF: e81c33ecfe call 0x1000
0113DCE4: e847a777ff call 0x8b8430
0113DCE9: 4889df mov rdi, rbx
0113DCEC: e85f33ecfe call 0x1050
0113DCF1: e82a26e105 call 0x6f50320
0113DCF6: 488d3db38c670c lea rdi, [rip + 0xc678cb3]
