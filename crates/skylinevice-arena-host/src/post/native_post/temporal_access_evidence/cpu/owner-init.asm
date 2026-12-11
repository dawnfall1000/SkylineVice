062E8040: 55 push rbp
062E8041: 4889e5 mov rbp, rsp
062E8044: 4157 push r15
062E8046: 4156 push r14
062E8048: 4155 push r13
062E804A: 4154 push r12
062E804C: 53 push rbx
062E804D: 4883e4e0 and rsp, 0xffffffffffffffe0
062E8051: 4881eca0000000 sub rsp, 0xa0
062E8058: 4889e3 mov rbx, rsp
062E805B: 488b05461f1004 mov rax, qword ptr [rip + 0x4101f46]
062E8062: 4989fe mov r14, rdi
062E8065: 488b00 mov rax, qword ptr [rax]
062E8068: 48898380000000 mov qword ptr [rbx + 0x80], rax
062E806F: e8fc3458fd call 0x386b570
062E8074: 4183beb001000001 cmp dword ptr [r14 + 0x1b0], 1
062E807C: b808000000 mov eax, 8
062E8081: 7421 je 0x62e80a4
062E8083: c4c17a2a464c vcvtsi2ss xmm0, xmm0, dword ptr [r14 + 0x4c]
062E8089: c4c1722a4e44 vcvtsi2ss xmm1, xmm1, dword ptr [r14 + 0x44]
062E808F: c5fa5ec1 vdivss xmm0, xmm0, xmm1
062E8093: c5fa59c0 vmulss xmm0, xmm0, xmm0
062E8097: c5fa590585269903 vmulss xmm0, xmm0, dword ptr [rip + 0x3992685]
062E809F: c4e1fa2cc0 vcvttss2si rax, xmm0
062E80A4: 418986c0010000 mov dword ptr [r14 + 0x1c0], eax
062E80AB: 64488b042500000000 mov rax, qword ptr fs:[0]
062E80B4: 80b828f3ffff00 cmp byte ptr [rax - 0xcd8], 0
062E80BB: 0f84a6140000 je 0x62e9567
062E80C1: 64488b042500000000 mov rax, qword ptr fs:[0]
062E80CA: c5f81005d226ae03 vmovups xmm0, xmmword ptr [rip + 0x3ae26d2]
062E80D2: 488d7366 lea rsi, [rbx + 0x66]
062E80D6: 488bb820f3ffff mov rdi, qword ptr [rax - 0xce0]
062E80DD: 48b807011715481e5b6a movabs rax, 0x6a5b1e4815170107
062E80E7: c5f81146ea vmovups xmmword ptr [rsi - 0x16], xmm0
062E80EC: 488946f7 mov qword ptr [rsi - 9], rax
062E80F0: 31c0 xor eax, eax
062E80F2: c646ff01 mov byte ptr [rsi - 1], 1
062E80F6: 8d4856 lea ecx, [rax + 0x56]
062E80F9: 324c0350 xor cl, byte ptr [rbx + rax + 0x50]
062E80FD: 884c0366 mov byte ptr [rbx + rax + 0x66], cl
062E8101: 48ffc0 inc rax
062E8104: 4883f815 cmp rax, 0x15
062E8108: 75ec jne 0x62e80f6
062E810A: e8a11673fb call 0x1a197b0
062E810F: 807b6501 cmp byte ptr [rbx + 0x65], 1
062E8113: 7511 jne 0x62e8126
062E8115: 48c7c0ebffffff mov rax, 0xffffffffffffffeb
062E811C: c644037b00 mov byte ptr [rbx + rax + 0x7b], 0
062E8121: 48ffc0 inc rax
062E8124: 75f6 jne 0x62e811c
062E8126: 418b4644 mov eax, dword ptr [r14 + 0x44]
062E812A: 413b464c cmp eax, dword ptr [r14 + 0x4c]
062E812E: 7513 jne 0x62e8143
062E8130: 418b4648 mov eax, dword ptr [r14 + 0x48]
062E8134: 413b4650 cmp eax, dword ptr [r14 + 0x50]
062E8138: 7509 jne 0x62e8143
062E813A: 488d3dcbc29703 lea rdi, [rip + 0x397c2cb]
062E8141: eb07 jmp 0x62e814a
062E8143: 488d3d08b59703 lea rdi, [rip + 0x397b508]
062E814A: 31f6 xor esi, esi
062E814C: e86f0e66fd call 0x3948fc0
062E8151: 498986d8010000 mov qword ptr [r14 + 0x1d8], rax
062E8158: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
062E8161: 80b928f3ffff00 cmp byte ptr [rcx - 0xcd8], 0
062E8168: 0f844e140000 je 0x62e95bc
062E816E: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
062E8177: 488b8920f3ffff mov rcx, qword ptr [rcx - 0xce0]
062E817E: ff89000c0000 dec dword ptr [rcx + 0xc00]
062E8184: b1ff mov cl, 0xff
062E8186: 0fb790f80c0000 movzx edx, word ptr [rax + 0xcf8]
062E818D: 4885d2 test rdx, rdx
062E8190: 741e je 0x62e81b0
062E8192: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
062E8199: 31c0 xor eax, eax
062E819B: 813c86f6118168 cmp dword ptr [rsi + rax*4], 0x688111f6
062E81A2: 740a je 0x62e81ae
062E81A4: 48ffc0 inc rax
062E81A7: 4839c2 cmp rdx, rax
062E81AA: 75ef jne 0x62e819b
062E81AC: eb02 jmp 0x62e81b0
062E81AE: 89c1 mov ecx, eax
062E81B0: 41888ee0010000 mov byte ptr [r14 + 0x1e0], cl
062E81B7: 31c0 xor eax, eax
062E81B9: 4183be9c00000002 cmp dword ptr [r14 + 0x9c], 2
062E81C1: 0f94c0 sete al
062E81C4: 41898620010000 mov dword ptr [r14 + 0x120], eax
062E81CB: 8b0d27e90b08 mov ecx, dword ptr [rip + 0x80be927]
062E81D1: 85c9 test ecx, ecx
062E81D3: 746c je 0x62e8241
062E81D5: 488b0524e90b08 mov rax, qword ptr [rip + 0x80be924]
062E81DC: 8d71ff lea esi, [rcx - 1]
062E81DF: 89f2 mov edx, esi
062E81E1: 81e2cba1e4a7 and edx, 0xa7e4a1cb
062E81E7: 8b3cd0 mov edi, dword ptr [rax + rdx*8]
062E81EA: 85ff test edi, edi
062E81EC: 7453 je 0x62e8241
062E81EE: 81ffbf74ba19 cmp edi, 0x19ba74bf
062E81F4: 7425 je 0x62e821b
062E81F6: 89f6 mov esi, esi
062E81F8: 488d7808 lea rdi, [rax + 8]
062E81FC: 488d14d7 lea rdx, [rdi + rdx*8]
062E8200: 4829c2 sub rdx, rax
062E8203: 48c1ea03 shr rdx, 3
062E8207: 21f2 and edx, esi
062E8209: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E820D: 4585c0 test r8d, r8d
062E8210: 742f je 0x62e8241
062E8212: 4181f8bf74ba19 cmp r8d, 0x19ba74bf
062E8219: 75e1 jne 0x62e81fc
062E821B: 488d14d0 lea rdx, [rax + rdx*8]
062E821F: 4829c2 sub rdx, rax
062E8222: 48c1ea03 shr rdx, 3
062E8226: 39d1 cmp ecx, edx
062E8228: 7417 je 0x62e8241
062E822A: 89d2 mov edx, edx
062E822C: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E8230: 7504 jne 0x62e8236
062E8232: ffc2 inc edx
062E8234: ebf0 jmp 0x62e8226
062E8236: 39ca cmp edx, ecx
062E8238: 7407 je 0x62e8241
062E823A: 0fb744d004 movzx eax, word ptr [rax + rdx*8 + 4]
062E823F: eb74 jmp 0x62e82b5
062E8241: 8b35f1e80b08 mov esi, dword ptr [rip + 0x80be8f1]
062E8247: 85f6 test esi, esi
062E8249: 7468 je 0x62e82b3
062E824B: 488b05eee80b08 mov rax, qword ptr [rip + 0x80be8ee]
062E8252: 8d7eff lea edi, [rsi - 1]
062E8255: 89fa mov edx, edi
062E8257: 81e2cba1e4a7 and edx, 0xa7e4a1cb
062E825D: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E8261: 4585c0 test r8d, r8d
062E8264: 744d je 0x62e82b3
062E8266: 4181f8bf74ba19 cmp r8d, 0x19ba74bf
062E826D: 7425 je 0x62e8294
062E826F: 89ff mov edi, edi
062E8271: 4c8d4008 lea r8, [rax + 8]
062E8275: 498d14d0 lea rdx, [r8 + rdx*8]
062E8279: 4829c2 sub rdx, rax
062E827C: 48c1ea03 shr rdx, 3
062E8280: 21fa and edx, edi
062E8282: 448b0cd0 mov r9d, dword ptr [rax + rdx*8]
062E8286: 4585c9 test r9d, r9d
062E8289: 7428 je 0x62e82b3
062E828B: 4181f9bf74ba19 cmp r9d, 0x19ba74bf
062E8292: 75e1 jne 0x62e8275
062E8294: 488d14d0 lea rdx, [rax + rdx*8]
062E8298: 4829c2 sub rdx, rax
062E829B: 48c1ea03 shr rdx, 3
062E829F: 39d6 cmp esi, edx
062E82A1: 7410 je 0x62e82b3
062E82A3: 89d2 mov edx, edx
062E82A5: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E82A9: 7504 jne 0x62e82af
062E82AB: ffc2 inc edx
062E82AD: ebf0 jmp 0x62e829f
062E82AF: 39f2 cmp edx, esi
062E82B1: 7587 jne 0x62e823a
062E82B3: 31c0 xor eax, eax
062E82B5: 664189864a030000 mov word ptr [r14 + 0x34a], ax
062E82BD: 85c9 test ecx, ecx
062E82BF: 746c je 0x62e832d
062E82C1: 488b0538e80b08 mov rax, qword ptr [rip + 0x80be838]
062E82C8: 8d71ff lea esi, [rcx - 1]
062E82CB: 89f2 mov edx, esi
062E82CD: 81e200ce77c2 and edx, 0xc277ce00
062E82D3: 8b3cd0 mov edi, dword ptr [rax + rdx*8]
062E82D6: 85ff test edi, edi
062E82D8: 7453 je 0x62e832d
062E82DA: 81ff8551d25d cmp edi, 0x5dd25185
062E82E0: 7425 je 0x62e8307
062E82E2: 89f6 mov esi, esi
062E82E4: 488d7808 lea rdi, [rax + 8]
062E82E8: 488d14d7 lea rdx, [rdi + rdx*8]
062E82EC: 4829c2 sub rdx, rax
062E82EF: 48c1ea03 shr rdx, 3
062E82F3: 21f2 and edx, esi
062E82F5: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E82F9: 4585c0 test r8d, r8d
062E82FC: 742f je 0x62e832d
062E82FE: 4181f88551d25d cmp r8d, 0x5dd25185
062E8305: 75e1 jne 0x62e82e8
062E8307: 488d14d0 lea rdx, [rax + rdx*8]
062E830B: 4829c2 sub rdx, rax
062E830E: 48c1ea03 shr rdx, 3
062E8312: 39d1 cmp ecx, edx
062E8314: 7417 je 0x62e832d
062E8316: 89d2 mov edx, edx
062E8318: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E831C: 7504 jne 0x62e8322
062E831E: ffc2 inc edx
062E8320: ebf0 jmp 0x62e8312
062E8322: 39ca cmp edx, ecx
062E8324: 7407 je 0x62e832d
062E8326: 0fb744d004 movzx eax, word ptr [rax + rdx*8 + 4]
062E832B: eb74 jmp 0x62e83a1
062E832D: 8b3505e80b08 mov esi, dword ptr [rip + 0x80be805]
062E8333: 85f6 test esi, esi
062E8335: 7468 je 0x62e839f
062E8337: 488b0502e80b08 mov rax, qword ptr [rip + 0x80be802]
062E833E: 8d7eff lea edi, [rsi - 1]
062E8341: 89fa mov edx, edi
062E8343: 81e200ce77c2 and edx, 0xc277ce00
062E8349: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E834D: 4585c0 test r8d, r8d
062E8350: 744d je 0x62e839f
062E8352: 4181f88551d25d cmp r8d, 0x5dd25185
062E8359: 7425 je 0x62e8380
062E835B: 89ff mov edi, edi
062E835D: 4c8d4008 lea r8, [rax + 8]
062E8361: 498d14d0 lea rdx, [r8 + rdx*8]
062E8365: 4829c2 sub rdx, rax
062E8368: 48c1ea03 shr rdx, 3
062E836C: 21fa and edx, edi
062E836E: 448b0cd0 mov r9d, dword ptr [rax + rdx*8]
062E8372: 4585c9 test r9d, r9d
062E8375: 7428 je 0x62e839f
062E8377: 4181f98551d25d cmp r9d, 0x5dd25185
062E837E: 75e1 jne 0x62e8361
062E8380: 488d14d0 lea rdx, [rax + rdx*8]
062E8384: 4829c2 sub rdx, rax
062E8387: 48c1ea03 shr rdx, 3
062E838B: 39d6 cmp esi, edx
062E838D: 7410 je 0x62e839f
062E838F: 89d2 mov edx, edx
062E8391: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E8395: 7504 jne 0x62e839b
062E8397: ffc2 inc edx
062E8399: ebf0 jmp 0x62e838b
062E839B: 39f2 cmp edx, esi
062E839D: 7587 jne 0x62e8326
062E839F: 31c0 xor eax, eax
062E83A1: 6641898650030000 mov word ptr [r14 + 0x350], ax
062E83A9: 85c9 test ecx, ecx
062E83AB: 744a je 0x62e83f7
062E83AD: 488b054ce70b08 mov rax, qword ptr [rip + 0x80be74c]
062E83B4: 8d71ff lea esi, [rcx - 1]
062E83B7: 89f2 mov edx, esi
062E83B9: 81e2ae60af27 and edx, 0x27af60ae
062E83BF: 8b3cd0 mov edi, dword ptr [rax + rdx*8]
062E83C2: 81ff4d9e31fe cmp edi, 0xfe319e4d
062E83C8: 0f8482000000 je 0x62e8450
062E83CE: 85ff test edi, edi
062E83D0: 7425 je 0x62e83f7
062E83D2: 89f6 mov esi, esi
062E83D4: 488d7808 lea rdi, [rax + 8]
062E83D8: 488d14d7 lea rdx, [rdi + rdx*8]
062E83DC: 4829c2 sub rdx, rax
062E83DF: 48c1ea03 shr rdx, 3
062E83E3: 21f2 and edx, esi
062E83E5: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E83E9: 4181f84d9e31fe cmp r8d, 0xfe319e4d
062E83F0: 745e je 0x62e8450
062E83F2: 4585c0 test r8d, r8d
062E83F5: 75e1 jne 0x62e83d8
062E83F7: 8b353be70b08 mov esi, dword ptr [rip + 0x80be73b]
062E83FD: 85f6 test esi, esi
062E83FF: 0f8490000000 je 0x62e8495
062E8405: 488b0534e70b08 mov rax, qword ptr [rip + 0x80be734]
062E840C: 8d7eff lea edi, [rsi - 1]
062E840F: 89fa mov edx, edi
062E8411: 81e2ae60af27 and edx, 0x27af60ae
062E8417: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E841B: 4181f84d9e31fe cmp r8d, 0xfe319e4d
062E8422: 7452 je 0x62e8476
062E8424: 4585c0 test r8d, r8d
062E8427: 746c je 0x62e8495
062E8429: 89ff mov edi, edi
062E842B: 4c8d4008 lea r8, [rax + 8]
062E842F: 498d14d0 lea rdx, [r8 + rdx*8]
062E8433: 4829c2 sub rdx, rax
062E8436: 48c1ea03 shr rdx, 3
062E843A: 21fa and edx, edi
062E843C: 448b0cd0 mov r9d, dword ptr [rax + rdx*8]
062E8440: 4181f94d9e31fe cmp r9d, 0xfe319e4d
062E8447: 742d je 0x62e8476
062E8449: 4585c9 test r9d, r9d
062E844C: 75e1 jne 0x62e842f
062E844E: eb45 jmp 0x62e8495
062E8450: 488d14d0 lea rdx, [rax + rdx*8]
062E8454: 4829c2 sub rdx, rax
062E8457: 48c1ea03 shr rdx, 3
062E845B: 39d1 cmp ecx, edx
062E845D: 7498 je 0x62e83f7
062E845F: 89d2 mov edx, edx
062E8461: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E8465: 7504 jne 0x62e846b
062E8467: ffc2 inc edx
062E8469: ebf0 jmp 0x62e845b
062E846B: 39ca cmp edx, ecx
062E846D: 7488 je 0x62e83f7
062E846F: 0fb744d004 movzx eax, word ptr [rax + rdx*8 + 4]
062E8474: eb21 jmp 0x62e8497
062E8476: 488d14d0 lea rdx, [rax + rdx*8]
062E847A: 4829c2 sub rdx, rax
062E847D: 48c1ea03 shr rdx, 3
062E8481: 39d6 cmp esi, edx
062E8483: 7410 je 0x62e8495
062E8485: 89d2 mov edx, edx
062E8487: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E848B: 7504 jne 0x62e8491
062E848D: ffc2 inc edx
062E848F: ebf0 jmp 0x62e8481
062E8491: 39f2 cmp edx, esi
062E8493: 75da jne 0x62e846f
062E8495: 31c0 xor eax, eax
062E8497: 6641898648030000 mov word ptr [r14 + 0x348], ax
062E849F: 85c9 test ecx, ecx
062E84A1: 746c je 0x62e850f
062E84A3: 488b0556e60b08 mov rax, qword ptr [rip + 0x80be656]
062E84AA: 8d71ff lea esi, [rcx - 1]
062E84AD: 89f2 mov edx, esi
062E84AF: 81e2ea138f2f and edx, 0x2f8f13ea
062E84B5: 8b3cd0 mov edi, dword ptr [rax + rdx*8]
062E84B8: 85ff test edi, edi
062E84BA: 7453 je 0x62e850f
062E84BC: 81ffa024a861 cmp edi, 0x61a824a0
062E84C2: 7425 je 0x62e84e9
062E84C4: 89f6 mov esi, esi
062E84C6: 488d7808 lea rdi, [rax + 8]
062E84CA: 488d14d7 lea rdx, [rdi + rdx*8]
062E84CE: 4829c2 sub rdx, rax
062E84D1: 48c1ea03 shr rdx, 3
062E84D5: 21f2 and edx, esi
062E84D7: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E84DB: 4585c0 test r8d, r8d
062E84DE: 742f je 0x62e850f
062E84E0: 4181f8a024a861 cmp r8d, 0x61a824a0
062E84E7: 75e1 jne 0x62e84ca
062E84E9: 488d14d0 lea rdx, [rax + rdx*8]
062E84ED: 4829c2 sub rdx, rax
062E84F0: 48c1ea03 shr rdx, 3
062E84F4: 39d1 cmp ecx, edx
062E84F6: 7417 je 0x62e850f
062E84F8: 89d2 mov edx, edx
062E84FA: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E84FE: 7504 jne 0x62e8504
062E8500: ffc2 inc edx
062E8502: ebf0 jmp 0x62e84f4
062E8504: 39ca cmp edx, ecx
062E8506: 7407 je 0x62e850f
062E8508: 0fb744d004 movzx eax, word ptr [rax + rdx*8 + 4]
062E850D: eb74 jmp 0x62e8583
062E850F: 8b3523e60b08 mov esi, dword ptr [rip + 0x80be623]
062E8515: 85f6 test esi, esi
062E8517: 7468 je 0x62e8581
062E8519: 488b0520e60b08 mov rax, qword ptr [rip + 0x80be620]
062E8520: 8d7eff lea edi, [rsi - 1]
062E8523: 89fa mov edx, edi
062E8525: 81e2ea138f2f and edx, 0x2f8f13ea
062E852B: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E852F: 4585c0 test r8d, r8d
062E8532: 744d je 0x62e8581
062E8534: 4181f8a024a861 cmp r8d, 0x61a824a0
062E853B: 7425 je 0x62e8562
062E853D: 89ff mov edi, edi
062E853F: 4c8d4008 lea r8, [rax + 8]
062E8543: 498d14d0 lea rdx, [r8 + rdx*8]
062E8547: 4829c2 sub rdx, rax
062E854A: 48c1ea03 shr rdx, 3
062E854E: 21fa and edx, edi
062E8550: 448b0cd0 mov r9d, dword ptr [rax + rdx*8]
062E8554: 4585c9 test r9d, r9d
062E8557: 7428 je 0x62e8581
062E8559: 4181f9a024a861 cmp r9d, 0x61a824a0
062E8560: 75e1 jne 0x62e8543
062E8562: 488d14d0 lea rdx, [rax + rdx*8]
062E8566: 4829c2 sub rdx, rax
062E8569: 48c1ea03 shr rdx, 3
062E856D: 39d6 cmp esi, edx
062E856F: 7410 je 0x62e8581
062E8571: 89d2 mov edx, edx
062E8573: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E8577: 7504 jne 0x62e857d
062E8579: ffc2 inc edx
062E857B: ebf0 jmp 0x62e856d
062E857D: 39f2 cmp edx, esi
062E857F: 7587 jne 0x62e8508
062E8581: 31c0 xor eax, eax
062E8583: 6641898652030000 mov word ptr [r14 + 0x352], ax
062E858B: 8b0577e50b08 mov eax, dword ptr [rip + 0x80be577]
062E8591: 85c0 test eax, eax
062E8593: 746f je 0x62e8604
062E8595: 488b1574e50b08 mov rdx, qword ptr [rip + 0x80be574]
062E859C: 8d78ff lea edi, [rax - 1]
062E859F: 89fe mov esi, edi
062E85A1: 81e676a494ea and esi, 0xea94a476
062E85A7: 448b04f2 mov r8d, dword ptr [rdx + rsi*8]
062E85AB: 4585c0 test r8d, r8d
062E85AE: 7454 je 0x62e8604
062E85B0: 4181f80acccb49 cmp r8d, 0x49cbcc0a
062E85B7: 7425 je 0x62e85de
062E85B9: 89ff mov edi, edi
062E85BB: 4c8d4208 lea r8, [rdx + 8]
062E85BF: 498d34f0 lea rsi, [r8 + rsi*8]
062E85C3: 4829d6 sub rsi, rdx
062E85C6: 48c1ee03 shr rsi, 3
062E85CA: 21fe and esi, edi
062E85CC: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E85D0: 4585c9 test r9d, r9d
062E85D3: 742f je 0x62e8604
062E85D5: 4181f90acccb49 cmp r9d, 0x49cbcc0a
062E85DC: 75e1 jne 0x62e85bf
062E85DE: 488d34f2 lea rsi, [rdx + rsi*8]
062E85E2: 4829d6 sub rsi, rdx
062E85E5: 48c1ee03 shr rsi, 3
062E85E9: 39f0 cmp eax, esi
062E85EB: 7417 je 0x62e8604
062E85ED: 89f6 mov esi, esi
062E85EF: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E85F3: 7504 jne 0x62e85f9
062E85F5: ffc6 inc esi
062E85F7: ebf0 jmp 0x62e85e9
062E85F9: 39c6 cmp esi, eax
062E85FB: 7407 je 0x62e8604
062E85FD: 0fb754f204 movzx edx, word ptr [rdx + rsi*8 + 4]
062E8602: eb78 jmp 0x62e867c
062E8604: 8b3d3ee50b08 mov edi, dword ptr [rip + 0x80be53e]
062E860A: 85ff test edi, edi
062E860C: 746c je 0x62e867a
062E860E: 488b153be50b08 mov rdx, qword ptr [rip + 0x80be53b]
062E8615: 448d47ff lea r8d, [rdi - 1]
062E8619: 4489c6 mov esi, r8d
062E861C: 81e676a494ea and esi, 0xea94a476
062E8622: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E8626: 4585c9 test r9d, r9d
062E8629: 744f je 0x62e867a
062E862B: 4181f90acccb49 cmp r9d, 0x49cbcc0a
062E8632: 7427 je 0x62e865b
062E8634: 4589c0 mov r8d, r8d
062E8637: 4c8d4a08 lea r9, [rdx + 8]
062E863B: 498d34f1 lea rsi, [r9 + rsi*8]
062E863F: 4829d6 sub rsi, rdx
062E8642: 48c1ee03 shr rsi, 3
062E8646: 4421c6 and esi, r8d
062E8649: 448b14f2 mov r10d, dword ptr [rdx + rsi*8]
062E864D: 4585d2 test r10d, r10d
062E8650: 7428 je 0x62e867a
062E8652: 4181fa0acccb49 cmp r10d, 0x49cbcc0a
062E8659: 75e0 jne 0x62e863b
062E865B: 488d34f2 lea rsi, [rdx + rsi*8]
062E865F: 4829d6 sub rsi, rdx
062E8662: 48c1ee03 shr rsi, 3
062E8666: 39f7 cmp edi, esi
062E8668: 7410 je 0x62e867a
062E866A: 89f6 mov esi, esi
062E866C: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E8670: 7504 jne 0x62e8676
062E8672: ffc6 inc esi
062E8674: ebf0 jmp 0x62e8666
062E8676: 39fe cmp esi, edi
062E8678: 7583 jne 0x62e85fd
062E867A: 31d2 xor edx, edx
062E867C: 6641899656030000 mov word ptr [r14 + 0x356], dx
062E8684: 85c0 test eax, eax
062E8686: 744d je 0x62e86d5
062E8688: 488b1581e40b08 mov rdx, qword ptr [rip + 0x80be481]
062E868F: 8d78ff lea edi, [rax - 1]
062E8692: 89fe mov esi, edi
062E8694: 81e6c4e343d7 and esi, 0xd743e3c4
062E869A: 448b04f2 mov r8d, dword ptr [rdx + rsi*8]
062E869E: 4181f871bd5181 cmp r8d, 0x8151bd71
062E86A5: 0f8487000000 je 0x62e8732
062E86AB: 4585c0 test r8d, r8d
062E86AE: 7425 je 0x62e86d5
062E86B0: 89ff mov edi, edi
062E86B2: 4c8d4208 lea r8, [rdx + 8]
062E86B6: 498d34f0 lea rsi, [r8 + rsi*8]
062E86BA: 4829d6 sub rsi, rdx
062E86BD: 48c1ee03 shr rsi, 3
062E86C1: 21fe and esi, edi
062E86C3: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E86C7: 4181f971bd5181 cmp r9d, 0x8151bd71
062E86CE: 7462 je 0x62e8732
062E86D0: 4585c9 test r9d, r9d
062E86D3: 75e1 jne 0x62e86b6
062E86D5: 8b3d6de40b08 mov edi, dword ptr [rip + 0x80be46d]
062E86DB: 85ff test edi, edi
062E86DD: 0f8494000000 je 0x62e8777
062E86E3: 488b1566e40b08 mov rdx, qword ptr [rip + 0x80be466]
062E86EA: 448d47ff lea r8d, [rdi - 1]
062E86EE: 4489c6 mov esi, r8d
062E86F1: 81e6c4e343d7 and esi, 0xd743e3c4
062E86F7: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E86FB: 4181f971bd5181 cmp r9d, 0x8151bd71
062E8702: 7454 je 0x62e8758
062E8704: 4585c9 test r9d, r9d
062E8707: 746e je 0x62e8777
062E8709: 4589c0 mov r8d, r8d
062E870C: 4c8d4a08 lea r9, [rdx + 8]
062E8710: 498d34f1 lea rsi, [r9 + rsi*8]
062E8714: 4829d6 sub rsi, rdx
062E8717: 48c1ee03 shr rsi, 3
062E871B: 4421c6 and esi, r8d
062E871E: 448b14f2 mov r10d, dword ptr [rdx + rsi*8]
062E8722: 4181fa71bd5181 cmp r10d, 0x8151bd71
062E8729: 742d je 0x62e8758
062E872B: 4585d2 test r10d, r10d
062E872E: 75e0 jne 0x62e8710
062E8730: eb45 jmp 0x62e8777
062E8732: 488d34f2 lea rsi, [rdx + rsi*8]
062E8736: 4829d6 sub rsi, rdx
062E8739: 48c1ee03 shr rsi, 3
062E873D: 39f0 cmp eax, esi
062E873F: 7494 je 0x62e86d5
062E8741: 89f6 mov esi, esi
062E8743: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E8747: 7504 jne 0x62e874d
062E8749: ffc6 inc esi
062E874B: ebf0 jmp 0x62e873d
062E874D: 39c6 cmp esi, eax
062E874F: 7484 je 0x62e86d5
062E8751: 0fb754f204 movzx edx, word ptr [rdx + rsi*8 + 4]
062E8756: eb21 jmp 0x62e8779
062E8758: 488d34f2 lea rsi, [rdx + rsi*8]
062E875C: 4829d6 sub rsi, rdx
062E875F: 48c1ee03 shr rsi, 3
062E8763: 39f7 cmp edi, esi
062E8765: 7410 je 0x62e8777
062E8767: 89f6 mov esi, esi
062E8769: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E876D: 7504 jne 0x62e8773
062E876F: ffc6 inc esi
062E8771: ebf0 jmp 0x62e8763
062E8773: 39fe cmp esi, edi
062E8775: 75da jne 0x62e8751
062E8777: 31d2 xor edx, edx
062E8779: 6641899654030000 mov word ptr [r14 + 0x354], dx
062E8781: 85c9 test ecx, ecx
062E8783: 746f je 0x62e87f4
062E8785: 488b1574e30b08 mov rdx, qword ptr [rip + 0x80be374]
062E878C: 8d79ff lea edi, [rcx - 1]
062E878F: 89fe mov esi, edi
062E8791: 81e676952084 and esi, 0x84209576
062E8797: 448b04f2 mov r8d, dword ptr [rdx + rsi*8]
062E879B: 4585c0 test r8d, r8d
062E879E: 7454 je 0x62e87f4
062E87A0: 4181f82322e53a cmp r8d, 0x3ae52223
062E87A7: 7425 je 0x62e87ce
062E87A9: 89ff mov edi, edi
062E87AB: 4c8d4208 lea r8, [rdx + 8]
062E87AF: 498d34f0 lea rsi, [r8 + rsi*8]
062E87B3: 4829d6 sub rsi, rdx
062E87B6: 48c1ee03 shr rsi, 3
062E87BA: 21fe and esi, edi
062E87BC: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E87C0: 4585c9 test r9d, r9d
062E87C3: 742f je 0x62e87f4
062E87C5: 4181f92322e53a cmp r9d, 0x3ae52223
062E87CC: 75e1 jne 0x62e87af
062E87CE: 488d34f2 lea rsi, [rdx + rsi*8]
062E87D2: 4829d6 sub rsi, rdx
062E87D5: 48c1ee03 shr rsi, 3
062E87D9: 39f1 cmp ecx, esi
062E87DB: 7417 je 0x62e87f4
062E87DD: 89f6 mov esi, esi
062E87DF: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E87E3: 7504 jne 0x62e87e9
062E87E5: ffc6 inc esi
062E87E7: ebf0 jmp 0x62e87d9
062E87E9: 39ce cmp esi, ecx
062E87EB: 7407 je 0x62e87f4
062E87ED: 0fb754f204 movzx edx, word ptr [rdx + rsi*8 + 4]
062E87F2: eb78 jmp 0x62e886c
062E87F4: 8b3d3ee30b08 mov edi, dword ptr [rip + 0x80be33e]
062E87FA: 85ff test edi, edi
062E87FC: 746c je 0x62e886a
062E87FE: 488b153be30b08 mov rdx, qword ptr [rip + 0x80be33b]
062E8805: 448d47ff lea r8d, [rdi - 1]
062E8809: 4489c6 mov esi, r8d
062E880C: 81e676952084 and esi, 0x84209576
062E8812: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E8816: 4585c9 test r9d, r9d
062E8819: 744f je 0x62e886a
062E881B: 4181f92322e53a cmp r9d, 0x3ae52223
062E8822: 7427 je 0x62e884b
062E8824: 4589c0 mov r8d, r8d
062E8827: 4c8d4a08 lea r9, [rdx + 8]
062E882B: 498d34f1 lea rsi, [r9 + rsi*8]
062E882F: 4829d6 sub rsi, rdx
062E8832: 48c1ee03 shr rsi, 3
062E8836: 4421c6 and esi, r8d
062E8839: 448b14f2 mov r10d, dword ptr [rdx + rsi*8]
062E883D: 4585d2 test r10d, r10d
062E8840: 7428 je 0x62e886a
062E8842: 4181fa2322e53a cmp r10d, 0x3ae52223
062E8849: 75e0 jne 0x62e882b
062E884B: 488d34f2 lea rsi, [rdx + rsi*8]
062E884F: 4829d6 sub rsi, rdx
062E8852: 48c1ee03 shr rsi, 3
062E8856: 39f7 cmp edi, esi
062E8858: 7410 je 0x62e886a
062E885A: 89f6 mov esi, esi
062E885C: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E8860: 7504 jne 0x62e8866
062E8862: ffc6 inc esi
062E8864: ebf0 jmp 0x62e8856
062E8866: 39fe cmp esi, edi
062E8868: 7583 jne 0x62e87ed
062E886A: 31d2 xor edx, edx
062E886C: 6641899658030000 mov word ptr [r14 + 0x358], dx
062E8874: 85c9 test ecx, ecx
062E8876: 746f je 0x62e88e7
062E8878: 488b1581e20b08 mov rdx, qword ptr [rip + 0x80be281]
062E887F: 8d79ff lea edi, [rcx - 1]
062E8882: 89fe mov esi, edi
062E8884: 81e6be687c67 and esi, 0x677c68be
062E888A: 448b04f2 mov r8d, dword ptr [rdx + rsi*8]
062E888E: 4585c0 test r8d, r8d
062E8891: 7454 je 0x62e88e7
062E8893: 4181f8f43dac65 cmp r8d, 0x65ac3df4
062E889A: 7425 je 0x62e88c1
062E889C: 89ff mov edi, edi
062E889E: 4c8d4208 lea r8, [rdx + 8]
062E88A2: 498d34f0 lea rsi, [r8 + rsi*8]
062E88A6: 4829d6 sub rsi, rdx
062E88A9: 48c1ee03 shr rsi, 3
062E88AD: 21fe and esi, edi
062E88AF: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E88B3: 4585c9 test r9d, r9d
062E88B6: 742f je 0x62e88e7
062E88B8: 4181f9f43dac65 cmp r9d, 0x65ac3df4
062E88BF: 75e1 jne 0x62e88a2
062E88C1: 488d34f2 lea rsi, [rdx + rsi*8]
062E88C5: 4829d6 sub rsi, rdx
062E88C8: 48c1ee03 shr rsi, 3
062E88CC: 39f1 cmp ecx, esi
062E88CE: 7417 je 0x62e88e7
062E88D0: 89f6 mov esi, esi
062E88D2: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E88D6: 7504 jne 0x62e88dc
062E88D8: ffc6 inc esi
062E88DA: ebf0 jmp 0x62e88cc
062E88DC: 39ce cmp esi, ecx
062E88DE: 7407 je 0x62e88e7
062E88E0: 0fb74cf204 movzx ecx, word ptr [rdx + rsi*8 + 4]
062E88E5: eb74 jmp 0x62e895b
062E88E7: 8b0d4be20b08 mov ecx, dword ptr [rip + 0x80be24b]
062E88ED: 85c9 test ecx, ecx
062E88EF: 7468 je 0x62e8959
062E88F1: 488b1548e20b08 mov rdx, qword ptr [rip + 0x80be248]
062E88F8: 8d79ff lea edi, [rcx - 1]
062E88FB: 89fe mov esi, edi
062E88FD: 81e6be687c67 and esi, 0x677c68be
062E8903: 448b04f2 mov r8d, dword ptr [rdx + rsi*8]
062E8907: 4585c0 test r8d, r8d
062E890A: 744d je 0x62e8959
062E890C: 4181f8f43dac65 cmp r8d, 0x65ac3df4
062E8913: 7425 je 0x62e893a
062E8915: 89ff mov edi, edi
062E8917: 4c8d4208 lea r8, [rdx + 8]
062E891B: 498d34f0 lea rsi, [r8 + rsi*8]
062E891F: 4829d6 sub rsi, rdx
062E8922: 48c1ee03 shr rsi, 3
062E8926: 21fe and esi, edi
062E8928: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E892C: 4585c9 test r9d, r9d
062E892F: 7428 je 0x62e8959
062E8931: 4181f9f43dac65 cmp r9d, 0x65ac3df4
062E8938: 75e1 jne 0x62e891b
062E893A: 488d34f2 lea rsi, [rdx + rsi*8]
062E893E: 4829d6 sub rsi, rdx
062E8941: 48c1ee03 shr rsi, 3
062E8945: 39f1 cmp ecx, esi
062E8947: 7410 je 0x62e8959
062E8949: 89f6 mov esi, esi
062E894B: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E894F: 7504 jne 0x62e8955
062E8951: ffc6 inc esi
062E8953: ebf0 jmp 0x62e8945
062E8955: 39ce cmp esi, ecx
062E8957: 7587 jne 0x62e88e0
062E8959: 31c9 xor ecx, ecx
062E895B: 6641898e5c030000 mov word ptr [r14 + 0x35c], cx
062E8963: 85c0 test eax, eax
062E8965: 744a je 0x62e89b1
062E8967: 488b0da2e10b08 mov rcx, qword ptr [rip + 0x80be1a2]
062E896E: 8d70ff lea esi, [rax - 1]
062E8971: 89f2 mov edx, esi
062E8973: 81e24a0ec5e5 and edx, 0xe5c50e4a
062E8979: 8b3cd1 mov edi, dword ptr [rcx + rdx*8]
062E897C: 81ff38374e97 cmp edi, 0x974e3738
062E8982: 0f8482000000 je 0x62e8a0a
062E8988: 85ff test edi, edi
062E898A: 7425 je 0x62e89b1
062E898C: 89f6 mov esi, esi
062E898E: 488d7908 lea rdi, [rcx + 8]
062E8992: 488d14d7 lea rdx, [rdi + rdx*8]
062E8996: 4829ca sub rdx, rcx
062E8999: 48c1ea03 shr rdx, 3
062E899D: 21f2 and edx, esi
062E899F: 448b04d1 mov r8d, dword ptr [rcx + rdx*8]
062E89A3: 4181f838374e97 cmp r8d, 0x974e3738
062E89AA: 745e je 0x62e8a0a
062E89AC: 4585c0 test r8d, r8d
062E89AF: 75e1 jne 0x62e8992
062E89B1: 8b3591e10b08 mov esi, dword ptr [rip + 0x80be191]
062E89B7: 85f6 test esi, esi
062E89B9: 0f8490000000 je 0x62e8a4f
062E89BF: 488b0d8ae10b08 mov rcx, qword ptr [rip + 0x80be18a]
062E89C6: 8d7eff lea edi, [rsi - 1]
062E89C9: 89fa mov edx, edi
062E89CB: 81e24a0ec5e5 and edx, 0xe5c50e4a
062E89D1: 448b04d1 mov r8d, dword ptr [rcx + rdx*8]
062E89D5: 4181f838374e97 cmp r8d, 0x974e3738
062E89DC: 7452 je 0x62e8a30
062E89DE: 4585c0 test r8d, r8d
062E89E1: 746c je 0x62e8a4f
062E89E3: 89ff mov edi, edi
062E89E5: 4c8d4108 lea r8, [rcx + 8]
062E89E9: 498d14d0 lea rdx, [r8 + rdx*8]
062E89ED: 4829ca sub rdx, rcx
062E89F0: 48c1ea03 shr rdx, 3
062E89F4: 21fa and edx, edi
062E89F6: 448b0cd1 mov r9d, dword ptr [rcx + rdx*8]
062E89FA: 4181f938374e97 cmp r9d, 0x974e3738
062E8A01: 742d je 0x62e8a30
062E8A03: 4585c9 test r9d, r9d
062E8A06: 75e1 jne 0x62e89e9
062E8A08: eb45 jmp 0x62e8a4f
062E8A0A: 488d14d1 lea rdx, [rcx + rdx*8]
062E8A0E: 4829ca sub rdx, rcx
062E8A11: 48c1ea03 shr rdx, 3
062E8A15: 39d0 cmp eax, edx
062E8A17: 7498 je 0x62e89b1
062E8A19: 89d2 mov edx, edx
062E8A1B: 833cd100 cmp dword ptr [rcx + rdx*8], 0
062E8A1F: 7504 jne 0x62e8a25
062E8A21: ffc2 inc edx
062E8A23: ebf0 jmp 0x62e8a15
062E8A25: 39c2 cmp edx, eax
062E8A27: 7488 je 0x62e89b1
062E8A29: 0fb74cd104 movzx ecx, word ptr [rcx + rdx*8 + 4]
062E8A2E: eb21 jmp 0x62e8a51
062E8A30: 488d14d1 lea rdx, [rcx + rdx*8]
062E8A34: 4829ca sub rdx, rcx
062E8A37: 48c1ea03 shr rdx, 3
062E8A3B: 39d6 cmp esi, edx
062E8A3D: 7410 je 0x62e8a4f
062E8A3F: 89d2 mov edx, edx
062E8A41: 833cd100 cmp dword ptr [rcx + rdx*8], 0
062E8A45: 7504 jne 0x62e8a4b
062E8A47: ffc2 inc edx
062E8A49: ebf0 jmp 0x62e8a3b
062E8A4B: 39f2 cmp edx, esi
062E8A4D: 75da jne 0x62e8a29
062E8A4F: 31c9 xor ecx, ecx
062E8A51: 6641898e5a030000 mov word ptr [r14 + 0x35a], cx
062E8A59: 8b0d99e00b08 mov ecx, dword ptr [rip + 0x80be099]
062E8A5F: 85c9 test ecx, ecx
062E8A61: 744d je 0x62e8ab0
062E8A63: 488b1596e00b08 mov rdx, qword ptr [rip + 0x80be096]
062E8A6A: 8d79ff lea edi, [rcx - 1]
062E8A6D: 89fe mov esi, edi
062E8A6F: 81e6dc7716ce and esi, 0xce1677dc
062E8A75: 448b04f2 mov r8d, dword ptr [rdx + rsi*8]
062E8A79: 4181f8263865fb cmp r8d, 0xfb653826
062E8A80: 0f8487000000 je 0x62e8b0d
062E8A86: 4585c0 test r8d, r8d
062E8A89: 7425 je 0x62e8ab0
062E8A8B: 89ff mov edi, edi
062E8A8D: 4c8d4208 lea r8, [rdx + 8]
062E8A91: 498d34f0 lea rsi, [r8 + rsi*8]
062E8A95: 4829d6 sub rsi, rdx
062E8A98: 48c1ee03 shr rsi, 3
062E8A9C: 21fe and esi, edi
062E8A9E: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E8AA2: 4181f9263865fb cmp r9d, 0xfb653826
062E8AA9: 7462 je 0x62e8b0d
062E8AAB: 4585c9 test r9d, r9d
062E8AAE: 75e1 jne 0x62e8a91
062E8AB0: 8b3d82e00b08 mov edi, dword ptr [rip + 0x80be082]
062E8AB6: 85ff test edi, edi
062E8AB8: 0f8494000000 je 0x62e8b52
062E8ABE: 488b157be00b08 mov rdx, qword ptr [rip + 0x80be07b]
062E8AC5: 448d47ff lea r8d, [rdi - 1]
062E8AC9: 4489c6 mov esi, r8d
062E8ACC: 81e6dc7716ce and esi, 0xce1677dc
062E8AD2: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E8AD6: 4181f9263865fb cmp r9d, 0xfb653826
062E8ADD: 7454 je 0x62e8b33
062E8ADF: 4585c9 test r9d, r9d
062E8AE2: 746e je 0x62e8b52
062E8AE4: 4589c0 mov r8d, r8d
062E8AE7: 4c8d4a08 lea r9, [rdx + 8]
062E8AEB: 498d34f1 lea rsi, [r9 + rsi*8]
062E8AEF: 4829d6 sub rsi, rdx
062E8AF2: 48c1ee03 shr rsi, 3
062E8AF6: 4421c6 and esi, r8d
062E8AF9: 448b14f2 mov r10d, dword ptr [rdx + rsi*8]
062E8AFD: 4181fa263865fb cmp r10d, 0xfb653826
062E8B04: 742d je 0x62e8b33
062E8B06: 4585d2 test r10d, r10d
062E8B09: 75e0 jne 0x62e8aeb
062E8B0B: eb45 jmp 0x62e8b52
062E8B0D: 488d34f2 lea rsi, [rdx + rsi*8]
062E8B11: 4829d6 sub rsi, rdx
062E8B14: 48c1ee03 shr rsi, 3
062E8B18: 39f1 cmp ecx, esi
062E8B1A: 7494 je 0x62e8ab0
062E8B1C: 89f6 mov esi, esi
062E8B1E: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E8B22: 7504 jne 0x62e8b28
062E8B24: ffc6 inc esi
062E8B26: ebf0 jmp 0x62e8b18
062E8B28: 39ce cmp esi, ecx
062E8B2A: 7484 je 0x62e8ab0
062E8B2C: 0fb754f204 movzx edx, word ptr [rdx + rsi*8 + 4]
062E8B31: eb21 jmp 0x62e8b54
062E8B33: 488d34f2 lea rsi, [rdx + rsi*8]
062E8B37: 4829d6 sub rsi, rdx
062E8B3A: 48c1ee03 shr rsi, 3
062E8B3E: 39f7 cmp edi, esi
062E8B40: 7410 je 0x62e8b52
062E8B42: 89f6 mov esi, esi
062E8B44: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E8B48: 7504 jne 0x62e8b4e
062E8B4A: ffc6 inc esi
062E8B4C: ebf0 jmp 0x62e8b3e
062E8B4E: 39fe cmp esi, edi
062E8B50: 75da jne 0x62e8b2c
062E8B52: 31d2 xor edx, edx
062E8B54: 664189965e030000 mov word ptr [r14 + 0x35e], dx
062E8B5C: 85c0 test eax, eax
062E8B5E: 744d je 0x62e8bad
062E8B60: 488b15a9df0b08 mov rdx, qword ptr [rip + 0x80bdfa9]
062E8B67: 8d78ff lea edi, [rax - 1]
062E8B6A: 89fe mov esi, edi
062E8B6C: 81e6b538f96e and esi, 0x6ef938b5
062E8B72: 448b04f2 mov r8d, dword ptr [rdx + rsi*8]
062E8B76: 4181f8f4302294 cmp r8d, 0x942230f4
062E8B7D: 0f8487000000 je 0x62e8c0a
062E8B83: 4585c0 test r8d, r8d
062E8B86: 7425 je 0x62e8bad
062E8B88: 89ff mov edi, edi
062E8B8A: 4c8d4208 lea r8, [rdx + 8]
062E8B8E: 498d34f0 lea rsi, [r8 + rsi*8]
062E8B92: 4829d6 sub rsi, rdx
062E8B95: 48c1ee03 shr rsi, 3
062E8B99: 21fe and esi, edi
062E8B9B: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E8B9F: 4181f9f4302294 cmp r9d, 0x942230f4
062E8BA6: 7462 je 0x62e8c0a
062E8BA8: 4585c9 test r9d, r9d
062E8BAB: 75e1 jne 0x62e8b8e
062E8BAD: 8b3d95df0b08 mov edi, dword ptr [rip + 0x80bdf95]
062E8BB3: 85ff test edi, edi
062E8BB5: 0f8494000000 je 0x62e8c4f
062E8BBB: 488b158edf0b08 mov rdx, qword ptr [rip + 0x80bdf8e]
062E8BC2: 448d47ff lea r8d, [rdi - 1]
062E8BC6: 4489c6 mov esi, r8d
062E8BC9: 81e6b538f96e and esi, 0x6ef938b5
062E8BCF: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E8BD3: 4181f9f4302294 cmp r9d, 0x942230f4
062E8BDA: 7454 je 0x62e8c30
062E8BDC: 4585c9 test r9d, r9d
062E8BDF: 746e je 0x62e8c4f
062E8BE1: 4589c0 mov r8d, r8d
062E8BE4: 4c8d4a08 lea r9, [rdx + 8]
062E8BE8: 498d34f1 lea rsi, [r9 + rsi*8]
062E8BEC: 4829d6 sub rsi, rdx
062E8BEF: 48c1ee03 shr rsi, 3
062E8BF3: 4421c6 and esi, r8d
062E8BF6: 448b14f2 mov r10d, dword ptr [rdx + rsi*8]
062E8BFA: 4181faf4302294 cmp r10d, 0x942230f4
062E8C01: 742d je 0x62e8c30
062E8C03: 4585d2 test r10d, r10d
062E8C06: 75e0 jne 0x62e8be8
062E8C08: eb45 jmp 0x62e8c4f
062E8C0A: 488d34f2 lea rsi, [rdx + rsi*8]
062E8C0E: 4829d6 sub rsi, rdx
062E8C11: 48c1ee03 shr rsi, 3
062E8C15: 39f0 cmp eax, esi
062E8C17: 7494 je 0x62e8bad
062E8C19: 89f6 mov esi, esi
062E8C1B: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E8C1F: 7504 jne 0x62e8c25
062E8C21: ffc6 inc esi
062E8C23: ebf0 jmp 0x62e8c15
062E8C25: 39c6 cmp esi, eax
062E8C27: 7484 je 0x62e8bad
062E8C29: 0fb754f204 movzx edx, word ptr [rdx + rsi*8 + 4]
062E8C2E: eb21 jmp 0x62e8c51
062E8C30: 488d34f2 lea rsi, [rdx + rsi*8]
062E8C34: 4829d6 sub rsi, rdx
062E8C37: 48c1ee03 shr rsi, 3
062E8C3B: 39f7 cmp edi, esi
062E8C3D: 7410 je 0x62e8c4f
062E8C3F: 89f6 mov esi, esi
062E8C41: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E8C45: 7504 jne 0x62e8c4b
062E8C47: ffc6 inc esi
062E8C49: ebf0 jmp 0x62e8c3b
062E8C4B: 39fe cmp esi, edi
062E8C4D: 75da jne 0x62e8c29
062E8C4F: 31d2 xor edx, edx
062E8C51: 6641899660030000 mov word ptr [r14 + 0x360], dx
062E8C59: 85c9 test ecx, ecx
062E8C5B: 744d je 0x62e8caa
062E8C5D: 488b159cde0b08 mov rdx, qword ptr [rip + 0x80bde9c]
062E8C64: 8d79ff lea edi, [rcx - 1]
062E8C67: 89fe mov esi, edi
062E8C69: 81e612c33a73 and esi, 0x733ac312
062E8C6F: 448b04f2 mov r8d, dword ptr [rdx + rsi*8]
062E8C73: 4181f8ef102bb4 cmp r8d, 0xb42b10ef
062E8C7A: 0f8487000000 je 0x62e8d07
062E8C80: 4585c0 test r8d, r8d
062E8C83: 7425 je 0x62e8caa
062E8C85: 89ff mov edi, edi
062E8C87: 4c8d4208 lea r8, [rdx + 8]
062E8C8B: 498d34f0 lea rsi, [r8 + rsi*8]
062E8C8F: 4829d6 sub rsi, rdx
062E8C92: 48c1ee03 shr rsi, 3
062E8C96: 21fe and esi, edi
062E8C98: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E8C9C: 4181f9ef102bb4 cmp r9d, 0xb42b10ef
062E8CA3: 7462 je 0x62e8d07
062E8CA5: 4585c9 test r9d, r9d
062E8CA8: 75e1 jne 0x62e8c8b
062E8CAA: 8b3d88de0b08 mov edi, dword ptr [rip + 0x80bde88]
062E8CB0: 85ff test edi, edi
062E8CB2: 0f8494000000 je 0x62e8d4c
062E8CB8: 488b1581de0b08 mov rdx, qword ptr [rip + 0x80bde81]
062E8CBF: 448d47ff lea r8d, [rdi - 1]
062E8CC3: 4489c6 mov esi, r8d
062E8CC6: 81e612c33a73 and esi, 0x733ac312
062E8CCC: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E8CD0: 4181f9ef102bb4 cmp r9d, 0xb42b10ef
062E8CD7: 7454 je 0x62e8d2d
062E8CD9: 4585c9 test r9d, r9d
062E8CDC: 746e je 0x62e8d4c
062E8CDE: 4589c0 mov r8d, r8d
062E8CE1: 4c8d4a08 lea r9, [rdx + 8]
062E8CE5: 498d34f1 lea rsi, [r9 + rsi*8]
062E8CE9: 4829d6 sub rsi, rdx
062E8CEC: 48c1ee03 shr rsi, 3
062E8CF0: 4421c6 and esi, r8d
062E8CF3: 448b14f2 mov r10d, dword ptr [rdx + rsi*8]
062E8CF7: 4181faef102bb4 cmp r10d, 0xb42b10ef
062E8CFE: 742d je 0x62e8d2d
062E8D00: 4585d2 test r10d, r10d
062E8D03: 75e0 jne 0x62e8ce5
062E8D05: eb45 jmp 0x62e8d4c
062E8D07: 488d34f2 lea rsi, [rdx + rsi*8]
062E8D0B: 4829d6 sub rsi, rdx
062E8D0E: 48c1ee03 shr rsi, 3
062E8D12: 39f1 cmp ecx, esi
062E8D14: 7494 je 0x62e8caa
062E8D16: 89f6 mov esi, esi
062E8D18: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E8D1C: 7504 jne 0x62e8d22
062E8D1E: ffc6 inc esi
062E8D20: ebf0 jmp 0x62e8d12
062E8D22: 39ce cmp esi, ecx
062E8D24: 7484 je 0x62e8caa
062E8D26: 0fb754f204 movzx edx, word ptr [rdx + rsi*8 + 4]
062E8D2B: eb21 jmp 0x62e8d4e
062E8D2D: 488d34f2 lea rsi, [rdx + rsi*8]
062E8D31: 4829d6 sub rsi, rdx
062E8D34: 48c1ee03 shr rsi, 3
062E8D38: 39f7 cmp edi, esi
062E8D3A: 7410 je 0x62e8d4c
062E8D3C: 89f6 mov esi, esi
062E8D3E: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E8D42: 7504 jne 0x62e8d48
062E8D44: ffc6 inc esi
062E8D46: ebf0 jmp 0x62e8d38
062E8D48: 39fe cmp esi, edi
062E8D4A: 75da jne 0x62e8d26
062E8D4C: 31d2 xor edx, edx
062E8D4E: 6641899662030000 mov word ptr [r14 + 0x362], dx
062E8D56: 85c0 test eax, eax
062E8D58: 746f je 0x62e8dc9
062E8D5A: 488b15afdd0b08 mov rdx, qword ptr [rip + 0x80bddaf]
062E8D61: 8d78ff lea edi, [rax - 1]
062E8D64: 89fe mov esi, edi
062E8D66: 81e637fde15d and esi, 0x5de1fd37
062E8D6C: 448b04f2 mov r8d, dword ptr [rdx + rsi*8]
062E8D70: 4585c0 test r8d, r8d
062E8D73: 7454 je 0x62e8dc9
062E8D75: 4181f8092ec20e cmp r8d, 0xec22e09
062E8D7C: 7425 je 0x62e8da3
062E8D7E: 89ff mov edi, edi
062E8D80: 4c8d4208 lea r8, [rdx + 8]
062E8D84: 498d34f0 lea rsi, [r8 + rsi*8]
062E8D88: 4829d6 sub rsi, rdx
062E8D8B: 48c1ee03 shr rsi, 3
062E8D8F: 21fe and esi, edi
062E8D91: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E8D95: 4585c9 test r9d, r9d
062E8D98: 742f je 0x62e8dc9
062E8D9A: 4181f9092ec20e cmp r9d, 0xec22e09
062E8DA1: 75e1 jne 0x62e8d84
062E8DA3: 488d34f2 lea rsi, [rdx + rsi*8]
062E8DA7: 4829d6 sub rsi, rdx
062E8DAA: 48c1ee03 shr rsi, 3
062E8DAE: 39f0 cmp eax, esi
062E8DB0: 7417 je 0x62e8dc9
062E8DB2: 89f6 mov esi, esi
062E8DB4: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E8DB8: 7504 jne 0x62e8dbe
062E8DBA: ffc6 inc esi
062E8DBC: ebf0 jmp 0x62e8dae
062E8DBE: 39c6 cmp esi, eax
062E8DC0: 7407 je 0x62e8dc9
062E8DC2: 0fb744f204 movzx eax, word ptr [rdx + rsi*8 + 4]
062E8DC7: eb74 jmp 0x62e8e3d
062E8DC9: 8b0579dd0b08 mov eax, dword ptr [rip + 0x80bdd79]
062E8DCF: 85c0 test eax, eax
062E8DD1: 7468 je 0x62e8e3b
062E8DD3: 488b1576dd0b08 mov rdx, qword ptr [rip + 0x80bdd76]
062E8DDA: 8d78ff lea edi, [rax - 1]
062E8DDD: 89fe mov esi, edi
062E8DDF: 81e637fde15d and esi, 0x5de1fd37
062E8DE5: 448b04f2 mov r8d, dword ptr [rdx + rsi*8]
062E8DE9: 4585c0 test r8d, r8d
062E8DEC: 744d je 0x62e8e3b
062E8DEE: 4181f8092ec20e cmp r8d, 0xec22e09
062E8DF5: 7425 je 0x62e8e1c
062E8DF7: 89ff mov edi, edi
062E8DF9: 4c8d4208 lea r8, [rdx + 8]
062E8DFD: 498d34f0 lea rsi, [r8 + rsi*8]
062E8E01: 4829d6 sub rsi, rdx
062E8E04: 48c1ee03 shr rsi, 3
062E8E08: 21fe and esi, edi
062E8E0A: 448b0cf2 mov r9d, dword ptr [rdx + rsi*8]
062E8E0E: 4585c9 test r9d, r9d
062E8E11: 7428 je 0x62e8e3b
062E8E13: 4181f9092ec20e cmp r9d, 0xec22e09
062E8E1A: 75e1 jne 0x62e8dfd
062E8E1C: 488d34f2 lea rsi, [rdx + rsi*8]
062E8E20: 4829d6 sub rsi, rdx
062E8E23: 48c1ee03 shr rsi, 3
062E8E27: 39f0 cmp eax, esi
062E8E29: 7410 je 0x62e8e3b
062E8E2B: 89f6 mov esi, esi
062E8E2D: 833cf200 cmp dword ptr [rdx + rsi*8], 0
062E8E31: 7504 jne 0x62e8e37
062E8E33: ffc6 inc esi
062E8E35: ebf0 jmp 0x62e8e27
062E8E37: 39c6 cmp esi, eax
062E8E39: 7587 jne 0x62e8dc2
062E8E3B: 31c0 xor eax, eax
062E8E3D: 6641898664030000 mov word ptr [r14 + 0x364], ax
062E8E45: 85c9 test ecx, ecx
062E8E47: 744a je 0x62e8e93
062E8E49: 488b05b0dc0b08 mov rax, qword ptr [rip + 0x80bdcb0]
062E8E50: 8d71ff lea esi, [rcx - 1]
062E8E53: 89f2 mov edx, esi
062E8E55: 81e2bc54118b and edx, 0x8b1154bc
062E8E5B: 8b3cd0 mov edi, dword ptr [rax + rdx*8]
062E8E5E: 81ff233d7284 cmp edi, 0x84723d23
062E8E64: 0f8482000000 je 0x62e8eec
062E8E6A: 85ff test edi, edi
062E8E6C: 7425 je 0x62e8e93
062E8E6E: 89f6 mov esi, esi
062E8E70: 488d7808 lea rdi, [rax + 8]
062E8E74: 488d14d7 lea rdx, [rdi + rdx*8]
062E8E78: 4829c2 sub rdx, rax
062E8E7B: 48c1ea03 shr rdx, 3
062E8E7F: 21f2 and edx, esi
062E8E81: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E8E85: 4181f8233d7284 cmp r8d, 0x84723d23
062E8E8C: 745e je 0x62e8eec
062E8E8E: 4585c0 test r8d, r8d
062E8E91: 75e1 jne 0x62e8e74
062E8E93: 8b359fdc0b08 mov esi, dword ptr [rip + 0x80bdc9f]
062E8E99: 85f6 test esi, esi
062E8E9B: 0f8490000000 je 0x62e8f31
062E8EA1: 488b0598dc0b08 mov rax, qword ptr [rip + 0x80bdc98]
062E8EA8: 8d7eff lea edi, [rsi - 1]
062E8EAB: 89fa mov edx, edi
062E8EAD: 81e2bc54118b and edx, 0x8b1154bc
062E8EB3: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E8EB7: 4181f8233d7284 cmp r8d, 0x84723d23
062E8EBE: 7452 je 0x62e8f12
062E8EC0: 4585c0 test r8d, r8d
062E8EC3: 746c je 0x62e8f31
062E8EC5: 89ff mov edi, edi
062E8EC7: 4c8d4008 lea r8, [rax + 8]
062E8ECB: 498d14d0 lea rdx, [r8 + rdx*8]
062E8ECF: 4829c2 sub rdx, rax
062E8ED2: 48c1ea03 shr rdx, 3
062E8ED6: 21fa and edx, edi
062E8ED8: 448b0cd0 mov r9d, dword ptr [rax + rdx*8]
062E8EDC: 4181f9233d7284 cmp r9d, 0x84723d23
062E8EE3: 742d je 0x62e8f12
062E8EE5: 4585c9 test r9d, r9d
062E8EE8: 75e1 jne 0x62e8ecb
062E8EEA: eb45 jmp 0x62e8f31
062E8EEC: 488d14d0 lea rdx, [rax + rdx*8]
062E8EF0: 4829c2 sub rdx, rax
062E8EF3: 48c1ea03 shr rdx, 3
062E8EF7: 39d1 cmp ecx, edx
062E8EF9: 7498 je 0x62e8e93
062E8EFB: 89d2 mov edx, edx
062E8EFD: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E8F01: 7504 jne 0x62e8f07
062E8F03: ffc2 inc edx
062E8F05: ebf0 jmp 0x62e8ef7
062E8F07: 39ca cmp edx, ecx
062E8F09: 7488 je 0x62e8e93
062E8F0B: 0fb744d004 movzx eax, word ptr [rax + rdx*8 + 4]
062E8F10: eb21 jmp 0x62e8f33
062E8F12: 488d14d0 lea rdx, [rax + rdx*8]
062E8F16: 4829c2 sub rdx, rax
062E8F19: 48c1ea03 shr rdx, 3
062E8F1D: 39d6 cmp esi, edx
062E8F1F: 7410 je 0x62e8f31
062E8F21: 89d2 mov edx, edx
062E8F23: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E8F27: 7504 jne 0x62e8f2d
062E8F29: ffc2 inc edx
062E8F2B: ebf0 jmp 0x62e8f1d
062E8F2D: 39f2 cmp edx, esi
062E8F2F: 75da jne 0x62e8f0b
062E8F31: 31c0 xor eax, eax
062E8F33: 6641898666030000 mov word ptr [r14 + 0x366], ax
062E8F3B: 8b15e7db0b08 mov edx, dword ptr [rip + 0x80bdbe7]
062E8F41: 85d2 test edx, edx
062E8F43: 744d je 0x62e8f92
062E8F45: 488b05e4db0b08 mov rax, qword ptr [rip + 0x80bdbe4]
062E8F4C: 8d7aff lea edi, [rdx - 1]
062E8F4F: 89fe mov esi, edi
062E8F51: 81e6cae48d2f and esi, 0x2f8de4ca
062E8F57: 448b04f0 mov r8d, dword ptr [rax + rsi*8]
062E8F5B: 4181f892dcebe4 cmp r8d, 0xe4ebdc92
062E8F62: 0f8483000000 je 0x62e8feb
062E8F68: 4585c0 test r8d, r8d
062E8F6B: 7425 je 0x62e8f92
062E8F6D: 89ff mov edi, edi
062E8F6F: 4c8d4008 lea r8, [rax + 8]
062E8F73: 498d34f0 lea rsi, [r8 + rsi*8]
062E8F77: 4829c6 sub rsi, rax
062E8F7A: 48c1ee03 shr rsi, 3
062E8F7E: 21fe and esi, edi
062E8F80: 448b0cf0 mov r9d, dword ptr [rax + rsi*8]
062E8F84: 4181f992dcebe4 cmp r9d, 0xe4ebdc92
062E8F8B: 745e je 0x62e8feb
062E8F8D: 4585c9 test r9d, r9d
062E8F90: 75e1 jne 0x62e8f73
062E8F92: 8b15d0db0b08 mov edx, dword ptr [rip + 0x80bdbd0]
062E8F98: 85d2 test edx, edx
062E8F9A: 0f8490000000 je 0x62e9030
062E8FA0: 488b05c9db0b08 mov rax, qword ptr [rip + 0x80bdbc9]
062E8FA7: 8d7aff lea edi, [rdx - 1]
062E8FAA: 89fe mov esi, edi
062E8FAC: 81e6cae48d2f and esi, 0x2f8de4ca
062E8FB2: 448b04f0 mov r8d, dword ptr [rax + rsi*8]
062E8FB6: 4181f892dcebe4 cmp r8d, 0xe4ebdc92
062E8FBD: 7452 je 0x62e9011
062E8FBF: 4585c0 test r8d, r8d
062E8FC2: 746c je 0x62e9030
062E8FC4: 89ff mov edi, edi
062E8FC6: 4c8d4008 lea r8, [rax + 8]
062E8FCA: 498d34f0 lea rsi, [r8 + rsi*8]
062E8FCE: 4829c6 sub rsi, rax
062E8FD1: 48c1ee03 shr rsi, 3
062E8FD5: 21fe and esi, edi
062E8FD7: 448b0cf0 mov r9d, dword ptr [rax + rsi*8]
062E8FDB: 4181f992dcebe4 cmp r9d, 0xe4ebdc92
062E8FE2: 742d je 0x62e9011
062E8FE4: 4585c9 test r9d, r9d
062E8FE7: 75e1 jne 0x62e8fca
062E8FE9: eb45 jmp 0x62e9030
062E8FEB: 488d34f0 lea rsi, [rax + rsi*8]
062E8FEF: 4829c6 sub rsi, rax
062E8FF2: 48c1ee03 shr rsi, 3
062E8FF6: 39f2 cmp edx, esi
062E8FF8: 7498 je 0x62e8f92
062E8FFA: 89f6 mov esi, esi
062E8FFC: 833cf000 cmp dword ptr [rax + rsi*8], 0
062E9000: 7504 jne 0x62e9006
062E9002: ffc6 inc esi
062E9004: ebf0 jmp 0x62e8ff6
062E9006: 39d6 cmp esi, edx
062E9008: 7488 je 0x62e8f92
062E900A: 0fb744f004 movzx eax, word ptr [rax + rsi*8 + 4]
062E900F: eb21 jmp 0x62e9032
062E9011: 488d34f0 lea rsi, [rax + rsi*8]
062E9015: 4829c6 sub rsi, rax
062E9018: 48c1ee03 shr rsi, 3
062E901C: 39f2 cmp edx, esi
062E901E: 7410 je 0x62e9030
062E9020: 89f6 mov esi, esi
062E9022: 833cf000 cmp dword ptr [rax + rsi*8], 0
062E9026: 7504 jne 0x62e902c
062E9028: ffc6 inc esi
062E902A: ebf0 jmp 0x62e901c
062E902C: 39d6 cmp esi, edx
062E902E: 75da jne 0x62e900a
062E9030: 31c0 xor eax, eax
062E9032: 664189866a030000 mov word ptr [r14 + 0x36a], ax
062E903A: 85c9 test ecx, ecx
062E903C: 744a je 0x62e9088
062E903E: 488b05bbda0b08 mov rax, qword ptr [rip + 0x80bdabb]
062E9045: 8d71ff lea esi, [rcx - 1]
062E9048: 89f2 mov edx, esi
062E904A: 81e2243ed522 and edx, 0x22d53e24
062E9050: 8b3cd0 mov edi, dword ptr [rax + rdx*8]
062E9053: 81ffcb3765ad cmp edi, 0xad6537cb
062E9059: 0f8482000000 je 0x62e90e1
062E905F: 85ff test edi, edi
062E9061: 7425 je 0x62e9088
062E9063: 89f6 mov esi, esi
062E9065: 488d7808 lea rdi, [rax + 8]
062E9069: 488d14d7 lea rdx, [rdi + rdx*8]
062E906D: 4829c2 sub rdx, rax
062E9070: 48c1ea03 shr rdx, 3
062E9074: 21f2 and edx, esi
062E9076: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E907A: 4181f8cb3765ad cmp r8d, 0xad6537cb
062E9081: 745e je 0x62e90e1
062E9083: 4585c0 test r8d, r8d
062E9086: 75e1 jne 0x62e9069
062E9088: 8b35aada0b08 mov esi, dword ptr [rip + 0x80bdaaa]
062E908E: 85f6 test esi, esi
062E9090: 0f8490000000 je 0x62e9126
062E9096: 488b05a3da0b08 mov rax, qword ptr [rip + 0x80bdaa3]
062E909D: 8d7eff lea edi, [rsi - 1]
062E90A0: 89fa mov edx, edi
062E90A2: 81e2243ed522 and edx, 0x22d53e24
062E90A8: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E90AC: 4181f8cb3765ad cmp r8d, 0xad6537cb
062E90B3: 7452 je 0x62e9107
062E90B5: 4585c0 test r8d, r8d
062E90B8: 746c je 0x62e9126
062E90BA: 89ff mov edi, edi
062E90BC: 4c8d4008 lea r8, [rax + 8]
062E90C0: 498d14d0 lea rdx, [r8 + rdx*8]
062E90C4: 4829c2 sub rdx, rax
062E90C7: 48c1ea03 shr rdx, 3
062E90CB: 21fa and edx, edi
062E90CD: 448b0cd0 mov r9d, dword ptr [rax + rdx*8]
062E90D1: 4181f9cb3765ad cmp r9d, 0xad6537cb
062E90D8: 742d je 0x62e9107
062E90DA: 4585c9 test r9d, r9d
062E90DD: 75e1 jne 0x62e90c0
062E90DF: eb45 jmp 0x62e9126
062E90E1: 488d14d0 lea rdx, [rax + rdx*8]
062E90E5: 4829c2 sub rdx, rax
062E90E8: 48c1ea03 shr rdx, 3
062E90EC: 39d1 cmp ecx, edx
062E90EE: 7498 je 0x62e9088
062E90F0: 89d2 mov edx, edx
062E90F2: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E90F6: 7504 jne 0x62e90fc
062E90F8: ffc2 inc edx
062E90FA: ebf0 jmp 0x62e90ec
062E90FC: 39ca cmp edx, ecx
062E90FE: 7488 je 0x62e9088
062E9100: 0fb744d004 movzx eax, word ptr [rax + rdx*8 + 4]
062E9105: eb21 jmp 0x62e9128
062E9107: 488d14d0 lea rdx, [rax + rdx*8]
062E910B: 4829c2 sub rdx, rax
062E910E: 48c1ea03 shr rdx, 3
062E9112: 39d6 cmp esi, edx
062E9114: 7410 je 0x62e9126
062E9116: 89d2 mov edx, edx
062E9118: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E911C: 7504 jne 0x62e9122
062E911E: ffc2 inc edx
062E9120: ebf0 jmp 0x62e9112
062E9122: 39f2 cmp edx, esi
062E9124: 75da jne 0x62e9100
062E9126: 31c0 xor eax, eax
062E9128: 6641898668030000 mov word ptr [r14 + 0x368], ax
062E9130: 4183be5c01000000 cmp dword ptr [r14 + 0x15c], 0
062E9138: 7511 jne 0x62e914b
062E913A: 6641c7864c0300000000 mov word ptr [r14 + 0x34c], 0
062E9144: 31c0 xor eax, eax
062E9146: e971010000 jmp 0x62e92bc
062E914B: 85c9 test ecx, ecx
062E914D: 746c je 0x62e91bb
062E914F: 488b05aad90b08 mov rax, qword ptr [rip + 0x80bd9aa]
062E9156: 8d71ff lea esi, [rcx - 1]
062E9159: 89f2 mov edx, esi
062E915B: 81e21e651e36 and edx, 0x361e651e
062E9161: 8b3cd0 mov edi, dword ptr [rax + rdx*8]
062E9164: 85ff test edi, edi
062E9166: 7453 je 0x62e91bb
062E9168: 81ff2bbaa96f cmp edi, 0x6fa9ba2b
062E916E: 7425 je 0x62e9195
062E9170: 89f6 mov esi, esi
062E9172: 488d7808 lea rdi, [rax + 8]
062E9176: 488d14d7 lea rdx, [rdi + rdx*8]
062E917A: 4829c2 sub rdx, rax
062E917D: 48c1ea03 shr rdx, 3
062E9181: 21f2 and edx, esi
062E9183: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E9187: 4585c0 test r8d, r8d
062E918A: 742f je 0x62e91bb
062E918C: 4181f82bbaa96f cmp r8d, 0x6fa9ba2b
062E9193: 75e1 jne 0x62e9176
062E9195: 488d14d0 lea rdx, [rax + rdx*8]
062E9199: 4829c2 sub rdx, rax
062E919C: 48c1ea03 shr rdx, 3
062E91A0: 39d1 cmp ecx, edx
062E91A2: 7417 je 0x62e91bb
062E91A4: 89d2 mov edx, edx
062E91A6: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E91AA: 7504 jne 0x62e91b0
062E91AC: ffc2 inc edx
062E91AE: ebf0 jmp 0x62e91a0
062E91B0: 39ca cmp edx, ecx
062E91B2: 7407 je 0x62e91bb
062E91B4: 0fb744d004 movzx eax, word ptr [rax + rdx*8 + 4]
062E91B9: eb71 jmp 0x62e922c
062E91BB: 8b0d77d90b08 mov ecx, dword ptr [rip + 0x80bd977]
062E91C1: 85c9 test ecx, ecx
062E91C3: 7465 je 0x62e922a
062E91C5: 488b0574d90b08 mov rax, qword ptr [rip + 0x80bd974]
062E91CC: 8d71ff lea esi, [rcx - 1]
062E91CF: 89f2 mov edx, esi
062E91D1: 81e21e651e36 and edx, 0x361e651e
062E91D7: 8b3cd0 mov edi, dword ptr [rax + rdx*8]
062E91DA: 85ff test edi, edi
062E91DC: 744c je 0x62e922a
062E91DE: 81ff2bbaa96f cmp edi, 0x6fa9ba2b
062E91E4: 7425 je 0x62e920b
062E91E6: 89f6 mov esi, esi
062E91E8: 488d7808 lea rdi, [rax + 8]
062E91EC: 488d14d7 lea rdx, [rdi + rdx*8]
062E91F0: 4829c2 sub rdx, rax
062E91F3: 48c1ea03 shr rdx, 3
062E91F7: 21f2 and edx, esi
062E91F9: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E91FD: 4585c0 test r8d, r8d
062E9200: 7428 je 0x62e922a
062E9202: 4181f82bbaa96f cmp r8d, 0x6fa9ba2b
062E9209: 75e1 jne 0x62e91ec
062E920B: 488d14d0 lea rdx, [rax + rdx*8]
062E920F: 4829c2 sub rdx, rax
062E9212: 48c1ea03 shr rdx, 3
062E9216: 39d1 cmp ecx, edx
062E9218: 7410 je 0x62e922a
062E921A: 89d2 mov edx, edx
062E921C: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E9220: 7504 jne 0x62e9226
062E9222: ffc2 inc edx
062E9224: ebf0 jmp 0x62e9216
062E9226: 39ca cmp edx, ecx
062E9228: 758a jne 0x62e91b4
062E922A: 31c0 xor eax, eax
062E922C: 664189864c030000 mov word ptr [r14 + 0x34c], ax
062E9234: 8b0dced80b08 mov ecx, dword ptr [rip + 0x80bd8ce]
062E923A: 85c9 test ecx, ecx
062E923C: 0f849d020000 je 0x62e94df
062E9242: 488b05c7d80b08 mov rax, qword ptr [rip + 0x80bd8c7]
062E9249: 8d71ff lea esi, [rcx - 1]
062E924C: 89f2 mov edx, esi
062E924E: 81e2f24071ec and edx, 0xec7140f2
062E9254: 8b3cd0 mov edi, dword ptr [rax + rdx*8]
062E9257: 85ff test edi, edi
062E9259: 0f8480020000 je 0x62e94df
062E925F: 81ffd2e39308 cmp edi, 0x893e3d2
062E9265: 7429 je 0x62e9290
062E9267: 89f6 mov esi, esi
062E9269: 488d7808 lea rdi, [rax + 8]
062E926D: 488d14d7 lea rdx, [rdi + rdx*8]
062E9271: 4829c2 sub rdx, rax
062E9274: 48c1ea03 shr rdx, 3
062E9278: 21f2 and edx, esi
062E927A: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E927E: 4585c0 test r8d, r8d
062E9281: 0f8458020000 je 0x62e94df
062E9287: 4181f8d2e39308 cmp r8d, 0x893e3d2
062E928E: 75dd jne 0x62e926d
062E9290: 488d14d0 lea rdx, [rax + rdx*8]
062E9294: 4829c2 sub rdx, rax
062E9297: 48c1ea03 shr rdx, 3
062E929B: 39d1 cmp ecx, edx
062E929D: 0f843c020000 je 0x62e94df
062E92A3: 89d2 mov edx, edx
062E92A5: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E92A9: 7504 jne 0x62e92af
062E92AB: ffc2 inc edx
062E92AD: ebec jmp 0x62e929b
062E92AF: 39ca cmp edx, ecx
062E92B1: 0f8428020000 je 0x62e94df
062E92B7: 0fb744d004 movzx eax, word ptr [rax + rdx*8 + 4]
062E92BC: 664189864e030000 mov word ptr [r14 + 0x34e], ax
062E92C4: 498db628020000 lea rsi, [r14 + 0x228]
062E92CB: 4c89f7 mov rdi, r14
062E92CE: 418b5644 mov edx, dword ptr [r14 + 0x44]
062E92D2: 418b4e48 mov ecx, dword ptr [r14 + 0x48]
062E92D6: 458b464c mov r8d, dword ptr [r14 + 0x4c]
062E92DA: 458b4e50 mov r9d, dword ptr [r14 + 0x50]
062E92DE: e8ad050000 call 0x62e9890
062E92E3: 0fb70506014808 movzx eax, word ptr [rip + 0x8480106]
062E92EA: 0fb70d73d33c08 movzx ecx, word ptr [rip + 0x83cd373]
062E92F1: 8a15cbfe4708 mov dl, byte ptr [rip + 0x847fecb]
062E92F7: 4c8d7b50 lea r15, [rbx + 0x50]
062E92FB: 41bd0f090000 mov r13d, 0x90f
062E9301: 4531e4 xor r12d, r12d
062E9304: 49c7470800000000 mov qword ptr [r15 + 8], 0
062E930C: 6641c747150004 mov word ptr [r15 + 0x15], 0x400
062E9313: 41885714 mov byte ptr [r15 + 0x14], dl
062E9317: 6641894710 mov word ptr [r15 + 0x10], ax
062E931C: 6641894f12 mov word ptr [r15 + 0x12], cx
062E9321: 498b86d8010000 mov rax, qword ptr [r14 + 0x1d8]
062E9328: 410fb68ee0010000 movzx ecx, byte ptr [r14 + 0x1e0]
062E9330: 488b90680c0000 mov rdx, qword ptr [rax + 0xc68]
062E9337: c4e210f70c8a bextr ecx, dword ptr [rdx + rcx*4], r13d
062E933D: 48c1e103 shl rcx, 3
062E9341: 480388780c0000 add rcx, qword ptr [rax + 0xc78]
062E9348: 498b040c mov rax, qword ptr [r12 + rcx]
062E934C: 4885c0 test rax, rax
062E934F: 7434 je 0x62e9385
062E9351: 4c89ff mov rdi, r15
062E9354: 48894350 mov qword ptr [rbx + 0x50], rax
062E9358: c643671c mov byte ptr [rbx + 0x67], 0x1c
062E935C: 48c7436800000000 mov qword ptr [rbx + 0x68], 0
062E9364: e857d023fc call 0x25263c0
062E9369: 4c89ff mov rdi, r15
062E936C: 4b898466a8020000 mov qword ptr [r14 + r12*2 + 0x2a8], rax
062E9374: c643671a mov byte ptr [rbx + 0x67], 0x1a
062E9378: e843d023fc call 0x25263c0
062E937D: 4b898466b0020000 mov qword ptr [r14 + r12*2 + 0x2b0], rax
062E9385: 4983c408 add r12, 8
062E9389: 4983fc50 cmp r12, 0x50
062E938D: 7592 jne 0x62e9321
062E938F: 418b7e44 mov edi, dword ptr [r14 + 0x44]
062E9393: 418b7648 mov esi, dword ptr [r14 + 0x48]
062E9397: 418b564c mov edx, dword ptr [r14 + 0x4c]
062E939B: 418b4e50 mov ecx, dword ptr [r14 + 0x50]
062E939F: e88c6f6bfc call 0x29a0330
062E93A4: 4889e0 mov rax, rsp
062E93A7: 4c8d4350 lea r8, [rbx + 0x50]
062E93AB: c5f857c0 vxorps xmm0, xmm0, xmm0
062E93AF: 480530ffffff add rax, -0xd0
062E93B5: c4c178114010 vmovups xmmword ptr [r8 + 0x10], xmm0
062E93BB: 49c7401d00000000 mov qword ptr [r8 + 0x1d], 0
062E93C3: 49c74008d0000000 mov qword ptr [r8 + 8], 0xd0
062E93CB: 4883e0e0 and rax, 0xffffffffffffffe0
062E93CF: 4889c4 mov rsp, rax
062E93D2: 498900 mov qword ptr [r8], rax
062E93D5: 498dbee8010000 lea rdi, [r14 + 0x1e8]
062E93DC: 4883ec08 sub rsp, 8
062E93E0: b901000000 mov ecx, 1
062E93E5: be0d000000 mov esi, 0xd
062E93EA: ba10000000 mov edx, 0x10
062E93EF: 41b904010000 mov r9d, 0x104
062E93F5: 6a00 push 0
062E93F7: e8745f93fc call 0x2c1f370
062E93FC: 4883c410 add rsp, 0x10
062E9400: 6641c786d00100000001 mov word ptr [r14 + 0x1d0], 0x100
062E940A: 488d159f22a4fb lea rdx, [rip - 0x45bdd61]
062E9411: 488b05f8604808 mov rax, qword ptr [rip + 0x84860f8]
062E9418: 488b4008 mov rax, qword ptr [rax + 8]
062E941C: 488b08 mov rcx, qword ptr [rax]
062E941F: 488b4950 mov rcx, qword ptr [rcx + 0x50]
062E9423: 4839d1 cmp rcx, rdx
062E9426: 0f857b030000 jne 0x62e97a7
062E942C: 480508080000 add rax, 0x808
062E9432: c5fa1080dc050000 vmovss xmm0, dword ptr [rax + 0x5dc]
062E943A: c5f057c9 vxorps xmm1, xmm1, xmm1
062E943E: c5f82ec1 vucomiss xmm0, xmm1
062E9442: c4c17a1186b0000000 vmovss dword ptr [r14 + 0xb0], xmm0
062E944B: 7502 jne 0x62e944f
062E944D: 7b16 jnp 0x62e9465
062E944F: 41c786a800000002000000 mov dword ptr [r14 + 0xa8], 2
062E945A: c4c17a1186ac000000 vmovss dword ptr [r14 + 0xac], xmm0
062E9463: eb1e jmp 0x62e9483
062E9465: 418b86a8000000 mov eax, dword ptr [r14 + 0xa8]
062E946C: 85c0 test eax, eax
062E946E: 0f85d6030000 jne 0x62e984a
062E9474: c5f857c0 vxorps xmm0, xmm0, xmm0
062E9478: 41c786ac00000000000000 mov dword ptr [r14 + 0xac], 0
062E9483: c5fa100dbd950a08 vmovss xmm1, dword ptr [rip + 0x80a95bd]
062E948B: 418a86b4000000 mov al, byte ptr [r14 + 0xb4]
062E9492: 3805ac950a08 cmp byte ptr [rip + 0x80a95ac], al
062E9498: 0f8513030000 jne 0x62e97b1
062E949E: c5f82ec1 vucomiss xmm0, xmm1
062E94A2: 0f8527030000 jne 0x62e97cf
062E94A8: 0f8a21030000 jp 0x62e97cf
062E94AE: 488b05f30a1004 mov rax, qword ptr [rip + 0x4100af3]
062E94B5: 41c786a000000000000000 mov dword ptr [r14 + 0xa0], 0
062E94C0: 488b00 mov rax, qword ptr [rax]
062E94C3: 483b8380000000 cmp rax, qword ptr [rbx + 0x80]
062E94CA: 0f85f8010000 jne 0x62e96c8
062E94D0: 488d65d8 lea rsp, [rbp - 0x28]
062E94D4: 5b pop rbx
062E94D5: 415c pop r12
062E94D7: 415d pop r13
062E94D9: 415e pop r14
062E94DB: 415f pop r15
062E94DD: 5d pop rbp
062E94DE: c3 ret
062E94DF: 8b0d63d60b08 mov ecx, dword ptr [rip + 0x80bd663]
062E94E5: 85c9 test ecx, ecx
062E94E7: 0f8457fcffff je 0x62e9144
062E94ED: 488b055cd60b08 mov rax, qword ptr [rip + 0x80bd65c]
062E94F4: 8d71ff lea esi, [rcx - 1]
062E94F7: 89f2 mov edx, esi
062E94F9: 81e2f24071ec and edx, 0xec7140f2
062E94FF: 8b3cd0 mov edi, dword ptr [rax + rdx*8]
062E9502: 85ff test edi, edi
062E9504: 0f843afcffff je 0x62e9144
062E950A: 81ffd2e39308 cmp edi, 0x893e3d2
062E9510: 7429 je 0x62e953b
062E9512: 89f6 mov esi, esi
062E9514: 488d7808 lea rdi, [rax + 8]
062E9518: 488d14d7 lea rdx, [rdi + rdx*8]
062E951C: 4829c2 sub rdx, rax
062E951F: 48c1ea03 shr rdx, 3
062E9523: 21f2 and edx, esi
062E9525: 448b04d0 mov r8d, dword ptr [rax + rdx*8]
062E9529: 4585c0 test r8d, r8d
062E952C: 0f8412fcffff je 0x62e9144
062E9532: 4181f8d2e39308 cmp r8d, 0x893e3d2
062E9539: 75dd jne 0x62e9518
062E953B: 488d14d0 lea rdx, [rax + rdx*8]
062E953F: 4829c2 sub rdx, rax
062E9542: 48c1ea03 shr rdx, 3
062E9546: 39d1 cmp ecx, edx
062E9548: 0f84f6fbffff je 0x62e9144
062E954E: 89d2 mov edx, edx
062E9550: 833cd000 cmp dword ptr [rax + rdx*8], 0
062E9554: 7504 jne 0x62e955a
062E9556: ffc2 inc edx
062E9558: ebec jmp 0x62e9546
062E955A: 39ca cmp edx, ecx
062E955C: 0f84e2fbffff je 0x62e9144
062E9562: e950fdffff jmp 0x62e92b7
062E9567: 64488b042500000000 mov rax, qword ptr fs:[0]
062E9570: 80b830f5ffff00 cmp byte ptr [rax - 0xad0], 0
062E9577: 0f8452010000 je 0x62e96cf
062E957D: 64488b042500000000 mov rax, qword ptr fs:[0]
062E9586: 4c8bb8c0feffff mov r15, qword ptr [rax - 0x140]
062E958D: 4d85ff test r15, r15
062E9590: 0f8477010000 je 0x62e970d
062E9596: 498b07 mov rax, qword ptr [r15]
062E9599: be100c0000 mov esi, 0xc10
062E959E: ba10000000 mov edx, 0x10
062E95A3: 4c89ff mov rdi, r15
062E95A6: ff10 call qword ptr [rax]
062E95A8: 4885c0 test rax, rax
062E95AB: 7564 jne 0x62e9611
062E95AD: 41807f1801 cmp byte ptr [r15 + 0x18], 1
062E95B2: 0f848d010000 je 0x62e9745
062E95B8: 31c0 xor eax, eax
062E95BA: eb7a jmp 0x62e9636
062E95BC: 64488b042500000000 mov rax, qword ptr fs:[0]
062E95C5: 80b830f5ffff00 cmp byte ptr [rax - 0xad0], 0
062E95CC: 0f841c010000 je 0x62e96ee
062E95D2: 64488b042500000000 mov rax, qword ptr fs:[0]
062E95DB: 4c8bb8c0feffff mov r15, qword ptr [rax - 0x140]
062E95E2: 4d85ff test r15, r15
062E95E5: 0f843e010000 je 0x62e9729
062E95EB: 498b07 mov rax, qword ptr [r15]
062E95EE: be100c0000 mov esi, 0xc10
062E95F3: ba10000000 mov edx, 0x10
062E95F8: 4c89ff mov rdi, r15
062E95FB: ff10 call qword ptr [rax]
062E95FD: 4885c0 test rax, rax
062E9600: 7567 jne 0x62e9669
062E9602: 41807f1801 cmp byte ptr [r15 + 0x18], 1
062E9607: 0f8469010000 je 0x62e9776
062E960D: 31c0 xor eax, eax
062E960F: eb7d jmp 0x62e968e
062E9611: 48b90000000001000000 movabs rcx, 0x100000000
062E961B: 488988000c0000 mov qword ptr [rax + 0xc00], rcx
062E9622: c780080c000000000000 mov dword ptr [rax + 0xc08], 0
062E962C: 31c9 xor ecx, ecx
062E962E: 88880c0c0000 mov byte ptr [rax + 0xc0c], cl
062E9634: 8808 mov byte ptr [rax], cl
062E9636: 644c8b3c2500000000 mov r15, qword ptr fs:[0]
062E963F: 488d3dead51002 lea rdi, [rip + 0x210d5ea]
062E9646: 488d15b3692a04 lea rdx, [rip + 0x42a69b3]
062E964D: 498db720f3ffff lea rsi, [r15 - 0xce0]
062E9654: 488906 mov qword ptr [rsi], rax
062E9657: e814d2c702 call 0x8f66870
062E965C: 41c68728f3ffff01 mov byte ptr [r15 - 0xcd8], 1
062E9664: e958eaffff jmp 0x62e80c1
062E9669: 48b90000000001000000 movabs rcx, 0x100000000
062E9673: 488988000c0000 mov qword ptr [rax + 0xc00], rcx
062E967A: c780080c000000000000 mov dword ptr [rax + 0xc08], 0
062E9684: 31c9 xor ecx, ecx
062E9686: 88880c0c0000 mov byte ptr [rax + 0xc0c], cl
062E968C: 8808 mov byte ptr [rax], cl
062E968E: 644c8b3c2500000000 mov r15, qword ptr fs:[0]
062E9697: 488d3d92d51002 lea rdi, [rip + 0x210d592]
062E969E: 488d155b692a04 lea rdx, [rip + 0x42a695b]
062E96A5: 498db720f3ffff lea rsi, [r15 - 0xce0]
062E96AC: 488906 mov qword ptr [rsi], rax
062E96AF: e8bcd1c702 call 0x8f66870
062E96B4: 41c68728f3ffff01 mov byte ptr [r15 - 0xcd8], 1
062E96BC: 498b86d8010000 mov rax, qword ptr [r14 + 0x1d8]
062E96C3: e9a6eaffff jmp 0x62e816e
062E96C8: e833f3c702 call 0x8f68a00
062E96CD: 0f0b ud2
062E96CF: 64488b042500000000 mov rax, qword ptr fs:[0]
062E96D8: c68030f5ffff01 mov byte ptr [rax - 0xad0], 1
062E96DF: c78070f4ffff00000000 mov dword ptr [rax - 0xb90], 0
062E96E9: e98ffeffff jmp 0x62e957d
062E96EE: 64488b042500000000 mov rax, qword ptr fs:[0]
062E96F7: c68030f5ffff01 mov byte ptr [rax - 0xad0], 1
062E96FE: c78070f4ffff00000000 mov dword ptr [rax - 0xb90], 0
062E9708: e9c5feffff jmp 0x62e95d2
062E970D: 4c8b3d947a4a08 mov r15, qword ptr [rip + 0x84a7a94]
062E9714: 64488b042500000000 mov rax, qword ptr fs:[0]
062E971D: 4c89b8c0feffff mov qword ptr [rax - 0x140], r15
062E9724: e96dfeffff jmp 0x62e9596
062E9729: 4c8b3d787a4a08 mov r15, qword ptr [rip + 0x84a7a78]
062E9730: 64488b042500000000 mov rax, qword ptr fs:[0]
062E9739: 4c89b8c0feffff mov qword ptr [rax - 0x140], r15
062E9740: e9a6feffff jmp 0x62e95eb
062E9745: 4c8d25a444e007 lea r12, [rip + 0x7e044a4]
062E974C: 4c89e7 mov rdi, r12
062E974F: e8fc78d1f9 call 0x1050
062E9754: 498b07 mov rax, qword ptr [r15]
062E9757: be100c0000 mov esi, 0xc10
062E975C: ba10000000 mov edx, 0x10
062E9761: 4c89ff mov rdi, r15
062E9764: ff5030 call qword ptr [rax + 0x30]
062E9767: cd41 int 0x41
062E9769: 4c89e7 mov rdi, r12
062E976C: e88f78d1f9 call 0x1000
062E9771: e942feffff jmp 0x62e95b8
062E9776: 4c8d257344e007 lea r12, [rip + 0x7e04473]
062E977D: 4c89e7 mov rdi, r12
062E9780: e8cb78d1f9 call 0x1050
062E9785: 498b07 mov rax, qword ptr [r15]
062E9788: be100c0000 mov esi, 0xc10
062E978D: ba10000000 mov edx, 0x10
062E9792: 4c89ff mov rdi, r15
062E9795: ff5030 call qword ptr [rax + 0x30]
062E9798: cd41 int 0x41
062E979A: 4c89e7 mov rdi, r12
062E979D: e85e78d1f9 call 0x1000
062E97A2: e966feffff jmp 0x62e960d
062E97A7: 4889c7 mov rdi, rax
062E97AA: ffd1 call rcx
062E97AC: e981fcffff jmp 0x62e9432
062E97B1: c5e857d2 vxorps xmm2, xmm2, xmm2
062E97B5: c5f82eca vucomiss xmm1, xmm2
062E97B9: 880585920a08 mov byte ptr [rip + 0x80a9285], al
062E97BF: 7506 jne 0x62e97c7
062E97C1: 0f8bd7fcffff jnp 0x62e949e
062E97C7: c5f82ec1 vucomiss xmm0, xmm1
062E97CB: 7502 jne 0x62e97cf
062E97CD: 7b08 jnp 0x62e97d7
062E97CF: c5fa110571920a08 vmovss dword ptr [rip + 0x80a9271], xmm0
062E97D7: 4c8d252a800a08 lea r12, [rip + 0x80a802a]
062E97DE: 4989dd mov r13, rbx
062E97E1: 4531ff xor r15d, r15d
062E97E4: 41803c2400 cmp byte ptr [r12], 0
062E97E9: 744a je 0x62e9835
062E97EB: c4c17c100424 vmovups ymm0, ymmword ptr [r12]
062E97F1: 418b442420 mov eax, dword ptr [r12 + 0x20]
062E97F6: 894320 mov dword ptr [rbx + 0x20], eax
062E97F9: c5fc1103 vmovups ymmword ptr [rbx], ymm0
062E97FD: 803b00 cmp byte ptr [rbx], 0
062E9800: 7428 je 0x62e982a
062E9802: c5fa10053e920a08 vmovss xmm0, dword ptr [rip + 0x80a923e]
062E980A: c5f82e05d60a9903 vucomiss xmm0, dword ptr [rip + 0x3990ad6]
062E9812: 7502 jne 0x62e9816
062E9814: 7b14 jnp 0x62e982a
062E9816: 803d27920a0801 cmp byte ptr [rip + 0x80a9227], 1
062E981D: 7506 jne 0x62e9825
062E981F: f6430820 test byte ptr [rbx + 8], 0x20
062E9823: 7405 je 0x62e982a
062E9825: c5fa114304 vmovss dword ptr [rbx + 4], xmm0
062E982A: 4c89ef mov rdi, r13
062E982D: 4489fe mov esi, r15d
062E9830: e8bb3b66fd call 0x394d3f0
062E9835: 49ffc7 inc r15
062E9838: 4983c424 add r12, 0x24
062E983C: 4981ff80000000 cmp r15, 0x80
062E9843: 759f jne 0x62e97e4
062E9845: e964fcffff jmp 0x62e94ae
062E984A: 83f801 cmp eax, 1
062E984D: 7522 jne 0x62e9871
062E984F: c4c16a2a4644 vcvtsi2ss xmm0, xmm2, dword ptr [r14 + 0x44]
062E9855: c4c16a2a4e4c vcvtsi2ss xmm1, xmm2, dword ptr [r14 + 0x4c]
062E985B: c5fa5ec1 vdivss xmm0, xmm0, xmm1
062E985F: e8acf0c702 call 0x8f68910
062E9864: c5fa580540189903 vaddss xmm0, xmm0, dword ptr [rip + 0x3991840]
062E986C: e9e9fbffff jmp 0x62e945a
062E9871: 83f802 cmp eax, 2
062E9874: 0f84e0fbffff je 0x62e945a
062E987A: c4c17a1086ac000000 vmovss xmm0, dword ptr [r14 + 0xac]
