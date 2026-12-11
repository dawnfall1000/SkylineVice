062C5200: 55 push rbp
062C5201: 4889e5 mov rbp, rsp
062C5204: 4157 push r15
062C5206: 4156 push r14
062C5208: 4155 push r13
062C520A: 4154 push r12
062C520C: 53 push rbx
062C520D: 50 push rax
062C520E: 48833daa4a120400 cmp qword ptr [rip + 0x4124aaa], 0
062C5216: 4889fb mov rbx, rdi
062C5219: 7405 je 0x62c5220
062C521B: e8e0add3f9 call 0
062C5220: 64488b042500000000 mov rax, qword ptr fs:[0]
062C5229: 488b4b28 mov rcx, qword ptr [rbx + 0x28]
062C522D: 4c8bb0d8ffffff mov r14, qword ptr [rax - 0x28]
062C5234: 488b4308 mov rax, qword ptr [rbx + 8]
062C5238: 488b4908 mov rcx, qword ptr [rcx + 8]
062C523C: 488b4008 mov rax, qword ptr [rax + 8]
062C5240: 4c8b6128 mov r12, qword ptr [rcx + 0x28]
062C5244: 0fb70d056a4f08 movzx ecx, word ptr [rip + 0x84f6a05]
062C524B: 4c8b6828 mov r13, qword ptr [rax + 0x28]
062C524F: 498b5508 mov rdx, qword ptr [r13 + 8]
062C5253: 0fb77210 movzx esi, word ptr [rdx + 0x10]
062C5257: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062C525B: 81e6801f0000 and esi, 0x1f80
062C5261: ffc8 dec eax
062C5263: 6681fe8009 cmp si, 0x980
062C5268: 7517 jne 0x62c5281
062C526A: 6639c8 cmp ax, cx
062C526D: 7339 jae 0x62c52a8
062C526F: 410fb74d16 movzx ecx, word ptr [r13 + 0x16]
062C5274: 418b4512 mov eax, dword ptr [r13 + 0x12]
062C5278: 48c1e120 shl rcx, 0x20
062C527C: 4809c1 or rcx, rax
062C527F: eb0f jmp 0x62c5290
062C5281: 6639c8 cmp ax, cx
062C5284: 7322 jae 0x62c52a8
062C5286: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062C5290: 4c89f7 mov rdi, r14
062C5293: 41b883000000 mov r8d, 0x83
062C5299: 31f6 xor esi, esi
062C529B: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
062C52A3: e8e8a5f7f9 call 0x23f890
062C52A8: 0fb705abde1005 movzx eax, word ptr [rip + 0x510deab]
062C52AF: 4885c0 test rax, rax
062C52B2: 743b je 0x62c52ef
062C52B4: 4189c7 mov r15d, eax
062C52B7: 41c1ef02 shr r15d, 2
062C52BB: 4f396cfe40 cmp qword ptr [r14 + r15*8 + 0x40], r13
062C52C0: 742d je 0x62c52ef
062C52C2: 2403 and al, 3
062C52C4: b901000000 mov ecx, 1
062C52C9: 4f896cfe40 mov qword ptr [r14 + r15*8 + 0x40], r13
062C52CE: 4c89f7 mov rdi, r14
062C52D1: 4c89fe mov rsi, r15
062C52D4: 31d2 xor edx, edx
062C52D6: c4e2f9f7c1 shlx rax, rcx, rax
062C52DB: 49094620 or qword ptr [r14 + 0x20], rax
062C52DF: e8ec8d66fa call 0x92e0d0
062C52E4: 6643c7847e006200000000 mov word ptr [r14 + r15*2 + 0x6200], 0
062C52EF: 498b542408 mov rdx, qword ptr [r12 + 8]
062C52F4: 0fb70d55694f08 movzx ecx, word ptr [rip + 0x84f6955]
062C52FB: 0fb77210 movzx esi, word ptr [rdx + 0x10]
062C52FF: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062C5303: 81e6801f0000 and esi, 0x1f80
062C5309: ffc8 dec eax
062C530B: 6681fe8009 cmp si, 0x980
062C5310: 7519 jne 0x62c532b
062C5312: 6639c8 cmp ax, cx
062C5315: 733b jae 0x62c5352
062C5317: 410fb74c2416 movzx ecx, word ptr [r12 + 0x16]
062C531D: 418b442412 mov eax, dword ptr [r12 + 0x12]
062C5322: 48c1e120 shl rcx, 0x20
062C5326: 4809c1 or rcx, rax
062C5329: eb0f jmp 0x62c533a
062C532B: 6639c8 cmp ax, cx
062C532E: 7322 jae 0x62c5352
062C5330: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062C533A: 4c89f7 mov rdi, r14
062C533D: 41b883000000 mov r8d, 0x83
062C5343: 31f6 xor esi, esi
062C5345: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
062C534D: e83ea5f7f9 call 0x23f890
062C5352: 0fb70503de1005 movzx eax, word ptr [rip + 0x510de03]
062C5359: 4885c0 test rax, rax
062C535C: 743b je 0x62c5399
062C535E: 4189c7 mov r15d, eax
062C5361: 41c1ef02 shr r15d, 2
062C5365: 4f3964fe40 cmp qword ptr [r14 + r15*8 + 0x40], r12
062C536A: 742d je 0x62c5399
062C536C: 2403 and al, 3
062C536E: b901000000 mov ecx, 1
062C5373: 4f8964fe40 mov qword ptr [r14 + r15*8 + 0x40], r12
062C5378: 4c89f7 mov rdi, r14
062C537B: 4c89fe mov rsi, r15
062C537E: 31d2 xor edx, edx
062C5380: c4e2f9f7c1 shlx rax, rcx, rax
062C5385: 49094620 or qword ptr [r14 + 0x20], rax
062C5389: e8428d66fa call 0x92e0d0
062C538E: 6643c7847e006200000000 mov word ptr [r14 + r15*2 + 0x6200], 0
062C5399: 807b6001 cmp byte ptr [rbx + 0x60], 1
062C539D: 0f85d8050000 jne 0x62c597b
062C53A3: 48833d1549120400 cmp qword ptr [rip + 0x4124915], 0
062C53AB: 7405 je 0x62c53b2
062C53AD: e84eacd3f9 call 0
062C53B2: 4c8b05a7dd1005 mov r8, qword ptr [rip + 0x510dda7]
062C53B9: 488b0db0dd1005 mov rcx, qword ptr [rip + 0x510ddb0]
062C53C0: 488d15294b4a08 lea rdx, [rip + 0x84a4b29]
062C53C7: 64488b042500000000 mov rax, qword ptr fs:[0]
062C53D0: 0fb73579684f08 movzx esi, word ptr [rip + 0x84f6879]
062C53D7: 4983c008 add r8, 8
062C53DB: 4883c108 add rcx, 8
062C53DF: 807b3d00 cmp byte ptr [rbx + 0x3d], 0
062C53E3: 4c8bb0d8ffffff mov r14, qword ptr [rax - 0x28]
062C53EA: 4c0f45c2 cmovne r8, rdx
062C53EE: 480f45ca cmovne rcx, rdx
062C53F2: 4d8b38 mov r15, qword ptr [r8]
062C53F5: 4c8b21 mov r12, qword ptr [rcx]
062C53F8: 498b4728 mov rax, qword ptr [r15 + 0x28]
062C53FC: 488b5008 mov rdx, qword ptr [rax + 8]
062C5400: 0fb77a10 movzx edi, word ptr [rdx + 0x10]
062C5404: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062C5408: 81e7801f0000 and edi, 0x1f80
062C540E: ffc9 dec ecx
062C5410: 6681ff8009 cmp di, 0x980
062C5415: 7515 jne 0x62c542c
062C5417: 6639f1 cmp cx, si
062C541A: 733b jae 0x62c5457
062C541C: 0fb74816 movzx ecx, word ptr [rax + 0x16]
062C5420: 8b7012 mov esi, dword ptr [rax + 0x12]
062C5423: 48c1e120 shl rcx, 0x20
062C5427: 4809f1 or rcx, rsi
062C542A: eb0f jmp 0x62c543b
062C542C: 6639f1 cmp cx, si
062C542F: 7326 jae 0x62c5457
062C5431: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062C543B: 4c89f7 mov rdi, r14
062C543E: 41b883000000 mov r8d, 0x83
062C5444: 31f6 xor esi, esi
062C5446: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
062C544E: e83da4f7f9 call 0x23f890
062C5453: 498b4728 mov rax, qword ptr [r15 + 0x28]
062C5457: 0fb70deadc1005 movzx ecx, word ptr [rip + 0x510dcea]
062C545E: 4885c9 test rcx, rcx
062C5461: 743c je 0x62c549f
062C5463: 4189cf mov r15d, ecx
062C5466: 41c1ef02 shr r15d, 2
062C546A: 4b3944fe40 cmp qword ptr [r14 + r15*8 + 0x40], rax
062C546F: 742e je 0x62c549f
062C5471: 4b8944fe40 mov qword ptr [r14 + r15*8 + 0x40], rax
062C5476: 80e103 and cl, 3
062C5479: b801000000 mov eax, 1
062C547E: 4c89f7 mov rdi, r14
062C5481: 4c89fe mov rsi, r15
062C5484: 31d2 xor edx, edx
062C5486: c4e2f1f7c0 shlx rax, rax, rcx
062C548B: 49094620 or qword ptr [r14 + 0x20], rax
062C548F: e83c8c66fa call 0x92e0d0
062C5494: 6643c7847e006200000000 mov word ptr [r14 + r15*2 + 0x6200], 0
062C549F: 498b442428 mov rax, qword ptr [r12 + 0x28]
062C54A4: 0fb735a5674f08 movzx esi, word ptr [rip + 0x84f67a5]
062C54AB: 488b5008 mov rdx, qword ptr [rax + 8]
062C54AF: 0fb77a10 movzx edi, word ptr [rdx + 0x10]
062C54B3: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062C54B7: 81e7801f0000 and edi, 0x1f80
062C54BD: ffc9 dec ecx
062C54BF: 6681ff8009 cmp di, 0x980
062C54C4: 7515 jne 0x62c54db
062C54C6: 6639f1 cmp cx, si
062C54C9: 733c jae 0x62c5507
062C54CB: 0fb74816 movzx ecx, word ptr [rax + 0x16]
062C54CF: 8b7012 mov esi, dword ptr [rax + 0x12]
062C54D2: 48c1e120 shl rcx, 0x20
062C54D6: 4809f1 or rcx, rsi
062C54D9: eb0f jmp 0x62c54ea
062C54DB: 6639f1 cmp cx, si
062C54DE: 7327 jae 0x62c5507
062C54E0: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062C54EA: 4c89f7 mov rdi, r14
062C54ED: 41b883000000 mov r8d, 0x83
062C54F3: 31f6 xor esi, esi
062C54F5: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
062C54FD: e88ea3f7f9 call 0x23f890
062C5502: 498b442428 mov rax, qword ptr [r12 + 0x28]
062C5507: 0fb70d44dc1005 movzx ecx, word ptr [rip + 0x510dc44]
062C550E: 4885c9 test rcx, rcx
062C5511: 743c je 0x62c554f
062C5513: 4189cf mov r15d, ecx
062C5516: 41c1ef02 shr r15d, 2
062C551A: 4b3944fe40 cmp qword ptr [r14 + r15*8 + 0x40], rax
062C551F: 742e je 0x62c554f
062C5521: 4b8944fe40 mov qword ptr [r14 + r15*8 + 0x40], rax
062C5526: 80e103 and cl, 3
062C5529: b801000000 mov eax, 1
062C552E: 4c89f7 mov rdi, r14
062C5531: 4c89fe mov rsi, r15
062C5534: 31d2 xor edx, edx
062C5536: c4e2f1f7c0 shlx rax, rax, rcx
062C553B: 49094620 or qword ptr [r14 + 0x20], rax
062C553F: e88c8b66fa call 0x92e0d0
062C5544: 6643c7847e006200000000 mov word ptr [r14 + r15*2 + 0x6200], 0
062C554F: 488b4b68 mov rcx, qword ptr [rbx + 0x68]
062C5553: 0fb73df6664f08 movzx edi, word ptr [rip + 0x84f66f6]
062C555A: 488b4128 mov rax, qword ptr [rcx + 0x28]
062C555E: 488b5008 mov rdx, qword ptr [rax + 8]
062C5562: 440fb74210 movzx r8d, word ptr [rdx + 0x10]
062C5567: 0fb77212 movzx esi, word ptr [rdx + 0x12]
062C556B: 4181e0801f0000 and r8d, 0x1f80
062C5572: ffce dec esi
062C5574: 664181f88009 cmp r8w, 0x980
062C557A: 7515 jne 0x62c5591
062C557C: 6639fe cmp si, di
062C557F: 734c jae 0x62c55cd
062C5581: 0fb74816 movzx ecx, word ptr [rax + 0x16]
062C5585: 8b7012 mov esi, dword ptr [rax + 0x12]
062C5588: 48c1e120 shl rcx, 0x20
062C558C: 4809f1 or rcx, rsi
062C558F: eb0f jmp 0x62c55a0
062C5591: 6639fe cmp si, di
062C5594: 7337 jae 0x62c55cd
062C5596: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062C55A0: 4c89f7 mov rdi, r14
062C55A3: 41b883000000 mov r8d, 0x83
062C55A9: 31f6 xor esi, esi
062C55AB: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
062C55B3: 4531e4 xor r12d, r12d
062C55B6: e8d5a2f7f9 call 0x23f890
062C55BB: 488b4b68 mov rcx, qword ptr [rbx + 0x68]
062C55BF: 0fb7057cdb1005 movzx eax, word ptr [rip + 0x510db7c]
062C55C6: 4885c9 test rcx, rcx
062C55C9: 7509 jne 0x62c55d4
062C55CB: eb0b jmp 0x62c55d8
062C55CD: 0fb7056edb1005 movzx eax, word ptr [rip + 0x510db6e]
062C55D4: 4c8b6128 mov r12, qword ptr [rcx + 0x28]
062C55D8: 6685c0 test ax, ax
062C55DB: 743c je 0x62c5619
062C55DD: 440fb7f8 movzx r15d, ax
062C55E1: 41c1ef02 shr r15d, 2
062C55E5: 4f3964fe40 cmp qword ptr [r14 + r15*8 + 0x40], r12
062C55EA: 742d je 0x62c5619
062C55EC: 2403 and al, 3
062C55EE: b901000000 mov ecx, 1
062C55F3: 4f8964fe40 mov qword ptr [r14 + r15*8 + 0x40], r12
062C55F8: 4c89f7 mov rdi, r14
062C55FB: 4c89fe mov rsi, r15
062C55FE: 31d2 xor edx, edx
062C5600: c4e2f9f7c1 shlx rax, rcx, rax
062C5605: 49094620 or qword ptr [r14 + 0x20], rax
062C5609: e8c28a66fa call 0x92e0d0
062C560E: 6643c7847e006200000000 mov word ptr [r14 + r15*2 + 0x6200], 0
062C5619: 488b8b80000000 mov rcx, qword ptr [rbx + 0x80]
062C5620: 0fb73d29664f08 movzx edi, word ptr [rip + 0x84f6629]
062C5627: 488b4128 mov rax, qword ptr [rcx + 0x28]
062C562B: 488b5008 mov rdx, qword ptr [rax + 8]
062C562F: 440fb74210 movzx r8d, word ptr [rdx + 0x10]
062C5634: 0fb77212 movzx esi, word ptr [rdx + 0x12]
062C5638: 4181e0801f0000 and r8d, 0x1f80
062C563F: ffce dec esi
062C5641: 664181f88009 cmp r8w, 0x980
062C5647: 7515 jne 0x62c565e
062C5649: 6639fe cmp si, di
062C564C: 734f jae 0x62c569d
062C564E: 0fb74816 movzx ecx, word ptr [rax + 0x16]
062C5652: 8b7012 mov esi, dword ptr [rax + 0x12]
062C5655: 48c1e120 shl rcx, 0x20
062C5659: 4809f1 or rcx, rsi
062C565C: eb0f jmp 0x62c566d
062C565E: 6639fe cmp si, di
062C5661: 733a jae 0x62c569d
062C5663: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062C566D: 4c89f7 mov rdi, r14
062C5670: 41b883000000 mov r8d, 0x83
062C5676: 31f6 xor esi, esi
062C5678: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
062C5680: 4531e4 xor r12d, r12d
062C5683: e808a2f7f9 call 0x23f890
062C5688: 488b8b80000000 mov rcx, qword ptr [rbx + 0x80]
062C568F: 0fb705b6da1005 movzx eax, word ptr [rip + 0x510dab6]
062C5696: 4885c9 test rcx, rcx
062C5699: 7509 jne 0x62c56a4
062C569B: eb0b jmp 0x62c56a8
062C569D: 0fb705a8da1005 movzx eax, word ptr [rip + 0x510daa8]
062C56A4: 4c8b6128 mov r12, qword ptr [rcx + 0x28]
062C56A8: 6685c0 test ax, ax
062C56AB: 743c je 0x62c56e9
062C56AD: 440fb7f8 movzx r15d, ax
062C56B1: 41c1ef02 shr r15d, 2
062C56B5: 4f3964fe40 cmp qword ptr [r14 + r15*8 + 0x40], r12
062C56BA: 742d je 0x62c56e9
062C56BC: 2403 and al, 3
062C56BE: b901000000 mov ecx, 1
062C56C3: 4f8964fe40 mov qword ptr [r14 + r15*8 + 0x40], r12
062C56C8: 4c89f7 mov rdi, r14
062C56CB: 4c89fe mov rsi, r15
062C56CE: 31d2 xor edx, edx
062C56D0: c4e2f9f7c1 shlx rax, rcx, rax
062C56D5: 49094620 or qword ptr [r14 + 0x20], rax
062C56D9: e8f28966fa call 0x92e0d0
062C56DE: 6643c7847e006200000000 mov word ptr [r14 + r15*2 + 0x6200], 0
062C56E9: 488b8398000000 mov rax, qword ptr [rbx + 0x98]
062C56F0: 488b5008 mov rdx, qword ptr [rax + 8]
062C56F4: 4885d2 test rdx, rdx
062C56F7: 7438 je 0x62c5731
062C56F9: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062C56FD: ffc9 dec ecx
062C56FF: 663b0d4a654f08 cmp cx, word ptr [rip + 0x84f654a]
062C5706: 7329 jae 0x62c5731
062C5708: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062C5712: 4c89f7 mov rdi, r14
062C5715: 41b883000000 mov r8d, 0x83
062C571B: 31f6 xor esi, esi
062C571D: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
062C5725: e866a1f7f9 call 0x23f890
062C572A: 488b8398000000 mov rax, qword ptr [rbx + 0x98]
062C5731: 0fb70d20da1005 movzx ecx, word ptr [rip + 0x510da20]
062C5738: 4885c9 test rcx, rcx
062C573B: 743c je 0x62c5779
062C573D: 4189cf mov r15d, ecx
062C5740: 41c1ef02 shr r15d, 2
062C5744: 4b3944fe40 cmp qword ptr [r14 + r15*8 + 0x40], rax
062C5749: 742e je 0x62c5779
062C574B: 4b8944fe40 mov qword ptr [r14 + r15*8 + 0x40], rax
062C5750: 80e103 and cl, 3
062C5753: b801000000 mov eax, 1
062C5758: 4c89f7 mov rdi, r14
062C575B: 4c89fe mov rsi, r15
062C575E: 31d2 xor edx, edx
062C5760: c4e2f1f7c0 shlx rax, rax, rcx
062C5765: 49094620 or qword ptr [r14 + 0x20], rax
062C5769: e8628966fa call 0x92e0d0
062C576E: 6643c7847e006200000000 mov word ptr [r14 + r15*2 + 0x6200], 0
062C5779: 8b0531544307 mov eax, dword ptr [rip + 0x7435431]
062C577F: 3b05db9b4307 cmp eax, dword ptr [rip + 0x7439bdb]
062C5785: 0f85eb000000 jne 0x62c5876
062C578B: 8b05d39b4307 mov eax, dword ptr [rip + 0x7439bd3]
062C5791: 39051d544307 cmp dword ptr [rip + 0x743541d], eax
062C5797: 0f85d9000000 jne 0x62c5876
062C579D: 488b4378 mov rax, qword ptr [rbx + 0x78]
062C57A1: 488b5008 mov rdx, qword ptr [rax + 8]
062C57A5: 4885d2 test rdx, rdx
062C57A8: 743c je 0x62c57e6
062C57AA: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062C57AE: ffc9 dec ecx
062C57B0: 663b0d99644f08 cmp cx, word ptr [rip + 0x84f6499]
062C57B7: 732d jae 0x62c57e6
062C57B9: 0fb74816 movzx ecx, word ptr [rax + 0x16]
062C57BD: 8b7012 mov esi, dword ptr [rax + 0x12]
062C57C0: 4c89f7 mov rdi, r14
062C57C3: 41b885000000 mov r8d, 0x85
062C57C9: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
062C57D1: 48c1e120 shl rcx, 0x20
062C57D5: 4809f1 or rcx, rsi
062C57D8: be01000000 mov esi, 1
062C57DD: e8aea0f7f9 call 0x23f890
062C57E2: 488b4378 mov rax, qword ptr [rbx + 0x78]
062C57E6: 0fb70d59d91005 movzx ecx, word ptr [rip + 0x510d959]
062C57ED: 4885c9 test rcx, rcx
062C57F0: 7428 je 0x62c581a
062C57F2: 89ca mov edx, ecx
062C57F4: c1ea02 shr edx, 2
062C57F7: 493984d6c0390000 cmp qword ptr [r14 + rdx*8 + 0x39c0], rax
062C57FF: 7419 je 0x62c581a
062C5801: 498984d6c0390000 mov qword ptr [r14 + rdx*8 + 0x39c0], rax
062C5809: 80e103 and cl, 3
062C580C: b810000000 mov eax, 0x10
062C5811: c4e2f1f7c0 shlx rax, rax, rcx
062C5816: 49094620 or qword ptr [r14 + 0x20], rax
062C581A: 488b8b90000000 mov rcx, qword ptr [rbx + 0x90]
062C5821: 488b5108 mov rdx, qword ptr [rcx + 8]
062C5825: 4885d2 test rdx, rdx
062C5828: 0f841a010000 je 0x62c5948
062C582E: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062C5832: ffc8 dec eax
062C5834: 663b0515644f08 cmp ax, word ptr [rip + 0x84f6415]
062C583B: 0f8307010000 jae 0x62c5948
062C5841: 8b4112 mov eax, dword ptr [rcx + 0x12]
062C5844: 0fb74916 movzx ecx, word ptr [rcx + 0x16]
062C5848: 4c89f7 mov rdi, r14
062C584B: be01000000 mov esi, 1
062C5850: 41b885000000 mov r8d, 0x85
062C5856: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
062C585E: 48c1e120 shl rcx, 0x20
062C5862: 4809c1 or rcx, rax
062C5865: e826a0f7f9 call 0x23f890
062C586A: 488b8b90000000 mov rcx, qword ptr [rbx + 0x90]
062C5871: e9d2000000 jmp 0x62c5948
062C5876: 488b050bd91005 mov rax, qword ptr [rip + 0x510d90b]
062C587D: 488b5008 mov rdx, qword ptr [rax + 8]
062C5881: 4885d2 test rdx, rdx
062C5884: 743f je 0x62c58c5
062C5886: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062C588A: ffc9 dec ecx
062C588C: 663b0dbd634f08 cmp cx, word ptr [rip + 0x84f63bd]
062C5893: 7330 jae 0x62c58c5
062C5895: 0fb74816 movzx ecx, word ptr [rax + 0x16]
062C5899: 8b7012 mov esi, dword ptr [rax + 0x12]
062C589C: 4c89f7 mov rdi, r14
062C589F: 41b885000000 mov r8d, 0x85
062C58A5: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
062C58AD: 48c1e120 shl rcx, 0x20
062C58B1: 4809f1 or rcx, rsi
062C58B4: be01000000 mov esi, 1
062C58B9: e8d29ff7f9 call 0x23f890
062C58BE: 488b05c3d81005 mov rax, qword ptr [rip + 0x510d8c3]
062C58C5: 0fb70d7ad81005 movzx ecx, word ptr [rip + 0x510d87a]
062C58CC: 4885c9 test rcx, rcx
062C58CF: 7428 je 0x62c58f9
062C58D1: 89ca mov edx, ecx
062C58D3: c1ea02 shr edx, 2
062C58D6: 493984d6c0390000 cmp qword ptr [r14 + rdx*8 + 0x39c0], rax
062C58DE: 7419 je 0x62c58f9
062C58E0: 498984d6c0390000 mov qword ptr [r14 + rdx*8 + 0x39c0], rax
062C58E8: 80e103 and cl, 3
062C58EB: b810000000 mov eax, 0x10
062C58F0: c4e2f1f7c0 shlx rax, rax, rcx
062C58F5: 49094620 or qword ptr [r14 + 0x20], rax
062C58F9: 488b0d98d81005 mov rcx, qword ptr [rip + 0x510d898]
062C5900: 488b5108 mov rdx, qword ptr [rcx + 8]
062C5904: 4885d2 test rdx, rdx
062C5907: 743f je 0x62c5948
062C5909: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062C590D: ffc8 dec eax
062C590F: 663b053a634f08 cmp ax, word ptr [rip + 0x84f633a]
062C5916: 7330 jae 0x62c5948
062C5918: 8b4112 mov eax, dword ptr [rcx + 0x12]
062C591B: 0fb74916 movzx ecx, word ptr [rcx + 0x16]
062C591F: 4c89f7 mov rdi, r14
062C5922: be01000000 mov esi, 1
062C5927: 41b885000000 mov r8d, 0x85
062C592D: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
062C5935: 48c1e120 shl rcx, 0x20
062C5939: 4809c1 or rcx, rax
062C593C: e84f9ff7f9 call 0x23f890
062C5941: 488b0d50d81005 mov rcx, qword ptr [rip + 0x510d850]
062C5948: 0fb70501d81005 movzx eax, word ptr [rip + 0x510d801]
062C594F: 4885c0 test rax, rax
062C5952: 7427 je 0x62c597b
062C5954: 89c2 mov edx, eax
062C5956: c1ea02 shr edx, 2
062C5959: 49398cd6c0390000 cmp qword ptr [r14 + rdx*8 + 0x39c0], rcx
062C5961: 7418 je 0x62c597b
062C5963: 49898cd6c0390000 mov qword ptr [r14 + rdx*8 + 0x39c0], rcx
062C596B: 2403 and al, 3
062C596D: b910000000 mov ecx, 0x10
062C5972: c4e2f9f7c1 shlx rax, rcx, rax
062C5977: 49094620 or qword ptr [r14 + 0x20], rax
062C597B: 4883c408 add rsp, 8
062C597F: 5b pop rbx
062C5980: 415c pop r12
062C5982: 415d pop r13
062C5984: 415e pop r14
062C5986: 415f pop r15
062C5988: 5d pop rbp
062C5989: c3 ret
