062EAE60: 55 push rbp
062EAE61: 4889e5 mov rbp, rsp
062EAE64: 4157 push r15
062EAE66: 4156 push r14
062EAE68: 4155 push r13
062EAE6A: 4154 push r12
062EAE6C: 53 push rbx
062EAE6D: 4881ecd8010000 sub rsp, 0x1d8
062EAE74: 488b052df10f04 mov rax, qword ptr [rip + 0x40ff12d]
062EAE7B: 4889bd00feffff mov qword ptr [rbp - 0x200], rdi
062EAE82: 48833d36ee0f0400 cmp qword ptr [rip + 0x40fee36], 0
062EAE8A: 4989d7 mov r15, rdx
062EAE8D: 4989f6 mov r14, rsi
062EAE90: 488b00 mov rax, qword ptr [rax]
062EAE93: 488945d0 mov qword ptr [rbp - 0x30], rax
062EAE97: 7405 je 0x62eae9e
062EAE99: e86251d1f9 call 0
062EAE9E: 64488b042500000000 mov rax, qword ptr fs:[0]
062EAEA7: 4c8dad70feffff lea r13, [rbp - 0x190]
062EAEAE: bab0000000 mov edx, 0xb0
062EAEB3: 4c89fe mov rsi, r15
062EAEB6: 4c89ef mov rdi, r13
062EAEB9: 4c8ba0d8ffffff mov r12, qword ptr [rax - 0x28]
062EAEC0: e87bc9c702 call 0x8f67840
062EAEC5: c4c17a104548 vmovss xmm0, dword ptr [r13 + 0x48]
062EAECB: 418a453d mov al, byte ptr [r13 + 0x3d]
062EAECF: 88856ffeffff mov byte ptr [rbp - 0x191], al
062EAED5: c5f828c8 vmovaps xmm1, xmm0
062EAED9: 84c0 test al, al
062EAEDB: 7509 jne 0x62eaee6
062EAEDD: c4c17a108ea0000000 vmovss xmm1, dword ptr [r14 + 0xa0]
062EAEE6: c4e2791815d12e9903 vbroadcastss xmm2, dword ptr [rip + 0x3992ed1]
062EAEEF: c5f25cc8 vsubss xmm1, xmm1, xmm0
062EAEF3: c5f054ca vandps xmm1, xmm1, xmm2
062EAEF7: c4c1782e8ea4000000 vucomiss xmm1, dword ptr [r14 + 0xa4]
062EAF00: 760e jbe 0x62eaf10
062EAF02: c685adfeffff01 mov byte ptr [rbp - 0x153], 1
062EAF09: c6856ffeffff01 mov byte ptr [rbp - 0x191], 1
062EAF10: 418b8e14010000 mov ecx, dword ptr [r14 + 0x114]
062EAF17: 0fb605ea680e05 movzx eax, byte ptr [rip + 0x50e68ea]
062EAF1E: c4e2791815b5f39803 vbroadcastss xmm2, dword ptr [rip + 0x398f3b5]
062EAF27: 498d9e90010000 lea rbx, [r14 + 0x190]
062EAF2E: 83e1fb and ecx, 0xfffffffb
062EAF31: 48833d5fed0f0400 cmp qword ptr [rip + 0x40fed5f], 0
062EAF39: 8d0481 lea eax, [rcx + rax*4]
062EAF3C: 41898614010000 mov dword ptr [r14 + 0x114], eax
062EAF43: c4c17a1186a0000000 vmovss dword ptr [r14 + 0xa0], xmm0
062EAF4C: 410fb6473e movzx eax, byte ptr [r15 + 0x3e]
062EAF51: 41898618010000 mov dword ptr [r14 + 0x118], eax
062EAF58: 0fb685d0feffff movzx eax, byte ptr [rbp - 0x130]
062EAF5F: 41898600010000 mov dword ptr [r14 + 0x100], eax
062EAF66: c4c17b104644 vmovsd xmm0, qword ptr [r14 + 0x44]
062EAF6C: c5f85bc0 vcvtdq2ps xmm0, xmm0
062EAF70: c5e85ee0 vdivps xmm4, xmm2, xmm0
062EAF74: c4c17b10464c vmovsd xmm0, qword ptr [r14 + 0x4c]
062EAF7A: c5f85bc0 vcvtdq2ps xmm0, xmm0
062EAF7E: c5e85ee8 vdivps xmm5, xmm2, xmm0
062EAF82: 0f85d81c0000 jne 0x62ecc60
062EAF88: 64488b042500000000 mov rax, qword ptr fs:[0]
062EAF91: 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
062EAF97: a806 test al, 6
062EAF99: 7509 jne 0x62eafa4
062EAF9B: b958000000 mov ecx, 0x58
062EAFA0: a820 test al, 0x20
062EAFA2: 7405 je 0x62eafa9
062EAFA4: b95c000000 mov ecx, 0x5c
062EAFA9: c4c17b104644 vmovsd xmm0, qword ptr [r14 + 0x44]
062EAFAF: 498d86b8000000 lea rax, [r14 + 0xb8]
062EAFB6: 4531ed xor r13d, r13d
062EAFB9: 48898508feffff mov qword ptr [rbp - 0x1f8], rax
062EAFC0: 488d05c9bf3c08 lea rax, [rip + 0x83cbfc9]
062EAFC7: 48630401 movsxd rax, dword ptr [rcx + rax]
062EAFCB: 48c1e004 shl rax, 4
062EAFCF: c5f85bc0 vcvtdq2ps xmm0, xmm0
062EAFD3: c5f8101c03 vmovups xmm3, xmmword ptr [rbx + rax]
062EAFD8: c5fa104c0304 vmovss xmm1, dword ptr [rbx + rax + 4]
062EAFDE: 0fb6856ffeffff movzx eax, byte ptr [rbp - 0x191]
062EAFE5: 488d1d14700e05 lea rbx, [rip + 0x50e7014]
062EAFEC: c5f816c4 vmovlhps xmm0, xmm0, xmm4
062EAFF0: c4c1781186b8000000 vmovups xmmword ptr [r14 + 0xb8], xmm0
062EAFF9: c4c17b10464c vmovsd xmm0, qword ptr [r14 + 0x4c]
062EAFFF: c5fa118d40feffff vmovss dword ptr [rbp - 0x1c0], xmm1
062EB007: c5f8299d30feffff vmovaps xmmword ptr [rbp - 0x1d0], xmm3
062EB00F: c5f85bc0 vcvtdq2ps xmm0, xmm0
062EB013: c5f816cd vmovlhps xmm1, xmm0, xmm5
062EB017: c5d859c0 vmulps xmm0, xmm4, xmm0
062EB01B: c5fb102565989a03 vmovsd xmm4, qword ptr [rip + 0x39a9865]
062EB023: c4c178118ed8000000 vmovups xmmword ptr [r14 + 0xd8], xmm1
062EB02C: c5f96e0de47cd505 vmovd xmm1, dword ptr [rip + 0x5d57ce4]
062EB034: c5f8298510feffff vmovaps xmmword ptr [rbp - 0x1f0], xmm0
062EB03C: c5fa16c0 vmovshdup xmm0, xmm0
062EB040: c5f8298520feffff vmovaps xmmword ptr [rbp - 0x1e0], xmm0
062EB048: c4e371220dfe97a80601 vpinsrd xmm1, xmm1, dword ptr [rip + 0x6a897fe], 1
062EB052: c5f85bc9 vcvtdq2ps xmm1, xmm1
062EB056: c5e85ed1 vdivps xmm2, xmm2, xmm1
062EB05A: c5f016ca vmovlhps xmm1, xmm1, xmm2
062EB05E: c5fa101542099903 vmovss xmm2, dword ptr [rip + 0x3990942]
062EB066: c4c178118ec8000000 vmovups xmmword ptr [r14 + 0xc8], xmm1
062EB06F: c4c178139ef8000000 vmovlps qword ptr [r14 + 0xf8], xmm3
062EB078: c5fa101d5cf29803 vmovss xmm3, dword ptr [rip + 0x398f25c]
062EB080: c5f8108dc0feffff vmovups xmm1, xmmword ptr [rbp - 0x140]
062EB088: c4c178138ee8000000 vmovlps qword ptr [r14 + 0xe8], xmm1
062EB091: c4c379178ef000000002 vextractps dword ptr [r14 + 0xf0], xmm1, 2
062EB09B: 4589aef4000000 mov dword ptr [r14 + 0xf4], r13d
062EB0A2: 4189861c010000 mov dword ptr [r14 + 0x11c], eax
062EB0A9: c5f057c9 vxorps xmm1, xmm1, xmm1
062EB0AD: c5fc114da0 vmovups ymmword ptr [rbp - 0x60], ymm1
062EB0B2: c4e279180d052d9903 vbroadcastss xmm1, dword ptr [rip + 0x3992d05]
062EB0BB: 44896dc0 mov dword ptr [rbp - 0x40], r13d
062EB0BF: c4a13a2a04eb vcvtsi2ss xmm0, xmm8, dword ptr [rbx + r13*8]
062EB0C5: c5f828eb vmovaps xmm5, xmm3
062EB0C9: c4a13a2a74eb04 vcvtsi2ss xmm6, xmm8, dword ptr [rbx + r13*8 + 4]
062EB0D0: c5fa588530feffff vaddss xmm0, xmm0, dword ptr [rbp - 0x1d0]
062EB0D8: c5fa598510feffff vmulss xmm0, xmm0, dword ptr [rbp - 0x1f0]
062EB0E0: c5f854c1 vandps xmm0, xmm0, xmm1
062EB0E4: c5fa5dfa vminss xmm7, xmm0, xmm2
062EB0E8: c5c25ac7 vcvtss2sd xmm0, xmm7, xmm7
062EB0EC: c5f92ee0 vucomisd xmm4, xmm0
062EB0F0: 0f878f000000 ja 0x62eb185
062EB0F6: c5c2590562269903 vmulss xmm0, xmm7, dword ptr [rip + 0x3992662]
062EB0FE: c5fa11b550feffff vmovss dword ptr [rbp - 0x1b0], xmm6
062EB106: c5fa11bd68feffff vmovss dword ptr [rbp - 0x198], xmm7
062EB10E: c5fa118558feffff vmovss dword ptr [rbp - 0x1a8], xmm0
062EB116: e845d8c702 call 0x8f68960
062EB11B: c5fa118564feffff vmovss dword ptr [rbp - 0x19c], xmm0
062EB123: c5fa108568feffff vmovss xmm0, dword ptr [rbp - 0x198]
062EB12B: c5fa59051d0f9903 vmulss xmm0, xmm0, dword ptr [rip + 0x3990f1d]
062EB133: c5fa118568feffff vmovss dword ptr [rbp - 0x198], xmm0
062EB13B: e820d8c702 call 0x8f68960
062EB140: c5fa108d68feffff vmovss xmm1, dword ptr [rbp - 0x198]
062EB148: c5fa598564feffff vmulss xmm0, xmm0, dword ptr [rbp - 0x19c]
062EB150: c5f2598d58feffff vmulss xmm1, xmm1, dword ptr [rbp - 0x1a8]
062EB158: c5fa10b550feffff vmovss xmm6, dword ptr [rbp - 0x1b0]
062EB160: c5fb102520979a03 vmovsd xmm4, qword ptr [rip + 0x39a9720]
062EB168: c5fa101d6cf19803 vmovss xmm3, dword ptr [rip + 0x398f16c]
062EB170: c5fa101530089903 vmovss xmm2, dword ptr [rip + 0x3990830]
062EB178: c5fa5ee9 vdivss xmm5, xmm0, xmm1
062EB17C: c4e279180d3b2c9903 vbroadcastss xmm1, dword ptr [rip + 0x3992c3b]
062EB185: c5ca588540feffff vaddss xmm0, xmm6, dword ptr [rbp - 0x1c0]
062EB18D: c5fa598520feffff vmulss xmm0, xmm0, dword ptr [rbp - 0x1e0]
062EB195: c5f854c1 vandps xmm0, xmm0, xmm1
062EB199: c5fa5df2 vminss xmm6, xmm0, xmm2
062EB19D: c5ca5ac6 vcvtss2sd xmm0, xmm6, xmm6
062EB1A1: c5f92ee0 vucomisd xmm4, xmm0
062EB1A5: c5f828c3 vmovaps xmm0, xmm3
062EB1A9: 0f878f000000 ja 0x62eb23e
062EB1AF: c5ca5905a9259903 vmulss xmm0, xmm6, dword ptr [rip + 0x39925a9]
062EB1B7: c5fa11ad50feffff vmovss dword ptr [rbp - 0x1b0], xmm5
062EB1BF: c5fa11b568feffff vmovss dword ptr [rbp - 0x198], xmm6
062EB1C7: c5fa118558feffff vmovss dword ptr [rbp - 0x1a8], xmm0
062EB1CF: e88cd7c702 call 0x8f68960
062EB1D4: c5fa118564feffff vmovss dword ptr [rbp - 0x19c], xmm0
062EB1DC: c5fa108568feffff vmovss xmm0, dword ptr [rbp - 0x198]
062EB1E4: c5fa5905640e9903 vmulss xmm0, xmm0, dword ptr [rip + 0x3990e64]
062EB1EC: c5fa118568feffff vmovss dword ptr [rbp - 0x198], xmm0
062EB1F4: e867d7c702 call 0x8f68960
062EB1F9: c5fa108d68feffff vmovss xmm1, dword ptr [rbp - 0x198]
062EB201: c5fa598564feffff vmulss xmm0, xmm0, dword ptr [rbp - 0x19c]
062EB209: c5f2598d58feffff vmulss xmm1, xmm1, dword ptr [rbp - 0x1a8]
062EB211: c5fa10ad50feffff vmovss xmm5, dword ptr [rbp - 0x1b0]
062EB219: c5fb102567969a03 vmovsd xmm4, qword ptr [rip + 0x39a9667]
062EB221: c5fa101db3f09803 vmovss xmm3, dword ptr [rip + 0x398f0b3]
062EB229: c5fa101577079903 vmovss xmm2, dword ptr [rip + 0x3990777]
062EB231: c5fa5ec1 vdivss xmm0, xmm0, xmm1
062EB235: c4e279180d822b9903 vbroadcastss xmm1, dword ptr [rip + 0x3992b82]
062EB23E: c5fa59c5 vmulss xmm0, xmm0, xmm5
062EB242: c4a17a1144ada0 vmovss dword ptr [rbp + r13*4 - 0x60], xmm0
062EB249: 49ffc5 inc r13
062EB24C: 4983fd09 cmp r13, 9
062EB250: 0f8569feffff jne 0x62eb0bf
062EB256: c5fc1045a0 vmovups ymm0, ymmword ptr [rbp - 0x60]
062EB25B: c4c17c118624010000 vmovups ymmword ptr [r14 + 0x124], ymm0
062EB264: c5f96e45c0 vmovd xmm0, dword ptr [rbp - 0x40]
062EB269: c4c1797e8644010000 vmovd dword ptr [r14 + 0x144], xmm0
062EB272: 4183be0001000000 cmp dword ptr [r14 + 0x100], 0
062EB27A: 0f85561a0000 jne 0x62eccd6
062EB280: 49c7860c01000000000000 mov qword ptr [r14 + 0x10c], 0
062EB28B: 49c78604010000ffffffff mov qword ptr [r14 + 0x104], 0xffffffffffffffff
062EB296: c4e279180529199903 vbroadcastss xmm0, dword ptr [rip + 0x3991929]
062EB29F: 498d9ee8010000 lea rbx, [r14 + 0x1e8]
062EB2A6: c4c178118678010000 vmovups xmmword ptr [r14 + 0x178], xmm0
062EB2AF: 8b05af064d08 mov eax, dword ptr [rip + 0x84d06af]
062EB2B5: 41898674010000 mov dword ptr [r14 + 0x174], eax
062EB2BC: 410fb786fa010000 movzx eax, word ptr [r14 + 0x1fa]
062EB2C4: ffc8 dec eax
062EB2C6: 663b0583094d08 cmp ax, word ptr [rip + 0x84d0983]
062EB2CD: 7326 jae 0x62eb2f5
062EB2CF: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062EB2D9: 4c89e7 mov rdi, r12
062EB2DC: 4889da mov rdx, rbx
062EB2DF: 41b899000000 mov r8d, 0x99
062EB2E5: 31f6 xor esi, esi
062EB2E7: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EB2F0: e89b45f5f9 call 0x23f890
062EB2F5: 488b8d08feffff mov rcx, qword ptr [rbp - 0x1f8]
062EB2FC: 488db560ffffff lea rsi, [rbp - 0xa0]
062EB303: 488d9520ffffff lea rdx, [rbp - 0xe0]
062EB30A: 4c89e7 mov rdi, r12
062EB30D: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EB316: 31c0 xor eax, eax
062EB318: c5f857c0 vxorps xmm0, xmm0, xmm0
062EB31C: c70600000000 mov dword ptr [rsi], 0
062EB322: 48895e08 mov qword ptr [rsi + 8], rbx
062EB326: 48894610 mov qword ptr [rsi + 0x10], rax
062EB32A: c5f8114620 vmovups xmmword ptr [rsi + 0x20], xmm0
062EB32F: c5f811462c vmovups xmmword ptr [rsi + 0x2c], xmm0
062EB334: c70201000000 mov dword ptr [rdx], 1
062EB33A: 48c74618ffffffff mov qword ptr [rsi + 0x18], 0xffffffffffffffff
062EB342: 48894a08 mov qword ptr [rdx + 8], rcx
062EB346: 48c74210d0000000 mov qword ptr [rdx + 0x10], 0xd0
062EB34E: 48894218 mov qword ptr [rdx + 0x18], rax
062EB352: e8a9f5f7f9 call 0x26a900
062EB357: 410fb786fa010000 movzx eax, word ptr [r14 + 0x1fa]
062EB35F: ffc8 dec eax
062EB361: 663b05e8084d08 cmp ax, word ptr [rip + 0x84d08e8]
062EB368: 7326 jae 0x62eb390
062EB36A: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062EB374: 4c89e7 mov rdi, r12
062EB377: 4889da mov rdx, rbx
062EB37A: 41b887000000 mov r8d, 0x87
062EB380: 31f6 xor esi, esi
062EB382: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EB38B: e80045f5f9 call 0x23f890
062EB390: 48833d28e90f0400 cmp qword ptr [rip + 0x40fe928], 0
062EB398: 7405 je 0x62eb39f
062EB39A: e8614cd1f9 call 0
062EB39F: 64488b042500000000 mov rax, qword ptr fs:[0]
062EB3A8: 4c8ba0d8ffffff mov r12, qword ptr [rax - 0x28]
062EB3AF: 410fb7866a030000 movzx eax, word ptr [r14 + 0x36a]
062EB3B7: 4885c0 test rax, rax
062EB3BA: 7442 je 0x62eb3fe
062EB3BC: 4189c5 mov r13d, eax
062EB3BF: 41c1ed02 shr r13d, 2
062EB3C3: 4b399cec40550000 cmp qword ptr [r12 + r13*8 + 0x5540], rbx
062EB3CB: 7431 je 0x62eb3fe
062EB3CD: 2403 and al, 3
062EB3CF: b900100000 mov ecx, 0x1000
062EB3D4: 4b899cec40550000 mov qword ptr [r12 + r13*8 + 0x5540], rbx
062EB3DC: 4c89e7 mov rdi, r12
062EB3DF: 4c89ee mov rsi, r13
062EB3E2: 31d2 xor edx, edx
062EB3E4: c4e2f9f7c1 shlx rax, rcx, rax
062EB3E9: 4909442420 or qword ptr [r12 + 0x20], rax
062EB3EE: e8dd5464fa call 0x9308d0
062EB3F3: 6643c7846c807000000000 mov word ptr [r12 + r13*2 + 0x7080], 0
062EB3FE: 488b8598feffff mov rax, qword ptr [rbp - 0x168]
062EB405: 488b8d78feffff mov rcx, qword ptr [rbp - 0x188]
062EB40C: 48899d20feffff mov qword ptr [rbp - 0x1e0], rbx
062EB413: 48898530feffff mov qword ptr [rbp - 0x1d0], rax
062EB41A: 488b4008 mov rax, qword ptr [rax + 8]
062EB41E: 48898d40feffff mov qword ptr [rbp - 0x1c0], rcx
062EB425: 488b5828 mov rbx, qword ptr [rax + 0x28]
062EB429: 488b4108 mov rax, qword ptr [rcx + 8]
062EB42D: 0fb70d1c084d08 movzx ecx, word ptr [rip + 0x84d081c]
062EB434: 4c8b7828 mov r15, qword ptr [rax + 0x28]
062EB438: 498b5708 mov rdx, qword ptr [r15 + 8]
062EB43C: 0fb77210 movzx esi, word ptr [rdx + 0x10]
062EB440: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062EB444: 81e6801f0000 and esi, 0x1f80
062EB44A: ffc8 dec eax
062EB44C: 6681fe8009 cmp si, 0x980
062EB451: 7517 jne 0x62eb46a
062EB453: 6639c8 cmp ax, cx
062EB456: 733a jae 0x62eb492
062EB458: 410fb74f16 movzx ecx, word ptr [r15 + 0x16]
062EB45D: 418b4712 mov eax, dword ptr [r15 + 0x12]
062EB461: 48c1e120 shl rcx, 0x20
062EB465: 4809c1 or rcx, rax
062EB468: eb0f jmp 0x62eb479
062EB46A: 6639c8 cmp ax, cx
062EB46D: 7323 jae 0x62eb492
062EB46F: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062EB479: 4c89e7 mov rdi, r12
062EB47C: 41b883000000 mov r8d, 0x83
062EB482: 31f6 xor esi, esi
062EB484: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EB48D: e8fe43f5f9 call 0x23f890
062EB492: 410fb78650030000 movzx eax, word ptr [r14 + 0x350]
062EB49A: 4885c0 test rax, rax
062EB49D: 743c je 0x62eb4db
062EB49F: 4189c5 mov r13d, eax
062EB4A2: 41c1ed02 shr r13d, 2
062EB4A6: 4f397cec40 cmp qword ptr [r12 + r13*8 + 0x40], r15
062EB4AB: 742e je 0x62eb4db
062EB4AD: 2403 and al, 3
062EB4AF: b901000000 mov ecx, 1
062EB4B4: 4f897cec40 mov qword ptr [r12 + r13*8 + 0x40], r15
062EB4B9: 4c89e7 mov rdi, r12
062EB4BC: 4c89ee mov rsi, r13
062EB4BF: 31d2 xor edx, edx
062EB4C1: c4e2f9f7c1 shlx rax, rcx, rax
062EB4C6: 4909442420 or qword ptr [r12 + 0x20], rax
062EB4CB: e8002c64fa call 0x92e0d0
062EB4D0: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
062EB4DB: 803d26630e0501 cmp byte ptr [rip + 0x50e6326], 1
062EB4E2: 7548 jne 0x62eb52c
062EB4E4: 488b058d630e05 mov rax, qword ptr [rip + 0x50e638d]
062EB4EB: 0fb70d5e074d08 movzx ecx, word ptr [rip + 0x84d075e]
062EB4F2: 488b4008 mov rax, qword ptr [rax + 8]
062EB4F6: 4c8b7828 mov r15, qword ptr [rax + 0x28]
062EB4FA: 498b5708 mov rdx, qword ptr [r15 + 8]
062EB4FE: 0fb77210 movzx esi, word ptr [rdx + 0x10]
062EB502: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062EB506: 81e6801f0000 and esi, 0x1f80
062EB50C: ffc8 dec eax
062EB50E: 6681fe8009 cmp si, 0x980
062EB513: 7548 jne 0x62eb55d
062EB515: 6639c8 cmp ax, cx
062EB518: 736b jae 0x62eb585
062EB51A: 410fb74f16 movzx ecx, word ptr [r15 + 0x16]
062EB51F: 418b4712 mov eax, dword ptr [r15 + 0x12]
062EB523: 48c1e120 shl rcx, 0x20
062EB527: 4809c1 or rcx, rax
062EB52A: eb40 jmp 0x62eb56c
062EB52C: 410fb7865c030000 movzx eax, word ptr [r14 + 0x35c]
062EB534: 4885c0 test rax, rax
062EB537: 0f8491000000 je 0x62eb5ce
062EB53D: 488b0dace94708 mov rcx, qword ptr [rip + 0x847e9ac]
062EB544: 4189c5 mov r13d, eax
062EB547: 41c1ed02 shr r13d, 2
062EB54B: 488b4928 mov rcx, qword ptr [rcx + 0x28]
062EB54F: 4b394cec40 cmp qword ptr [r12 + r13*8 + 0x40], rcx
062EB554: 7478 je 0x62eb5ce
062EB556: 4b894cec40 mov qword ptr [r12 + r13*8 + 0x40], rcx
062EB55B: eb48 jmp 0x62eb5a5
062EB55D: 6639c8 cmp ax, cx
062EB560: 7323 jae 0x62eb585
062EB562: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062EB56C: 4c89e7 mov rdi, r12
062EB56F: 41b883000000 mov r8d, 0x83
062EB575: 31f6 xor esi, esi
062EB577: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EB580: e80b43f5f9 call 0x23f890
062EB585: 410fb7865c030000 movzx eax, word ptr [r14 + 0x35c]
062EB58D: 4885c0 test rax, rax
062EB590: 743c je 0x62eb5ce
062EB592: 4189c5 mov r13d, eax
062EB595: 41c1ed02 shr r13d, 2
062EB599: 4f397cec40 cmp qword ptr [r12 + r13*8 + 0x40], r15
062EB59E: 742e je 0x62eb5ce
062EB5A0: 4f897cec40 mov qword ptr [r12 + r13*8 + 0x40], r15
062EB5A5: 2403 and al, 3
062EB5A7: b901000000 mov ecx, 1
062EB5AC: 4c89e7 mov rdi, r12
062EB5AF: 4c89ee mov rsi, r13
062EB5B2: 31d2 xor edx, edx
062EB5B4: c4e2f9f7c1 shlx rax, rcx, rax
062EB5B9: 4909442420 or qword ptr [r12 + 0x20], rax
062EB5BE: e80d2b64fa call 0x92e0d0
062EB5C3: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
062EB5CE: 488b5308 mov rdx, qword ptr [rbx + 8]
062EB5D2: 0fb70d77064d08 movzx ecx, word ptr [rip + 0x84d0677]
062EB5D9: 0fb77210 movzx esi, word ptr [rdx + 0x10]
062EB5DD: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062EB5E1: 81e6801f0000 and esi, 0x1f80
062EB5E7: ffc8 dec eax
062EB5E9: 6681fe8009 cmp si, 0x980
062EB5EE: 7515 jne 0x62eb605
062EB5F0: 6639c8 cmp ax, cx
062EB5F3: 7338 jae 0x62eb62d
062EB5F5: 0fb74b16 movzx ecx, word ptr [rbx + 0x16]
062EB5F9: 8b4312 mov eax, dword ptr [rbx + 0x12]
062EB5FC: 48c1e120 shl rcx, 0x20
062EB600: 4809c1 or rcx, rax
062EB603: eb0f jmp 0x62eb614
062EB605: 6639c8 cmp ax, cx
062EB608: 7323 jae 0x62eb62d
062EB60A: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062EB614: 4c89e7 mov rdi, r12
062EB617: 41b883000000 mov r8d, 0x83
062EB61D: 31f6 xor esi, esi
062EB61F: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EB628: e86342f5f9 call 0x23f890
062EB62D: 410fb78658030000 movzx eax, word ptr [r14 + 0x358]
062EB635: 4885c0 test rax, rax
062EB638: 743c je 0x62eb676
062EB63A: 4189c5 mov r13d, eax
062EB63D: 41c1ed02 shr r13d, 2
062EB641: 4b395cec40 cmp qword ptr [r12 + r13*8 + 0x40], rbx
062EB646: 742e je 0x62eb676
062EB648: 2403 and al, 3
062EB64A: b901000000 mov ecx, 1
062EB64F: 4b895cec40 mov qword ptr [r12 + r13*8 + 0x40], rbx
062EB654: 4c89e7 mov rdi, r12
062EB657: 4c89ee mov rsi, r13
062EB65A: 31d2 xor edx, edx
062EB65C: c4e2f9f7c1 shlx rax, rcx, rax
062EB661: 4909442420 or qword ptr [r12 + 0x20], rax
062EB666: e8652a64fa call 0x92e0d0
062EB66B: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
062EB676: 4c8bad90feffff mov r13, qword ptr [rbp - 0x170]
062EB67D: 4d85ed test r13, r13
062EB680: 7436 je 0x62eb6b8
062EB682: 410fb74512 movzx eax, word ptr [r13 + 0x12]
062EB687: ffc8 dec eax
062EB689: 663b05c0054d08 cmp ax, word ptr [rip + 0x84d05c0]
062EB690: 7326 jae 0x62eb6b8
062EB692: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062EB69C: 4c89e7 mov rdi, r12
062EB69F: 4c89ea mov rdx, r13
062EB6A2: 41b883000000 mov r8d, 0x83
062EB6A8: 31f6 xor esi, esi
062EB6AA: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EB6B3: e8d841f5f9 call 0x23f890
062EB6B8: 410fb78666030000 movzx eax, word ptr [r14 + 0x366]
062EB6C0: 4885c0 test rax, rax
062EB6C3: 7440 je 0x62eb705
062EB6C5: 498b4d28 mov rcx, qword ptr [r13 + 0x28]
062EB6C9: 4189c5 mov r13d, eax
062EB6CC: 41c1ed02 shr r13d, 2
062EB6D0: 4b394cec40 cmp qword ptr [r12 + r13*8 + 0x40], rcx
062EB6D5: 742e je 0x62eb705
062EB6D7: 4b894cec40 mov qword ptr [r12 + r13*8 + 0x40], rcx
062EB6DC: 2403 and al, 3
062EB6DE: b901000000 mov ecx, 1
062EB6E3: 4c89e7 mov rdi, r12
062EB6E6: 4c89ee mov rsi, r13
062EB6E9: 31d2 xor edx, edx
062EB6EB: c4e2f9f7c1 shlx rax, rcx, rax
062EB6F0: 4909442420 or qword ptr [r12 + 0x20], rax
062EB6F5: e8d62964fa call 0x92e0d0
062EB6FA: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
062EB705: 498b8630020000 mov rax, qword ptr [r14 + 0x230]
062EB70C: 488b5008 mov rdx, qword ptr [rax + 8]
062EB710: 4885d2 test rdx, rdx
062EB713: 7440 je 0x62eb755
062EB715: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062EB719: ffc9 dec ecx
062EB71B: 663b0d2e054d08 cmp cx, word ptr [rip + 0x84d052e]
062EB722: 7331 jae 0x62eb755
062EB724: 0fb74816 movzx ecx, word ptr [rax + 0x16]
062EB728: 8b7012 mov esi, dword ptr [rax + 0x12]
062EB72B: 4c89e7 mov rdi, r12
062EB72E: 41b885000000 mov r8d, 0x85
062EB734: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EB73D: 48c1e120 shl rcx, 0x20
062EB741: 4809f1 or rcx, rsi
062EB744: be01000000 mov esi, 1
062EB749: e84241f5f9 call 0x23f890
062EB74E: 498b8630020000 mov rax, qword ptr [r14 + 0x230]
062EB755: 410fb78e60030000 movzx ecx, word ptr [r14 + 0x360]
062EB75D: 4885c9 test rcx, rcx
062EB760: 7429 je 0x62eb78b
062EB762: 89ca mov edx, ecx
062EB764: c1ea02 shr edx, 2
062EB767: 493984d4c0390000 cmp qword ptr [r12 + rdx*8 + 0x39c0], rax
062EB76F: 741a je 0x62eb78b
062EB771: 498984d4c0390000 mov qword ptr [r12 + rdx*8 + 0x39c0], rax
062EB779: 80e103 and cl, 3
062EB77C: b810000000 mov eax, 0x10
062EB781: c4e2f1f7c0 shlx rax, rax, rcx
062EB786: 4909442420 or qword ptr [r12 + 0x20], rax
062EB78B: 410fb69ed1010000 movzx ebx, byte ptr [r14 + 0x1d1]
062EB793: 498b84de38020000 mov rax, qword ptr [r14 + rbx*8 + 0x238]
062EB79B: 488b5008 mov rdx, qword ptr [rax + 8]
062EB79F: 4885d2 test rdx, rdx
062EB7A2: 7441 je 0x62eb7e5
062EB7A4: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062EB7A8: ffc9 dec ecx
062EB7AA: 663b0d9f044d08 cmp cx, word ptr [rip + 0x84d049f]
062EB7B1: 7332 jae 0x62eb7e5
062EB7B3: 8b481c mov ecx, dword ptr [rax + 0x1c]
062EB7B6: 8b7018 mov esi, dword ptr [rax + 0x18]
062EB7B9: 4c89e7 mov rdi, r12
062EB7BC: 41b883000000 mov r8d, 0x83
062EB7C2: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EB7CB: 48c1e120 shl rcx, 0x20
062EB7CF: 4809f1 or rcx, rsi
062EB7D2: 31f6 xor esi, esi
062EB7D4: e8b740f5f9 call 0x23f890
062EB7D9: 498b84de38020000 mov rax, qword ptr [r14 + rbx*8 + 0x238]
062EB7E1: 488b5008 mov rdx, qword ptr [rax + 8]
062EB7E5: 410fb78662030000 movzx eax, word ptr [r14 + 0x362]
062EB7ED: 4885c0 test rax, rax
062EB7F0: 7440 je 0x62eb832
062EB7F2: 488b4a28 mov rcx, qword ptr [rdx + 0x28]
062EB7F6: 4189c5 mov r13d, eax
062EB7F9: 41c1ed02 shr r13d, 2
062EB7FD: 4b394cec40 cmp qword ptr [r12 + r13*8 + 0x40], rcx
062EB802: 742e je 0x62eb832
062EB804: 4b894cec40 mov qword ptr [r12 + r13*8 + 0x40], rcx
062EB809: 2403 and al, 3
062EB80B: b901000000 mov ecx, 1
062EB810: 4c89e7 mov rdi, r12
062EB813: 4c89ee mov rsi, r13
062EB816: 31d2 xor edx, edx
062EB818: c4e2f9f7c1 shlx rax, rcx, rax
062EB81D: 4909442420 or qword ptr [r12 + 0x20], rax
062EB822: e8a92864fa call 0x92e0d0
062EB827: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
062EB832: 410fb69ed0010000 movzx ebx, byte ptr [r14 + 0x1d0]
062EB83A: 498b84de48020000 mov rax, qword ptr [r14 + rbx*8 + 0x248]
062EB842: 488b5008 mov rdx, qword ptr [rax + 8]
062EB846: 4885d2 test rdx, rdx
062EB849: 7441 je 0x62eb88c
062EB84B: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062EB84F: ffc9 dec ecx
062EB851: 663b0df8034d08 cmp cx, word ptr [rip + 0x84d03f8]
062EB858: 7332 jae 0x62eb88c
062EB85A: 0fb74816 movzx ecx, word ptr [rax + 0x16]
062EB85E: 8b7012 mov esi, dword ptr [rax + 0x12]
062EB861: 4c89e7 mov rdi, r12
062EB864: 41b885000000 mov r8d, 0x85
062EB86A: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EB873: 48c1e120 shl rcx, 0x20
062EB877: 4809f1 or rcx, rsi
062EB87A: be01000000 mov esi, 1
062EB87F: e80c40f5f9 call 0x23f890
062EB884: 498b84de48020000 mov rax, qword ptr [r14 + rbx*8 + 0x248]
062EB88C: 410fb78e64030000 movzx ecx, word ptr [r14 + 0x364]
062EB894: 4885c9 test rcx, rcx
062EB897: 7429 je 0x62eb8c2
062EB899: 89ca mov edx, ecx
062EB89B: c1ea02 shr edx, 2
062EB89E: 493984d4c0390000 cmp qword ptr [r12 + rdx*8 + 0x39c0], rax
062EB8A6: 741a je 0x62eb8c2
062EB8A8: 498984d4c0390000 mov qword ptr [r12 + rdx*8 + 0x39c0], rax
062EB8B0: 80e103 and cl, 3
062EB8B3: b810000000 mov eax, 0x10
062EB8B8: c4e2f1f7c0 shlx rax, rax, rcx
062EB8BD: 4909442420 or qword ptr [r12 + 0x20], rax
062EB8C2: 4d8b9ed8010000 mov r11, qword ptr [r14 + 0x1d8]
062EB8C9: 418b7644 mov esi, dword ptr [r14 + 0x44]
062EB8CD: 418b5648 mov edx, dword ptr [r14 + 0x48]
062EB8D1: 410fb68ee0010000 movzx ecx, byte ptr [r14 + 0x1e0]
062EB8D9: bf0f090000 mov edi, 0x90f
062EB8DE: 49bafff0020070000000 movabs r10, 0x700002f0ff
062EB8E8: 8d4607 lea eax, [rsi + 7]
062EB8EB: 4d8b83680c0000 mov r8, qword ptr [r11 + 0xc68]
062EB8F2: 83c60e add esi, 0xe
062EB8F5: 8d5a07 lea ebx, [rdx + 7]
062EB8F8: 4d8b8b700c0000 mov r9, qword ptr [r11 + 0xc70]
062EB8FF: 85c0 test eax, eax
062EB901: 0f49f0 cmovns esi, eax
062EB904: 83c20e add edx, 0xe
062EB907: c1fe03 sar esi, 3
062EB90A: 85db test ebx, ebx
062EB90C: 0f49d3 cmovns edx, ebx
062EB90F: c4c240f70c88 bextr ecx, dword ptr [r8 + rcx*4], edi
062EB915: c1fa03 sar edx, 3
062EB918: 488d0c49 lea rcx, [rcx + rcx*2]
062EB91C: 498d8cc990000000 lea rcx, [r9 + rcx*8 + 0x90]
062EB924: 49898c2498210100 mov qword ptr [r12 + 0x12198], rcx
062EB92C: 498b83600c0000 mov rax, qword ptr [r11 + 0xc60]
062EB933: 0fb64905 movzx ecx, byte ptr [rcx + 5]
062EB937: 488b04c8 mov rax, qword ptr [rax + rcx*8]
062EB93B: 498b4c2410 mov rcx, qword ptr [r12 + 0x10]
062EB940: 4839c1 cmp rcx, rax
062EB943: 0f8407010000 je 0x62eba50
062EB949: 4c89d7 mov rdi, r10
062EB94C: 4885c0 test rax, rax
062EB94F: 0f84f1000000 je 0x62eba46
062EB955: 4c89d7 mov rdi, r10
062EB958: 4885c9 test rcx, rcx
062EB95B: 0f84e5000000 je 0x62eba46
062EB961: 488bb9d0000000 mov rdi, qword ptr [rcx + 0xd0]
062EB968: 4885ff test rdi, rdi
062EB96B: 7428 je 0x62eb995
062EB96D: 4c8b80d0000000 mov r8, qword ptr [rax + 0xd0]
062EB974: 4d85c0 test r8, r8
062EB977: 741c je 0x62eb995
062EB979: 488b3f mov rdi, qword ptr [rdi]
062EB97C: 493b38 cmp rdi, qword ptr [r8]
062EB97F: 7514 jne 0x62eb995
062EB981: 408ab8f0000000 mov dil, byte ptr [rax + 0xf0]
062EB988: 403ab9f0000000 cmp dil, byte ptr [rcx + 0xf0]
062EB98F: 7504 jne 0x62eb995
062EB991: 31ff xor edi, edi
062EB993: eb05 jmp 0x62eb99a
062EB995: bf11100000 mov edi, 0x1011
062EB99A: 4c8b81d8000000 mov r8, qword ptr [rcx + 0xd8]
062EB9A1: 4d85c0 test r8, r8
062EB9A4: 7424 je 0x62eb9ca
062EB9A6: 4c8b88d8000000 mov r9, qword ptr [rax + 0xd8]
062EB9AD: 4d85c9 test r9, r9
062EB9B0: 7418 je 0x62eb9ca
062EB9B2: 4d8b00 mov r8, qword ptr [r8]
062EB9B5: 4d3b01 cmp r8, qword ptr [r9]
062EB9B8: 7510 jne 0x62eb9ca
062EB9BA: 448a80f1000000 mov r8b, byte ptr [rax + 0xf1]
062EB9C1: 443a81f1000000 cmp r8b, byte ptr [rcx + 0xf1]
062EB9C8: 7407 je 0x62eb9d1
062EB9CA: 4881cf22200000 or rdi, 0x2022
062EB9D1: 4c8b81e0000000 mov r8, qword ptr [rcx + 0xe0]
062EB9D8: 4d85c0 test r8, r8
062EB9DB: 7424 je 0x62eba01
062EB9DD: 4c8b88e0000000 mov r9, qword ptr [rax + 0xe0]
062EB9E4: 4d85c9 test r9, r9
062EB9E7: 7418 je 0x62eba01
062EB9E9: 4d8b00 mov r8, qword ptr [r8]
062EB9EC: 4d3b01 cmp r8, qword ptr [r9]
062EB9EF: 7510 jne 0x62eba01
062EB9F1: 448a80f2000000 mov r8b, byte ptr [rax + 0xf2]
062EB9F8: 443a81f2000000 cmp r8b, byte ptr [rcx + 0xf2]
062EB9FF: 7407 je 0x62eba08
062EBA01: 4881cf44400000 or rdi, 0x4044
062EBA08: 4c8b81e8000000 mov r8, qword ptr [rcx + 0xe8]
062EBA0F: 4d85c0 test r8, r8
062EBA12: 7424 je 0x62eba38
062EBA14: 4c8b88e8000000 mov r9, qword ptr [rax + 0xe8]
062EBA1B: 4d85c9 test r9, r9
062EBA1E: 7418 je 0x62eba38
062EBA20: 4d8b00 mov r8, qword ptr [r8]
062EBA23: 4d3b01 cmp r8, qword ptr [r9]
062EBA26: 7510 jne 0x62eba38
062EBA28: 448a80f3000000 mov r8b, byte ptr [rax + 0xf3]
062EBA2F: 443a81f3000000 cmp r8b, byte ptr [rcx + 0xf3]
062EBA36: 7407 je 0x62eba3f
062EBA38: 4881cf88800000 or rdi, 0x8088
062EBA3F: 4881cf00000200 or rdi, 0x20000
062EBA46: 4989442410 mov qword ptr [r12 + 0x10], rax
062EBA4B: 49097c2420 or qword ptr [r12 + 0x20], rdi
062EBA50: 4c89e7 mov rdi, r12
062EBA53: b901000000 mov ecx, 1
062EBA58: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EBA61: e81a5163fa call 0x920b80
062EBA66: 4d8bac2418210100 mov r13, qword ptr [r12 + 0x12118]
062EBA6E: 418b4500 mov eax, dword ptr [r13]
062EBA72: a90000000c test eax, 0xc000000
062EBA77: 7540 jne 0x62ebab9
062EBA79: 8b05a9858b04 mov eax, dword ptr [rip + 0x48b85a9]
062EBA7F: 418b4d00 mov ecx, dword ptr [r13]
062EBA83: 0fb6cd movzx ecx, ch
062EBA86: d1e8 shr eax, 1
062EBA88: 39c1 cmp ecx, eax
062EBA8A: 0f8740110000 ja 0x62ecbd0
062EBA90: 418b842438210100 mov eax, dword ptr [r12 + 0x12138]
062EBA98: 418b8c2440210100 mov ecx, dword ptr [r12 + 0x12140]
062EBAA0: 31d2 xor edx, edx
062EBAA2: 412b8c243c210100 sub ecx, dword ptr [r12 + 0x1213c]
062EBAAA: 0f42d0 cmovb edx, eax
062EBAAD: d1e8 shr eax, 1
062EBAAF: 01d1 add ecx, edx
062EBAB1: 39c1 cmp ecx, eax
062EBAB3: 0f8717110000 ja 0x62ecbd0
062EBAB9: 49c78424d825010000000000 mov qword ptr [r12 + 0x125d8], 0
062EBAC5: 418b86a8000000 mov eax, dword ptr [r14 + 0xa8]
062EBACC: 85c0 test eax, eax
062EBACE: 0f85c8120000 jne 0x62ecd9c
062EBAD4: c5f857c0 vxorps xmm0, xmm0, xmm0
062EBAD8: 41c786ac00000000000000 mov dword ptr [r14 + 0xac], 0
062EBAE3: c5fa100d5d6f0a08 vmovss xmm1, dword ptr [rip + 0x80a6f5d]
062EBAEB: 418a86b4000000 mov al, byte ptr [r14 + 0xb4]
062EBAF2: 38054c6f0a08 cmp byte ptr [rip + 0x80a6f4c], al
062EBAF8: 0f85c9120000 jne 0x62ecdc7
062EBAFE: c5f82ec1 vucomiss xmm0, xmm1
062EBB02: 0f85dd120000 jne 0x62ecde5
062EBB08: 0f8ad7120000 jp 0x62ecde5
062EBB0E: 488b9d30feffff mov rbx, qword ptr [rbp - 0x1d0]
062EBB15: 4883c308 add rbx, 8
062EBB19: 48833d9fe10f0400 cmp qword ptr [rip + 0x40fe19f], 0
062EBB21: 7405 je 0x62ebb28
062EBB23: e8d844d1f9 call 0
062EBB28: 64488b042500000000 mov rax, qword ptr fs:[0]
062EBB31: 80bd6ffeffff00 cmp byte ptr [rbp - 0x191], 0
062EBB38: 410fb68ed0010000 movzx ecx, byte ptr [r14 + 0x1d0]
062EBB40: 4c8ba0d8ffffff mov r12, qword ptr [rax - 0x28]
062EBB47: 488b8540feffff mov rax, qword ptr [rbp - 0x1c0]
062EBB4E: 4d8bacce88020000 mov r13, qword ptr [r14 + rcx*8 + 0x288]
062EBB56: 488b8d70feffff mov rcx, qword ptr [rbp - 0x190]
062EBB5D: 488b4008 mov rax, qword ptr [rax + 8]
062EBB61: 488b4908 mov rcx, qword ptr [rcx + 8]
062EBB65: 488b4028 mov rax, qword ptr [rax + 0x28]
062EBB69: 488b5128 mov rdx, qword ptr [rcx + 0x28]
062EBB6D: 498b4e60 mov rcx, qword ptr [r14 + 0x60]
062EBB71: 48898540feffff mov qword ptr [rbp - 0x1c0], rax
062EBB78: 410fb686d1010000 movzx eax, byte ptr [r14 + 0x1d1]
062EBB80: 48899530feffff mov qword ptr [rbp - 0x1d0], rdx
062EBB87: 48898d50feffff mov qword ptr [rbp - 0x1b0], rcx
062EBB8E: 0fb70dbb004d08 movzx ecx, word ptr [rip + 0x84d00bb]
062EBB95: 4d8bbcc698020000 mov r15, qword ptr [r14 + rax*8 + 0x298]
062EBB9D: 488d054ce34708 lea rax, [rip + 0x847e34c]
062EBBA4: 480f45d8 cmovne rbx, rax
062EBBA8: 488b03 mov rax, qword ptr [rbx]
062EBBAB: 4c0f45fa cmovne r15, rdx
062EBBAF: 488b4028 mov rax, qword ptr [rax + 0x28]
062EBBB3: 48898558feffff mov qword ptr [rbp - 0x1a8], rax
062EBBBA: 488b052779c105 mov rax, qword ptr [rip + 0x5c17927]
062EBBC1: 488b4008 mov rax, qword ptr [rax + 8]
062EBBC5: 488b5828 mov rbx, qword ptr [rax + 0x28]
062EBBC9: 488b5308 mov rdx, qword ptr [rbx + 8]
062EBBCD: 0fb77210 movzx esi, word ptr [rdx + 0x10]
062EBBD1: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062EBBD5: 81e6801f0000 and esi, 0x1f80
062EBBDB: ffc8 dec eax
062EBBDD: 6681fe8009 cmp si, 0x980
062EBBE2: 7515 jne 0x62ebbf9
062EBBE4: 6639c8 cmp ax, cx
062EBBE7: 7338 jae 0x62ebc21
062EBBE9: 0fb74b16 movzx ecx, word ptr [rbx + 0x16]
062EBBED: 8b4312 mov eax, dword ptr [rbx + 0x12]
062EBBF0: 48c1e120 shl rcx, 0x20
062EBBF4: 4809c1 or rcx, rax
062EBBF7: eb0f jmp 0x62ebc08
062EBBF9: 6639c8 cmp ax, cx
062EBBFC: 7323 jae 0x62ebc21
062EBBFE: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062EBC08: 4c89e7 mov rdi, r12
062EBC0B: 41b883000000 mov r8d, 0x83
062EBC11: 31f6 xor esi, esi
062EBC13: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EBC1C: e86f3cf5f9 call 0x23f890
062EBC21: 410fb78648030000 movzx eax, word ptr [r14 + 0x348]
062EBC29: 4c89ad10feffff mov qword ptr [rbp - 0x1f0], r13
062EBC30: 4885c0 test rax, rax
062EBC33: 743c je 0x62ebc71
062EBC35: 4189c5 mov r13d, eax
062EBC38: 41c1ed02 shr r13d, 2
062EBC3C: 4b395cec40 cmp qword ptr [r12 + r13*8 + 0x40], rbx
062EBC41: 742e je 0x62ebc71
062EBC43: 2403 and al, 3
062EBC45: b901000000 mov ecx, 1
062EBC4A: 4b895cec40 mov qword ptr [r12 + r13*8 + 0x40], rbx
062EBC4F: 4c89e7 mov rdi, r12
062EBC52: 4c89ee mov rsi, r13
062EBC55: 31d2 xor edx, edx
062EBC57: c4e2f9f7c1 shlx rax, rcx, rax
062EBC5C: 4909442420 or qword ptr [r12 + 0x20], rax
062EBC61: e86a2464fa call 0x92e0d0
062EBC66: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
062EBC71: 410fb7866a030000 movzx eax, word ptr [r14 + 0x36a]
062EBC79: 488b8d20feffff mov rcx, qword ptr [rbp - 0x1e0]
062EBC80: 4885c0 test rax, rax
062EBC83: 7442 je 0x62ebcc7
062EBC85: 4189c5 mov r13d, eax
062EBC88: 41c1ed02 shr r13d, 2
062EBC8C: 4b398cec40550000 cmp qword ptr [r12 + r13*8 + 0x5540], rcx
062EBC94: 7431 je 0x62ebcc7
062EBC96: 4b898cec40550000 mov qword ptr [r12 + r13*8 + 0x5540], rcx
062EBC9E: 2403 and al, 3
062EBCA0: b900100000 mov ecx, 0x1000
062EBCA5: 4c89e7 mov rdi, r12
062EBCA8: 4c89ee mov rsi, r13
062EBCAB: 31d2 xor edx, edx
062EBCAD: c4e2f9f7c1 shlx rax, rcx, rax
062EBCB2: 4909442420 or qword ptr [r12 + 0x20], rax
062EBCB7: e8144c64fa call 0x9308d0
062EBCBC: 6643c7846c807000000000 mov word ptr [r12 + r13*2 + 0x7080], 0
062EBCC7: 488b9da0feffff mov rbx, qword ptr [rbp - 0x160]
062EBCCE: 4885db test rbx, rbx
062EBCD1: 7435 je 0x62ebd08
062EBCD3: 0fb74312 movzx eax, word ptr [rbx + 0x12]
062EBCD7: ffc8 dec eax
062EBCD9: 663b0570ff4c08 cmp ax, word ptr [rip + 0x84cff70]
062EBCE0: 7326 jae 0x62ebd08
062EBCE2: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062EBCEC: 4c89e7 mov rdi, r12
062EBCEF: 4889da mov rdx, rbx
062EBCF2: 41b883000000 mov r8d, 0x83
062EBCF8: 31f6 xor esi, esi
062EBCFA: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EBD03: e8883bf5f9 call 0x23f890
062EBD08: 410fb78668030000 movzx eax, word ptr [r14 + 0x368]
062EBD10: 4885c0 test rax, rax
062EBD13: 7440 je 0x62ebd55
062EBD15: 488b4b28 mov rcx, qword ptr [rbx + 0x28]
062EBD19: 4189c5 mov r13d, eax
062EBD1C: 41c1ed02 shr r13d, 2
062EBD20: 4b394cec40 cmp qword ptr [r12 + r13*8 + 0x40], rcx
062EBD25: 742e je 0x62ebd55
062EBD27: 4b894cec40 mov qword ptr [r12 + r13*8 + 0x40], rcx
062EBD2C: 2403 and al, 3
062EBD2E: b901000000 mov ecx, 1
062EBD33: 4c89e7 mov rdi, r12
062EBD36: 4c89ee mov rsi, r13
062EBD39: 31d2 xor edx, edx
062EBD3B: c4e2f9f7c1 shlx rax, rcx, rax
062EBD40: 4909442420 or qword ptr [r12 + 0x20], rax
062EBD45: e8862364fa call 0x92e0d0
062EBD4A: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
062EBD55: 498b8628020000 mov rax, qword ptr [r14 + 0x228]
062EBD5C: 488b5008 mov rdx, qword ptr [rax + 8]
062EBD60: 4885d2 test rdx, rdx
062EBD63: 7440 je 0x62ebda5
062EBD65: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062EBD69: ffc9 dec ecx
062EBD6B: 663b0ddefe4c08 cmp cx, word ptr [rip + 0x84cfede]
062EBD72: 7331 jae 0x62ebda5
062EBD74: 8b481c mov ecx, dword ptr [rax + 0x1c]
062EBD77: 8b7018 mov esi, dword ptr [rax + 0x18]
062EBD7A: 4c89e7 mov rdi, r12
062EBD7D: 41b883000000 mov r8d, 0x83
062EBD83: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EBD8C: 48c1e120 shl rcx, 0x20
062EBD90: 4809f1 or rcx, rsi
062EBD93: 31f6 xor esi, esi
062EBD95: e8f63af5f9 call 0x23f890
062EBD9A: 498b8628020000 mov rax, qword ptr [r14 + 0x228]
062EBDA1: 488b5008 mov rdx, qword ptr [rax + 8]
062EBDA5: 410fb7865e030000 movzx eax, word ptr [r14 + 0x35e]
062EBDAD: 48899d20feffff mov qword ptr [rbp - 0x1e0], rbx
062EBDB4: 4885c0 test rax, rax
062EBDB7: 7440 je 0x62ebdf9
062EBDB9: 488b4a28 mov rcx, qword ptr [rdx + 0x28]
062EBDBD: 4189c5 mov r13d, eax
062EBDC0: 41c1ed02 shr r13d, 2
062EBDC4: 4b394cec40 cmp qword ptr [r12 + r13*8 + 0x40], rcx
062EBDC9: 742e je 0x62ebdf9
062EBDCB: 4b894cec40 mov qword ptr [r12 + r13*8 + 0x40], rcx
062EBDD0: 2403 and al, 3
062EBDD2: b901000000 mov ecx, 1
062EBDD7: 4c89e7 mov rdi, r12
062EBDDA: 4c89ee mov rsi, r13
062EBDDD: 31d2 xor edx, edx
062EBDDF: c4e2f9f7c1 shlx rax, rcx, rax
062EBDE4: 4909442420 or qword ptr [r12 + 0x20], rax
062EBDE9: e8e22264fa call 0x92e0d0
062EBDEE: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
062EBDF9: 410fb69ed0010000 movzx ebx, byte ptr [r14 + 0x1d0]
062EBE01: 498b84de38020000 mov rax, qword ptr [r14 + rbx*8 + 0x238]
062EBE09: 488b5008 mov rdx, qword ptr [rax + 8]
062EBE0D: 4885d2 test rdx, rdx
062EBE10: 7441 je 0x62ebe53
062EBE12: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062EBE16: ffc9 dec ecx
062EBE18: 663b0d31fe4c08 cmp cx, word ptr [rip + 0x84cfe31]
062EBE1F: 7332 jae 0x62ebe53
062EBE21: 8b481c mov ecx, dword ptr [rax + 0x1c]
062EBE24: 8b7018 mov esi, dword ptr [rax + 0x18]
062EBE27: 4c89e7 mov rdi, r12
062EBE2A: 41b883000000 mov r8d, 0x83
062EBE30: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EBE39: 48c1e120 shl rcx, 0x20
062EBE3D: 4809f1 or rcx, rsi
062EBE40: 31f6 xor esi, esi
062EBE42: e8493af5f9 call 0x23f890
062EBE47: 498b84de38020000 mov rax, qword ptr [r14 + rbx*8 + 0x238]
062EBE4F: 488b5008 mov rdx, qword ptr [rax + 8]
062EBE53: 410fb78662030000 movzx eax, word ptr [r14 + 0x362]
062EBE5B: 488b9d50feffff mov rbx, qword ptr [rbp - 0x1b0]
062EBE62: 4885c0 test rax, rax
062EBE65: 7440 je 0x62ebea7
062EBE67: 488b4a28 mov rcx, qword ptr [rdx + 0x28]
062EBE6B: 4189c5 mov r13d, eax
062EBE6E: 41c1ed02 shr r13d, 2
062EBE72: 4b394cec40 cmp qword ptr [r12 + r13*8 + 0x40], rcx
062EBE77: 742e je 0x62ebea7
062EBE79: 4b894cec40 mov qword ptr [r12 + r13*8 + 0x40], rcx
062EBE7E: 2403 and al, 3
062EBE80: b901000000 mov ecx, 1
062EBE85: 4c89e7 mov rdi, r12
062EBE88: 4c89ee mov rsi, r13
062EBE8B: 31d2 xor edx, edx
062EBE8D: c4e2f9f7c1 shlx rax, rcx, rax
062EBE92: 4909442420 or qword ptr [r12 + 0x20], rax
062EBE97: e8342264fa call 0x92e0d0
062EBE9C: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
062EBEA7: 488b8540feffff mov rax, qword ptr [rbp - 0x1c0]
062EBEAE: 0fb70d9bfd4c08 movzx ecx, word ptr [rip + 0x84cfd9b]
062EBEB5: 488b5008 mov rdx, qword ptr [rax + 8]
062EBEB9: 0fb77210 movzx esi, word ptr [rdx + 0x10]
062EBEBD: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062EBEC1: 81e6801f0000 and esi, 0x1f80
062EBEC7: ffc8 dec eax
062EBEC9: 6681fe8009 cmp si, 0x980
062EBECE: 751c jne 0x62ebeec
062EBED0: 6639c8 cmp ax, cx
062EBED3: 733f jae 0x62ebf14
062EBED5: 488b8d40feffff mov rcx, qword ptr [rbp - 0x1c0]
062EBEDC: 8b4112 mov eax, dword ptr [rcx + 0x12]
062EBEDF: 0fb74916 movzx ecx, word ptr [rcx + 0x16]
062EBEE3: 48c1e120 shl rcx, 0x20
062EBEE7: 4809c1 or rcx, rax
062EBEEA: eb0f jmp 0x62ebefb
062EBEEC: 6639c8 cmp ax, cx
062EBEEF: 7323 jae 0x62ebf14
062EBEF1: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062EBEFB: 4c89e7 mov rdi, r12
062EBEFE: 41b883000000 mov r8d, 0x83
062EBF04: 31f6 xor esi, esi
062EBF06: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EBF0F: e87c39f5f9 call 0x23f890
062EBF14: 410fb78650030000 movzx eax, word ptr [r14 + 0x350]
062EBF1C: 488b8d40feffff mov rcx, qword ptr [rbp - 0x1c0]
062EBF23: 4885c0 test rax, rax
062EBF26: 743c je 0x62ebf64
062EBF28: 4189c5 mov r13d, eax
062EBF2B: 41c1ed02 shr r13d, 2
062EBF2F: 4b394cec40 cmp qword ptr [r12 + r13*8 + 0x40], rcx
062EBF34: 742e je 0x62ebf64
062EBF36: 4b894cec40 mov qword ptr [r12 + r13*8 + 0x40], rcx
062EBF3B: 2403 and al, 3
062EBF3D: b901000000 mov ecx, 1
062EBF42: 4c89e7 mov rdi, r12
062EBF45: 4c89ee mov rsi, r13
062EBF48: 31d2 xor edx, edx
062EBF4A: c4e2f9f7c1 shlx rax, rcx, rax
062EBF4F: 4909442420 or qword ptr [r12 + 0x20], rax
062EBF54: e8772164fa call 0x92e0d0
062EBF59: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
062EBF64: 498b5708 mov rdx, qword ptr [r15 + 8]
062EBF68: 0fb70de1fc4c08 movzx ecx, word ptr [rip + 0x84cfce1]
062EBF6F: 0fb77210 movzx esi, word ptr [rdx + 0x10]
062EBF73: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062EBF77: 81e6801f0000 and esi, 0x1f80
062EBF7D: ffc8 dec eax
062EBF7F: 6681fe8009 cmp si, 0x980
062EBF84: 7517 jne 0x62ebf9d
062EBF86: 6639c8 cmp ax, cx
062EBF89: 733a jae 0x62ebfc5
062EBF8B: 410fb74f16 movzx ecx, word ptr [r15 + 0x16]
062EBF90: 418b4712 mov eax, dword ptr [r15 + 0x12]
062EBF94: 48c1e120 shl rcx, 0x20
062EBF98: 4809c1 or rcx, rax
062EBF9B: eb0f jmp 0x62ebfac
062EBF9D: 6639c8 cmp ax, cx
062EBFA0: 7323 jae 0x62ebfc5
062EBFA2: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062EBFAC: 4c89e7 mov rdi, r12
062EBFAF: 41b883000000 mov r8d, 0x83
062EBFB5: 31f6 xor esi, esi
062EBFB7: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EBFC0: e8cb38f5f9 call 0x23f890
062EBFC5: 410fb78652030000 movzx eax, word ptr [r14 + 0x352]
062EBFCD: 4885c0 test rax, rax
062EBFD0: 743c je 0x62ec00e
062EBFD2: 4189c5 mov r13d, eax
062EBFD5: 41c1ed02 shr r13d, 2
062EBFD9: 4f397cec40 cmp qword ptr [r12 + r13*8 + 0x40], r15
062EBFDE: 742e je 0x62ec00e
062EBFE0: 2403 and al, 3
062EBFE2: b901000000 mov ecx, 1
062EBFE7: 4f897cec40 mov qword ptr [r12 + r13*8 + 0x40], r15
062EBFEC: 4c89e7 mov rdi, r12
062EBFEF: 4c89ee mov rsi, r13
062EBFF2: 31d2 xor edx, edx
062EBFF4: c4e2f9f7c1 shlx rax, rcx, rax
062EBFF9: 4909442420 or qword ptr [r12 + 0x20], rax
062EBFFE: e8cd2064fa call 0x92e0d0
062EC003: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
062EC00E: 4183be5c01000000 cmp dword ptr [r14 + 0x15c], 0
062EC016: 4c8bbd58feffff mov r15, qword ptr [rbp - 0x1a8]
062EC01D: 4c8bad10feffff mov r13, qword ptr [rbp - 0x1f0]
062EC024: 0f847e010000 je 0x62ec1a8
062EC02A: 80bd6ffeffff00 cmp byte ptr [rbp - 0x191], 0
062EC031: 741e je 0x62ec051
062EC033: 410fb7864c030000 movzx eax, word ptr [r14 + 0x34c]
062EC03B: 4885c0 test rax, rax
062EC03E: 0f84bc000000 je 0x62ec100
062EC044: 488b0da5de4708 mov rcx, qword ptr [rip + 0x847dea5]
062EC04B: 488b4928 mov rcx, qword ptr [rcx + 0x28]
062EC04F: eb73 jmp 0x62ec0c4
062EC051: 410fb686d1010000 movzx eax, byte ptr [r14 + 0x1d1]
062EC059: 498b84c658020000 mov rax, qword ptr [r14 + rax*8 + 0x258]
062EC061: 488b5008 mov rdx, qword ptr [rax + 8]
062EC065: 4885d2 test rdx, rdx
062EC068: 7449 je 0x62ec0b3
062EC06A: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062EC06E: ffc9 dec ecx
062EC070: 663b0dd9fb4c08 cmp cx, word ptr [rip + 0x84cfbd9]
062EC077: 733a jae 0x62ec0b3
062EC079: 8b481c mov ecx, dword ptr [rax + 0x1c]
062EC07C: 8b7018 mov esi, dword ptr [rax + 0x18]
062EC07F: 4c89e7 mov rdi, r12
062EC082: 41b883000000 mov r8d, 0x83
062EC088: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EC091: 48c1e120 shl rcx, 0x20
062EC095: 4809f1 or rcx, rsi
062EC098: 31f6 xor esi, esi
062EC09A: e8f137f5f9 call 0x23f890
062EC09F: 410fb686d1010000 movzx eax, byte ptr [r14 + 0x1d1]
062EC0A7: 498b84c658020000 mov rax, qword ptr [r14 + rax*8 + 0x258]
062EC0AF: 488b5008 mov rdx, qword ptr [rax + 8]
062EC0B3: 410fb7864c030000 movzx eax, word ptr [r14 + 0x34c]
062EC0BB: 4885c0 test rax, rax
062EC0BE: 7440 je 0x62ec100
062EC0C0: 488b4a28 mov rcx, qword ptr [rdx + 0x28]
062EC0C4: 4189c5 mov r13d, eax
062EC0C7: 41c1ed02 shr r13d, 2
062EC0CB: 4b394cec40 cmp qword ptr [r12 + r13*8 + 0x40], rcx
062EC0D0: 742e je 0x62ec100
062EC0D2: 4b894cec40 mov qword ptr [r12 + r13*8 + 0x40], rcx
062EC0D7: 2403 and al, 3
062EC0D9: b901000000 mov ecx, 1
062EC0DE: 4c89e7 mov rdi, r12
062EC0E1: 4c89ee mov rsi, r13
062EC0E4: 31d2 xor edx, edx
062EC0E6: c4e2f9f7c1 shlx rax, rcx, rax
062EC0EB: 4909442420 or qword ptr [r12 + 0x20], rax
062EC0F0: e8db1f64fa call 0x92e0d0
062EC0F5: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
062EC100: 410fb686d0010000 movzx eax, byte ptr [r14 + 0x1d0]
062EC108: 498b84c668020000 mov rax, qword ptr [r14 + rax*8 + 0x268]
062EC110: 488b5008 mov rdx, qword ptr [rax + 8]
062EC114: 4885d2 test rdx, rdx
062EC117: 7452 je 0x62ec16b
062EC119: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062EC11D: 4c8bad10feffff mov r13, qword ptr [rbp - 0x1f0]
062EC124: ffc9 dec ecx
062EC126: 663b0d23fb4c08 cmp cx, word ptr [rip + 0x84cfb23]
062EC12D: 7343 jae 0x62ec172
062EC12F: 0fb74816 movzx ecx, word ptr [rax + 0x16]
062EC133: 8b7012 mov esi, dword ptr [rax + 0x12]
062EC136: 4c89e7 mov rdi, r12
062EC139: 41b885000000 mov r8d, 0x85
062EC13F: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EC148: 48c1e120 shl rcx, 0x20
062EC14C: 4809f1 or rcx, rsi
062EC14F: be01000000 mov esi, 1
062EC154: e83737f5f9 call 0x23f890
062EC159: 410fb686d0010000 movzx eax, byte ptr [r14 + 0x1d0]
062EC161: 498b84c668020000 mov rax, qword ptr [r14 + rax*8 + 0x268]
062EC169: eb07 jmp 0x62ec172
062EC16B: 4c8bad10feffff mov r13, qword ptr [rbp - 0x1f0]
062EC172: 410fb78e4e030000 movzx ecx, word ptr [r14 + 0x34e]
062EC17A: 4885c9 test rcx, rcx
062EC17D: 7429 je 0x62ec1a8
062EC17F: 89ca mov edx, ecx
062EC181: c1ea02 shr edx, 2
062EC184: 493984d4c0390000 cmp qword ptr [r12 + rdx*8 + 0x39c0], rax
062EC18C: 741a je 0x62ec1a8
062EC18E: 498984d4c0390000 mov qword ptr [r12 + rdx*8 + 0x39c0], rax
062EC196: 80e103 and cl, 3
062EC199: b810000000 mov eax, 0x10
062EC19E: c4e2f1f7c0 shlx rax, rax, rcx
062EC1A3: 4909442420 or qword ptr [r12 + 0x20], rax
062EC1A8: 498b5508 mov rdx, qword ptr [r13 + 8]
062EC1AC: 4885d2 test rdx, rdx
062EC1AF: 743b je 0x62ec1ec
062EC1B1: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062EC1B5: ffc8 dec eax
062EC1B7: 663b0592fa4c08 cmp ax, word ptr [rip + 0x84cfa92]
062EC1BE: 732c jae 0x62ec1ec
062EC1C0: 410fb74d16 movzx ecx, word ptr [r13 + 0x16]
062EC1C5: 418b4512 mov eax, dword ptr [r13 + 0x12]
062EC1C9: 4c89e7 mov rdi, r12
062EC1CC: be01000000 mov esi, 1
062EC1D1: 41b885000000 mov r8d, 0x85
062EC1D7: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EC1E0: 48c1e120 shl rcx, 0x20
062EC1E4: 4809c1 or rcx, rax
062EC1E7: e8a436f5f9 call 0x23f890
062EC1EC: 4183be2001000000 cmp dword ptr [r14 + 0x120], 0
062EC1F4: 410fb78656030000 movzx eax, word ptr [r14 + 0x356]
062EC1FC: 745c je 0x62ec25a
062EC1FE: 4885c0 test rax, rax
062EC201: 7428 je 0x62ec22b
062EC203: 89c1 mov ecx, eax
062EC205: c1e902 shr ecx, 2
062EC208: 4d39acccc0390000 cmp qword ptr [r12 + rcx*8 + 0x39c0], r13
062EC210: 7419 je 0x62ec22b
062EC212: 4d89acccc0390000 mov qword ptr [r12 + rcx*8 + 0x39c0], r13
062EC21A: 2403 and al, 3
062EC21C: b910000000 mov ecx, 0x10
062EC221: c4e2f9f7c1 shlx rax, rcx, rax
062EC226: 4909442420 or qword ptr [r12 + 0x20], rax
062EC22B: 410fb78654030000 movzx eax, word ptr [r14 + 0x354]
062EC233: 4885c0 test rax, rax
062EC236: 0f8485000000 je 0x62ec2c1
062EC23C: 89c1 mov ecx, eax
062EC23E: c1e902 shr ecx, 2
062EC241: 4983bcccc039000000 cmp qword ptr [r12 + rcx*8 + 0x39c0], 0
062EC24A: 7475 je 0x62ec2c1
062EC24C: 49c784ccc039000000000000 mov qword ptr [r12 + rcx*8 + 0x39c0], 0
062EC258: eb56 jmp 0x62ec2b0
062EC25A: 4885c0 test rax, rax
062EC25D: 742d je 0x62ec28c
062EC25F: 89c1 mov ecx, eax
062EC261: c1e902 shr ecx, 2
062EC264: 4983bcccc039000000 cmp qword ptr [r12 + rcx*8 + 0x39c0], 0
062EC26D: 741d je 0x62ec28c
062EC26F: 49c784ccc039000000000000 mov qword ptr [r12 + rcx*8 + 0x39c0], 0
062EC27B: 2403 and al, 3
062EC27D: b910000000 mov ecx, 0x10
062EC282: c4e2f9f7c1 shlx rax, rcx, rax
062EC287: 4909442420 or qword ptr [r12 + 0x20], rax
062EC28C: 410fb78654030000 movzx eax, word ptr [r14 + 0x354]
062EC294: 4885c0 test rax, rax
062EC297: 7428 je 0x62ec2c1
062EC299: 89c1 mov ecx, eax
062EC29B: c1e902 shr ecx, 2
062EC29E: 4d39acccc0390000 cmp qword ptr [r12 + rcx*8 + 0x39c0], r13
062EC2A6: 7419 je 0x62ec2c1
062EC2A8: 4d89acccc0390000 mov qword ptr [r12 + rcx*8 + 0x39c0], r13
062EC2B0: 2403 and al, 3
062EC2B2: b910000000 mov ecx, 0x10
062EC2B7: c4e2f9f7c1 shlx rax, rcx, rax
062EC2BC: 4909442420 or qword ptr [r12 + 0x20], rax
062EC2C1: 488b8530feffff mov rax, qword ptr [rbp - 0x1d0]
062EC2C8: 0fb70d81f94c08 movzx ecx, word ptr [rip + 0x84cf981]
062EC2CF: 488b5008 mov rdx, qword ptr [rax + 8]
062EC2D3: 0fb77210 movzx esi, word ptr [rdx + 0x10]
062EC2D7: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062EC2DB: 81e6801f0000 and esi, 0x1f80
062EC2E1: ffc8 dec eax
062EC2E3: 6681fe8009 cmp si, 0x980
062EC2E8: 751c jne 0x62ec306
062EC2EA: 6639c8 cmp ax, cx
062EC2ED: 733f jae 0x62ec32e
062EC2EF: 488b8d30feffff mov rcx, qword ptr [rbp - 0x1d0]
062EC2F6: 8b4112 mov eax, dword ptr [rcx + 0x12]
062EC2F9: 0fb74916 movzx ecx, word ptr [rcx + 0x16]
062EC2FD: 48c1e120 shl rcx, 0x20
062EC301: 4809c1 or rcx, rax
062EC304: eb0f jmp 0x62ec315
062EC306: 6639c8 cmp ax, cx
062EC309: 7323 jae 0x62ec32e
062EC30B: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062EC315: 4c89e7 mov rdi, r12
062EC318: 41b883000000 mov r8d, 0x83
062EC31E: 31f6 xor esi, esi
062EC320: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EC329: e86235f5f9 call 0x23f890
062EC32E: 410fb7864a030000 movzx eax, word ptr [r14 + 0x34a]
062EC336: 488b8d30feffff mov rcx, qword ptr [rbp - 0x1d0]
062EC33D: 4885c0 test rax, rax
062EC340: 743c je 0x62ec37e
062EC342: 4189c5 mov r13d, eax
062EC345: 41c1ed02 shr r13d, 2
062EC349: 4b394cec40 cmp qword ptr [r12 + r13*8 + 0x40], rcx
062EC34E: 742e je 0x62ec37e
062EC350: 4b894cec40 mov qword ptr [r12 + r13*8 + 0x40], rcx
062EC355: 2403 and al, 3
062EC357: b901000000 mov ecx, 1
062EC35C: 4c89e7 mov rdi, r12
062EC35F: 4c89ee mov rsi, r13
062EC362: 31d2 xor edx, edx
062EC364: c4e2f9f7c1 shlx rax, rcx, rax
062EC369: 4909442420 or qword ptr [r12 + 0x20], rax
062EC36E: e85d1d64fa call 0x92e0d0
062EC373: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
062EC37E: 498b5708 mov rdx, qword ptr [r15 + 8]
062EC382: 0fb70dc7f84c08 movzx ecx, word ptr [rip + 0x84cf8c7]
062EC389: 0fb77210 movzx esi, word ptr [rdx + 0x10]
062EC38D: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062EC391: 81e6801f0000 and esi, 0x1f80
062EC397: ffc8 dec eax
062EC399: 6681fe8009 cmp si, 0x980
062EC39E: 7517 jne 0x62ec3b7
062EC3A0: 6639c8 cmp ax, cx
062EC3A3: 733a jae 0x62ec3df
062EC3A5: 410fb74f16 movzx ecx, word ptr [r15 + 0x16]
062EC3AA: 418b4712 mov eax, dword ptr [r15 + 0x12]
062EC3AE: 48c1e120 shl rcx, 0x20
062EC3B2: 4809c1 or rcx, rax
062EC3B5: eb0f jmp 0x62ec3c6
062EC3B7: 6639c8 cmp ax, cx
062EC3BA: 7323 jae 0x62ec3df
062EC3BC: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062EC3C6: 4c89e7 mov rdi, r12
062EC3C9: 41b883000000 mov r8d, 0x83
062EC3CF: 31f6 xor esi, esi
062EC3D1: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EC3DA: e8b134f5f9 call 0x23f890
062EC3DF: 410fb78658030000 movzx eax, word ptr [r14 + 0x358]
062EC3E7: 4885c0 test rax, rax
062EC3EA: 743c je 0x62ec428
062EC3EC: 4189c5 mov r13d, eax
062EC3EF: 41c1ed02 shr r13d, 2
062EC3F3: 4f397cec40 cmp qword ptr [r12 + r13*8 + 0x40], r15
062EC3F8: 742e je 0x62ec428
062EC3FA: 2403 and al, 3
062EC3FC: b901000000 mov ecx, 1
062EC401: 4f897cec40 mov qword ptr [r12 + r13*8 + 0x40], r15
062EC406: 4c89e7 mov rdi, r12
062EC409: 4c89ee mov rsi, r13
062EC40C: 31d2 xor edx, edx
062EC40E: c4e2f9f7c1 shlx rax, rcx, rax
062EC413: 4909442420 or qword ptr [r12 + 0x20], rax
062EC418: e8b31c64fa call 0x92e0d0
062EC41D: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
062EC428: 488b5308 mov rdx, qword ptr [rbx + 8]
062EC42C: 4885d2 test rdx, rdx
062EC42F: 7439 je 0x62ec46a
062EC431: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062EC435: ffc8 dec eax
062EC437: 663b0512f84c08 cmp ax, word ptr [rip + 0x84cf812]
062EC43E: 732a jae 0x62ec46a
062EC440: 0fb74b16 movzx ecx, word ptr [rbx + 0x16]
062EC444: 8b4312 mov eax, dword ptr [rbx + 0x12]
062EC447: 4c89e7 mov rdi, r12
062EC44A: be01000000 mov esi, 1
062EC44F: 41b885000000 mov r8d, 0x85
062EC455: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EC45E: 48c1e120 shl rcx, 0x20
062EC462: 4809c1 or rcx, rax
062EC465: e82634f5f9 call 0x23f890
062EC46A: 410fb7865a030000 movzx eax, word ptr [r14 + 0x35a]
062EC472: 4885c0 test rax, rax
062EC475: 7428 je 0x62ec49f
062EC477: 89c1 mov ecx, eax
062EC479: c1e902 shr ecx, 2
062EC47C: 49399cccc0390000 cmp qword ptr [r12 + rcx*8 + 0x39c0], rbx
062EC484: 7419 je 0x62ec49f
062EC486: 49899cccc0390000 mov qword ptr [r12 + rcx*8 + 0x39c0], rbx
062EC48E: 2403 and al, 3
062EC490: b910000000 mov ecx, 0x10
062EC495: c4e2f9f7c1 shlx rax, rcx, rax
062EC49A: 4909442420 or qword ptr [r12 + 0x20], rax
062EC49F: 488dbd70feffff lea rdi, [rbp - 0x190]
062EC4A6: e8558dfdff call 0x62c5200
062EC4AB: 4d8b96d8010000 mov r10, qword ptr [r14 + 0x1d8]
062EC4B2: 418b764c mov esi, dword ptr [r14 + 0x4c]
062EC4B6: 418b5650 mov edx, dword ptr [r14 + 0x50]
062EC4BA: 410fb68ee0010000 movzx ecx, byte ptr [r14 + 0x1e0]
062EC4C2: bf0f090000 mov edi, 0x90f
062EC4C7: 8d4607 lea eax, [rsi + 7]
062EC4CA: 4d8b82680c0000 mov r8, qword ptr [r10 + 0xc68]
062EC4D1: 83c60e add esi, 0xe
062EC4D4: 448d5a07 lea r11d, [rdx + 7]
062EC4D8: 4d8b8a700c0000 mov r9, qword ptr [r10 + 0xc70]
062EC4DF: 85c0 test eax, eax
062EC4E1: 0f49f0 cmovns esi, eax
062EC4E4: 83c20e add edx, 0xe
062EC4E7: c1fe03 sar esi, 3
062EC4EA: 4585db test r11d, r11d
062EC4ED: 410f49d3 cmovns edx, r11d
062EC4F1: c4c240f70c88 bextr ecx, dword ptr [r8 + rcx*4], edi
062EC4F7: c1fa03 sar edx, 3
062EC4FA: 488d0c49 lea rcx, [rcx + rcx*2]
062EC4FE: 498d0cc9 lea rcx, [r9 + rcx*8]
062EC502: 49898c2498210100 mov qword ptr [r12 + 0x12198], rcx
062EC50A: 498b82600c0000 mov rax, qword ptr [r10 + 0xc60]
062EC511: 0fb64905 movzx ecx, byte ptr [rcx + 5]
062EC515: 488b04c8 mov rax, qword ptr [rax + rcx*8]
062EC519: 498b4c2410 mov rcx, qword ptr [r12 + 0x10]
062EC51E: 4839c1 cmp rcx, rax
062EC521: 0f8411010000 je 0x62ec638
062EC527: 49b8fff0020070000000 movabs r8, 0x700002f0ff
062EC531: 4c89c7 mov rdi, r8
062EC534: 4885c0 test rax, rax
062EC537: 0f84f1000000 je 0x62ec62e
062EC53D: 4c89c7 mov rdi, r8
062EC540: 4885c9 test rcx, rcx
062EC543: 0f84e5000000 je 0x62ec62e
062EC549: 488bb9d0000000 mov rdi, qword ptr [rcx + 0xd0]
062EC550: 4885ff test rdi, rdi
062EC553: 7428 je 0x62ec57d
062EC555: 4c8b80d0000000 mov r8, qword ptr [rax + 0xd0]
062EC55C: 4d85c0 test r8, r8
062EC55F: 741c je 0x62ec57d
062EC561: 488b3f mov rdi, qword ptr [rdi]
062EC564: 493b38 cmp rdi, qword ptr [r8]
062EC567: 7514 jne 0x62ec57d
062EC569: 408ab8f0000000 mov dil, byte ptr [rax + 0xf0]
062EC570: 403ab9f0000000 cmp dil, byte ptr [rcx + 0xf0]
062EC577: 7504 jne 0x62ec57d
062EC579: 31ff xor edi, edi
062EC57B: eb05 jmp 0x62ec582
062EC57D: bf11100000 mov edi, 0x1011
062EC582: 4c8b81d8000000 mov r8, qword ptr [rcx + 0xd8]
062EC589: 4d85c0 test r8, r8
062EC58C: 7424 je 0x62ec5b2
062EC58E: 4c8b88d8000000 mov r9, qword ptr [rax + 0xd8]
062EC595: 4d85c9 test r9, r9
062EC598: 7418 je 0x62ec5b2
062EC59A: 4d8b00 mov r8, qword ptr [r8]
062EC59D: 4d3b01 cmp r8, qword ptr [r9]
062EC5A0: 7510 jne 0x62ec5b2
062EC5A2: 448a80f1000000 mov r8b, byte ptr [rax + 0xf1]
062EC5A9: 443a81f1000000 cmp r8b, byte ptr [rcx + 0xf1]
062EC5B0: 7407 je 0x62ec5b9
062EC5B2: 4881cf22200000 or rdi, 0x2022
062EC5B9: 4c8b81e0000000 mov r8, qword ptr [rcx + 0xe0]
062EC5C0: 4d85c0 test r8, r8
062EC5C3: 7424 je 0x62ec5e9
062EC5C5: 4c8b88e0000000 mov r9, qword ptr [rax + 0xe0]
062EC5CC: 4d85c9 test r9, r9
062EC5CF: 7418 je 0x62ec5e9
062EC5D1: 4d8b00 mov r8, qword ptr [r8]
062EC5D4: 4d3b01 cmp r8, qword ptr [r9]
062EC5D7: 7510 jne 0x62ec5e9
062EC5D9: 448a80f2000000 mov r8b, byte ptr [rax + 0xf2]
062EC5E0: 443a81f2000000 cmp r8b, byte ptr [rcx + 0xf2]
062EC5E7: 7407 je 0x62ec5f0
062EC5E9: 4881cf44400000 or rdi, 0x4044
062EC5F0: 4c8b81e8000000 mov r8, qword ptr [rcx + 0xe8]
062EC5F7: 4d85c0 test r8, r8
062EC5FA: 7424 je 0x62ec620
062EC5FC: 4c8b88e8000000 mov r9, qword ptr [rax + 0xe8]
062EC603: 4d85c9 test r9, r9
062EC606: 7418 je 0x62ec620
062EC608: 4d8b00 mov r8, qword ptr [r8]
062EC60B: 4d3b01 cmp r8, qword ptr [r9]
062EC60E: 7510 jne 0x62ec620
062EC610: 448a80f3000000 mov r8b, byte ptr [rax + 0xf3]
062EC617: 443a81f3000000 cmp r8b, byte ptr [rcx + 0xf3]
062EC61E: 7407 je 0x62ec627
062EC620: 4881cf88800000 or rdi, 0x8088
062EC627: 4881cf00000200 or rdi, 0x20000
062EC62E: 4989442410 mov qword ptr [r12 + 0x10], rax
062EC633: 49097c2420 or qword ptr [r12 + 0x20], rdi
062EC638: 4c89e7 mov rdi, r12
062EC63B: b901000000 mov ecx, 1
062EC640: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EC649: e8324563fa call 0x920b80
062EC64E: 4d8bac2418210100 mov r13, qword ptr [r12 + 0x12118]
062EC656: 418b4500 mov eax, dword ptr [r13]
062EC65A: a90000000c test eax, 0xc000000
062EC65F: 7540 jne 0x62ec6a1
062EC661: 8b05c1798b04 mov eax, dword ptr [rip + 0x48b79c1]
062EC667: 418b4d00 mov ecx, dword ptr [r13]
062EC66B: 0fb6cd movzx ecx, ch
062EC66E: d1e8 shr eax, 1
062EC670: 39c1 cmp ecx, eax
062EC672: 0f8774050000 ja 0x62ecbec
062EC678: 418b842438210100 mov eax, dword ptr [r12 + 0x12138]
062EC680: 418b8c2440210100 mov ecx, dword ptr [r12 + 0x12140]
062EC688: 31d2 xor edx, edx
062EC68A: 412b8c243c210100 sub ecx, dword ptr [r12 + 0x1213c]
062EC692: 0f42d0 cmovb edx, eax
062EC695: d1e8 shr eax, 1
062EC697: 01d1 add ecx, edx
062EC699: 39c1 cmp ecx, eax
062EC69B: 0f874b050000 ja 0x62ecbec
062EC6A1: 49c78424d825010000000000 mov qword ptr [r12 + 0x125d8], 0
062EC6AD: 4180be9800000001 cmp byte ptr [r14 + 0x98], 1
062EC6B5: 0f8525040000 jne 0x62ecae0
062EC6BB: 498b8688000000 mov rax, qword ptr [r14 + 0x88]
062EC6C2: 4885c0 test rax, rax
062EC6C5: 740a je 0x62ec6d1
062EC6C7: 488b4008 mov rax, qword ptr [rax + 8]
062EC6CB: 4c8b7828 mov r15, qword ptr [rax + 0x28]
062EC6CF: eb0d jmp 0x62ec6de
062EC6D1: 4d8b7e68 mov r15, qword ptr [r14 + 0x68]
062EC6D5: 4d85ff test r15, r15
062EC6D8: 0f84da040000 je 0x62ecbb8
062EC6DE: 48833ddad50f0400 cmp qword ptr [rip + 0x40fd5da], 0
062EC6E6: 498b5e78 mov rbx, qword ptr [r14 + 0x78]
062EC6EA: 7405 je 0x62ec6f1
062EC6EC: e80f39d1f9 call 0
062EC6F1: 64488b042500000000 mov rax, qword ptr fs:[0]
062EC6FA: 498b5708 mov rdx, qword ptr [r15 + 8]
062EC6FE: 0fb70d4bf54c08 movzx ecx, word ptr [rip + 0x84cf54b]
062EC705: 0fb77210 movzx esi, word ptr [rdx + 0x10]
062EC709: 4c8ba0d8ffffff mov r12, qword ptr [rax - 0x28]
062EC710: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062EC714: 81e6801f0000 and esi, 0x1f80
062EC71A: ffc8 dec eax
062EC71C: 6681fe8009 cmp si, 0x980
062EC721: 7517 jne 0x62ec73a
062EC723: 6639c8 cmp ax, cx
062EC726: 733a jae 0x62ec762
062EC728: 410fb74f16 movzx ecx, word ptr [r15 + 0x16]
062EC72D: 418b4712 mov eax, dword ptr [r15 + 0x12]
062EC731: 48c1e120 shl rcx, 0x20
062EC735: 4809c1 or rcx, rax
062EC738: eb0f jmp 0x62ec749
062EC73A: 6639c8 cmp ax, cx
062EC73D: 7323 jae 0x62ec762
062EC73F: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062EC749: 4c89e7 mov rdi, r12
062EC74C: 41b883000000 mov r8d, 0x83
062EC752: 31f6 xor esi, esi
062EC754: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EC75D: e82e31f5f9 call 0x23f890
062EC762: 410fb7864a030000 movzx eax, word ptr [r14 + 0x34a]
062EC76A: 4885c0 test rax, rax
062EC76D: 743c je 0x62ec7ab
062EC76F: 4189c5 mov r13d, eax
062EC772: 41c1ed02 shr r13d, 2
062EC776: 4f397cec40 cmp qword ptr [r12 + r13*8 + 0x40], r15
062EC77B: 742e je 0x62ec7ab
062EC77D: 2403 and al, 3
062EC77F: b901000000 mov ecx, 1
062EC784: 4f897cec40 mov qword ptr [r12 + r13*8 + 0x40], r15
062EC789: 4c89e7 mov rdi, r12
062EC78C: 4c89ee mov rsi, r13
062EC78F: 31d2 xor edx, edx
062EC791: c4e2f9f7c1 shlx rax, rcx, rax
062EC796: 4909442420 or qword ptr [r12 + 0x20], rax
062EC79B: e8301964fa call 0x92e0d0
062EC7A0: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
062EC7AB: 488b5308 mov rdx, qword ptr [rbx + 8]
062EC7AF: 4885d2 test rdx, rdx
062EC7B2: 7439 je 0x62ec7ed
062EC7B4: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062EC7B8: ffc8 dec eax
062EC7BA: 663b058ff44c08 cmp ax, word ptr [rip + 0x84cf48f]
062EC7C1: 732a jae 0x62ec7ed
062EC7C3: 0fb74b16 movzx ecx, word ptr [rbx + 0x16]
062EC7C7: 8b4312 mov eax, dword ptr [rbx + 0x12]
062EC7CA: 4c89e7 mov rdi, r12
062EC7CD: be01000000 mov esi, 1
062EC7D2: 41b885000000 mov r8d, 0x85
062EC7D8: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EC7E1: 48c1e120 shl rcx, 0x20
062EC7E5: 4809c1 or rcx, rax
062EC7E8: e8a330f5f9 call 0x23f890
062EC7ED: 410fb7865a030000 movzx eax, word ptr [r14 + 0x35a]
062EC7F5: 4885c0 test rax, rax
062EC7F8: 7428 je 0x62ec822
062EC7FA: 89c1 mov ecx, eax
062EC7FC: c1e902 shr ecx, 2
062EC7FF: 49399cccc0390000 cmp qword ptr [r12 + rcx*8 + 0x39c0], rbx
062EC807: 7419 je 0x62ec822
062EC809: 49899cccc0390000 mov qword ptr [r12 + rcx*8 + 0x39c0], rbx
062EC811: 2403 and al, 3
062EC813: b910000000 mov ecx, 0x10
062EC818: c4e2f9f7c1 shlx rax, rcx, rax
062EC81D: 4909442420 or qword ptr [r12 + 0x20], rax
062EC822: 488b9d20feffff mov rbx, qword ptr [rbp - 0x1e0]
062EC829: 4885db test rbx, rbx
062EC82C: 7435 je 0x62ec863
062EC82E: 0fb74312 movzx eax, word ptr [rbx + 0x12]
062EC832: ffc8 dec eax
062EC834: 663b0515f44c08 cmp ax, word ptr [rip + 0x84cf415]
062EC83B: 7326 jae 0x62ec863
062EC83D: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062EC847: 4c89e7 mov rdi, r12
062EC84A: 4889da mov rdx, rbx
062EC84D: 41b883000000 mov r8d, 0x83
062EC853: 31f6 xor esi, esi
062EC855: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062EC85E: e82d30f5f9 call 0x23f890
062EC863: 410fb78668030000 movzx eax, word ptr [r14 + 0x368]
062EC86B: 4885c0 test rax, rax
062EC86E: 7440 je 0x62ec8b0
062EC870: 488b4b28 mov rcx, qword ptr [rbx + 0x28]
062EC874: 4189c7 mov r15d, eax
062EC877: 41c1ef02 shr r15d, 2
062EC87B: 4b394cfc40 cmp qword ptr [r12 + r15*8 + 0x40], rcx
062EC880: 742e je 0x62ec8b0
062EC882: 4b894cfc40 mov qword ptr [r12 + r15*8 + 0x40], rcx
062EC887: 2403 and al, 3
062EC889: b901000000 mov ecx, 1
062EC88E: 4c89e7 mov rdi, r12
062EC891: 4c89fe mov rsi, r15
062EC894: 31d2 xor edx, edx
062EC896: c4e2f9f7c1 shlx rax, rcx, rax
062EC89B: 4909442420 or qword ptr [r12 + 0x20], rax
062EC8A0: e82b1864fa call 0x92e0d0
062EC8A5: 6643c7847c006200000000 mov word ptr [r12 + r15*2 + 0x6200], 0
062EC8B0: 4d8b96d8010000 mov r10, qword ptr [r14 + 0x1d8]
062EC8B7: 418b764c mov esi, dword ptr [r14 + 0x4c]
062EC8BB: 418b5650 mov edx, dword ptr [r14 + 0x50]
062EC8BF: 410fb68ee0010000 movzx ecx, byte ptr [r14 + 0x1e0]
062EC8C7: bf0f090000 mov edi, 0x90f
062EC8CC: 8d4607 lea eax, [rsi + 7]
062EC8CF: 4d8b82680c0000 mov r8, qword ptr [r10 + 0xc68]
062EC8D6: 83c60e add esi, 0xe
062EC8D9: 448d5a07 lea r11d, [rdx + 7]
062EC8DD: 4d8b8a700c0000 mov r9, qword ptr [r10 + 0xc70]
062EC8E4: 85c0 test eax, eax
062EC8E6: 0f49f0 cmovns esi, eax
062EC8E9: 83c20e add edx, 0xe
062EC8EC: c1fe03 sar esi, 3
062EC8EF: 4585db test r11d, r11d
062EC8F2: 410f49d3 cmovns edx, r11d
062EC8F6: c4c240f70c88 bextr ecx, dword ptr [r8 + rcx*4], edi
062EC8FC: c1fa03 sar edx, 3
062EC8FF: 488d0c49 lea rcx, [rcx + rcx*2]
062EC903: 498d8cc9c0000000 lea rcx, [r9 + rcx*8 + 0xc0]
062EC90B: 49898c2498210100 mov qword ptr [r12 + 0x12198], rcx
062EC913: 498b82600c0000 mov rax, qword ptr [r10 + 0xc60]
062EC91A: 0fb64905 movzx ecx, byte ptr [rcx + 5]
062EC91E: 488b04c8 mov rax, qword ptr [rax + rcx*8]
062EC922: 498b4c2410 mov rcx, qword ptr [r12 + 0x10]
062EC927: 4839c1 cmp rcx, rax
062EC92A: 0f840d010000 je 0x62eca3d
062EC930: 4885c0 test rax, rax
062EC933: 0f8488020000 je 0x62ecbc1
062EC939: 49b9fff0020070000000 movabs r9, 0x700002f0ff
062EC943: 4885c9 test rcx, rcx
062EC946: 0f84e7000000 je 0x62eca33
062EC94C: 488bb9d0000000 mov rdi, qword ptr [rcx + 0xd0]
062EC953: 4885ff test rdi, rdi
062EC956: 7429 je 0x62ec981
062EC958: 4c8b80d0000000 mov r8, qword ptr [rax + 0xd0]
062EC95F: 4d85c0 test r8, r8
062EC962: 741d je 0x62ec981
062EC964: 488b3f mov rdi, qword ptr [rdi]
062EC967: 493b38 cmp rdi, qword ptr [r8]
062EC96A: 7515 jne 0x62ec981
062EC96C: 408ab8f0000000 mov dil, byte ptr [rax + 0xf0]
062EC973: 403ab9f0000000 cmp dil, byte ptr [rcx + 0xf0]
062EC97A: 7505 jne 0x62ec981
062EC97C: 4531c9 xor r9d, r9d
062EC97F: eb06 jmp 0x62ec987
062EC981: 41b911100000 mov r9d, 0x1011
062EC987: 488bb9d8000000 mov rdi, qword ptr [rcx + 0xd8]
062EC98E: 4885ff test rdi, rdi
062EC991: 7424 je 0x62ec9b7
062EC993: 4c8b80d8000000 mov r8, qword ptr [rax + 0xd8]
062EC99A: 4d85c0 test r8, r8
062EC99D: 7418 je 0x62ec9b7
062EC99F: 488b3f mov rdi, qword ptr [rdi]
062EC9A2: 493b38 cmp rdi, qword ptr [r8]
062EC9A5: 7510 jne 0x62ec9b7
062EC9A7: 408ab8f1000000 mov dil, byte ptr [rax + 0xf1]
062EC9AE: 403ab9f1000000 cmp dil, byte ptr [rcx + 0xf1]
062EC9B5: 7407 je 0x62ec9be
062EC9B7: 4981c922200000 or r9, 0x2022
062EC9BE: 488bb9e0000000 mov rdi, qword ptr [rcx + 0xe0]
062EC9C5: 4885ff test rdi, rdi
062EC9C8: 7424 je 0x62ec9ee
062EC9CA: 4c8b80e0000000 mov r8, qword ptr [rax + 0xe0]
062EC9D1: 4d85c0 test r8, r8
062EC9D4: 7418 je 0x62ec9ee
062EC9D6: 488b3f mov rdi, qword ptr [rdi]
062EC9D9: 493b38 cmp rdi, qword ptr [r8]
062EC9DC: 7510 jne 0x62ec9ee
062EC9DE: 408ab8f2000000 mov dil, byte ptr [rax + 0xf2]
062EC9E5: 403ab9f2000000 cmp dil, byte ptr [rcx + 0xf2]
062EC9EC: 7407 je 0x62ec9f5
062EC9EE: 4981c944400000 or r9, 0x4044
062EC9F5: 488bb9e8000000 mov rdi, qword ptr [rcx + 0xe8]
062EC9FC: 4885ff test rdi, rdi
062EC9FF: 7424 je 0x62eca25
062ECA01: 4c8b80e8000000 mov r8, qword ptr [rax + 0xe8]
062ECA08: 4d85c0 test r8, r8
062ECA0B: 7418 je 0x62eca25
062ECA0D: 488b3f mov rdi, qword ptr [rdi]
062ECA10: 493b38 cmp rdi, qword ptr [r8]
062ECA13: 7510 jne 0x62eca25
062ECA15: 408ab8f3000000 mov dil, byte ptr [rax + 0xf3]
062ECA1C: 403ab9f3000000 cmp dil, byte ptr [rcx + 0xf3]
062ECA23: 7407 je 0x62eca2c
062ECA25: 4981c988800000 or r9, 0x8088
062ECA2C: 4981c900000200 or r9, 0x20000
062ECA33: 4989442410 mov qword ptr [r12 + 0x10], rax
062ECA38: 4d094c2420 or qword ptr [r12 + 0x20], r9
062ECA3D: 4c89e7 mov rdi, r12
062ECA40: b901000000 mov ecx, 1
062ECA45: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062ECA4E: e82d4163fa call 0x920b80
062ECA53: 4d8bbc2418210100 mov r15, qword ptr [r12 + 0x12118]
062ECA5B: 418b07 mov eax, dword ptr [r15]
062ECA5E: a90000000c test eax, 0xc000000
062ECA63: 753f jne 0x62ecaa4
062ECA65: 8b05bd758b04 mov eax, dword ptr [rip + 0x48b75bd]
062ECA6B: 418b0f mov ecx, dword ptr [r15]
062ECA6E: 0fb6cd movzx ecx, ch
062ECA71: d1e8 shr eax, 1
062ECA73: 39c1 cmp ecx, eax
062ECA75: 0f87b1010000 ja 0x62ecc2c
062ECA7B: 418b842438210100 mov eax, dword ptr [r12 + 0x12138]
062ECA83: 418b8c2440210100 mov ecx, dword ptr [r12 + 0x12140]
062ECA8B: 31d2 xor edx, edx
062ECA8D: 412b8c243c210100 sub ecx, dword ptr [r12 + 0x1213c]
062ECA95: 0f42d0 cmovb edx, eax
062ECA98: d1e8 shr eax, 1
062ECA9A: 01d1 add ecx, edx
062ECA9C: 39c1 cmp ecx, eax
062ECA9E: 0f8788010000 ja 0x62ecc2c
062ECAA4: 31c0 xor eax, eax
062ECAA6: 49898424d8250100 mov qword ptr [r12 + 0x125d8], rax
062ECAAE: 498b4e70 mov rcx, qword ptr [r14 + 0x70]
062ECAB2: 498b5668 mov rdx, qword ptr [r14 + 0x68]
062ECAB6: c4c178104658 vmovups xmm0, xmmword ptr [r14 + 0x58]
062ECABC: 49894e58 mov qword ptr [r14 + 0x58], rcx
062ECAC0: c4c178104e78 vmovups xmm1, xmmword ptr [r14 + 0x78]
062ECAC6: c4c178114670 vmovups xmmword ptr [r14 + 0x70], xmm0
062ECACC: c4c178114e60 vmovups xmmword ptr [r14 + 0x60], xmm1
062ECAD2: 49899680000000 mov qword ptr [r14 + 0x80], rdx
062ECAD9: 49898688000000 mov qword ptr [r14 + 0x88], rax
062ECAE0: 80bdaefeffff00 cmp byte ptr [rbp - 0x152], 0
062ECAE7: 752b jne 0x62ecb14
062ECAE9: 80bdd0feffff01 cmp byte ptr [rbp - 0x130], 1
062ECAF0: 7522 jne 0x62ecb14
062ECAF2: 488dbd70feffff lea rdi, [rbp - 0x190]
062ECAF9: e8928efdff call 0x62c5990
062ECAFE: 8b3524660e05 mov esi, dword ptr [rip + 0x50e6624]
062ECB04: 8b1522660e05 mov edx, dword ptr [rip + 0x50e6622]
062ECB0A: bf01000000 mov edi, 1
062ECB0F: e83ce8fcff call 0x62bb350
062ECB14: 48833d7cd10f0400 cmp qword ptr [rip + 0x40fd17c], 0
062ECB1C: 0f854a030000 jne 0x62ece6c
062ECB22: 64488b042500000000 mov rax, qword ptr fs:[0]
062ECB2B: 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
062ECB31: a806 test al, 6
062ECB33: 7509 jne 0x62ecb3e
062ECB35: b958000000 mov ecx, 0x58
062ECB3A: a820 test al, 0x20
062ECB3C: 7405 je 0x62ecb43
062ECB3E: b95c000000 mov ecx, 0x5c
062ECB43: 4d8b86c8010000 mov r8, qword ptr [r14 + 0x1c8]
062ECB4A: 488d053fa43c08 lea rax, [rip + 0x83ca43f]
062ECB51: 418bbec0010000 mov edi, dword ptr [r14 + 0x1c0]
062ECB58: 31d2 xor edx, edx
062ECB5A: 48633401 movsxd rsi, dword ptr [rcx + rax]
062ECB5E: 488b0d43d40f04 mov rcx, qword ptr [rip + 0x40fd443]
062ECB65: 4c89c0 mov rax, r8
062ECB68: 49ffc0 inc r8
062ECB6B: 48f7f7 div rdi
062ECB6E: 488b8500feffff mov rax, qword ptr [rbp - 0x200]
062ECB75: 418994b6b4010000 mov dword ptr [r14 + rsi*4 + 0x1b4], edx
062ECB7D: 4d8986c8010000 mov qword ptr [r14 + 0x1c8], r8
062ECB84: c4c17c104658 vmovups ymm0, ymmword ptr [r14 + 0x58]
062ECB8A: c4c17c104e70 vmovups ymm1, ymmword ptr [r14 + 0x70]
062ECB90: c5fc114818 vmovups ymmword ptr [rax + 0x18], ymm1
062ECB95: c5fc1100 vmovups ymmword ptr [rax], ymm0
062ECB99: 488b09 mov rcx, qword ptr [rcx]
062ECB9C: 483b4dd0 cmp rcx, qword ptr [rbp - 0x30]
062ECBA0: 0f85b3000000 jne 0x62ecc59
062ECBA6: 4881c4d8010000 add rsp, 0x1d8
062ECBAD: 5b pop rbx
062ECBAE: 415c pop r12
062ECBB0: 415d pop r13
062ECBB2: 415e pop r14
062ECBB4: 415f pop r15
062ECBB6: 5d pop rbp
062ECBB7: c3 ret
062ECBB8: 498b4658 mov rax, qword ptr [r14 + 0x58]
062ECBBC: e906fbffff jmp 0x62ec6c7
062ECBC1: 49b9fff0020070000000 movabs r9, 0x700002f0ff
062ECBCB: e963feffff jmp 0x62eca33
062ECBD0: bb0000000e mov ebx, 0xe000000
062ECBD5: 418b4500 mov eax, dword ptr [r13]
062ECBD9: 21d8 and eax, ebx
062ECBDB: 3d00000002 cmp eax, 0x2000000
062ECBE0: 7426 je 0x62ecc08
062ECBE2: 4c89ef mov rdi, r13
062ECBE5: e8868c02fb call 0x1315870
062ECBEA: ebe9 jmp 0x62ecbd5
062ECBEC: bb0000000e mov ebx, 0xe000000
062ECBF1: 418b4500 mov eax, dword ptr [r13]
062ECBF5: 21d8 and eax, ebx
062ECBF7: 3d00000002 cmp eax, 0x2000000
062ECBFC: 741c je 0x62ecc1a
062ECBFE: 4c89ef mov rdi, r13
062ECC01: e86a8c02fb call 0x1315870
062ECC06: ebe9 jmp 0x62ecbf1
062ECC08: 4c89e7 mov rdi, r12
062ECC0B: be01000000 mov esi, 1
062ECC10: e86ba5f0fa call 0x11f7180
062ECC15: e99feeffff jmp 0x62ebab9
062ECC1A: 4c89e7 mov rdi, r12
062ECC1D: be01000000 mov esi, 1
062ECC22: e859a5f0fa call 0x11f7180
062ECC27: e975faffff jmp 0x62ec6a1
062ECC2C: bb0000000e mov ebx, 0xe000000
062ECC31: 418b07 mov eax, dword ptr [r15]
062ECC34: 21d8 and eax, ebx
062ECC36: 3d00000002 cmp eax, 0x2000000
062ECC3B: 740a je 0x62ecc47
062ECC3D: 4c89ff mov rdi, r15
062ECC40: e82b8c02fb call 0x1315870
062ECC45: ebea jmp 0x62ecc31
062ECC47: 4c89e7 mov rdi, r12
062ECC4A: be01000000 mov esi, 1
062ECC4F: e82ca5f0fa call 0x11f7180
062ECC54: e94bfeffff jmp 0x62ecaa4
062ECC59: e8a2bdc702 call 0x8f68a00
062ECC5E: 0f0b ud2
062ECC60: c5f829a530feffff vmovaps xmmword ptr [rbp - 0x1d0], xmm4
062ECC68: c5f829ad40feffff vmovaps xmmword ptr [rbp - 0x1c0], xmm5
062ECC70: e88b33d1f9 call 0
062ECC75: 64488b042500000000 mov rax, qword ptr fs:[0]
062ECC7E: c5f828ad40feffff vmovaps xmm5, xmmword ptr [rbp - 0x1c0]
062ECC86: c4e27918154dd69803 vbroadcastss xmm2, dword ptr [rip + 0x398d64d]
062ECC8F: c5f828a530feffff vmovaps xmm4, xmmword ptr [rbp - 0x1d0]
062ECC97: f68010ffffff06 test byte ptr [rax - 0xf0], 6
062ECC9E: 0f8500e3ffff jne 0x62eafa4
062ECCA4: e85733d1f9 call 0
062ECCA9: 64488b042500000000 mov rax, qword ptr fs:[0]
062ECCB2: c5f828ad40feffff vmovaps xmm5, xmmword ptr [rbp - 0x1c0]
062ECCBA: c4e279181519d69803 vbroadcastss xmm2, dword ptr [rip + 0x398d619]
062ECCC3: c5f828a530feffff vmovaps xmm4, xmmword ptr [rbp - 0x1d0]
062ECCCB: 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
062ECCD1: e9c5e2ffff jmp 0x62eaf9b
062ECCD6: 418bb7a0000000 mov esi, dword ptr [r15 + 0xa0]
062ECCDD: 89f7 mov edi, esi
062ECCDF: 89f0 mov eax, esi
062ECCE1: 4080e70f and dil, 0xf
062ECCE5: c0e804 shr al, 4
062ECCE8: 40f6c60f test sil, 0xf
062ECCEC: 8d57ff lea edx, [rdi - 1]
062ECCEF: 4189f8 mov r8d, edi
062ECCF2: 0f95c1 setne cl
062ECCF5: 4130d0 xor r8b, dl
062ECCF8: 4138d0 cmp r8b, dl
062ECCFB: baffffffff mov edx, 0xffffffff
062ECD00: 410f97c0 seta r8b
062ECD04: 4120c8 and r8b, cl
062ECD07: b9ffffffff mov ecx, 0xffffffff
062ECD0C: 4180f801 cmp r8b, 1
062ECD10: 7515 jne 0x62ecd27
062ECD12: 89fa mov edx, edi
062ECD14: f6da neg dl
062ECD16: 4020fa and dl, dil
062ECD19: 0fb6d2 movzx edx, dl
062ECD1C: f30fbdfa lzcnt edi, edx
062ECD20: ba1f000000 mov edx, 0x1f
062ECD25: 29fa sub edx, edi
062ECD27: 4080fe10 cmp sil, 0x10
062ECD2B: 8d78ff lea edi, [rax - 1]
062ECD2E: 4189c0 mov r8d, eax
062ECD31: 400f93c6 setae sil
062ECD35: 4130f8 xor r8b, dil
062ECD38: 4138f8 cmp r8b, dil
062ECD3B: 400f97c7 seta dil
062ECD3F: 4020f7 and dil, sil
062ECD42: 4080ff01 cmp dil, 1
062ECD46: 7514 jne 0x62ecd5c
062ECD48: 89c1 mov ecx, eax
062ECD4A: f6d9 neg cl
062ECD4C: 20c1 and cl, al
062ECD4E: 0fb6c1 movzx eax, cl
062ECD51: b91f000000 mov ecx, 0x1f
062ECD56: f30fbdc0 lzcnt eax, eax
062ECD5A: 29c1 sub ecx, eax
062ECD5C: c4c17a7e8604010000 vmovq xmm0, qword ptr [r14 + 0x104]
062ECD65: c4e27958158ad59803 vpbroadcastd xmm2, dword ptr [rip + 0x398d58a]
062ECD6E: c5f96eca vmovd xmm1, edx
062ECD72: c4e37122c901 vpinsrd xmm1, xmm1, ecx, 1
062ECD78: c5f176c0 vpcmpeqd xmm0, xmm1, xmm0
062ECD7C: c5f9dbc2 vpand xmm0, xmm0, xmm2
062ECD80: c4c179d6860c010000 vmovq qword ptr [r14 + 0x10c], xmm0
062ECD89: 41899604010000 mov dword ptr [r14 + 0x104], edx
062ECD90: 41898e08010000 mov dword ptr [r14 + 0x108], ecx
062ECD97: e9fae4ffff jmp 0x62eb296
062ECD9C: 83f801 cmp eax, 1
062ECD9F: 0f85fb000000 jne 0x62ecea0
062ECDA5: c4c17a2a4644 vcvtsi2ss xmm0, xmm0, dword ptr [r14 + 0x44]
062ECDAB: c4c1722a4e4c vcvtsi2ss xmm1, xmm1, dword ptr [r14 + 0x4c]
062ECDB1: c5fa5ec1 vdivss xmm0, xmm0, xmm1
062ECDB5: e856bbc702 call 0x8f68910
062ECDBA: c5fa5805eae29803 vaddss xmm0, xmm0, dword ptr [rip + 0x398e2ea]
062ECDC2: e9e7000000 jmp 0x62eceae
062ECDC7: c5e9efd2 vpxor xmm2, xmm2, xmm2
062ECDCB: c5f82eca vucomiss xmm1, xmm2
062ECDCF: 88056f5c0a08 mov byte ptr [rip + 0x80a5c6f], al
062ECDD5: 7506 jne 0x62ecddd
062ECDD7: 0f8b21edffff jnp 0x62ebafe
062ECDDD: c5f82ec1 vucomiss xmm0, xmm1
062ECDE1: 7502 jne 0x62ecde5
062ECDE3: 7b08 jnp 0x62ecded
062ECDE5: c5fa11055b5c0a08 vmovss dword ptr [rip + 0x80a5c5b], xmm0
062ECDED: 488d1d144a0a08 lea rbx, [rip + 0x80a4a14]
062ECDF4: 4c8dad60ffffff lea r13, [rbp - 0xa0]
062ECDFB: 4531e4 xor r12d, r12d
062ECDFE: 803b00 cmp byte ptr [rbx], 0
062ECE01: 7454 je 0x62ece57
062ECE03: c5fc1003 vmovups ymm0, ymmword ptr [rbx]
062ECE07: 8b4320 mov eax, dword ptr [rbx + 0x20]
062ECE0A: 894580 mov dword ptr [rbp - 0x80], eax
062ECE0D: c5fc118560ffffff vmovups ymmword ptr [rbp - 0xa0], ymm0
062ECE15: 80bd60ffffff00 cmp byte ptr [rbp - 0xa0], 0
062ECE1C: 742e je 0x62ece4c
062ECE1E: c5fa1005225c0a08 vmovss xmm0, dword ptr [rip + 0x80a5c22]
062ECE26: c5f82e05bad49803 vucomiss xmm0, dword ptr [rip + 0x398d4ba]
062ECE2E: 7502 jne 0x62ece32
062ECE30: 7b1a jnp 0x62ece4c
062ECE32: 803d0b5c0a0801 cmp byte ptr [rip + 0x80a5c0b], 1
062ECE39: 7509 jne 0x62ece44
062ECE3B: f68568ffffff20 test byte ptr [rbp - 0x98], 0x20
062ECE42: 7408 je 0x62ece4c
062ECE44: c5fa118564ffffff vmovss dword ptr [rbp - 0x9c], xmm0
062ECE4C: 4c89ef mov rdi, r13
062ECE4F: 4489e6 mov esi, r12d
062ECE52: e8990566fd call 0x394d3f0
062ECE57: 49ffc4 inc r12
062ECE5A: 4883c324 add rbx, 0x24
062ECE5E: 4981fc80000000 cmp r12, 0x80
062ECE65: 7597 jne 0x62ecdfe
062ECE67: e9a2ecffff jmp 0x62ebb0e
062ECE6C: e88f31d1f9 call 0
062ECE71: 64488b042500000000 mov rax, qword ptr fs:[0]
062ECE7A: f68010ffffff06 test byte ptr [rax - 0xf0], 6
062ECE81: 0f85b7fcffff jne 0x62ecb3e
062ECE87: e87431d1f9 call 0
062ECE8C: 64488b042500000000 mov rax, qword ptr fs:[0]
062ECE95: 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
062ECE9B: e995fcffff jmp 0x62ecb35
062ECEA0: 83f802 cmp eax, 2
062ECEA3: 7517 jne 0x62ecebc
062ECEA5: c4c17a1086b0000000 vmovss xmm0, dword ptr [r14 + 0xb0]
062ECEAE: c4c17a1186ac000000 vmovss dword ptr [r14 + 0xac], xmm0
062ECEB7: e927ecffff jmp 0x62ebae3
062ECEBC: c4c17a1086ac000000 vmovss xmm0, dword ptr [r14 + 0xac]
062ECEC5: e919ecffff jmp 0x62ebae3
