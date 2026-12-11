00136AE0 55 push rbp
00136AE1 4889e5 mov rbp, rsp
00136AE4 4157 push r15
00136AE6 4156 push r14
00136AE8 4155 push r13
00136AEA 4154 push r12
00136AEC 53 push rbx
00136AED 4883e4e0 and rsp, 0xffffffffffffffe0
00136AF1 4881ec60030000 sub rsp, 0x360
00136AF8 4c8b05a9342b0a mov r8, qword ptr [rip + 0xa2b34a9]
00136AFF 48833dc1312b0a00 cmp qword ptr [rip + 0xa2b31c1], 0
00136B07 498b00 mov rax, qword ptr [r8]
00136B0A 4889842440030000 mov qword ptr [rsp + 0x340], rax
00136B12 0f857c150000 jne 0x138094
00136B18 64488b042500000000 mov rax, qword ptr fs:[0]
00136B21 4c8b88e0ffffff mov r9, qword ptr [rax - 0x20]
00136B28 64488b042500000000 mov rax, qword ptr fs:[0]
00136B31 4889b8e0ffffff mov qword ptr [rax - 0x20], rdi
00136B38 4885ff test rdi, rdi
00136B3B 0f84b6080000 je 0x1373f7
00136B41 8a87cc060000 mov al, byte ptr [rdi + 0x6cc]
00136B47 64488b0c2500000000 mov rcx, qword ptr fs:[0]
00136B50 8881c0f5ffff mov byte ptr [rcx - 0xa40], al
00136B56 4084f6 test sil, sil
00136B59 0f8450080000 je 0x1373af
00136B5F 48833d61312b0a00 cmp qword ptr [rip + 0xa2b3161], 0
00136B67 4889f8 mov rax, rdi
00136B6A 0f8558150000 jne 0x1380c8
00136B70 64488b0c2500000000 mov rcx, qword ptr fs:[0]
00136B79 4839f8 cmp rax, rdi
00136B7C 0f94c0 sete al
00136B7F 4c8bb1d8ffffff mov r14, qword ptr [rcx - 0x28]
00136B86 4d85f6 test r14, r14
00136B89 0f95c1 setne cl
00136B8C 20c1 and cl, al
00136B8E 80f901 cmp cl, 1
00136B91 0f8483080000 je 0x13741a
00136B97 48833d4198290e00 cmp qword ptr [rip + 0xe299841], 0
00136B9F 0f840a080000 je 0x1373af
00136BA5 64488b042500000000 mov rax, qword ptr fs:[0]
00136BAE 80b83fefffff00 cmp byte ptr [rax - 0x10c1], 0
00136BB5 0f84e7130000 je 0x137fa2
00136BBB 64488b042500000000 mov rax, qword ptr fs:[0]
00136BC4 0fb78070eeffff movzx eax, word ptr [rax - 0x1190]
00136BCB a801 test al, 1
00136BCD 742b je 0x136bfa
00136BCF a820 test al, 0x20
00136BD1 7527 jne 0x136bfa
00136BD3 64488b0c2500000000 mov rcx, qword ptr fs:[0]
00136BDC 8b9174eeffff mov edx, dword ptr [rcx - 0x118c]
00136BE2 c1e205 shl edx, 5
00136BE5 83e220 and edx, 0x20
00136BE8 4883f230 xor rdx, 0x30
00136BEC 83bc1180eeffff00 cmp dword ptr [rcx + rdx - 0x1180], 0
00136BF4 0f8543130000 jne 0x137f3d
00136BFA c5fa1087d0060000 vmovss xmm0, dword ptr [rdi + 0x6d0]
00136C02 c5fa108fd4060000 vmovss xmm1, dword ptr [rdi + 0x6d4]
00136C0A 80bf1407000001 cmp byte ptr [rdi + 0x714], 1
00136C11 0f85490e0000 jne 0x137a60
00136C17 c5f25cd0 vsubss xmm2, xmm1, xmm0
00136C1B c5fb10aff0060000 vmovsd xmm5, qword ptr [rdi + 0x6f0]
00136C23 c5f25eca vdivss xmm1, xmm1, xmm2
00136C27 c4e2791815f051b409 vbroadcastss xmm2, dword ptr [rip + 0x9b451f0]
00136C30 c5f857c2 vxorps xmm0, xmm0, xmm2
00136C34 c5f259c0 vmulss xmm0, xmm1, xmm0
00136C38 c57057da vxorps xmm11, xmm1, xmm2
00136C3C c5fa108fc0000000 vmovss xmm1, dword ptr [rdi + 0xc0]
00136C44 c4e37121b7d000000010 vinsertps xmm6, xmm1, dword ptr [rdi + 0xd0], 0x10
00136C4E c5fb108ff8060000 vmovsd xmm1, qword ptr [rdi + 0x6f8]
00136C56 c5fb109708070000 vmovsd xmm2, qword ptr [rdi + 0x708]
00136C5E c5fa10bfc4000000 vmovss xmm7, dword ptr [rdi + 0xc4]
00136C66 c57a108fc8000000 vmovss xmm9, dword ptr [rdi + 0xc8]
00136C6E c57a1087d4000000 vmovss xmm8, dword ptr [rdi + 0xd4]
00136C76 c57a1097d8000000 vmovss xmm10, dword ptr [rdi + 0xd8]
00136C7E c4635121e020 vinsertps xmm12, xmm5, xmm0, 0x20
00136C84 48833d4c302b0a00 cmp qword ptr [rip + 0xa2b304c], 0
00136C8C c5e858c9 vaddps xmm1, xmm2, xmm1
00136C90 c5f059cd vmulps xmm1, xmm1, xmm5
00136C94 c5f059d6 vmulps xmm2, xmm1, xmm6
00136C98 c5c259c1 vmulss xmm0, xmm7, xmm1
00136C9C c5eb7cd2 vhaddps xmm2, xmm2, xmm2
00136CA0 c5ea5c9fe0000000 vsubss xmm3, xmm2, dword ptr [rdi + 0xe0]
00136CA8 c5fa16d1 vmovshdup xmm2, xmm1
00136CAC c5b259c9 vmulss xmm1, xmm9, xmm1
00136CB0 c4e239b9c2 vfmadd231ss xmm0, xmm8, xmm2
00136CB5 c5fa5ca7e4000000 vsubss xmm4, xmm0, dword ptr [rdi + 0xe4]
00136CBD c4e229b9ca vfmadd231ss xmm1, xmm10, xmm2
00136CC2 c5f25c97e8000000 vsubss xmm2, xmm1, dword ptr [rdi + 0xe8]
00136CCA 0f8524140000 jne 0x1380f4
00136CD0 64488b042500000000 mov rax, qword ptr fs:[0]
00136CD9 48833def2f2b0a00 cmp qword ptr [rip + 0xa2b2fef], 0
00136CE1 c4c31921c330 vinsertps xmm0, xmm12, xmm11, 0x30
00136CE7 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
00136CEE 0f85be140000 jne 0x1381b2
00136CF4 64488b042500000000 mov rax, qword ptr fs:[0]
00136CFD 49bf0000000000010000 movabs r15, 0x10000000000
00136D07 4c8d3532f4ef0b lea r14, [rip + 0xbeff432]
00136D0E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
00136D15 4801d8 add rax, rbx
00136D18 488d04c0 lea rax, [rax + rax*8]
00136D1C c1e005 shl eax, 5
00136D1F 48833d992f2b0a00 cmp qword ptr [rip + 0xa2b2f99], 0
00136D27 c4a178110430 vmovups xmmword ptr [rax + r14], xmm0
00136D2D 0f852b150000 jne 0x13825e
00136D33 64488b042500000000 mov rax, qword ptr fs:[0]
00136D3C 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
00136D43 4885c0 test rax, rax
00136D46 7404 je 0x136d4c
00136D48 4c097820 or qword ptr [rax + 0x20], r15
00136D4C 48833d14302b0a00 cmp qword ptr [rip + 0xa2b3014], 0
00136D54 0f8512160000 jne 0x13836c
00136D5A 64488b042500000000 mov rax, qword ptr fs:[0]
00136D63 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
00136D6A 4885c0 test rax, rax
00136D6D 7404 je 0x136d73
00136D6F 4c097820 or qword ptr [rax + 0x20], r15
00136D73 48833d552f2b0a00 cmp qword ptr [rip + 0xa2b2f55], 0
00136D7B c4c34121c010 vinsertps xmm0, xmm7, xmm8, 0x10
00136D81 c4c33121ca10 vinsertps xmm1, xmm9, xmm10, 0x10
00136D87 0f85ed160000 jne 0x13847a
00136D8D 64488b042500000000 mov rax, qword ptr fs:[0]
00136D96 c5c859f5 vmulps xmm6, xmm6, xmm5
00136D9A c5f859fd vmulps xmm7, xmm0, xmm5
00136D9E c5f059ed vmulps xmm5, xmm1, xmm5
00136DA2 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
00136DA9 4883f801 cmp rax, 1
00136DAD 0f8536110000 jne 0x137ee9
00136DB3 48833d1d2f2b0a00 cmp qword ptr [rip + 0xa2b2f1d], 0
00136DBB 0f85251a0000 jne 0x1387e6
00136DC1 64488b0c2500000000 mov rcx, qword ptr fs:[0]
00136DCA 48833dfe2e2b0a00 cmp qword ptr [rip + 0xa2b2efe], 0
00136DD2 0fb699bcfeffff movzx ebx, byte ptr [rcx - 0x144]
00136DD9 0f85751b0000 jne 0x138954
00136DDF 4801c3 add rbx, rax
00136DE2 488d0d17fcef0b lea rcx, [rip + 0xbeffc17]
00136DE9 804c990108 or byte ptr [rcx + rbx*4 + 1], 8
00136DEE 804c991508 or byte ptr [rcx + rbx*4 + 0x15], 8
00136DF3 488d0506fcef0b lea rax, [rip + 0xbeffc06]
00136DFA 804c982908 or byte ptr [rax + rbx*4 + 0x29], 8
00136DFF 64488b042500000000 mov rax, qword ptr fs:[0]
00136E08 48833dc02e2b0a00 cmp qword ptr [rip + 0xa2b2ec0], 0
00136E10 c4e34921c320 vinsertps xmm0, xmm6, xmm3, 0x20
00136E16 c4e34121cc20 vinsertps xmm1, xmm7, xmm4, 0x20
00136E1C 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
00136E23 0f85c7160000 jne 0x1384f0
00136E29 64488b042500000000 mov rax, qword ptr fs:[0]
00136E32 c4e37921c130 vinsertps xmm0, xmm0, xmm1, 0x30
00136E38 c5f0c6c9e9 vshufps xmm1, xmm1, xmm1, 0xe9
00136E3D c4e37d18c901 vinsertf128 ymm1, ymm0, xmm1, 1
00136E43 c4e37d18c501 vinsertf128 ymm0, ymm0, xmm5, 1
00136E49 c5f5c6c002 vshufpd ymm0, ymm1, ymm0, 2
00136E4E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
00136E55 4801d8 add rax, rbx
00136E58 488d04c0 lea rax, [rax + rax*8]
00136E5C c1e005 shl eax, 5
00136E5F 48833d592e2b0a00 cmp qword ptr [rip + 0xa2b2e59], 0
00136E67 c4a17d11443010 vmovupd ymmword ptr [rax + r14 + 0x10], ymm0
00136E6E c4a17a11543030 vmovss dword ptr [rax + r14 + 0x30], xmm2
00136E75 0f85cb160000 jne 0x138546
00136E7B 64488b042500000000 mov rax, qword ptr fs:[0]
00136E84 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
00136E8B 4885c0 test rax, rax
00136E8E 7404 je 0x136e94
00136E90 4c097820 or qword ptr [rax + 0x20], r15
00136E94 48833dcc2e2b0a00 cmp qword ptr [rip + 0xa2b2ecc], 0
00136E9C 0f85f5160000 jne 0x138597
00136EA2 64488b042500000000 mov rax, qword ptr fs:[0]
00136EAB 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
00136EB2 4885c0 test rax, rax
00136EB5 7404 je 0x136ebb
00136EB7 4c097820 or qword ptr [rax + 0x20], r15
00136EBB 48833d0d2e2b0a00 cmp qword ptr [rip + 0xa2b2e0d], 0
00136EC3 0f851f170000 jne 0x1385e8
00136EC9 64488b042500000000 mov rax, qword ptr fs:[0]
00136ED2 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
00136ED9 4883f801 cmp rax, 1
00136EDD 0f85510f0000 jne 0x137e34
00136EE3 48833ded2d2b0a00 cmp qword ptr [rip + 0xa2b2ded], 0
00136EEB 0f854e1c0000 jne 0x138b3f
00136EF1 64488b0c2500000000 mov rcx, qword ptr fs:[0]
00136EFA 48833dce2d2b0a00 cmp qword ptr [rip + 0xa2b2dce], 0
00136F02 0fb699bcfeffff movzx ebx, byte ptr [rcx - 0x144]
00136F09 0f851d1d0000 jne 0x138c2c
00136F0F 4801c3 add rbx, rax
00136F12 488d0de7faef0b lea rcx, [rip + 0xbeffae7]
00136F19 804c990108 or byte ptr [rcx + rbx*4 + 1], 8
00136F1E 804c991508 or byte ptr [rcx + rbx*4 + 0x15], 8
00136F23 488d05d6faef0b lea rax, [rip + 0xbeffad6]
00136F2A c4e279180d5148b409 vbroadcastss xmm1, dword ptr [rip + 0x9b44851]
00136F33 804c982908 or byte ptr [rax + rbx*4 + 0x29], 8
00136F38 c5fb108720070000 vmovsd xmm0, qword ptr [rdi + 0x720]
00136F40 c5f858c1 vaddps xmm0, xmm0, xmm1
00136F44 c4e37908d00b vroundps xmm2, xmm0, 0xb
00136F4A 64488b042500000000 mov rax, qword ptr fs:[0]
00136F53 48833d752d2b0a00 cmp qword ptr [rip + 0xa2b2d75], 0
00136F5B 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
00136F62 0f859c160000 jne 0x138604
00136F68 64488b042500000000 mov rax, qword ptr fs:[0]
00136F71 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
00136F78 4801d8 add rax, rbx
00136F7B 488d04c0 lea rax, [rax + rax*8]
00136F7F c1e005 shl eax, 5
00136F82 c4a17a10443044 vmovss xmm0, dword ptr [rax + r14 + 0x44]
00136F89 c5f82ec2 vucomiss xmm0, xmm2
00136F8D 0f85f90a0000 jne 0x137a8c
00136F93 0f8af30a0000 jp 0x137a8c
00136F99 4a8d443044 lea rax, [rax + r14 + 0x44]
00136F9E c5fa16ca vmovshdup xmm1, xmm2
00136FA2 c5fa104004 vmovss xmm0, dword ptr [rax + 4]
00136FA7 c5f82ec1 vucomiss xmm0, xmm1
00136FAB 0f85db0a0000 jne 0x137a8c
00136FB1 0f8ad50a0000 jp 0x137a8c
00136FB7 c5fa7eafd0060000 vmovq xmm5, qword ptr [rdi + 0x6d0]
00136FBF c4e2795815f830b409 vpbroadcastd xmm2, dword ptr [rip + 0x9b430f8]
00136FC8 c4e279581d0b33b409 vpbroadcastd xmm3, dword ptr [rip + 0x9b4330b]
00136FD1 c4e279183dae3eb409 vbroadcastss xmm7, dword ptr [rip + 0x9b43eae]
00136FDA c4e27918253970b409 vbroadcastss xmm4, dword ptr [rip + 0x9b47039]
00136FE3 c4e2791835d840b409 vbroadcastss xmm6, dword ptr [rip + 0x9b440d8]
00136FEC c4627918058f39b409 vbroadcastss xmm8, dword ptr [rip + 0x9b4398f]
00136FF5 48833ddb2c2b0a00 cmp qword ptr [rip + 0xa2b2cdb], 0
00136FFD c5f970c504 vpshufd xmm0, xmm5, 4
00137002 c5f172d017 vpsrld xmm1, xmm0, 0x17
00137007 c5f1dbca vpand xmm1, xmm1, xmm2
0013700B c4e27958158859b409 vpbroadcastd xmm2, dword ptr [rip + 0x9b45988]
00137014 c5f1feca vpaddd xmm1, xmm1, xmm2
00137018 c4e2795815272eb409 vpbroadcastd xmm2, dword ptr [rip + 0x9b42e27]
00137021 c5f85bc9 vcvtdq2ps xmm1, xmm1
00137025 c5f9dbd2 vpand xmm2, xmm0, xmm2
00137029 c5e9ebd3 vpor xmm2, xmm2, xmm3
0013702D c4e269b8e7 vfmadd231ps xmm4, xmm2, xmm7
00137032 c4e279183d4d39b409 vbroadcastss xmm7, dword ptr [rip + 0x9b4394d]
0013703B c4e269b8f4 vfmadd231ps xmm6, xmm2, xmm4
00137040 c46269b8c6 vfmadd231ps xmm8, xmm2, xmm6
00137045 c4e27918355e40b409 vbroadcastss xmm6, dword ptr [rip + 0x9b4405e]
0013704E c4c269b8f8 vfmadd231ps xmm7, xmm2, xmm8
00137053 c5e858d6 vaddps xmm2, xmm2, xmm6
00137057 c4e241a8d1 vfmadd213ps xmm2, xmm7, xmm1
0013705C c5f057c9 vxorps xmm1, xmm1, xmm1
00137060 c5f8c2c900 vcmpeqps xmm1, xmm0, xmm1
00137065 c4e2791805e63cb409 vbroadcastss xmm0, dword ptr [rip + 0x9b43ce6]
0013706E c5e859c0 vmulps xmm0, xmm2, xmm0
00137072 c4e27918151139b409 vbroadcastss xmm2, dword ptr [rip + 0x9b43911]
0013707B 0f85af150000 jne 0x138630
00137081 64488b042500000000 mov rax, qword ptr fs:[0]
0013708A 48833d3e2c2b0a00 cmp qword ptr [rip + 0xa2b2c3e], 0
00137092 c4e3794ac210 vblendvps xmm0, xmm0, xmm2, xmm1
00137098 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0013709F 0f85d4150000 jne 0x138679
001370A5 64488b042500000000 mov rax, qword ptr fs:[0]
001370AE c5d16cc0 vpunpcklqdq xmm0, xmm5, xmm0
001370B2 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
001370B9 4801d8 add rax, rbx
001370BC 488d04c0 lea rax, [rax + rax*8]
001370C0 c1e005 shl eax, 5
001370C3 48833df52b2b0a00 cmp qword ptr [rip + 0xa2b2bf5], 0
001370CB c4a17a7f443034 vmovdqu xmmword ptr [rax + r14 + 0x34], xmm0
001370D2 0f85d9150000 jne 0x1386b1
001370D8 64488b042500000000 mov rax, qword ptr fs:[0]
001370E1 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
001370E8 4885c0 test rax, rax
001370EB 7404 je 0x1370f1
001370ED 4c097820 or qword ptr [rax + 0x20], r15
001370F1 48833d6f2c2b0a00 cmp qword ptr [rip + 0xa2b2c6f], 0
001370F9 0f8503160000 jne 0x138702
001370FF 64488b042500000000 mov rax, qword ptr fs:[0]
00137108 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0013710F 4885c0 test rax, rax
00137112 7404 je 0x137118
00137114 4c097820 or qword ptr [rax + 0x20], r15
00137118 48833db02b2b0a00 cmp qword ptr [rip + 0xa2b2bb0], 0
00137120 0f852d160000 jne 0x138753
00137126 64488b042500000000 mov rax, qword ptr fs:[0]
0013712F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
00137136 4883f801 cmp rax, 1
0013713A 0f85630d0000 jne 0x137ea3
00137140 48833d902b2b0a00 cmp qword ptr [rip + 0xa2b2b90], 0
00137148 0f85d6180000 jne 0x138a24
0013714E 64488b0c2500000000 mov rcx, qword ptr fs:[0]
00137157 48833d712b2b0a00 cmp qword ptr [rip + 0xa2b2b71], 0
0013715F 440fb6a1bcfeffff movzx r12d, byte ptr [rcx - 0x144]
00137167 0f8554190000 jne 0x138ac1
0013716D 4c01e0 add rax, r12
00137170 488d0d89f8ef0b lea rcx, [rip + 0xbeff889]
00137177 804c810108 or byte ptr [rcx + rax*4 + 1], 8
0013717C 804c811508 or byte ptr [rcx + rax*4 + 0x15], 8
00137181 488d0d78f8ef0b lea rcx, [rip + 0xbeff878]
00137188 804c812908 or byte ptr [rcx + rax*4 + 0x29], 8
0013718D 48833d032b2b0a00 cmp qword ptr [rip + 0xa2b2b03], 0
00137195 0f85d4150000 jne 0x13876f
0013719B 64488b042500000000 mov rax, qword ptr fs:[0]
001371A4 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
001371AA a806 test al, 6
001371AC 7509 jne 0x1371b7
001371AE b958000000 mov ecx, 0x58
001371B3 a820 test al, 0x20
001371B5 7405 je 0x1371bc
001371B7 b95c000000 mov ecx, 0x5c
001371BC 488d05cdfd570e lea rax, [rip + 0xe57fdcd]
001371C3 48630401 movsxd rax, dword ptr [rcx + rax]
001371C7 488d0d8211b90d lea rcx, [rip + 0xdb91182]
001371CE 4869c030070000 imul rax, rax, 0x730
001371D5 48833df32a2b0a00 cmp qword ptr [rip + 0xa2b2af3], 0
001371DD c5f8108408f0000000 vmovups xmm0, xmmword ptr [rax + rcx + 0xf0]
001371E6 c5f85c97f0000000 vsubps xmm2, xmm0, xmmword ptr [rdi + 0xf0]
001371EE 0f85ca150000 jne 0x1387be
001371F4 64488b042500000000 mov rax, qword ptr fs:[0]
001371FD 80b808fcffff00 cmp byte ptr [rax - 0x3f8], 0
00137204 0f843b0b0000 je 0x137d45
0013720A 48833dae2a2b0a00 cmp qword ptr [rip + 0xa2b2aae], 0
00137212 0f85901a0000 jne 0x138ca8
00137218 64488b042500000000 mov rax, qword ptr fs:[0]
00137221 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
00137228 4885c0 test rax, rax
0013722B 7404 je 0x137231
0013722D 4c097820 or qword ptr [rax + 0x20], r15
00137231 48833d2f2b2b0a00 cmp qword ptr [rip + 0xa2b2b2f], 0
00137239 0f85cc1a0000 jne 0x138d0b
0013723F 64488b042500000000 mov rax, qword ptr fs:[0]
00137248 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0013724F 4885c0 test rax, rax
00137252 7404 je 0x137258
00137254 4c097820 or qword ptr [rax + 0x20], r15
00137258 48833d702a2b0a00 cmp qword ptr [rip + 0xa2b2a70], 0
00137260 0f85081b0000 jne 0x138d6e
00137266 64488b042500000000 mov rax, qword ptr fs:[0]
0013726F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
00137276 4883f801 cmp rax, 1
0013727A 0f85161b0000 jne 0x138d96
00137280 48833d502a2b0a00 cmp qword ptr [rip + 0xa2b2a50], 0
00137288 0f855c1b0000 jne 0x138dea
0013728E 64488b0c2500000000 mov rcx, qword ptr fs:[0]
00137297 48833d312a2b0a00 cmp qword ptr [rip + 0xa2b2a31], 0
0013729F 440fb6b9bcfeffff movzx r15d, byte ptr [rcx - 0x144]
001372A7 0f850c1c0000 jne 0x138eb9
001372AD 4c01f8 add rax, r15
001372B0 488d0d49f7ef0b lea rcx, [rip + 0xbeff749]
001372B7 804c810108 or byte ptr [rcx + rax*4 + 1], 8
001372BC 804c811508 or byte ptr [rcx + rax*4 + 0x15], 8
001372C1 488d0d38f7ef0b lea rcx, [rip + 0xbeff738]
001372C8 804c812908 or byte ptr [rcx + rax*4 + 0x29], 8
001372CD 64488b042500000000 mov rax, qword ptr fs:[0]
001372D6 48833df2292b0a00 cmp qword ptr [rip + 0xa2b29f2], 0
001372DE 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
001372E5 0f855d1c0000 jne 0x138f48
001372EB 64488b042500000000 mov rax, qword ptr fs:[0]
001372F4 c5fa16c2 vmovshdup xmm0, xmm2
001372F8 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
001372FF 4801d8 add rax, rbx
00137302 488d04c0 lea rax, [rax + rax*8]
00137306 c1e005 shl eax, 5
00137309 48833dc7292b0a00 cmp qword ptr [rip + 0xa2b29c7], 0
00137311 c4a17a11543054 vmovss dword ptr [rax + r14 + 0x54], xmm2
00137318 0f85521c0000 jne 0x138f70
0013731E 64488b042500000000 mov rax, qword ptr fs:[0]
00137327 48833da1292b0a00 cmp qword ptr [rip + 0xa2b29a1], 0
0013732F 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
00137336 0f85681c0000 jne 0x138fa4
0013733C 64488b042500000000 mov rax, qword ptr fs:[0]
00137345 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0013734C 4801d8 add rax, rbx
0013734F 488d04c0 lea rax, [rax + rax*8]
00137353 c1e005 shl eax, 5
00137356 48833d7a292b0a00 cmp qword ptr [rip + 0xa2b297a], 0
0013735E c4a17a11443058 vmovss dword ptr [rax + r14 + 0x58], xmm0
00137365 c5e9c6c201 vshufpd xmm0, xmm2, xmm2, 1
0013736A 0f85681c0000 jne 0x138fd8
00137370 64488b042500000000 mov rax, qword ptr fs:[0]
00137379 48833d4f292b0a00 cmp qword ptr [rip + 0xa2b294f], 0
00137381 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
00137388 0f85721c0000 jne 0x139000
0013738E 64488b042500000000 mov rax, qword ptr fs:[0]
00137397 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0013739E 4801d8 add rax, rbx
001373A1 488d04c0 lea rax, [rax + rax*8]
001373A5 c1e005 shl eax, 5
001373A8 c4a17a1144305c vmovss dword ptr [rax + r14 + 0x5c], xmm0
001373AF 64488b042500000000 mov rax, qword ptr fs:[0]
001373B8 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
001373BF 4885c0 test rax, rax
001373C2 7433 je 0x1373f7
001373C4 c5fa6f8718070000 vmovdqu xmm0, xmmword ptr [rdi + 0x718]
001373CC c5fa7e8f28070000 vmovq xmm1, qword ptr [rdi + 0x728]
001373D4 c5fa7e90f8210100 vmovq xmm2, qword ptr [rax + 0x121f8]
001373DC c5f9ef80e8210100 vpxor xmm0, xmm0, xmmword ptr [rax + 0x121e8]
001373E4 c5f1efca vpxor xmm1, xmm1, xmm2
001373E8 c5f1ebc0 vpor xmm0, xmm1, xmm0
001373EC c4e27917c0 vptest xmm0, xmm0
001373F1 0f85f9050000 jne 0x1379f0
001373F7 498b00 mov rax, qword ptr [r8]
001373FA 483b842440030000 cmp rax, qword ptr [rsp + 0x340]
00137402 0f85930b0000 jne 0x137f9b
00137408 4c89c8 mov rax, r9
0013740B 488d65d8 lea rsp, [rbp - 0x28]
0013740F 5b pop rbx
00137410 415c pop r12
00137412 415d pop r13
00137414 415e pop r14
00137416 415f pop r15
00137418 5d pop rbp
00137419 c3 ret
0013741A 80bf1607000001 cmp byte ptr [rdi + 0x716], 1
00137421 0f85011c0000 jne 0x139028
00137427 c5fa6fa700040000 vmovdqu xmm4, xmmword ptr [rdi + 0x400]
0013742F c4e2590005983a9709 vpshufb xmm0, xmm4, xmmword ptr [rip + 0x9973a98]
00137438 4d63be10210100 movsxd r15, dword ptr [r14 + 0x12110]
0013743F 418b8614210100 mov eax, dword ptr [r14 + 0x12114]
00137446 488d0da38f290e lea rcx, [rip + 0xe298fa3]
0013744D 488d1dcc8f290e lea rbx, [rip + 0xe298fcc]
00137454 4c8d9f80020000 lea r11, [rdi + 0x280]
0013745B 423904b9 cmp dword ptr [rcx + r15*4], eax
0013745F 428904b9 mov dword ptr [rcx + r15*4], eax
00137463 c5fc108f60020000 vmovups ymm1, ymmword ptr [rdi + 0x260]
0013746B c5f972e010 vpsrad xmm0, xmm0, 0x10
00137470 c5f85bc0 vcvtdq2ps xmm0, xmm0
00137474 c4e2599e0503479709 vfnmsub132ps xmm0, xmm4, xmmword ptr [rip + 0x9974703]
0013747D 0f95c2 setne dl
00137480 85c0 test eax, eax
00137482 4c89f8 mov rax, r15
00137485 410f94c2 sete r10b
00137489 48c1e007 shl rax, 7
0013748D 4108d2 or r10b, dl
00137490 4801c3 add rbx, rax
00137493 c4e379212d3f2eb40930 vinsertps xmm5, xmm0, dword ptr [rip + 0x9b42e3f], 0x30
0013749D c5fc108740020000 vmovups ymm0, ymmword ptr [rdi + 0x240]
001374A5 c5fc118c24e0020000 vmovups ymmword ptr [rsp + 0x2e0], ymm1
001374AE c5fc118424c0020000 vmovups ymmword ptr [rsp + 0x2c0], ymm0
001374B7 c5fc108740030000 vmovups ymm0, ymmword ptr [rdi + 0x340]
001374BF c5fc108f60030000 vmovups ymm1, ymmword ptr [rdi + 0x360]
001374C7 c5fc11842400030000 vmovups ymmword ptr [rsp + 0x300], ymm0
001374D0 c5fc118c2420030000 vmovups ymmword ptr [rsp + 0x320], ymm1
001374D9 4584d2 test r10b, r10b
001374DC 7536 jne 0x137514
001374DE 31c0 xor eax, eax
001374E0 c5fe6f0403 vmovdqu ymm0, ymmword ptr [rbx + rax]
001374E5 c5fd768404c0020000 vpcmpeqd ymm0, ymm0, ymmword ptr [rsp + rax + 0x2c0]
001374EE c5fc50c8 vmovmskps ecx, ymm0
001374F2 81f1ff000000 xor ecx, 0xff
001374F8 0f94c2 sete dl
001374FB 4883f860 cmp rax, 0x60
001374FF 400f95c6 setne sil
00137503 4883c020 add rax, 0x20
00137507 4084f2 test dl, sil
0013750A 75d4 jne 0x1374e0
0013750C 84c9 test cl, cl
0013750E 0f84b3000000 je 0x1375c7
00137514 c5fc108424c0020000 vmovups ymm0, ymmword ptr [rsp + 0x2c0]
0013751D c5fc108c24e0020000 vmovups ymm1, ymmword ptr [rsp + 0x2e0]
00137526 c5fc10942400030000 vmovups ymm2, ymmword ptr [rsp + 0x300]
0013752F c5fc109c2420030000 vmovups ymm3, ymmword ptr [rsp + 0x320]
00137538 440fb72dd0a7290e movzx r13d, word ptr [rip + 0xe29a7d0]
00137540 c5fc115b60 vmovups ymmword ptr [rbx + 0x60], ymm3
00137545 c5fc115340 vmovups ymmword ptr [rbx + 0x40], ymm2
0013754A c5fc114b20 vmovups ymmword ptr [rbx + 0x20], ymm1
0013754F c5fc1103 vmovups ymmword ptr [rbx], ymm0
00137553 4d85ed test r13, r13
00137556 746f je 0x1375c7
00137558 4589ec mov r12d, r13d
0013755B 41c1ec02 shr r12d, 2
0013755F 4b8b84e680e70000 mov rax, qword ptr [r14 + r12*8 + 0xe780]
00137567 4885c0 test rax, rax
0013756A 742d je 0x137599
0013756C 482b051d78280e sub rax, qword ptr [rip + 0xe28781d]
00137573 8b0d2b78280e mov ecx, dword ptr [rip + 0xe28782b]
00137579 31d2 xor edx, edx
0013757B 48f7f1 div rcx
0013757E 488b0d1378280e mov rcx, qword ptr [rip + 0xe287813]
00137585 89c0 mov eax, eax
00137587 488d0480 lea rax, [rax + rax*4]
0013758B 48c1e004 shl rax, 4
0013758F ff4c0120 dec dword ptr [rcx + rax + 0x20]
00137593 0f84c2060000 je 0x137c5b
00137599 4180e503 and r13b, 3
0013759D b801000000 mov eax, 1
001375A2 4bc784e680e7000000000000 mov qword ptr [r14 + r12*8 + 0xe780], 0
001375AE 4b895ce640 mov qword ptr [r14 + r12*8 + 0x40], rbx
001375B3 6643c78466006200008000 mov word ptr [r14 + r12*2 + 0x6200], 0x80
001375BE c4e291f7c0 shlx rax, rax, r13
001375C3 49094620 or qword ptr [r14 + 0x20], rax
001375C7 c4c17c1003 vmovups ymm0, ymmword ptr [r11]
001375CC c4c17c104b20 vmovups ymm1, ymmword ptr [r11 + 0x20]
001375D2 4969c7e0010000 imul rax, r15, 0x1e0
001375D9 4c8d3d4093290e lea r15, [rip + 0xe299340]
001375E0 4901c7 add r15, rax
001375E3 c5fc118c2400010000 vmovups ymmword ptr [rsp + 0x100], ymm1
001375EC c5fc118424e0000000 vmovups ymmword ptr [rsp + 0xe0], ymm0
001375F5 c5fc1087c0020000 vmovups ymm0, ymmword ptr [rdi + 0x2c0]
001375FD c5fc108fe0020000 vmovups ymm1, ymmword ptr [rdi + 0x2e0]
00137605 c5fc11842420010000 vmovups ymmword ptr [rsp + 0x120], ymm0
0013760E c5fc118c2440010000 vmovups ymmword ptr [rsp + 0x140], ymm1
00137617 c5fc108700030000 vmovups ymm0, ymmword ptr [rdi + 0x300]
0013761F c5fc108f20030000 vmovups ymm1, ymmword ptr [rdi + 0x320]
00137627 c5fc11842460010000 vmovups ymmword ptr [rsp + 0x160], ymm0
00137630 c5fc118c2480010000 vmovups ymmword ptr [rsp + 0x180], ymm1
00137639 c5f811ac24a0010000 vmovups xmmword ptr [rsp + 0x1a0], xmm5
00137642 c5f811a424b0010000 vmovups xmmword ptr [rsp + 0x1b0], xmm4
0013764B c5fc108780030000 vmovups ymm0, ymmword ptr [rdi + 0x380]
00137653 c5fc108fa0030000 vmovups ymm1, ymmword ptr [rdi + 0x3a0]
0013765B c5fc118c24e0010000 vmovups ymmword ptr [rsp + 0x1e0], ymm1
00137664 c5fc118424c0010000 vmovups ymmword ptr [rsp + 0x1c0], ymm0
0013766D c5fc1087c0030000 vmovups ymm0, ymmword ptr [rdi + 0x3c0]
00137675 c5fc108fe0030000 vmovups ymm1, ymmword ptr [rdi + 0x3e0]
0013767D c5fc11842400020000 vmovups ymmword ptr [rsp + 0x200], ymm0
00137686 c5fc118c2420020000 vmovups ymmword ptr [rsp + 0x220], ymm1
0013768F c4e279188f80020000 vbroadcastss xmm1, dword ptr [rdi + 0x280]
00137698 c5f81087c0020000 vmovups xmm0, xmmword ptr [rdi + 0x2c0]
001376A0 c4e27918b788020000 vbroadcastss xmm6, dword ptr [rdi + 0x288]
001376A9 c5f81097e0020000 vmovups xmm2, xmmword ptr [rdi + 0x2e0]
001376B1 c5f810a7d0020000 vmovups xmm4, xmmword ptr [rdi + 0x2d0]
001376B9 c4e27918af84020000 vbroadcastss xmm5, dword ptr [rdi + 0x284]
001376C2 c5f8109ff0020000 vmovups xmm3, xmmword ptr [rdi + 0x2f0]
001376CA c4627918879c020000 vbroadcastss xmm8, dword ptr [rdi + 0x29c]
001376D3 c4e27918bf8c020000 vbroadcastss xmm7, dword ptr [rdi + 0x28c]
001376DC c46279188fac020000 vbroadcastss xmm9, dword ptr [rdi + 0x2ac]
001376E5 c462791897bc020000 vbroadcastss xmm10, dword ptr [rdi + 0x2bc]
001376EE c5f059c8 vmulps xmm1, xmm1, xmm0
001376F2 c4e269b8ce vfmadd231ps xmm1, xmm2, xmm6
001376F7 c4e27918b794020000 vbroadcastss xmm6, dword ptr [rdi + 0x294]
00137700 c4e259b8cd vfmadd231ps xmm1, xmm4, xmm5
00137705 c4e27918af90020000 vbroadcastss xmm5, dword ptr [rdi + 0x290]
0013770E c5c859f4 vmulps xmm6, xmm6, xmm4
00137712 c4c261b8f0 vfmadd231ps xmm6, xmm3, xmm8
00137717 c4e261b8cf vfmadd231ps xmm1, xmm3, xmm7
0013771C c4e27918bf98020000 vbroadcastss xmm7, dword ptr [rdi + 0x298]
00137725 c462791887a8020000 vbroadcastss xmm8, dword ptr [rdi + 0x2a8]
0013772E c4e279b8f5 vfmadd231ps xmm6, xmm0, xmm5
00137733 c4e27918afa0020000 vbroadcastss xmm5, dword ptr [rdi + 0x2a0]
0013773C c4e269b8f7 vfmadd231ps xmm6, xmm2, xmm7
00137741 c4e27918bfa4020000 vbroadcastss xmm7, dword ptr [rdi + 0x2a4]
0013774A c5c059fc vmulps xmm7, xmm7, xmm4
0013774E c4c261b8f9 vfmadd231ps xmm7, xmm3, xmm9
00137753 c46279188fb8020000 vbroadcastss xmm9, dword ptr [rdi + 0x2b8]
0013775C c4e279b8fd vfmadd231ps xmm7, xmm0, xmm5
00137761 c4e27918afb0020000 vbroadcastss xmm5, dword ptr [rdi + 0x2b0]
0013776A c4c269b8f8 vfmadd231ps xmm7, xmm2, xmm8
0013776F c462791887b4020000 vbroadcastss xmm8, dword ptr [rdi + 0x2b4]
00137778 c5f8118c2440020000 vmovups xmmword ptr [rsp + 0x240], xmm1
00137781 c5f811b42450020000 vmovups xmmword ptr [rsp + 0x250], xmm6
0013778A c5f811bc2460020000 vmovups xmmword ptr [rsp + 0x260], xmm7
00137793 c5b859e4 vmulps xmm4, xmm8, xmm4
00137797 c4c261b8e2 vfmadd231ps xmm4, xmm3, xmm10
0013779C c4e279b8e5 vfmadd231ps xmm4, xmm0, xmm5
001377A1 c4c269b8e1 vfmadd231ps xmm4, xmm2, xmm9
001377A6 c5f811a42470020000 vmovups xmmword ptr [rsp + 0x270], xmm4
001377AF c4e279189780030000 vbroadcastss xmm2, dword ptr [rdi + 0x380]
001377B8 c5f81087c0030000 vmovups xmm0, xmmword ptr [rdi + 0x3c0]
001377C0 c4e27918b788030000 vbroadcastss xmm6, dword ptr [rdi + 0x388]
001377C9 c5f8108fe0030000 vmovups xmm1, xmmword ptr [rdi + 0x3e0]
001377D1 c5f8109fd0030000 vmovups xmm3, xmmword ptr [rdi + 0x3d0]
001377D9 c4e27918af84030000 vbroadcastss xmm5, dword ptr [rdi + 0x384]
001377E2 c5f810a7f0030000 vmovups xmm4, xmmword ptr [rdi + 0x3f0]
001377EA c4627918879c030000 vbroadcastss xmm8, dword ptr [rdi + 0x39c]
001377F3 c4e27918bf8c030000 vbroadcastss xmm7, dword ptr [rdi + 0x38c]
001377FC c46279188fac030000 vbroadcastss xmm9, dword ptr [rdi + 0x3ac]
00137805 c46279189fb4030000 vbroadcastss xmm11, dword ptr [rdi + 0x3b4]
0013780E c462791897bc030000 vbroadcastss xmm10, dword ptr [rdi + 0x3bc]
00137817 c5e859d0 vmulps xmm2, xmm2, xmm0
0013781B c4e271b8d6 vfmadd231ps xmm2, xmm1, xmm6
00137820 c4e27918b794030000 vbroadcastss xmm6, dword ptr [rdi + 0x394]
00137829 c4e261b8d5 vfmadd231ps xmm2, xmm3, xmm5
0013782E c4e27918af90030000 vbroadcastss xmm5, dword ptr [rdi + 0x390]
00137837 c5c859f3 vmulps xmm6, xmm6, xmm3
0013783B c4c259b8f0 vfmadd231ps xmm6, xmm4, xmm8
00137840 c4e259b8d7 vfmadd231ps xmm2, xmm4, xmm7
00137845 c4e27918bf98030000 vbroadcastss xmm7, dword ptr [rdi + 0x398]
0013784E c462791887a8030000 vbroadcastss xmm8, dword ptr [rdi + 0x3a8]
00137857 c4e279b8f5 vfmadd231ps xmm6, xmm0, xmm5
0013785C c4e27918afa0030000 vbroadcastss xmm5, dword ptr [rdi + 0x3a0]
00137865 c4e271b8f7 vfmadd231ps xmm6, xmm1, xmm7
0013786A c4e27918bfa4030000 vbroadcastss xmm7, dword ptr [rdi + 0x3a4]
00137873 c5c059fb vmulps xmm7, xmm7, xmm3
00137877 c5a059db vmulps xmm3, xmm11, xmm3
0013787B c4c259b8f9 vfmadd231ps xmm7, xmm4, xmm9
00137880 c4c259b8da vfmadd231ps xmm3, xmm4, xmm10
00137885 c46279188fb8030000 vbroadcastss xmm9, dword ptr [rdi + 0x3b8]
0013788E c4e279b8fd vfmadd231ps xmm7, xmm0, xmm5
00137893 c4e27918afb0030000 vbroadcastss xmm5, dword ptr [rdi + 0x3b0]
0013789C c5f811942480020000 vmovups xmmword ptr [rsp + 0x280], xmm2
001378A5 c5f811b42490020000 vmovups xmmword ptr [rsp + 0x290], xmm6
001378AE c4c271b8f8 vfmadd231ps xmm7, xmm1, xmm8
001378B3 c4e279b8dd vfmadd231ps xmm3, xmm0, xmm5
001378B8 c5f811bc24a0020000 vmovups xmmword ptr [rsp + 0x2a0], xmm7
001378C1 c4c271b8d9 vfmadd231ps xmm3, xmm1, xmm9
001378C6 c5f8119c24b0020000 vmovups xmmword ptr [rsp + 0x2b0], xmm3
001378CF 4584d2 test r10b, r10b
001378D2 7539 jne 0x13790d
001378D4 31c0 xor eax, eax
001378D6 c4c17e6f0407 vmovdqu ymm0, ymmword ptr [r15 + rax]
001378DC c5fd768404e0000000 vpcmpeqd ymm0, ymm0, ymmword ptr [rsp + rax + 0xe0]
001378E5 c5fc50c8 vmovmskps ecx, ymm0
001378E9 81f1ff000000 xor ecx, 0xff
001378EF 0f94c2 sete dl
001378F2 483dc0010000 cmp rax, 0x1c0
001378F8 400f95c6 setne sil
001378FC 4883c020 add rax, 0x20
00137900 4084f2 test dl, sil
00137903 75d1 jne 0x1378d6
00137905 84c9 test cl, cl
00137907 0f84ac000000 je 0x1379b9
0013790D 48897c2410 mov qword ptr [rsp + 0x10], rdi
00137912 488db424e0000000 lea rsi, [rsp + 0xe0]
0013791A bae0010000 mov edx, 0x1e0
0013791F 4c89ff mov rdi, r15
00137922 4d89c4 mov r12, r8
00137925 4c894c2430 mov qword ptr [rsp + 0x30], r9
0013792A e811ffe208 call 0x8f67840
0013792F 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
00137934 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
00137939 0fb71dd2a3290e movzx ebx, word ptr [rip + 0xe29a3d2]
00137940 4d89e0 mov r8, r12
00137943 4885db test rbx, rbx
00137946 7471 je 0x1379b9
00137948 4189dd mov r13d, ebx
0013794B 41c1ed02 shr r13d, 2
0013794F 4b8b84eec0da0000 mov rax, qword ptr [r14 + r13*8 + 0xdac0]
00137957 4885c0 test rax, rax
0013795A 742d je 0x137989
0013795C 482b052d74280e sub rax, qword ptr [rip + 0xe28742d]
00137963 8b0d3b74280e mov ecx, dword ptr [rip + 0xe28743b]
00137969 31d2 xor edx, edx
0013796B 48f7f1 div rcx
0013796E 488b0d2374280e mov rcx, qword ptr [rip + 0xe287423]
00137975 89c0 mov eax, eax
00137977 488d0480 lea rax, [rax + rax*4]
0013797B 48c1e004 shl rax, 4
0013797F ff4c0120 dec dword ptr [rcx + rax + 0x20]
00137983 0f8428020000 je 0x137bb1
00137989 80e303 and bl, 3
0013798C b800100000 mov eax, 0x1000
00137991 4bc784eec0da000000000000 mov qword ptr [r14 + r13*8 + 0xdac0], 0
0013799D 4f89bcee40550000 mov qword ptr [r14 + r13*8 + 0x5540], r15
001379A5 6643c7846e80700000e001 mov word ptr [r14 + r13*2 + 0x7080], 0x1e0
001379B0 c4e2e1f7c0 shlx rax, rax, rbx
001379B5 49094620 or qword ptr [r14 + 0x20], rax
001379B9 83bfc406000000 cmp dword ptr [rdi + 0x6c4], 0
001379C0 7512 jne 0x1379d4
001379C2 8b87c0060000 mov eax, dword ptr [rdi + 0x6c0]
001379C8 3b87c8060000 cmp eax, dword ptr [rdi + 0x6c8]
001379CE 0f84c3f1ffff je 0x136b97
001379D4 4989fe mov r14, rdi
001379D7 4c89c3 mov rbx, r8
001379DA 4d89cf mov r15, r9
001379DD e84e5c8301 call 0x196d630
001379E2 4d89f9 mov r9, r15
001379E5 4989d8 mov r8, rbx
001379E8 4c89f7 mov rdi, r14
001379EB e9a7f1ffff jmp 0x136b97
001379F0 4881c718070000 add rdi, 0x718
001379F7 488d88e8210100 lea rcx, [rax + 0x121e8]
001379FE 488b5710 mov rdx, qword ptr [rdi + 0x10]
00137A02 48895110 mov qword ptr [rcx + 0x10], rdx
00137A06 48c7c2fffffff7 mov rdx, 0xfffffffff7ffffff
00137A0D c5f81007 vmovups xmm0, xmmword ptr [rdi]
00137A11 c5f81101 vmovups xmmword ptr [rcx], xmm0
00137A15 31c9 xor ecx, ecx
00137A17 c5fa6f80e8210100 vmovdqu xmm0, xmmword ptr [rax + 0x121e8]
00137A1F c5fa7e88f8210100 vmovq xmm1, qword ptr [rax + 0x121f8]
00137A27 c5fa7e9068220100 vmovq xmm2, qword ptr [rax + 0x12268]
00137A2F c5f9ef8058220100 vpxor xmm0, xmm0, xmmword ptr [rax + 0x12258]
00137A37 c5f1efca vpxor xmm1, xmm1, xmm2
00137A3B c5f1ebc0 vpor xmm0, xmm1, xmm0
00137A3F c4e27917c0 vptest xmm0, xmm0
00137A44 0f95c1 setne cl
00137A47 482390b0230100 and rdx, qword ptr [rax + 0x123b0]
00137A4E c1e11b shl ecx, 0x1b
00137A51 4809d1 or rcx, rdx
00137A54 488988b0230100 mov qword ptr [rax + 0x123b0], rcx
00137A5B e997f9ffff jmp 0x1373f7
00137A60 c5f8109750050000 vmovups xmm2, xmmword ptr [rdi + 0x550]
00137A68 c4e2791825133db409 vbroadcastss xmm4, dword ptr [rip + 0x9b43d13]
00137A71 c5725cd8 vsubss xmm11, xmm1, xmm0
00137A75 c5e8c6dae9 vshufps xmm3, xmm2, xmm2, 0xe9
00137A7A c5e8c6d2ec vshufps xmm2, xmm2, xmm2, 0xec
00137A7F c5e05cd2 vsubps xmm2, xmm3, xmm2
00137A83 c5e859ec vmulps xmm5, xmm2, xmm4
00137A87 e9b0f1ffff jmp 0x136c3c
00137A8C c4e27918054728b409 vbroadcastss xmm0, dword ptr [rip + 0x9b42847]
00137A95 48833d3b222b0a00 cmp qword ptr [rip + 0xa2b223b], 0
00137A9D 0f85f4150000 jne 0x139097
00137AA3 c5f85ec2 vdivps xmm0, xmm0, xmm2
00137AA7 64488b042500000000 mov rax, qword ptr fs:[0]
00137AB0 48833d18222b0a00 cmp qword ptr [rip + 0xa2b2218], 0
00137AB8 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
00137ABF 0f8503160000 jne 0x1390c8
00137AC5 64488b042500000000 mov rax, qword ptr fs:[0]
00137ACE c5e816c0 vmovlhps xmm0, xmm2, xmm0
00137AD2 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
00137AD9 4801d8 add rax, rbx
00137ADC 488d04c0 lea rax, [rax + rax*8]
00137AE0 c1e005 shl eax, 5
00137AE3 48833dd5212b0a00 cmp qword ptr [rip + 0xa2b21d5], 0
00137AEB c4a17811443044 vmovups xmmword ptr [rax + r14 + 0x44], xmm0
00137AF2 0f8508160000 jne 0x139100
00137AF8 64488b042500000000 mov rax, qword ptr fs:[0]
00137B01 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
00137B08 4885c0 test rax, rax
00137B0B 7404 je 0x137b11
00137B0D 4c097820 or qword ptr [rax + 0x20], r15
00137B11 48833d4f222b0a00 cmp qword ptr [rip + 0xa2b224f], 0
00137B19 0f8532160000 jne 0x139151
00137B1F 64488b042500000000 mov rax, qword ptr fs:[0]
00137B28 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
00137B2F 4885c0 test rax, rax
00137B32 7404 je 0x137b38
00137B34 4c097820 or qword ptr [rax + 0x20], r15
00137B38 48833d90212b0a00 cmp qword ptr [rip + 0xa2b2190], 0
00137B40 0f855c160000 jne 0x1391a2
00137B46 64488b042500000000 mov rax, qword ptr fs:[0]
00137B4F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
00137B56 4883f801 cmp rax, 1
00137B5A 0f85f5030000 jne 0x137f55
00137B60 48833d70212b0a00 cmp qword ptr [rip + 0xa2b2170], 0
00137B68 0f8550160000 jne 0x1391be
00137B6E 64488b0c2500000000 mov rcx, qword ptr fs:[0]
00137B77 48833d51212b0a00 cmp qword ptr [rip + 0xa2b2151], 0
00137B7F 0fb699bcfeffff movzx ebx, byte ptr [rcx - 0x144]
00137B86 0f85cf160000 jne 0x13925b
00137B8C 4801c3 add rbx, rax
00137B8F 488d0d6aeeef0b lea rcx, [rip + 0xbefee6a]
00137B96 804c990108 or byte ptr [rcx + rbx*4 + 1], 8
00137B9B 804c991508 or byte ptr [rcx + rbx*4 + 0x15], 8
00137BA0 488d0559eeef0b lea rax, [rip + 0xbefee59]
00137BA7 804c982908 or byte ptr [rax + rbx*4 + 0x29], 8
00137BAC e906f4ffff jmp 0x136fb7
00137BB1 4801c1 add rcx, rax
00137BB4 48c7414000000000 mov qword ptr [rcx + 0x40], 0
00137BBC 498b8680210100 mov rax, qword ptr [r14 + 0x12180]
00137BC3 488908 mov qword ptr [rax], rcx
00137BC6 4883c138 add rcx, 0x38
00137BCA 49898e80210100 mov qword ptr [r14 + 0x12180], rcx
00137BD1 41ff8688210100 inc dword ptr [r14 + 0x12188]
00137BD8 498bb618210100 mov rsi, qword ptr [r14 + 0x12118]
00137BDF 8b06 mov eax, dword ptr [rsi]
00137BE1 a90000000c test eax, 0xc000000
00137BE6 0f859dfdffff jne 0x137989
00137BEC 8b0536c4a60a mov eax, dword ptr [rip + 0xaa6c436]
00137BF2 8b0e mov ecx, dword ptr [rsi]
00137BF4 0fb6cd movzx ecx, ch
00137BF7 d1e8 shr eax, 1
00137BF9 39c1 cmp ecx, eax
00137BFB 7726 ja 0x137c23
00137BFD 418b8638210100 mov eax, dword ptr [r14 + 0x12138]
00137C04 418b8e40210100 mov ecx, dword ptr [r14 + 0x12140]
00137C0B 31d2 xor edx, edx
00137C0D 412b8e3c210100 sub ecx, dword ptr [r14 + 0x1213c]
00137C14 0f42d0 cmovb edx, eax
00137C17 d1e8 shr eax, 1
00137C19 01d1 add ecx, edx
00137C1B 39c1 cmp ecx, eax
00137C1D 0f8666fdffff jbe 0x137989
00137C23 4889742420 mov qword ptr [rsp + 0x20], rsi
00137C28 b90000000e mov ecx, 0xe000000
00137C2D 8b06 mov eax, dword ptr [rsi]
00137C2F 21c8 and eax, ecx
00137C31 3d00000002 cmp eax, 0x2000000
00137C36 0f8582030000 jne 0x137fbe
00137C3C 4c89f7 mov rdi, r14
00137C3F be01000000 mov esi, 1
00137C44 e837f50b01 call 0x11f7180
00137C49 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
00137C4E 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
00137C53 4d89e0 mov r8, r12
00137C56 e92efdffff jmp 0x137989
00137C5B 4801c1 add rcx, rax
00137C5E 48c7414000000000 mov qword ptr [rcx + 0x40], 0
00137C66 498b8680210100 mov rax, qword ptr [r14 + 0x12180]
00137C6D 488908 mov qword ptr [rax], rcx
00137C70 4883c138 add rcx, 0x38
00137C74 49898e80210100 mov qword ptr [r14 + 0x12180], rcx
00137C7B 41ff8688210100 inc dword ptr [r14 + 0x12188]
00137C82 498bb618210100 mov rsi, qword ptr [r14 + 0x12118]
00137C89 8b06 mov eax, dword ptr [rsi]
00137C8B a90000000c test eax, 0xc000000
00137C90 0f8503f9ffff jne 0x137599
00137C96 8b058cc3a60a mov eax, dword ptr [rip + 0xaa6c38c]
00137C9C 8b0e mov ecx, dword ptr [rsi]
00137C9E 0fb6cd movzx ecx, ch
00137CA1 d1e8 shr eax, 1
00137CA3 39c1 cmp ecx, eax
00137CA5 7726 ja 0x137ccd
00137CA7 418b8638210100 mov eax, dword ptr [r14 + 0x12138]
00137CAE 418b8e40210100 mov ecx, dword ptr [r14 + 0x12140]
00137CB5 31d2 xor edx, edx
00137CB7 412b8e3c210100 sub ecx, dword ptr [r14 + 0x1213c]
00137CBE 0f42d0 cmovb edx, eax
00137CC1 d1e8 shr eax, 1
00137CC3 01d1 add ecx, edx
00137CC5 39c1 cmp ecx, eax
00137CC7 0f86ccf8ffff jbe 0x137599
00137CCD 4c899c2480000000 mov qword ptr [rsp + 0x80], r11
00137CD5 c5f8296c2460 vmovaps xmmword ptr [rsp + 0x60], xmm5
00137CDB c5f829642440 vmovaps xmmword ptr [rsp + 0x40], xmm4
00137CE1 4488542420 mov byte ptr [rsp + 0x20], r10b
00137CE6 4c894c2430 mov qword ptr [rsp + 0x30], r9
00137CEB 48897c2410 mov qword ptr [rsp + 0x10], rdi
00137CF0 4889742450 mov qword ptr [rsp + 0x50], rsi
00137CF5 b90000000e mov ecx, 0xe000000
00137CFA 8b06 mov eax, dword ptr [rsi]
00137CFC 21c8 and eax, ecx
00137CFE 3d00000002 cmp eax, 0x2000000
00137D03 0f8520030000 jne 0x138029
00137D09 4c89f7 mov rdi, r14
00137D0C be01000000 mov esi, 1
00137D11 e86af40b01 call 0x11f7180
00137D16 c5f828642440 vmovaps xmm4, xmmword ptr [rsp + 0x40]
00137D1C c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
00137D22 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
00137D27 4c8b057a222b0a mov r8, qword ptr [rip + 0xa2b227a]
00137D2E 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
00137D33 448a542420 mov r10b, byte ptr [rsp + 0x20]
00137D38 4c8b9c2480000000 mov r11, qword ptr [rsp + 0x80]
00137D40 e954f8ffff jmp 0x137599
00137D45 c4e27d181dee65b409 vbroadcastss ymm3, dword ptr [rip + 0x9b465ee]
00137D4E 488b0d6b1f2b0a mov rcx, qword ptr [rip + 0xa2b1f6b]
00137D55 488b150c202b0a mov rdx, qword ptr [rip + 0xa2b200c]
00137D5C 488b356d1f2b0a mov rsi, qword ptr [rip + 0xa2b1f6d]
00137D63 c5e9c6ca01 vshufpd xmm1, xmm2, xmm2, 1
00137D68 41bd5c000000 mov r13d, 0x5c
00137D6E 49bc0008000000080000 movabs r12, 0x80000000800
00137D78 4885c9 test rcx, rcx
00137D7B 0f8556150000 jne 0x1392d7
00137D81 64488b042500000000 mov rax, qword ptr fs:[0]
00137D8A 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
00137D91 4885c0 test rax, rax
00137D94 7404 je 0x137d9a
00137D96 4c097820 or qword ptr [rax + 0x20], r15
00137D9A 4885d2 test rdx, rdx
00137D9D 0f85f1150000 jne 0x139394
00137DA3 64488b042500000000 mov rax, qword ptr fs:[0]
00137DAC 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
00137DB3 4885c0 test rax, rax
00137DB6 0f8590160000 jne 0x13944c
00137DBC 4885f6 test rsi, rsi
00137DBF 0f8590160000 jne 0x139455
00137DC5 64488b042500000000 mov rax, qword ptr fs:[0]
00137DCE 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
00137DD5 4883f801 cmp rax, 1
00137DD9 0f84d3160000 je 0x1394b2
00137DDF c5e4560519ecef0b vorps ymm0, ymm3, ymmword ptr [rip + 0xbefec19]
00137DE7 c5fc110511ecef0b vmovups ymmword ptr [rip + 0xbefec11], ymm0
00137DEF c5e0560529ecef0b vorps xmm0, xmm3, xmmword ptr [rip + 0xbefec29]
00137DF7 c5f8110521ecef0b vmovups xmmword ptr [rip + 0xbefec21], xmm0
00137DFF 4c09252aecef0b or qword ptr [rip + 0xbefec2a], r12
00137E06 800d2cecef0b08 or byte ptr [rip + 0xbefec2c], 8
00137E0D c48178135435f8 vmovlps qword ptr [r13 + r14 - 8], xmm2
00137E14 c4817a114c3500 vmovss dword ptr [r13 + r14], xmm1
00137E1B 4981c520010000 add r13, 0x120
00137E22 4981fdfc050000 cmp r13, 0x5fc
00137E29 0f8549ffffff jne 0x137d78
00137E2F e97bf5ffff jmp 0x1373af
00137E34 48b80008000000080000 movabs rax, 0x80000000800
00137E3E c4e27d1805f564b409 vbroadcastss ymm0, dword ptr [rip + 0x9b464f5]
00137E47 480905e2ebef0b or qword ptr [rip + 0xbefebe2], rax
00137E4E 800de4ebef0b08 or byte ptr [rip + 0xbefebe4], 8
00137E55 48833d7b1e2b0a00 cmp qword ptr [rip + 0xa2b1e7b], 0
00137E5D c5fc560d9bebef0b vorps ymm1, ymm0, ymmword ptr [rip + 0xbefeb9b]
00137E65 c5fc110d93ebef0b vmovups ymmword ptr [rip + 0xbefeb93], ymm1
00137E6D c4e279180d0e39b409 vbroadcastss xmm1, dword ptr [rip + 0x9b4390e]
00137E76 c5f85605a2ebef0b vorps xmm0, xmm0, xmmword ptr [rip + 0xbefeba2]
00137E7E c5f811059aebef0b vmovups xmmword ptr [rip + 0xbefeb9a], xmm0
00137E86 c5fb108720070000 vmovsd xmm0, qword ptr [rdi + 0x720]
00137E8E c5f858c1 vaddps xmm0, xmm0, xmm1
00137E92 c4e37908d00b vroundps xmm2, xmm0, 0xb
00137E98 0f84acf0ffff je 0x136f4a
00137E9E e9610d0000 jmp 0x138c04
00137EA3 c4e27d58059064b409 vpbroadcastd ymm0, dword ptr [rip + 0x9b46490]
00137EAC c5fdeb0d4cebef0b vpor ymm1, ymm0, ymmword ptr [rip + 0xbefeb4c]
00137EB4 48b80008000000080000 movabs rax, 0x80000000800
00137EBE c5fe7f0d3aebef0b vmovdqu ymmword ptr [rip + 0xbefeb3a], ymm1
00137EC6 c5f9eb0552ebef0b vpor xmm0, xmm0, xmmword ptr [rip + 0xbefeb52]
00137ECE c5fa7f054aebef0b vmovdqu xmmword ptr [rip + 0xbefeb4a], xmm0
00137ED6 48090553ebef0b or qword ptr [rip + 0xbefeb53], rax
00137EDD 800d55ebef0b08 or byte ptr [rip + 0xbefeb55], 8
00137EE4 e9a4f2ffff jmp 0x13718d
00137EE9 48b80008000000080000 movabs rax, 0x80000000800
00137EF3 c4e27d18054064b409 vbroadcastss ymm0, dword ptr [rip + 0x9b46440]
00137EFC 4809052debef0b or qword ptr [rip + 0xbefeb2d], rax
00137F03 800d2febef0b08 or byte ptr [rip + 0xbefeb2f], 8
00137F0A 48833dc61d2b0a00 cmp qword ptr [rip + 0xa2b1dc6], 0
00137F12 c5fc560de6eaef0b vorps ymm1, ymm0, ymmword ptr [rip + 0xbefeae6]
00137F1A c5fc110ddeeaef0b vmovups ymmword ptr [rip + 0xbefeade], ymm1
00137F22 c5f85605f6eaef0b vorps xmm0, xmm0, xmmword ptr [rip + 0xbefeaf6]
00137F2A c5f81105eeeaef0b vmovups xmmword ptr [rip + 0xbefeaee], xmm0
00137F32 0f84c7eeffff je 0x136dff
00137F38 e9a7090000 jmp 0x1388e4
00137F3D 64488b0c2500000000 mov rcx, qword ptr fs:[0]
00137F46 83c820 or eax, 0x20
00137F49 66898170eeffff mov word ptr [rcx - 0x1190], ax
00137F50 e9a5ecffff jmp 0x136bfa
00137F55 c4e27d1805de63b409 vbroadcastss ymm0, dword ptr [rip + 0x9b463de]
00137F5E c5fc560d9aeaef0b vorps ymm1, ymm0, ymmword ptr [rip + 0xbefea9a]
00137F66 48b80008000000080000 movabs rax, 0x80000000800
00137F70 c5fc110d88eaef0b vmovups ymmword ptr [rip + 0xbefea88], ymm1
00137F78 c5f85605a0eaef0b vorps xmm0, xmm0, xmmword ptr [rip + 0xbefeaa0]
00137F80 c5f8110598eaef0b vmovups xmmword ptr [rip + 0xbefea98], xmm0
00137F88 480905a1eaef0b or qword ptr [rip + 0xbefeaa1], rax
00137F8F 800da3eaef0b08 or byte ptr [rip + 0xbefeaa3], 8
00137F96 e91cf0ffff jmp 0x136fb7
00137F9B e8600ae308 call 0x8f68a00
00137FA0 0f0b ud2
00137FA2 64488b042500000000 mov rax, qword ptr fs:[0]
00137FAB 80a070eefffffe and byte ptr [rax - 0x1190], 0xfe
00137FB2 c6803fefffff01 mov byte ptr [rax - 0x10c1], 1
00137FB9 e9fdebffff jmp 0x136bbb
00137FBE 64488b042500000000 mov rax, qword ptr fs:[0]
00137FC7 488b7c2420 mov rdi, qword ptr [rsp + 0x20]
00137FCC 0fb690bcfeffff movzx edx, byte ptr [rax - 0x144]
00137FD3 8b0f mov ecx, dword ptr [rdi]
00137FD5 89d6 mov esi, edx
00137FD7 c1e61c shl esi, 0x1c
00137FDA 81c600000010 add esi, 0x10000000
00137FE0 0fbae119 bt ecx, 0x19
00137FE4 7232 jb 0x138018
00137FE6 4c8b442420 mov r8, qword ptr [rsp + 0x20]
00137FEB 89cf mov edi, ecx
00137FED 89c8 mov eax, ecx
00137FEF 09f7 or edi, esi
00137FF1 f0410fb138 lock cmpxchg dword ptr [r8], edi
00137FF6 39c1 cmp ecx, eax
00137FF8 89c1 mov ecx, eax
00137FFA 75e4 jne 0x137fe0
00137FFC 89d0 mov eax, edx
00137FFE 488d0d4b6b280e lea rcx, [rip + 0xe286b4b]
00138005 be01000000 mov esi, 1
0013800A 31d2 xor edx, edx
0013800C 488b3cc1 mov rdi, qword ptr [rcx + rax*8]
00138010 48ffcf dec rdi
00138013 e8d8f5e208 call 0x8f675f0
00138018 488b442420 mov rax, qword ptr [rsp + 0x20]
0013801D b90000000e mov ecx, 0xe000000
00138022 8b00 mov eax, dword ptr [rax]
00138024 e906fcffff jmp 0x137c2f
00138029 64488b042500000000 mov rax, qword ptr fs:[0]
00138032 488b7c2450 mov rdi, qword ptr [rsp + 0x50]
00138037 0fb690bcfeffff movzx edx, byte ptr [rax - 0x144]
0013803E 8b0f mov ecx, dword ptr [rdi]
00138040 89d6 mov esi, edx
00138042 c1e61c shl esi, 0x1c
00138045 81c600000010 add esi, 0x10000000
0013804B 0fbae119 bt ecx, 0x19
0013804F 7232 jb 0x138083
00138051 4c8b442450 mov r8, qword ptr [rsp + 0x50]
00138056 89cf mov edi, ecx
00138058 89c8 mov eax, ecx
0013805A 09f7 or edi, esi
0013805C f0410fb138 lock cmpxchg dword ptr [r8], edi
00138061 39c1 cmp ecx, eax
00138063 89c1 mov ecx, eax
00138065 75e4 jne 0x13804b
00138067 89d0 mov eax, edx
00138069 488d0de06a280e lea rcx, [rip + 0xe286ae0]
00138070 be01000000 mov esi, 1
00138075 31d2 xor edx, edx
00138077 488b3cc1 mov rdi, qword ptr [rcx + rax*8]
0013807B 48ffcf dec rdi
0013807E e86df5e208 call 0x8f675f0
00138083 488b442450 mov rax, qword ptr [rsp + 0x50]
00138088 b90000000e mov ecx, 0xe000000
0013808D 8b00 mov eax, dword ptr [rax]
0013808F e968fcffff jmp 0x137cfc
00138094 4889fb mov rbx, rdi
00138097 4189f6 mov r14d, esi
0013809A 4d89c7 mov r15, r8
0013809D e85e7fecff call 0
001380A2 64488b042500000000 mov rax, qword ptr fs:[0]
001380AB 4c8ba0e0ffffff mov r12, qword ptr [rax - 0x20]
001380B2 e8497fecff call 0
001380B7 4d89e1 mov r9, r12
001380BA 4d89f8 mov r8, r15
001380BD 4489f6 mov esi, r14d
001380C0 4889df mov rdi, rbx
001380C3 e960eaffff jmp 0x136b28
001380C8 4889fb mov rbx, rdi
001380CB 4d89c6 mov r14, r8
001380CE 4d89cf mov r15, r9
001380D1 e82a7fecff call 0
001380D6 64488b042500000000 mov rax, qword ptr fs:[0]
001380DF 4d89f9 mov r9, r15
001380E2 4d89f0 mov r8, r14
001380E5 4889df mov rdi, rbx
001380E8 488b80e0ffffff mov rax, qword ptr [rax - 0x20]
001380EF e97ceaffff jmp 0x136b70
001380F4 4889fb mov rbx, rdi
001380F7 4d89c6 mov r14, r8
001380FA 4d89cf mov r15, r9
001380FD c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
00138103 c5f8295c2440 vmovaps xmmword ptr [rsp + 0x40], xmm3
00138109 c5f829642460 vmovaps xmmword ptr [rsp + 0x60], xmm4
0013810F c5f8296c2410 vmovaps xmmword ptr [rsp + 0x10], xmm5
00138115 c5f829742430 vmovaps xmmword ptr [rsp + 0x30], xmm6
0013811B c5f829bc2480000000 vmovaps xmmword ptr [rsp + 0x80], xmm7
00138124 c57829442450 vmovaps xmmword ptr [rsp + 0x50], xmm8
0013812A c578298c24a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm9
00138133 c578299424b0000000 vmovaps xmmword ptr [rsp + 0xb0], xmm10
0013813C c578299c24c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm11
00138145 c57829a424d0000000 vmovaps xmmword ptr [rsp + 0xd0], xmm12
0013814E e8ad7eecff call 0
00138153 c57828a424d0000000 vmovaps xmm12, xmmword ptr [rsp + 0xd0]
0013815C c578289c24c0000000 vmovaps xmm11, xmmword ptr [rsp + 0xc0]
00138165 c578289424b0000000 vmovaps xmm10, xmmword ptr [rsp + 0xb0]
0013816E c578288c24a0000000 vmovaps xmm9, xmmword ptr [rsp + 0xa0]
00138177 c57828442450 vmovaps xmm8, xmmword ptr [rsp + 0x50]
0013817D c5f828bc2480000000 vmovaps xmm7, xmmword ptr [rsp + 0x80]
00138186 c5f828742430 vmovaps xmm6, xmmword ptr [rsp + 0x30]
0013818C c5f8286c2410 vmovaps xmm5, xmmword ptr [rsp + 0x10]
00138192 c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
00138198 c5f8285c2440 vmovaps xmm3, xmmword ptr [rsp + 0x40]
0013819E c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
001381A4 4d89f9 mov r9, r15
001381A7 4d89f0 mov r8, r14
001381AA 4889df mov rdi, rbx
001381AD e91eebffff jmp 0x136cd0
001381B2 4989fe mov r14, rdi
001381B5 4d89c7 mov r15, r8
001381B8 4d89cc mov r12, r9
001381BB c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
001381C1 c5f8295c2440 vmovaps xmmword ptr [rsp + 0x40], xmm3
001381C7 c5f829642460 vmovaps xmmword ptr [rsp + 0x60], xmm4
001381CD c5f8296c2410 vmovaps xmmword ptr [rsp + 0x10], xmm5
001381D3 c5f829742430 vmovaps xmmword ptr [rsp + 0x30], xmm6
001381D9 c5f829bc2480000000 vmovaps xmmword ptr [rsp + 0x80], xmm7
001381E2 c57829442450 vmovaps xmmword ptr [rsp + 0x50], xmm8
001381E8 c578298c24a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm9
001381F1 c578299424b0000000 vmovaps xmmword ptr [rsp + 0xb0], xmm10
001381FA c5f8298424c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm0
00138203 e8f87decff call 0
00138208 c5f8288424c0000000 vmovaps xmm0, xmmword ptr [rsp + 0xc0]
00138211 c578289424b0000000 vmovaps xmm10, xmmword ptr [rsp + 0xb0]
0013821A c578288c24a0000000 vmovaps xmm9, xmmword ptr [rsp + 0xa0]
00138223 c57828442450 vmovaps xmm8, xmmword ptr [rsp + 0x50]
00138229 c5f828bc2480000000 vmovaps xmm7, xmmword ptr [rsp + 0x80]
00138232 c5f828742430 vmovaps xmm6, xmmword ptr [rsp + 0x30]
00138238 c5f8286c2410 vmovaps xmm5, xmmword ptr [rsp + 0x10]
0013823E c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
00138244 c5f8285c2440 vmovaps xmm3, xmmword ptr [rsp + 0x40]
0013824A c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
00138250 4d89e1 mov r9, r12
00138253 4d89f8 mov r8, r15
00138256 4c89f7 mov rdi, r14
00138259 e996eaffff jmp 0x136cf4
0013825E 4889fb mov rbx, rdi
00138261 4d89c4 mov r12, r8
00138264 4d89cd mov r13, r9
00138267 c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
0013826D c5f8295c2440 vmovaps xmmword ptr [rsp + 0x40], xmm3
00138273 c5f829642460 vmovaps xmmword ptr [rsp + 0x60], xmm4
00138279 c5f8296c2410 vmovaps xmmword ptr [rsp + 0x10], xmm5
0013827F c5f829742430 vmovaps xmmword ptr [rsp + 0x30], xmm6
00138285 c5f829bc2480000000 vmovaps xmmword ptr [rsp + 0x80], xmm7
0013828E c57829442450 vmovaps xmmword ptr [rsp + 0x50], xmm8
00138294 c578298c24a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm9
0013829D c578299424b0000000 vmovaps xmmword ptr [rsp + 0xb0], xmm10
001382A6 e8557decff call 0
001382AB 64488b042500000000 mov rax, qword ptr fs:[0]
001382B4 c578289424b0000000 vmovaps xmm10, xmmword ptr [rsp + 0xb0]
001382BD c578288c24a0000000 vmovaps xmm9, xmmword ptr [rsp + 0xa0]
001382C6 c57828442450 vmovaps xmm8, xmmword ptr [rsp + 0x50]
001382CC c5f828bc2480000000 vmovaps xmm7, xmmword ptr [rsp + 0x80]
001382D5 c5f828742430 vmovaps xmm6, xmmword ptr [rsp + 0x30]
001382DB c5f8286c2410 vmovaps xmm5, xmmword ptr [rsp + 0x10]
001382E1 c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
001382E7 c5f8285c2440 vmovaps xmm3, xmmword ptr [rsp + 0x40]
001382ED c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
001382F3 4d89e9 mov r9, r13
001382F6 4d89e0 mov r8, r12
001382F9 4889df mov rdi, rbx
001382FC 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
00138304 0f8442eaffff je 0x136d4c
0013830A e8f17cecff call 0
0013830F 64488b042500000000 mov rax, qword ptr fs:[0]
00138318 c578289424b0000000 vmovaps xmm10, xmmword ptr [rsp + 0xb0]
00138321 c578288c24a0000000 vmovaps xmm9, xmmword ptr [rsp + 0xa0]
0013832A c57828442450 vmovaps xmm8, xmmword ptr [rsp + 0x50]
00138330 c5f828bc2480000000 vmovaps xmm7, xmmword ptr [rsp + 0x80]
00138339 c5f828742430 vmovaps xmm6, xmmword ptr [rsp + 0x30]
0013833F c5f8286c2410 vmovaps xmm5, xmmword ptr [rsp + 0x10]
00138345 c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
0013834B c5f8285c2440 vmovaps xmm3, xmmword ptr [rsp + 0x40]
00138351 c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
00138357 4d89e9 mov r9, r13
0013835A 4d89e0 mov r8, r12
0013835D 4889df mov rdi, rbx
00138360 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
00138367 e9dce9ffff jmp 0x136d48
0013836C 4889fb mov rbx, rdi
0013836F 4d89c4 mov r12, r8
00138372 4d89cd mov r13, r9
00138375 c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
0013837B c5f8295c2440 vmovaps xmmword ptr [rsp + 0x40], xmm3
00138381 c5f829642460 vmovaps xmmword ptr [rsp + 0x60], xmm4
00138387 c5f8296c2410 vmovaps xmmword ptr [rsp + 0x10], xmm5
0013838D c5f829742430 vmovaps xmmword ptr [rsp + 0x30], xmm6
00138393 c5f829bc2480000000 vmovaps xmmword ptr [rsp + 0x80], xmm7
0013839C c57829442450 vmovaps xmmword ptr [rsp + 0x50], xmm8
001383A2 c578298c24a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm9
001383AB c578299424b0000000 vmovaps xmmword ptr [rsp + 0xb0], xmm10
001383B4 e8477cecff call 0
001383B9 64488b042500000000 mov rax, qword ptr fs:[0]
001383C2 c578289424b0000000 vmovaps xmm10, xmmword ptr [rsp + 0xb0]
001383CB c578288c24a0000000 vmovaps xmm9, xmmword ptr [rsp + 0xa0]
001383D4 c57828442450 vmovaps xmm8, xmmword ptr [rsp + 0x50]
001383DA c5f828bc2480000000 vmovaps xmm7, xmmword ptr [rsp + 0x80]
001383E3 c5f828742430 vmovaps xmm6, xmmword ptr [rsp + 0x30]
001383E9 c5f8286c2410 vmovaps xmm5, xmmword ptr [rsp + 0x10]
001383EF c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
001383F5 c5f8285c2440 vmovaps xmm3, xmmword ptr [rsp + 0x40]
001383FB c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
00138401 4d89e9 mov r9, r13
00138404 4d89e0 mov r8, r12
00138407 4889df mov rdi, rbx
0013840A 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
00138412 0f845be9ffff je 0x136d73
00138418 e8e37becff call 0
0013841D 64488b042500000000 mov rax, qword ptr fs:[0]
00138426 c578289424b0000000 vmovaps xmm10, xmmword ptr [rsp + 0xb0]
0013842F c578288c24a0000000 vmovaps xmm9, xmmword ptr [rsp + 0xa0]
00138438 c57828442450 vmovaps xmm8, xmmword ptr [rsp + 0x50]
0013843E c5f828bc2480000000 vmovaps xmm7, xmmword ptr [rsp + 0x80]
00138447 c5f828742430 vmovaps xmm6, xmmword ptr [rsp + 0x30]
0013844D c5f8286c2410 vmovaps xmm5, xmmword ptr [rsp + 0x10]
00138453 c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
00138459 c5f8285c2440 vmovaps xmm3, xmmword ptr [rsp + 0x40]
0013845F c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
00138465 4d89e9 mov r9, r13
00138468 4d89e0 mov r8, r12
0013846B 4889df mov rdi, rbx
0013846E 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
00138475 e9f5e8ffff jmp 0x136d6f
0013847A 4889fb mov rbx, rdi
0013847D 4d89c4 mov r12, r8
00138480 4d89cd mov r13, r9
00138483 c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
00138489 c5f8295c2440 vmovaps xmmword ptr [rsp + 0x40], xmm3
0013848F c5f829642460 vmovaps xmmword ptr [rsp + 0x60], xmm4
00138495 c5f8296c2410 vmovaps xmmword ptr [rsp + 0x10], xmm5
0013849B c5f829742430 vmovaps xmmword ptr [rsp + 0x30], xmm6
001384A1 c5f829842480000000 vmovaps xmmword ptr [rsp + 0x80], xmm0
001384AA c5f8294c2450 vmovaps xmmword ptr [rsp + 0x50], xmm1
001384B0 e84b7becff call 0
001384B5 c5f8284c2450 vmovaps xmm1, xmmword ptr [rsp + 0x50]
001384BB c5f828842480000000 vmovaps xmm0, xmmword ptr [rsp + 0x80]
001384C4 c5f828742430 vmovaps xmm6, xmmword ptr [rsp + 0x30]
001384CA c5f8286c2410 vmovaps xmm5, xmmword ptr [rsp + 0x10]
001384D0 c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
001384D6 c5f8285c2440 vmovaps xmm3, xmmword ptr [rsp + 0x40]
001384DC c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
001384E2 4d89e9 mov r9, r13
001384E5 4d89e0 mov r8, r12
001384E8 4889df mov rdi, rbx
001384EB e99de8ffff jmp 0x136d8d
001384F0 4989fc mov r12, rdi
001384F3 4d89c5 mov r13, r8
001384F6 4c894c2430 mov qword ptr [rsp + 0x30], r9
001384FB c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
00138501 c5fc29ac2480000000 vmovaps ymmword ptr [rsp + 0x80], ymm5
0013850A c5f8294c2410 vmovaps xmmword ptr [rsp + 0x10], xmm1
00138510 c5f829442440 vmovaps xmmword ptr [rsp + 0x40], xmm0
00138516 e8e57aecff call 0
0013851B c5f828442440 vmovaps xmm0, xmmword ptr [rsp + 0x40]
00138521 c5f8284c2410 vmovaps xmm1, xmmword ptr [rsp + 0x10]
00138527 c5fc28ac2480000000 vmovaps ymm5, ymmword ptr [rsp + 0x80]
00138530 c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
00138536 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
0013853B 4d89e8 mov r8, r13
0013853E 4c89e7 mov rdi, r12
00138541 e9e3e8ffff jmp 0x136e29
00138546 4889fb mov rbx, rdi
00138549 4d89c4 mov r12, r8
0013854C 4d89cd mov r13, r9
0013854F e8ac7aecff call 0
00138554 64488b042500000000 mov rax, qword ptr fs:[0]
0013855D 4d89e9 mov r9, r13
00138560 4d89e0 mov r8, r12
00138563 4889df mov rdi, rbx
00138566 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0013856E 0f8420e9ffff je 0x136e94
00138574 e8877aecff call 0
00138579 64488b042500000000 mov rax, qword ptr fs:[0]
00138582 4d89e9 mov r9, r13
00138585 4d89e0 mov r8, r12
00138588 4889df mov rdi, rbx
0013858B 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
00138592 e9f9e8ffff jmp 0x136e90
00138597 4889fb mov rbx, rdi
0013859A 4d89c4 mov r12, r8
0013859D 4d89cd mov r13, r9
001385A0 e85b7aecff call 0
001385A5 64488b042500000000 mov rax, qword ptr fs:[0]
001385AE 4d89e9 mov r9, r13
001385B1 4d89e0 mov r8, r12
001385B4 4889df mov rdi, rbx
001385B7 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
001385BF 0f84f6e8ffff je 0x136ebb
001385C5 e8367aecff call 0
001385CA 64488b042500000000 mov rax, qword ptr fs:[0]
001385D3 4d89e9 mov r9, r13
001385D6 4d89e0 mov r8, r12
001385D9 4889df mov rdi, rbx
001385DC 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
001385E3 e9cfe8ffff jmp 0x136eb7
001385E8 4889fb mov rbx, rdi
001385EB 4d89c4 mov r12, r8
001385EE 4d89cd mov r13, r9
001385F1 e80a7aecff call 0
001385F6 4d89e9 mov r9, r13
001385F9 4d89e0 mov r8, r12
001385FC 4889df mov rdi, rbx
001385FF e9c5e8ffff jmp 0x136ec9
00138604 4989fc mov r12, rdi
00138607 4d89c5 mov r13, r8
0013860A 4c894c2430 mov qword ptr [rsp + 0x30], r9
0013860F c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
00138615 e8e679ecff call 0
0013861A c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
00138620 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
00138625 4d89e8 mov r8, r13
00138628 4c89e7 mov rdi, r12
0013862B e938e9ffff jmp 0x136f68
00138630 4889fb mov rbx, rdi
00138633 4d89c4 mov r12, r8
00138636 4d89cd mov r13, r9
00138639 c5f97f6c2410 vmovdqa xmmword ptr [rsp + 0x10], xmm5
0013863F c5f8294c2430 vmovaps xmmword ptr [rsp + 0x30], xmm1
00138645 c5f829442420 vmovaps xmmword ptr [rsp + 0x20], xmm0
0013864B e8b079ecff call 0
00138650 c4e27918153323b409 vbroadcastss xmm2, dword ptr [rip + 0x9b42333]
00138659 c5f828442420 vmovaps xmm0, xmmword ptr [rsp + 0x20]
0013865F c5f8284c2430 vmovaps xmm1, xmmword ptr [rsp + 0x30]
00138665 c5f96f6c2410 vmovdqa xmm5, xmmword ptr [rsp + 0x10]
0013866B 4d89e9 mov r9, r13
0013866E 4d89e0 mov r8, r12
00138671 4889df mov rdi, rbx
00138674 e908eaffff jmp 0x137081
00138679 4989fc mov r12, rdi
0013867C 4d89c5 mov r13, r8
0013867F 4c894c2430 mov qword ptr [rsp + 0x30], r9
00138684 c5f97f6c2410 vmovdqa xmmword ptr [rsp + 0x10], xmm5
0013868A c5f829442420 vmovaps xmmword ptr [rsp + 0x20], xmm0
00138690 e86b79ecff call 0
00138695 c5f828442420 vmovaps xmm0, xmmword ptr [rsp + 0x20]
0013869B c5f96f6c2410 vmovdqa xmm5, xmmword ptr [rsp + 0x10]
001386A1 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
001386A6 4d89e8 mov r8, r13
001386A9 4c89e7 mov rdi, r12
001386AC e9f4e9ffff jmp 0x1370a5
001386B1 4889fb mov rbx, rdi
001386B4 4d89c4 mov r12, r8
001386B7 4d89cd mov r13, r9
001386BA e84179ecff call 0
001386BF 64488b042500000000 mov rax, qword ptr fs:[0]
001386C8 4d89e9 mov r9, r13
001386CB 4d89e0 mov r8, r12
001386CE 4889df mov rdi, rbx
001386D1 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
001386D9 0f8412eaffff je 0x1370f1
001386DF e81c79ecff call 0
001386E4 64488b042500000000 mov rax, qword ptr fs:[0]
001386ED 4d89e9 mov r9, r13
001386F0 4d89e0 mov r8, r12
001386F3 4889df mov rdi, rbx
001386F6 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
001386FD e9ebe9ffff jmp 0x1370ed
00138702 4889fb mov rbx, rdi
00138705 4d89c4 mov r12, r8
00138708 4d89cd mov r13, r9
0013870B e8f078ecff call 0
00138710 64488b042500000000 mov rax, qword ptr fs:[0]
00138719 4d89e9 mov r9, r13
0013871C 4d89e0 mov r8, r12
0013871F 4889df mov rdi, rbx
00138722 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0013872A 0f84e8e9ffff je 0x137118
00138730 e8cb78ecff call 0
00138735 64488b042500000000 mov rax, qword ptr fs:[0]
0013873E 4d89e9 mov r9, r13
00138741 4d89e0 mov r8, r12
00138744 4889df mov rdi, rbx
00138747 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0013874E e9c1e9ffff jmp 0x137114
00138753 4889fb mov rbx, rdi
00138756 4d89c4 mov r12, r8
00138759 4d89cd mov r13, r9
0013875C e89f78ecff call 0
00138761 4d89e9 mov r9, r13
00138764 4d89e0 mov r8, r12
00138767 4889df mov rdi, rbx
0013876A e9b7e9ffff jmp 0x137126
0013876F 4889fb mov rbx, rdi
00138772 4d89c4 mov r12, r8
00138775 4d89cd mov r13, r9
00138778 e88378ecff call 0
0013877D 64488b042500000000 mov rax, qword ptr fs:[0]
00138786 4d89e9 mov r9, r13
00138789 4d89e0 mov r8, r12
0013878C 4889df mov rdi, rbx
0013878F f68010ffffff06 test byte ptr [rax - 0xf0], 6
00138796 0f851beaffff jne 0x1371b7
0013879C e85f78ecff call 0
001387A1 64488b042500000000 mov rax, qword ptr fs:[0]
001387AA 4d89e9 mov r9, r13
001387AD 4d89e0 mov r8, r12
001387B0 4889df mov rdi, rbx
001387B3 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
001387B9 e9f0e9ffff jmp 0x1371ae
001387BE 4889fb mov rbx, rdi
001387C1 4d89c4 mov r12, r8
001387C4 4d89cd mov r13, r9
001387C7 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
001387CD e82e78ecff call 0
001387D2 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
001387D8 4d89e9 mov r9, r13
001387DB 4d89e0 mov r8, r12
001387DE 4889df mov rdi, rbx
001387E1 e90eeaffff jmp 0x1371f4
001387E6 c5f829bc24a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm7
001387EF c5f829742450 vmovaps xmmword ptr [rsp + 0x50], xmm6
001387F5 c5fc29ac2480000000 vmovaps ymmword ptr [rsp + 0x80], ymm5
001387FE c5f829642460 vmovaps xmmword ptr [rsp + 0x60], xmm4
00138804 c5f8295c2440 vmovaps xmmword ptr [rsp + 0x40], xmm3
0013880A c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
00138810 4c894c2430 mov qword ptr [rsp + 0x30], r9
00138815 48897c2410 mov qword ptr [rsp + 0x10], rdi
0013881A e8e177ecff call 0
0013881F 64488b042500000000 mov rax, qword ptr fs:[0]
00138828 48833da0142b0a00 cmp qword ptr [rip + 0xa2b14a0], 0
00138830 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
00138838 0f85bd0e0000 jne 0x1396fb
0013883E 644c8b2c2500000000 mov r13, qword ptr fs:[0]
00138847 488d1db2e1ef0b lea rbx, [rip + 0xbefe1b2]
0013884E 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
00138856 4101c4 add r12d, eax
00138859 42804ca30108 or byte ptr [rbx + r12*4 + 1], 8
0013885F e89c77ecff call 0
00138864 410fb685bcfeffff movzx eax, byte ptr [r13 - 0x144]
0013886C 410fb68d08fcffff movzx ecx, byte ptr [r13 - 0x3f8]
00138874 01c1 add ecx, eax
00138876 804c8b1508 or byte ptr [rbx + rcx*4 + 0x15], 8
0013887B e88077ecff call 0
00138880 458aa5bcfeffff mov r12b, byte ptr [r13 - 0x144]
00138887 64488b042500000000 mov rax, qword ptr fs:[0]
00138890 410fb6cc movzx ecx, r12b
00138894 488d1565e1ef0b lea rdx, [rip + 0xbefe165]
0013889B c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
001388A1 c5f8285c2440 vmovaps xmm3, xmmword ptr [rsp + 0x40]
001388A7 c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
001388AD c5fc28ac2480000000 vmovaps ymm5, ymmword ptr [rsp + 0x80]
001388B6 c5f828742450 vmovaps xmm6, xmmword ptr [rsp + 0x50]
001388BC c5f828bc24a0000000 vmovaps xmm7, xmmword ptr [rsp + 0xa0]
001388C5 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
001388CA 4c8b05d7162b0a mov r8, qword ptr [rip + 0xa2b16d7]
001388D1 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
001388D6 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
001388DD 01c1 add ecx, eax
001388DF 804c8a2908 or byte ptr [rdx + rcx*4 + 0x29], 8
001388E4 c5f829bc24a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm7
001388ED c5f829742450 vmovaps xmmword ptr [rsp + 0x50], xmm6
001388F3 c5fc29ac2480000000 vmovaps ymmword ptr [rsp + 0x80], ymm5
001388FC c5f829642460 vmovaps xmmword ptr [rsp + 0x60], xmm4
00138902 c5f8295c2440 vmovaps xmmword ptr [rsp + 0x40], xmm3
00138908 c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
0013890E 4889fb mov rbx, rdi
00138911 4d89c4 mov r12, r8
00138914 4d89cd mov r13, r9
00138917 e8e476ecff call 0
0013891C c5f828bc24a0000000 vmovaps xmm7, xmmword ptr [rsp + 0xa0]
00138925 c5f828742450 vmovaps xmm6, xmmword ptr [rsp + 0x50]
0013892B c5fc28ac2480000000 vmovaps ymm5, ymmword ptr [rsp + 0x80]
00138934 c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
0013893A c5f8285c2440 vmovaps xmm3, xmmword ptr [rsp + 0x40]
00138940 c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
00138946 4d89e9 mov r9, r13
00138949 4d89e0 mov r8, r12
0013894C 4889df mov rdi, rbx
0013894F e9abe4ffff jmp 0x136dff
00138954 48897c2410 mov qword ptr [rsp + 0x10], rdi
00138959 4c894c2430 mov qword ptr [rsp + 0x30], r9
0013895E c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
00138964 c5f8295c2440 vmovaps xmmword ptr [rsp + 0x40], xmm3
0013896A c5f829642460 vmovaps xmmword ptr [rsp + 0x60], xmm4
00138970 c5fc29ac2480000000 vmovaps ymmword ptr [rsp + 0x80], ymm5
00138979 c5f829742450 vmovaps xmmword ptr [rsp + 0x50], xmm6
0013897F c5f829bc24a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm7
00138988 e87376ecff call 0
0013898D 644c8b2c2500000000 mov r13, qword ptr fs:[0]
00138996 488d0d63e0ef0b lea rcx, [rip + 0xbefe063]
0013899D 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
001389A5 450fb6a5bcfeffff movzx r12d, byte ptr [r13 - 0x144]
001389AD 01c3 add ebx, eax
001389AF 804c990108 or byte ptr [rcx + rbx*4 + 1], 8
001389B4 4889cb mov rbx, rcx
001389B7 e84476ecff call 0
001389BC 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
001389C4 4401e0 add eax, r12d
001389C7 450fb6a5bcfeffff movzx r12d, byte ptr [r13 - 0x144]
001389CF 804c831508 or byte ptr [rbx + rax*4 + 0x15], 8
001389D4 e82776ecff call 0
001389D9 c5f828bc24a0000000 vmovaps xmm7, xmmword ptr [rsp + 0xa0]
001389E2 c5f828742450 vmovaps xmm6, xmmword ptr [rsp + 0x50]
001389E8 c5fc28ac2480000000 vmovaps ymm5, ymmword ptr [rsp + 0x80]
001389F1 c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
001389F7 c5f8285c2440 vmovaps xmm3, xmmword ptr [rsp + 0x40]
001389FD c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
00138A03 410fb69d08fcffff movzx ebx, byte ptr [r13 - 0x3f8]
00138A0B 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
00138A10 4c8b0591152b0a mov r8, qword ptr [rip + 0xa2b1591]
00138A17 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
00138A1C 4c01e3 add rbx, r12
00138A1F e9cfe3ffff jmp 0x136df3
00138A24 4c894c2430 mov qword ptr [rsp + 0x30], r9
00138A29 48897c2410 mov qword ptr [rsp + 0x10], rdi
00138A2E e8cd75ecff call 0
00138A33 64488b042500000000 mov rax, qword ptr fs:[0]
00138A3C 48833d8c122b0a00 cmp qword ptr [rip + 0xa2b128c], 0
00138A44 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
00138A4C 0f85070d0000 jne 0x139759
00138A52 644c8b2c2500000000 mov r13, qword ptr fs:[0]
00138A5B 488d1d9edfef0b lea rbx, [rip + 0xbefdf9e]
00138A62 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
00138A6A 4101c4 add r12d, eax
00138A6D 42804ca30108 or byte ptr [rbx + r12*4 + 1], 8
00138A73 e88875ecff call 0
00138A78 410fb685bcfeffff movzx eax, byte ptr [r13 - 0x144]
00138A80 410fb68d08fcffff movzx ecx, byte ptr [r13 - 0x3f8]
00138A88 01c1 add ecx, eax
00138A8A 804c8b1508 or byte ptr [rbx + rcx*4 + 0x15], 8
00138A8F e86c75ecff call 0
00138A94 410fb685bcfeffff movzx eax, byte ptr [r13 - 0x144]
00138A9C 410fb68d08fcffff movzx ecx, byte ptr [r13 - 0x3f8]
00138AA4 01c1 add ecx, eax
00138AA6 804c8b2908 or byte ptr [rbx + rcx*4 + 0x29], 8
00138AAB 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
00138AB0 4c8b05f1142b0a mov r8, qword ptr [rip + 0xa2b14f1]
00138AB7 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
00138ABC e9cce6ffff jmp 0x13718d
00138AC1 48897c2410 mov qword ptr [rsp + 0x10], rdi
00138AC6 4c894c2430 mov qword ptr [rsp + 0x30], r9
00138ACB e83075ecff call 0
00138AD0 644c8b2c2500000000 mov r13, qword ptr fs:[0]
00138AD9 488d0d20dfef0b lea rcx, [rip + 0xbefdf20]
00138AE0 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
00138AE8 410fb69dbcfeffff movzx ebx, byte ptr [r13 - 0x144]
00138AF0 4101c4 add r12d, eax
00138AF3 42804ca10108 or byte ptr [rcx + r12*4 + 1], 8
00138AF9 4989cc mov r12, rcx
00138AFC e8ff74ecff call 0
00138B01 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
00138B09 01d8 add eax, ebx
00138B0B 410fb69dbcfeffff movzx ebx, byte ptr [r13 - 0x144]
00138B13 41804c841508 or byte ptr [r12 + rax*4 + 0x15], 8
00138B19 e8e274ecff call 0
00138B1E 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
00138B26 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
00138B2B 4c8b0576142b0a mov r8, qword ptr [rip + 0xa2b1476]
00138B32 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
00138B37 4801d8 add rax, rbx
00138B3A e942e6ffff jmp 0x137181
00138B3F 4c894c2430 mov qword ptr [rsp + 0x30], r9
00138B44 48897c2410 mov qword ptr [rsp + 0x10], rdi
00138B49 e8b274ecff call 0
00138B4E 64488b042500000000 mov rax, qword ptr fs:[0]
00138B57 48833d71112b0a00 cmp qword ptr [rip + 0xa2b1171], 0
00138B5F 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
00138B67 0f855b0c0000 jne 0x1397c8
00138B6D 644c8b2c2500000000 mov r13, qword ptr fs:[0]
00138B76 488d1d83deef0b lea rbx, [rip + 0xbefde83]
00138B7D 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
00138B85 4101c4 add r12d, eax
00138B88 42804ca30108 or byte ptr [rbx + r12*4 + 1], 8
00138B8E e86d74ecff call 0
00138B93 410fb685bcfeffff movzx eax, byte ptr [r13 - 0x144]
00138B9B 410fb68d08fcffff movzx ecx, byte ptr [r13 - 0x3f8]
00138BA3 01c1 add ecx, eax
00138BA5 804c8b1508 or byte ptr [rbx + rcx*4 + 0x15], 8
00138BAA e85174ecff call 0
00138BAF 458aa5bcfeffff mov r12b, byte ptr [r13 - 0x144]
00138BB6 64488b042500000000 mov rax, qword ptr fs:[0]
00138BBF 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
00138BC4 410fb6cc movzx ecx, r12b
00138BC8 488d1531deef0b lea rdx, [rip + 0xbefde31]
00138BCF c4e279180dac2bb409 vbroadcastss xmm1, dword ptr [rip + 0x9b42bac]
00138BD8 4c8b05c9132b0a mov r8, qword ptr [rip + 0xa2b13c9]
00138BDF 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
00138BE4 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
00138BEB 01c1 add ecx, eax
00138BED 804c8a2908 or byte ptr [rdx + rcx*4 + 0x29], 8
00138BF2 c5fb108720070000 vmovsd xmm0, qword ptr [rdi + 0x720]
00138BFA c5f858c1 vaddps xmm0, xmm0, xmm1
00138BFE c4e37908d00b vroundps xmm2, xmm0, 0xb
00138C04 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
00138C0A 4889fb mov rbx, rdi
00138C0D 4d89c4 mov r12, r8
00138C10 4d89cd mov r13, r9
00138C13 e8e873ecff call 0
00138C18 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
00138C1E 4d89e9 mov r9, r13
00138C21 4d89e0 mov r8, r12
00138C24 4889df mov rdi, rbx
00138C27 e91ee3ffff jmp 0x136f4a
00138C2C 48897c2410 mov qword ptr [rsp + 0x10], rdi
00138C31 4c894c2430 mov qword ptr [rsp + 0x30], r9
00138C36 e8c573ecff call 0
00138C3B 644c8b2c2500000000 mov r13, qword ptr fs:[0]
00138C44 488d0db5ddef0b lea rcx, [rip + 0xbefddb5]
00138C4B 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
00138C53 450fb6a5bcfeffff movzx r12d, byte ptr [r13 - 0x144]
00138C5B 01c3 add ebx, eax
00138C5D 804c990108 or byte ptr [rcx + rbx*4 + 1], 8
00138C62 4889cb mov rbx, rcx
00138C65 e89673ecff call 0
00138C6A 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
00138C72 4401e0 add eax, r12d
00138C75 450fb6a5bcfeffff movzx r12d, byte ptr [r13 - 0x144]
00138C7D 804c831508 or byte ptr [rbx + rax*4 + 0x15], 8
00138C82 e87973ecff call 0
00138C87 410fb69d08fcffff movzx ebx, byte ptr [r13 - 0x3f8]
00138C8F 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
00138C94 4c8b050d132b0a mov r8, qword ptr [rip + 0xa2b130d]
00138C9B 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
00138CA0 4c01e3 add rbx, r12
00138CA3 e97be2ffff jmp 0x136f23
00138CA8 4889fb mov rbx, rdi
00138CAB 4d89c4 mov r12, r8
00138CAE 4d89cd mov r13, r9
00138CB1 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
00138CB7 e84473ecff call 0
00138CBC 64488b042500000000 mov rax, qword ptr fs:[0]
00138CC5 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
00138CCB 4d89e9 mov r9, r13
00138CCE 4d89e0 mov r8, r12
00138CD1 4889df mov rdi, rbx
00138CD4 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
00138CDC 0f844fe5ffff je 0x137231
00138CE2 e81973ecff call 0
00138CE7 64488b042500000000 mov rax, qword ptr fs:[0]
00138CF0 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
00138CF6 4d89e9 mov r9, r13
00138CF9 4d89e0 mov r8, r12
00138CFC 4889df mov rdi, rbx
00138CFF 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
00138D06 e922e5ffff jmp 0x13722d
00138D0B 4889fb mov rbx, rdi
00138D0E 4d89c4 mov r12, r8
00138D11 4d89cd mov r13, r9
00138D14 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
00138D1A e8e172ecff call 0
00138D1F 64488b042500000000 mov rax, qword ptr fs:[0]
00138D28 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
00138D2E 4d89e9 mov r9, r13
00138D31 4d89e0 mov r8, r12
00138D34 4889df mov rdi, rbx
00138D37 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
00138D3F 0f8413e5ffff je 0x137258
00138D45 e8b672ecff call 0
00138D4A 64488b042500000000 mov rax, qword ptr fs:[0]
00138D53 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
00138D59 4d89e9 mov r9, r13
00138D5C 4d89e0 mov r8, r12
00138D5F 4889df mov rdi, rbx
00138D62 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
00138D69 e9e6e4ffff jmp 0x137254
00138D6E 4889fb mov rbx, rdi
00138D71 4d89c7 mov r15, r8
00138D74 4d89cc mov r12, r9
00138D77 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
00138D7D e87e72ecff call 0
00138D82 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
00138D88 4d89e1 mov r9, r12
00138D8B 4d89f8 mov r8, r15
00138D8E 4889df mov rdi, rbx
00138D91 e9d0e4ffff jmp 0x137266
00138D96 48b80008000000080000 movabs rax, 0x80000000800
00138DA0 c4e27d18059355b409 vbroadcastss ymm0, dword ptr [rip + 0x9b45593]
00138DA9 48090580dcef0b or qword ptr [rip + 0xbefdc80], rax
00138DB0 800d82dcef0b08 or byte ptr [rip + 0xbefdc82], 8
00138DB7 48833d190f2b0a00 cmp qword ptr [rip + 0xa2b0f19], 0
00138DBF c5fc560d39dcef0b vorps ymm1, ymm0, ymmword ptr [rip + 0xbefdc39]
00138DC7 c5fc110d31dcef0b vmovups ymmword ptr [rip + 0xbefdc31], ymm1
00138DCF c5f8560549dcef0b vorps xmm0, xmm0, xmmword ptr [rip + 0xbefdc49]
00138DD7 c5f8110541dcef0b vmovups xmmword ptr [rip + 0xbefdc41], xmm0
00138DDF 0f84e8e4ffff je 0x1372cd
00138DE5 e9a7000000 jmp 0x138e91
00138DEA c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
00138DF0 4c894c2430 mov qword ptr [rsp + 0x30], r9
00138DF5 4889fb mov rbx, rdi
00138DF8 e80372ecff call 0
00138DFD 64488b042500000000 mov rax, qword ptr fs:[0]
00138E06 48833dc20e2b0a00 cmp qword ptr [rip + 0xa2b0ec2], 0
00138E0E 440fb6b8bcfeffff movzx r15d, byte ptr [rax - 0x144]
00138E16 0f850a0a0000 jne 0x139826
00138E1C 644c8b242500000000 mov r12, qword ptr fs:[0]
00138E25 4c8d2dd4dbef0b lea r13, [rip + 0xbefdbd4]
00138E2C 410fb6842408fcffff movzx eax, byte ptr [r12 - 0x3f8]
00138E35 4101c7 add r15d, eax
00138E38 43804cbd0108 or byte ptr [r13 + r15*4 + 1], 8
00138E3E e8bd71ecff call 0
00138E43 410fb68424bcfeffff movzx eax, byte ptr [r12 - 0x144]
00138E4C 410fb68c2408fcffff movzx ecx, byte ptr [r12 - 0x3f8]
00138E55 01c1 add ecx, eax
00138E57 41804c8d1508 or byte ptr [r13 + rcx*4 + 0x15], 8
00138E5D e89e71ecff call 0
00138E62 410fb68424bcfeffff movzx eax, byte ptr [r12 - 0x144]
00138E6B 410fb68c2408fcffff movzx ecx, byte ptr [r12 - 0x3f8]
00138E74 01c1 add ecx, eax
00138E76 41804c8d2908 or byte ptr [r13 + rcx*4 + 0x29], 8
00138E7C c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
00138E82 4c8b051f112b0a mov r8, qword ptr [rip + 0xa2b111f]
00138E89 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
00138E8E 4889df mov rdi, rbx
00138E91 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
00138E97 4889fb mov rbx, rdi
00138E9A 4d89c7 mov r15, r8
00138E9D 4d89cc mov r12, r9
00138EA0 e85b71ecff call 0
00138EA5 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
00138EAB 4d89e1 mov r9, r12
00138EAE 4d89f8 mov r8, r15
00138EB1 4889df mov rdi, rbx
00138EB4 e914e4ffff jmp 0x1372cd
00138EB9 48897c2410 mov qword ptr [rsp + 0x10], rdi
00138EBE 4c89cb mov rbx, r9
00138EC1 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
00138EC7 e83471ecff call 0
00138ECC 644c8b242500000000 mov r12, qword ptr fs:[0]
00138ED5 488d0d24dbef0b lea rcx, [rip + 0xbefdb24]
00138EDC 410fb6842408fcffff movzx eax, byte ptr [r12 - 0x3f8]
00138EE5 450fb6ac24bcfeffff movzx r13d, byte ptr [r12 - 0x144]
00138EEE 4101c7 add r15d, eax
00138EF1 42804cb90108 or byte ptr [rcx + r15*4 + 1], 8
00138EF7 e80471ecff call 0
00138EFC 410fb6842408fcffff movzx eax, byte ptr [r12 - 0x3f8]
00138F05 488d0df4daef0b lea rcx, [rip + 0xbefdaf4]
00138F0C 450fb6bc24bcfeffff movzx r15d, byte ptr [r12 - 0x144]
00138F15 4401e8 add eax, r13d
00138F18 804c811508 or byte ptr [rcx + rax*4 + 0x15], 8
00138F1D e8de70ecff call 0
00138F22 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
00138F28 410fb6842408fcffff movzx eax, byte ptr [r12 - 0x3f8]
00138F31 4c8b0570102b0a mov r8, qword ptr [rip + 0xa2b1070]
00138F38 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
00138F3D 4989d9 mov r9, rbx
00138F40 4c01f8 add rax, r15
00138F43 e979e3ffff jmp 0x1372c1
00138F48 4989ff mov r15, rdi
00138F4B 4d89c4 mov r12, r8
00138F4E 4d89cd mov r13, r9
00138F51 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
00138F57 e8a470ecff call 0
00138F5C c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
00138F62 4d89e9 mov r9, r13
00138F65 4d89e0 mov r8, r12
00138F68 4c89ff mov rdi, r15
00138F6B e97be3ffff jmp 0x1372eb
00138F70 4889fb mov rbx, rdi
00138F73 4d89c7 mov r15, r8
00138F76 4d89cc mov r12, r9
00138F79 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
00138F7F c5f829442410 vmovaps xmmword ptr [rsp + 0x10], xmm0
00138F85 e87670ecff call 0
00138F8A c5f828442410 vmovaps xmm0, xmmword ptr [rsp + 0x10]
00138F90 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
00138F96 4d89e1 mov r9, r12
00138F99 4d89f8 mov r8, r15
00138F9C 4889df mov rdi, rbx
00138F9F e97ae3ffff jmp 0x13731e
00138FA4 4989ff mov r15, rdi
00138FA7 4d89c4 mov r12, r8
00138FAA 4d89cd mov r13, r9
00138FAD c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
00138FB3 c5f829442410 vmovaps xmmword ptr [rsp + 0x10], xmm0
00138FB9 e84270ecff call 0
00138FBE c5f828442410 vmovaps xmm0, xmmword ptr [rsp + 0x10]
00138FC4 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
00138FCA 4d89e9 mov r9, r13
00138FCD 4d89e0 mov r8, r12
00138FD0 4c89ff mov rdi, r15
00138FD3 e964e3ffff jmp 0x13733c
00138FD8 4889fb mov rbx, rdi
00138FDB 4d89c7 mov r15, r8
00138FDE 4d89cc mov r12, r9
00138FE1 c5f929442410 vmovapd xmmword ptr [rsp + 0x10], xmm0
00138FE7 e81470ecff call 0
00138FEC c5f928442410 vmovapd xmm0, xmmword ptr [rsp + 0x10]
00138FF2 4d89e1 mov r9, r12
00138FF5 4d89f8 mov r8, r15
00138FF8 4889df mov rdi, rbx
00138FFB e970e3ffff jmp 0x137370
00139000 4989ff mov r15, rdi
00139003 4d89c4 mov r12, r8
00139006 4d89cd mov r13, r9
00139009 c5f929442410 vmovapd xmmword ptr [rsp + 0x10], xmm0
0013900F e8ec6fecff call 0
00139014 c5f928442410 vmovapd xmm0, xmmword ptr [rsp + 0x10]
0013901A 4d89e9 mov r9, r13
0013901D 4d89e0 mov r8, r12
00139020 4c89ff mov rdi, r15
00139023 e966e3ffff jmp 0x13738e
00139028 c4e2791805d34fb409 vbroadcastss xmm0, dword ptr [rip + 0x9b44fd3]
00139031 c4e2791815a212b409 vbroadcastss xmm2, dword ptr [rip + 0x9b412a2]
0013903A 4989ff mov r15, rdi
0013903D 488d5740 lea rdx, [rdi + 0x40]
00139041 4c89f7 mov rdi, r14
00139044 4c89c3 mov rbx, r8
00139047 4d89ce mov r14, r9
0013904A 4c89fe mov rsi, r15
0013904D c5f853c8 vrcpps xmm1, xmm0
00139051 c4e271bcd0 vfnmadd231ps xmm2, xmm1, xmm0
00139056 c5f857c0 vxorps xmm0, xmm0, xmm0
0013905A c4e27198d1 vfmadd132ps xmm2, xmm1, xmm1
0013905F c4e279180d6c29b409 vbroadcastss xmm1, dword ptr [rip + 0x9b4296c]
00139068 c5e859c0 vmulps xmm0, xmm2, xmm0
0013906C c4e37908c003 vroundps xmm0, xmm0, 3
00139072 c5f859c9 vmulps xmm1, xmm0, xmm1
00139076 c5fa5bc0 vcvttps2dq xmm0, xmm0
0013907A c5f96bc0 vpackssdw xmm0, xmm0, xmm0
0013907E c4e37121c034 vinsertps xmm0, xmm1, xmm0, 0x34
00139084 e8b7dff603 call 0x40a7040
00139089 4d89f1 mov r9, r14
0013908C 4989d8 mov r8, rbx
0013908F 4c89ff mov rdi, r15
00139092 e922e9ffff jmp 0x1379b9
00139097 4889fb mov rbx, rdi
0013909A 4d89c4 mov r12, r8
0013909D 4d89cd mov r13, r9
001390A0 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
001390A6 e8556fecff call 0
001390AB c4e27918052812b409 vbroadcastss xmm0, dword ptr [rip + 0x9b41228]
001390B4 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
001390BA 4d89e9 mov r9, r13
001390BD 4d89e0 mov r8, r12
001390C0 4889df mov rdi, rbx
001390C3 e9dbe9ffff jmp 0x137aa3
001390C8 4989fc mov r12, rdi
001390CB 4d89c5 mov r13, r8
001390CE 4c894c2430 mov qword ptr [rsp + 0x30], r9
001390D3 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
001390D9 c5f829442420 vmovaps xmmword ptr [rsp + 0x20], xmm0
001390DF e81c6fecff call 0
001390E4 c5f828442420 vmovaps xmm0, xmmword ptr [rsp + 0x20]
001390EA c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
001390F0 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
001390F5 4d89e8 mov r8, r13
001390F8 4c89e7 mov rdi, r12
001390FB e9c5e9ffff jmp 0x137ac5
00139100 4889fb mov rbx, rdi
00139103 4d89c4 mov r12, r8
00139106 4d89cd mov r13, r9
00139109 e8f26eecff call 0
0013910E 64488b042500000000 mov rax, qword ptr fs:[0]
00139117 4d89e9 mov r9, r13
0013911A 4d89e0 mov r8, r12
0013911D 4889df mov rdi, rbx
00139120 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
00139128 0f84e3e9ffff je 0x137b11
0013912E e8cd6eecff call 0
00139133 64488b042500000000 mov rax, qword ptr fs:[0]
0013913C 4d89e9 mov r9, r13
0013913F 4d89e0 mov r8, r12
00139142 4889df mov rdi, rbx
00139145 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0013914C e9bce9ffff jmp 0x137b0d
00139151 4889fb mov rbx, rdi
00139154 4d89c4 mov r12, r8
00139157 4d89cd mov r13, r9
0013915A e8a16eecff call 0
0013915F 64488b042500000000 mov rax, qword ptr fs:[0]
00139168 4d89e9 mov r9, r13
0013916B 4d89e0 mov r8, r12
0013916E 4889df mov rdi, rbx
00139171 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
00139179 0f84b9e9ffff je 0x137b38
0013917F e87c6eecff call 0
00139184 64488b042500000000 mov rax, qword ptr fs:[0]
0013918D 4d89e9 mov r9, r13
00139190 4d89e0 mov r8, r12
00139193 4889df mov rdi, rbx
00139196 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0013919D e992e9ffff jmp 0x137b34
001391A2 4889fb mov rbx, rdi
001391A5 4d89c4 mov r12, r8
001391A8 4d89cd mov r13, r9
001391AB e8506eecff call 0
001391B0 4d89e9 mov r9, r13
001391B3 4d89e0 mov r8, r12
001391B6 4889df mov rdi, rbx
001391B9 e988e9ffff jmp 0x137b46
001391BE 4c894c2430 mov qword ptr [rsp + 0x30], r9
001391C3 48897c2410 mov qword ptr [rsp + 0x10], rdi
001391C8 e8336eecff call 0
001391CD 64488b042500000000 mov rax, qword ptr fs:[0]
001391D6 48833df20a2b0a00 cmp qword ptr [rip + 0xa2b0af2], 0
001391DE 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
001391E6 0f85b0060000 jne 0x13989c
001391EC 644c8b2c2500000000 mov r13, qword ptr fs:[0]
001391F5 488d1d04d8ef0b lea rbx, [rip + 0xbefd804]
001391FC 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
00139204 4101c4 add r12d, eax
00139207 42804ca30108 or byte ptr [rbx + r12*4 + 1], 8
0013920D e8ee6decff call 0
00139212 410fb685bcfeffff movzx eax, byte ptr [r13 - 0x144]
0013921A 410fb68d08fcffff movzx ecx, byte ptr [r13 - 0x3f8]
00139222 01c1 add ecx, eax
00139224 804c8b1508 or byte ptr [rbx + rcx*4 + 0x15], 8
00139229 e8d26decff call 0
0013922E 410fb685bcfeffff movzx eax, byte ptr [r13 - 0x144]
00139236 410fb68d08fcffff movzx ecx, byte ptr [r13 - 0x3f8]
0013923E 01c1 add ecx, eax
00139240 804c8b2908 or byte ptr [rbx + rcx*4 + 0x29], 8
00139245 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
0013924A 4c8b05570d2b0a mov r8, qword ptr [rip + 0xa2b0d57]
00139251 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
00139256 e95cddffff jmp 0x136fb7
0013925B 48897c2410 mov qword ptr [rsp + 0x10], rdi
00139260 4c894c2430 mov qword ptr [rsp + 0x30], r9
00139265 e8966decff call 0
0013926A 644c8b2c2500000000 mov r13, qword ptr fs:[0]
00139273 488d0d86d7ef0b lea rcx, [rip + 0xbefd786]
0013927A 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
00139282 450fb6a5bcfeffff movzx r12d, byte ptr [r13 - 0x144]
0013928A 01c3 add ebx, eax
0013928C 804c990108 or byte ptr [rcx + rbx*4 + 1], 8
00139291 4889cb mov rbx, rcx
00139294 e8676decff call 0
00139299 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
001392A1 4401e0 add eax, r12d
001392A4 450fb6a5bcfeffff movzx r12d, byte ptr [r13 - 0x144]
001392AC 804c831508 or byte ptr [rbx + rax*4 + 0x15], 8
001392B1 e84a6decff call 0
001392B6 410fb69d08fcffff movzx ebx, byte ptr [r13 - 0x3f8]
001392BE 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
001392C3 4c8b05de0c2b0a mov r8, qword ptr [rip + 0xa2b0cde]
001392CA 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
001392CF 4c01e3 add rbx, r12
001392D2 e9c9e8ffff jmp 0x137ba0
001392D7 48897c2410 mov qword ptr [rsp + 0x10], rdi
001392DC 4c89c3 mov rbx, r8
001392DF 4c894c2430 mov qword ptr [rsp + 0x30], r9
001392E4 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
001392EA c5f9294c2440 vmovapd xmmword ptr [rsp + 0x40], xmm1
001392F0 c5fc295c2460 vmovaps ymmword ptr [rsp + 0x60], ymm3
001392F6 e8056decff call 0
001392FB 64488b042500000000 mov rax, qword ptr fs:[0]
00139304 c5fc285c2460 vmovaps ymm3, ymmword ptr [rsp + 0x60]
0013930A c5f9284c2440 vmovapd xmm1, xmmword ptr [rsp + 0x40]
00139310 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
00139316 488b35b3092b0a mov rsi, qword ptr [rip + 0xa2b09b3]
0013931D 488b15440a2b0a mov rdx, qword ptr [rip + 0xa2b0a44]
00139324 488b0d95092b0a mov rcx, qword ptr [rip + 0xa2b0995]
0013932B 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
00139330 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
00139335 4989d8 mov r8, rbx
00139338 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
00139340 0f8454eaffff je 0x137d9a
00139346 e8b56cecff call 0
0013934B 64488b042500000000 mov rax, qword ptr fs:[0]
00139354 c5fc285c2460 vmovaps ymm3, ymmword ptr [rsp + 0x60]
0013935A c5f9284c2440 vmovapd xmm1, xmmword ptr [rsp + 0x40]
00139360 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
00139366 488b3563092b0a mov rsi, qword ptr [rip + 0xa2b0963]
0013936D 488b15f4092b0a mov rdx, qword ptr [rip + 0xa2b09f4]
00139374 488b0d45092b0a mov rcx, qword ptr [rip + 0xa2b0945]
0013937B 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
00139380 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
00139385 4989d8 mov r8, rbx
00139388 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0013938F e902eaffff jmp 0x137d96
00139394 48897c2410 mov qword ptr [rsp + 0x10], rdi
00139399 4c89c3 mov rbx, r8
0013939C 4c894c2430 mov qword ptr [rsp + 0x30], r9
001393A1 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
001393A7 c5f9294c2440 vmovapd xmmword ptr [rsp + 0x40], xmm1
001393AD c5fc295c2460 vmovaps ymmword ptr [rsp + 0x60], ymm3
001393B3 e8486cecff call 0
001393B8 64488b042500000000 mov rax, qword ptr fs:[0]
001393C1 c5fc285c2460 vmovaps ymm3, ymmword ptr [rsp + 0x60]
001393C7 c5f9284c2440 vmovapd xmm1, xmmword ptr [rsp + 0x40]
001393CD c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
001393D3 488b35f6082b0a mov rsi, qword ptr [rip + 0xa2b08f6]
001393DA 488b1587092b0a mov rdx, qword ptr [rip + 0xa2b0987]
001393E1 488b0dd8082b0a mov rcx, qword ptr [rip + 0xa2b08d8]
001393E8 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
001393ED 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
001393F2 4989d8 mov r8, rbx
001393F5 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
001393FD 0f84b9e9ffff je 0x137dbc
00139403 e8f86becff call 0
00139408 64488b042500000000 mov rax, qword ptr fs:[0]
00139411 c5fc285c2460 vmovaps ymm3, ymmword ptr [rsp + 0x60]
00139417 c5f9284c2440 vmovapd xmm1, xmmword ptr [rsp + 0x40]
0013941D c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
00139423 488b35a6082b0a mov rsi, qword ptr [rip + 0xa2b08a6]
0013942A 488b1537092b0a mov rdx, qword ptr [rip + 0xa2b0937]
00139431 488b0d88082b0a mov rcx, qword ptr [rip + 0xa2b0888]
00139438 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
0013943D 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
00139442 4989d8 mov r8, rbx
00139445 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0013944C 4c097820 or qword ptr [rax + 0x20], r15
00139450 e967e9ffff jmp 0x137dbc
00139455 48897c2410 mov qword ptr [rsp + 0x10], rdi
0013945A 4c89c3 mov rbx, r8
0013945D 4c894c2430 mov qword ptr [rsp + 0x30], r9
00139462 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
00139468 c5f9294c2440 vmovapd xmmword ptr [rsp + 0x40], xmm1
0013946E c5fc295c2460 vmovaps ymmword ptr [rsp + 0x60], ymm3
00139474 e8876becff call 0
00139479 c5fc285c2460 vmovaps ymm3, ymmword ptr [rsp + 0x60]
0013947F c5f9284c2440 vmovapd xmm1, xmmword ptr [rsp + 0x40]
00139485 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
0013948B 488b353e082b0a mov rsi, qword ptr [rip + 0xa2b083e]
00139492 488b15cf082b0a mov rdx, qword ptr [rip + 0xa2b08cf]
00139499 488b0d20082b0a mov rcx, qword ptr [rip + 0xa2b0820]
001394A0 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
001394A5 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
001394AA 4989d8 mov r8, rbx
001394AD e913e9ffff jmp 0x137dc5
001394B2 48833d1e082b0a00 cmp qword ptr [rip + 0xa2b081e], 0
001394BA c5fc295c2460 vmovaps ymmword ptr [rsp + 0x60], ymm3
001394C0 c5f9294c2440 vmovapd xmmword ptr [rsp + 0x40], xmm1
001394C6 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
001394CC 4c894c2430 mov qword ptr [rsp + 0x30], r9
001394D1 48897c2410 mov qword ptr [rsp + 0x10], rdi
001394D6 0f84eb000000 je 0x1395c7
001394DC e81f6becff call 0
001394E1 64488b042500000000 mov rax, qword ptr fs:[0]
001394EA 48833dde072b0a00 cmp qword ptr [rip + 0xa2b07de], 0
001394F2 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
001394F9 0f845f010000 je 0x13965e
001394FF e8fc6aecff call 0
00139504 64488b042500000000 mov rax, qword ptr fs:[0]
0013950D 488d0decd4ef0b lea rcx, [rip + 0xbefd4ec]
00139514 4889842480000000 mov qword ptr [rsp + 0x80], rax
0013951C 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
00139523 01c3 add ebx, eax
00139525 804c990108 or byte ptr [rcx + rbx*4 + 1], 8
0013952A e8d16aecff call 0
0013952F 488b9c2480000000 mov rbx, qword ptr [rsp + 0x80]
00139537 0fb683bcfeffff movzx eax, byte ptr [rbx - 0x144]
0013953E 89442450 mov dword ptr [rsp + 0x50], eax
00139542 e8b96aecff call 0
00139547 0fb68308fcffff movzx eax, byte ptr [rbx - 0x3f8]
0013954E 03442450 add eax, dword ptr [rsp + 0x50]
00139552 488d0da7d4ef0b lea rcx, [rip + 0xbefd4a7]
00139559 804c811508 or byte ptr [rcx + rax*4 + 0x15], 8
0013955E e89d6aecff call 0
00139563 0fb683bcfeffff movzx eax, byte ptr [rbx - 0x144]
0013956A 89442450 mov dword ptr [rsp + 0x50], eax
0013956E e88d6aecff call 0
00139573 0fb68308fcffff movzx eax, byte ptr [rbx - 0x3f8]
0013957A 03442450 add eax, dword ptr [rsp + 0x50]
0013957E 488d0d7bd4ef0b lea rcx, [rip + 0xbefd47b]
00139585 804c812908 or byte ptr [rcx + rax*4 + 0x29], 8
0013958A c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
00139590 c5f9284c2440 vmovapd xmm1, xmmword ptr [rsp + 0x40]
00139596 c5fc285c2460 vmovaps ymm3, ymmword ptr [rsp + 0x60]
0013959C 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
001395A1 4c8b05000a2b0a mov r8, qword ptr [rip + 0xa2b0a00]
001395A8 4c8b4c2430 mov r9, qword ptr [rsp + 0x30]
001395AD 488b0d0c072b0a mov rcx, qword ptr [rip + 0xa2b070c]
001395B4 488b15ad072b0a mov rdx, qword ptr [rip + 0xa2b07ad]
001395BB 488b350e072b0a mov rsi, qword ptr [rip + 0xa2b070e]
001395C2 e946e8ffff jmp 0x137e0d
001395C7 48833d01072b0a00 cmp qword ptr [rip + 0xa2b0701], 0
001395CF 0f84fe000000 je 0x1396d3
001395D5 64488b1c2500000000 mov rbx, qword ptr fs:[0]
001395DE 0fb683bcfeffff movzx eax, byte ptr [rbx - 0x144]
001395E5 89842480000000 mov dword ptr [rsp + 0x80], eax
001395EC e80f6aecff call 0
001395F1 0fb68308fcffff movzx eax, byte ptr [rbx - 0x3f8]
001395F8 03842480000000 add eax, dword ptr [rsp + 0x80]
001395FF 488d0dfad3ef0b lea rcx, [rip + 0xbefd3fa]
00139606 804c810108 or byte ptr [rcx + rax*4 + 1], 8
0013960B 0fb683bcfeffff movzx eax, byte ptr [rbx - 0x144]
00139612 89842480000000 mov dword ptr [rsp + 0x80], eax
00139619 e8e269ecff call 0
0013961E 0fb68308fcffff movzx eax, byte ptr [rbx - 0x3f8]
00139625 03842480000000 add eax, dword ptr [rsp + 0x80]
0013962C 488d0dcdd3ef0b lea rcx, [rip + 0xbefd3cd]
00139633 804c811508 or byte ptr [rcx + rax*4 + 0x15], 8
00139638 0fb683bcfeffff movzx eax, byte ptr [rbx - 0x144]
0013963F 89842480000000 mov dword ptr [rsp + 0x80], eax
00139646 e8b569ecff call 0
0013964B 0fb68308fcffff movzx eax, byte ptr [rbx - 0x3f8]
00139652 03842480000000 add eax, dword ptr [rsp + 0x80]
00139659 e920ffffff jmp 0x13957e
0013965E 64488b042500000000 mov rax, qword ptr fs:[0]
00139667 488d0d92d3ef0b lea rcx, [rip + 0xbefd392]
0013966E 4889842480000000 mov qword ptr [rsp + 0x80], rax
00139676 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0013967D 01c3 add ebx, eax
0013967F 804c990108 or byte ptr [rcx + rbx*4 + 1], 8
00139684 e87769ecff call 0
00139689 488b9c2480000000 mov rbx, qword ptr [rsp + 0x80]
00139691 488d1568d3ef0b lea rdx, [rip + 0xbefd368]
00139698 0fb683bcfeffff movzx eax, byte ptr [rbx - 0x144]
0013969F 0fb68b08fcffff movzx ecx, byte ptr [rbx - 0x3f8]
001396A6 01c1 add ecx, eax
001396A8 804c8a1508 or byte ptr [rdx + rcx*4 + 0x15], 8
001396AD e84e69ecff call 0
001396B2 0fb683bcfeffff movzx eax, byte ptr [rbx - 0x144]
001396B9 0fb68b08fcffff movzx ecx, byte ptr [rbx - 0x3f8]
001396C0 488d1539d3ef0b lea rdx, [rip + 0xbefd339]
001396C7 01c1 add ecx, eax
001396C9 804c8a2908 or byte ptr [rdx + rcx*4 + 0x29], 8
001396CE e9b7feffff jmp 0x13958a
001396D3 64488b0c2500000000 mov rcx, qword ptr fs:[0]
001396DC 0fb689bcfeffff movzx ecx, byte ptr [rcx - 0x144]
001396E3 01c8 add eax, ecx
001396E5 488d0d14d3ef0b lea rcx, [rip + 0xbefd314]
001396EC 804c810108 or byte ptr [rcx + rax*4 + 1], 8
001396F1 804c811508 or byte ptr [rcx + rax*4 + 0x15], 8
001396F6 e98afeffff jmp 0x139585
001396FB e80069ecff call 0
00139700 644c8b2c2500000000 mov r13, qword ptr fs:[0]
00139709 488d1df0d2ef0b lea rbx, [rip + 0xbefd2f0]
00139710 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
00139718 4101c4 add r12d, eax
0013971B 42804ca30108 or byte ptr [rbx + r12*4 + 1], 8
00139721 e8da68ecff call 0
00139726 450fb6a5bcfeffff movzx r12d, byte ptr [r13 - 0x144]
0013972E e8cd68ecff call 0
00139733 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
0013973B 4401e0 add eax, r12d
0013973E 804c831508 or byte ptr [rbx + rax*4 + 0x15], 8
00139743 e8b868ecff call 0
00139748 458aa5bcfeffff mov r12b, byte ptr [r13 - 0x144]
0013974F e8ac68ecff call 0
00139754 e92ef1ffff jmp 0x138887
00139759 e8a268ecff call 0
0013975E 644c8b2c2500000000 mov r13, qword ptr fs:[0]
00139767 488d1d92d2ef0b lea rbx, [rip + 0xbefd292]
0013976E 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
00139776 4101c4 add r12d, eax
00139779 42804ca30108 or byte ptr [rbx + r12*4 + 1], 8
0013977F e87c68ecff call 0
00139784 450fb6a5bcfeffff movzx r12d, byte ptr [r13 - 0x144]
0013978C e86f68ecff call 0
00139791 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
00139799 4401e0 add eax, r12d
0013979C 804c831508 or byte ptr [rbx + rax*4 + 0x15], 8
001397A1 e85a68ecff call 0
001397A6 450fb6a5bcfeffff movzx r12d, byte ptr [r13 - 0x144]
001397AE e84d68ecff call 0
001397B3 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
001397BB 4401e0 add eax, r12d
001397BE 804c832908 or byte ptr [rbx + rax*4 + 0x29], 8
001397C3 e9e3f2ffff jmp 0x138aab
001397C8 e83368ecff call 0
001397CD 644c8b2c2500000000 mov r13, qword ptr fs:[0]
001397D6 488d1d23d2ef0b lea rbx, [rip + 0xbefd223]
001397DD 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
001397E5 4101c4 add r12d, eax
001397E8 42804ca30108 or byte ptr [rbx + r12*4 + 1], 8
001397EE e80d68ecff call 0
001397F3 450fb6a5bcfeffff movzx r12d, byte ptr [r13 - 0x144]
001397FB e80068ecff call 0
00139800 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
00139808 4401e0 add eax, r12d
0013980B 804c831508 or byte ptr [rbx + rax*4 + 0x15], 8
00139810 e8eb67ecff call 0
00139815 458aa5bcfeffff mov r12b, byte ptr [r13 - 0x144]
0013981C e8df67ecff call 0
00139821 e990f3ffff jmp 0x138bb6
00139826 e8d567ecff call 0
0013982B 644c8b242500000000 mov r12, qword ptr fs:[0]
00139834 4c8d2dc5d1ef0b lea r13, [rip + 0xbefd1c5]
0013983B 410fb6842408fcffff movzx eax, byte ptr [r12 - 0x3f8]
00139844 4101c7 add r15d, eax
00139847 43804cbd0108 or byte ptr [r13 + r15*4 + 1], 8
0013984D e8ae67ecff call 0
00139852 450fb6bc24bcfeffff movzx r15d, byte ptr [r12 - 0x144]
0013985B e8a067ecff call 0
00139860 410fb6842408fcffff movzx eax, byte ptr [r12 - 0x3f8]
00139869 4401f8 add eax, r15d
0013986C 41804c851508 or byte ptr [r13 + rax*4 + 0x15], 8
00139872 e88967ecff call 0
00139877 450fb6bc24bcfeffff movzx r15d, byte ptr [r12 - 0x144]
00139880 e87b67ecff call 0
00139885 410fb6842408fcffff movzx eax, byte ptr [r12 - 0x3f8]
0013988E 4401f8 add eax, r15d
00139891 41804c852908 or byte ptr [r13 + rax*4 + 0x29], 8
00139897 e9e0f5ffff jmp 0x138e7c
0013989C e85f67ecff call 0
001398A1 644c8b2c2500000000 mov r13, qword ptr fs:[0]
001398AA 488d1d4fd1ef0b lea rbx, [rip + 0xbefd14f]
001398B1 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
001398B9 4101c4 add r12d, eax
001398BC 42804ca30108 or byte ptr [rbx + r12*4 + 1], 8
001398C2 e83967ecff call 0
001398C7 450fb6a5bcfeffff movzx r12d, byte ptr [r13 - 0x144]
001398CF e82c67ecff call 0
001398D4 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
001398DC 4401e0 add eax, r12d
001398DF 804c831508 or byte ptr [rbx + rax*4 + 0x15], 8
001398E4 e81767ecff call 0
001398E9 450fb6a5bcfeffff movzx r12d, byte ptr [r13 - 0x144]
001398F1 e80a67ecff call 0
001398F6 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
001398FE 4401e0 add eax, r12d
00139901 804c832908 or byte ptr [rbx + rax*4 + 0x29], 8
00139906 e93af9ffff jmp 0x139245
