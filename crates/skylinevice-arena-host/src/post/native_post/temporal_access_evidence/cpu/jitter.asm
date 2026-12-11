062EAB90: 55 push rbp
062EAB91: 4889e5 mov rbp, rsp
062EAB94: 4156 push r14
062EAB96: 53 push rbx
062EAB97: 4883ec60 sub rsp, 0x60
062EAB9B: 488b1d06f40f04 mov rbx, qword ptr [rip + 0x40ff406]
062EABA2: 488b03 mov rax, qword ptr [rbx]
062EABA5: 488945e8 mov qword ptr [rbp - 0x18], rax
062EABA9: 48630538c43c08 movsxd rax, dword ptr [rip + 0x83cc438]
062EABB0: 8b97b0010000 mov edx, dword ptr [rdi + 0x1b0]
062EABB6: 8b8c87b4010000 mov ecx, dword ptr [rdi + rax*4 + 0x1b4]
062EABBD: 83fa01 cmp edx, 1
062EABC0: 0f84e3000000 je 0x62eaca9
062EABC6: 83fa03 cmp edx, 3
062EABC9: 0f8498000000 je 0x62eac67
062EABCF: c5f057c9 vxorps xmm1, xmm1, xmm1
062EABD3: 83fa02 cmp edx, 2
062EABD6: 0f85f8000000 jne 0x62eacd4
062EABDC: 85c9 test ecx, ecx
062EABDE: 0f84e7000000 je 0x62eaccb
062EABE4: c5fa100dbc0d9903 vmovss xmm1, dword ptr [rip + 0x3990dbc]
062EABEC: 89ce mov esi, ecx
062EABEE: 89ca mov edx, ecx
062EABF0: c5f857c0 vxorps xmm0, xmm0, xmm0
062EABF4: 4189f0 mov r8d, esi
062EABF7: d1ea shr edx, 1
062EABF9: 4183e001 and r8d, 1
062EABFD: c4c1622ad0 vcvtsi2ss xmm2, xmm3, r8d
062EAC02: c5ea5ed1 vdivss xmm2, xmm2, xmm1
062EAC06: c5f258c9 vaddss xmm1, xmm1, xmm1
062EAC0A: c5ea58c0 vaddss xmm0, xmm2, xmm0
062EAC0E: 83fe01 cmp esi, 1
062EAC11: 89d6 mov esi, edx
062EAC13: 77df ja 0x62eabf4
062EAC15: c5fa101517299903 vmovss xmm2, dword ptr [rip + 0x3992917]
062EAC1D: baabaaaaaa mov edx, 0xaaaaaaab
062EAC22: c5f057c9 vxorps xmm1, xmm1, xmm1
062EAC26: c5f828da vmovaps xmm3, xmm2
062EAC2A: 89ce mov esi, ecx
062EAC2C: 4189c9 mov r9d, ecx
062EAC2F: 480faff2 imul rsi, rdx
062EAC33: 48c1ee21 shr rsi, 0x21
062EAC37: 448d0476 lea r8d, [rsi + rsi*2]
062EAC3B: 4529c1 sub r9d, r8d
062EAC3E: c4c1522ae1 vcvtsi2ss xmm4, xmm5, r9d
062EAC43: c5da5ee3 vdivss xmm4, xmm4, xmm3
062EAC47: c5e259da vmulss xmm3, xmm3, xmm2
062EAC4B: c5da58c9 vaddss xmm1, xmm4, xmm1
062EAC4F: 83f902 cmp ecx, 2
062EAC52: 89f1 mov ecx, esi
062EAC54: 77d4 ja 0x62eac2a
062EAC56: c4e37921c110 vinsertps xmm0, xmm0, xmm1, 0x10
062EAC5C: c4e279180d9f0f9903 vbroadcastss xmm1, dword ptr [rip + 0x3990f9f]
062EAC65: eb3c jmp 0x62eaca3
062EAC67: 89c9 mov ecx, ecx
062EAC69: c4e279180d920f9903 vbroadcastss xmm1, dword ptr [rip + 0x3990f92]
062EAC72: c4e1fa2ac1 vcvtsi2ss xmm0, xmm0, rcx
062EAC77: c4e27918c0 vbroadcastss xmm0, xmm0
062EAC7C: c4e2719a059b6f7d03 vfmsub132ps xmm0, xmm1, xmmword ptr [rip + 0x37d6f9b]
062EAC85: c4e3790ad00b vroundss xmm2, xmm0, xmm0, 0xb
062EAC8B: c5fa5cd2 vsubss xmm2, xmm0, xmm2
062EAC8F: c5fa16c0 vmovshdup xmm0, xmm0
062EAC93: c4e3790ad80b vroundss xmm3, xmm0, xmm0, 0xb
062EAC99: c5fa5cc3 vsubss xmm0, xmm0, xmm3
062EAC9D: c4e36921c010 vinsertps xmm0, xmm2, xmm0, 0x10
062EACA3: c5f858c9 vaddps xmm1, xmm0, xmm1
062EACA7: eb2b jmp 0x62eacd4
062EACA9: c5fc10056f399a03 vmovups ymm0, ymmword ptr [rip + 0x39a396f]
062EACB1: c5fc101587609903 vmovups ymm2, ymmword ptr [rip + 0x3996087]
062EACB9: c5fc1145a0 vmovups ymmword ptr [rbp - 0x60], ymm0
062EACBE: c5fc1155c0 vmovups ymmword ptr [rbp - 0x40], ymm2
062EACC3: c5fb104ccda0 vmovsd xmm1, qword ptr [rbp + rcx*8 - 0x60]
062EACC9: eb09 jmp 0x62eacd4
062EACCB: c4e279180d300f9903 vbroadcastss xmm1, dword ptr [rip + 0x3990f30]
062EACD4: 48c1e004 shl rax, 4
062EACD8: 48833db8ef0f0400 cmp qword ptr [rip + 0x40fefb8], 0
062EACE0: c4e3710c8407900100000c vblendps xmm0, xmm1, xmmword ptr [rdi + rax + 0x190], 0xc
062EACEB: c5f811840790010000 vmovups xmmword ptr [rdi + rax + 0x190], xmm0
062EACF4: 7574 jne 0x62ead6a
062EACF6: 64488b042500000000 mov rax, qword ptr fs:[0]
062EACFF: 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
062EAD05: a806 test al, 6
062EAD07: 7509 jne 0x62ead12
062EAD09: b958000000 mov ecx, 0x58
062EAD0E: a820 test al, 0x20
062EAD10: 7405 je 0x62ead17
062EAD12: b95c000000 mov ecx, 0x5c
062EAD17: c5f05905c1947c03 vmulps xmm0, xmm1, xmmword ptr [rip + 0x37c94c1]
062EAD1F: 488d056ac23c08 lea rax, [rip + 0x83cc26a]
062EAD26: c4e2791815550a9903 vbroadcastss xmm2, dword ptr [rip + 0x3990a55]
062EAD2F: 48630401 movsxd rax, dword ptr [rcx + rax]
062EAD33: c5f81344c70c vmovlps qword ptr [rdi + rax*8 + 0xc], xmm0
062EAD39: c5fb104f1c vmovsd xmm1, qword ptr [rdi + 0x1c]
062EAD3E: c5f85cc9 vsubps xmm1, xmm0, xmm1
062EAD42: c5f059ca vmulps xmm1, xmm1, xmm2
062EAD46: c5f8134cc724 vmovlps qword ptr [rdi + rax*8 + 0x24], xmm1
062EAD4C: c5f813471c vmovlps qword ptr [rdi + 0x1c], xmm0
062EAD51: 488b03 mov rax, qword ptr [rbx]
062EAD54: 483b45e8 cmp rax, qword ptr [rbp - 0x18]
062EAD58: 7509 jne 0x62ead63
062EAD5A: 4883c460 add rsp, 0x60
062EAD5E: 5b pop rbx
062EAD5F: 415e pop r14
062EAD61: 5d pop rbp
062EAD62: c3 ret
062EAD63: e898dcc702 call 0x8f68a00
062EAD68: 0f0b ud2
062EAD6A: 4989fe mov r14, rdi
062EAD6D: c5f8294d90 vmovaps xmmword ptr [rbp - 0x70], xmm1
062EAD72: e88952d1f9 call 0
062EAD77: 64488b042500000000 mov rax, qword ptr fs:[0]
062EAD80: c5f8284d90 vmovaps xmm1, xmmword ptr [rbp - 0x70]
062EAD85: 4c89f7 mov rdi, r14
062EAD88: f68010ffffff06 test byte ptr [rax - 0xf0], 6
062EAD8F: 7581 jne 0x62ead12
062EAD91: e86a52d1f9 call 0
062EAD96: 64488b042500000000 mov rax, qword ptr fs:[0]
062EAD9F: c5f8284d90 vmovaps xmm1, xmmword ptr [rbp - 0x70]
062EADA4: 4c89f7 mov rdi, r14
062EADA7: 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
062EADAD: e957ffffff jmp 0x62ead09
