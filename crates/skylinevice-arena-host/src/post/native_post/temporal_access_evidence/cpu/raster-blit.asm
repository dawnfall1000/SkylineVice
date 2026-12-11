062EA5B0: 55 push rbp
062EA5B1: 4889e5 mov rbp, rsp
062EA5B4: 4157 push r15
062EA5B6: 4156 push r14
062EA5B8: 4155 push r13
062EA5BA: 4154 push r12
062EA5BC: 53 push rbx
062EA5BD: 4883ec28 sub rsp, 0x28
062EA5C1: 488b05e0f90f04 mov rax, qword ptr [rip + 0x40ff9e0]
062EA5C8: 48833df0f60f0400 cmp qword ptr [rip + 0x40ff6f0], 0
062EA5D0: 4189ce mov r14d, ecx
062EA5D3: 4989d4 mov r12, rdx
062EA5D6: 4989f5 mov r13, rsi
062EA5D9: 4989ff mov r15, rdi
062EA5DC: 488b00 mov rax, qword ptr [rax]
062EA5DF: 488945d0 mov qword ptr [rbp - 0x30], rax
062EA5E3: 488975c8 mov qword ptr [rbp - 0x38], rsi
062EA5E7: 7405 je 0x62ea5ee
062EA5E9: e8125ad1f9 call 0
062EA5EE: 64488b042500000000 mov rax, qword ptr fs:[0]
062EA5F7: 0fb60db6154d08 movzx ecx, byte ptr [rip + 0x84d15b6]
062EA5FE: 498b542408 mov rdx, qword ptr [r12 + 8]
062EA603: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
062EA60A: 4489f0 mov eax, r14d
062EA60D: 0fb77210 movzx esi, word ptr [rdx + 0x10]
062EA611: 48c1e004 shl rax, 4
062EA615: 4c01f8 add rax, r15
062EA618: 488b84c8a8020000 mov rax, qword ptr [rax + rcx*8 + 0x2a8]
062EA620: 0fb70d29164d08 movzx ecx, word ptr [rip + 0x84d1629]
062EA627: 81e6801f0000 and esi, 0x1f80
062EA62D: 488945b8 mov qword ptr [rbp - 0x48], rax
062EA631: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062EA635: ffc8 dec eax
062EA637: 6681fe8009 cmp si, 0x980
062EA63C: 7519 jne 0x62ea657
062EA63E: 6639c8 cmp ax, cx
062EA641: 733a jae 0x62ea67d
062EA643: 410fb74c2416 movzx ecx, word ptr [r12 + 0x16]
062EA649: 418b442412 mov eax, dword ptr [r12 + 0x12]
062EA64E: 48c1e120 shl rcx, 0x20
062EA652: 4809c1 or rcx, rax
062EA655: eb0f jmp 0x62ea666
062EA657: 6639c8 cmp ax, cx
062EA65A: 7321 jae 0x62ea67d
062EA65C: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062EA666: 4889df mov rdi, rbx
062EA669: 41b883000000 mov r8d, 0x83
062EA66F: 31f6 xor esi, esi
062EA671: c6832421010001 mov byte ptr [rbx + 0x12124], 1
062EA678: e81352f5f9 call 0x23f890
062EA67D: 410fb7874a030000 movzx eax, word ptr [r15 + 0x34a]
062EA685: 448975c4 mov dword ptr [rbp - 0x3c], r14d
062EA689: 4885c0 test rax, rax
062EA68C: 743b je 0x62ea6c9
062EA68E: 4189c6 mov r14d, eax
062EA691: 41c1ee02 shr r14d, 2
062EA695: 4e3964f340 cmp qword ptr [rbx + r14*8 + 0x40], r12
062EA69A: 742d je 0x62ea6c9
062EA69C: 2403 and al, 3
062EA69E: b901000000 mov ecx, 1
062EA6A3: 4e8964f340 mov qword ptr [rbx + r14*8 + 0x40], r12
062EA6A8: 4889df mov rdi, rbx
062EA6AB: 4c89f6 mov rsi, r14
062EA6AE: 31d2 xor edx, edx
062EA6B0: c4e2f9f7c1 shlx rax, rcx, rax
062EA6B5: 48094320 or qword ptr [rbx + 0x20], rax
062EA6B9: e8123a64fa call 0x92e0d0
062EA6BE: 6642c78473006200000000 mov word ptr [rbx + r14*2 + 0x6200], 0
062EA6C9: 410fb7876a030000 movzx eax, word ptr [r15 + 0x36a]
062EA6D1: 4885c0 test rax, rax
062EA6D4: 7448 je 0x62ea71e
062EA6D6: 4189c6 mov r14d, eax
062EA6D9: 498d8fe8010000 lea rcx, [r15 + 0x1e8]
062EA6E0: 41c1ee02 shr r14d, 2
062EA6E4: 4a398cf340550000 cmp qword ptr [rbx + r14*8 + 0x5540], rcx
062EA6EC: 7430 je 0x62ea71e
062EA6EE: 4a898cf340550000 mov qword ptr [rbx + r14*8 + 0x5540], rcx
062EA6F6: 2403 and al, 3
062EA6F8: b900100000 mov ecx, 0x1000
062EA6FD: 4889df mov rdi, rbx
062EA700: 4c89f6 mov rsi, r14
062EA703: 31d2 xor edx, edx
062EA705: c4e2f9f7c1 shlx rax, rcx, rax
062EA70A: 48094320 or qword ptr [rbx + 0x20], rax
062EA70E: e8bd6164fa call 0x9308d0
062EA713: 6642c78473807000000000 mov word ptr [rbx + r14*2 + 0x7080], 0
062EA71E: 48833d9af50f0400 cmp qword ptr [rip + 0x40ff59a], 0
062EA726: 7405 je 0x62ea72d
062EA728: e8d358d1f9 call 0
062EA72D: 64488b042500000000 mov rax, qword ptr fs:[0]
062EA736: 31f6 xor esi, esi
062EA738: 4d85ed test r13, r13
062EA73B: 488d55c8 lea rdx, [rbp - 0x38]
062EA73F: b901000000 mov ecx, 1
062EA744: 400f95c6 setne sil
062EA748: 4c8bb0d8ffffff mov r14, qword ptr [rax - 0x28]
062EA74F: 4c89f7 mov rdi, r14
062EA752: e8e915f0fa call 0x11ebd40
062EA757: 4c89f7 mov rdi, r14
062EA75A: ba01000000 mov edx, 1
062EA75F: 31f6 xor esi, esi
062EA761: 31c9 xor ecx, ecx
062EA763: e86812f0fa call 0x11eb9d0
062EA768: b001 mov al, 1
062EA76A: 488b4db8 mov rcx, qword ptr [rbp - 0x48]
062EA76E: 448b4dc4 mov r9d, dword ptr [rbp - 0x3c]
062EA772: 4889da mov rdx, rbx
062EA775: 4188862c220100 mov byte ptr [r14 + 0x1222c], al
062EA77C: 41808eb223010040 or byte ptr [r14 + 0x123b2], 0x40
062EA784: 41888624210100 mov byte ptr [r14 + 0x12124], al
062EA78B: 498b87d8010000 mov rax, qword ptr [r15 + 0x1d8]
062EA792: 450fb687e0010000 movzx r8d, byte ptr [r15 + 0x1e0]
062EA79A: 488bb8680c0000 mov rdi, qword ptr [rax + 0xc68]
062EA7A1: 488bb0700c0000 mov rsi, qword ptr [rax + 0xc70]
062EA7A8: e8430069fb call 0x197a7f0
062EA7AD: 8a050fea4708 mov al, byte ptr [rip + 0x847ea0f]
062EA7B3: 38831c220100 cmp byte ptr [rbx + 0x1221c], al
062EA7B9: 742c je 0x62ea7e7
062EA7BB: 88831c220100 mov byte ptr [rbx + 0x1221c], al
062EA7C1: 31c9 xor ecx, ecx
062EA7C3: 38838c220100 cmp byte ptr [rbx + 0x1228c], al
062EA7C9: 48c7c0fffff7ff mov rax, 0xfffffffffff7ffff
062EA7D0: 0f95c1 setne cl
062EA7D3: 482383b0230100 and rax, qword ptr [rbx + 0x123b0]
062EA7DA: c1e113 shl ecx, 0x13
062EA7DD: 4809c1 or rcx, rax
062EA7E0: 48898bb0230100 mov qword ptr [rbx + 0x123b0], rcx
062EA7E7: 0fb70502ec4708 movzx eax, word ptr [rip + 0x847ec02]
062EA7EE: 66398328220100 cmp word ptr [rbx + 0x12228], ax
062EA7F5: 740e je 0x62ea805
062EA7F7: 66898328220100 mov word ptr [rbx + 0x12228], ax
062EA7FE: 808bb223010020 or byte ptr [rbx + 0x123b2], 0x20
062EA805: 0fb70558be3c08 movzx eax, word ptr [rip + 0x83cbe58]
062EA80C: 6639831e220100 cmp word ptr [rbx + 0x1221e], ax
062EA813: 742e je 0x62ea843
062EA815: 6689831e220100 mov word ptr [rbx + 0x1221e], ax
062EA81C: 31c9 xor ecx, ecx
062EA81E: 6639838e220100 cmp word ptr [rbx + 0x1228e], ax
062EA825: 48c7c0ffffefff mov rax, 0xffffffffffefffff
062EA82C: 0f95c1 setne cl
062EA82F: 482383b0230100 and rax, qword ptr [rbx + 0x123b0]
062EA836: c1e114 shl ecx, 0x14
062EA839: 4809c1 or rcx, rax
062EA83C: 48898bb0230100 mov qword ptr [rbx + 0x123b0], rcx
062EA843: 80bb2d22010004 cmp byte ptr [rbx + 0x1222d], 4
062EA84A: 742e je 0x62ea87a
062EA84C: c6832d22010004 mov byte ptr [rbx + 0x1222d], 4
062EA853: 31c0 xor eax, eax
062EA855: 48c7c1fffffbff mov rcx, 0xfffffffffffbffff
062EA85C: 80bb9d22010004 cmp byte ptr [rbx + 0x1229d], 4
062EA863: 0f95c0 setne al
062EA866: 48238bb0230100 and rcx, qword ptr [rbx + 0x123b0]
062EA86D: c1e012 shl eax, 0x12
062EA870: 4809c8 or rax, rcx
062EA873: 488983b0230100 mov qword ptr [rbx + 0x123b0], rax
062EA87A: 4883bbd021010000 cmp qword ptr [rbx + 0x121d0], 0
062EA882: 7412 je 0x62ea896
062EA884: 48c783d021010000000000 mov qword ptr [rbx + 0x121d0], 0
062EA88F: 808bb223010080 or byte ptr [rbx + 0x123b2], 0x80
062EA896: 83bbc023010000 cmp dword ptr [rbx + 0x123c0], 0
062EA89D: 0f848b000000 je 0x62ea92e
062EA8A3: c5f857c0 vxorps xmm0, xmm0, xmm0
062EA8A7: c5fc118390230100 vmovups ymmword ptr [rbx + 0x12390], ymm0
062EA8AF: c5fc118370230100 vmovups ymmword ptr [rbx + 0x12370], ymm0
062EA8B7: c5fc118350230100 vmovups ymmword ptr [rbx + 0x12350], ymm0
062EA8BF: c5fc118330230100 vmovups ymmword ptr [rbx + 0x12330], ymm0
062EA8C7: c5fc118310230100 vmovups ymmword ptr [rbx + 0x12310], ymm0
062EA8CF: c5fc1183f0220100 vmovups ymmword ptr [rbx + 0x122f0], ymm0
062EA8D7: c5fc1183d0220100 vmovups ymmword ptr [rbx + 0x122d0], ymm0
062EA8DF: c5fc1183b0220100 vmovups ymmword ptr [rbx + 0x122b0], ymm0
062EA8E7: c5fc1183c8230100 vmovups ymmword ptr [rbx + 0x123c8], ymm0
062EA8EF: c5fc1183e8230100 vmovups ymmword ptr [rbx + 0x123e8], ymm0
062EA8F7: c5fc118308240100 vmovups ymmword ptr [rbx + 0x12408], ymm0
062EA8FF: c5fc118328240100 vmovups ymmword ptr [rbx + 0x12428], ymm0
062EA907: c5fc118348240100 vmovups ymmword ptr [rbx + 0x12448], ymm0
062EA90F: c5fc118368240100 vmovups ymmword ptr [rbx + 0x12468], ymm0
062EA917: c5fc118388240100 vmovups ymmword ptr [rbx + 0x12488], ymm0
062EA91F: c5fc1183a8240100 vmovups ymmword ptr [rbx + 0x124a8], ymm0
062EA927: 808bb323010020 or byte ptr [rbx + 0x123b3], 0x20
062EA92E: 4889df mov rdi, rbx
062EA931: be03000000 mov esi, 3
062EA936: 31d2 xor edx, edx
062EA938: c783c023010000000000 mov dword ptr [rbx + 0x123c0], 0
062EA942: e8e93ed8f9 call 0x6e830
062EA947: 4c8bb318210100 mov r14, qword ptr [rbx + 0x12118]
062EA94E: 418b06 mov eax, dword ptr [r14]
062EA951: a90000000c test eax, 0xc000000
062EA956: 7539 jne 0x62ea991
062EA958: 8b05ca968b04 mov eax, dword ptr [rip + 0x48b96ca]
062EA95E: 418b0e mov ecx, dword ptr [r14]
062EA961: 0fb6cd movzx ecx, ch
062EA964: d1e8 shr eax, 1
062EA966: 39c1 cmp ecx, eax
062EA968: 0f87c0010000 ja 0x62eab2e
062EA96E: 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
062EA974: 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
062EA97A: 31d2 xor edx, edx
062EA97C: 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
062EA982: 0f42d0 cmovb edx, eax
062EA985: d1e8 shr eax, 1
062EA987: 01d1 add ecx, edx
062EA989: 39c1 cmp ecx, eax
062EA98B: 0f879d010000 ja 0x62eab2e
062EA991: 488b83d8250100 mov rax, qword ptr [rbx + 0x125d8]
062EA998: 4885c0 test rax, rax
062EA99B: 7473 je 0x62eaa10
062EA99D: 0fb6400a movzx eax, byte ptr [rax + 0xa]
062EA9A1: a80f test al, 0xf
062EA9A3: 746b je 0x62eaa10
062EA9A5: a801 test al, 1
062EA9A7: 0f8547010000 jne 0x62eaaf4
062EA9AD: a802 test al, 2
062EA9AF: 0f8501010000 jne 0x62eaab6
062EA9B5: a808 test al, 8
062EA9B7: 7435 je 0x62ea9ee
062EA9B9: 8b93e8250100 mov edx, dword ptr [rbx + 0x125e8]
062EA9BF: 399318220100 cmp dword ptr [rbx + 0x12218], edx
062EA9C5: 7427 je 0x62ea9ee
062EA9C7: 899318220100 mov dword ptr [rbx + 0x12218], edx
062EA9CD: 488b8bb0230100 mov rcx, qword ptr [rbx + 0x123b0]
062EA9D4: 399388220100 cmp dword ptr [rbx + 0x12288], edx
062EA9DA: 0f848d010000 je 0x62eab6d
062EA9E0: 4881c900000002 or rcx, 0x2000000
062EA9E7: 48898bb0230100 mov qword ptr [rbx + 0x123b0], rcx
062EA9EE: a804 test al, 4
062EA9F0: 741e je 0x62eaa10
062EA9F2: 0fb783e4250100 movzx eax, word ptr [rbx + 0x125e4]
062EA9F9: 66398328220100 cmp word ptr [rbx + 0x12228], ax
062EAA00: 740e je 0x62eaa10
062EAA02: 66898328220100 mov word ptr [rbx + 0x12228], ax
062EAA09: 808bb223010020 or byte ptr [rbx + 0x123b2], 0x20
062EAA10: 48c783d825010000000000 mov qword ptr [rbx + 0x125d8], 0
062EAA1B: 4883bbe021010000 cmp qword ptr [rbx + 0x121e0], 0
062EAA23: 743f je 0x62eaa64
062EAA25: 48c783e021010000000000 mov qword ptr [rbx + 0x121e0], 0
062EAA30: 48b9ffff467ff3ffffff movabs rcx, 0xfffffff37f46ffff
062EAA3A: 48ba0000b98004000000 movabs rdx, 0x480b90000
062EAA44: 488b83b0230100 mov rax, qword ptr [rbx + 0x123b0]
062EAA4B: 4821c1 and rcx, rax
062EAA4E: 4809c2 or rdx, rax
062EAA51: 4883bb5022010000 cmp qword ptr [rbx + 0x12250], 0
062EAA59: 480f44d1 cmove rdx, rcx
062EAA5D: 488993b0230100 mov qword ptr [rbx + 0x123b0], rdx
062EAA64: 48833d54f20f0400 cmp qword ptr [rip + 0x40ff254], 0
062EAA6C: 7405 je 0x62eaa73
062EAA6E: e88d55d1f9 call 0
062EAA73: 64488b042500000000 mov rax, qword ptr fs:[0]
062EAA7C: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
062EAA83: 80b82c22010001 cmp byte ptr [rax + 0x1222c], 1
062EAA8A: 7507 jne 0x62eaa93
062EAA8C: c6802c22010000 mov byte ptr [rax + 0x1222c], 0
062EAA93: 488b050ef50f04 mov rax, qword ptr [rip + 0x40ff50e]
062EAA9A: 488b00 mov rax, qword ptr [rax]
062EAA9D: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
062EAAA1: 0f85bf000000 jne 0x62eab66
062EAAA7: 4883c428 add rsp, 0x28
062EAAAB: 5b pop rbx
062EAAAC: 415c pop r12
062EAAAE: 415d pop r13
062EAAB0: 415e pop r14
062EAAB2: 415f pop r15
062EAAB4: 5d pop rbp
062EAAB5: c3 ret
062EAAB6: 0fb793e2250100 movzx edx, word ptr [rbx + 0x125e2]
062EAABD: 6639931e220100 cmp word ptr [rbx + 0x1221e], dx
062EAAC4: 0f84ebfeffff je 0x62ea9b5
062EAACA: 6689931e220100 mov word ptr [rbx + 0x1221e], dx
062EAAD1: 488b8bb0230100 mov rcx, qword ptr [rbx + 0x123b0]
062EAAD8: 6639938e220100 cmp word ptr [rbx + 0x1228e], dx
062EAADF: 747c je 0x62eab5d
062EAAE1: 4881c900001000 or rcx, 0x100000
062EAAE8: 48898bb0230100 mov qword ptr [rbx + 0x123b0], rcx
062EAAEF: e9c1feffff jmp 0x62ea9b5
062EAAF4: 8a93e0250100 mov dl, byte ptr [rbx + 0x125e0]
062EAAFA: 38931c220100 cmp byte ptr [rbx + 0x1221c], dl
062EAB00: 0f84a7feffff je 0x62ea9ad
062EAB06: 88931c220100 mov byte ptr [rbx + 0x1221c], dl
062EAB0C: 488b8bb0230100 mov rcx, qword ptr [rbx + 0x123b0]
062EAB13: 38938c220100 cmp byte ptr [rbx + 0x1228c], dl
062EAB19: 745e je 0x62eab79
062EAB1B: 4881c900000800 or rcx, 0x80000
062EAB22: 48898bb0230100 mov qword ptr [rbx + 0x123b0], rcx
062EAB29: e97ffeffff jmp 0x62ea9ad
062EAB2E: 41bf0000000e mov r15d, 0xe000000
062EAB34: 418b06 mov eax, dword ptr [r14]
062EAB37: 4421f8 and eax, r15d
062EAB3A: 3d00000002 cmp eax, 0x2000000
062EAB3F: 740a je 0x62eab4b
062EAB41: 4c89f7 mov rdi, r14
062EAB44: e827ad02fb call 0x1315870
062EAB49: ebe9 jmp 0x62eab34
062EAB4B: 4889df mov rdi, rbx
062EAB4E: be01000000 mov esi, 1
062EAB53: e828c6f0fa call 0x11f7180
062EAB58: e934feffff jmp 0x62ea991
062EAB5D: 4881e1ffffefff and rcx, 0xffffffffffefffff
062EAB64: eb82 jmp 0x62eaae8
062EAB66: e895dec702 call 0x8f68a00
062EAB6B: 0f0b ud2
062EAB6D: 4881e1fffffffd and rcx, 0xfffffffffdffffff
062EAB74: e96efeffff jmp 0x62ea9e7
062EAB79: 4881e1fffff7ff and rcx, 0xfffffffffff7ffff
062EAB80: eba0 jmp 0x62eab22
