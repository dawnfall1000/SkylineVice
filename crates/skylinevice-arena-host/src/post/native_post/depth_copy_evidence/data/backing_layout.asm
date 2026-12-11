01BCC4E0: 55 push rbp
01BCC4E1: 4889e5 mov rbp, rsp
01BCC4E4: 4157 push r15
01BCC4E6: 4156 push r14
01BCC4E8: 4155 push r13
01BCC4EA: 4154 push r12
01BCC4EC: 53 push rbx
01BCC4ED: 4881ec08050000 sub rsp, 0x508
01BCC4F4: 488b05adda8108 mov rax, qword ptr [rip + 0x881daad]
01BCC4FB: 41bc01000000 mov r12d, 1
01BCC501: 41be01000000 mov r14d, 1
01BCC507: 41bf00000000 mov r15d, 0
01BCC50D: 488b00 mov rax, qword ptr [rax]
01BCC510: 488945d0 mov qword ptr [rbp - 0x30], rax
01BCC514: 0fb6573e movzx edx, byte ptr [rdi + 0x3e]
01BCC518: 448a4741 mov r8b, byte ptr [rdi + 0x41]
01BCC51C: 0fb74f3c movzx ecx, word ptr [rdi + 0x3c]
01BCC520: 448a5f3f mov r11b, byte ptr [rdi + 0x3f]
01BCC524: 83fa03 cmp edx, 3
01BCC527: 458d48ff lea r9d, [r8 - 1]
01BCC52B: 440f44f1 cmove r14d, ecx
01BCC52F: 440f45e1 cmovne r12d, ecx
01BCC533: 31c0 xor eax, eax
01BCC535: 4180f910 cmp r9b, 0x10
01BCC539: 770f ja 0x1bcc54a
01BCC53B: 450fb6c9 movzx r9d, r9b
01BCC53F: 4c8d1572192c08 lea r10, [rip + 0x82c1972]
01BCC546: 478b3c8a mov r15d, dword ptr [r10 + r9*4]
01BCC54A: 4180fb02 cmp r11b, 2
01BCC54E: 7c12 jl 0x1bcc562
01BCC550: 418d43fe lea eax, [r11 - 2]
01BCC554: 4c8d0da5192c08 lea r9, [rip + 0x82c19a5]
01BCC55B: 0fb6c0 movzx eax, al
01BCC55E: 418b04c1 mov eax, dword ptr [r9 + rax*8]
01BCC562: 4180f812 cmp r8b, 0x12
01BCC566: 4c899d68fbffff mov qword ptr [rbp - 0x498], r11
01BCC56D: 41b201 mov r10b, 1
01BCC570: 410f92c1 setb r9b
01BCC574: 80fa02 cmp dl, 2
01BCC577: 410f92c3 setb r11b
01BCC57B: 6683f902 cmp cx, 2
01BCC57F: 0f93c3 setae bl
01BCC582: 4184db test r11b, bl
01BCC585: 0f84ac010000 je 0x1bcc737
01BCC58B: 89d1 mov ecx, edx
01BCC58D: 4c8d1d1c2a1808 lea r11, [rip + 0x8182a1c]
01BCC594: 49630c8b movsxd rcx, dword ptr [r11 + rcx*4]
01BCC598: 4c01d9 add rcx, r11
01BCC59B: ffe1 jmp rcx
01BCC59D: 410fb6ca movzx ecx, r10b
01BCC5A1: 8d0c8d08000000 lea ecx, [rcx*4 + 8]
01BCC5A8: 440fb76f43 movzx r13d, word ptr [rdi + 0x43]
01BCC5AD: 440fb75f0e movzx r11d, word ptr [rdi + 0xe]
01BCC5B2: bb09000000 mov ebx, 9
01BCC5B7: 410fbae50c bt r13d, 0xc
01BCC5BC: 7210 jb 0x1bcc5ce
01BCC5BE: 0fb65f40 movzx ebx, byte ptr [rdi + 0x40]
01BCC5C2: 81fbff000000 cmp ebx, 0xff
01BCC5C8: 0f8493010000 je 0x1bcc761
01BCC5CE: 4531c9 xor r9d, r9d
01BCC5D1: 85c0 test eax, eax
01BCC5D3: 0f84df000000 je 0x1bcc6b8
01BCC5D9: 440fb65742 movzx r10d, byte ptr [rdi + 0x42]
01BCC5DE: 4584d2 test r10b, r10b
01BCC5E1: 0f84d1000000 je 0x1bcc6b8
01BCC5E7: c5f96e4738 vmovd xmm0, dword ptr [rdi + 0x38]
01BCC5EC: c4e2795815ffd80a08 vpbroadcastd xmm2, dword ptr [rip + 0x80ad8ff]
01BCC5F5: c4e27933d8 vpmovzxwd xmm3, xmm0
01BCC5FA: c5f976c0 vpcmpeqd xmm0, xmm0, xmm0
01BCC5FE: c5e1fec8 vpaddd xmm1, xmm3, xmm0
01BCC602: c4e2713fd2 vpmaxud xmm2, xmm1, xmm2
01BCC607: c5f176ca vpcmpeqd xmm1, xmm1, xmm2
01BCC60B: c5f1efc0 vpxor xmm0, xmm1, xmm0
01BCC60F: c4e27925c0 vpmovsxdq xmm0, xmm0
01BCC614: c5f950d0 vmovmskpd edx, xmm0
01BCC618: f6c201 test dl, 1
01BCC61B: 0f8497000000 je 0x1bcc6b8
01BCC621: 4c89a590fbffff mov qword ptr [rbp - 0x470], r12
01BCC628: d0ea shr dl, 1
01BCC62A: 41bc00000000 mov r12d, 0
01BCC630: 0f8485000000 je 0x1bcc6bb
01BCC636: 458d46ff lea r8d, [r14 - 1]
01BCC63A: 4531c9 xor r9d, r9d
01BCC63D: 4181f8ff1f0000 cmp r8d, 0x1fff
01BCC644: 7772 ja 0x1bcc6b8
01BCC646: 488b9590fbffff mov rdx, qword ptr [rbp - 0x470]
01BCC64D: ffca dec edx
01BCC64F: 81faff1f0000 cmp edx, 0x1fff
01BCC655: 7761 ja 0x1bcc6b8
01BCC657: 41bc00000000 mov r12d, 0
01BCC65D: 44898588fbffff mov dword ptr [rbp - 0x478], r8d
01BCC664: 3db6000000 cmp eax, 0xb6
01BCC669: 7750 ja 0x1bcc6bb
01BCC66B: 89c0 mov eax, eax
01BCC66D: 488d152c8b2f08 lea rdx, [rip + 0x82f8b2c]
01BCC674: 488b04c2 mov rax, qword ptr [rdx + rax*8]
01BCC678: 83f83c cmp eax, 0x3c
01BCC67B: 7738 ja 0x1bcc6b5
01BCC67D: 83e03f and eax, 0x3f
01BCC680: 488d15d9902f08 lea rdx, [rip + 0x82f90d9]
01BCC687: 488d0480 lea rax, [rax + rax*4]
01BCC68B: c4e279310442 vpmovzxbd xmm0, dword ptr [rdx + rax*2]
01BCC691: 83f90b cmp ecx, 0xb
01BCC694: 0f8579010000 jne 0x1bcc813
01BCC69A: 698590fbffffabaaaaaa imul eax, dword ptr [rbp - 0x470], 0xaaaaaaab
01BCC6A4: c4e37bf0c001 rorx eax, eax, 1
01BCC6AA: 3dabaaaa2a cmp eax, 0x2aaaaaab
01BCC6AF: 0f82fe010000 jb 0x1bcc8b3
01BCC6B5: 4531c9 xor r9d, r9d
01BCC6B8: 4531e4 xor r12d, r12d
01BCC6BB: 4c8d7738 lea r14, [rdi + 0x38]
01BCC6BF: 41f6c320 test r11b, 0x20
01BCC6C3: 0f8555040000 jne 0x1bccb1e
01BCC6C9: 41f6c340 test r11b, 0x40
01BCC6CD: 0f858d050000 jne 0x1bccc60
01BCC6D3: 48c7475800000000 mov qword ptr [rdi + 0x58], 0
01BCC6DB: 44896754 mov dword ptr [rdi + 0x54], r12d
01BCC6DF: 4885f6 test rsi, rsi
01BCC6E2: 0f841d010000 je 0x1bcc805
01BCC6E8: 488b4610 mov rax, qword ptr [rsi + 0x10]
01BCC6EC: 41c1ed0e shr r13d, 0xe
01BCC6F0: 4885c0 test rax, rax
01BCC6F3: 0f94c1 sete cl
01BCC6F6: 4420e9 and cl, r13b
01BCC6F9: 80f901 cmp cl, 1
01BCC6FC: 0f845f130000 je 0x1bcda61
01BCC702: 4885c0 test rax, rax
01BCC705: 0f8458130000 je 0x1bcda63
01BCC70B: 48894718 mov qword ptr [rdi + 0x18], rax
01BCC70F: b001 mov al, 1
01BCC711: 488b0d90d88108 mov rcx, qword ptr [rip + 0x881d890]
01BCC718: 488b09 mov rcx, qword ptr [rcx]
01BCC71B: 483b4dd0 cmp rcx, qword ptr [rbp - 0x30]
01BCC71F: 0f853b0f0000 jne 0x1bcd660
01BCC725: 4881c408050000 add rsp, 0x508
01BCC72C: 5b pop rbx
01BCC72D: 415c pop r12
01BCC72F: 415d pop r13
01BCC731: 415e pop r14
01BCC733: 415f pop r15
01BCC735: 5d pop rbp
01BCC736: c3 ret
01BCC737: 83fa02 cmp edx, 2
01BCC73A: 410f94c2 sete r10b
01BCC73E: 6683f907 cmp cx, 7
01BCC742: b90b000000 mov ecx, 0xb
01BCC747: 410f93c3 setae r11b
01BCC74B: 4584da test r10b, r11b
01BCC74E: 0f8554feffff jne 0x1bcc5a8
01BCC754: 448a5745 mov r10b, byte ptr [rdi + 0x45]
01BCC758: 41c0ea07 shr r10b, 7
01BCC75C: e92afeffff jmp 0x1bcc58b
01BCC761: 85d2 test edx, edx
01BCC763: 0f84a3000000 je 0x1bcc80c
01BCC769: bb18000000 mov ebx, 0x18
01BCC76E: 41f6c340 test r11b, 0x40
01BCC772: 0f8556feffff jne 0x1bcc5ce
01BCC778: 80fa03 cmp dl, 3
01BCC77B: 4589d8 mov r8d, r11d
01BCC77E: 41b90b010000 mov r9d, 0x10b
01BCC784: bb05000000 mov ebx, 5
01BCC789: 0f94c2 sete dl
01BCC78C: 4183e020 and r8d, 0x20
01BCC790: c44230f7cd bextr r9d, r13d, r9d
01BCC795: 41c1e805 shr r8d, 5
01BCC799: 4509c1 or r9d, r8d
01BCC79C: 41b81b000000 mov r8d, 0x1b
01BCC7A2: 4408ca or dl, r9b
01BCC7A5: 4585c9 test r9d, r9d
01BCC7A8: 410f45d8 cmovne ebx, r8d
01BCC7AC: 84d2 test dl, dl
01BCC7AE: 0f851afeffff jne 0x1bcc5ce
01BCC7B4: 31d2 xor edx, edx
01BCC7B6: 4584db test r11b, r11b
01BCC7B9: 0f99c2 setns dl
01BCC7BC: 8d1c9501000000 lea ebx, [rdx*4 + 1]
01BCC7C3: e906feffff jmp 0x1bcc5ce
01BCC7C8: b99efb0300 mov ecx, 0x3fb9e
01BCC7CD: c4e23bf7c9 shrx ecx, ecx, r8d
01BCC7D2: 450fb6c2 movzx r8d, r10b
01BCC7D6: 4120c9 and r9b, cl
01BCC7D9: 428d0c8509000000 lea ecx, [r8*4 + 9]
01BCC7E1: 4183c80e or r8d, 0xe
01BCC7E5: 4584c9 test r9b, r9b
01BCC7E8: 410f45c8 cmovne ecx, r8d
01BCC7EC: e9b7fdffff jmp 0x1bcc5a8
01BCC7F1: b90a000000 mov ecx, 0xa
01BCC7F6: e9adfdffff jmp 0x1bcc5a8
01BCC7FB: b90b000000 mov ecx, 0xb
01BCC800: e9a3fdffff jmp 0x1bcc5a8
01BCC805: 31c0 xor eax, eax
01BCC807: e9e0feffff jmp 0x1bcc6ec
01BCC80C: 31db xor ebx, ebx
01BCC80E: e9bbfdffff jmp 0x1bcc5ce
01BCC813: 83c1f8 add ecx, -8
01BCC816: 418d47ff lea eax, [r15 - 1]
01BCC81A: c5f97ec2 vmovd edx, xmm0
01BCC81E: 4531c9 xor r9d, r9d
01BCC821: 83f803 cmp eax, 3
01BCC824: 450f43f9 cmovae r15d, r9d
01BCC828: 83fa04 cmp edx, 4
01BCC82B: 0f8787feffff ja 0x1bcc6b8
01BCC831: 89c9 mov ecx, ecx
01BCC833: 488d0586f70b08 lea rax, [rip + 0x80bf786]
01BCC83A: 448b0488 mov r8d, dword ptr [rax + rcx*4]
01BCC83E: 83fb18 cmp ebx, 0x18
01BCC841: 7517 jne 0x1bcc85a
01BCC843: 4531c9 xor r9d, r9d
01BCC846: 4183ff01 cmp r15d, 1
01BCC84A: b800000000 mov eax, 0
01BCC84F: 83d002 adc eax, 2
01BCC852: 39c2 cmp edx, eax
01BCC854: 0f875efeffff ja 0x1bcc6b8
01BCC85A: 448985a8fbffff mov dword ptr [rbp - 0x458], r8d
01BCC861: c4c37916c003 vpextrd r8d, xmm0, 3
01BCC867: 48898da0fbffff mov qword ptr [rbp - 0x460], rcx
01BCC86E: 4c89bdc8fbffff mov qword ptr [rbp - 0x438], r15
01BCC875: 4183f801 cmp r8d, 1
01BCC879: 7542 jne 0x1bcc8bd
01BCC87B: c4c37916c701 vpextrd r15d, xmm0, 1
01BCC881: c4c37916c102 vpextrd r9d, xmm0, 2
01BCC887: 4183f904 cmp r9d, 4
01BCC88B: 7456 je 0x1bcc8e3
01BCC88D: 4183f901 cmp r9d, 1
01BCC891: 0f851efeffff jne 0x1bcc6b5
01BCC897: 31c0 xor eax, eax
01BCC899: 4183ff01 cmp r15d, 1
01BCC89D: 745f je 0x1bcc8fe
01BCC89F: 4183ff02 cmp r15d, 2
01BCC8A3: 744a je 0x1bcc8ef
01BCC8A5: 4183ff08 cmp r15d, 8
01BCC8A9: 0f8506feffff jne 0x1bcc6b5
01BCC8AF: b001 mov al, 1
01BCC8B1: eb3c jmp 0x1bcc8ef
01BCC8B3: b903000000 mov ecx, 3
01BCC8B8: e959ffffff jmp 0x1bcc816
01BCC8BD: 4531c9 xor r9d, r9d
01BCC8C0: 85db test ebx, ebx
01BCC8C2: 0f85f0fdffff jne 0x1bcc6b8
01BCC8C8: 83fa02 cmp edx, 2
01BCC8CB: 0f85e7fdffff jne 0x1bcc6b8
01BCC8D1: 41bc00000000 mov r12d, 0
01BCC8D7: 4183f803 cmp r8d, 3
01BCC8DB: 0f85dafdffff jne 0x1bcc6bb
01BCC8E1: eb98 jmp 0x1bcc87b
01BCC8E3: 31c0 xor eax, eax
01BCC8E5: 4183ff04 cmp r15d, 4
01BCC8E9: 0f85c6fdffff jne 0x1bcc6b5
01BCC8EF: 41b401 mov r12b, 1
01BCC8F2: 4183f801 cmp r8d, 1
01BCC8F6: 0f85b9fdffff jne 0x1bcc6b5
01BCC8FC: eb03 jmp 0x1bcc901
01BCC8FE: 4531e4 xor r12d, r12d
01BCC901: 488995c0fbffff mov qword ptr [rbp - 0x440], rdx
01BCC908: c5f97eda vmovd edx, xmm3
01BCC90C: 48899570fbffff mov qword ptr [rbp - 0x490], rdx
01BCC913: 81c2ffbfffff add edx, 0xffffbfff
01BCC919: 81fa00c0ffff cmp edx, 0xffffc000
01BCC91F: 0f8290fdffff jb 0x1bcc6b5
01BCC925: c4e37916d901 vpextrd ecx, xmm3, 1
01BCC92B: 8d91ffbfffff lea edx, [rcx - 0x4001]
01BCC931: 81fa00c0ffff cmp edx, 0xffffc000
01BCC937: 0f8278fdffff jb 0x1bcc6b5
01BCC93D: 83f901 cmp ecx, 1
01BCC940: 4489858cfbffff mov dword ptr [rbp - 0x474], r8d
01BCC947: 4c898d50fbffff mov qword ptr [rbp - 0x4b0], r9
01BCC94E: 48898d78fbffff mov qword ptr [rbp - 0x488], rcx
01BCC955: 0f95c2 setne dl
01BCC958: f685a0fbffff03 test byte ptr [rbp - 0x460], 3
01BCC95F: 410f94c0 sete r8b
01BCC963: 4531c9 xor r9d, r9d
01BCC966: 4484c2 test dl, r8b
01BCC969: 0f8549fdffff jne 0x1bcc6b8
01BCC96F: 4c89a598fbffff mov qword ptr [rbp - 0x468], r12
01BCC976: 418d96ffdfffff lea edx, [r14 - 0x2001]
01BCC97D: 41bc00000000 mov r12d, 0
01BCC983: 4c89bd80fbffff mov qword ptr [rbp - 0x480], r15
01BCC98A: 81fa00e0ffff cmp edx, 0xffffe000
01BCC990: 0f8225fdffff jb 0x1bcc6bb
01BCC996: 4183fe01 cmp r14d, 1
01BCC99A: 740d je 0x1bcc9a9
01BCC99C: 83bda0fbffff02 cmp dword ptr [rbp - 0x460], 2
01BCC9A3: 0f850cfdffff jne 0x1bcc6b5
01BCC9A9: 83bdc8fbffff00 cmp dword ptr [rbp - 0x438], 0
01BCC9B0: 743a je 0x1bcc9ec
01BCC9B2: 83fb1b cmp ebx, 0x1b
01BCC9B5: 7409 je 0x1bcc9c0
01BCC9B7: 83fb18 cmp ebx, 0x18
01BCC9BA: 0f85f5fcffff jne 0x1bcc6b5
01BCC9C0: 488b8da0fbffff mov rcx, qword ptr [rbp - 0x460]
01BCC9C7: baea000000 mov edx, 0xea
01BCC9CC: 4531c9 xor r9d, r9d
01BCC9CF: 480fa3ca bt rdx, rcx
01BCC9D3: 0f83dffcffff jae 0x1bcc6b8
01BCC9D9: 83bdc8fbffff03 cmp dword ptr [rbp - 0x438], 3
01BCC9E0: 41bc00000000 mov r12d, 0
01BCC9E6: 0f87cffcffff ja 0x1bcc6bb
01BCC9EC: 488b8d78fbffff mov rcx, qword ptr [rbp - 0x488]
01BCC9F3: 4c8b8570fbffff mov r8, qword ptr [rbp - 0x490]
01BCC9FA: 4489f2 mov edx, r14d
01BCC9FD: 4439f1 cmp ecx, r14d
01BCCA00: 0f47d1 cmova edx, ecx
01BCCA03: 4139d0 cmp r8d, edx
01BCCA06: 410f47d0 cmova edx, r8d
01BCCA0A: 41b820000000 mov r8d, 0x20
01BCCA10: 83ca01 or edx, 1
01BCCA13: f30fbdd2 lzcnt edx, edx
01BCCA17: 4129d0 sub r8d, edx
01BCCA1A: 4539d0 cmp r8d, r10d
01BCCA1D: 0f8292fcffff jb 0x1bcc6b5
01BCCA23: 83bdc8fbffff00 cmp dword ptr [rbp - 0x438], 0
01BCCA2A: 0f95c2 setne dl
01BCCA2D: 4183fa01 cmp r10d, 1
01BCCA31: 410f95c0 setne r8b
01BCCA35: 4531c9 xor r9d, r9d
01BCCA38: 4484c2 test dl, r8b
01BCCA3B: 0f8577fcffff jne 0x1bcc6b8
01BCCA41: 488b8d90fbffff mov rcx, qword ptr [rbp - 0x470]
01BCCA48: 41bc00000000 mov r12d, 0
01BCCA4E: 8d91ffdfffff lea edx, [rcx - 0x2001]
01BCCA54: 81fa00e0ffff cmp edx, 0xffffe000
01BCCA5A: 0f825bfcffff jb 0x1bcc6bb
01BCCA60: 83fb18 cmp ebx, 0x18
01BCCA63: 4889b5b8fbffff mov qword ptr [rbp - 0x448], rsi
01BCCA6A: 4889bdd8fbffff mov qword ptr [rbp - 0x428], rdi
01BCCA71: c5f97f9d40fbffff vmovdqa xmmword ptr [rbp - 0x4c0], xmm3
01BCCA79: 4c8995b0fbffff mov qword ptr [rbp - 0x450], r10
01BCCA80: 44899de4fbffff mov dword ptr [rbp - 0x41c], r11d
01BCCA87: 0f94c2 sete dl
01BCCA8A: 83bd90fbffff01 cmp dword ptr [rbp - 0x470], 1
01BCCA91: 400f95c6 setne sil
01BCCA95: 83bda0fbffff02 cmp dword ptr [rbp - 0x460], 2
01BCCA9C: 400f94c7 sete dil
01BCCAA0: 4084fe test sil, dil
01BCCAA3: 0f85ab040000 jne 0x1bccf54
01BCCAA9: 229598fbffff and dl, byte ptr [rbp - 0x468]
01BCCAAF: 488bbdd8fbffff mov rdi, qword ptr [rbp - 0x428]
01BCCAB6: 488bb5b8fbffff mov rsi, qword ptr [rbp - 0x448]
01BCCABD: 448b9de4fbffff mov r11d, dword ptr [rbp - 0x41c]
01BCCAC4: 41bc00000000 mov r12d, 0
01BCCACA: 41b900000000 mov r9d, 0
01BCCAD0: 0f85e5fbffff jne 0x1bcc6bb
01BCCAD6: 83bda8fbffff02 cmp dword ptr [rbp - 0x458], 2
01BCCADD: 0f848a020000 je 0x1bccd6d
01BCCAE3: 83bda8fbffff01 cmp dword ptr [rbp - 0x458], 1
01BCCAEA: 0f846d020000 je 0x1bccd5d
01BCCAF0: 83bda8fbffff00 cmp dword ptr [rbp - 0x458], 0
01BCCAF7: 488b8db0fbffff mov rcx, qword ptr [rbp - 0x450]
01BCCAFE: 488b95c0fbffff mov rdx, qword ptr [rbp - 0x440]
01BCCB05: 0f85a8020000 jne 0x1bccdb3
01BCCB0B: 83fb1b cmp ebx, 0x1b
01BCCB0E: 0f8740040000 ja 0x1bccf54
01BCCB14: b901000009 mov ecx, 0x9000001
01BCCB19: e95d020000 jmp 0x1bccd7b
01BCCB1E: 0fb69568fbffff movzx edx, byte ptr [rbp - 0x498]
01BCCB25: 4c89cb mov rbx, r9
01BCCB28: 488d8530fcffff lea rax, [rbp - 0x3d0]
01BCCB2F: 4889b5b8fbffff mov qword ptr [rbp - 0x448], rsi
01BCCB36: 4889bdd8fbffff mov qword ptr [rbp - 0x428], rdi
01BCCB3D: 4c8d9538fcffff lea r10, [rbp - 0x3c8]
01BCCB44: 488dbd80fcffff lea rdi, [rbp - 0x380]
01BCCB4B: 4c8d85e8fbffff lea r8, [rbp - 0x418]
01BCCB52: 4c8d8d40fcffff lea r9, [rbp - 0x3c0]
01BCCB59: 4c89f6 mov rsi, r14
01BCCB5C: 4489d9 mov ecx, r11d
01BCCB5F: 50 push rax
01BCCB60: 4152 push r10
01BCCB62: 4589df mov r15d, r11d
01BCCB65: e8e69d68fe call 0x256950
01BCCB6A: 4883c410 add rsp, 0x10
01BCCB6E: 4839da cmp rdx, rbx
01BCCB71: 0f875e130000 ja 0x1bcded5
01BCCB77: 4489e1 mov ecx, r12d
01BCCB7A: 4589fb mov r11d, r15d
01BCCB7D: 48899da8fbffff mov qword ptr [rbp - 0x458], rbx
01BCCB84: 4839c8 cmp rax, rcx
01BCCB87: 440f47e0 cmova r12d, eax
01BCCB8B: 488b85d8fbffff mov rax, qword ptr [rbp - 0x428]
01BCCB92: 41f6c740 test r15b, 0x40
01BCCB96: 0f85d9000000 jne 0x1bccc75
01BCCB9C: 48c7405800000000 mov qword ptr [rax + 0x58], 0
01BCCBA4: 44896054 mov dword ptr [rax + 0x54], r12d
01BCCBA8: 0fb69568fbffff movzx edx, byte ptr [rbp - 0x498]
01BCCBAF: 4c8dbde8fbffff lea r15, [rbp - 0x418]
01BCCBB6: 4c8d9530fcffff lea r10, [rbp - 0x3d0]
01BCCBBD: 488dbd80fcffff lea rdi, [rbp - 0x380]
01BCCBC4: 488d8538fcffff lea rax, [rbp - 0x3c8]
01BCCBCB: 4c8d8d40fcffff lea r9, [rbp - 0x3c0]
01BCCBD2: 4c89f6 mov rsi, r14
01BCCBD5: 4489d9 mov ecx, r11d
01BCCBD8: 4d89f8 mov r8, r15
01BCCBDB: 4152 push r10
01BCCBDD: 50 push rax
01BCCBDE: 4489db mov ebx, r11d
01BCCBE1: e86a9d68fe call 0x256950
01BCCBE6: 4189db mov r11d, ebx
01BCCBE9: 4883c410 add rsp, 0x10
01BCCBED: 4489e0 mov eax, r12d
01BCCBF0: 488bbdd8fbffff mov rdi, qword ptr [rbp - 0x428]
01BCCBF7: b90f0000f0 mov ecx, 0xf000000f
01BCCBFC: 25000000f0 and eax, 0xf0000000
01BCCC01: 410b07 or eax, dword ptr [r15]
01BCCC04: 894754 mov dword ptr [rdi + 0x54], eax
01BCCC07: 488d8540fcffff lea rax, [rbp - 0x3c0]
01BCCC0E: 8b00 mov eax, dword ptr [rax]
01BCCC10: 234f57 and ecx, dword ptr [rdi + 0x57]
01BCCC13: c1e004 shl eax, 4
01BCCC16: 09c8 or eax, ecx
01BCCC18: b90f0000fc mov ecx, 0xfc00000f
01BCCC1D: 894757 mov dword ptr [rdi + 0x57], eax
01BCCC20: 488d8538fcffff lea rax, [rbp - 0x3c8]
01BCCC27: 8b00 mov eax, dword ptr [rax]
01BCCC29: 234f5a and ecx, dword ptr [rdi + 0x5a]
01BCCC2C: c1e004 shl eax, 4
01BCCC2F: 09c8 or eax, ecx
01BCCC31: b9ff030000 mov ecx, 0x3ff
01BCCC36: 89475a mov dword ptr [rdi + 0x5a], eax
01BCCC39: 488d8530fcffff lea rax, [rbp - 0x3d0]
01BCCC40: 8b00 mov eax, dword ptr [rax]
01BCCC42: 234f5c and ecx, dword ptr [rdi + 0x5c]
01BCCC45: c1e00a shl eax, 0xa
01BCCC48: 09c8 or eax, ecx
01BCCC4A: 89475c mov dword ptr [rdi + 0x5c], eax
01BCCC4D: 488bb5b8fbffff mov rsi, qword ptr [rbp - 0x448]
01BCCC54: 4c8b8da8fbffff mov r9, qword ptr [rbp - 0x458]
01BCCC5B: e97ffaffff jmp 0x1bcc6df
01BCCC60: 4c898da8fbffff mov qword ptr [rbp - 0x458], r9
01BCCC67: 4889b5b8fbffff mov qword ptr [rbp - 0x448], rsi
01BCCC6E: 4889bdd8fbffff mov qword ptr [rbp - 0x428], rdi
01BCCC75: 488dbd80fcffff lea rdi, [rbp - 0x380]
01BCCC7C: 488d8de8fbffff lea rcx, [rbp - 0x418]
01BCCC83: 4c8d8540fcffff lea r8, [rbp - 0x3c0]
01BCCC8A: 4c8d8d38fcffff lea r9, [rbp - 0x3c8]
01BCCC91: 4c89f6 mov rsi, r14
01BCCC94: 4489da mov edx, r11d
01BCCC97: 4489db mov ebx, r11d
01BCCC9A: e8d19968fe call 0x256670
01BCCC9F: 488bb5a8fbffff mov rsi, qword ptr [rbp - 0x458]
01BCCCA6: 89f1 mov ecx, esi
01BCCCA8: 4839ca cmp rdx, rcx
01BCCCAB: 0f872b120000 ja 0x1bcdedc
01BCCCB1: 488b8dd8fbffff mov rcx, qword ptr [rbp - 0x428]
01BCCCB8: 4589e4 mov r12d, r12d
01BCCCBB: 4189db mov r11d, ebx
01BCCCBE: 4889b5a8fbffff mov qword ptr [rbp - 0x458], rsi
01BCCCC5: 4c39e0 cmp rax, r12
01BCCCC8: 4c0f47e0 cmova r12, rax
01BCCCCC: 48c7415800000000 mov qword ptr [rcx + 0x58], 0
01BCCCD4: 44896154 mov dword ptr [rcx + 0x54], r12d
01BCCCD8: f6c320 test bl, 0x20
01BCCCDB: 0f85c7feffff jne 0x1bccba8
01BCCCE1: 4c8dbd38fcffff lea r15, [rbp - 0x3c8]
01BCCCE8: 488dbd80fcffff lea rdi, [rbp - 0x380]
01BCCCEF: 488d8de8fbffff lea rcx, [rbp - 0x418]
01BCCCF6: 4c8d8540fcffff lea r8, [rbp - 0x3c0]
01BCCCFD: 4c89f6 mov rsi, r14
01BCCD00: 4489da mov edx, r11d
01BCCD03: 4489db mov ebx, r11d
01BCCD06: 4d89f9 mov r9, r15
01BCCD09: e8629968fe call 0x256670
01BCCD0E: 4489e0 mov eax, r12d
01BCCD11: 488d8de8fbffff lea rcx, [rbp - 0x418]
01BCCD18: 488bbdd8fbffff mov rdi, qword ptr [rbp - 0x428]
01BCCD1F: 4189db mov r11d, ebx
01BCCD22: 25000000f0 and eax, 0xf0000000
01BCCD27: 0b01 or eax, dword ptr [rcx]
01BCCD29: b90f0000e0 mov ecx, 0xe000000f
01BCCD2E: 894754 mov dword ptr [rdi + 0x54], eax
01BCCD31: 488d8540fcffff lea rax, [rbp - 0x3c0]
01BCCD38: 8b00 mov eax, dword ptr [rax]
01BCCD3A: 234f57 and ecx, dword ptr [rdi + 0x57]
01BCCD3D: c1e004 shl eax, 4
01BCCD40: 09c8 or eax, ecx
01BCCD42: b91f0000c0 mov ecx, 0xc000001f
01BCCD47: 894757 mov dword ptr [rdi + 0x57], eax
01BCCD4A: 418b07 mov eax, dword ptr [r15]
01BCCD4D: 234f5a and ecx, dword ptr [rdi + 0x5a]
01BCCD50: c1e005 shl eax, 5
01BCCD53: 09c8 or eax, ecx
01BCCD55: 89475a mov dword ptr [rdi + 0x5a], eax
01BCCD58: e9f0feffff jmp 0x1bccc4d
01BCCD5D: 83fb1b cmp ebx, 0x1b
01BCCD60: 0f87ee010000 ja 0x1bccf54
01BCCD66: b927020209 mov ecx, 0x9020227
01BCCD6B: eb0e jmp 0x1bccd7b
01BCCD6D: 83fb1b cmp ebx, 0x1b
01BCCD70: 0f87de010000 ja 0x1bccf54
01BCCD76: b921020209 mov ecx, 0x9020221
01BCCD7B: 0fa3d9 bt ecx, ebx
01BCCD7E: 488bbdd8fbffff mov rdi, qword ptr [rbp - 0x428]
01BCCD85: 488bb5b8fbffff mov rsi, qword ptr [rbp - 0x448]
01BCCD8C: 448b9de4fbffff mov r11d, dword ptr [rbp - 0x41c]
01BCCD93: 488b8db0fbffff mov rcx, qword ptr [rbp - 0x450]
01BCCD9A: 488b95c0fbffff mov rdx, qword ptr [rbp - 0x440]
01BCCDA1: 41bc00000000 mov r12d, 0
01BCCDA7: 41b900000000 mov r9d, 0
01BCCDAD: 0f8308f9ffff jae 0x1bcc6bb
01BCCDB3: 84c0 test al, al
01BCCDB5: 747f je 0x1bcce36
01BCCDB7: 83f901 cmp ecx, 1
01BCCDBA: 488b8dc8fbffff mov rcx, qword ptr [rbp - 0x438]
01BCCDC1: 0f95c0 setne al
01BCCDC4: 09d1 or ecx, edx
01BCCDC6: 0f95c1 setne cl
01BCCDC9: 08c1 or cl, al
01BCCDCB: 741a je 0x1bccde7
01BCCDCD: 488bbdd8fbffff mov rdi, qword ptr [rbp - 0x428]
01BCCDD4: 488bb5b8fbffff mov rsi, qword ptr [rbp - 0x448]
01BCCDDB: 448b9de4fbffff mov r11d, dword ptr [rbp - 0x41c]
01BCCDE2: e9cef8ffff jmp 0x1bcc6b5
01BCCDE7: 83bda0fbffff02 cmp dword ptr [rbp - 0x460], 2
01BCCDEE: 488b8db0fbffff mov rcx, qword ptr [rbp - 0x450]
01BCCDF5: 753f jne 0x1bcce36
01BCCDF7: 83fb1b cmp ebx, 0x1b
01BCCDFA: 0f8754010000 ja 0x1bccf54
01BCCE00: 488bbdd8fbffff mov rdi, qword ptr [rbp - 0x428]
01BCCE07: 488bb5b8fbffff mov rsi, qword ptr [rbp - 0x448]
01BCCE0E: 448b9de4fbffff mov r11d, dword ptr [rbp - 0x41c]
01BCCE15: 488b8db0fbffff mov rcx, qword ptr [rbp - 0x450]
01BCCE1C: b801000009 mov eax, 0x9000001
01BCCE21: 41bc00000000 mov r12d, 0
01BCCE27: 41b900000000 mov r9d, 0
01BCCE2D: 0fa3d8 bt eax, ebx
01BCCE30: 0f8385f8ffff jae 0x1bcc6bb
01BCCE36: c5f96ec9 vmovd xmm1, ecx
01BCCE3A: c4e371228d90fbffff01 vpinsrd xmm1, xmm1, dword ptr [rbp - 0x470], 1
01BCCE44: c5f970c09c vpshufd xmm0, xmm0, 0x9c
01BCCE49: 89d8 mov eax, ebx
01BCCE4B: c5f97f8520fbffff vmovdqa xmmword ptr [rbp - 0x4e0], xmm0
01BCCE53: c5f97f8de0faffff vmovdqa xmmword ptr [rbp - 0x520], xmm1
01BCCE5B: 85db test ebx, ebx
01BCCE5D: 0f8411010000 je 0x1bccf74
01BCCE63: 83bdc8fbffff00 cmp dword ptr [rbp - 0x438], 0
01BCCE6A: 0f846b060000 je 0x1bcd4db
01BCCE70: 8b8dc8fbffff mov ecx, dword ptr [rbp - 0x438]
01BCCE76: 8b95c0fbffff mov edx, dword ptr [rbp - 0x440]
01BCCE7C: 488d35bd992f08 lea rsi, [rip + 0x82f99bd]
01BCCE83: 486bc93c imul rcx, rcx, 0x3c
01BCCE87: 4801ce add rsi, rcx
01BCCE8A: 488d0c52 lea rcx, [rdx + rdx*2]
01BCCE8E: 488d0c8e lea rcx, [rsi + rcx*4]
01BCCE92: 8b5108 mov edx, dword ptr [rcx + 8]
01BCCE95: 4c8b21 mov r12, qword ptr [rcx]
01BCCE98: 488d0d119c2f08 lea rcx, [rip + 0x82f9c11]
01BCCE9F: 4c8dbdb0fcffff lea r15, [rbp - 0x350]
01BCCEA6: c78598fbffff00000000 mov dword ptr [rbp - 0x468], 0
01BCCEB0: 31f6 xor esi, esi
01BCCEB2: 0fb70441 movzx eax, word ptr [rcx + rax*2]
01BCCEB6: 4c89ff mov rdi, r15
01BCCEB9: 48899518fbffff mov qword ptr [rbp - 0x4e8], rdx
01BCCEC0: ba20030000 mov edx, 0x320
01BCCEC5: 8985d4fbffff mov dword ptr [rbp - 0x42c], eax
01BCCECB: 83e006 and eax, 6
01BCCECE: 8d4c0008 lea ecx, [rax + rax + 8]
01BCCED2: b801000000 mov eax, 1
01BCCED7: c4e271f7c0 shlx eax, eax, ecx
01BCCEDC: 898d58fbffff mov dword ptr [rbp - 0x4a8], ecx
01BCCEE2: 898560fbffff mov dword ptr [rbp - 0x4a0], eax
01BCCEE8: e843a93907 call 0x8f67830
01BCCEED: 8b85a8fbffff mov eax, dword ptr [rbp - 0x458]
01BCCEF3: c5f9288520fbffff vmovapd xmm0, xmmword ptr [rbp - 0x4e0]
01BCCEFB: c5f96f9540fbffff vmovdqa xmm2, xmmword ptr [rbp - 0x4c0]
01BCCF03: c5f96f8de0faffff vmovdqa xmm1, xmmword ptr [rbp - 0x520]
01BCCF0B: 41895fd0 mov dword ptr [r15 - 0x30], ebx
01BCCF0F: 418947d4 mov dword ptr [r15 - 0x2c], eax
01BCCF13: 488b85c8fbffff mov rax, qword ptr [rbp - 0x438]
01BCCF1A: c4c1791147d8 vmovupd xmmword ptr [r15 - 0x28], xmm0
01BCCF20: c4c179d657e8 vmovq qword ptr [r15 - 0x18], xmm2
01BCCF26: 458977f0 mov dword ptr [r15 - 0x10], r14d
01BCCF2A: 418947f4 mov dword ptr [r15 - 0xc], eax
01BCCF2E: c4c179d64ff8 vmovq qword ptr [r15 - 8], xmm1
01BCCF34: 41c70700000000 mov dword ptr [r15], 0
01BCCF3B: 83fb1b cmp ebx, 0x1b
01BCCF3E: 744e je 0x1bccf8e
01BCCF40: 83fb18 cmp ebx, 0x18
01BCCF43: 7556 jne 0x1bccf9b
01BCCF45: 488b85c8fbffff mov rax, qword ptr [rbp - 0x438]
01BCCF4C: 8985b4fcffff mov dword ptr [rbp - 0x34c], eax
01BCCF52: eb47 jmp 0x1bccf9b
01BCCF54: 488bbdd8fbffff mov rdi, qword ptr [rbp - 0x428]
01BCCF5B: 488bb5b8fbffff mov rsi, qword ptr [rbp - 0x448]
01BCCF62: 448b9de4fbffff mov r11d, dword ptr [rbp - 0x41c]
01BCCF69: 4531e4 xor r12d, r12d
01BCCF6C: 4531c9 xor r9d, r9d
01BCCF6F: e947f7ffff jmp 0x1bcc6bb
01BCCF74: 8b8dc0fbffff mov ecx, dword ptr [rbp - 0x440]
01BCCF7A: 488d157f982f08 lea rdx, [rip + 0x82f987f]
01BCCF81: 488d0c49 lea rcx, [rcx + rcx*2]
01BCCF85: 488d0c8a lea rcx, [rdx + rcx*4]
01BCCF89: e904ffffff jmp 0x1bcce92
01BCCF8E: 488b85c8fbffff mov rax, qword ptr [rbp - 0x438]
01BCCF95: 898598fbffff mov dword ptr [rbp - 0x468], eax
01BCCF9B: 448b8598fbffff mov r8d, dword ptr [rbp - 0x468]
01BCCFA2: 488bbd18fbffff mov rdi, qword ptr [rbp - 0x4e8]
01BCCFA9: 4c89e0 mov rax, r12
01BCCFAC: 41bf01000000 mov r15d, 1
01BCCFB2: 488b9590fbffff mov rdx, qword ptr [rbp - 0x470]
01BCCFB9: 448b8d58fbffff mov r9d, dword ptr [rbp - 0x4a8]
01BCCFC0: 48c1e820 shr rax, 0x20
01BCCFC4: 83bda0fbffff02 cmp dword ptr [rbp - 0x460], 2
01BCCFCB: c4c241f7f7 shlx esi, r15d, edi
01BCCFD0: 448985b8fcffff mov dword ptr [rbp - 0x348], r8d
01BCCFD7: 448b8560fbffff mov r8d, dword ptr [rbp - 0x4a0]
01BCCFDE: 44898dbcfcffff mov dword ptr [rbp - 0x344], r9d
01BCCFE5: 428d4c36ff lea ecx, [rsi + r14 - 1]
01BCCFEA: 4889b540fbffff mov qword ptr [rbp - 0x4c0], rsi
01BCCFF1: c4e243f7c9 shrx ecx, ecx, edi
01BCCFF6: 0f44d1 cmove edx, ecx
01BCCFF9: 4489c1 mov ecx, r8d
01BCCFFC: 448985c0fcffff mov dword ptr [rbp - 0x340], r8d
01BCD003: 48898da8fbffff mov qword ptr [rbp - 0x458], rcx
01BCD00A: 48898dc8fcffff mov qword ptr [rbp - 0x338], rcx
01BCD011: 488b8db0fbffff mov rcx, qword ptr [rbp - 0x450]
01BCD018: 48899590fbffff mov qword ptr [rbp - 0x470], rdx
01BCD01F: 898dd0fcffff mov dword ptr [rbp - 0x330], ecx
01BCD025: 4489a5d4fcffff mov dword ptr [rbp - 0x32c], r12d
01BCD02C: 8985d8fcffff mov dword ptr [rbp - 0x328], eax
01BCD032: c4c219f7cf shlx ecx, r15d, r12d
01BCD037: c4c279f7c7 shlx eax, r15d, eax
01BCD03C: 89bddcfcffff mov dword ptr [rbp - 0x324], edi
01BCD042: 898de0fcffff mov dword ptr [rbp - 0x320], ecx
01BCD048: 8985e4fcffff mov dword ptr [rbp - 0x31c], eax
01BCD04E: 89b5e8fcffff mov dword ptr [rbp - 0x318], esi
01BCD054: 48898d98fbffff mov qword ptr [rbp - 0x468], rcx
01BCD05B: 48898520fbffff mov qword ptr [rbp - 0x4e0], rax
01BCD062: 8995ecfcffff mov dword ptr [rbp - 0x314], edx
01BCD068: 85db test ebx, ebx
01BCD06A: 0f84fa000000 je 0x1bcd16a
01BCD070: f685d4fbffff01 test byte ptr [rbp - 0x42c], 1
01BCD077: 0f859f020000 jne 0x1bcd31c
01BCD07D: 8b858cfbffff mov eax, dword ptr [rbp - 0x474]
01BCD083: 0faf8570fbffff imul eax, dword ptr [rbp - 0x490]
01BCD08A: 488b8d80fbffff mov rcx, qword ptr [rbp - 0x480]
01BCD091: 31d2 xor edx, edx
01BCD093: 8d4408ff lea eax, [rax + rcx - 1]
01BCD097: f7f1 div ecx
01BCD099: 48898558fbffff mov qword ptr [rbp - 0x4a8], rax
01BCD0A0: 488b8d50fbffff mov rcx, qword ptr [rbp - 0x4b0]
01BCD0A7: 488b8578fbffff mov rax, qword ptr [rbp - 0x488]
01BCD0AE: 31d2 xor edx, edx
01BCD0B0: 8d4401ff lea eax, [rcx + rax - 1]
01BCD0B4: f7f1 div ecx
01BCD0B6: 48898560fbffff mov qword ptr [rbp - 0x4a0], rax
01BCD0BD: 488b85c8fbffff mov rax, qword ptr [rbp - 0x438]
01BCD0C4: 488b8dc0fbffff mov rcx, qword ptr [rbp - 0x440]
01BCD0CB: 83bdb0fbffff01 cmp dword ptr [rbp - 0x450], 1
01BCD0D2: 8d0408 lea eax, [rax + rcx]
01BCD0D5: 0f854e040000 jne 0x1bcd529
01BCD0DB: 488bbd58fbffff mov rdi, qword ptr [rbp - 0x4a8]
01BCD0E2: 488b9598fbffff mov rdx, qword ptr [rbp - 0x468]
01BCD0E9: 488bb520fbffff mov rsi, qword ptr [rbp - 0x4e0]
01BCD0F0: 4c8b8560fbffff mov r8, qword ptr [rbp - 0x4a0]
01BCD0F7: 8d4c3aff lea ecx, [rdx + rdi - 1]
01BCD0FB: f7da neg edx
01BCD0FD: 89bd00fdffff mov dword ptr [rbp - 0x300], edi
01BCD103: 44898504fdffff mov dword ptr [rbp - 0x2fc], r8d
01BCD10A: 4489b508fdffff mov dword ptr [rbp - 0x2f8], r14d
01BCD111: 21ca and edx, ecx
01BCD113: 428d4c06ff lea ecx, [rsi + r8 - 1]
01BCD118: f7de neg esi
01BCD11A: 89950cfdffff mov dword ptr [rbp - 0x2f4], edx
01BCD120: 21ce and esi, ecx
01BCD122: 488b8d18fbffff mov rcx, qword ptr [rbp - 0x4e8]
01BCD129: 89b510fdffff mov dword ptr [rbp - 0x2f0], esi
01BCD12F: c4e2f1f7ca shlx rcx, rdx, rcx
01BCD134: 480fafce imul rcx, rsi
01BCD138: c462f9f7d1 shlx r10, rcx, rax
01BCD13D: 488b8d40fbffff mov rcx, qword ptr [rbp - 0x4c0]
01BCD144: 428d4431ff lea eax, [rcx + r14 - 1]
01BCD149: f7d9 neg ecx
01BCD14B: 21c1 and ecx, eax
01BCD14D: 898d14fdffff mov dword ptr [rbp - 0x2ec], ecx
01BCD153: 4c899520fdffff mov qword ptr [rbp - 0x2e0], r10
01BCD15A: 48c78528fdffff00000000 mov qword ptr [rbp - 0x2d8], 0
01BCD165: e93e030000 jmp 0x1bcd4a8
01BCD16A: 488b8d80fbffff mov rcx, qword ptr [rbp - 0x480]
01BCD171: 488bb550fbffff mov rsi, qword ptr [rbp - 0x4b0]
01BCD178: 4c8ba5c0fbffff mov r12, qword ptr [rbp - 0x440]
01BCD17F: 4403a5c8fbffff add r12d, dword ptr [rbp - 0x438]
01BCD186: 31d2 xor edx, edx
01BCD188: 4c8d9d2cfdffff lea r11, [rbp - 0x2d4]
01BCD18F: 31db xor ebx, ebx
01BCD191: 8d41ff lea eax, [rcx - 1]
01BCD194: 8985a0fbffff mov dword ptr [rbp - 0x460], eax
01BCD19A: 8d46ff lea eax, [rsi - 1]
01BCD19D: 4c89a5c0fbffff mov qword ptr [rbp - 0x440], r12
01BCD1A4: 898540fbffff mov dword ptr [rbp - 0x4c0], eax
01BCD1AA: 488b8578fbffff mov rax, qword ptr [rbp - 0x488]
01BCD1B1: 8d4406ff lea eax, [rsi + rax - 1]
01BCD1B5: f7f6 div esi
01BCD1B7: 448b958cfbffff mov r10d, dword ptr [rbp - 0x474]
01BCD1BE: 31d2 xor edx, edx
01BCD1C0: 89c7 mov edi, eax
01BCD1C2: 4489d0 mov eax, r10d
01BCD1C5: 0faf8570fbffff imul eax, dword ptr [rbp - 0x490]
01BCD1CC: ffcf dec edi
01BCD1CE: 8d4408ff lea eax, [rax + rcx - 1]
01BCD1D2: f7f1 div ecx
01BCD1D4: ffc8 dec eax
01BCD1D6: 89bdd4fbffff mov dword ptr [rbp - 0x42c], edi
01BCD1DC: 31c9 xor ecx, ecx
01BCD1DE: 488985c8fbffff mov qword ptr [rbp - 0x438], rax
01BCD1E5: 488b8598fbffff mov rax, qword ptr [rbp - 0x468]
01BCD1EC: 4189c4 mov r12d, eax
01BCD1EF: 41f7dc neg r12d
01BCD1F2: c4e273f78570fbffff shrx eax, dword ptr [rbp - 0x490], ecx
01BCD1FB: 31d2 xor edx, edx
01BCD1FD: 410fafc2 imul eax, r10d
01BCD201: 0385a0fbffff add eax, dword ptr [rbp - 0x460]
01BCD207: f7b580fbffff div dword ptr [rbp - 0x480]
01BCD20D: c46273f78d78fbffff shrx r9d, dword ptr [rbp - 0x488], ecx
01BCD216: 44038d40fbffff add r9d, dword ptr [rbp - 0x4c0]
01BCD21D: 31d2 xor edx, edx
01BCD21F: 89c7 mov edi, eax
01BCD221: 4489c8 mov eax, r9d
01BCD224: f7f6 div esi
01BCD226: 31d2 xor edx, edx
01BCD228: 4189c0 mov r8d, eax
01BCD22B: 89f8 mov eax, edi
01BCD22D: 41f7f2 div r10d
01BCD230: c4c273f7c6 shrx eax, r14d, ecx
01BCD235: 29d7 sub edi, edx
01BCD237: c4c271f7d7 shlx edx, r15d, ecx
01BCD23C: 410f44ff cmove edi, r15d
01BCD240: 4439ce cmp esi, r9d
01BCD243: 41897bd4 mov dword ptr [r11 - 0x2c], edi
01BCD247: 488bbdc8fbffff mov rdi, qword ptr [rbp - 0x438]
01BCD24E: 450f47c7 cmova r8d, r15d
01BCD252: 4439f8 cmp eax, r15d
01BCD255: 83d000 adc eax, 0
01BCD258: 458943d8 mov dword ptr [r11 - 0x28], r8d
01BCD25C: 41b800000000 mov r8d, 0
01BCD262: 418943dc mov dword ptr [r11 - 0x24], eax
01BCD266: c4e273f78588fbffff shrx eax, dword ptr [rbp - 0x478], ecx
01BCD26F: 01d7 add edi, edx
01BCD271: 0395d4fbffff add edx, dword ptr [rbp - 0x42c]
01BCD277: c4e273f7ff shrx edi, edi, ecx
01BCD27C: c4e273f7d2 shrx edx, edx, ecx
01BCD281: 4439fa cmp edx, r15d
01BCD284: 83d200 adc edx, 0
01BCD287: ffc0 inc eax
01BCD289: 4429ff sub edi, r15d
01BCD28C: 410f42f8 cmovb edi, r8d
01BCD290: 03bd98fbffff add edi, dword ptr [rbp - 0x468]
01BCD296: 48ffc1 inc rcx
01BCD299: 4421e7 and edi, r12d
01BCD29C: 41897be0 mov dword ptr [r11 - 0x20], edi
01BCD2A0: 418953e4 mov dword ptr [r11 - 0x1c], edx
01BCD2A4: 480faffa imul rdi, rdx
01BCD2A8: 488b95c0fbffff mov rdx, qword ptr [rbp - 0x440]
01BCD2AF: 418943e8 mov dword ptr [r11 - 0x18], eax
01BCD2B3: c4e2e9f7c7 shlx rax, rdi, rdx
01BCD2B8: 498943f4 mov qword ptr [r11 - 0xc], rax
01BCD2BC: 49c743fc00000000 mov qword ptr [r11 - 4], 0
01BCD2C4: 4801c3 add rbx, rax
01BCD2C7: 4983c330 add r11, 0x30
01BCD2CB: 48398db0fbffff cmp qword ptr [rbp - 0x450], rcx
01BCD2D2: 0f851affffff jne 0x1bcd1f2
01BCD2D8: 488b85b0fbffff mov rax, qword ptr [rbp - 0x450]
01BCD2DF: 448ba590fbffff mov r12d, dword ptr [rbp - 0x470]
01BCD2E6: 48899df0fcffff mov qword ptr [rbp - 0x310], rbx
01BCD2ED: 31c9 xor ecx, ecx
01BCD2EF: ffc8 dec eax
01BCD2F1: 4c0fafe3 imul r12, rbx
01BCD2F5: 48c1e004 shl rax, 4
01BCD2F9: 488d0440 lea rax, [rax + rax*2]
01BCD2FD: 48898c0518fdffff mov qword ptr [rbp + rax - 0x2e8], rcx
01BCD305: 48038c0520fdffff add rcx, qword ptr [rbp + rax - 0x2e0]
01BCD30D: 4883c0d0 add rax, -0x30
01BCD311: 4883f8d0 cmp rax, -0x30
01BCD315: 75e6 jne 0x1bcd2fd
01BCD317: e99e010000 jmp 0x1bcd4ba
01BCD31C: 488b8d80fbffff mov rcx, qword ptr [rbp - 0x480]
01BCD323: 4c8bbd50fbffff mov r15, qword ptr [rbp - 0x4b0]
01BCD32A: 4c8b9db0fbffff mov r11, qword ptr [rbp - 0x450]
01BCD331: 31d2 xor edx, edx
01BCD333: 4531d2 xor r10d, r10d
01BCD336: 8d41ff lea eax, [rcx - 1]
01BCD339: 41ffcb dec r11d
01BCD33C: 898588fbffff mov dword ptr [rbp - 0x478], eax
01BCD342: 418d47ff lea eax, [r15 - 1]
01BCD346: 8985a0fbffff mov dword ptr [rbp - 0x460], eax
01BCD34C: 488b8578fbffff mov rax, qword ptr [rbp - 0x488]
01BCD353: 418d4407ff lea eax, [r15 + rax - 1]
01BCD358: 41f7f7 div r15d
01BCD35B: 8bb58cfbffff mov esi, dword ptr [rbp - 0x474]
01BCD361: 31d2 xor edx, edx
01BCD363: 89c7 mov edi, eax
01BCD365: 89f0 mov eax, esi
01BCD367: 0faf8570fbffff imul eax, dword ptr [rbp - 0x490]
01BCD36E: ffcf dec edi
01BCD370: 8d4408ff lea eax, [rax + rcx - 1]
01BCD374: f7f1 div ecx
01BCD376: ffc8 dec eax
01BCD378: 4c8ba520fbffff mov r12, qword ptr [rbp - 0x4e0]
01BCD37F: b901000000 mov ecx, 1
01BCD384: 89bdc8fbffff mov dword ptr [rbp - 0x438], edi
01BCD38A: 488985b0fbffff mov qword ptr [rbp - 0x450], rax
01BCD391: 488b8598fbffff mov rax, qword ptr [rbp - 0x468]
01BCD398: f7d8 neg eax
01BCD39A: 898540fbffff mov dword ptr [rbp - 0x4c0], eax
01BCD3A0: 8b85c0fbffff mov eax, dword ptr [rbp - 0x440]
01BCD3A6: 4489e3 mov ebx, r12d
01BCD3A9: f7db neg ebx
01BCD3AB: 488985c0fbffff mov qword ptr [rbp - 0x440], rax
01BCD3B2: 4c89d8 mov rax, r11
01BCD3B5: 48c1e004 shl rax, 4
01BCD3B9: 4c8d3440 lea r14, [rax + rax*2]
01BCD3BD: c4e223f78570fbffff shrx eax, dword ptr [rbp - 0x490], r11d
01BCD3C6: 31d2 xor edx, edx
01BCD3C8: 0fafc6 imul eax, esi
01BCD3CB: 038588fbffff add eax, dword ptr [rbp - 0x478]
01BCD3D1: f7b580fbffff div dword ptr [rbp - 0x480]
01BCD3D7: c46223f78d78fbffff shrx r9d, dword ptr [rbp - 0x488], r11d
01BCD3E0: 44038da0fbffff add r9d, dword ptr [rbp - 0x460]
01BCD3E7: 31d2 xor edx, edx
01BCD3E9: 89c7 mov edi, eax
01BCD3EB: 4489c8 mov eax, r9d
01BCD3EE: 41f7f7 div r15d
01BCD3F1: 31d2 xor edx, edx
01BCD3F3: 4189c0 mov r8d, eax
01BCD3F6: 89f8 mov eax, edi
01BCD3F8: f7f6 div esi
01BCD3FA: c4e221f7c1 shlx eax, ecx, r11d
01BCD3FF: 29d7 sub edi, edx
01BCD401: 488b95b0fbffff mov rdx, qword ptr [rbp - 0x450]
01BCD408: 0f44f9 cmove edi, ecx
01BCD40B: 4539cf cmp r15d, r9d
01BCD40E: 440f47c1 cmova r8d, ecx
01BCD412: 4289bc3500fdffff mov dword ptr [rbp + r14 - 0x300], edi
01BCD41A: bf00000000 mov edi, 0
01BCD41F: 4689843504fdffff mov dword ptr [rbp + r14 - 0x2fc], r8d
01BCD427: 42898c3508fdffff mov dword ptr [rbp + r14 - 0x2f8], ecx
01BCD42F: 01c2 add edx, eax
01BCD431: 0385c8fbffff add eax, dword ptr [rbp - 0x438]
01BCD437: c4e223f7d2 shrx edx, edx, r11d
01BCD43C: 29ca sub edx, ecx
01BCD43E: 0f42d7 cmovb edx, edi
01BCD441: 039598fbffff add edx, dword ptr [rbp - 0x468]
01BCD447: 239540fbffff and edx, dword ptr [rbp - 0x4c0]
01BCD44D: c4e223f7c0 shrx eax, eax, r11d
01BCD452: 29c8 sub eax, ecx
01BCD454: 0f42c7 cmovb eax, edi
01BCD457: 41ffcb dec r11d
01BCD45A: 4401e0 add eax, r12d
01BCD45D: 21d8 and eax, ebx
01BCD45F: 428994350cfdffff mov dword ptr [rbp + r14 - 0x2f4], edx
01BCD467: 4289843510fdffff mov dword ptr [rbp + r14 - 0x2f0], eax
01BCD46F: 480fafc2 imul rax, rdx
01BCD473: 488b95c0fbffff mov rdx, qword ptr [rbp - 0x440]
01BCD47A: 42898c3514fdffff mov dword ptr [rbp + r14 - 0x2ec], ecx
01BCD482: 4e89943518fdffff mov qword ptr [rbp + r14 - 0x2e8], r10
01BCD48A: c4e2e9f7c0 shlx rax, rax, rdx
01BCD48F: 4a89843520fdffff mov qword ptr [rbp + r14 - 0x2e0], rax
01BCD497: 4901c2 add r10, rax
01BCD49A: 4983c6d0 add r14, -0x30
01BCD49E: 4983fed0 cmp r14, -0x30
01BCD4A2: 0f8515ffffff jne 0x1bcd3bd
01BCD4A8: 448ba590fbffff mov r12d, dword ptr [rbp - 0x470]
01BCD4AF: 4c8995f0fcffff mov qword ptr [rbp - 0x310], r10
01BCD4B6: 4d0fafe2 imul r12, r10
01BCD4BA: 488bbdd8fbffff mov rdi, qword ptr [rbp - 0x428]
01BCD4C1: 488bb5b8fbffff mov rsi, qword ptr [rbp - 0x448]
01BCD4C8: 448b9de4fbffff mov r11d, dword ptr [rbp - 0x41c]
01BCD4CF: 4c8b8da8fbffff mov r9, qword ptr [rbp - 0x458]
01BCD4D6: e9e0f1ffff jmp 0x1bcc6bb
01BCD4DB: 83bda0fbffff02 cmp dword ptr [rbp - 0x460], 2
01BCD4E2: 488d0dc7952f08 lea rcx, [rip + 0x82f95c7]
01BCD4E9: 0fb71441 movzx edx, word ptr [rcx + rax*2]
01BCD4ED: 400f94c6 sete sil
01BCD4F1: f6c230 test dl, 0x30
01BCD4F4: 0f95c1 setne cl
01BCD4F7: 4020f1 and cl, sil
01BCD4FA: f6c202 test dl, 2
01BCD4FD: 0f85f4000000 jne 0x1bcd5f7
01BCD503: 8bb5c0fbffff mov esi, dword ptr [rbp - 0x440]
01BCD509: 488d3476 lea rsi, [rsi + rsi*2]
01BCD50D: f6c204 test dl, 4
01BCD510: 0f852d010000 jne 0x1bcd643
01BCD516: 488d1513952f08 lea rdx, [rip + 0x82f9513]
01BCD51D: 488d3d4c952f08 lea rdi, [rip + 0x82f954c]
01BCD524: e928010000 jmp 0x1bcd651
01BCD529: 83bda0fbffff02 cmp dword ptr [rbp - 0x460], 2
01BCD530: 8bbdd4fbffff mov edi, dword ptr [rbp - 0x42c]
01BCD536: 0f94c1 sete cl
01BCD539: 40f6c730 test dil, 0x30
01BCD53D: 0f95c2 setne dl
01BCD540: 20ca and dl, cl
01BCD542: 488b8d20fbffff mov rcx, qword ptr [rbp - 0x4e0]
01BCD549: 89ce mov esi, ecx
01BCD54B: 488b8d98fbffff mov rcx, qword ptr [rbp - 0x468]
01BCD552: 40f6c708 test dil, 8
01BCD556: 7452 je 0x1bcd5aa
01BCD558: 488b8d20fbffff mov rcx, qword ptr [rbp - 0x4e0]
01BCD55F: 83bdc0fbffff01 cmp dword ptr [rbp - 0x440], 1
01BCD566: 89ce mov esi, ecx
01BCD568: 488b8d98fbffff mov rcx, qword ptr [rbp - 0x468]
01BCD56F: 7739 ja 0x1bcd5aa
01BCD571: 83bdc8fbffff00 cmp dword ptr [rbp - 0x438], 0
01BCD578: 0f8494040000 je 0x1bcda12
01BCD57E: 8b8dc8fbffff mov ecx, dword ptr [rbp - 0x438]
01BCD584: 488d35b5922f08 lea rsi, [rip + 0x82f92b5]
01BCD58B: 486bc93c imul rcx, rcx, 0x3c
01BCD58F: 488d4c3118 lea rcx, [rcx + rsi + 0x18]
01BCD594: 488b31 mov rsi, qword ptr [rcx]
01BCD597: bf01000000 mov edi, 1
01BCD59C: c4e249f7cf shlx ecx, edi, esi
01BCD5A1: 48c1ee20 shr rsi, 0x20
01BCD5A5: c4e249f7f7 shlx esi, edi, esi
01BCD5AA: f685d4fbffff04 test byte ptr [rbp - 0x42c], 4
01BCD5B1: 448b8dc0fbffff mov r9d, dword ptr [rbp - 0x440]
01BCD5B8: 400f94c7 sete dil
01BCD5BC: 4020d7 and dil, dl
01BCD5BF: 4189f8 mov r8d, edi
01BCD5C2: 4180f001 xor r8b, 1
01BCD5C6: 84d2 test dl, dl
01BCD5C8: 7454 je 0x1bcd61e
01BCD5CA: f685d4fbffff04 test byte ptr [rbp - 0x42c], 4
01BCD5D1: 4b8d1489 lea rdx, [r9 + r9*4]
01BCD5D5: 0f858c000000 jne 0x1bcd667
01BCD5DB: 4c8d0dae962f08 lea r9, [rip + 0x82f96ae]
01BCD5E2: 498d14d1 lea rdx, [r9 + rdx*8]
01BCD5E6: 488995c8fbffff mov qword ptr [rbp - 0x438], rdx
01BCD5ED: ba05000000 mov edx, 5
01BCD5F2: e9a1000000 jmp 0x1bcd698
01BCD5F7: 8b95c0fbffff mov edx, dword ptr [rbp - 0x440]
01BCD5FD: 488d352c932f08 lea rsi, [rip + 0x82f932c]
01BCD604: 488d3d65932f08 lea rdi, [rip + 0x82f9365]
01BCD60B: 84c9 test cl, cl
01BCD60D: 480f45fe cmovne rdi, rsi
01BCD611: 488d1452 lea rdx, [rdx + rdx*2]
01BCD615: 488d0c97 lea rcx, [rdi + rdx*4]
01BCD619: e974f8ffff jmp 0x1bcce92
01BCD61E: f685d4fbffff04 test byte ptr [rbp - 0x42c], 4
01BCD625: 7554 jne 0x1bcd67b
01BCD627: 41c1e106 shl r9d, 6
01BCD62B: 488d150e992f08 lea rdx, [rip + 0x82f990e]
01BCD632: 4c01ca add rdx, r9
01BCD635: 488995c8fbffff mov qword ptr [rbp - 0x438], rdx
01BCD63C: ba08000000 mov edx, 8
01BCD641: eb55 jmp 0x1bcd698
01BCD643: 488d1566932f08 lea rdx, [rip + 0x82f9366]
01BCD64A: 488d3d9f932f08 lea rdi, [rip + 0x82f939f]
01BCD651: 84c9 test cl, cl
01BCD653: 480f45fa cmovne rdi, rdx
01BCD657: 488d0cb7 lea rcx, [rdi + rsi*4]
01BCD65B: e932f8ffff jmp 0x1bcce92
01BCD660: e89bb33907 call 0x8f68a00
01BCD665: 0f0b ud2
01BCD667: c1e204 shl edx, 4
01BCD66A: 4c8d0d8f942f08 lea r9, [rip + 0x82f948f]
01BCD671: 4901d1 add r9, rdx
01BCD674: ba0a000000 mov edx, 0xa
01BCD679: eb16 jmp 0x1bcd691
01BCD67B: 4b8d1449 lea rdx, [r9 + r9*2]
01BCD67F: 4c8d0dda962f08 lea r9, [rip + 0x82f96da]
01BCD686: c1e205 shl edx, 5
01BCD689: 4901d1 add r9, rdx
01BCD68C: ba0c000000 mov edx, 0xc
01BCD691: 4c898dc8fbffff mov qword ptr [rbp - 0x438], r9
01BCD698: c4e23bf7c9 shrx ecx, ecx, r8d
01BCD69D: 48899538fbffff mov qword ptr [rbp - 0x4c8], rdx
01BCD6A4: 488b9580fbffff mov rdx, qword ptr [rbp - 0x480]
01BCD6AB: 4c8bbdb0fbffff mov r15, qword ptr [rbp - 0x450]
01BCD6B2: 89c0 mov eax, eax
01BCD6B4: 4c8d952cfdffff lea r10, [rbp - 0x2d4]
01BCD6BB: 48c785a0fbffff00000000 mov qword ptr [rbp - 0x460], 0
01BCD6C6: 4531e4 xor r12d, r12d
01BCD6C9: 898d10fbffff mov dword ptr [rbp - 0x4f0], ecx
01BCD6CF: 488b8d58fbffff mov rcx, qword ptr [rbp - 0x4a8]
01BCD6D6: 488985d8faffff mov qword ptr [rbp - 0x528], rax
01BCD6DD: 488b8540fbffff mov rax, qword ptr [rbp - 0x4c0]
01BCD6E4: f7d8 neg eax
01BCD6E6: 89850cfbffff mov dword ptr [rbp - 0x4f4], eax
01BCD6EC: ffca dec edx
01BCD6EE: 4c89bdc0fbffff mov qword ptr [rbp - 0x440], r15
01BCD6F5: 4c8bbd50fbffff mov r15, qword ptr [rbp - 0x4b0]
01BCD6FC: ffc9 dec ecx
01BCD6FE: 8995d4fbffff mov dword ptr [rbp - 0x42c], edx
01BCD704: 488b9550fbffff mov rdx, qword ptr [rbp - 0x4b0]
01BCD70B: 48898d58fbffff mov qword ptr [rbp - 0x4a8], rcx
01BCD712: 488b8d60fbffff mov rcx, qword ptr [rbp - 0x4a0]
01BCD719: ffca dec edx
01BCD71B: ffc9 dec ecx
01BCD71D: 8995e0faffff mov dword ptr [rbp - 0x520], edx
01BCD723: c4e243f7d6 shrx edx, esi, edi
01BCD728: be01000000 mov esi, 1
01BCD72D: 48898d60fbffff mov qword ptr [rbp - 0x4a0], rcx
01BCD734: 488b8d98fbffff mov rcx, qword ptr [rbp - 0x468]
01BCD73B: 899514fbffff mov dword ptr [rbp - 0x4ec], edx
01BCD741: 8d51ff lea edx, [rcx - 1]
01BCD744: f7d9 neg ecx
01BCD746: 898d00fbffff mov dword ptr [rbp - 0x500], ecx
01BCD74C: 488b8d20fbffff mov rcx, qword ptr [rbp - 0x4e0]
01BCD753: 8995fcfaffff mov dword ptr [rbp - 0x504], edx
01BCD759: 8d51ff lea edx, [rcx - 1]
01BCD75C: f7d9 neg ecx
01BCD75E: 898d08fbffff mov dword ptr [rbp - 0x4f8], ecx
01BCD764: 31c9 xor ecx, ecx
01BCD766: 899504fbffff mov dword ptr [rbp - 0x4fc], edx
01BCD76C: 488b9558fbffff mov rdx, qword ptr [rbp - 0x4a8]
01BCD773: c4e271f7c6 shlx eax, esi, ecx
01BCD778: 01c2 add edx, eax
01BCD77A: c4e273f7da shrx ebx, edx, ecx
01BCD77F: 83fb01 cmp ebx, 1
01BCD782: 83d300 adc ebx, 0
01BCD785: 038560fbffff add eax, dword ptr [rbp - 0x4a0]
01BCD78B: c46273f7d8 shrx r11d, eax, ecx
01BCD790: 488b85c0fbffff mov rax, qword ptr [rbp - 0x440]
01BCD797: 4183fb01 cmp r11d, 1
01BCD79B: 4183d300 adc r11d, 0
01BCD79F: 483b8538fbffff cmp rax, qword ptr [rbp - 0x4c8]
01BCD7A6: 7715 ja 0x1bcd7bd
01BCD7A8: 3b9d10fbffff cmp ebx, dword ptr [rbp - 0x4f0]
01BCD7AE: 770d ja 0x1bcd7bd
01BCD7B0: 443b9d14fbffff cmp r11d, dword ptr [rbp - 0x4ec]
01BCD7B7: 0f86f3000000 jbe 0x1bcd8b0
01BCD7BD: c4e273f78570fbffff shrx eax, dword ptr [rbp - 0x490], ecx
01BCD7C6: 8bb58cfbffff mov esi, dword ptr [rbp - 0x474]
01BCD7CC: 31d2 xor edx, edx
01BCD7CE: 0fafc6 imul eax, esi
01BCD7D1: 0385d4fbffff add eax, dword ptr [rbp - 0x42c]
01BCD7D7: f7b580fbffff div dword ptr [rbp - 0x480]
01BCD7DD: c46273f78d78fbffff shrx r9d, dword ptr [rbp - 0x488], ecx
01BCD7E6: 44038de0faffff add r9d, dword ptr [rbp - 0x520]
01BCD7ED: 31d2 xor edx, edx
01BCD7EF: 89c7 mov edi, eax
01BCD7F1: 4489c8 mov eax, r9d
01BCD7F4: 41f7f7 div r15d
01BCD7F7: 31d2 xor edx, edx
01BCD7F9: 4189c0 mov r8d, eax
01BCD7FC: 89f8 mov eax, edi
01BCD7FE: f7f6 div esi
01BCD800: c4c273f7c6 shrx eax, r14d, ecx
01BCD805: be01000000 mov esi, 1
01BCD80A: 29d7 sub edi, edx
01BCD80C: ba01000000 mov edx, 1
01BCD811: 0f44fa cmove edi, edx
01BCD814: 4539cf cmp r15d, r9d
01BCD817: 440f47c2 cmova r8d, edx
01BCD81B: 39d0 cmp eax, edx
01BCD81D: c4e273f79588fbffff shrx edx, dword ptr [rbp - 0x478], ecx
01BCD826: 41897ad4 mov dword ptr [r10 - 0x2c], edi
01BCD82A: 83d000 adc eax, 0
01BCD82D: 039dfcfaffff add ebx, dword ptr [rbp - 0x504]
01BCD833: 44039d04fbffff add r11d, dword ptr [rbp - 0x4fc]
01BCD83A: 039540fbffff add edx, dword ptr [rbp - 0x4c0]
01BCD840: 458942d8 mov dword ptr [r10 - 0x28], r8d
01BCD844: ffc1 inc ecx
01BCD846: 239d00fbffff and ebx, dword ptr [rbp - 0x500]
01BCD84C: 44239d08fbffff and r11d, dword ptr [rbp - 0x4f8]
01BCD853: 23950cfbffff and edx, dword ptr [rbp - 0x4f4]
01BCD859: 418942dc mov dword ptr [r10 - 0x24], eax
01BCD85D: 488b8518fbffff mov rax, qword ptr [rbp - 0x4e8]
01BCD864: c4e2f9f7c3 shlx rax, rbx, rax
01BCD869: 41895ae0 mov dword ptr [r10 - 0x20], ebx
01BCD86D: 45895ae4 mov dword ptr [r10 - 0x1c], r11d
01BCD871: 418952e8 mov dword ptr [r10 - 0x18], edx
01BCD875: 488b95d8faffff mov rdx, qword ptr [rbp - 0x528]
01BCD87C: 490fafc3 imul rax, r11
01BCD880: c4e2e9f7c0 shlx rax, rax, rdx
01BCD885: 498942f4 mov qword ptr [r10 - 0xc], rax
01BCD889: 49c742fc00000000 mov qword ptr [r10 - 4], 0
01BCD891: 4901c4 add r12, rax
01BCD894: 4983c230 add r10, 0x30
01BCD898: 48ff8dc0fbffff dec qword ptr [rbp - 0x440]
01BCD89F: 0f85c7feffff jne 0x1bcd76c
01BCD8A5: 488b85b0fbffff mov rax, qword ptr [rbp - 0x450]
01BCD8AC: 89c1 mov ecx, eax
01BCD8AE: eb11 jmp 0x1bcd8c1
01BCD8B0: 488bb5a8fbffff mov rsi, qword ptr [rbp - 0x458]
01BCD8B7: 4901f4 add r12, rsi
01BCD8BA: 4889b5a0fbffff mov qword ptr [rbp - 0x460], rsi
01BCD8C1: 4c89e0 mov rax, r12
01BCD8C4: 4c89a5f0fcffff mov qword ptr [rbp - 0x310], r12
01BCD8CB: 4c63a590fbffff movsxd r12, dword ptr [rbp - 0x470]
01BCD8D2: 4c0fafe0 imul r12, rax
01BCD8D6: 89c8 mov eax, ecx
01BCD8D8: ffc8 dec eax
01BCD8DA: 4c89a5f8fcffff mov qword ptr [rbp - 0x308], r12
01BCD8E1: 898dd0fcffff mov dword ptr [rbp - 0x330], ecx
01BCD8E7: 7832 js 0x1bcd91b
01BCD8E9: 89c0 mov eax, eax
01BCD8EB: 48c1e004 shl rax, 4
01BCD8EF: 488d0440 lea rax, [rax + rax*2]
01BCD8F3: 488b95a0fbffff mov rdx, qword ptr [rbp - 0x460]
01BCD8FA: 4889940518fdffff mov qword ptr [rbp + rax - 0x2e8], rdx
01BCD902: 4803940520fdffff add rdx, qword ptr [rbp + rax - 0x2e0]
01BCD90A: 4883c0d0 add rax, -0x30
01BCD90E: 488995a0fbffff mov qword ptr [rbp - 0x460], rdx
01BCD915: 4883f8d0 cmp rax, -0x30
01BCD919: 75d8 jne 0x1bcd8f3
01BCD91B: 3b8db0fbffff cmp ecx, dword ptr [rbp - 0x450]
01BCD921: 0f8393fbffff jae 0x1bcd4ba
01BCD927: 4189c8 mov r8d, ecx
01BCD92A: 4c8b9d80fbffff mov r11, qword ptr [rbp - 0x480]
01BCD931: 488b9d50fbffff mov rbx, qword ptr [rbp - 0x4b0]
01BCD938: 488d8d80fcffff lea rcx, [rbp - 0x380]
01BCD93F: 41ba01000000 mov r10d, 1
01BCD945: 4b8d0440 lea rax, [r8 + r8*2]
01BCD949: 48c1e004 shl rax, 4
01BCD94D: 4c8d8c0880000000 lea r9, [rax + rcx + 0x80]
01BCD955: c4e23bf78d70fbffff shrx ecx, dword ptr [rbp - 0x490], r8d
01BCD95E: 31d2 xor edx, edx
01BCD960: 0faf8d8cfbffff imul ecx, dword ptr [rbp - 0x474]
01BCD967: 038dd4fbffff add ecx, dword ptr [rbp - 0x42c]
01BCD96D: 89c8 mov eax, ecx
01BCD96F: 41f7f3 div r11d
01BCD972: c4e23bf7bd78fbffff shrx edi, dword ptr [rbp - 0x488], r8d
01BCD97B: 03bde0faffff add edi, dword ptr [rbp - 0x520]
01BCD981: 31d2 xor edx, edx
01BCD983: 89c6 mov esi, eax
01BCD985: 89f8 mov eax, edi
01BCD987: f7f3 div ebx
01BCD989: 4139cb cmp r11d, ecx
01BCD98C: c4c23bf7ce shrx ecx, r14d, r8d
01BCD991: 410f47f2 cmova esi, r10d
01BCD995: 39fb cmp ebx, edi
01BCD997: 418931 mov dword ptr [r9], esi
01BCD99A: 410f47c2 cmova eax, r10d
01BCD99E: 4439d1 cmp ecx, r10d
01BCD9A1: 41894104 mov dword ptr [r9 + 4], eax
01BCD9A5: 488b8598fbffff mov rax, qword ptr [rbp - 0x468]
01BCD9AC: 83d100 adc ecx, 0
01BCD9AF: 49ffc0 inc r8
01BCD9B2: 41894908 mov dword ptr [r9 + 8], ecx
01BCD9B6: 488b8da8fbffff mov rcx, qword ptr [rbp - 0x458]
01BCD9BD: 4189410c mov dword ptr [r9 + 0xc], eax
01BCD9C1: 488b8520fbffff mov rax, qword ptr [rbp - 0x4e0]
01BCD9C8: 41894110 mov dword ptr [r9 + 0x10], eax
01BCD9CC: 488b8540fbffff mov rax, qword ptr [rbp - 0x4c0]
01BCD9D3: 41894114 mov dword ptr [r9 + 0x14], eax
01BCD9D7: 49c7411800000000 mov qword ptr [r9 + 0x18], 0
01BCD9DF: 49894920 mov qword ptr [r9 + 0x20], rcx
01BCD9E3: 488b8dc8fbffff mov rcx, qword ptr [rbp - 0x438]
01BCD9EA: 488b11 mov rdx, qword ptr [rcx]
01BCD9ED: 4883c108 add rcx, 8
01BCD9F1: 48898dc8fbffff mov qword ptr [rbp - 0x438], rcx
01BCD9F8: 49895128 mov qword ptr [r9 + 0x28], rdx
01BCD9FC: 4983c130 add r9, 0x30
01BCDA00: 4c3985b0fbffff cmp qword ptr [rbp - 0x450], r8
01BCDA07: 0f8548ffffff jne 0x1bcd955
01BCDA0D: e9a8faffff jmp 0x1bcd4ba
01BCDA12: f685d4fbffff02 test byte ptr [rbp - 0x42c], 2
01BCDA19: 7519 jne 0x1bcda34
01BCDA1B: f685d4fbffff04 test byte ptr [rbp - 0x42c], 4
01BCDA22: 752d jne 0x1bcda51
01BCDA24: 488d3505902f08 lea rsi, [rip + 0x82f9005]
01BCDA2B: 488d0d3e902f08 lea rcx, [rip + 0x82f903e]
01BCDA32: eb0e jmp 0x1bcda42
01BCDA34: 488d35f58e2f08 lea rsi, [rip + 0x82f8ef5]
01BCDA3B: 488d0d2e8f2f08 lea rcx, [rip + 0x82f8f2e]
01BCDA42: 84d2 test dl, dl
01BCDA44: 480f45ce cmovne rcx, rsi
01BCDA48: 4883c118 add rcx, 0x18
01BCDA4C: e943fbffff jmp 0x1bcd594
01BCDA51: 488d35588f2f08 lea rsi, [rip + 0x82f8f58]
01BCDA58: 488d0d918f2f08 lea rcx, [rip + 0x82f8f91]
01BCDA5F: ebe1 jmp 0x1bcda42
01BCDA61: cd41 int 0x41
01BCDA63: 4585e4 test r12d, r12d
01BCDA66: 0f84a3010000 je 0x1bcdc0f
01BCDA6C: 8a4710 mov al, byte ptr [rdi + 0x10]
01BCDA6F: 4589e5 mov r13d, r12d
01BCDA72: 4589cc mov r12d, r9d
01BCDA75: 4c89ad90fbffff mov qword ptr [rbp - 0x470], r13
01BCDA7C: a808 test al, 8
01BCDA7E: 7418 je 0x1bcda98
01BCDA80: 4983c57f add r13, 0x7f
01BCDA84: b980000000 mov ecx, 0x80
01BCDA89: 4983e580 and r13, 0xffffffffffffff80
01BCDA8D: 4981fc81000000 cmp r12, 0x81
01BCDA94: 4c0f42e1 cmovb r12, rcx
01BCDA98: 44899de4fbffff mov dword ptr [rbp - 0x41c], r11d
01BCDA9F: 4889bdd8fbffff mov qword ptr [rbp - 0x428], rdi
01BCDAA6: 4d85ed test r13, r13
01BCDAA9: 0f8460010000 je 0x1bcdc0f
01BCDAAF: 2402 and al, 2
01BCDAB1: 488d0df036bc0c lea rcx, [rip + 0xcbc36f0]
01BCDAB8: 4889f3 mov rbx, rsi
01BCDABB: 4c89ee mov rsi, r13
01BCDABE: 4c89e2 mov rdx, r12
01BCDAC1: 3402 xor al, 2
01BCDAC3: 0fb6c0 movzx eax, al
01BCDAC6: 4c8b7cc108 mov r15, qword ptr [rcx + rax*8 + 8]
01BCDACB: 498b07 mov rax, qword ptr [r15]
01BCDACE: 4c89ff mov rdi, r15
01BCDAD1: ff10 call qword ptr [rax]
01BCDAD3: 4885c0 test rax, rax
01BCDAD6: 0f842c010000 je 0x1bcdc08
01BCDADC: 488bbdd8fbffff mov rdi, qword ptr [rbp - 0x428]
01BCDAE3: 804f1004 or byte ptr [rdi + 0x10], 4
01BCDAE7: 4885db test rbx, rbx
01BCDAEA: 0f841becffff je 0x1bcc70b
01BCDAF0: 4c8b2b mov r13, qword ptr [rbx]
01BCDAF3: 4d85ed test r13, r13
01BCDAF6: 0f840fecffff je 0x1bcc70b
01BCDAFC: 0fb6573f movzx edx, byte ptr [rdi + 0x3f]
01BCDB00: 8b8de4fbffff mov ecx, dword ptr [rbp - 0x41c]
01BCDB06: 4c8dbde8fbffff lea r15, [rbp - 0x418]
01BCDB0D: 4c89f6 mov rsi, r14
01BCDB10: 41b802000000 mov r8d, 2
01BCDB16: 4989c4 mov r12, rax
01BCDB19: 4c89ff mov rdi, r15
01BCDB1C: e84fbc64fe call 0x219770
01BCDB21: 418b4f28 mov ecx, dword ptr [r15 + 0x28]
01BCDB25: c5f957c0 vxorpd xmm0, xmm0, xmm0
01BCDB29: c5fd118554fcffff vmovupd ymmword ptr [rbp - 0x3ac], ymm0
01BCDB31: c5fd118540fcffff vmovupd ymmword ptr [rbp - 0x3c0], ymm0
01BCDB39: 4885c9 test rcx, rcx
01BCDB3C: 0f84cd000000 je 0x1bcdc0f
01BCDB42: 83bd08fcffff00 cmp dword ptr [rbp - 0x3f8], 0
01BCDB49: 0f84c0000000 je 0x1bcdc0f
01BCDB4F: 8b85fcfbffff mov eax, dword ptr [rbp - 0x404]
01BCDB55: ffc8 dec eax
01BCDB57: 3dff3f0000 cmp eax, 0x3fff
01BCDB5C: 0f87ad000000 ja 0x1bcdc0f
01BCDB62: 8b8500fcffff mov eax, dword ptr [rbp - 0x400]
01BCDB68: ffc8 dec eax
01BCDB6A: 3dff3f0000 cmp eax, 0x3fff
01BCDB6F: 0f879a000000 ja 0x1bcdc0f
01BCDB75: 8b8504fcffff mov eax, dword ptr [rbp - 0x3fc]
01BCDB7B: 8d50ff lea edx, [rax - 1]
01BCDB7E: 81faff1f0000 cmp edx, 0x1fff
01BCDB84: 0f8785000000 ja 0x1bcdc0f
01BCDB8A: 8b950cfcffff mov edx, dword ptr [rbp - 0x3f4]
01BCDB90: 8d72ff lea esi, [rdx - 1]
01BCDB93: 81fe00200000 cmp esi, 0x2000
01BCDB99: 400f93c6 setae sil
01BCDB9D: 81f9b7000000 cmp ecx, 0xb7
01BCDBA3: 400f93c7 setae dil
01BCDBA7: 4008f7 or dil, sil
01BCDBAA: 7563 jne 0x1bcdc0f
01BCDBAC: 488d35ed752f08 lea rsi, [rip + 0x82f75ed]
01BCDBB3: 488b0cce mov rcx, qword ptr [rsi + rcx*8]
01BCDBB7: 83f93c cmp ecx, 0x3c
01BCDBBA: 7753 ja 0x1bcdc0f
01BCDBBC: 83e13f and ecx, 0x3f
01BCDBBF: 488d359a7b2f08 lea rsi, [rip + 0x82f7b9a]
01BCDBC6: 488d0c89 lea rcx, [rcx + rcx*4]
01BCDBCA: c4e27931044e vpmovzxbd xmm0, dword ptr [rsi + rcx*2]
01BCDBD0: 8b8df8fbffff mov ecx, dword ptr [rbp - 0x408]
01BCDBD6: 83f90b cmp ecx, 0xb
01BCDBD9: 7565 jne 0x1bcdc40
01BCDBDB: 69caabaaaaaa imul ecx, edx, 0xaaaaaaab
01BCDBE1: c4e37bf0c901 rorx ecx, ecx, 1
01BCDBE7: 81f9aaaaaa2a cmp ecx, 0x2aaaaaaa
01BCDBED: 7720 ja 0x1bcdc0f
01BCDBEF: 8b8d18fcffff mov ecx, dword ptr [rbp - 0x3e8]
01BCDBF5: 8b951cfcffff mov edx, dword ptr [rbp - 0x3e4]
01BCDBFB: 898d40fcffff mov dword ptr [rbp - 0x3c0], ecx
01BCDC01: b903000000 mov ecx, 3
01BCDC06: eb52 jmp 0x1bcdc5a
01BCDC08: 41807f1801 cmp byte ptr [r15 + 0x18], 1
01BCDC0D: 7407 je 0x1bcdc16
01BCDC0F: 31c0 xor eax, eax
01BCDC11: e9fbeaffff jmp 0x1bcc711
01BCDC16: 488d1dd3ff510c lea rbx, [rip + 0xc51ffd3]
01BCDC1D: 4889df mov rdi, rbx
01BCDC20: e82b3443fe call 0x1050
01BCDC25: 498b07 mov rax, qword ptr [r15]
01BCDC28: 4c89ff mov rdi, r15
01BCDC2B: 4c89ee mov rsi, r13
01BCDC2E: 4c89e2 mov rdx, r12
01BCDC31: ff5030 call qword ptr [rax + 0x30]
01BCDC34: cd41 int 0x41
01BCDC36: 4889df mov rdi, rbx
01BCDC39: e8c23343fe call 0x1000
01BCDC3E: ebcf jmp 0x1bcdc0f
01BCDC40: 8bb518fcffff mov esi, dword ptr [rbp - 0x3e8]
01BCDC46: 8b951cfcffff mov edx, dword ptr [rbp - 0x3e4]
01BCDC4C: 83c1f8 add ecx, -8
01BCDC4F: 89b540fcffff mov dword ptr [rbp - 0x3c0], esi
01BCDC55: 83f908 cmp ecx, 8
01BCDC58: 73b5 jae 0x1bcdc0f
01BCDC5A: 8d72ff lea esi, [rdx - 1]
01BCDC5D: 31ff xor edi, edi
01BCDC5F: 89c9 mov ecx, ecx
01BCDC61: 4c8b85fcfbffff mov r8, qword ptr [rbp - 0x404]
01BCDC68: c5f970c09c vpshufd xmm0, xmm0, 0x9c
01BCDC6D: 83fe03 cmp esi, 3
01BCDC70: 488d3549e30b08 lea rsi, [rip + 0x80be349]
01BCDC77: 0f42fa cmovb edi, edx
01BCDC7A: 8b0c8e mov ecx, dword ptr [rsi + rcx*4]
01BCDC7D: 4883bd20fcffff00 cmp qword ptr [rbp - 0x3e0], 0
01BCDC85: 488b9508fcffff mov rdx, qword ptr [rbp - 0x3f8]
01BCDC8C: 488db540fcffff lea rsi, [rbp - 0x3c0]
01BCDC93: 894e04 mov dword ptr [rsi + 4], ecx
01BCDC96: c5fa7f4608 vmovdqu xmmword ptr [rsi + 8], xmm0
01BCDC9B: 4c894618 mov qword ptr [rsi + 0x18], r8
01BCDC9F: 894620 mov dword ptr [rsi + 0x20], eax
01BCDCA2: 897e24 mov dword ptr [rsi + 0x24], edi
01BCDCA5: 488dbd80fcffff lea rdi, [rbp - 0x380]
01BCDCAC: 48895628 mov qword ptr [rsi + 0x28], rdx
01BCDCB0: 0f954630 setne byte ptr [rsi + 0x30]
01BCDCB4: e8271277ff call 0x133eee0
01BCDCB9: 85c0 test eax, eax
01BCDCBB: 0f854effffff jne 0x1bcdc0f
01BCDCC1: 488b8dd8fbffff mov rcx, qword ptr [rbp - 0x428]
01BCDCC8: 8a413e mov al, byte ptr [rcx + 0x3e]
01BCDCCB: 0fb7513c movzx edx, word ptr [rcx + 0x3c]
01BCDCCF: 3c03 cmp al, 3
01BCDCD1: 400f95c6 setne sil
01BCDCD5: 6685d2 test dx, dx
01BCDCD8: 0f94c1 sete cl
01BCDCDB: 4084ce test sil, cl
01BCDCDE: 0f85c3010000 jne 0x1bcdea7
01BCDCE4: 488b8dd8fbffff mov rcx, qword ptr [rbp - 0x428]
01BCDCEB: 48c78568fbffff00000000 mov qword ptr [rbp - 0x498], 0
01BCDCF6: 8a4942 mov cl, byte ptr [rcx + 0x42]
01BCDCF9: 84c9 test cl, cl
01BCDCFB: 0f84b5010000 je 0x1bcdeb6
01BCDD01: 488d9d08fdffff lea rbx, [rbp - 0x2f8]
01BCDD08: 4531ff xor r15d, r15d
01BCDD0B: 4c89f7 mov rdi, r14
01BCDD0E: 4489fe mov esi, r15d
01BCDD11: 488b9568fbffff mov rdx, qword ptr [rbp - 0x498]
01BCDD18: e873606800 call 0x2253d90
01BCDD1D: 488b95d8fbffff mov rdx, qword ptr [rbp - 0x428]
01BCDD24: b901000000 mov ecx, 1
01BCDD29: 807a3e03 cmp byte ptr [rdx + 0x3e], 3
01BCDD2D: 0f8487010000 je 0x1bcdeba
01BCDD33: 488b95d8fbffff mov rdx, qword ptr [rbp - 0x428]
01BCDD3A: 408a723f mov sil, byte ptr [rdx + 0x3f]
01BCDD3E: 0fb77a38 movzx edi, word ptr [rdx + 0x38]
01BCDD42: 0fb7523a movzx edx, word ptr [rdx + 0x3a]
01BCDD46: 448d46ba lea r8d, [rsi - 0x46]
01BCDD4A: 448d4ea2 lea r9d, [rsi - 0x5e]
01BCDD4E: c4e203f7d2 shrx edx, edx, r15d
01BCDD53: 4180f80f cmp r8b, 0xf
01BCDD57: 410f92c0 setb r8b
01BCDD5B: 4180f906 cmp r9b, 6
01BCDD5F: 410f92c1 setb r9b
01BCDD63: 4508c1 or r9b, r8b
01BCDD66: 448d4687 lea r8d, [rsi - 0x79]
01BCDD6A: 4180f804 cmp r8b, 4
01BCDD6E: 410f92c0 setb r8b
01BCDD72: 4508c8 or r8b, r9b
01BCDD75: 83fa01 cmp edx, 1
01BCDD78: c46203f7cf shrx r9d, edi, r15d
01BCDD7D: 450fb6c0 movzx r8d, r8b
01BCDD81: 478d0440 lea r8d, [r8 + r8*2]
01BCDD85: 4411c2 adc edx, r8d
01BCDD88: 4183f901 cmp r9d, 1
01BCDD8C: 4183d100 adc r9d, 0
01BCDD90: 4084f6 test sil, sil
01BCDD93: 0f8ed6000000 jle 0x1bcde6f
01BCDD99: 40fece dec sil
01BCDD9C: 488d3d9dfe2b08 lea rdi, [rip + 0x82bfe9d]
01BCDDA3: 400fb6f6 movzx esi, sil
01BCDDA7: 8b34b7 mov esi, dword ptr [rdi + rsi*4]
01BCDDAA: 89c7 mov edi, eax
01BCDDAC: c4e238f2c2 andn eax, r8d, edx
01BCDDB1: 4501c1 add r9d, r8d
01BCDDB4: 448b53fc mov r10d, dword ptr [rbx - 4]
01BCDDB8: c78548fcffff00000000 mov dword ptr [rbp - 0x3b8], 0
01BCDDC2: 48c78540fcffff00000000 mov qword ptr [rbp - 0x3c0], 0
01BCDDCD: 480fafc8 imul rcx, rax
01BCDDD1: c4c238f2c1 andn eax, r8d, r9d
01BCDDD6: 4c01ef add rdi, r13
01BCDDD9: 0fafc6 imul eax, esi
01BCDDDC: 480fafc1 imul rax, rcx
01BCDDE0: b903200000 mov ecx, 0x2003
01BCDDE5: c4e2f0f7f0 bextr rsi, rax, rcx
01BCDDEA: 8b43f8 mov eax, dword ptr [rbx - 8]
01BCDDED: 8b8db8fcffff mov ecx, dword ptr [rbp - 0x348]
01BCDDF3: 89854cfcffff mov dword ptr [rbp - 0x3b4], eax
01BCDDF9: 44899550fcffff mov dword ptr [rbp - 0x3b0], r10d
01BCDE00: 85c9 test ecx, ecx
01BCDE02: 7472 je 0x1bcde76
01BCDE04: ba01000000 mov edx, 1
01BCDE09: c4e271f7ca shlx ecx, edx, ecx
01BCDE0E: 4c0fafd0 imul r10, rax
01BCDE12: 898d54fcffff mov dword ptr [rbp - 0x3ac], ecx
01BCDE18: 4883ec08 sub rsp, 8
01BCDE1C: 488b8d90fbffff mov rcx, qword ptr [rbp - 0x470]
01BCDE23: 4c89e2 mov rdx, r12
01BCDE26: 4c8d8580fcffff lea r8, [rbp - 0x380]
01BCDE2D: 4c8d8d40fcffff lea r9, [rbp - 0x3c0]
01BCDE34: 6a01 push 1
01BCDE36: 4152 push r10
01BCDE38: 50 push rax
01BCDE39: ffb568fbffff push qword ptr [rbp - 0x498]
01BCDE3F: 4157 push r15
01BCDE41: e8da4c1202 call 0x3cf2b20
01BCDE46: 4883c430 add rsp, 0x30
01BCDE4A: 85c0 test eax, eax
01BCDE4C: 0f85bdfdffff jne 0x1bcdc0f
01BCDE52: 488b85d8fbffff mov rax, qword ptr [rbp - 0x428]
01BCDE59: 49ffc7 inc r15
01BCDE5C: 4883c330 add rbx, 0x30
01BCDE60: 0fb64842 movzx ecx, byte ptr [rax + 0x42]
01BCDE64: 4939cf cmp r15, rcx
01BCDE67: 0f829efeffff jb 0x1bcdd0b
01BCDE6D: eb0b jmp 0x1bcde7a
01BCDE6F: 31f6 xor esi, esi
01BCDE71: e934ffffff jmp 0x1bcddaa
01BCDE76: 8b0b mov ecx, dword ptr [rbx]
01BCDE78: eb94 jmp 0x1bcde0e
01BCDE7A: 488b95d8fbffff mov rdx, qword ptr [rbp - 0x428]
01BCDE81: 8a423e mov al, byte ptr [rdx + 0x3e]
01BCDE84: 0fb7523c movzx edx, word ptr [rdx + 0x3c]
01BCDE88: 3c03 cmp al, 3
01BCDE8A: 741b je 0x1bcdea7
01BCDE8C: 488bbd68fbffff mov rdi, qword ptr [rbp - 0x498]
01BCDE93: 0fb7f2 movzx esi, dx
01BCDE96: ffc7 inc edi
01BCDE98: 4889bd68fbffff mov qword ptr [rbp - 0x498], rdi
01BCDE9F: 39f7 cmp edi, esi
01BCDEA1: 0f8252feffff jb 0x1bcdcf9
01BCDEA7: 488bbdd8fbffff mov rdi, qword ptr [rbp - 0x428]
01BCDEAE: 4c89e0 mov rax, r12
01BCDEB1: e955e8ffff jmp 0x1bcc70b
01BCDEB6: 31c9 xor ecx, ecx
01BCDEB8: ebce jmp 0x1bcde88
01BCDEBA: 488b8dd8fbffff mov rcx, qword ptr [rbp - 0x428]
01BCDEC1: 0fb7493c movzx ecx, word ptr [rcx + 0x3c]
01BCDEC5: c4e203f7c9 shrx ecx, ecx, r15d
01BCDECA: 83f901 cmp ecx, 1
01BCDECD: 83d100 adc ecx, 0
01BCDED0: e95efeffff jmp 0x1bcdd33
01BCDED5: 89d3 mov ebx, edx
01BCDED7: e99becffff jmp 0x1bccb77
01BCDEDC: 89d6 mov esi, edx
01BCDEDE: e9ceedffff jmp 0x1bcccb1
