06493D50: 55 push rbp
06493D51: 4889e5 mov rbp, rsp
06493D54: 4157 push r15
06493D56: 4156 push r14
06493D58: 4155 push r13
06493D5A: 4154 push r12
06493D5C: 53 push rbx
06493D5D: 4881ec28030000 sub rsp, 0x328
06493D64: 4889bd68fdffff mov qword ptr [rbp - 0x298], rdi
06493D6B: 488b3d3662f503 mov rdi, qword ptr [rip + 0x3f56236]
06493D72: 488b07 mov rax, qword ptr [rdi]
06493D75: 488945d0 mov qword ptr [rbp - 0x30], rax
06493D79: 31c0 xor eax, eax
06493D7B: 4d85c0 test r8, r8
06493D7E: 0f8445170000 je 0x64954c9
06493D84: 4989cf mov r15, rcx
06493D87: 4885c9 test rcx, rcx
06493D8A: 0f8439170000 je 0x64954c9
06493D90: 8b8e00070000 mov ecx, dword ptr [rsi + 0x700]
06493D96: 85c9 test ecx, ecx
06493D98: 0f842b170000 je 0x64954c9
06493D9E: 4d89c6 mov r14, r8
06493DA1: 89d3 mov ebx, edx
06493DA3: 83f901 cmp ecx, 1
06493DA6: 7539 jne 0x6493de1
06493DA8: 0fb78604070000 movzx eax, word ptr [rsi + 0x704]
06493DAF: 8d48fe lea ecx, [rax - 2]
06493DB2: 83f93e cmp ecx, 0x3e
06493DB5: 7714 ja 0x6493dcb
06493DB7: 48ba4500004000000040 movabs rdx, 0x4000000040000045
06493DC1: 480fa3ca bt rdx, rcx
06493DC5: 0f8269170000 jb 0x6495534
06493DCB: 3d00020000 cmp eax, 0x200
06493DD0: 0f845e170000 je 0x6495534
06493DD6: 3d00010000 cmp eax, 0x100
06493DDB: 0f8453170000 je 0x6495534
06493DE1: 488b0508b62607 mov rax, qword ptr [rip + 0x726b608]
06493DE8: 4885c0 test rax, rax
06493DEB: 7434 je 0x6493e21
06493DED: 80b8e199000001 cmp byte ptr [rax + 0x99e1], 1
06493DF4: 752b jne 0x6493e21
06493DF6: 80b8e299000001 cmp byte ptr [rax + 0x99e2], 1
06493DFD: 7522 jne 0x6493e21
06493DFF: 80b8b09e000001 cmp byte ptr [rax + 0x9eb0], 1
06493E06: 7519 jne 0x6493e21
06493E08: 488b80489e0000 mov rax, qword ptr [rax + 0x9e48]
06493E0F: 4885c0 test rax, rax
06493E12: 740d je 0x6493e21
06493E14: 488b4008 mov rax, qword ptr [rax + 8]
06493E18: 48898550fdffff mov qword ptr [rbp - 0x2b0], rax
06493E1F: eb0b jmp 0x6493e2c
06493E21: 48c78550fdffff00000000 mov qword ptr [rbp - 0x2b0], 0
06493E2C: 899d5cfdffff mov dword ptr [rbp - 0x2a4], ebx
06493E32: 4889b540fdffff mov qword ptr [rbp - 0x2c0], rsi
06493E39: 84db test bl, bl
06493E3B: 740a je 0x6493e47
06493E3D: c5fa100597647e03 vmovss xmm0, dword ptr [rip + 0x37e6497]
06493E45: eb24 jmp 0x6493e6b
06493E47: 8a0503edf304 mov al, byte ptr [rip + 0x4f3ed03]
06493E4D: 84c0 test al, al
06493E4F: 0f848f160000 je 0x64954e4
06493E55: c5fa1005ebecf304 vmovss xmm0, dword ptr [rip + 0x4f3eceb]
06493E5D: c5fa5e05ab228906 vdivss xmm0, xmm0, dword ptr [rip + 0x68922ab]
06493E65: 8b9d5cfdffff mov ebx, dword ptr [rbp - 0x2a4]
06493E6B: c5fa11854cfdffff vmovss dword ptr [rbp - 0x2b4], xmm0
06493E73: 4d85c9 test r9, r9
06493E76: 0f84ae000000 je 0x6493f2a
06493E7C: 48833d3c5ef50300 cmp qword ptr [rip + 0x3f55e3c], 0
06493E84: 7405 je 0x6493e8b
06493E86: e875c1b6f9 call 0
06493E8B: 64488b042500000000 mov rax, qword ptr fs:[0]
06493E94: 488d9510feffff lea rdx, [rbp - 0x1f0]
06493E9B: be01000000 mov esi, 1
06493EA0: b901000000 mov ecx, 1
06493EA5: 4c893a mov qword ptr [rdx], r15
06493EA8: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
06493EAF: 4889df mov rdi, rbx
06493EB2: e8897ed5fa call 0x11ebd40
06493EB7: 4889df mov rdi, rbx
06493EBA: ba01000000 mov edx, 1
06493EBF: 31f6 xor esi, esi
06493EC1: 31c9 xor ecx, ecx
06493EC3: e8087bd5fa call 0x11eb9d0
06493EC8: b001 mov al, 1
06493ECA: 4889df mov rdi, rbx
06493ECD: beff000000 mov esi, 0xff
06493ED2: 31d2 xor edx, edx
06493ED4: 31c9 xor ecx, ecx
06493ED6: 88832c220100 mov byte ptr [rbx + 0x1222c], al
06493EDC: 808bb223010040 or byte ptr [rbx + 0x123b2], 0x40
06493EE3: 888324210100 mov byte ptr [rbx + 0x12124], al
06493EE9: e892564ffb call 0x1989580
06493EEE: 48833dca5df50300 cmp qword ptr [rip + 0x3f55dca], 0
06493EF6: 7405 je 0x6493efd
06493EF8: e803c1b6f9 call 0
06493EFD: 64488b042500000000 mov rax, qword ptr fs:[0]
06493F06: 8b9d5cfdffff mov ebx, dword ptr [rbp - 0x2a4]
06493F0C: 488bb540fdffff mov rsi, qword ptr [rbp - 0x2c0]
06493F13: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
06493F1A: 80b82c22010001 cmp byte ptr [rax + 0x1222c], 1
06493F21: 7507 jne 0x6493f2a
06493F23: c6802c22010000 mov byte ptr [rax + 0x1222c], 0
06493F2A: 8b8600070000 mov eax, dword ptr [rsi + 0x700]
06493F30: 85c0 test eax, eax
06493F32: 0f8e86150000 jle 0x64954be
06493F38: c4e2791815df7e7e03 vbroadcastss xmm2, dword ptr [rip + 0x37e7edf]
06493F41: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
06493F4A: c4e27979052b788803 vpbroadcastw xmm0, word ptr [rip + 0x388782b]
06493F53: c4e279181d28787e03 vbroadcastss xmm3, dword ptr [rip + 0x37e7828]
06493F5C: c5f057c9 vxorps xmm1, xmm1, xmm1
06493F60: 4531e4 xor r12d, r12d
06493F63: 48c78560fdffff00000000 mov qword ptr [rbp - 0x2a0], 0
06493F6E: 4c89bd30fdffff mov qword ptr [rbp - 0x2d0], r15
06493F75: 4c89b510fdffff mov qword ptr [rbp - 0x2f0], r14
06493F7C: 488d89d8ffffff lea rcx, [rcx - 0x28]
06493F83: 48898d20fdffff mov qword ptr [rbp - 0x2e0], rcx
06493F8A: 488b8d68fdffff mov rcx, qword ptr [rbp - 0x298]
06493F91: c5f82995c0fcffff vmovaps xmmword ptr [rbp - 0x340], xmm2
06493F99: c4e2791815ce877e03 vbroadcastss xmm2, dword ptr [rip + 0x37e87ce]
06493FA2: c5f97f85b0fcffff vmovdqa xmmword ptr [rbp - 0x350], xmm0
06493FAA: c5f8299dd0fcffff vmovaps xmmword ptr [rbp - 0x330], xmm3
06493FB2: 488d5126 lea rdx, [rcx + 0x26]
06493FB6: 4883c108 add rcx, 8
06493FBA: 48898df8fcffff mov qword ptr [rbp - 0x308], rcx
06493FC1: 0fb6cb movzx ecx, bl
06493FC4: 488995f0fcffff mov qword ptr [rbp - 0x310], rdx
06493FCB: 83c902 or ecx, 2
06493FCE: 898d2cfdffff mov dword ptr [rbp - 0x2d4], ecx
06493FD4: c5f82995e0fcffff vmovaps xmmword ptr [rbp - 0x320], xmm2
06493FDC: 4d69ece0000000 imul r13, r12, 0xe0
06493FE3: c4a1782e4c2e64 vucomiss xmm1, dword ptr [rsi + r13 + 0x64]
06493FEA: 0f8364130000 jae 0x6495354
06493FF0: 4901f5 add r13, rsi
06493FF3: c4c178104570 vmovups xmm0, xmmword ptr [r13 + 0x70]
06493FF9: c5f8c205be97620306 vcmpnleps xmm0, xmm0, xmmword ptr [rip + 0x36297be]
06494002: c4e2790ec0 vtestps xmm0, xmm0
06494007: 0f8447130000 je 0x6495354
0649400D: 488d8d78fdffff lea rcx, [rbp - 0x288]
06494014: c78570fdffff01000001 mov dword ptr [rbp - 0x290], 0x1000001
0649401E: c68574fdffff00 mov byte ptr [rbp - 0x28c], 0
06494025: c5f857c0 vxorps xmm0, xmm0, xmm0
06494029: c5fc114178 vmovups ymmword ptr [rcx + 0x78], ymm0
0649402E: c5fc114160 vmovups ymmword ptr [rcx + 0x60], ymm0
06494033: c5fc114140 vmovups ymmword ptr [rcx + 0x40], ymm0
06494038: c5fc114120 vmovups ymmword ptr [rcx + 0x20], ymm0
0649403D: c5fc1101 vmovups ymmword ptr [rcx], ymm0
06494041: 418b8d9c000000 mov ecx, dword ptr [r13 + 0x9c]
06494048: 84db test bl, bl
0649404A: 7454 je 0x64940a0
0649404C: 85c9 test ecx, ecx
0649404E: 7429 je 0x6494079
06494050: 486315898e8b06 movsxd rdx, dword ptr [rip + 0x68b8e89]
06494057: 4885d2 test rdx, rdx
0649405A: 7e29 jle 0x6494085
0649405C: 488d3d2d748906 lea rdi, [rip + 0x689742d]
06494063: 398fc8040000 cmp dword ptr [rdi + 0x4c8], ecx
06494069: 7423 je 0x649408e
0649406B: 4881c748090000 add rdi, 0x948
06494072: 48ffca dec rdx
06494075: 743a je 0x64940b1
06494077: ebea jmp 0x6494063
06494079: 4d8d859c000000 lea r8, [r13 + 0x9c]
06494080: e984000000 jmp 0x6494109
06494085: 4d8d859c000000 lea r8, [r13 + 0x9c]
0649408C: eb2e jmp 0x64940bc
0649408E: 488b5708 mov rdx, qword ptr [rdi + 8]
06494092: 4885d2 test rdx, rdx
06494095: 741a je 0x64940b1
06494097: 80ba0002000001 cmp byte ptr [rdx + 0x200], 1
0649409E: 7511 jne 0x64940b1
064940A0: c68574fdffff01 mov byte ptr [rbp - 0x28c], 1
064940A7: c78570fdffff01010101 mov dword ptr [rbp - 0x290], 0x1010101
064940B1: 4d8d859c000000 lea r8, [r13 + 0x9c]
064940B8: 85c9 test ecx, ecx
064940BA: 744d je 0x6494109
064940BC: 8b3d7206a805 mov edi, dword ptr [rip + 0x5a80672]
064940C2: 4885ff test rdi, rdi
064940C5: 7417 je 0x64940de
064940C7: 488d156a06a805 lea rdx, [rip + 0x5a8066a]
064940CE: 390a cmp dword ptr [rdx], ecx
064940D0: 7446 je 0x6494118
064940D2: 4881c290000000 add rdx, 0x90
064940D9: 48ffcf dec rdi
064940DC: 75f0 jne 0x64940ce
064940DE: 8b3d5818a805 mov edi, dword ptr [rip + 0x5a81858]
064940E4: 4885ff test rdi, rdi
064940E7: 0f8490010000 je 0x649427d
064940ED: 488d154c18a805 lea rdx, [rip + 0x5a8184c]
064940F4: 390a cmp dword ptr [rdx], ecx
064940F6: 7420 je 0x6494118
064940F8: 4881c290000000 add rdx, 0x90
064940FF: 48ffcf dec rdi
06494102: 75f0 jne 0x64940f4
06494104: e974010000 jmp 0x649427d
06494109: 4983bd9000000000 cmp qword ptr [r13 + 0x90], 0
06494111: 755b jne 0x649416e
06494113: e93c120000 jmp 0x6495354
06494118: f642750c test byte ptr [rdx + 0x75], 0xc
0649411C: 7506 jne 0x6494124
0649411E: 488b4a48 mov rcx, qword ptr [rdx + 0x48]
06494122: eb02 jmp 0x6494126
06494124: 31c9 xor ecx, ecx
06494126: 48898d60fdffff mov qword ptr [rbp - 0x2a0], rcx
0649412D: 4885c9 test rcx, rcx
06494130: 752e jne 0x6494160
06494132: 807a7700 cmp byte ptr [rdx + 0x77], 0
06494136: 7928 jns 0x6494160
06494138: 0fb64a78 movzx ecx, byte ptr [rdx + 0x78]
0649413C: 83f901 cmp ecx, 1
0649413F: 7411 je 0x6494152
06494141: 85c9 test ecx, ecx
06494143: 0f8534010000 jne 0x649427d
06494149: 488b0d8048a805 mov rcx, qword ptr [rip + 0x5a84880]
06494150: eb07 jmp 0x6494159
06494152: 488b0d7f48a805 mov rcx, qword ptr [rip + 0x5a8487f]
06494159: 48898d60fdffff mov qword ptr [rbp - 0x2a0], rcx
06494160: 4883bd60fdffff00 cmp qword ptr [rbp - 0x2a0], 0
06494168: 0f840f010000 je 0x649427d
0649416E: 488bbd68fdffff mov rdi, qword ptr [rbp - 0x298]
06494175: 4c89fe mov rsi, r15
06494178: 4c89f2 mov rdx, r14
0649417B: 4c898518fdffff mov qword ptr [rbp - 0x2e8], r8
06494182: e8e9140000 call 0x6495670
06494187: 48833d315bf50300 cmp qword ptr [rip + 0x3f55b31], 0
0649418F: 488b1d9262a805 mov rbx, qword ptr [rip + 0x5a86292]
06494196: 7405 je 0x649419d
06494198: e863beb6f9 call 0
0649419D: 498b5608 mov rdx, qword ptr [r14 + 8]
064941A1: 4885d2 test rdx, rdx
064941A4: 7442 je 0x64941e8
064941A6: 0fb74212 movzx eax, word ptr [rdx + 0x12]
064941AA: ffc8 dec eax
064941AC: 663b059d7a3208 cmp ax, word ptr [rip + 0x8327a9d]
064941B3: 7333 jae 0x64941e8
064941B5: 64488b042500000000 mov rax, qword ptr fs:[0]
064941BE: 418b4e1c mov ecx, dword ptr [r14 + 0x1c]
064941C2: 41b883000000 mov r8d, 0x83
064941C8: 31f6 xor esi, esi
064941CA: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
064941D1: 418b4618 mov eax, dword ptr [r14 + 0x18]
064941D5: 48c1e120 shl rcx, 0x20
064941D9: 4809c1 or rcx, rax
064941DC: c6872421010001 mov byte ptr [rdi + 0x12124], 1
064941E3: e8a8b6daf9 call 0x23f890
064941E8: c4c17a108580000000 vmovss xmm0, dword ptr [r13 + 0x80]
064941F1: c5f057c9 vxorps xmm1, xmm1, xmm1
064941F5: c5f82ec1 vucomiss xmm0, xmm1
064941F9: 0f868e000000 jbe 0x649428d
064941FF: 498b4708 mov rax, qword ptr [r15 + 8]
06494203: 410fb64f12 movzx ecx, byte ptr [r15 + 0x12]
06494208: 41b901040000 mov r9d, 0x401
0649420E: 0fb67312 movzx esi, byte ptr [rbx + 0x12]
06494212: 0fb75038 movzx edx, word ptr [rax + 0x38]
06494216: c4e230f7c9 bextr ecx, ecx, r9d
0649421B: c4e273f7fa shrx edi, edx, ecx
06494220: 488b5308 mov rdx, qword ptr [rbx + 8]
06494224: 83ff01 cmp edi, 1
06494227: 83d700 adc edi, 0
0649422A: c4e230f7f6 bextr esi, esi, r9d
0649422F: 440fb74238 movzx r8d, word ptr [rdx + 0x38]
06494234: c4424bf7c0 shrx r8d, r8d, esi
06494239: 4183f801 cmp r8d, 1
0649423D: 4183d000 adc r8d, 0
06494241: 4439c7 cmp edi, r8d
06494244: 7547 jne 0x649428d
06494246: 0fb7403a movzx eax, word ptr [rax + 0x3a]
0649424A: c4e273f7c0 shrx eax, eax, ecx
0649424F: 0fb74a3a movzx ecx, word ptr [rdx + 0x3a]
06494253: 83f801 cmp eax, 1
06494256: 83d000 adc eax, 0
06494259: c4e24bf7c9 shrx ecx, ecx, esi
0649425E: 83f901 cmp ecx, 1
06494261: 83d100 adc ecx, 0
06494264: 31d2 xor edx, edx
06494266: 39c8 cmp eax, ecx
06494268: b800000000 mov eax, 0
0649426D: 0f94c2 sete dl
06494270: 480f45d8 cmovne rbx, rax
06494274: 48899538fdffff mov qword ptr [rbp - 0x2c8], rdx
0649427B: eb1d jmp 0x649429a
0649427D: 48c78560fdffff00000000 mov qword ptr [rbp - 0x2a0], 0
06494288: e9c7100000 jmp 0x6495354
0649428D: 31db xor ebx, ebx
0649428F: 48c78538fdffff00000000 mov qword ptr [rbp - 0x2c8], 0
0649429A: 48833d1e5af50300 cmp qword ptr [rip + 0x3f55a1e], 0
064942A2: 7405 je 0x64942a9
064942A4: e857bdb6f9 call 0
064942A9: 64488b042500000000 mov rax, qword ptr fs:[0]
064942B2: be01000000 mov esi, 1
064942B7: 488d9510feffff lea rdx, [rbp - 0x1f0]
064942BE: b901000000 mov ecx, 1
064942C3: 4c89bd10feffff mov qword ptr [rbp - 0x1f0], r15
064942CA: 4c8bb0d8ffffff mov r14, qword ptr [rax - 0x28]
064942D1: 4c89f7 mov rdi, r14
064942D4: e8677ad5fa call 0x11ebd40
064942D9: 4c89f7 mov rdi, r14
064942DC: 4889de mov rsi, rbx
064942DF: ba01000000 mov edx, 1
064942E4: 31c9 xor ecx, ecx
064942E6: 4531ff xor r15d, r15d
064942E9: e8e276d5fa call 0x11eb9d0
064942EE: b001 mov al, 1
064942F0: 4188862c220100 mov byte ptr [r14 + 0x1222c], al
064942F7: 41808eb223010040 or byte ptr [r14 + 0x123b2], 0x40
064942FF: 41888624210100 mov byte ptr [r14 + 0x12124], al
06494306: 0fb605a7783208 movzx eax, byte ptr [rip + 0x83278a7]
0649430D: 85c0 test eax, eax
0649430F: 750f jne 0x6494320
06494311: 4531ff xor r15d, r15d
06494314: 4983bd9000000000 cmp qword ptr [r13 + 0x90], 0
0649431C: 410f94c7 sete r15b
06494320: 488b9530fdffff mov rdx, qword ptr [rbp - 0x2d0]
06494327: 488db550feffff lea rsi, [rbp - 0x1b0]
0649432E: c5f057c9 vxorps xmm1, xmm1, xmm1
06494332: c4411057ed vxorps xmm13, xmm13, xmm13
06494337: c4627918259c5f7e03 vbroadcastss xmm12, dword ptr [rip + 0x37e5f9c]
06494340: c57a103d945f7e03 vmovss xmm15, dword ptr [rip + 0x37e5f94]
06494348: c462791805435d7e03 vbroadcastss xmm8, dword ptr [rip + 0x37e5d43]
06494351: c46279180dd2717e03 vbroadcastss xmm9, dword ptr [rip + 0x37e71d2]
0649435A: c462791815516d7e03 vbroadcastss xmm10, dword ptr [rip + 0x37e6d51]
06494363: c46279181dac8a7e03 vbroadcastss xmm11, dword ptr [rip + 0x37e8aac]
0649436C: 488b4a08 mov rcx, qword ptr [rdx + 8]
06494370: 0fb65a12 movzx ebx, byte ptr [rdx + 0x12]
06494374: 486315712c2208 movsxd rdx, dword ptr [rip + 0x8222c71]
0649437B: c5fa104138 vmovss xmm0, dword ptr [rcx + 0x38]
06494380: 48c745b000000000 mov qword ptr [rbp - 0x50], 0
06494388: c5fc118ee0000000 vmovups ymmword ptr [rsi + 0xe0], ymm1
06494390: c5fc118ec0000000 vmovups ymmword ptr [rsi + 0xc0], ymm1
06494398: c5fc118ea0000000 vmovups ymmword ptr [rsi + 0xa0], ymm1
064943A0: c5fc118e80000000 vmovups ymmword ptr [rsi + 0x80], ymm1
064943A8: c5fc114e60 vmovups ymmword ptr [rsi + 0x60], ymm1
064943AD: c5fc114e40 vmovups ymmword ptr [rsi + 0x40], ymm1
064943B2: c5fc114e20 vmovups ymmword ptr [rsi + 0x20], ymm1
064943B7: c5fc110e vmovups ymmword ptr [rsi], ymm1
064943BB: b900000000 mov ecx, 0
064943C0: 4180bdd600000000 cmp byte ptr [r13 + 0xd6], 0
064943C8: 0f45c8 cmovne ecx, eax
064943CB: 4869d2501e0100 imul rdx, rdx, 0x11e50
064943D2: 48833dbe58f50300 cmp qword ptr [rip + 0x3f558be], 0
064943DA: c5f8298500fdffff vmovaps xmmword ptr [rbp - 0x300], xmm0
064943E2: c5fa10854cfdffff vmovss xmm0, dword ptr [rbp - 0x2b4]
064943EA: c4c17a5985b4000000 vmulss xmm0, xmm0, dword ptr [r13 + 0xb4]
064943F3: c5fc118e80000000 vmovups ymmword ptr [rsi + 0x80], ymm1
064943FB: c5fc114e60 vmovups ymmword ptr [rsi + 0x60], ymm1
06494400: c5fc114e40 vmovups ymmword ptr [rsi + 0x40], ymm1
06494405: c5f8100d13bf6103 vmovups xmm1, xmmword ptr [rip + 0x361bf13]
0649440D: 488d355c9e8b06 lea rsi, [rip + 0x68b9e5c]
06494414: c5fb10943234010000 vmovsd xmm2, qword ptr [rdx + rsi + 0x134]
0649441D: c4e27d189c3248010000 vbroadcastss ymm3, dword ptr [rdx + rsi + 0x148]
06494427: c5f8118d54ffffff vmovups xmmword ptr [rbp - 0xac], xmm1
0649442F: c5fb108c3228010000 vmovsd xmm1, qword ptr [rdx + rsi + 0x128]
06494438: c5f0c6ca41 vshufps xmm1, xmm1, xmm2, 0x41
0649443D: c5fb10943220010000 vmovsd xmm2, qword ptr [rdx + rsi + 0x120]
06494446: c5f0c6c978 vshufps xmm1, xmm1, xmm1, 0x78
0649444B: c4e3fd01c9d0 vpermpd ymm1, ymm1, 0xd0
06494451: c4e3750ccb40 vblendps ymm1, ymm1, ymm3, 0x40
06494457: c4e27d189c3240010000 vbroadcastss ymm3, dword ptr [rdx + rsi + 0x140]
06494461: c4e3750ccb80 vblendps ymm1, ymm1, ymm3, 0x80
06494467: c5da2a1df19d8b06 vcvtsi2ss xmm3, xmm4, dword ptr [rip + 0x68b9df1]
0649446F: c4e3750cca03 vblendps ymm1, ymm1, ymm2, 3
06494475: c5fc118d64ffffff vmovups ymmword ptr [rbp - 0x9c], ymm1
0649447D: c5fa108c3244010000 vmovss xmm1, dword ptr [rdx + rsi + 0x144]
06494486: c5fa114d84 vmovss dword ptr [rbp - 0x7c], xmm1
0649448B: c5fb108c3270010000 vmovsd xmm1, qword ptr [rdx + rsi + 0x170]
06494494: c5fb114d88 vmovsd qword ptr [rbp - 0x78], xmm1
06494499: c5f8108c32d0010000 vmovups xmm1, xmmword ptr [rdx + rsi + 0x1d0]
064944A2: c57811adf0feffff vmovups xmmword ptr [rbp - 0x110], xmm13
064944AA: c5f8118d00ffffff vmovups xmmword ptr [rbp - 0x100], xmm1
064944B2: c5fc108c32e0010000 vmovups ymm1, ymmword ptr [rdx + rsi + 0x1e0]
064944BB: c5fc118d10ffffff vmovups ymmword ptr [rbp - 0xf0], ymm1
064944C3: c5f8108c3200020000 vmovups xmm1, xmmword ptr [rdx + rsi + 0x200]
064944CC: 488b9432a0010000 mov rdx, qword ptr [rdx + rsi + 0x1a0]
064944D4: c5f8118d30ffffff vmovups xmmword ptr [rbp - 0xd0], xmm1
064944DC: c5fb100dfca96203 vmovsd xmm1, qword ptr [rip + 0x362a9fc]
064944E4: 48899540ffffff mov qword ptr [rbp - 0xc0], rdx
064944EB: 488b9568fdffff mov rdx, qword ptr [rbp - 0x298]
064944F2: c5fb118d50ffffff vmovsd qword ptr [rbp - 0xb0], xmm1
064944FA: c57811a560feffff vmovups xmmword ptr [rbp - 0x1a0], xmm12
06494502: c7459400000000 mov dword ptr [rbp - 0x6c], 0
06494509: c5f96ec8 vmovd xmm1, eax
0649450D: c5f96e5250 vmovd xmm2, dword ptr [rdx + 0x50]
06494512: c5f162ca vpunpckldq xmm1, xmm1, xmm2
06494516: c5da2a15469d8b06 vcvtsi2ss xmm2, xmm4, dword ptr [rip + 0x68b9d46]
0649451E: c5f173f908 vpslldq xmm1, xmm1, 8
06494523: c5fa7f4d98 vmovdqu xmmword ptr [rbp - 0x68], xmm1
06494528: c5fa1145b8 vmovss dword ptr [rbp - 0x48], xmm0
0649452D: c5825ec3 vdivss xmm0, xmm15, xmm3
06494531: 44897dc0 mov dword ptr [rbp - 0x40], r15d
06494535: 894dbc mov dword ptr [rbp - 0x44], ecx
06494538: c4c17a106d20 vmovss xmm5, dword ptr [r13 + 0x20]
0649453E: c5d259354e9d7e03 vmulss xmm6, xmm5, dword ptr [rip + 0x37e9d4e]
06494546: c5d2592d42697e03 vmulss xmm5, xmm5, dword ptr [rip + 0x37e6942]
0649454E: c4c17a106510 vmovss xmm4, dword ptr [r13 + 0x10]
06494554: c5825eca vdivss xmm1, xmm15, xmm2
06494558: c4417828fc vmovaps xmm15, xmm12
0649455D: c463110cf001 vblendps xmm14, xmm13, xmm0, 1
06494563: c4e27918ed vbroadcastss xmm5, xmm5
06494568: c4e27918fe vbroadcastss xmm7, xmm6
0649456D: c4e37921c91d vinsertps xmm1, xmm0, xmm1, 0x1d
06494573: c5f82885c0fcffff vmovaps xmm0, xmmword ptr [rbp - 0x340]
0649457B: c5d054f0 vandps xmm6, xmm5, xmm0
0649457F: c5c856b5d0fcffff vorps xmm6, xmm6, xmmword ptr [rbp - 0x330]
06494587: c5c858ed vaddps xmm5, xmm6, xmm5
0649458B: c5fa5bf5 vcvttps2dq xmm6, xmm5
0649458F: c5f85bee vcvtdq2ps xmm5, xmm6
06494593: c4c251b8f8 vfmadd231ps xmm7, xmm5, xmm8
06494598: c462791805876f7e03 vbroadcastss xmm8, dword ptr [rip + 0x37e6f87]
064945A1: c4e239b8fd vfmadd231ps xmm7, xmm8, xmm5
064945A6: c5c059ef vmulps xmm5, xmm7, xmm7
064945AA: c44251a8ca vfmadd213ps xmm9, xmm5, xmm10
064945AF: c462791815b8687e03 vbroadcastss xmm10, dword ptr [rip + 0x37e68b8]
064945B8: c55059c7 vmulps xmm8, xmm5, xmm7
064945BC: c44251a8d3 vfmadd213ps xmm10, xmm5, xmm11
064945C1: c46279181dce5a7e03 vbroadcastss xmm11, dword ptr [rip + 0x37e5ace]
064945CA: c44251a8cb vfmadd213ps xmm9, xmm5, xmm11
064945CF: c46279181d309a7e03 vbroadcastss xmm11, dword ptr [rip + 0x37e9a30]
064945D8: c44251a8cc vfmadd213ps xmm9, xmm5, xmm12
064945DD: c44251a8d3 vfmadd213ps xmm10, xmm5, xmm11
064945E2: c46239a8d7 vfmadd213ps xmm10, xmm8, xmm7
064945E7: c5782885e0fcffff vmovaps xmm8, xmmword ptr [rbp - 0x320]
064945EF: c5b854ee vandps xmm5, xmm8, xmm6
064945F3: c591fafd vpsubd xmm7, xmm13, xmm5
064945F7: c5b976ed vpcmpeqd xmm5, xmm8, xmm5
064945FB: c4c3294ae950 vblendvps xmm5, xmm10, xmm9, xmm5
06494601: c4c3314afa70 vblendvps xmm7, xmm9, xmm10, xmm7
06494607: c46279180d9c737e03 vbroadcastss xmm9, dword ptr [rip + 0x37e739c]
06494610: c55057d0 vxorps xmm10, xmm5, xmm0
06494614: c53054c6 vandps xmm8, xmm9, xmm6
06494618: c4413976c1 vpcmpeqd xmm8, xmm8, xmm9
0649461D: c443514ad280 vblendvps xmm10, xmm5, xmm10, xmm8
06494623: c4c279186d14 vbroadcastss xmm5, dword ptr [r13 + 0x14]
06494629: c4627918c3 vbroadcastss xmm8, xmm3
0649462E: c443510cdd0d vblendps xmm11, xmm5, xmm13, 0xd
06494634: c4e27918ea vbroadcastss xmm5, xmm2
06494639: c59059d4 vmulps xmm2, xmm13, xmm4
0649463D: c4412059e5 vmulps xmm12, xmm11, xmm13
06494642: c4e221a8ea vfmadd213ps xmm5, xmm11, xmm2
06494647: c578101dd1dc6103 vmovups xmm11, xmmword ptr [rip + 0x361dcd1]
0649464F: c44259a8c4 vfmadd213ps xmm8, xmm4, xmm12
06494654: c5c9fa25f45a6103 vpsubd xmm4, xmm6, xmmword ptr [rip + 0x3615af4]
0649465C: c59858da vaddps xmm3, xmm12, xmm2
06494660: c5c057f0 vxorps xmm6, xmm7, xmm0
06494664: c4c178104500 vmovups xmm0, xmmword ptr [r13]
0649466A: c5a058d2 vaddps xmm2, xmm11, xmm2
0649466E: c5b1dbe4 vpand xmm4, xmm9, xmm4
06494672: c59858d2 vaddps xmm2, xmm12, xmm2
06494676: c5781025e21d6203 vmovups xmm12, xmmword ptr [rip + 0x3621de2]
0649467E: c5b176e4 vpcmpeqd xmm4, xmm9, xmm4
06494682: c4e3414ae640 vblendvps xmm4, xmm7, xmm6, xmm4
06494688: c4c12859f4 vmulps xmm6, xmm10, xmm12
0649468D: c44219aed5 vfnmsub213ps xmm10, xmm12, xmm13
06494692: c4c3490cfa02 vblendps xmm7, xmm6, xmm10, 2
06494698: c528c6ce06 vshufps xmm9, xmm10, xmm6, 6
0649469D: c528c6d610 vshufps xmm10, xmm10, xmm6, 0x10
064946A2: c5a8c6f622 vshufps xmm6, xmm10, xmm6, 0x22
064946A7: c5005cd4 vsubps xmm10, xmm15, xmm4
064946AB: c5c0c6ff18 vshufps xmm7, xmm7, xmm7, 0x18
064946B0: c463310ccc02 vblendps xmm9, xmm9, xmm4, 2
064946B6: c4e3410cfc01 vblendps xmm7, xmm7, xmm4, 1
064946BC: c4e3490cf404 vblendps xmm6, xmm6, xmm4, 4
064946C2: c44229b8cd vfmadd231ps xmm9, xmm10, xmm13
064946C7: c4c229b8fd vfmadd231ps xmm7, xmm10, xmm13
064946CC: c4c219b8f2 vfmadd231ps xmm6, xmm12, xmm10
064946D1: c44138c6d0ff vshufps xmm10, xmm8, xmm8, 0xff
064946D7: c4c3410ce508 vblendps xmm4, xmm7, xmm13, 8
064946DD: c443310ccd08 vblendps xmm9, xmm9, xmm13, 8
064946E3: c4c138c6f855 vshufps xmm7, xmm8, xmm8, 0x55
064946E9: c4c3490cf508 vblendps xmm6, xmm6, xmm13, 8
064946EF: c5b059ff vmulps xmm7, xmm9, xmm7
064946F3: c4c221b8fa vfmadd231ps xmm7, xmm11, xmm10
064946F8: c4427918d0 vbroadcastss xmm10, xmm8
064946FD: c44138c6c0aa vshufps xmm8, xmm8, xmm8, 0xaa
06494703: c4c259b8fa vfmadd231ps xmm7, xmm4, xmm10
06494708: c550c6d5ff vshufps xmm10, xmm5, xmm5, 0xff
0649470D: c4c249b8f8 vfmadd231ps xmm7, xmm6, xmm8
06494712: c550c6c555 vshufps xmm8, xmm5, xmm5, 0x55
06494717: c4413059c0 vmulps xmm8, xmm9, xmm8
0649471C: c44221b8c2 vfmadd231ps xmm8, xmm11, xmm10
06494721: c4627918d5 vbroadcastss xmm10, xmm5
06494726: c5d0c6edaa vshufps xmm5, xmm5, xmm5, 0xaa
0649472B: c44259b8c2 vfmadd231ps xmm8, xmm4, xmm10
06494730: c560c6d3ff vshufps xmm10, xmm3, xmm3, 0xff
06494735: c46249b8c5 vfmadd231ps xmm8, xmm6, xmm5
0649473A: c5e0c6eb55 vshufps xmm5, xmm3, xmm3, 0x55
0649473F: c5b059ed vmulps xmm5, xmm9, xmm5
06494743: c4c221b8ea vfmadd231ps xmm5, xmm11, xmm10
06494748: c4627918d3 vbroadcastss xmm10, xmm3
0649474D: c5e0c6dbaa vshufps xmm3, xmm3, xmm3, 0xaa
06494752: c4c259b8ea vfmadd231ps xmm5, xmm4, xmm10
06494757: c568c6d255 vshufps xmm10, xmm2, xmm2, 0x55
0649475C: c4413059ca vmulps xmm9, xmm9, xmm10
06494761: c568c6d2aa vshufps xmm10, xmm2, xmm2, 0xaa
06494766: c4e249b8eb vfmadd231ps xmm5, xmm6, xmm3
0649476B: c4e27918da vbroadcastss xmm3, xmm2
06494770: c5e8c6d2ff vshufps xmm2, xmm2, xmm2, 0xff
06494775: c46221b8ca vfmadd231ps xmm9, xmm11, xmm2
0649477A: c5c0c6d755 vshufps xmm2, xmm7, xmm7, 0x55
0649477F: c5e859d1 vmulps xmm2, xmm2, xmm1
06494783: c46259b8cb vfmadd231ps xmm9, xmm4, xmm3
06494788: c4e27918df vbroadcastss xmm3, xmm7
0649478D: c5c0c6e7aa vshufps xmm4, xmm7, xmm7, 0xaa
06494792: c44249b8ca vfmadd231ps xmm9, xmm6, xmm10
06494797: c5c0c6f7ff vshufps xmm6, xmm7, xmm7, 0xff
0649479C: c4c138c6f8ff vshufps xmm7, xmm8, xmm8, 0xff
064947A2: c4e221b8d6 vfmadd231ps xmm2, xmm11, xmm6
064947A7: c4c138c6f0aa vshufps xmm6, xmm8, xmm8, 0xaa
064947AD: c4e209b8d3 vfmadd231ps xmm2, xmm14, xmm3
064947B2: c4c138c6d855 vshufps xmm3, xmm8, xmm8, 0x55
064947B8: c5e059d9 vmulps xmm3, xmm3, xmm1
064947BC: c4e221b8df vfmadd231ps xmm3, xmm11, xmm7
064947C1: c5d0c6fdaa vshufps xmm7, xmm5, xmm5, 0xaa
064947C6: c4e211b8d4 vfmadd231ps xmm2, xmm13, xmm4
064947CB: c4c27918e0 vbroadcastss xmm4, xmm8
064947D0: c44130c6c1ff vshufps xmm8, xmm9, xmm9, 0xff
064947D6: c4e209b8dc vfmadd231ps xmm3, xmm14, xmm4
064947DB: c5d0c6e555 vshufps xmm4, xmm5, xmm5, 0x55
064947E0: c5d859e1 vmulps xmm4, xmm4, xmm1
064947E4: c4e211b8de vfmadd231ps xmm3, xmm13, xmm6
064947E9: c4e27918f5 vbroadcastss xmm6, xmm5
064947EE: c5d0c6edff vshufps xmm5, xmm5, xmm5, 0xff
064947F3: c4e221b8e5 vfmadd231ps xmm4, xmm11, xmm5
064947F8: c4c27918e9 vbroadcastss xmm5, xmm9
064947FD: c4e209b8e6 vfmadd231ps xmm4, xmm14, xmm6
06494802: c4c130c6f155 vshufps xmm6, xmm9, xmm9, 0x55
06494808: c5c859c9 vmulps xmm1, xmm6, xmm1
0649480C: c4e3110cf001 vblendps xmm6, xmm13, xmm0, 1
06494812: c4c221b8c8 vfmadd231ps xmm1, xmm11, xmm8
06494817: c57b101dc1a66203 vmovsd xmm11, qword ptr [rip + 0x362a6c1]
0649481F: c560c6c3ff vshufps xmm8, xmm3, xmm3, 0xff
06494824: c4e211b8e7 vfmadd231ps xmm4, xmm13, xmm7
06494829: c4c130c6f9aa vshufps xmm7, xmm9, xmm9, 0xaa
0649482F: c4e209b8cd vfmadd231ps xmm1, xmm14, xmm5
06494834: c4c279186d04 vbroadcastss xmm5, dword ptr [r13 + 4]
0649483A: c558c6ccff vshufps xmm9, xmm4, xmm4, 0xff
0649483F: c4e211b8cf vfmadd231ps xmm1, xmm13, xmm7
06494844: c5fa103d905a7e03 vmovss xmm7, dword ptr [rip + 0x37e5a90]
0649484C: c570c6d1ff vshufps xmm10, xmm1, xmm1, 0xff
06494851: c4e35121ef10 vinsertps xmm5, xmm5, xmm7, 0x10
06494857: c5c814fd vunpcklps xmm7, xmm6, xmm5
0649485B: c5e8c6ea55 vshufps xmm5, xmm2, xmm2, 0x55
06494860: c5e8c6f2ff vshufps xmm6, xmm2, xmm2, 0xff
06494865: c5a059ed vmulps xmm5, xmm11, xmm5
06494869: c4e241b8ee vfmadd231ps xmm5, xmm7, xmm6
0649486E: c5e0c6f355 vshufps xmm6, xmm3, xmm3, 0x55
06494873: c5a059f6 vmulps xmm6, xmm11, xmm6
06494877: c4c241b8f0 vfmadd231ps xmm6, xmm7, xmm8
0649487C: c558c6c455 vshufps xmm8, xmm4, xmm4, 0x55
06494881: c4413859c3 vmulps xmm8, xmm8, xmm11
06494886: c44241b8c1 vfmadd231ps xmm8, xmm7, xmm9
0649488B: c570c6c955 vshufps xmm9, xmm1, xmm1, 0x55
06494890: c4413059cb vmulps xmm9, xmm9, xmm11
06494895: c57a101d3f5a7e03 vmovss xmm11, dword ptr [rip + 0x37e5a3f]
0649489D: c44241b8ca vfmadd231ps xmm9, xmm7, xmm10
064948A2: c4e27918fa vbroadcastss xmm7, xmm2
064948A7: c5e8c6d2aa vshufps xmm2, xmm2, xmm2, 0xaa
064948AC: c4e221b8ef vfmadd231ps xmm5, xmm11, xmm7
064948B1: c4e219b8ea vfmadd231ps xmm5, xmm12, xmm2
064948B6: c4e27918d3 vbroadcastss xmm2, xmm3
064948BB: c4e221b8f2 vfmadd231ps xmm6, xmm11, xmm2
064948C0: c5e0c6d3aa vshufps xmm2, xmm3, xmm3, 0xaa
064948C5: c5f811ad10feffff vmovups xmmword ptr [rbp - 0x1f0], xmm5
064948CD: c4e219b8f2 vfmadd231ps xmm6, xmm12, xmm2
064948D2: c4e27918d4 vbroadcastss xmm2, xmm4
064948D7: c46221b8c2 vfmadd231ps xmm8, xmm11, xmm2
064948DC: c5d8c6d4aa vshufps xmm2, xmm4, xmm4, 0xaa
064948E1: c5f811b520feffff vmovups xmmword ptr [rbp - 0x1e0], xmm6
064948E9: c46219b8c2 vfmadd231ps xmm8, xmm12, xmm2
064948EE: c4e27918d1 vbroadcastss xmm2, xmm1
064948F3: c5f0c6c9aa vshufps xmm1, xmm1, xmm1, 0xaa
064948F8: c46221b8ca vfmadd231ps xmm9, xmm11, xmm2
064948FD: c4e2791815fe727e03 vbroadcastss xmm2, dword ptr [rip + 0x37e72fe]
06494906: c578118530feffff vmovups xmmword ptr [rbp - 0x1d0], xmm8
0649490E: c46219b8c9 vfmadd231ps xmm9, xmm12, xmm1
06494913: c578118d40feffff vmovups xmmword ptr [rbp - 0x1c0], xmm9
0649491B: c4c17b104d30 vmovsd xmm1, qword ptr [r13 + 0x30]
06494921: c4c171144d40 vunpcklpd xmm1, xmm1, xmmword ptr [r13 + 0x40]
06494927: c5f8118d70feffff vmovups xmmword ptr [rbp - 0x190], xmm1
0649492F: 498b4510 mov rax, qword ptr [r13 + 0x10]
06494933: 48898580feffff mov qword ptr [rbp - 0x180], rax
0649493A: c4c178284d10 vmovaps xmm1, xmmword ptr [r13 + 0x10]
06494940: c4e2699aca vfmsub132ps xmm1, xmm2, xmm2
06494945: c4e279b80d62916103 vfmadd231ps xmm1, xmm0, xmmword ptr [rip + 0x3619162]
0649494E: c5f8138d88feffff vmovlps qword ptr [rbp - 0x178], xmm1
06494956: 0f85c00a0000 jne 0x649541c
0649495C: 64488b042500000000 mov rax, qword ptr fs:[0]
06494965: 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
0649496B: a806 test al, 6
0649496D: 7509 jne 0x6494978
0649496F: b958000000 mov ecx, 0x58
06494974: a820 test al, 0x20
06494976: 7405 je 0x649497d
06494978: b95c000000 mov ecx, 0x5c
0649497D: 488d050c262208 lea rax, [rip + 0x822260c]
06494984: 488d15c5398307 lea rdx, [rip + 0x78339c5]
0649498B: 4c8bbd68fdffff mov r15, qword ptr [rbp - 0x298]
06494992: 48630401 movsxd rax, dword ptr [rcx + rax]
06494996: 4869c830070000 imul rcx, rax, 0x730
0649499D: c5fa108411d0060000 vmovss xmm0, dword ptr [rcx + rdx + 0x6d0]
064949A6: c5fa109411d4060000 vmovss xmm2, dword ptr [rcx + rdx + 0x6d4]
064949AF: 80bc111407000001 cmp byte ptr [rcx + rdx + 0x714], 1
064949B7: 488d040a lea rax, [rdx + rcx]
064949BB: 0f858f0a0000 jne 0x6495450
064949C1: c5ea5cd8 vsubss xmm3, xmm2, xmm0
064949C5: c5fb1088f0060000 vmovsd xmm1, qword ptr [rax + 0x6f0]
064949CD: c5ea5ed3 vdivss xmm2, xmm2, xmm3
064949D1: c4e279181d46747e03 vbroadcastss xmm3, dword ptr [rip + 0x37e7446]
064949DA: c5f857c3 vxorps xmm0, xmm0, xmm3
064949DE: c5ea59c0 vmulss xmm0, xmm2, xmm0
064949E2: c5e857d3 vxorps xmm2, xmm2, xmm3
064949E6: c5f96fa500fdffff vmovdqa xmm4, xmmword ptr [rbp - 0x300]
064949EE: b801040000 mov eax, 0x401
064949F3: c5fb12c0 vmovddup xmm0, xmm0
064949F7: c4e278f7c3 bextr eax, ebx, eax
064949FC: c4e37921c230 vinsertps xmm0, xmm0, xmm2, 0x30
06494A02: c5fa1015d2587e03 vmovss xmm2, dword ptr [rip + 0x37e58d2]
06494A0A: c5f96ed8 vmovd xmm3, eax
06494A0E: c4e3790cc103 vblendps xmm0, xmm0, xmm1, 3
06494A14: c5f8118550feffff vmovups xmmword ptr [rbp - 0x1b0], xmm0
06494A1C: c4c178104570 vmovups xmm0, xmmword ptr [r13 + 0x70]
06494A22: c5d9d1db vpsrlw xmm3, xmm4, xmm3
06494A26: c4e2613e9db0fcffff vpmaxuw xmm3, xmm3, xmmword ptr [rbp - 0x350]
06494A2F: c4e2791825a4587e03 vbroadcastss xmm4, dword ptr [rip + 0x37e58a4]
06494A38: c5f8118560feffff vmovups xmmword ptr [rbp - 0x1a0], xmm0
06494A40: c4e27933db vpmovzxwd xmm3, xmm3
06494A45: c5f85bdb vcvtdq2ps xmm3, xmm3
06494A49: c5d85edb vdivps xmm3, xmm4, xmm3
06494A4D: c5f8139d48ffffff vmovlps qword ptr [rbp - 0xb8], xmm3
06494A55: c4c11a2a8598000000 vcvtsi2ss xmm0, xmm12, dword ptr [r13 + 0x98]
06494A5E: c4c17a104d64 vmovss xmm1, dword ptr [r13 + 0x64]
06494A64: c5fa118550ffffff vmovss dword ptr [rbp - 0xb0], xmm0
06494A6C: c4c17a1085b0000000 vmovss xmm0, dword ptr [r13 + 0xb0]
06494A75: c5fa5f0503987e03 vmaxss xmm0, xmm0, dword ptr [rip + 0x37e9803]
06494A7D: c5ea5ec0 vdivss xmm0, xmm2, xmm0
06494A81: c5fa1015fb6c7e03 vmovss xmm2, dword ptr [rip + 0x37e6cfb]
06494A89: c4e37121c810 vinsertps xmm1, xmm1, xmm0, 0x10
06494A8F: c4c2699d85ac000000 vfnmadd132ss xmm0, xmm2, dword ptr [r13 + 0xac]
06494A98: c4e37121c020 vinsertps xmm0, xmm1, xmm0, 0x20
06494A9E: c4e379210504667e0330 vinsertps xmm0, xmm0, dword ptr [rip + 0x37e6604], 0x30
06494AA8: c5f8118554ffffff vmovups xmmword ptr [rbp - 0xac], xmm0
06494AB0: 498b85a0000000 mov rax, qword ptr [r13 + 0xa0]
06494AB7: 4885c0 test rax, rax
06494ABA: 0f85bc090000 jne 0x649547c
06494AC0: c4c17a108580000000 vmovss xmm0, dword ptr [r13 + 0x80]
06494AC9: b950000000 mov ecx, 0x50
06494ACE: c5fa114590 vmovss dword ptr [rbp - 0x70], xmm0
06494AD3: 418b8584000000 mov eax, dword ptr [r13 + 0x84]
06494ADA: 894594 mov dword ptr [rbp - 0x6c], eax
06494ADD: 410fb68588000000 movzx eax, byte ptr [r13 + 0x88]
06494AE5: 894598 mov dword ptr [rbp - 0x68], eax
06494AE8: 418b4560 mov eax, dword ptr [r13 + 0x60]
06494AEC: ffc8 dec eax
06494AEE: 83f803 cmp eax, 3
06494AF1: 770d ja 0x6494b00
06494AF3: 89c0 mov eax, eax
06494AF5: 488d0d04ab7f03 lea rcx, [rip + 0x37fab04]
06494AFC: 488b0cc1 mov rcx, qword ptr [rcx + rax*8]
06494B00: 418b040f mov eax, dword ptr [r15 + rcx]
06494B04: 498d4f48 lea rcx, [r15 + 0x48]
06494B08: 8945a4 mov dword ptr [rbp - 0x5c], eax
06494B0B: 498d4754 lea rax, [r15 + 0x54]
06494B0F: 4180bdd400000000 cmp byte ptr [r13 + 0xd4], 0
06494B17: 480f45c1 cmovne rax, rcx
06494B1B: 48833d9d51f50300 cmp qword ptr [rip + 0x3f5519d], 0
06494B23: 8b00 mov eax, dword ptr [rax]
06494B25: 8945a8 mov dword ptr [rbp - 0x58], eax
06494B28: 498b85c0000000 mov rax, qword ptr [r13 + 0xc0]
06494B2F: 488945b0 mov qword ptr [rbp - 0x50], rax
06494B33: c4c17a1085d0000000 vmovss xmm0, dword ptr [r13 + 0xd0]
06494B3C: c5fa1145ac vmovss dword ptr [rbp - 0x54], xmm0
06494B41: 7405 je 0x6494b48
06494B43: e8b8b4b6f9 call 0
06494B48: 410fb77728 movzx esi, word ptr [r15 + 0x28]
06494B4D: 4885f6 test rsi, rsi
06494B50: 7444 je 0x6494b96
06494B52: 64488b042500000000 mov rax, qword ptr fs:[0]
06494B5B: 4189f6 mov r14d, esi
06494B5E: b9c0010000 mov ecx, 0x1c0
06494B63: 488d9510feffff lea rdx, [rbp - 0x1f0]
06494B6A: 41c1ee02 shr r14d, 2
06494B6E: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
06494B75: 4889df mov rdi, rbx
06494B78: e8a3b9bff9 call 0x90520
06494B7D: 4889df mov rdi, rbx
06494B80: 4c89f6 mov rsi, r14
06494B83: 4889c2 mov rdx, rax
06494B86: e845bd49fa call 0x9308d0
06494B8B: 6642c78473807000000000 mov word ptr [rbx + r14*2 + 0x7080], 0
06494B96: c5f857c0 vxorps xmm0, xmm0, xmm0
06494B9A: c4c178c285c000000000 vcmpeqps xmm0, xmm0, xmmword ptr [r13 + 0xc0]
06494BA4: 488b85f0fcffff mov rax, qword ptr [rbp - 0x310]
06494BAB: c5f850c8 vmovmskps ecx, xmm0
06494BAF: f6d1 not cl
06494BB1: f6c103 test cl, 3
06494BB4: 750e jne 0x6494bc4
06494BB6: 4963858c000000 movsxd rax, dword ptr [r13 + 0x8c]
06494BBD: 480385f8fcffff add rax, qword ptr [rbp - 0x308]
06494BC4: 4883bd98fdffff00 cmp qword ptr [rbp - 0x268], 0
06494BCC: 41be04000000 mov r14d, 4
06494BD2: 0fb600 movzx eax, byte ptr [rax]
06494BD5: 48898500fdffff mov qword ptr [rbp - 0x300], rax
06494BDC: 440f44b52cfdffff cmove r14d, dword ptr [rbp - 0x2d4]
06494BE4: 4983bd9000000000 cmp qword ptr [r13 + 0x90], 0
06494BEC: 742c je 0x6494c1a
06494BEE: 48833dca50f50300 cmp qword ptr [rip + 0x3f550ca], 0
06494BF6: 745f je 0x6494c57
06494BF8: e803b4b6f9 call 0
06494BFD: 488bb520fdffff mov rsi, qword ptr [rbp - 0x2e0]
06494C04: 4c89ff mov rdi, r15
06494C07: 488d9570fdffff lea rdx, [rbp - 0x290]
06494C0E: e89d0d0000 call 0x64959b0
06494C13: e8e8b3b6f9 call 0
06494C18: eb53 jmp 0x6494c6d
06494C1A: 48833d9e50f50300 cmp qword ptr [rip + 0x3f5509e], 0
06494C22: 7405 je 0x6494c29
06494C24: e8d7b3b6f9 call 0
06494C29: 64488b042500000000 mov rax, qword ptr fs:[0]
06494C32: 488b8d60fdffff mov rcx, qword ptr [rbp - 0x2a0]
06494C39: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
06494C40: 410fb7472a movzx eax, word ptr [r15 + 0x2a]
06494C45: 4885c9 test rcx, rcx
06494C48: 0f8419010000 je 0x6494d67
06494C4E: 488b4928 mov rcx, qword ptr [rcx + 0x28]
06494C52: e912010000 jmp 0x6494d69
06494C57: 488bb520fdffff mov rsi, qword ptr [rbp - 0x2e0]
06494C5E: 4c89ff mov rdi, r15
06494C61: 488d9570fdffff lea rdx, [rbp - 0x290]
06494C68: e8430d0000 call 0x64959b0
06494C6D: 64488b042500000000 mov rax, qword ptr fs:[0]
06494C76: 498b8da0000000 mov rcx, qword ptr [r13 + 0xa0]
06494C7D: 488b9518fdffff mov rdx, qword ptr [rbp - 0x2e8]
06494C84: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
06494C8B: 410fb7473e movzx eax, word ptr [r15 + 0x3e]
06494C90: 4885c9 test rcx, rcx
06494C93: 7507 jne 0x6494c9c
06494C95: 488b0d4c522d08 mov rcx, qword ptr [rip + 0x82d524c]
06494C9C: 4885c9 test rcx, rcx
06494C9F: 7406 je 0x6494ca7
06494CA1: 488b4928 mov rcx, qword ptr [rcx + 0x28]
06494CA5: eb02 jmp 0x6494ca9
06494CA7: 31c9 xor ecx, ecx
06494CA9: 4885c0 test rax, rax
06494CAC: 7442 je 0x6494cf0
06494CAE: 4189c7 mov r15d, eax
06494CB1: 41c1ef02 shr r15d, 2
06494CB5: 4a394cfb40 cmp qword ptr [rbx + r15*8 + 0x40], rcx
06494CBA: 7434 je 0x6494cf0
06494CBC: 4a894cfb40 mov qword ptr [rbx + r15*8 + 0x40], rcx
06494CC1: 2403 and al, 3
06494CC3: b901000000 mov ecx, 1
06494CC8: 4889df mov rdi, rbx
06494CCB: 4c89fe mov rsi, r15
06494CCE: 31d2 xor edx, edx
06494CD0: c4e2f9f7c1 shlx rax, rcx, rax
06494CD5: 48094320 or qword ptr [rbx + 0x20], rax
06494CD9: e8f29349fa call 0x92e0d0
06494CDE: 488b9518fdffff mov rdx, qword ptr [rbp - 0x2e8]
06494CE5: 6642c7847b006200000000 mov word ptr [rbx + r15*2 + 0x6200], 0
06494CF0: 833a00 cmp dword ptr [rdx], 0
06494CF3: 0f8547010000 jne 0x6494e40
06494CF9: 498b8d90000000 mov rcx, qword ptr [r13 + 0x90]
06494D00: 66b80100 mov ax, 1
06494D04: 8a513e mov dl, byte ptr [rcx + 0x3e]
06494D07: 80fa03 cmp dl, 3
06494D0A: 7404 je 0x6494d10
06494D0C: 0fb7413c movzx eax, word ptr [rcx + 0x3c]
06494D10: 31f6 xor esi, esi
06494D12: 80fa02 cmp dl, 2
06494D15: 400f94c6 sete sil
06494D19: 31d2 xor edx, edx
06494D1B: 4531f6 xor r14d, r14d
06494D1E: 8d74b601 lea esi, [rsi + rsi*4 + 1]
06494D22: 66f7f6 div si
06494D25: 4c8bbd68fdffff mov r15, qword ptr [rbp - 0x298]
06494D2C: 6683f802 cmp ax, 2
06494D30: 410f93c6 setae r14b
06494D34: 7265 jb 0x6494d9b
06494D36: 48833d824ff50300 cmp qword ptr [rip + 0x3f54f82], 0
06494D3E: 0f848b000000 je 0x6494dcf
06494D44: e8b7b2b6f9 call 0
06494D49: 64488b042500000000 mov rax, qword ptr fs:[0]
06494D52: 498b8d90000000 mov rcx, qword ptr [r13 + 0x90]
06494D59: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
06494D60: 410fb7472e movzx eax, word ptr [r15 + 0x2e]
06494D65: eb5f jmp 0x6494dc6
06494D67: 31c9 xor ecx, ecx
06494D69: 4531f6 xor r14d, r14d
06494D6C: 4885c0 test rax, rax
06494D6F: 0f84cb000000 je 0x6494e40
06494D75: 4189c7 mov r15d, eax
06494D78: 41c1ef02 shr r15d, 2
06494D7C: 4a394cfb40 cmp qword ptr [rbx + r15*8 + 0x40], rcx
06494D81: 0f84b9000000 je 0x6494e40
06494D87: 4a894cfb40 mov qword ptr [rbx + r15*8 + 0x40], rcx
06494D8C: 2403 and al, 3
06494D8E: b901000000 mov ecx, 1
06494D93: 4531f6 xor r14d, r14d
06494D96: e984000000 jmp 0x6494e1f
06494D9B: 48833d1d4ff50300 cmp qword ptr [rip + 0x3f54f1d], 0
06494DA3: 7441 je 0x6494de6
06494DA5: e856b2b6f9 call 0
06494DAA: 64488b042500000000 mov rax, qword ptr fs:[0]
06494DB3: 498b8d90000000 mov rcx, qword ptr [r13 + 0x90]
06494DBA: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
06494DC1: 410fb7472a movzx eax, word ptr [r15 + 0x2a]
06494DC6: 4885c9 test rcx, rcx
06494DC9: 7530 jne 0x6494dfb
06494DCB: 31c9 xor ecx, ecx
06494DCD: eb30 jmp 0x6494dff
06494DCF: 64488b042500000000 mov rax, qword ptr fs:[0]
06494DD8: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
06494DDF: 410fb7472e movzx eax, word ptr [r15 + 0x2e]
06494DE4: eb15 jmp 0x6494dfb
06494DE6: 64488b042500000000 mov rax, qword ptr fs:[0]
06494DEF: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
06494DF6: 410fb7472a movzx eax, word ptr [r15 + 0x2a]
06494DFB: 488b4928 mov rcx, qword ptr [rcx + 0x28]
06494DFF: 6685c0 test ax, ax
06494E02: 743c je 0x6494e40
06494E04: 440fb7f8 movzx r15d, ax
06494E08: 41c1ef02 shr r15d, 2
06494E0C: 4a394cfb40 cmp qword ptr [rbx + r15*8 + 0x40], rcx
06494E11: 742d je 0x6494e40
06494E13: 4a894cfb40 mov qword ptr [rbx + r15*8 + 0x40], rcx
06494E18: 2403 and al, 3
06494E1A: b901000000 mov ecx, 1
06494E1F: c4e2f9f7c1 shlx rax, rcx, rax
06494E24: 48094320 or qword ptr [rbx + 0x20], rax
06494E28: 4889df mov rdi, rbx
06494E2B: 4c89fe mov rsi, r15
06494E2E: 31d2 xor edx, edx
06494E30: e89b9249fa call 0x92e0d0
06494E35: 6642c7847b006200000000 mov word ptr [rbx + r15*2 + 0x6200], 0
06494E40: 48833d784ef50300 cmp qword ptr [rip + 0x3f54e78], 0
06494E48: 7405 je 0x6494e4f
06494E4A: e8b1b1b6f9 call 0
06494E4F: 488b8568fdffff mov rax, qword ptr [rbp - 0x298]
06494E56: 0fb7403a movzx eax, word ptr [rax + 0x3a]
06494E5A: 4885c0 test rax, rax
06494E5D: 745a je 0x6494eb9
06494E5F: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
06494E68: 488b9510fdffff mov rdx, qword ptr [rbp - 0x2f0]
06494E6F: 4189c7 mov r15d, eax
06494E72: 41c1ef02 shr r15d, 2
06494E76: 488b99d8ffffff mov rbx, qword ptr [rcx - 0x28]
06494E7D: 488b4a08 mov rcx, qword ptr [rdx + 8]
06494E81: 488b4928 mov rcx, qword ptr [rcx + 0x28]
06494E85: 4a394cfb40 cmp qword ptr [rbx + r15*8 + 0x40], rcx
06494E8A: 742d je 0x6494eb9
06494E8C: 4a894cfb40 mov qword ptr [rbx + r15*8 + 0x40], rcx
06494E91: 2403 and al, 3
06494E93: b901000000 mov ecx, 1
06494E98: 4889df mov rdi, rbx
06494E9B: 4c89fe mov rsi, r15
06494E9E: 31d2 xor edx, edx
06494EA0: c4e2f9f7c1 shlx rax, rcx, rax
06494EA5: 48094320 or qword ptr [rbx + 0x20], rax
06494EA9: e8229249fa call 0x92e0d0
06494EAE: 6642c7847b006200000000 mov word ptr [rbx + r15*2 + 0x6200], 0
06494EB9: 48833dff4df50300 cmp qword ptr [rip + 0x3f54dff], 0
06494EC1: 7405 je 0x6494ec8
06494EC3: e838b1b6f9 call 0
06494EC8: 64488b042500000000 mov rax, qword ptr fs:[0]
06494ED1: 488b8d68fdffff mov rcx, qword ptr [rbp - 0x298]
06494ED8: 4180bdd500000000 cmp byte ptr [r13 + 0xd5], 0
06494EE0: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
06494EE7: 0fb7413c movzx eax, word ptr [rcx + 0x3c]
06494EEB: 488b4d10 mov rcx, qword ptr [rbp + 0x10]
06494EEF: 7507 jne 0x6494ef8
06494EF1: 488b0df04f2d08 mov rcx, qword ptr [rip + 0x82d4ff0]
06494EF8: 4885c9 test rcx, rcx
06494EFB: 7406 je 0x6494f03
06494EFD: 488b4928 mov rcx, qword ptr [rcx + 0x28]
06494F01: eb02 jmp 0x6494f05
06494F03: 31c9 xor ecx, ecx
06494F05: 4885c0 test rax, rax
06494F08: 743b je 0x6494f45
06494F0A: 4189c7 mov r15d, eax
06494F0D: 41c1ef02 shr r15d, 2
06494F11: 4a394cfb40 cmp qword ptr [rbx + r15*8 + 0x40], rcx
06494F16: 742d je 0x6494f45
06494F18: 4a894cfb40 mov qword ptr [rbx + r15*8 + 0x40], rcx
06494F1D: 2403 and al, 3
06494F1F: b901000000 mov ecx, 1
06494F24: 4889df mov rdi, rbx
06494F27: 4c89fe mov rsi, r15
06494F2A: 31d2 xor edx, edx
06494F2C: c4e2f9f7c1 shlx rax, rcx, rax
06494F31: 48094320 or qword ptr [rbx + 0x20], rax
06494F35: e8969149fa call 0x92e0d0
06494F3A: 6642c7847b006200000000 mov word ptr [rbx + r15*2 + 0x6200], 0
06494F45: 488b8568fdffff mov rax, qword ptr [rbp - 0x298]
06494F4C: 0fb74040 movzx eax, word ptr [rax + 0x40]
06494F50: 6685c0 test ax, ax
06494F53: 0f848e000000 je 0x6494fe7
06494F59: 48833d5f4df50300 cmp qword ptr [rip + 0x3f54d5f], 0
06494F61: 488b9d68fdffff mov rbx, qword ptr [rbp - 0x298]
06494F68: 7409 je 0x6494f73
06494F6A: e891b0b6f9 call 0
06494F6F: 0fb74340 movzx eax, word ptr [rbx + 0x40]
06494F73: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
06494F7C: 488b9550fdffff mov rdx, qword ptr [rbp - 0x2b0]
06494F83: 488b99d8ffffff mov rbx, qword ptr [rcx - 0x28]
06494F8A: 4889d1 mov rcx, rdx
06494F8D: 4885d2 test rdx, rdx
06494F90: 7507 jne 0x6494f99
06494F92: 488b0d37ad0a08 mov rcx, qword ptr [rip + 0x80aad37]
06494F99: 4885c9 test rcx, rcx
06494F9C: 7406 je 0x6494fa4
06494F9E: 488b4928 mov rcx, qword ptr [rcx + 0x28]
06494FA2: eb02 jmp 0x6494fa6
06494FA4: 31c9 xor ecx, ecx
06494FA6: 6685c0 test ax, ax
06494FA9: 743c je 0x6494fe7
06494FAB: 440fb7f8 movzx r15d, ax
06494FAF: 41c1ef02 shr r15d, 2
06494FB3: 4a394cfb40 cmp qword ptr [rbx + r15*8 + 0x40], rcx
06494FB8: 742d je 0x6494fe7
06494FBA: 4a894cfb40 mov qword ptr [rbx + r15*8 + 0x40], rcx
06494FBF: 2403 and al, 3
06494FC1: b901000000 mov ecx, 1
06494FC6: 4889df mov rdi, rbx
06494FC9: 4c89fe mov rsi, r15
06494FCC: 31d2 xor edx, edx
06494FCE: c4e2f9f7c1 shlx rax, rcx, rax
06494FD3: 48094320 or qword ptr [rbx + 0x20], rax
06494FD7: e8f49049fa call 0x92e0d0
06494FDC: 6642c7847b006200000000 mov word ptr [rbx + r15*2 + 0x6200], 0
06494FE7: 4c8bbd68fdffff mov r15, qword ptr [rbp - 0x298]
06494FEE: 48833dca4cf50300 cmp qword ptr [rip + 0x3f54cca], 0
06494FF6: 498b1f mov rbx, qword ptr [r15]
06494FF9: 7405 je 0x6495000
06494FFB: e800b0b6f9 call 0
06495000: 64488b042500000000 mov rax, qword ptr fs:[0]
06495009: 48b9398ee3388ee3388e movabs rcx, 0x8e38e38e38e38e39
06495013: 488b90d8ffffff mov rdx, qword ptr [rax - 0x28]
0649501A: 498b8790000000 mov rax, qword ptr [r15 + 0x90]
06495021: 492b8788000000 sub rax, qword ptr [r15 + 0x88]
06495028: 480fafc1 imul rax, rcx
0649502C: 488b8d30fdffff mov rcx, qword ptr [rbp - 0x2d0]
06495033: 85c0 test eax, eax
06495035: 7e49 jle 0x6495080
06495037: 4c8b8500fdffff mov r8, qword ptr [rbp - 0x300]
0649503E: 4c8b9538fdffff mov r10, qword ptr [rbp - 0x2c8]
06495045: 408a7113 mov sil, byte ptr [rcx + 0x13]
06495049: 498b7f70 mov rdi, qword ptr [r15 + 0x70]
0649504D: 4589f3 mov r11d, r14d
06495050: 25ffffff7f and eax, 0x7fffffff
06495055: 4589c1 mov r9d, r8d
06495058: 41c1e204 shl r10d, 4
0649505C: 41c1e104 shl r9d, 4
06495060: 488b0f mov rcx, qword ptr [rdi]
06495063: 4a8b0c11 mov rcx, qword ptr [rcx + r10]
06495067: 4a8b0c09 mov rcx, qword ptr [rcx + r9]
0649506B: 4a8b0cd9 mov rcx, qword ptr [rcx + r11*8]
0649506F: 403a711f cmp sil, byte ptr [rcx + 0x1f]
06495073: 7414 je 0x6495089
06495075: 4883c710 add rdi, 0x10
06495079: 48ffc8 dec rax
0649507C: 75e2 jne 0x6495060
0649507E: eb07 jmp 0x6495087
06495080: 4c8b8500fdffff mov r8, qword ptr [rbp - 0x300]
06495087: 31c9 xor ecx, ecx
06495089: 488bbb680c0000 mov rdi, qword ptr [rbx + 0xc68]
06495090: 488bb3700c0000 mov rsi, qword ptr [rbx + 0xc70]
06495097: 4589f1 mov r9d, r14d
0649509A: e851574efb call 0x197a7f0
0649509F: 64488b042500000000 mov rax, qword ptr fs:[0]
064950A8: 48833d104cf50300 cmp qword ptr [rip + 0x3f54c10], 0
064950B0: 448bb8c4f5ffff mov r15d, dword ptr [rax - 0xa3c]
064950B7: c780c4f5ffff01000000 mov dword ptr [rax - 0xa3c], 1
064950C1: 7405 je 0x64950c8
064950C3: e838afb6f9 call 0
064950C8: 64488b042500000000 mov rax, qword ptr fs:[0]
064950D1: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
064950D8: 4883bbd021010000 cmp qword ptr [rbx + 0x121d0], 0
064950E0: 7412 je 0x64950f4
064950E2: 48c783d021010000000000 mov qword ptr [rbx + 0x121d0], 0
064950ED: 808bb223010080 or byte ptr [rbx + 0x123b2], 0x80
064950F4: 83bbc023010000 cmp dword ptr [rbx + 0x123c0], 0
064950FB: 0f848b000000 je 0x649518c
06495101: c5f857c0 vxorps xmm0, xmm0, xmm0
06495105: c5fc118390230100 vmovups ymmword ptr [rbx + 0x12390], ymm0
0649510D: c5fc118370230100 vmovups ymmword ptr [rbx + 0x12370], ymm0
06495115: c5fc118350230100 vmovups ymmword ptr [rbx + 0x12350], ymm0
0649511D: c5fc118330230100 vmovups ymmword ptr [rbx + 0x12330], ymm0
06495125: c5fc118310230100 vmovups ymmword ptr [rbx + 0x12310], ymm0
0649512D: c5fc1183f0220100 vmovups ymmword ptr [rbx + 0x122f0], ymm0
06495135: c5fc1183d0220100 vmovups ymmword ptr [rbx + 0x122d0], ymm0
0649513D: c5fc1183b0220100 vmovups ymmword ptr [rbx + 0x122b0], ymm0
06495145: c5fc1183c8230100 vmovups ymmword ptr [rbx + 0x123c8], ymm0
0649514D: c5fc1183e8230100 vmovups ymmword ptr [rbx + 0x123e8], ymm0
06495155: c5fc118308240100 vmovups ymmword ptr [rbx + 0x12408], ymm0
0649515D: c5fc118328240100 vmovups ymmword ptr [rbx + 0x12428], ymm0
06495165: c5fc118348240100 vmovups ymmword ptr [rbx + 0x12448], ymm0
0649516D: c5fc118368240100 vmovups ymmword ptr [rbx + 0x12468], ymm0
06495175: c5fc118388240100 vmovups ymmword ptr [rbx + 0x12488], ymm0
0649517D: c5fc1183a8240100 vmovups ymmword ptr [rbx + 0x124a8], ymm0
06495185: 808bb323010020 or byte ptr [rbx + 0x123b3], 0x20
0649518C: 4889df mov rdi, rbx
0649518F: be03000000 mov esi, 3
06495194: 31d2 xor edx, edx
06495196: c783c023010000000000 mov dword ptr [rbx + 0x123c0], 0
064951A0: e88b96bdf9 call 0x6e830
064951A5: 4c8bb318210100 mov r14, qword ptr [rbx + 0x12118]
064951AC: 418b06 mov eax, dword ptr [r14]
064951AF: a90000000c test eax, 0xc000000
064951B4: 753c jne 0x64951f2
064951B6: 8b056cee7004 mov eax, dword ptr [rip + 0x470ee6c]
064951BC: 418b0e mov ecx, dword ptr [r14]
064951BF: 0fb6cd movzx ecx, ch
064951C2: d1e8 shr eax, 1
064951C4: 39c1 cmp ecx, eax
064951C6: 0f872d020000 ja 0x64953f9
064951CC: 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
064951D2: 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
064951D8: 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
064951DE: ba00000000 mov edx, 0
064951E3: 0f42d0 cmovb edx, eax
064951E6: d1e8 shr eax, 1
064951E8: 01d1 add ecx, edx
064951EA: 39c1 cmp ecx, eax
064951EC: 0f8707020000 ja 0x64953f9
064951F2: 48833dc64af50300 cmp qword ptr [rip + 0x3f54ac6], 0
064951FA: 64488b042500000000 mov rax, qword ptr fs:[0]
06495203: 4489b8c4f5ffff mov dword ptr [rax - 0xa3c], r15d
0649520A: 7405 je 0x6495211
0649520C: e8efadb6f9 call 0
06495211: 64488b042500000000 mov rax, qword ptr fs:[0]
0649521A: 4c8bbd30fdffff mov r15, qword ptr [rbp - 0x2d0]
06495221: 4c8bb510fdffff mov r14, qword ptr [rbp - 0x2f0]
06495228: 8b9d5cfdffff mov ebx, dword ptr [rbp - 0x2a4]
0649522E: c5f057c9 vxorps xmm1, xmm1, xmm1
06495232: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
06495239: 488b88d8250100 mov rcx, qword ptr [rax + 0x125d8]
06495240: 4885c9 test rcx, rcx
06495243: 7478 je 0x64952bd
06495245: 0fb6490a movzx ecx, byte ptr [rcx + 0xa]
06495249: f6c10f test cl, 0xf
0649524C: 746f je 0x64952bd
0649524E: f6c101 test cl, 1
06495251: 0f854f010000 jne 0x64953a6
06495257: f6c102 test cl, 2
0649525A: 0f8508010000 jne 0x6495368
06495260: f6c108 test cl, 8
06495263: 7435 je 0x649529a
06495265: 8bb0e8250100 mov esi, dword ptr [rax + 0x125e8]
0649526B: 39b018220100 cmp dword ptr [rax + 0x12218], esi
06495271: 7427 je 0x649529a
06495273: 89b018220100 mov dword ptr [rax + 0x12218], esi
06495279: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
06495280: 39b088220100 cmp dword ptr [rax + 0x12288], esi
06495286: 0f841a020000 je 0x64954a6
0649528C: 4881ca00000002 or rdx, 0x2000000
06495293: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
0649529A: f6c104 test cl, 4
0649529D: 741e je 0x64952bd
0649529F: 0fb788e4250100 movzx ecx, word ptr [rax + 0x125e4]
064952A6: 66398828220100 cmp word ptr [rax + 0x12228], cx
064952AD: 740e je 0x64952bd
064952AF: 66898828220100 mov word ptr [rax + 0x12228], cx
064952B6: 8088b223010020 or byte ptr [rax + 0x123b2], 0x20
064952BD: 48c780d825010000000000 mov qword ptr [rax + 0x125d8], 0
064952C8: 4883b8e021010000 cmp qword ptr [rax + 0x121e0], 0
064952D0: 7442 je 0x6495314
064952D2: 48c780e021010000000000 mov qword ptr [rax + 0x121e0], 0
064952DD: 48beffff467ff3ffffff movabs rsi, 0xfffffff37f46ffff
064952E7: 48bf0000b98004000000 movabs rdi, 0x480b90000
064952F1: 488b88b0230100 mov rcx, qword ptr [rax + 0x123b0]
064952F8: 4889ca mov rdx, rcx
064952FB: 4809f9 or rcx, rdi
064952FE: 4821f2 and rdx, rsi
06495301: 4883b85022010000 cmp qword ptr [rax + 0x12250], 0
06495309: 480f44ca cmove rcx, rdx
0649530D: 488988b0230100 mov qword ptr [rax + 0x123b0], rcx
06495314: 48833da449f50300 cmp qword ptr [rip + 0x3f549a4], 0
0649531C: 7419 je 0x6495337
0649531E: e8ddacb6f9 call 0
06495323: 64488b042500000000 mov rax, qword ptr fs:[0]
0649532C: c5f057c9 vxorps xmm1, xmm1, xmm1
06495330: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
06495337: 80b82c22010001 cmp byte ptr [rax + 0x1222c], 1
0649533E: 7507 jne 0x6495347
06495340: c6802c22010000 mov byte ptr [rax + 0x1222c], 0
06495347: 488bb540fdffff mov rsi, qword ptr [rbp - 0x2c0]
0649534E: 8b8600070000 mov eax, dword ptr [rsi + 0x700]
06495354: 49ffc4 inc r12
06495357: 4863c8 movsxd rcx, eax
0649535A: 4939cc cmp r12, rcx
0649535D: 0f8c79ecffff jl 0x6493fdc
06495363: e956010000 jmp 0x64954be
06495368: 0fb7b0e2250100 movzx esi, word ptr [rax + 0x125e2]
0649536F: 6639b01e220100 cmp word ptr [rax + 0x1221e], si
06495376: 0f84e4feffff je 0x6495260
0649537C: 6689b01e220100 mov word ptr [rax + 0x1221e], si
06495383: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
0649538A: 6639b08e220100 cmp word ptr [rax + 0x1228e], si
06495391: 7455 je 0x64953e8
06495393: 4881ca00001000 or rdx, 0x100000
0649539A: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
064953A1: e9bafeffff jmp 0x6495260
064953A6: 408ab0e0250100 mov sil, byte ptr [rax + 0x125e0]
064953AD: 4038b01c220100 cmp byte ptr [rax + 0x1221c], sil
064953B4: 0f849dfeffff je 0x6495257
064953BA: 4088b01c220100 mov byte ptr [rax + 0x1221c], sil
064953C1: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
064953C8: 4038b08c220100 cmp byte ptr [rax + 0x1228c], sil
064953CF: 0f84dd000000 je 0x64954b2
064953D5: 4881ca00000800 or rdx, 0x80000
064953DC: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
064953E3: e96ffeffff jmp 0x6495257
064953E8: 4881e2ffffefff and rdx, 0xffffffffffefffff
064953EF: eba9 jmp 0x649539a
064953F1: 4c89f7 mov rdi, r14
064953F4: e87704e8fa call 0x1315870
064953F9: 418b06 mov eax, dword ptr [r14]
064953FC: b90000000e mov ecx, 0xe000000
06495401: 21c8 and eax, ecx
06495403: 3d00000002 cmp eax, 0x2000000
06495408: 75e7 jne 0x64953f1
0649540A: 4889df mov rdi, rbx
0649540D: be01000000 mov esi, 1
06495412: e8691dd6fa call 0x11f7180
06495417: e9d6fdffff jmp 0x64951f2
0649541C: e8dfabb6f9 call 0
06495421: 64488b042500000000 mov rax, qword ptr fs:[0]
0649542A: f68010ffffff06 test byte ptr [rax - 0xf0], 6
06495431: 0f8541f5ffff jne 0x6494978
06495437: e8c4abb6f9 call 0
0649543C: 64488b042500000000 mov rax, qword ptr fs:[0]
06495445: 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
0649544B: e91ff5ffff jmp 0x649496f
06495450: c5f8108850050000 vmovups xmm1, xmmword ptr [rax + 0x550]
06495458: c4e279182523637e03 vbroadcastss xmm4, dword ptr [rip + 0x37e6323]
06495461: c5ea5cd0 vsubss xmm2, xmm2, xmm0
06495465: c5f0c6d9e9 vshufps xmm3, xmm1, xmm1, 0xe9
0649546A: c5f0c6c9ec vshufps xmm1, xmm1, xmm1, 0xec
0649546F: c5e05cc9 vsubps xmm1, xmm3, xmm1
06495473: c5f059cc vmulps xmm1, xmm1, xmm4
06495477: e96af5ffff jmp 0x64949e6
0649547C: c4c11a2a85a8000000 vcvtsi2ss xmm0, xmm12, dword ptr [r13 + 0xa8]
06495485: 0fb7403a movzx eax, word ptr [rax + 0x3a]
06495489: c5fa5805f3627e03 vaddss xmm0, xmm0, dword ptr [rip + 0x37e62f3]
06495491: c59a2ac8 vcvtsi2ss xmm1, xmm12, eax
06495495: c5fa5ec1 vdivss xmm0, xmm0, xmm1
06495499: c5fa118560ffffff vmovss dword ptr [rbp - 0xa0], xmm0
064954A1: e91af6ffff jmp 0x6494ac0
064954A6: 4881e2fffffffd and rdx, 0xfffffffffdffffff
064954AD: e9e1fdffff jmp 0x6495293
064954B2: 4881e2fffff7ff and rdx, 0xfffffffffff7ffff
064954B9: e91effffff jmp 0x64953dc
064954BE: 498b4708 mov rax, qword ptr [r15 + 8]
064954C2: 488b3ddf4af503 mov rdi, qword ptr [rip + 0x3f54adf]
064954C9: 488b0f mov rcx, qword ptr [rdi]
064954CC: 483b4dd0 cmp rcx, qword ptr [rbp - 0x30]
064954D0: 755b jne 0x649552d
064954D2: 4881c428030000 add rsp, 0x328
064954D9: 5b pop rbx
064954DA: 415c pop r12
064954DC: 415d pop r13
064954DE: 415e pop r14
064954E0: 415f pop r15
064954E2: 5d pop rbp
064954E3: c3 ret
064954E4: 488d3d65d6f304 lea rdi, [rip + 0x4f3d665]
064954EB: 4c89cb mov rbx, r9
064954EE: e83d10ad02 call 0x8f66530
064954F3: 488bb540fdffff mov rsi, qword ptr [rbp - 0x2c0]
064954FA: 4989d9 mov r9, rbx
064954FD: 85c0 test eax, eax
064954FF: 0f8450e9ffff je 0x6493e55
06495505: e81664e2ff call 0x62bb920
0649550A: 488d3d3fd6f304 lea rdi, [rip + 0x4f3d63f]
06495511: c5fa11052fd6f304 vmovss dword ptr [rip + 0x4f3d62f], xmm0
06495519: e82210ad02 call 0x8f66540
0649551E: 488bb540fdffff mov rsi, qword ptr [rbp - 0x2c0]
06495525: 4989d9 mov r9, rbx
06495528: e928e9ffff jmp 0x6493e55
0649552D: e8ce34ad02 call 0x8f68a00
06495532: 0f0b ud2
06495534: c5f857c0 vxorps xmm0, xmm0, xmm0
06495538: c5f8c20600 vcmpeqps xmm0, xmm0, xmmword ptr [rsi]
0649553D: c5f850c0 vmovmskps eax, xmm0
06495541: f6d0 not al
06495543: a803 test al, 3
06495545: 0f8596e8ffff jne 0x6493de1
0649554B: c4e2791805884d7e03 vbroadcastss xmm0, dword ptr [rip + 0x37e4d88]
06495554: c5f8c24e1000 vcmpeqps xmm1, xmm0, xmmword ptr [rsi + 0x10]
0649555A: c5f850c1 vmovmskps eax, xmm1
0649555E: f6d0 not al
06495560: a803 test al, 3
06495562: 0f8579e8ffff jne 0x6493de1
06495568: c5f8c24e3000 vcmpeqps xmm1, xmm0, xmmword ptr [rsi + 0x30]
0649556E: c5f850c1 vmovmskps eax, xmm1
06495572: f6d0 not al
06495574: a803 test al, 3
06495576: 0f8565e8ffff jne 0x6493de1
0649557C: c5f057c9 vxorps xmm1, xmm1, xmm1
06495580: c5f0c24e4000 vcmpeqps xmm1, xmm1, xmmword ptr [rsi + 0x40]
06495586: c5f850c1 vmovmskps eax, xmm1
0649558A: f6d0 not al
0649558C: a803 test al, 3
0649558E: 0f854de8ffff jne 0x6493de1
06495594: c5fa104e20 vmovss xmm1, dword ptr [rsi + 0x20]
06495599: c5e857d2 vxorps xmm2, xmm2, xmm2
0649559D: c5f82eca vucomiss xmm1, xmm2
064955A1: 0f853ae8ffff jne 0x6493de1
064955A7: 0f8a34e8ffff jp 0x6493de1
064955AD: 807e5000 cmp byte ptr [rsi + 0x50], 0
064955B1: 0f852ae8ffff jne 0x6493de1
064955B7: 83be8c00000001 cmp dword ptr [rsi + 0x8c], 1
064955BE: 0f871de8ffff ja 0x6493de1
064955C4: c5fa104e64 vmovss xmm1, dword ptr [rsi + 0x64]
064955C9: c5f82e0d0b4d7e03 vucomiss xmm1, dword ptr [rip + 0x37e4d0b]
064955D1: 0f850ae8ffff jne 0x6493de1
064955D7: 0f8a04e8ffff jp 0x6493de1
064955DD: c5f8c2467004 vcmpneqps xmm0, xmm0, xmmword ptr [rsi + 0x70]
064955E3: c4e2790ec0 vtestps xmm0, xmm0
064955E8: 0f85f3e7ffff jne 0x6493de1
064955EE: 488b8690000000 mov rax, qword ptr [rsi + 0x90]
064955F5: 4885c0 test rax, rax
064955F8: 0f84e3e7ffff je 0x6493de1
064955FE: 80783e03 cmp byte ptr [rax + 0x3e], 3
06495602: 0f94c1 sete cl
06495605: 6683783c01 cmp word ptr [rax + 0x3c], 1
0649560A: 0f94c2 sete dl
0649560D: 08ca or dl, cl
0649560F: 80fa01 cmp dl, 1
06495612: 0f85c9e7ffff jne 0x6493de1
06495618: 83bea8000000ff cmp dword ptr [rsi + 0xa8], -1
0649561F: 0f85bce7ffff jne 0x6493de1
06495625: c5fa1086ac000000 vmovss xmm0, dword ptr [rsi + 0xac]
0649562D: c5f82e054f617e03 vucomiss xmm0, dword ptr [rip + 0x37e614f]
06495635: 0f85a6e7ffff jne 0x6493de1
0649563B: 0f8aa0e7ffff jp 0x6493de1
06495641: c5fa1086b0000000 vmovss xmm0, dword ptr [rsi + 0xb0]
06495649: c5f82e058b4c7e03 vucomiss xmm0, dword ptr [rip + 0x37e4c8b]
06495651: 0f858ae7ffff jne 0x6493de1
06495657: 0f8a84e7ffff jp 0x6493de1
0649565D: e967feffff jmp 0x64954c9
