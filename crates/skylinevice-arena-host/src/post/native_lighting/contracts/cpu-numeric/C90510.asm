00C90510 55                             push rbp
00C90511 4889e5                         mov rbp, rsp
00C90514 4157                           push r15
00C90516 4156                           push r14
00C90518 4155                           push r13
00C9051A 4154                           push r12
00C9051C 53                             push rbx
00C9051D 4881ec98010000                 sub rsp, 0x198
00C90524 c5f057c9                       vxorps xmm1, xmm1, xmm1
00C90528 c5fc118fe0010000               vmovups ymmword ptr [rdi + 0x1e0], ymm1
00C90530 c5fc118fc0010000               vmovups ymmword ptr [rdi + 0x1c0], ymm1
00C90538 c5fc118fa0010000               vmovups ymmword ptr [rdi + 0x1a0], ymm1
00C90540 c5fc118f80010000               vmovups ymmword ptr [rdi + 0x180], ymm1
00C90548 c5fc118f60010000               vmovups ymmword ptr [rdi + 0x160], ymm1
00C90550 c5fc118f40010000               vmovups ymmword ptr [rdi + 0x140], ymm1
00C90558 c5fc118f20010000               vmovups ymmword ptr [rdi + 0x120], ymm1
00C90560 c5fc118f00010000               vmovups ymmword ptr [rdi + 0x100], ymm1
00C90568 c5fc118fe0000000               vmovups ymmword ptr [rdi + 0xe0], ymm1
00C90570 c5fc118fc0000000               vmovups ymmword ptr [rdi + 0xc0], ymm1
00C90578 c5fc118fa0000000               vmovups ymmword ptr [rdi + 0xa0], ymm1
00C90580 c5fc118f80000000               vmovups ymmword ptr [rdi + 0x80], ymm1
00C90588 c5fc114f60                     vmovups ymmword ptr [rdi + 0x60], ymm1
00C9058D c5fc114f40                     vmovups ymmword ptr [rdi + 0x40], ymm1
00C90592 c5fc114f20                     vmovups ymmword ptr [rdi + 0x20], ymm1
00C90597 c5fc110f                       vmovups ymmword ptr [rdi], ymm1
00C9059B 4989d3                         mov r11, rdx
00C9059E 4989f6                         mov r14, rsi
00C905A1 48897dc0                       mov qword ptr [rbp - 0x40], rdi
00C905A5 488955c8                       mov qword ptr [rbp - 0x38], rdx
00C905A9 c5f8100e                       vmovups xmm1, xmmword ptr [rsi]
00C905AD c578104e20                     vmovups xmm9, xmmword ptr [rsi + 0x20]
00C905B2 c578105630                     vmovups xmm10, xmmword ptr [rsi + 0x30]
00C905B7 807a3001                       cmp byte ptr [rdx + 0x30], 1
00C905BB c5f05cc8                       vsubps xmm1, xmm1, xmm0
00C905BF c5782995d0feffff               vmovaps xmmword ptr [rbp - 0x130], xmm10
00C905C7 c578298de0feffff               vmovaps xmmword ptr [rbp - 0x120], xmm9
00C905CF c5f8294d90                     vmovaps xmmword ptr [rbp - 0x70], xmm1
00C905D4 0f84e6210000                   je 0xc927c0
00C905DA 418b5e7c                       mov ebx, dword ptr [r14 + 0x7c]
00C905DE c5f8298500ffffff               vmovaps xmmword ptr [rbp - 0x100], xmm0
00C905E6 f7c300020000                   test ebx, 0x200
00C905EC 750d                           jne 0xc905fb
00C905EE c5fa1025e69cfe08               vmovss xmm4, dword ptr [rip + 0x8fe9ce6]
00C905F6 e9b2000000                     jmp 0xc906ad
00C905FB c4c17a106678                   vmovss xmm4, dword ptr [r14 + 0x78]
00C90601 48833d8f96750900               cmp qword ptr [rip + 0x975968f], 0
00C90609 7431                           je 0xc9063c
00C9060B c5f829a510ffffff               vmovaps xmmword ptr [rbp - 0xf0], xmm4
00C90613 e8e8f936ff                     call 0
00C90618 c5f828a510ffffff               vmovaps xmm4, xmmword ptr [rbp - 0xf0]
00C90620 c5f8288500ffffff               vmovaps xmm0, xmmword ptr [rbp - 0x100]
00C90628 c578288de0feffff               vmovaps xmm9, xmmword ptr [rbp - 0x120]
00C90630 c5782895d0feffff               vmovaps xmm10, xmmword ptr [rbp - 0x130]
00C90638 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C9063C 64488b042500000000             mov rax, qword ptr fs:[0]
00C90645 c4e279180dd2b7fe08             vbroadcastss xmm1, dword ptr [rip + 0x8feb7d2]
00C9064E 488d0deba5b00c                 lea rcx, [rip + 0xcb0a5eb]
00C90655 f68010ffffff06                 test byte ptr [rax - 0xf0], 6
00C9065C 488d051d8fb00c                 lea rax, [rip + 0xcb08f1d]
00C90663 c5d857d9                       vxorps xmm3, xmm4, xmm1
00C90667 480f44c8                       cmove rcx, rax
00C9066B 31c0                           xor eax, eax
00C9066D c5f82edc                       vucomiss xmm3, xmm4
00C90671 0f97c0                         seta al
00C90674 c5fa108cc1d0030000             vmovss xmm1, dword ptr [rcx + rax*8 + 0x3d0]
00C9067D c5fa1094c1d4030000             vmovss xmm2, dword ptr [rcx + rax*8 + 0x3d4]
00C90686 f6c301                         test bl, 1
00C90689 7504                           jne 0xc9068f
00C9068B c5f25fca                       vmaxss xmm1, xmm1, xmm2
00C9068F f6c302                         test bl, 2
00C90692 7404                           je 0xc90698
00C90694 c5f828ca                       vmovaps xmm1, xmm2
00C90698 c5e25fd4                       vmaxss xmm2, xmm3, xmm4
00C9069C c5f2582508aafe08               vaddss xmm4, xmm1, dword ptr [rip + 0x8feaa08]
00C906A4 c4e269a9252f9cfe08             vfmadd213ss xmm4, xmm2, dword ptr [rip + 0x8fe9c2f]
00C906AD 48833de395750900               cmp qword ptr [rip + 0x97595e3], 0
00C906B5 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C906B9 7431                           je 0xc906ec
00C906BB c5fa11a510ffffff               vmovss dword ptr [rbp - 0xf0], xmm4
00C906C3 e838f936ff                     call 0
00C906C8 c5fa10a510ffffff               vmovss xmm4, dword ptr [rbp - 0xf0]
00C906D0 c5f8288500ffffff               vmovaps xmm0, xmmword ptr [rbp - 0x100]
00C906D8 c578288de0feffff               vmovaps xmm9, xmmword ptr [rbp - 0x120]
00C906E0 c5782895d0feffff               vmovaps xmm10, xmmword ptr [rbp - 0x130]
00C906E8 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C906EC 64488b042500000000             mov rax, qword ptr fs:[0]
00C906F5 488d0d5092b00c                 lea rcx, [rip + 0xcb09250]
00C906FC 488d1509a9b00c                 lea rdx, [rip + 0xcb0a909]
00C90703 488d35fea8b00c                 lea rsi, [rip + 0xcb0a8fe]
00C9070A 8b8010ffffff                   mov eax, dword ptr [rax - 0xf0]
00C90710 a806                           test al, 6
00C90712 480f44d1                       cmove rdx, rcx
00C90716 488d0d2b92b00c                 lea rcx, [rip + 0xcb0922b]
00C9071D 480f44f1                       cmove rsi, rcx
00C90721 418b4e7c                       mov ecx, dword ptr [r14 + 0x7c]
00C90725 f7c118040802                   test ecx, 0x2080418
00C9072B 7464                           je 0xc90791
00C9072D c5fa101da79bfe08               vmovss xmm3, dword ptr [rip + 0x8fe9ba7]
00C90735 488b158459fa0b                 mov rdx, qword ptr [rip + 0xbfa5984]
00C9073C 80ba8d01000001                 cmp byte ptr [rdx + 0x18d], 1
00C90743 0f85b9000000                   jne 0xc90802
00C90749 a806                           test al, 6
00C9074B 488d056e92b00c                 lea rax, [rip + 0xcb0926e]
00C90752 488d1527a9b00c                 lea rdx, [rip + 0xcb0a927]
00C90759 480f44d0                       cmove rdx, rax
00C9075D 488d0520a9b00c                 lea rax, [rip + 0xcb0a920]
00C90764 c5fa100a                       vmovss xmm1, dword ptr [rdx]
00C90768 488d155592b00c                 lea rdx, [rip + 0xcb09255]
00C9076F 480f44c2                       cmove rax, rdx
00C90773 f6c108                         test cl, 8
00C90776 7558                           jne 0xc907d0
00C90778 0fbae10a                       bt ecx, 0xa
00C9077C 0f826d280000                   jb 0xc92fef
00C90782 f6c110                         test cl, 0x10
00C90785 7573                           jne 0xc907fa
00C90787 c5fa10154d9bfe08               vmovss xmm2, dword ptr [rip + 0x8fe9b4d]
00C9078F eb6d                           jmp 0xc907fe
00C90791 c5fa100a                       vmovss xmm1, dword ptr [rdx]
00C90795 c5fa101d3f9bfe08               vmovss xmm3, dword ptr [rip + 0x8fe9b3f]
00C9079D c5fa1016                       vmovss xmm2, dword ptr [rsi]
00C907A1 c5f82ecb                       vucomiss xmm1, xmm3
00C907A5 750e                           jne 0xc907b5
00C907A7 7a0c                           jp 0xc907b5
00C907A9 c5f82e152b9bfe08               vucomiss xmm2, dword ptr [rip + 0x8fe9b2b]
00C907B1 7502                           jne 0xc907b5
00C907B3 7b80                           jnp 0xc90735
00C907B5 f6c101                         test cl, 1
00C907B8 7504                           jne 0xc907be
00C907BA c5f25fca                       vmaxss xmm1, xmm1, xmm2
00C907BE f6c102                         test cl, 2
00C907C1 7404                           je 0xc907c7
00C907C3 c5f828ca                       vmovaps xmm1, xmm2
00C907C7 c5f828d9                       vmovaps xmm3, xmm1
00C907CB e965ffffff                     jmp 0xc90735
00C907D0 c5fa1015049bfe08               vmovss xmm2, dword ptr [rip + 0x8fe9b04]
00C907D8 41f686cb0300000c               test byte ptr [r14 + 0x3cb], 0xc
00C907E0 751c                           jne 0xc907fe
00C907E2 41f6868200000080               test byte ptr [r14 + 0x82], 0x80
00C907EA 7512                           jne 0xc907fe
00C907EC 41f686cb03000040               test byte ptr [r14 + 0x3cb], 0x40
00C907F4 0f85bd1f0000                   jne 0xc927b7
00C907FA c5f828d1                       vmovaps xmm2, xmm1
00C907FE c5e25dda                       vminss xmm3, xmm3, xmm2
00C90802 c4417a105e40                   vmovss xmm11, dword ptr [r14 + 0x40]
00C90808 c5da5dcb                       vminss xmm1, xmm4, xmm3
00C9080C c5a259c9                       vmulss xmm1, xmm11, xmm1
00C90810 c5f25f1578bafe08               vmaxss xmm2, xmm1, dword ptr [rip + 0x8feba78]
00C90818 c57a102dbc9afe08               vmovss xmm13, dword ptr [rip + 0x8fe9abc]
00C90820 c5ea59ca                       vmulss xmm1, xmm2, xmm2
00C90824 c4e3791dd303                   vcvtps2ph xmm3, xmm2, 3
00C9082A c5f8299510ffffff               vmovaps xmmword ptr [rbp - 0xf0], xmm2
00C90832 c5f96f5590                     vmovdqa xmm2, xmmword ptr [rbp - 0x70]
00C90837 c5925ec9                       vdivss xmm1, xmm13, xmm1
00C9083B c5f97eda                       vmovd edx, xmm3
00C9083F c1e210                         shl edx, 0x10
00C90842 c5f9d613                       vmovq qword ptr [rbx], xmm2
00C90846 c4e37916530802                 vpextrd dword ptr [rbx + 8], xmm2, 2
00C9084D c4e3791dc903                   vcvtps2ph xmm1, xmm1, 3
00C90853 c5f9c5c100                     vpextrw eax, xmm1, 0
00C90858 09c2                           or edx, eax
00C9085A 89530c                         mov dword ptr [rbx + 0xc], edx
00C9085D 418b8680000000                 mov eax, dword ptr [r14 + 0x80]
00C90864 f7c100000400                   test ecx, 0x40000
00C9086A 0f84c5150000                   je 0xc91e35
00C90870 c4c17a7e8ed0000000             vmovq xmm1, qword ptr [r14 + 0xd0]
00C90879 c4c17a7e96d8000000             vmovq xmm2, qword ptr [r14 + 0xd8]
00C90882 c4c17a7e9ee0000000             vmovq xmm3, qword ptr [r14 + 0xe0]
00C9088B c4c17b10a6e8000000             vmovsd xmm4, qword ptr [r14 + 0xe8]
00C90894 c5fa16e9                       vmovshdup xmm5, xmm1
00C90898 a810                           test al, 0x10
00C9089A 0f8561220000                   jne 0xc92b01
00C908A0 c5f96ff1                       vmovdqa xmm6, xmm1
00C908A4 c5f96ffa                       vmovdqa xmm7, xmm2
00C908A8 c5f16cca                       vpunpcklqdq xmm1, xmm1, xmm2
00C908AC 4531ed                         xor r13d, r13d
00C908AF c4e34538e401                   vinserti128 ymm4, ymm7, xmm4, 1
00C908B5 c4e34d38db01                   vinserti128 ymm3, ymm6, xmm3, 1
00C908BB c4e37121cd10                   vinsertps xmm1, xmm1, xmm5, 0x10
00C908C1 c5e56cdc                       vpunpcklqdq ymm3, ymm3, ymm4
00C908C5 c4e37121ca20                   vinsertps xmm1, xmm1, xmm2, 0x20
00C908CB c5e857d2                       vxorps xmm2, xmm2, xmm2
00C908CF c5fe7f9b90000000               vmovdqu ymmword ptr [rbx + 0x90], ymm3
00C908D7 c5f0c2ca04                     vcmpneqps xmm1, xmm1, xmm2
00C908DC c4e2790ec9                     vtestps xmm1, xmm1
00C908E1 0f85cc130000                   jne 0xc91cb3
00C908E7 418b9684000000                 mov edx, dword ptr [r14 + 0x84]
00C908EE 83fa02                         cmp edx, 2
00C908F1 0f8553150000                   jne 0xc91e4a
00C908F7 c4c17a107654                   vmovss xmm6, dword ptr [r14 + 0x54]
00C908FD c4c17a105e50                   vmovss xmm3, dword ptr [r14 + 0x50]
00C90903 c5fa1015d199fe08               vmovss xmm2, dword ptr [rip + 0x8fe99d1]
00C9090B c4c17a10a68c030000             vmovss xmm4, dword ptr [r14 + 0x38c]
00C90914 c5d057ed                       vxorps xmm5, xmm5, xmm5
00C90918 c5e25cde                       vsubss xmm3, xmm3, xmm6
00C9091C c5e25f1dacd2fe08               vmaxss xmm3, xmm3, dword ptr [rip + 0x8fed2ac]
00C90924 c5f828ce                       vmovaps xmm1, xmm6
00C90928 c5f82ee5                       vucomiss xmm4, xmm5
00C9092C c4e249adca                     vfnmadd213ss xmm1, xmm6, xmm2
00C90931 c56a5ec3                       vdivss xmm8, xmm2, xmm3
00C90935 c4e279181de2b4fe08             vbroadcastss xmm3, dword ptr [rip + 0x8feb4e2]
00C9093E c5c857db                       vxorps xmm3, xmm6, xmm3
00C90942 7611                           jbe 0xc90955
00C90944 c4c16a5e969c030000             vdivss xmm2, xmm2, dword ptr [r14 + 0x39c]
00C9094D c5ea5d2daba5fe08               vminss xmm5, xmm2, dword ptr [rip + 0x8fea5ab]
00C90955 c5f251e1                       vsqrtss xmm4, xmm1, xmm1
00C90959 c4c17b108e94030000             vmovsd xmm1, qword ptr [r14 + 0x394]
00C90962 c4e27918157199fe08             vbroadcastss xmm2, dword ptr [rip + 0x8fe9971]
00C9096B c5ba59fb                       vmulss xmm7, xmm8, xmm3
00C9096F c5e85ec9                       vdivps xmm1, xmm2, xmm1
00C90973 c4e279181584a5fe08             vbroadcastss xmm2, dword ptr [rip + 0x8fea584]
00C9097C c5f05dca                       vminps xmm1, xmm1, xmm2
00C90980 c5f8298da0feffff               vmovaps xmmword ptr [rbp - 0x160], xmm1
00C90988 be15010000                     mov esi, 0x115
00C9098D bf0a010000                     mov edi, 0x10a
00C90992 4189c1                         mov r9d, eax
00C90995 4189c0                         mov r8d, eax
00C90998 4189cc                         mov r12d, ecx
00C9099B c4c17b104e6c                   vmovsd xmm1, qword ptr [r14 + 0x6c]
00C909A1 c4e248f7f0                     bextr esi, eax, esi
00C909A6 c4e240f7f8                     bextr edi, eax, edi
00C909AB 4183e140                       and r9d, 0x40
00C909AF 41c1e811                       shr r8d, 0x11
00C909B3 41c1ec0e                       shr r12d, 0xe
00C909B7 8d347e                         lea esi, [rsi + rdi*2]
00C909BA 41c1e104                       shl r9d, 4
00C909BE 4181e0c0000000                 and r8d, 0xc0
00C909C5 4181e400020000                 and r12d, 0x200
00C909CC 4109f1                         or r9d, esi
00C909CF 89ce                           mov esi, ecx
00C909D1 c1e604                         shl esi, 4
00C909D4 4509c8                         or r8d, r9d
00C909D7 83e630                         and esi, 0x30
00C909DA 4109f0                         or r8d, esi
00C909DD 89ce                           mov esi, ecx
00C909DF c1ee0a                         shr esi, 0xa
00C909E2 81e600010000                   and esi, 0x100
00C909E8 4409c6                         or esi, r8d
00C909EB 4109f4                         or r12d, esi
00C909EE 4489e6                         mov esi, r12d
00C909F1 81ce00100000                   or esi, 0x1000
00C909F7 a808                           test al, 8
00C909F9 440f45e6                       cmovne r12d, esi
00C909FD 41807b2800                     cmp byte ptr [r11 + 0x28], 0
00C90A02 440f45e6                       cmovne r12d, esi
00C90A06 89c6                           mov esi, eax
00C90A08 83e610                         and esi, 0x10
00C90A0B c1e607                         shl esi, 7
00C90A0E 84c0                           test al, al
00C90A10 7804                           js 0xc90a16
00C90A12 31ff                           xor edi, edi
00C90A14 eb44                           jmp 0xc90a5a
00C90A16 c4c179c4960003000000           vpinsrw xmm2, xmm0, word ptr [r14 + 0x300], 0
00C90A20 4180be0203000002               cmp byte ptr [r14 + 0x302], 2
00C90A28 c5e057db                       vxorps xmm3, xmm3, xmm3
00C90A2C 400f94c7                       sete dil
00C90A30 c4e27913d2                     vcvtph2ps xmm2, xmm2
00C90A35 c5782eea                       vucomiss xmm13, xmm2
00C90A39 c4c179c496f002000000           vpinsrw xmm2, xmm0, word ptr [r14 + 0x2f0], 0
00C90A43 410f97c0                       seta r8b
00C90A47 4120f8                         and r8b, dil
00C90A4A c4e27913d2                     vcvtph2ps xmm2, xmm2
00C90A4F c5f82ed3                       vucomiss xmm2, xmm3
00C90A53 400f97c7                       seta dil
00C90A57 4408c7                         or dil, r8b
00C90A5A 450fb68ec3030000               movzx r9d, byte ptr [r14 + 0x3c3]
00C90A62 41b81b010000                   mov r8d, 0x11b
00C90A68 4109f4                         or r12d, esi
00C90A6B c46238f7c1                     bextr r8d, ecx, r8d
00C90A70 41d0e9                         shr r9b, 1
00C90A73 4520c8                         and r8b, r9b
00C90A76 4108f8                         or r8b, dil
00C90A79 7407                           je 0xc90a82
00C90A7B 4181cc00200000                 or r12d, 0x2000
00C90A82 c5725f35f6d7fe08               vmaxss xmm14, xmm1, dword ptr [rip + 0x8fed7f6]
00C90A8A 410fb6b667030000               movzx esi, byte ptr [r14 + 0x367]
00C90A92 bf13010000                     mov edi, 0x113
00C90A97 c5e857d2                       vxorps xmm2, xmm2, xmm2
00C90A9B c5f8296da0                     vmovaps xmmword ptr [rbp - 0x60], xmm5
00C90AA0 4c8975b8                       mov qword ptr [rbp - 0x48], r14
00C90AA4 c5f829b520ffffff               vmovaps xmmword ptr [rbp - 0xe0], xmm6
00C90AAC c5f829a5c0feffff               vmovaps xmmword ptr [rbp - 0x140], xmm4
00C90AB4 c5f829bd50ffffff               vmovaps xmmword ptr [rbp - 0xb0], xmm7
00C90ABC c4e240f7f9                     bextr edi, ecx, edi
00C90AC1 c1e602                         shl esi, 2
00C90AC4 83e608                         and esi, 8
00C90AC7 448d3cbe                       lea r15d, [rsi + rdi*4]
00C90ACB c4c10a58de                     vaddss xmm3, xmm14, xmm14
00C90AD0 c57a117590                     vmovss dword ptr [rbp - 0x70], xmm14
00C90AD5 c5f82ed3                       vucomiss xmm2, xmm3
00C90AD9 c5fa16d1                       vmovshdup xmm2, xmm1
00C90ADD 0f87f41c0000                   ja 0xc927d7
00C90AE3 c5f82e0da5b7fe08               vucomiss xmm1, dword ptr [rip + 0x8feb7a5]
00C90AEB 0f86e61c0000                   jbe 0xc927d7
00C90AF1 c5f82e1597b7fe08               vucomiss xmm2, dword ptr [rip + 0x8feb797]
00C90AF9 0f86d81c0000                   jbe 0xc927d7
00C90AFF 83fa02                         cmp edx, 2
00C90B02 0f8561130000                   jne 0xc91e69
00C90B08 c5fa100dcc97fe08               vmovss xmm1, dword ptr [rip + 0x8fe97cc]
00C90B10 c56a5f2568d7fe08               vmaxss xmm12, xmm2, dword ptr [rip + 0x8fed768]
00C90B18 c745b000000040                 mov dword ptr [rbp - 0x50], 0x40000000
00C90B1F c745d400000000                 mov dword ptr [rbp - 0x2c], 0
00C90B26 c5f25dd3                       vminss xmm2, xmm1, xmm3
00C90B2A c4c10a59de                     vmulss xmm3, xmm14, xmm14
00C90B2F c5f8299540ffffff               vmovaps xmmword ptr [rbp - 0xc0], xmm2
00C90B37 c5f25ecb                       vdivss xmm1, xmm1, xmm3
00C90B3B c5fa118d60ffffff               vmovss dword ptr [rbp - 0xa0], xmm1
00C90B43 c745b400000000                 mov dword ptr [rbp - 0x4c], 0
00C90B4A c57829b530ffffff               vmovaps xmmword ptr [rbp - 0xd0], xmm14
00C90B52 89cf                           mov edi, ecx
00C90B54 89c6                           mov esi, eax
00C90B56 c5e057db                       vxorps xmm3, xmm3, xmm3
00C90B5A 4509e7                         or r15d, r12d
00C90B5D c4c3610cce01                   vblendps xmm1, xmm3, xmm14, 1
00C90B63 c4c3610cd401                   vblendps xmm2, xmm3, xmm12, 1
00C90B69 f7d7                           not edi
00C90B6B 83e601                         and esi, 1
00C90B6E 81e780000004                   and edi, 0x4000080
00C90B74 09f7                           or edi, esi
00C90B76 750a                           jne 0xc90b82
00C90B78 c5f81025601ce208               vmovups xmm4, xmmword ptr [rip + 0x8e21c60]
00C90B80 eb09                           jmp 0xc90b8b
00C90B82 c4e27918255997fe08             vbroadcastss xmm4, dword ptr [rip + 0x8fe9759]
00C90B8B 410f94c0                       sete r8b
00C90B8F c4c3791dcf03                   vcvtps2ph xmm15, xmm1, 3
00C90B95 c4e3791dd103                   vcvtps2ph xmm1, xmm2, 3
00C90B9B c5f829a590feffff               vmovaps xmmword ptr [rbp - 0x170], xmm4
00C90BA3 410fb6b660030000               movzx esi, byte ptr [r14 + 0x360]
00C90BAB 450fb68e62030000               movzx r9d, byte ptr [r14 + 0x362]
00C90BB3 450fb69663030000               movzx r10d, byte ptr [r14 + 0x363]
00C90BBB 488d3daeb81c09                 lea rdi, [rip + 0x91cb8ae]
00C90BC2 c4e279183d39b0fe08             vbroadcastss xmm7, dword ptr [rip + 0x8feb039]
00C90BCB 450fb6c0                       movzx r8d, r8b
00C90BCF 4f8d0440                       lea r8, [r8 + r8*2]
00C90BD3 c5f8298df0feffff               vmovaps xmmword ptr [rbp - 0x110], xmm1
00C90BDB 470fb6840661030000             movzx r8d, byte ptr [r14 + r8 + 0x361]
00C90BE4 c5fa100cb7                     vmovss xmm1, dword ptr [rdi + rsi*4]
00C90BE9 c57829a570ffffff               vmovaps xmmword ptr [rbp - 0x90], xmm12
00C90BF1 c578297580                     vmovaps xmmword ptr [rbp - 0x80], xmm14
00C90BF6 c5797fbdb0feffff               vmovdqa xmmword ptr [rbp - 0x150], xmm15
00C90BFE c4a371210c8710                 vinsertps xmm1, xmm1, dword ptr [rdi + r8*4], 0x10
00C90C05 c4a371210c8f20                 vinsertps xmm1, xmm1, dword ptr [rdi + r9*4], 0x20
00C90C0C c4a371210c9730                 vinsertps xmm1, xmm1, dword ptr [rdi + r10*4], 0x30
00C90C13 a820                           test al, 0x20
00C90C15 0f85041f0000                   jne 0xc92b1f
00C90C1B c4c1781026                     vmovups xmm4, xmmword ptr [r14]
00C90C20 c5d85cd0                       vsubps xmm2, xmm4, xmm0
00C90C24 c5e859d2                       vmulps xmm2, xmm2, xmm2
00C90C28 c4e3690cd308                   vblendps xmm2, xmm2, xmm3, 8
00C90C2E c5eb7cd2                       vhaddps xmm2, xmm2, xmm2
00C90C32 c5eb7cd2                       vhaddps xmm2, xmm2, xmm2
00C90C36 c5f852da                       vrsqrtps xmm3, xmm2
00C90C3A c5e059eb                       vmulps xmm5, xmm3, xmm3
00C90C3E c5d059f2                       vmulps xmm6, xmm5, xmm2
00C90C42 c4e279182d81d1fe08             vbroadcastss xmm5, dword ptr [rip + 0x8fed181]
00C90C4B c4e241aaf7                     vfmsub213ps xmm6, xmm7, xmm7
00C90C50 c4e26198f3                     vfmadd132ps xmm6, xmm3, xmm3
00C90C55 c5d0c2da02                     vcmpleps xmm3, xmm5, xmm2
00C90C5A c5c859d2                       vmulps xmm2, xmm6, xmm2
00C90C5E c5e054f2                       vandps xmm6, xmm3, xmm2
00C90C62 c4e279181da5c1fe08             vbroadcastss xmm3, dword ptr [rip + 0x8fec1a5]
00C90C6B c5f828d6                       vmovaps xmm2, xmm6
00C90C6F 83fa02                         cmp edx, 2
00C90C72 7550                           jne 0xc90cc4
00C90C74 c5a2591508abfe08               vmulss xmm2, xmm11, dword ptr [rip + 0x8feab08]
00C90C7C c4e27918d2                     vbroadcastss xmm2, xmm2
00C90C81 c4c2599e5620                   vfnmsub132ps xmm2, xmm4, xmmword ptr [r14 + 0x20]
00C90C87 c5f858c2                       vaddps xmm0, xmm0, xmm2
00C90C8B c5e857d2                       vxorps xmm2, xmm2, xmm2
00C90C8F c5f859c0                       vmulps xmm0, xmm0, xmm0
00C90C93 c4e3790cc208                   vblendps xmm0, xmm0, xmm2, 8
00C90C99 c5fb7cc0                       vhaddps xmm0, xmm0, xmm0
00C90C9D c5fb7cc0                       vhaddps xmm0, xmm0, xmm0
00C90CA1 c5f852e0                       vrsqrtps xmm4, xmm0
00C90CA5 c5d0c2d002                     vcmpleps xmm2, xmm5, xmm0
00C90CAA c5d859ec                       vmulps xmm5, xmm4, xmm4
00C90CAE c5d059e8                       vmulps xmm5, xmm5, xmm0
00C90CB2 c4e241aaef                     vfmsub213ps xmm5, xmm7, xmm7
00C90CB7 c4e25998ec                     vfmadd132ps xmm5, xmm4, xmm4
00C90CBC c5d059c0                       vmulps xmm0, xmm5, xmm0
00C90CC0 c5e854d0                       vandps xmm2, xmm2, xmm0
00C90CC4 c5f059cb                       vmulps xmm1, xmm1, xmm3
00C90CC8 c5f8101d70bf1b0b               vmovups xmm3, xmmword ptr [rip + 0xb1bbf70]
00C90CD0 4180be6503000001               cmp byte ptr [r14 + 0x365], 1
00C90CD8 7530                           jne 0xc90d0a
00C90CDA 664183be4803000000             cmp word ptr [r14 + 0x348], 0
00C90CE3 0f890c120000                   jns 0xc91ef5
00C90CE9 f7c118000006                   test ecx, 0x6000018
00C90CEF 0f95c0                         setne al
00C90CF2 4084f6                         test sil, sil
00C90CF5 0f95c1                         setne cl
00C90CF8 08c1                           or cl, al
00C90CFA 750e                           jne 0xc90d0a
00C90CFC c5fa10051c19c809               vmovss xmm0, dword ptr [rip + 0x9c8191c]
00C90D04 c4e3610cd801                   vblendps xmm3, xmm3, xmm0, 1
00C90D0A 48833d868f750900               cmp qword ptr [rip + 0x9758f86], 0
00C90D12 c5f857c0                       vxorps xmm0, xmm0, xmm0
00C90D16 c5e816d6                       vmovlhps xmm2, xmm2, xmm6
00C90D1A c5f8c2e101                     vcmpltps xmm4, xmm0, xmm1
00C90D1F 0f851c1e0000                   jne 0xc92b41
00C90D25 64488b042500000000             mov rax, qword ptr fs:[0]
00C90D2E 488d0dbbe7a60c                 lea rcx, [rip + 0xca6e7bb]
00C90D35 c5e8c6c602                     vshufps xmm0, xmm2, xmm6, 2
00C90D3A c4e3614ac940                   vblendvps xmm1, xmm3, xmm1, xmm4
00C90D40 f68010ffffff06                 test byte ptr [rax - 0xf0], 6
00C90D47 488d05b2e54c0b                 lea rax, [rip + 0xb4ce5b2]
00C90D4E 480f44c8                       cmove rcx, rax
00C90D52 803d972a790a01                 cmp byte ptr [rip + 0xa792a97], 1
00C90D59 c5f8109140070000               vmovups xmm2, xmmword ptr [rcx + 0x740]
00C90D61 0f84751e0000                   je 0xc92bdc
00C90D67 664183be4803000000             cmp word ptr [r14 + 0x348], 0
00C90D70 410fb7864a030000               movzx eax, word ptr [r14 + 0x34a]
00C90D78 0f8954110000                   jns 0xc91ed2
00C90D7E c5e859c9                       vmulps xmm1, xmm2, xmm1
00C90D82 b101                           mov cl, 1
00C90D84 c5f8289d90feffff               vmovaps xmm3, xmmword ptr [rbp - 0x170]
00C90D8C c5f85cc1                       vsubps xmm0, xmm0, xmm1
00C90D90 c4e279180d4395fe08             vbroadcastss xmm1, dword ptr [rip + 0x8fe9543]
00C90D99 c5f853d3                       vrcpps xmm2, xmm3
00C90D9D c4e269aad9                     vfmsub213ps xmm3, xmm2, xmm1
00C90DA2 c4e2699ada                     vfmsub132ps xmm3, xmm2, xmm2
00C90DA7 c5e857d2                       vxorps xmm2, xmm2, xmm2
00C90DAB c5e059c0                       vmulps xmm0, xmm3, xmm0
00C90DAF c5f85fc2                       vmaxps xmm0, xmm0, xmm2
00C90DB3 c5f85dc1                       vminps xmm0, xmm0, xmm1
00C90DB7 84c9                           test cl, cl
00C90DB9 0f84f2100000                   je 0xc91eb1
00C90DBF 41f7467c18000006               test dword ptr [r14 + 0x7c], 0x6000018
00C90DC7 750e                           jne 0xc90dd7
00C90DC9 4180be6103000000               cmp byte ptr [r14 + 0x361], 0
00C90DD1 0f84af200000                   je 0xc92e86
00C90DD7 418b8680000000                 mov eax, dword ptr [r14 + 0x80]
00C90DDE a900004000                     test eax, 0x400000
00C90DE3 0f8502170000                   jne 0xc924eb
00C90DE9 c4c279188e7c030000             vbroadcastss xmm1, dword ptr [r14 + 0x37c]
00C90DF2 c4c279189e70030000             vbroadcastss xmm3, dword ptr [r14 + 0x370]
00C90DFB c5f059d0                       vmulps xmm2, xmm1, xmm0
00C90DFF c5f8c2e301                     vcmpltps xmm4, xmm0, xmm3
00C90E04 c4e3790cca03                   vblendps xmm1, xmm0, xmm2, 3
00C90E0A c4e3614ac040                   vblendvps xmm0, xmm3, xmm0, xmm4
00C90E10 c5fa101dc494fe08               vmovss xmm3, dword ptr [rip + 0x8fe94c4]
00C90E18 c4e3790cc90a                   vblendps xmm1, xmm0, xmm1, 0xa
00C90E1E c5fa16c2                       vmovshdup xmm0, xmm2
00C90E22 c5e25fc0                       vmaxss xmm0, xmm3, xmm0
00C90E26 41807b2a00                     cmp byte ptr [r11 + 0x2a], 0
00C90E2B c463791dc203                   vcvtps2ph xmm2, xmm8, 3
00C90E31 498d8e84030000                 lea rcx, [r14 + 0x384]
00C90E38 498d9638030000                 lea rdx, [r14 + 0x338]
00C90E3F c5e057db                       vxorps xmm3, xmm3, xmm3
00C90E43 c463791dd503                   vcvtps2ph xmm5, xmm10, 3
00C90E49 c44279308608030000             vpmovzxbw xmm8, qword ptr [r14 + 0x308]
00C90E52 480f45d1                       cmovne rdx, rcx
00C90E56 c5f97ed1                       vmovd ecx, xmm2
00C90E5A c4c3610cd101                   vblendps xmm2, xmm3, xmm9, 1
00C90E60 41c1e710                       shl r15d, 0x10
00C90E64 c4e3791dd603                   vcvtps2ph xmm6, xmm2, 3
00C90E6A c4c17a16d1                     vmovshdup xmm2, xmm9
00C90E6F 4181e70000ff3f                 and r15d, 0x3fff0000
00C90E76 c4e3791dd403                   vcvtps2ph xmm4, xmm2, 3
00C90E7C c4c131c6d101                   vshufpd xmm2, xmm9, xmm9, 1
00C90E82 c463610c8d50ffffff01           vblendps xmm9, xmm3, xmmword ptr [rbp - 0xb0], 1
00C90E8C c4e3791dd203                   vcvtps2ph xmm2, xmm2, 3
00C90E92 f20f78f21010                   insertq xmm6, xmm2, 0x10, 0x10
00C90E98 c5e9efd2                       vpxor xmm2, xmm2, xmm2
00C90E9C c5ea5f3a                       vmaxss xmm7, xmm2, dword ptr [rdx]
00C90EA0 baff010000                     mov edx, 0x1ff
00C90EA5 41235308                       and edx, dword ptr [r11 + 8]
00C90EA9 c5c9c4f102                     vpinsrw xmm6, xmm6, ecx, 2
00C90EAE 418b0b                         mov ecx, dword ptr [r11]
00C90EB1 c443791dc903                   vcvtps2ph xmm9, xmm9, 3
00C90EB7 c4e3610cff01                   vblendps xmm7, xmm3, xmm7, 1
00C90EBD c1e109                         shl ecx, 9
00C90EC0 c4e3791dff03                   vcvtps2ph xmm7, xmm7, 3
00C90EC6 81e100fe0300                   and ecx, 0x3fe00
00C90ECC 09d1                           or ecx, edx
00C90ECE c5f97efa                       vmovd edx, xmm7
00C90ED2 c4c17a107e4c                   vmovss xmm7, dword ptr [r14 + 0x4c]
00C90ED8 c1ea05                         shr edx, 5
00C90EDB c1e216                         shl edx, 0x16
00C90EDE 09ca                           or edx, ecx
00C90EE0 c5f97ee9                       vmovd ecx, xmm5
00C90EE4 c5c9c4e903                     vpinsrw xmm5, xmm6, ecx, 3
00C90EE9 418b4b1c                       mov ecx, dword ptr [r11 + 0x1c]
00C90EED c4e27933ed                     vpmovzxwd xmm5, xmm5
00C90EF2 c1e112                         shl ecx, 0x12
00C90EF5 81c100003c00                   add ecx, 0x3c0000
00C90EFB 81e100003c00                   and ecx, 0x3c0000
00C90F01 09ca                           or edx, ecx
00C90F03 c5f9c5cc00                     vpextrw ecx, xmm4, 0
00C90F08 c4c17a106648                   vmovss xmm4, dword ptr [r14 + 0x48]
00C90F0E 895310                         mov dword ptr [rbx + 0x10], edx
00C90F11 418b9690020000                 mov edx, dword ptr [r14 + 0x290]
00C90F18 c5f96ef1                       vmovd xmm6, ecx
00C90F1C c5797ec9                       vmovd ecx, xmm9
00C90F20 c4437921ca4e                   vinsertps xmm9, xmm0, xmm10, 0x4e
00C90F26 c4e3492275b001                 vpinsrd xmm6, xmm6, dword ptr [rbp - 0x50], 1
00C90F2D c44129c6d201                   vshufpd xmm10, xmm10, xmm10, 1
00C90F33 c443791dc903                   vcvtps2ph xmm9, xmm9, 3
00C90F39 c443791dd203                   vcvtps2ph xmm10, xmm10, 3
00C90F3F c1ea05                         shr edx, 5
00C90F42 c5797ece                       vmovd esi, xmm9
00C90F46 c4c179c5fa00                   vpextrw edi, xmm10, 0
00C90F4C c4437922d701                   vpinsrd xmm10, xmm0, r15d, 1
00C90F52 81e20000ff07                   and edx, 0x7ff0000
00C90F58 c4634922d902                   vpinsrd xmm11, xmm6, ecx, 2
00C90F5E c5a9ebf6                       vpor xmm6, xmm10, xmm6
00C90F62 09fa                           or edx, edi
00C90F64 c4632122ce03                   vpinsrd xmm9, xmm11, esi, 3
00C90F6A c46279181dadaefe08             vbroadcastss xmm11, dword ptr [rip + 0x8feaead]
00C90F73 c4c13172f110                   vpslld xmm9, xmm9, 0x10
00C90F79 c4e33102f602                   vpblendd xmm6, xmm9, xmm6, 2
00C90F7F c5c9ebed                       vpor xmm5, xmm6, xmm5
00C90F83 c4c27933f0                     vpmovzxwd xmm6, xmm8
00C90F88 c463610c8520ffffff01           vblendps xmm8, xmm3, xmmword ptr [rbp - 0xe0], 1
00C90F92 c4e3610c9dc0feffff01           vblendps xmm3, xmm3, xmmword ptr [rbp - 0x140], 1
00C90F9C c5fa7f6b14                     vmovdqu xmmword ptr [rbx + 0x14], xmm5
00C90FA1 895324                         mov dword ptr [rbx + 0x24], edx
00C90FA4 c5c25cec                       vsubss xmm5, xmm7, xmm4
00C90FA8 c5d25f2d20ccfe08               vmaxss xmm5, xmm5, dword ptr [rip + 0x8fecc20]
00C90FB0 c4e279183d0fbcfe08             vbroadcastss xmm7, dword ptr [rip + 0x8febc0f]
00C90FB9 c5f85bf6                       vcvtdq2ps xmm6, xmm6
00C90FBD c4e3791ddb03                   vcvtps2ph xmm3, xmm3, 3
00C90FC3 c5e1629df0feffff               vpunpckldq xmm3, xmm3, xmmword ptr [rbp - 0x110]
00C90FCB c443791dc003                   vcvtps2ph xmm8, xmm8, 3
00C90FD1 c4413961c7                     vpunpcklwd xmm8, xmm8, xmm15
00C90FD6 c4427933c0                     vpmovzxwd xmm8, xmm8
00C90FDB c5e172f310                     vpslld xmm3, xmm3, 0x10
00C90FE0 c4e3390edbaa                   vpblendw xmm3, xmm8, xmm3, 0xaa
00C90FE6 c462791805f592fe08             vbroadcastss xmm8, dword ptr [rip + 0x8fe92f5]
00C90FEF c5f9d65b28                     vmovq qword ptr [rbx + 0x28], xmm3
00C90FF4 c4c17b109e28030000             vmovsd xmm3, qword ptr [r14 + 0x328]
00C90FFD c5b85ddb                       vminps xmm3, xmm8, xmm3
00C91001 c5e059db                       vmulps xmm3, xmm3, xmm3
00C91005 c57a16c3                       vmovshdup xmm8, xmm3
00C91009 c4c1625cd8                     vsubss xmm3, xmm3, xmm8
00C9100E c578298520ffffff               vmovaps xmmword ptr [rbp - 0xe0], xmm8
00C91016 c462791805ddcffe08             vbroadcastss xmm8, dword ptr [rip + 0x8fecfdd]
00C9101F c5e2c2d200                     vcmpeqss xmm2, xmm3, xmm2
00C91024 c4c3614ad020                   vblendvps xmm2, xmm3, xmm8, xmm2
00C9102A c57a10058aaefe08               vmovss xmm8, dword ptr [rip + 0x8feae8a]
00C91032 c5925ed2                       vdivss xmm2, xmm13, xmm2
00C91036 c5782ec2                       vucomiss xmm8, xmm2
00C9103A 7704                           ja 0xc91040
00C9103C c57828c2                       vmovaps xmm8, xmm2
00C91040 c5925edd                       vdivss xmm3, xmm13, xmm5
00C91044 c5fa102db49efe08               vmovss xmm5, dword ptr [rip + 0x8fe9eb4]
00C9104C c5c859d7                       vmulps xmm2, xmm6, xmm7
00C91050 c5fa103d8492fe08               vmovss xmm7, dword ptr [rip + 0x8fe9284]
00C91058 c578287da0                     vmovaps xmm15, xmmword ptr [rbp - 0x60]
00C9105D beffffff00                     mov esi, 0xffffff
00C91062 4123730c                       and esi, dword ptr [r11 + 0xc]
00C91066 c5a057e4                       vxorps xmm4, xmm11, xmm4
00C9106A c4c1525de8                     vminss xmm5, xmm5, xmm8
00C9106F c5f829adc0feffff               vmovaps xmmword ptr [rbp - 0x140], xmm5
00C91077 c5a057ed                       vxorps xmm5, xmm11, xmm5
00C9107B c4e3791ded03                   vcvtps2ph xmm5, xmm5, 3
00C91081 c5f97eea                       vmovd edx, xmm5
00C91085 c4c17a10ae24030000             vmovss xmm5, dword ptr [r14 + 0x324]
00C9108E c5f82eef                       vucomiss xmm5, xmm7
00C91092 0f87ad170000                   ja 0xc92845
00C91098 c5c857f6                       vxorps xmm6, xmm6, xmm6
00C9109C c5f82ef5                       vucomiss xmm6, xmm5
00C910A0 0f879f170000                   ja 0xc92845
00C910A6 c5fa103562bdfe08               vmovss xmm6, dword ptr [rip + 0x8febd62]
00C910AE c4e251a935cda6fe08             vfmadd213ss xmm6, xmm5, dword ptr [rip + 0x8fea6cd]
00C910B7 c5fa2cce                       vcvttss2si ecx, xmm6
00C910BB c1e118                         shl ecx, 0x18
00C910BE c5fa102dceb1fe08               vmovss xmm5, dword ptr [rip + 0x8feb1ce]
00C910C6 c5f828b540ffffff               vmovaps xmm6, xmmword ptr [rbp - 0xc0]
00C910CE c4e249a92dada6fe08             vfmadd213ss xmm5, xmm6, dword ptr [rip + 0x8fea6ad]
00C910D7 09f1                           or ecx, esi
00C910D9 0fb7f2                         movzx esi, dx
00C910DC 418b5320                       mov edx, dword ptr [r11 + 0x20]
00C910E0 c5e259e4                       vmulss xmm4, xmm3, xmm4
00C910E4 c4e3791ddb03                   vcvtps2ph xmm3, xmm3, 3
00C910EA c1e210                         shl edx, 0x10
00C910ED 81e20000ff01                   and edx, 0x1ff0000
00C910F3 09f2                           or edx, esi
00C910F5 c5f9c5f300                     vpextrw esi, xmm3, 0
00C910FA c4e1fa2cfd                     vcvttss2si rdi, xmm5
00C910FF c1e719                         shl edi, 0x19
00C91102 09fa                           or edx, edi
00C91104 c5f82e05d091fe08               vucomiss xmm0, dword ptr [rip + 0x8fe91d0]
00C9110C 0f878a170000                   ja 0xc9289c
00C91112 c5e1efdb                       vpxor xmm3, xmm3, xmm3
00C91116 c5f82ed8                       vucomiss xmm3, xmm0
00C9111A 0f877c170000                   ja 0xc9289c
00C91120 c5fa101de8bcfe08               vmovss xmm3, dword ptr [rip + 0x8febce8]
00C91128 c4e261a90553a6fe08             vfmadd213ss xmm0, xmm3, dword ptr [rip + 0x8fea653]
00C91131 41c1e518                       shl r13d, 0x18
00C91135 894b30                         mov dword ptr [rbx + 0x30], ecx
00C91138 895334                         mov dword ptr [rbx + 0x34], edx
00C9113B c5fa116338                     vmovss dword ptr [rbx + 0x38], xmm4
00C91140 c5fa2cf8                       vcvttss2si edi, xmm0
00C91144 400fb6ff                       movzx edi, dil
00C91148 c1e710                         shl edi, 0x10
00C9114B 4109fd                         or r13d, edi
00C9114E 4109f5                         or r13d, esi
00C91151 44896b3c                       mov dword ptr [rbx + 0x3c], r13d
00C91155 c4c17a104674                   vmovss xmm0, dword ptr [r14 + 0x74]
00C9115B c4e3791dc003                   vcvtps2ph xmm0, xmm0, 3
00C91161 c5f97ec1                       vmovd ecx, xmm0
00C91165 a900000040                     test eax, 0x40000000
00C9116A 0f852b110000                   jne 0xc9229b
00C91170 448b6dd4                       mov r13d, dword ptr [rbp - 0x2c]
00C91174 31c0                           xor eax, eax
00C91176 8b55b4                         mov edx, dword ptr [rbp - 0x4c]
00C91179 84d2                           test dl, dl
00C9117B 0f85c3130000                   jne 0xc92544
00C91181 c5f9efc0                       vpxor xmm0, xmm0, xmm0
00C91185 4584ed                         test r13b, r13b
00C91188 7508                           jne 0xc91192
00C9118A c5fa1685a0feffff               vmovshdup xmm0, xmmword ptr [rbp - 0x160]
00C91192 84d2                           test dl, dl
00C91194 0f85b8130000                   jne 0xc92552
00C9119A c5e857d2                       vxorps xmm2, xmm2, xmm2
00C9119E 4584ed                         test r13b, r13b
00C911A1 750a                           jne 0xc911ad
00C911A3 c5f82895a0feffff               vmovaps xmm2, xmmword ptr [rbp - 0x160]
00C911AB eb09                           jmp 0xc911b6
00C911AD c4417a10be8c030000             vmovss xmm15, dword ptr [r14 + 0x38c]
00C911B6 c4c17a109e50030000             vmovss xmm3, dword ptr [r14 + 0x350]
00C911BF c5e25925bda5fe08               vmulss xmm4, xmm3, dword ptr [rip + 0x8fea5bd]
00C911C7 c57a100df1c5fe08               vmovss xmm9, dword ptr [rip + 0x8fec5f1]
00C911CF c5f828df                       vmovaps xmm3, xmm7
00C911D3 c5c857f6                       vxorps xmm6, xmm6, xmm6
00C911D7 c5f82ee7                       vucomiss xmm4, xmm7
00C911DB 7704                           ja 0xc911e1
00C911DD c5f828dc                       vmovaps xmm3, xmm4
00C911E1 c5c057ff                       vxorps xmm7, xmm7, xmm7
00C911E5 c4e3410cbd30ffffff01           vblendps xmm7, xmm7, xmmword ptr [rbp - 0xd0], 1
00C911EF c5325d4d90                     vminss xmm9, xmm9, dword ptr [rbp - 0x70]
00C911F4 c4c17a10ae90030000             vmovss xmm5, dword ptr [r14 + 0x390]
00C911FD c4417a1086a0030000             vmovss xmm8, dword ptr [r14 + 0x3a0]
00C91206 c44129efd2                     vpxor xmm10, xmm10, xmm10
00C9120B c5782ed4                       vucomiss xmm10, xmm4
00C9120F c4e3490cd201                   vblendps xmm2, xmm6, xmm2, 1
00C91215 c4e3490cf001                   vblendps xmm6, xmm6, xmm0, 1
00C9121B 7708                           ja 0xc91225
00C9121D c56259156bccfe08               vmulss xmm10, xmm3, dword ptr [rip + 0x8fecc6b]
00C91225 c4e3791dfb03                   vcvtps2ph xmm3, xmm7, 3
00C9122B c4c17a10be88030000             vmovss xmm7, dword ptr [r14 + 0x388]
00C91234 c5f82e3da090fe08               vucomiss xmm7, dword ptr [rip + 0x8fe90a0]
00C9123C c463791dfc03                   vcvtps2ph xmm4, xmm15, 3
00C91242 c4e3791ded03                   vcvtps2ph xmm5, xmm5, 3
00C91248 c4e3791dd203                   vcvtps2ph xmm2, xmm2, 3
00C9124E c4c1fa2cfa                     vcvttss2si rdi, xmm10
00C91253 c4e3791df603                   vcvtps2ph xmm6, xmm6, 3
00C91259 c4c13a5fc1                     vmaxss xmm0, xmm8, xmm9
00C9125E 0f87d5160000                   ja 0xc92939
00C91264 c4413857c0                     vxorps xmm8, xmm8, xmm8
00C91269 c5782ec7                       vucomiss xmm8, xmm7
00C9126D 0f87c6160000                   ja 0xc92939
00C91273 c57a100595bbfe08               vmovss xmm8, dword ptr [rip + 0x8febb95]
00C9127B c46241a90500a5fe08             vfmadd213ss xmm8, xmm7, dword ptr [rip + 0x8fea500]
00C91284 c4c17a2cf0                     vcvttss2si esi, xmm8
00C91289 c1e618                         shl esi, 0x18
00C9128C 41b8050a0000                   mov r8d, 0xa05
00C91292 c1e70a                         shl edi, 0xa
00C91295 09c6                           or esi, eax
00C91297 c5f97ee8                       vmovd eax, xmm5
00C9129B c441125ec6                     vdivss xmm8, xmm13, xmm14
00C912A0 c4c1125eec                     vdivss xmm5, xmm13, xmm12
00C912A5 c5f97ee2                       vmovd edx, xmm4
00C912A9 c5fa10252b90fe08               vmovss xmm4, dword ptr [rip + 0x8fe902b]
00C912B1 c5c962db                       vpunpckldq xmm3, xmm6, xmm3
00C912B5 c4e238f7c9                     bextr ecx, ecx, r8d
00C912BA c5e172f310                     vpslld xmm3, xmm3, 0x10
00C912BF 09cf                           or edi, ecx
00C912C1 b9ffffff00                     mov ecx, 0xffffff
00C912C6 41234b10                       and ecx, dword ptr [r11 + 0x10]
00C912CA c5f82e050a90fe08               vucomiss xmm0, dword ptr [rip + 0x8fe900a]
00C912D2 c5e9c4d701                     vpinsrw xmm2, xmm2, edi, 1
00C912D7 c4e27933d2                     vpmovzxwd xmm2, xmm2
00C912DC c4e3690ed3aa                   vpblendw xmm2, xmm2, xmm3, 0xaa
00C912E2 0f87a9160000                   ja 0xc92991
00C912E8 c5e1efdb                       vpxor xmm3, xmm3, xmm3
00C912EC c5f82ed8                       vucomiss xmm3, xmm0
00C912F0 0f879b160000                   ja 0xc92991
00C912F6 c5fa101d12bbfe08               vmovss xmm3, dword ptr [rip + 0x8febb12]
00C912FE c4e279a91d7da4fe08             vfmadd213ss xmm3, xmm0, dword ptr [rip + 0x8fea47d]
00C91307 c5fa2cfb                       vcvttss2si edi, xmm3
00C9130B c1e718                         shl edi, 0x18
00C9130E c463791dc003                   vcvtps2ph xmm0, xmm8, 3
00C91314 09cf                           or edi, ecx
00C91316 897340                         mov dword ptr [rbx + 0x40], esi
00C91319 c5f9d65344                     vmovq qword ptr [rbx + 0x44], xmm2
00C9131E 897b4c                         mov dword ptr [rbx + 0x4c], edi
00C91321 c5f9c5f800                     vpextrw edi, xmm0, 0
00C91326 c4e3791de803                   vcvtps2ph xmm0, xmm5, 3
00C9132C c5f97ec1                       vmovd ecx, xmm0
00C91330 c4c17a1086c4030000             vmovss xmm0, dword ptr [r14 + 0x3c4]
00C91339 c1e110                         shl ecx, 0x10
00C9133C 09f9                           or ecx, edi
00C9133E bfff010000                     mov edi, 0x1ff
00C91343 41237b04                       and edi, dword ptr [r11 + 4]
00C91347 c4e3791dc003                   vcvtps2ph xmm0, xmm0, 3
00C9134D c5f97ec6                       vmovd esi, xmm0
00C91351 c4c17a1086c4020000             vmovss xmm0, dword ptr [r14 + 0x2c4]
00C9135A c5f82e057a8ffe08               vucomiss xmm0, dword ptr [rip + 0x8fe8f7a]
00C91362 0f877a160000                   ja 0xc929e2
00C91368 c5e9efd2                       vpxor xmm2, xmm2, xmm2
00C9136C c5f82ed0                       vucomiss xmm2, xmm0
00C91370 0f876c160000                   ja 0xc929e2
00C91376 c5fa101592bafe08               vmovss xmm2, dword ptr [rip + 0x8feba92]
00C9137E c4e279a915fda3fe08             vfmadd213ss xmm2, xmm0, dword ptr [rip + 0x8fea3fd]
00C91387 c57a2cc2                       vcvttss2si r8d, xmm2
00C9138B 450fb6c0                       movzx r8d, r8b
00C9138F 41c1e009                       shl r8d, 9
00C91393 c5fa108560ffffff               vmovss xmm0, dword ptr [rbp - 0xa0]
00C9139B 4409c7                         or edi, r8d
00C9139E c1e611                         shl esi, 0x11
00C913A1 0fb7d2                         movzx edx, dx
00C913A4 c1e010                         shl eax, 0x10
00C913A7 894b50                         mov dword ptr [rbx + 0x50], ecx
00C913AA b101                           mov cl, 1
00C913AC 09fe                           or esi, edi
00C913AE 09d0                           or eax, edx
00C913B0 803d625d4d0b00                 cmp byte ptr [rip + 0xb4d5d62], 0
00C913B7 897354                         mov dword ptr [rbx + 0x54], esi
00C913BA c5fa114358                     vmovss dword ptr [rbx + 0x58], xmm0
00C913BF 89435c                         mov dword ptr [rbx + 0x5c], eax
00C913C2 b001                           mov al, 1
00C913C4 c4c17a108674030000             vmovss xmm0, dword ptr [r14 + 0x374]
00C913CD c4e3791dc003                   vcvtps2ph xmm0, xmm0, 3
00C913D3 7507                           jne 0xc913dc
00C913D5 0fb60d3e5d4d0b                 movzx ecx, byte ptr [rip + 0xb4d5d3e]
00C913DC c4c1797ec7                     vmovd r15d, xmm0
00C913E1 f6c101                         test cl, 1
00C913E4 750a                           jne 0xc913f0
00C913E6 b80c010000                     mov eax, 0x10c
00C913EB c4c278f7c4                     bextr eax, r12d, eax
00C913F0 84c0                           test al, al
00C913F2 0f85f30f0000                   jne 0xc923eb
00C913F8 488b0df9651e0b                 mov rcx, qword ptr [rip + 0xb1e65f9]
00C913FF c5fa16d9                       vmovshdup xmm3, xmm1
00C91403 4885c9                         test rcx, rcx
00C91406 0f95c2                         setne dl
00C91409 f605f0631e0b01                 test byte ptr [rip + 0xb1e63f0], 1
00C91410 0f8412170000                   je 0xc92b28
00C91416 31c0                           xor eax, eax
00C91418 c578299d50ffffff               vmovaps xmmword ptr [rbp - 0xb0], xmm11
00C91420 84d2                           test dl, dl
00C91422 0f84b1000000                   je 0xc914d9
00C91428 488b4908                       mov rcx, qword ptr [rcx + 8]
00C9142C 48833900                       cmp qword ptr [rcx], 0
00C91430 0f84a3000000                   je 0xc914d9
00C91436 48833d5a88750900               cmp qword ptr [rip + 0x975885a], 0
00C9143E 0f85d1170000                   jne 0xc92c15
00C91444 64488b042500000000             mov rax, qword ptr fs:[0]
00C9144D 8b8010ffffff                   mov eax, dword ptr [rax - 0xf0]
00C91453 a806                           test al, 6
00C91455 7509                           jne 0xc91460
00C91457 be58000000                     mov esi, 0x58
00C9145C a820                           test al, 0x20
00C9145E 7405                           je 0xc91465
00C91460 be5c000000                     mov esi, 0x5c
00C91465 488b058c651e0b                 mov rax, qword ptr [rip + 0xb1e658c]
00C9146C 488b1585fdaf0d                 mov rdx, qword ptr [rip + 0xdaffd85]
00C91473 488b4808                       mov rcx, qword ptr [rax + 8]
00C91477 488b01                         mov rax, qword ptr [rcx]
00C9147A 488b4018                       mov rax, qword ptr [rax + 0x18]
00C9147E 4839d0                         cmp rax, rdx
00C91481 7215                           jb 0xc91498
00C91483 8b3d6f2c6f0d                   mov edi, dword ptr [rip + 0xd6f2c6f]
00C91489 c1e705                         shl edi, 5
00C9148C 4801d7                         add rdi, rdx
00C9148F 4839f8                         cmp rax, rdi
00C91492 0f860f180000                   jbe 0xc92ca7
00C91498 4c8b0501fdaf0d                 mov r8, qword ptr [rip + 0xdaffd01]
00C9149F bf04000000                     mov edi, 4
00C914A4 4c29c0                         sub rax, r8
00C914A7 803d6b5c4d0b00                 cmp byte ptr [rip + 0xb4d5c6b], 0
00C914AE 0f8500180000                   jne 0xc92cb4
00C914B4 440fb6055e5c4d0b               movzx r8d, byte ptr [rip + 0xb4d5c5e]
00C914BC c4e2c3f7c0                     shrx rax, rax, rdi
00C914C1 41f6c001                       test r8b, 1
00C914C5 0f85f1170000                   jne 0xc92cbc
00C914CB 8b3d1f651e0b                   mov edi, dword ptr [rip + 0xb1e651f]
00C914D1 85ff                           test edi, edi
00C914D3 0f8f45180000                   jg 0xc92d1e
00C914D9 25ffffff00                     and eax, 0xffffff
00C914DE c5f82e1df68dfe08               vucomiss xmm3, dword ptr [rip + 0x8fe8df6]
00C914E6 0f874c150000                   ja 0xc92a38
00C914EC c5f9efc0                       vpxor xmm0, xmm0, xmm0
00C914F0 c5f82ec3                       vucomiss xmm0, xmm3
00C914F4 0f873e150000                   ja 0xc92a38
00C914FA c5fa10050eb9fe08               vmovss xmm0, dword ptr [rip + 0x8feb90e]
00C91502 c4e261a90579a2fe08             vfmadd213ss xmm0, xmm3, dword ptr [rip + 0x8fea279]
00C9150B 410fb6732f                     movzx esi, byte ptr [r11 + 0x2f]
00C91510 410fb7ff                       movzx edi, r15w
00C91514 41b9ffff1f00                   mov r9d, 0x1fffff
00C9151A 45238e90020000                 and r9d, dword ptr [r14 + 0x290]
00C91521 41ba00002000                   mov r10d, 0x200000
00C91527 410fb79476bc030000             movzx edx, word ptr [r14 + rsi*2 + 0x3bc]
00C91530 c1e210                         shl edx, 0x10
00C91533 09fa                           or edx, edi
00C91535 418b7e7c                       mov edi, dword ptr [r14 + 0x7c]
00C91539 c5fa2cc8                       vcvttss2si ecx, xmm0
00C9153D 4189f8                         mov r8d, edi
00C91540 4183e040                       and r8d, 0x40
00C91544 c1e118                         shl ecx, 0x18
00C91547 41c1e00f                       shl r8d, 0xf
00C9154B 41f686c203000080               test byte ptr [r14 + 0x3c2], 0x80
00C91553 450f44d0                       cmove r10d, r8d
00C91557 4189f8                         mov r8d, edi
00C9155A 41c1e804                       shr r8d, 4
00C9155E 4181e000004000                 and r8d, 0x400000
00C91565 4509c8                         or r8d, r9d
00C91568 4509d0                         or r8d, r10d
00C9156B f7c708040004                   test edi, 0x4000408
00C91571 0f859d080000                   jne 0xc91e14
00C91577 c5f8288520ffffff               vmovaps xmm0, xmmword ptr [rbp - 0xe0]
00C9157F 4531c9                         xor r9d, r9d
00C91582 c4e2599985c0feffff             vfmadd132ss xmm0, xmm4, dword ptr [rbp - 0x140]
00C9158B 09c1                           or ecx, eax
00C9158D f7c700040000                   test edi, 0x400
00C91593 740d                           je 0xc915a2
00C91595 803d14cfc70900                 cmp byte ptr [rip + 0x9c7cf14], 0
00C9159C 0f85a5180000                   jne 0xc92e47
00C915A2 4509c1                         or r9d, r8d
00C915A5 803d91f1750a01                 cmp byte ptr [rip + 0xa75f191], 1
00C915AC 0f8451160000                   je 0xc92c03
00C915B2 400fb6c6                       movzx eax, sil
00C915B6 418bb680000000                 mov esi, dword ptr [r14 + 0x80]
00C915BD 4181e1ffff7f01                 and r9d, 0x17fffff
00C915C4 894b60                         mov dword ptr [rbx + 0x60], ecx
00C915C7 c5fa114364                     vmovss dword ptr [rbx + 0x64], xmm0
00C915CC 895368                         mov dword ptr [rbx + 0x68], edx
00C915CF c1e019                         shl eax, 0x19
00C915D2 4109c1                         or r9d, eax
00C915D5 c1e60b                         shl esi, 0xb
00C915D8 81e600008000                   and esi, 0x800000
00C915DE 4409ce                         or esi, r9d
00C915E1 89736c                         mov dword ptr [rbx + 0x6c], esi
00C915E4 c4c17b104314                   vmovsd xmm0, qword ptr [r11 + 0x14]
00C915EA c5f85bc0                       vcvtdq2ps xmm0, xmm0
00C915EE c5fa16c8                       vmovshdup xmm1, xmm0
00C915F2 c5f82ec8                       vucomiss xmm1, xmm0
00C915F6 0f8733150000                   ja 0xc92b2f
00C915FC c5f2590d44a6fe08               vmulss xmm1, xmm1, dword ptr [rip + 0x8fea644]
00C91604 c4e2791835cf8cfe08             vbroadcastss xmm6, dword ptr [rip + 0x8fe8ccf]
00C9160D c5fa1015c78cfe08               vmovss xmm2, dword ptr [rip + 0x8fe8cc7]
00C91615 c5f828da                       vmovaps xmm3, xmm2
00C91619 c4e27918c9                     vbroadcastss xmm1, xmm1
00C9161E c5f05ec0                       vdivps xmm0, xmm1, xmm0
00C91622 c4e279180de58efe08             vbroadcastss xmm1, dword ptr [rip + 0x8fe8ee5]
00C9162B c4e279a8ce                     vfmadd213ps xmm1, xmm0, xmm6
00C91630 c5f82945a0                     vmovaps xmmword ptr [rbp - 0x60], xmm0
00C91635 c5f82eca                       vucomiss xmm1, xmm2
00C91639 7704                           ja 0xc9163f
00C9163B c5f828d9                       vmovaps xmm3, xmm1
00C9163F c5fa16e1                       vmovshdup xmm4, xmm1
00C91643 c5f82ee2                       vucomiss xmm4, xmm2
00C91647 7704                           ja 0xc9164d
00C91649 c5f828d4                       vmovaps xmm2, xmm4
00C9164D c5d857e4                       vxorps xmm4, xmm4, xmm4
00C91651 c5f0c2e401                     vcmpltps xmm4, xmm1, xmm4
00C91656 c4e37914e004                   vpextrb eax, xmm4, 4
00C9165C a801                           test al, 1
00C9165E 0f85d4140000                   jne 0xc92b38
00C91664 c4c179c4a6c802000000           vpinsrw xmm4, xmm0, word ptr [r14 + 0x2c8], 0
00C9166E c4e27913c4                     vcvtph2ps xmm0, xmm4
00C91673 c4c179c4a6ca02000000           vpinsrw xmm4, xmm0, word ptr [r14 + 0x2ca], 0
00C9167D c5f97f8560ffffff               vmovdqa xmmword ptr [rbp - 0xa0], xmm0
00C91685 c4e27913e4                     vcvtph2ps xmm4, xmm4
00C9168A 4584ed                         test r13b, r13b
00C9168D 7504                           jne 0xc91693
00C9168F c57829c5                       vmovaps xmm5, xmm8
00C91693 c5fa103de9a0fe08               vmovss xmm7, dword ptr [rip + 0x8fea0e9]
00C9169B c5f8296d90                     vmovaps xmmword ptr [rbp - 0x70], xmm5
00C916A0 c5ba59ef                       vmulss xmm5, xmm8, xmm7
00C916A4 c5d259e4                       vmulss xmm4, xmm5, xmm4
00C916A8 c5d057ed                       vxorps xmm5, xmm5, xmm5
00C916AC c5da59c2                       vmulss xmm0, xmm4, xmm2
00C916B0 c5f8298520ffffff               vmovaps xmmword ptr [rbp - 0xe0], xmm0
00C916B8 c5f857c0                       vxorps xmm0, xmm0, xmm0
00C916BC c5f82ec1                       vucomiss xmm0, xmm1
00C916C0 7704                           ja 0xc916c6
00C916C2 c5e259ef                       vmulss xmm5, xmm3, xmm7
00C916C6 c4c178106630                   vmovups xmm4, xmmword ptr [r14 + 0x30]
00C916CC c4c178105e20                   vmovups xmm3, xmmword ptr [r14 + 0x20]
00C916D2 c57829d8                       vmovaps xmm0, xmm11
00C916D6 c4c178100e                     vmovups xmm1, xmmword ptr [r14]
00C916DB c57a1015f98bfe08               vmovss xmm10, dword ptr [rip + 0x8fe8bf9]
00C916E3 418b9630030000                 mov edx, dword ptr [r14 + 0x330]
00C916EA c5e0c6fbc9                     vshufps xmm7, xmm3, xmm3, 0xc9
00C916EF c558c6c4d2                     vshufps xmm8, xmm4, xmm4, 0xd2
00C916F4 c558c6ccc9                     vshufps xmm9, xmm4, xmm4, 0xc9
00C916F9 c5b859ff                       vmulps xmm7, xmm8, xmm7
00C916FD c560c6c3d2                     vshufps xmm8, xmm3, xmm3, 0xd2
00C91702 c46239accf                     vfnmadd213ps xmm9, xmm8, xmm7
00C91707 c5a057fc                       vxorps xmm7, xmm11, xmm4
00C9170B c5b0c6e788                     vshufps xmm4, xmm9, xmm7, 0x88
00C91710 c4434121d94c                   vinsertps xmm11, xmm7, xmm9, 0x4c
00C91716 c5fa6f3d8252b90c               vmovdqu xmm7, xmmword ptr [rip + 0xcb95282]
00C9171E c462410005a997e108             vpshufb xmm8, xmm7, xmmword ptr [rip + 0x8e197a9]
00C91727 c4c13972e010                   vpsrad xmm8, xmm8, 0x10
00C9172D c441785bc0                     vcvtdq2ps xmm8, xmm8
00C91732 c46241980545a4e108             vfmadd132ps xmm8, xmm7, xmmword ptr [rip + 0x8e1a445]
00C9173B c4c1705cc8                     vsubps xmm1, xmm1, xmm8
00C91740 c4c37121fa30                   vinsertps xmm7, xmm1, xmm10, 0x30
00C91746 c560c6e188                     vshufps xmm12, xmm3, xmm1, 0x88
00C9174B c4634121eb44                   vinsertps xmm13, xmm7, xmm3, 0x44
00C91751 c44158c6f4dd                   vshufps xmm14, xmm4, xmm12, 0xdd
00C91757 c44158c6d488                   vshufps xmm10, xmm4, xmm12, 0x88
00C9175D c598c6e4dd                     vshufps xmm4, xmm12, xmm4, 0xdd
00C91762 c57a1025728bfe08               vmovss xmm12, dword ptr [rip + 0x8fe8b72]
00C9176A c4c11115cb                     vunpckhpd xmm1, xmm13, xmm11
00C9176F c4c11016fb                     vmovlhps xmm7, xmm13, xmm11
00C91774 c44120c6dd11                   vshufps xmm11, xmm11, xmm13, 0x11
00C9177A c50859f9                       vmulps xmm15, xmm14, xmm1
00C9177E c50859f7                       vmulps xmm14, xmm14, xmm7
00C91782 c4c100c6dfb1                   vshufps xmm3, xmm15, xmm15, 0xb1
00C91788 c44100c6ff1b                   vshufps xmm15, xmm15, xmm15, 0x1b
00C9178E c54059cb                       vmulps xmm9, xmm7, xmm3
00C91792 c5a859db                       vmulps xmm3, xmm10, xmm3
00C91796 c4412059dc                     vmulps xmm11, xmm11, xmm12
00C9179B c44241bccf                     vfnmadd231ps xmm9, xmm7, xmm15
00C917A0 c4c229badf                     vfmsub231ps xmm3, xmm10, xmm15
00C917A5 c44108c6feb1                   vshufps xmm15, xmm14, xmm14, 0xb1
00C917AB c44108c6f61b                   vshufps xmm14, xmm14, xmm14, 0x1b
00C917B1 c4412059e2                     vmulps xmm12, xmm11, xmm10
00C917B6 c44271bccf                     vfnmadd231ps xmm9, xmm1, xmm15
00C917BB c4410059fa                     vmulps xmm15, xmm15, xmm10
00C917C0 c44229bcfe                     vfnmadd231ps xmm15, xmm10, xmm14
00C917C5 c46209b8c9                     vfmadd231ps xmm9, xmm14, xmm1
00C917CA c44101c6ef01                   vshufpd xmm13, xmm15, xmm15, 1
00C917D0 c44259bccb                     vfnmadd231ps xmm9, xmm4, xmm11
00C917D5 c44121c6db01                   vshufpd xmm11, xmm11, xmm11, 1
00C917DB c44229bce3                     vfnmadd231ps xmm12, xmm10, xmm11
00C917E0 c46221becc                     vfnmsub231ps xmm9, xmm11, xmm4
00C917E5 c52859df                       vmulps xmm11, xmm10, xmm7
00C917E9 c44119c6f401                   vshufpd xmm14, xmm12, xmm12, 1
00C917EF c44120c6e3b1                   vshufps xmm12, xmm11, xmm11, 0xb1
00C917F5 c44120c6db1b                   vshufps xmm11, xmm11, xmm11, 0x1b
00C917FB c46219baf1                     vfmsub231ps xmm14, xmm12, xmm1
00C91800 c44259b8ec                     vfmadd231ps xmm13, xmm4, xmm12
00C91805 c44271bcf3                     vfnmadd231ps xmm14, xmm1, xmm11
00C9180A c44259baeb                     vfmsub231ps xmm13, xmm4, xmm11
00C9180F c561c6db01                     vshufpd xmm11, xmm3, xmm3, 1
00C91814 c5a859d9                       vmulps xmm3, xmm10, xmm1
00C91818 c560c6e3b1                     vshufps xmm12, xmm3, xmm3, 0xb1
00C9181D c5e0c6db1b                     vshufps xmm3, xmm3, xmm3, 0x1b
00C91822 c46219badc                     vfmsub231ps xmm11, xmm12, xmm4
00C91827 c44241bcf4                     vfnmadd231ps xmm14, xmm7, xmm12
00C9182C c46261bcdc                     vfnmadd231ps xmm11, xmm3, xmm4
00C91831 c46241bef3                     vfnmsub231ps xmm14, xmm7, xmm3
00C91836 c5a859dc                       vmulps xmm3, xmm10, xmm4
00C9183A c5e0c6e3b1                     vshufps xmm4, xmm3, xmm3, 0xb1
00C9183F c5e0c6db1b                     vshufps xmm3, xmm3, xmm3, 0x1b
00C91844 c46271bcdc                     vfnmadd231ps xmm11, xmm1, xmm4
00C91849 c46241b8ec                     vfmadd231ps xmm13, xmm7, xmm4
00C9184E c46261bed9                     vfnmsub231ps xmm11, xmm3, xmm1
00C91853 c4c178108eb0000000             vmovups xmm1, xmmword ptr [r14 + 0xb0]
00C9185C c46241baeb                     vfmsub231ps xmm13, xmm7, xmm3
00C91861 c4c17810bea0000000             vmovups xmm7, xmmword ptr [r14 + 0xa0]
00C9186A c5c0c6dfc9                     vshufps xmm3, xmm7, xmm7, 0xc9
00C9186F c5f0c6e1d2                     vshufps xmm4, xmm1, xmm1, 0xd2
00C91874 c570c6f9c9                     vshufps xmm15, xmm1, xmm1, 0xc9
00C91879 c5f057c8                       vxorps xmm1, xmm1, xmm0
00C9187D c5fa1005578afe08               vmovss xmm0, dword ptr [rip + 0x8fe8a57]
00C91885 c5d859db                       vmulps xmm3, xmm4, xmm3
00C91889 c5c0c6e7d2                     vshufps xmm4, xmm7, xmm7, 0xd2
00C9188E c46259acfb                     vfnmadd213ps xmm15, xmm4, xmm3
00C91893 c4c13059da                     vmulps xmm3, xmm9, xmm10
00C91898 c4e27918e3                     vbroadcastss xmm4, xmm3
00C9189D c560c6d355                     vshufps xmm10, xmm3, xmm3, 0x55
00C918A2 c5a858e4                       vaddps xmm4, xmm10, xmm4
00C918A6 c560c6d3aa                     vshufps xmm10, xmm3, xmm3, 0xaa
00C918AB c5e0c6dbff                     vshufps xmm3, xmm3, xmm3, 0xff
00C918B0 c5a858db                       vaddps xmm3, xmm10, xmm3
00C918B4 c5d858db                       vaddps xmm3, xmm4, xmm3
00C918B8 c5f853e3                       vrcpps xmm4, xmm3
00C918BC c4e259baf3                     vfmsub231ps xmm6, xmm4, xmm3
00C918C1 c4e2599cf4                     vfnmadd132ps xmm6, xmm4, xmm4
00C918C6 c53059e6                       vmulps xmm12, xmm9, xmm6
00C918CA c50859d6                       vmulps xmm10, xmm14, xmm6
00C918CE c52059de                       vmulps xmm11, xmm11, xmm6
00C918D2 c51059ce                       vmulps xmm9, xmm13, xmm6
00C918D6 c4c17810b690000000             vmovups xmm6, xmmword ptr [r14 + 0x90]
00C918DF c4410857f6                     vxorps xmm14, xmm14, xmm14
00C918E4 c4c3710cde08                   vblendps xmm3, xmm1, xmm14, 8
00C918EA c4c1485cc8                     vsubps xmm1, xmm6, xmm8
00C918EF c4e37121e030                   vinsertps xmm4, xmm1, xmm0, 0x30
00C918F5 c4c118c6cc55                   vshufps xmm1, xmm12, xmm12, 0x55
00C918FB c4c128c6c2ff                   vshufps xmm0, xmm10, xmm10, 0xff
00C91901 c57059c3                       vmulps xmm8, xmm1, xmm3
00C91905 c4c118c6ccff                   vshufps xmm1, xmm12, xmm12, 0xff
00C9190B c46259b8c1                     vfmadd231ps xmm8, xmm4, xmm1
00C91910 c4c120c6cb55                   vshufps xmm1, xmm11, xmm11, 0x55
00C91916 c57059eb                       vmulps xmm13, xmm1, xmm3
00C9191A c4c120c6cbff                   vshufps xmm1, xmm11, xmm11, 0xff
00C91920 c46259b8e9                     vfmadd231ps xmm13, xmm4, xmm1
00C91925 c4c128c6ca55                   vshufps xmm1, xmm10, xmm10, 0x55
00C9192B c5f059cb                       vmulps xmm1, xmm1, xmm3
00C9192F c4e259b8c8                     vfmadd231ps xmm1, xmm4, xmm0
00C91934 c4c130c6c155                   vshufps xmm0, xmm9, xmm9, 0x55
00C9193A c5f859db                       vmulps xmm3, xmm0, xmm3
00C9193E c4c130c6c1ff                   vshufps xmm0, xmm9, xmm9, 0xff
00C91944 c4e259b8d8                     vfmadd231ps xmm3, xmm4, xmm0
00C91949 c4c3010cc608                   vblendps xmm0, xmm15, xmm14, 8
00C9194F c4c27918e4                     vbroadcastss xmm4, xmm12
00C91954 c578287da0                     vmovaps xmm15, xmmword ptr [rbp - 0x60]
00C91959 c46279b8c4                     vfmadd231ps xmm8, xmm0, xmm4
00C9195E c4c27918e3                     vbroadcastss xmm4, xmm11
00C91963 c46279b8ec                     vfmadd231ps xmm13, xmm0, xmm4
00C91968 c4c27918e2                     vbroadcastss xmm4, xmm10
00C9196D c4e279b8cc                     vfmadd231ps xmm1, xmm0, xmm4
00C91972 c4c27918e1                     vbroadcastss xmm4, xmm9
00C91977 c44130c6c9aa                   vshufps xmm9, xmm9, xmm9, 0xaa
00C9197D c4e279b8dc                     vfmadd231ps xmm3, xmm0, xmm4
00C91982 c5d2594590                     vmulss xmm0, xmm5, dword ptr [rbp - 0x70]
00C91987 c58258e5                       vaddss xmm4, xmm15, xmm5
00C9198B c4c17a16ef                     vmovshdup xmm5, xmm15
00C91990 c4e269b92deb9dfe08             vfmadd231ss xmm5, xmm2, dword ptr [rip + 0x8fe9deb]
00C91999 c5fa598560ffffff               vmulss xmm0, xmm0, dword ptr [rbp - 0xa0]
00C919A1 c4e3791de203                   vcvtps2ph xmm2, xmm4, 3
00C919A7 c4e3090cc001                   vblendps xmm0, xmm14, xmm0, 1
00C919AD c4e3791dc003                   vcvtps2ph xmm0, xmm0, 3
00C919B3 c4e3090ce501                   vblendps xmm4, xmm14, xmm5, 1
00C919B9 c4c118c6ecaa                   vshufps xmm5, xmm12, xmm12, 0xaa
00C919BF c4e3791de403                   vcvtps2ph xmm4, xmm4, 3
00C919C5 c5f961c2                       vpunpcklwd xmm0, xmm0, xmm2
00C919C9 c4e3090c9520ffffff01           vblendps xmm2, xmm14, xmmword ptr [rbp - 0xe0], 1
00C919D3 c4e27933c0                     vpmovzxwd xmm0, xmm0
00C919D8 c4e3791dd203                   vcvtps2ph xmm2, xmm2, 3
00C919DE c5e962d4                       vpunpckldq xmm2, xmm2, xmm4
00C919E2 c4c3410ce608                   vblendps xmm4, xmm7, xmm14, 8
00C919E8 c46259b8c5                     vfmadd231ps xmm8, xmm4, xmm5
00C919ED c4c120c6ebaa                   vshufps xmm5, xmm11, xmm11, 0xaa
00C919F3 c4c259b8d9                     vfmadd231ps xmm3, xmm4, xmm9
00C919F8 c5e972f210                     vpslld xmm2, xmm2, 0x10
00C919FD c46259b8ed                     vfmadd231ps xmm13, xmm4, xmm5
00C91A02 c4c128c6eaaa                   vshufps xmm5, xmm10, xmm10, 0xaa
00C91A08 c4e3790ec2aa                   vpblendw xmm0, xmm0, xmm2, 0xaa
00C91A0E c4e259b8cd                     vfmadd231ps xmm1, xmm4, xmm5
00C91A13 c5f828ad10ffffff               vmovaps xmm5, xmmword ptr [rbp - 0xf0]
00C91A1B c4c15259ae3c030000             vmulss xmm5, xmm5, dword ptr [r14 + 0x33c]
00C91A24 c5fa102564a8fe08               vmovss xmm4, dword ptr [rip + 0x8fea864]
00C91A2C c4c33d18d501                   vinsertf128 ymm2, ymm8, xmm13, 1
00C91A32 c4e37121cbb0                   vinsertps xmm1, xmm1, xmm3, 0xb0
00C91A38 c5d25fec                       vmaxss xmm5, xmm5, xmm4
00C91A3C c4c3791de903                   vcvtps2ph xmm9, xmm5, 3
00C91A42 c5d259ed                       vmulss xmm5, xmm5, xmm5
00C91A46 c4c179c5c100                   vpextrw eax, xmm9, 0
00C91A4C c57a100d8888fe08               vmovss xmm9, dword ptr [rip + 0x8fe8888]
00C91A54 c5b25eed                       vdivss xmm5, xmm9, xmm5
00C91A58 c4e3791ded03                   vcvtps2ph xmm5, xmm5, 3
00C91A5E c5f97ee9                       vmovd ecx, xmm5
00C91A62 c5e0c6eb60                     vshufps xmm5, xmm3, xmm3, 0x60
00C91A67 c4e3fd01ed60                   vpermpd ymm5, ymm5, 0x60
00C91A6D c1e110                         shl ecx, 0x10
00C91A70 09c1                           or ecx, eax
00C91A72 c4e36d0cd588                   vblendps ymm2, ymm2, ymm5, 0x88
00C91A78 c5fc119390010000               vmovups ymmword ptr [rbx + 0x190], ymm2
00C91A80 c5f8118bb0010000               vmovups xmmword ptr [rbx + 0x1b0], xmm1
00C91A88 895370                         mov dword ptr [rbx + 0x70], edx
00C91A8B c5f9d64374                     vmovq qword ptr [rbx + 0x74], xmm0
00C91A90 894b7c                         mov dword ptr [rbx + 0x7c], ecx
00C91A93 410fb786c2030000               movzx eax, word ptr [r14 + 0x3c2]
00C91A9B c4c15a598678030000             vmulss xmm0, xmm4, dword ptr [r14 + 0x378]
00C91AA4 a900010000                     test eax, 0x100
00C91AA9 0f94c1                         sete cl
00C91AAC c5f82e053488fe08               vucomiss xmm0, dword ptr [rip + 0x8fe8834]
00C91AB4 0f97c2                         seta dl
00C91AB7 84ca                           test dl, cl
00C91AB9 7517                           jne 0xc91ad2
00C91ABB c5f8284d80                     vmovaps xmm1, xmmword ptr [rbp - 0x80]
00C91AC0 c5f25f8d70ffffff               vmaxss xmm1, xmm1, dword ptr [rbp - 0x90]
00C91AC8 c5f82ec1                       vucomiss xmm0, xmm1
00C91ACC 0f86e4120000                   jbe 0xc92db6
00C91AD2 c4e3791dc003                   vcvtps2ph xmm0, xmm0, 3
00C91AD8 c4c1797ec1                     vmovd r9d, xmm0
00C91ADD 44894d90                       mov dword ptr [rbp - 0x70], r9d
00C91AE1 c57a1005a385fe08               vmovss xmm8, dword ptr [rip + 0x8fe85a3]
00C91AE9 c5f828ad50ffffff               vmovaps xmm5, xmmword ptr [rbp - 0xb0]
00C91AF1 a900040000                     test eax, 0x400
00C91AF6 0f85b7000000                   jne 0xc91bb3
00C91AFC c4c1781016                     vmovups xmm2, xmmword ptr [r14]
00C91B01 c4c140594620                   vmulps xmm0, xmm7, xmmword ptr [r14 + 0x20]
00C91B07 c5f057c9                       vxorps xmm1, xmm1, xmm1
00C91B0B c4e2791825f0a0fe08             vbroadcastss xmm4, dword ptr [rip + 0x8fea0f0]
00C91B14 410fb7467c                     movzx eax, word ptr [r14 + 0x7c]
00C91B19 c5e85cd6                       vsubps xmm2, xmm2, xmm6
00C91B1D c5e859d2                       vmulps xmm2, xmm2, xmm2
00C91B21 c4e3790cc108                   vblendps xmm0, xmm0, xmm1, 8
00C91B27 c5fb7cc0                       vhaddps xmm0, xmm0, xmm0
00C91B2B c4e3690cc908                   vblendps xmm1, xmm2, xmm1, 8
00C91B31 c5f37cc9                       vhaddps xmm1, xmm1, xmm1
00C91B35 c5fb7cc0                       vhaddps xmm0, xmm0, xmm0
00C91B39 c5f37cc9                       vhaddps xmm1, xmm1, xmm1
00C91B3D c5b25cc0                       vsubss xmm0, xmm9, xmm0
00C91B41 c5f852d1                       vrsqrtps xmm2, xmm1
00C91B45 c5e859da                       vmulps xmm3, xmm2, xmm2
00C91B49 c5e059d9                       vmulps xmm3, xmm3, xmm1
00C91B4D c4e261aae4                     vfmsub213ps xmm4, xmm3, xmm4
00C91B52 c4e26998e2                     vfmadd132ps xmm4, xmm2, xmm2
00C91B57 c5d859d1                       vmulps xmm2, xmm4, xmm1
00C91B5B a918040000                     test eax, 0x418
00C91B60 7537                           jne 0xc91b99
00C91B62 c5fa101d62c2fe08               vmovss xmm3, dword ptr [rip + 0x8fec262]
00C91B6A c5d857e4                       vxorps xmm4, xmm4, xmm4
00C91B6E c5e2c2d902                     vcmpless xmm3, xmm3, xmm1
00C91B73 c5e054da                       vandps xmm3, xmm3, xmm2
00C91B77 c5f82edc                       vucomiss xmm3, xmm4
00C91B7B 7536                           jne 0xc91bb3
00C91B7D 7a34                           jp 0xc91bb3
00C91B7F c5fb1025012d0009               vmovsd xmm4, qword ptr [rip + 0x9002d01]
00C91B87 c5f857dd                       vxorps xmm3, xmm0, xmm5
00C91B8B c5e25fd8                       vmaxss xmm3, xmm3, xmm0
00C91B8F c5e25adb                       vcvtss2sd xmm3, xmm3, xmm3
00C91B93 c5f92ee3                       vucomisd xmm4, xmm3
00C91B97 761a                           jbe 0xc91bb3
00C91B99 c5fa101d2bc2fe08               vmovss xmm3, dword ptr [rip + 0x8fec22b]
00C91BA1 c5e2c2c902                     vcmpless xmm1, xmm3, xmm1
00C91BA6 c57054c2                       vandps xmm8, xmm1, xmm2
00C91BAA c46279b9053187fe08             vfmadd231ss xmm8, xmm0, dword ptr [rip + 0x8fe8731]
00C91BB3 4531ed                         xor r13d, r13d
00C91BB6 41833b00                       cmp dword ptr [r11], 0
00C91BBA 410fb6432e                     movzx eax, byte ptr [r11 + 0x2e]
00C91BBF 410fb65b2c                     movzx ebx, byte ptr [r11 + 0x2c]
00C91BC4 450fb67b2d                     movzx r15d, byte ptr [r11 + 0x2d]
00C91BC9 4d8ba690020000                 mov r12, qword ptr [r14 + 0x290]
00C91BD0 488985f0feffff                 mov qword ptr [rbp - 0x110], rax
00C91BD7 0f89fb030000                   jns 0xc91fd8
00C91BDD 49c1ec1d                       shr r12, 0x1d
00C91BE1 48833daf80750900               cmp qword ptr [rip + 0x97580af], 0
00C91BE9 7427                           je 0xc91c12
00C91BEB 4589ce                         mov r14d, r9d
00C91BEE c578298550ffffff               vmovaps xmmword ptr [rbp - 0xb0], xmm8
00C91BF6 e805e436ff                     call 0
00C91BFB c578288550ffffff               vmovaps xmm8, xmmword ptr [rbp - 0xb0]
00C91C03 c57a100dd186fe08               vmovss xmm9, dword ptr [rip + 0x8fe86d1]
00C91C0B 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C91C0F 4589f1                         mov r9d, r14d
00C91C12 64488b042500000000             mov rax, qword ptr fs:[0]
00C91C1B 4c8b55b8                       mov r10, qword ptr [rbp - 0x48]
00C91C1F 4c8b45c0                       mov r8, qword ptr [rbp - 0x40]
00C91C23 418d149f                       lea edx, [r15 + rbx*4]
00C91C27 c57829c8                       vmovaps xmm0, xmm9
00C91C2B 8b8010ffffff                   mov eax, dword ptr [rax - 0xf0]
00C91C31 418b4a7c                       mov ecx, dword ptr [r10 + 0x7c]
00C91C35 f7c118040000                   test ecx, 0x418
00C91C3B 0f8473040000                   je 0xc920b4
00C91C41 488b357844fa0b                 mov rsi, qword ptr [rip + 0xbfa4478]
00C91C48 c57829c8                       vmovaps xmm0, xmm9
00C91C4C 80be8d01000001                 cmp byte ptr [rsi + 0x18d], 1
00C91C53 0f855b040000                   jne 0xc920b4
00C91C59 80be6001000001                 cmp byte ptr [rsi + 0x160], 1
00C91C60 c57829c8                       vmovaps xmm0, xmm9
00C91C64 0f854a040000                   jne 0xc920b4
00C91C6A c5fa10865c010000               vmovss xmm0, dword ptr [rsi + 0x15c]
00C91C72 a806                           test al, 6
00C91C74 488d35417db00c                 lea rsi, [rip + 0xcb07d41]
00C91C7B 488d3dfa93b00c                 lea rdi, [rip + 0xcb093fa]
00C91C82 480f44fe                       cmove rdi, rsi
00C91C86 c5fa100f                       vmovss xmm1, dword ptr [rdi]
00C91C8A f6c108                         test cl, 8
00C91C8D 0f85f0030000                   jne 0xc92083
00C91C93 0fbae10a                       bt ecx, 0xa
00C91C97 0f82ca140000                   jb 0xc93167
00C91C9D f6c110                         test cl, 0x10
00C91CA0 0f85fa030000                   jne 0xc920a0
00C91CA6 c5fa10152e86fe08               vmovss xmm2, dword ptr [rip + 0x8fe862e]
00C91CAE e9f1030000                     jmp 0xc920a4
00C91CB3 0fbae112                       bt ecx, 0x12
00C91CB7 c5f057c9                       vxorps xmm1, xmm1, xmm1
00C91CBB c5e1efdb                       vpxor xmm3, xmm3, xmm3
00C91CBF c5d9efe4                       vpxor xmm4, xmm4, xmm4
00C91CC3 7324                           jae 0xc91ce9
00C91CC5 c4c17b1096f0000000             vmovsd xmm2, qword ptr [r14 + 0xf0]
00C91CCE c4c17b108ef8000000             vmovsd xmm1, qword ptr [r14 + 0xf8]
00C91CD7 c4c17a7e9e00010000             vmovq xmm3, qword ptr [r14 + 0x100]
00C91CE0 c4c17a7ea608010000             vmovq xmm4, qword ptr [r14 + 0x108]
00C91CE9 a810                           test al, 0x10
00C91CEB 0f8577110000                   jne 0xc92e68
00C91CF1 c5f828ea                       vmovaps xmm5, xmm2
00C91CF5 c5f828f1                       vmovaps xmm6, xmm1
00C91CF9 c4e34d18e401                   vinsertf128 ymm4, ymm6, xmm4, 1
00C91CFF c4e35518db01                   vinsertf128 ymm3, ymm5, xmm3, 1
00C91D05 41bd02000000                   mov r13d, 2
00C91D0B c5e514dc                       vunpcklpd ymm3, ymm3, ymm4
00C91D0F c5fc119bb0000000               vmovups ymmword ptr [rbx + 0xb0], ymm3
00C91D17 c5e057db                       vxorps xmm3, xmm3, xmm3
00C91D1B c5f82ed3                       vucomiss xmm2, xmm3
00C91D1F 753c                           jne 0xc91d5d
00C91D21 7a3a                           jp 0xc91d5d
00C91D23 c5fa16d2                       vmovshdup xmm2, xmm2
00C91D27 c5f82ed3                       vucomiss xmm2, xmm3
00C91D2B 7530                           jne 0xc91d5d
00C91D2D 7a2e                           jp 0xc91d5d
00C91D2F c5e857d2                       vxorps xmm2, xmm2, xmm2
00C91D33 c5f82eca                       vucomiss xmm1, xmm2
00C91D37 7524                           jne 0xc91d5d
00C91D39 7a22                           jp 0xc91d5d
00C91D3B c5fa16c9                       vmovshdup xmm1, xmm1
00C91D3F 41bd01000000                   mov r13d, 1
00C91D45 c5f2c2da04                     vcmpneqss xmm3, xmm1, xmm2
00C91D4A c5f97eda                       vmovd edx, xmm3
00C91D4E 4129d5                         sub r13d, edx
00C91D51 c5f82eca                       vucomiss xmm1, xmm2
00C91D55 7506                           jne 0xc91d5d
00C91D57 0f8b8aebffff                   jnp 0xc908e7
00C91D5D 0fbae112                       bt ecx, 0x12
00C91D61 0f831f050000                   jae 0xc92286
00C91D67 c4c17b109610010000             vmovsd xmm2, qword ptr [r14 + 0x110]
00C91D70 c4c17b108e18010000             vmovsd xmm1, qword ptr [r14 + 0x118]
00C91D79 c4c17b109e20010000             vmovsd xmm3, qword ptr [r14 + 0x120]
00C91D82 c4c17b10a628010000             vmovsd xmm4, qword ptr [r14 + 0x128]
00C91D8B a810                           test al, 0x10
00C91D8D 0f8594120000                   jne 0xc93027
00C91D93 c5f828ea                       vmovaps xmm5, xmm2
00C91D97 c5f828f1                       vmovaps xmm6, xmm1
00C91D9B c4e34d18e401                   vinsertf128 ymm4, ymm6, xmm4, 1
00C91DA1 c4e35518db01                   vinsertf128 ymm3, ymm5, xmm3, 1
00C91DA7 c5e514dc                       vunpcklpd ymm3, ymm3, ymm4
00C91DAB c5fc119bd0000000               vmovups ymmword ptr [rbx + 0xd0], ymm3
00C91DB3 c5e057db                       vxorps xmm3, xmm3, xmm3
00C91DB7 c5f82ed3                       vucomiss xmm2, xmm3
00C91DBB 0f855d010000                   jne 0xc91f1e
00C91DC1 0f8a57010000                   jp 0xc91f1e
00C91DC7 c5fa16d2                       vmovshdup xmm2, xmm2
00C91DCB c5f82ed3                       vucomiss xmm2, xmm3
00C91DCF 0f8549010000                   jne 0xc91f1e
00C91DD5 0f8a43010000                   jp 0xc91f1e
00C91DDB c5e857d2                       vxorps xmm2, xmm2, xmm2
00C91DDF c5f82eca                       vucomiss xmm1, xmm2
00C91DE3 0f8535010000                   jne 0xc91f1e
00C91DE9 0f8a2f010000                   jp 0xc91f1e
00C91DEF c5fa16c9                       vmovshdup xmm1, xmm1
00C91DF3 c5f2c2da04                     vcmpneqss xmm3, xmm1, xmm2
00C91DF8 c5f97eda                       vmovd edx, xmm3
00C91DFC 4129d5                         sub r13d, edx
00C91DFF c5f82eca                       vucomiss xmm1, xmm2
00C91E03 0f8518010000                   jne 0xc91f21
00C91E09 0f8bd8eaffff                   jnp 0xc908e7
00C91E0F e90d010000                     jmp 0xc91f21
00C91E14 450fb68e68030000               movzx r9d, byte ptr [r14 + 0x368]
00C91E1C c5f8288520ffffff               vmovaps xmm0, xmmword ptr [rbp - 0xe0]
00C91E24 4183e102                       and r9d, 2
00C91E28 4183f102                       xor r9d, 2
00C91E2C 41c1e117                       shl r9d, 0x17
00C91E30 e94df7ffff                     jmp 0xc91582
00C91E35 c5f1efc9                       vpxor xmm1, xmm1, xmm1
00C91E39 c5e9efd2                       vpxor xmm2, xmm2, xmm2
00C91E3D c5e1efdb                       vpxor xmm3, xmm3, xmm3
00C91E41 c5d857e4                       vxorps xmm4, xmm4, xmm4
00C91E45 e94aeaffff                     jmp 0xc90894
00C91E4A 83fa20                         cmp edx, 0x20
00C91E4D 0f840d070000                   je 0xc92560
00C91E53 c5d9efe4                       vpxor xmm4, xmm4, xmm4
00C91E57 c5c9eff6                       vpxor xmm6, xmm6, xmm6
00C91E5B c5c1efff                       vpxor xmm7, xmm7, xmm7
00C91E5F c4413857c0                     vxorps xmm8, xmm8, xmm8
00C91E64 e91febffff                     jmp 0xc90988
00C91E69 83fa04                         cmp edx, 4
00C91E6C 0f85e4010000                   jne 0xc92056
00C91E72 c5fa101d6284fe08               vmovss xmm3, dword ptr [rip + 0x8fe8462]
00C91E7A c4c10a59ce                     vmulss xmm1, xmm14, xmm14
00C91E7F c56a5f25f9c3fe08               vmaxss xmm12, xmm2, dword ptr [rip + 0x8fec3f9]
00C91E87 40b601                         mov sil, 1
00C91E8A c745b000000080                 mov dword ptr [rbp - 0x50], 0x80000000
00C91E91 8975d4                         mov dword ptr [rbp - 0x2c], esi
00C91E94 c5e25ec9                       vdivss xmm1, xmm3, xmm1
00C91E98 c5fa118d60ffffff               vmovss dword ptr [rbp - 0xa0], xmm1
00C91EA0 c5f057c9                       vxorps xmm1, xmm1, xmm1
00C91EA4 c5f8298d40ffffff               vmovaps xmmword ptr [rbp - 0xc0], xmm1
00C91EAC e992ecffff                     jmp 0xc90b43
00C91EB1 a801                           test al, 1
00C91EB3 0f8557070000                   jne 0xc92610
00C91EB9 6683f87c                       cmp ax, 0x7c
00C91EBD 0f92c1                         setb cl
00C91EC0 83e002                         and eax, 2
00C91EC3 d1e8                           shr eax, 1
00C91EC5 08c8                           or al, cl
00C91EC7 0f84f2eeffff                   je 0xc90dbf
00C91ECD e905efffff                     jmp 0xc90dd7
00C91ED2 a801                           test al, 1
00C91ED4 0f8545070000                   jne 0xc9261f
00C91EDA 6683f87c                       cmp ax, 0x7c
00C91EDE 0f93c1                         setae cl
00C91EE1 a802                           test al, 2
00C91EE3 0f94c2                         sete dl
00C91EE6 84d1                           test cl, dl
00C91EE8 0f856f110000                   jne 0xc9305d
00C91EEE 31c9                           xor ecx, ecx
00C91EF0 e98feeffff                     jmp 0xc90d84
00C91EF5 410fb7864a030000               movzx eax, word ptr [r14 + 0x34a]
00C91EFD a801                           test al, 1
00C91EFF 0f852f070000                   jne 0xc92634
00C91F05 6683f87c                       cmp ax, 0x7c
00C91F09 0f92c2                         setb dl
00C91F0C 83e002                         and eax, 2
00C91F0F d1e8                           shr eax, 1
00C91F11 08d0                           or al, dl
00C91F13 0f84d0edffff                   je 0xc90ce9
00C91F19 e9ecedffff                     jmp 0xc90d0a
00C91F1E 41ffc5                         inc r13d
00C91F21 0fbae112                       bt ecx, 0x12
00C91F25 0f83ab040000                   jae 0xc923d6
00C91F2B c4c17b109630010000             vmovsd xmm2, qword ptr [r14 + 0x130]
00C91F34 c4c17b108e38010000             vmovsd xmm1, qword ptr [r14 + 0x138]
00C91F3D c4c17b109e40010000             vmovsd xmm3, qword ptr [r14 + 0x140]
00C91F46 c4c17b10a648010000             vmovsd xmm4, qword ptr [r14 + 0x148]
00C91F4F a810                           test al, 0x10
00C91F51 0f85c4110000                   jne 0xc9311b
00C91F57 c5f828ea                       vmovaps xmm5, xmm2
00C91F5B c5f828f1                       vmovaps xmm6, xmm1
00C91F5F c4e34d18e401                   vinsertf128 ymm4, ymm6, xmm4, 1
00C91F65 c4e35518db01                   vinsertf128 ymm3, ymm5, xmm3, 1
00C91F6B c5e514dc                       vunpcklpd ymm3, ymm3, ymm4
00C91F6F c5fc119bf0000000               vmovups ymmword ptr [rbx + 0xf0], ymm3
00C91F77 c5e057db                       vxorps xmm3, xmm3, xmm3
00C91F7B c5f82ed3                       vucomiss xmm2, xmm3
00C91F7F 0f85b6030000                   jne 0xc9233b
00C91F85 0f8ab0030000                   jp 0xc9233b
00C91F8B c5fa16d2                       vmovshdup xmm2, xmm2
00C91F8F c5f82ed3                       vucomiss xmm2, xmm3
00C91F93 0f85a2030000                   jne 0xc9233b
00C91F99 0f8a9c030000                   jp 0xc9233b
00C91F9F c5e857d2                       vxorps xmm2, xmm2, xmm2
00C91FA3 c5f82eca                       vucomiss xmm1, xmm2
00C91FA7 0f858e030000                   jne 0xc9233b
00C91FAD 0f8a88030000                   jp 0xc9233b
00C91FB3 c5fa16c9                       vmovshdup xmm1, xmm1
00C91FB7 c5f2c2da04                     vcmpneqss xmm3, xmm1, xmm2
00C91FBC c5f97eda                       vmovd edx, xmm3
00C91FC0 4129d5                         sub r13d, edx
00C91FC3 c5f82eca                       vucomiss xmm1, xmm2
00C91FC7 0f8571030000                   jne 0xc9233e
00C91FCD 0f8b14e9ffff                   jnp 0xc908e7
00C91FD3 e966030000                     jmp 0xc9233e
00C91FD8 48833db87c750900               cmp qword ptr [rip + 0x9757cb8], 0
00C91FE0 4c8b35d940fa0b                 mov r14, qword ptr [rip + 0xbfa40d9]
00C91FE7 0f854c110000                   jne 0xc93139
00C91FED 64488b042500000000             mov rax, qword ptr fs:[0]
00C91FF6 488d0d7790b00c                 lea rcx, [rip + 0xcb09077]
00C91FFD f68010ffffff06                 test byte ptr [rax - 0xf0], 6
00C92004 488d05a979b00c                 lea rax, [rip + 0xcb079a9]
00C9200B 480f44c8                       cmove rcx, rax
00C9200F c5fa1001                       vmovss xmm0, dword ptr [rcx]
00C92013 c5f82e056997fe08               vucomiss xmm0, dword ptr [rip + 0x8fe9769]
00C9201B 0f86bcfbffff                   jbe 0xc91bdd
00C92021 41f6866d01000001               test byte ptr [r14 + 0x16d], 1
00C92029 0f84aefbffff                   je 0xc91bdd
00C9202F 488b55b8                       mov rdx, qword ptr [rbp - 0x48]
00C92033 b91b010000                     mov ecx, 0x11b
00C92038 8a427c                         mov al, byte ptr [rdx + 0x7c]
00C9203B c4e270f78ac8030000             bextr ecx, dword ptr [rdx + 0x3c8], ecx
00C92044 c0e803                         shr al, 3
00C92047 20c1                           and cl, al
00C92049 440fb6e9                       movzx r13d, cl
00C9204D 41c1e519                       shl r13d, 0x19
00C92051 e987fbffff                     jmp 0xc91bdd
00C92056 83fa20                         cmp edx, 0x20
00C92059 0f842a050000                   je 0xc92589
00C9205F c5fa101d7582fe08               vmovss xmm3, dword ptr [rip + 0x8fe8275]
00C92067 c4c10a59ce                     vmulss xmm1, xmm14, xmm14
00C9206C c56a5f250cc2fe08               vmaxss xmm12, xmm2, dword ptr [rip + 0x8fec20c]
00C92074 40b601                         mov sil, 1
00C92077 c745b000000000                 mov dword ptr [rbp - 0x50], 0
00C9207E e90efeffff                     jmp 0xc91e91
00C92083 c5fa10155182fe08               vmovss xmm2, dword ptr [rip + 0x8fe8251]
00C9208B 41f682cb0300000c               test byte ptr [r10 + 0x3cb], 0xc
00C92093 750f                           jne 0xc920a4
00C92095 410fbaa28000000017             bt dword ptr [r10 + 0x80], 0x17
00C9209E 7204                           jb 0xc920a4
00C920A0 c5f828d1                       vmovaps xmm2, xmm1
00C920A4 c5fa100d3082fe08               vmovss xmm1, dword ptr [rip + 0x8fe8230]
00C920AC c5ea59c0                       vmulss xmm0, xmm2, xmm0
00C920B0 c5f25dc0                       vminss xmm0, xmm1, xmm0
00C920B4 4181e4f8ffff00                 and r12d, 0xfffff8
00C920BB f7c118040802                   test ecx, 0x2080418
00C920C1 7518                           jne 0xc920db
00C920C3 a806                           test al, 6
00C920C5 488d35d478b00c                 lea rsi, [rip + 0xcb078d4]
00C920CC 488d3d8d8fb00c                 lea rdi, [rip + 0xcb08f8d]
00C920D3 480f44fe                       cmove rdi, rsi
00C920D7 c57a100f                       vmovss xmm9, dword ptr [rdi]
00C920DB 488bbdf0feffff                 mov rdi, qword ptr [rbp - 0x110]
00C920E2 0fb77590                       movzx esi, word ptr [rbp - 0x70]
00C920E6 c463791dc103                   vcvtps2ph xmm1, xmm8, 3
00C920EC 41c1e110                       shl r9d, 0x10
00C920F0 4509e5                         or r13d, r12d
00C920F3 8d147a                         lea edx, [rdx + rdi*2]
00C920F6 f6c108                         test cl, 8
00C920F9 7422                           je 0xc9211d
00C920FB 41f682cb03000010               test byte ptr [r10 + 0x3cb], 0x10
00C92103 7418                           je 0xc9211d
00C92105 a806                           test al, 6
00C92107 488d0d9678b00c                 lea rcx, [rip + 0xcb07896]
00C9210E 488d3d4f8fb00c                 lea rdi, [rip + 0xcb08f4f]
00C92115 480f44f9                       cmove rdi, rcx
00C92119 c57a100f                       vmovss xmm9, dword ptr [rdi]
00C9211D 4109f1                         or r9d, esi
00C92120 4109d5                         or r13d, edx
00C92123 41f6826803000001               test byte ptr [r10 + 0x368], 1
00C9212B c5f9c5c900                     vpextrw ecx, xmm1, 0
00C92130 7418                           je 0xc9214a
00C92132 a806                           test al, 6
00C92134 488d056d78b00c                 lea rax, [rip + 0xcb0786d]
00C9213B 488d15268fb00c                 lea rdx, [rip + 0xcb08f26]
00C92142 480f44d0                       cmove rdx, rax
00C92146 c57a100a                       vmovss xmm9, dword ptr [rdx]
00C9214A c4c17a5dc1                     vminss xmm0, xmm0, xmm9
00C9214F c5fa580d35a1fe08               vaddss xmm1, xmm0, dword ptr [rip + 0x8fea135]
00C92157 c5f8289510ffffff               vmovaps xmm2, xmmword ptr [rbp - 0xf0]
00C9215F 418bb234030000                 mov esi, dword ptr [r10 + 0x334]
00C92166 45898880000000                 mov dword ptr [r8 + 0x80], r9d
00C9216D c5f25d0d97a3fe08               vminss xmm1, xmm1, dword ptr [rip + 0x8fea397]
00C92175 c1e610                         shl esi, 0x10
00C92178 09ce                           or esi, ecx
00C9217A 4189b084000000                 mov dword ptr [r8 + 0x84], esi
00C92181 c5fa59c2                       vmulss xmm0, xmm0, xmm2
00C92185 c4e3791dc003                   vcvtps2ph xmm0, xmm0, 3
00C9218B c5f259ca                       vmulss xmm1, xmm1, xmm2
00C9218F c5f9c5c000                     vpextrw eax, xmm0, 0
00C92194 c4e3791dc803                   vcvtps2ph xmm0, xmm1, 3
00C9219A c5f97ec2                       vmovd edx, xmm0
00C9219E c5f9efc0                       vpxor xmm0, xmm0, xmm0
00C921A2 c1e210                         shl edx, 0x10
00C921A5 09c2                           or edx, eax
00C921A7 41899088000000                 mov dword ptr [r8 + 0x88], edx
00C921AE 4589a88c000000                 mov dword ptr [r8 + 0x8c], r13d
00C921B5 c4c17a7f80f0010000             vmovdqu xmmword ptr [r8 + 0x1f0], xmm0
00C921BE 41f682c203000004               test byte ptr [r10 + 0x3c2], 4
00C921C6 0f84a8000000                   je 0xc92274
00C921CC c4c1781082d0010000             vmovups xmm0, xmmword ptr [r10 + 0x1d0]
00C921D5 c4c178108ae0010000             vmovups xmm1, xmmword ptr [r10 + 0x1e0]
00C921DE c4e27918259d95fe08             vbroadcastss xmm4, dword ptr [rip + 0x8fe959d]
00C921E7 c4c178109210020000             vmovups xmm2, xmmword ptr [r10 + 0x210]
00C921F0 418b4324                       mov eax, dword ptr [r11 + 0x24]
00C921F4 83c002                         add eax, 2
00C921F7 c5f05cd8                       vsubps xmm3, xmm1, xmm0
00C921FB c5f058c0                       vaddps xmm0, xmm1, xmm0
00C921FF c5f859c4                       vmulps xmm0, xmm0, xmm4
00C92203 c5e059dc                       vmulps xmm3, xmm3, xmm4
00C92207 c4e27918c8                     vbroadcastss xmm1, xmm0
00C9220C c4c170598af0010000             vmulps xmm1, xmm1, xmmword ptr [r10 + 0x1f0]
00C92215 c5f8c6e055                     vshufps xmm4, xmm0, xmm0, 0x55
00C9221A c5f8c6c0aa                     vshufps xmm0, xmm0, xmm0, 0xaa
00C9221F c4c259b88a00020000             vfmadd231ps xmm1, xmm4, xmmword ptr [r10 + 0x200]
00C92228 c4e269bec8                     vfnmsub231ps xmm1, xmm2, xmm0
00C9222D c5e0c6c360                     vshufps xmm0, xmm3, xmm3, 0x60
00C92232 c4e36921d3b0                   vinsertps xmm2, xmm2, xmm3, 0xb0
00C92238 c4e3fd01c060                   vpermpd ymm0, ymm0, 0x60
00C9223E c4c37d0c82f001000077           vblendps ymm0, ymm0, ymmword ptr [r10 + 0x1f0], 0x77
00C92248 c4c17c1180c0010000             vmovups ymmword ptr [r8 + 0x1c0], ymm0
00C92251 c4c1781190e0010000             vmovups xmmword ptr [r8 + 0x1e0], xmm2
00C9225A c4c1781388f0010000             vmovlps qword ptr [r8 + 0x1f0], xmm1
00C92263 c4c3791788f801000002           vextractps dword ptr [r8 + 0x1f8], xmm1, 2
00C9226D 418980fc010000                 mov dword ptr [r8 + 0x1fc], eax
00C92274 4881c498010000                 add rsp, 0x198
00C9227B 5b                             pop rbx
00C9227C 415c                           pop r12
00C9227E 415d                           pop r13
00C92280 415e                           pop r14
00C92282 415f                           pop r15
00C92284 5d                             pop rbp
00C92285 c3                             ret
00C92286 c5e857d2                       vxorps xmm2, xmm2, xmm2
00C9228A c5f057c9                       vxorps xmm1, xmm1, xmm1
00C9228E c5e057db                       vxorps xmm3, xmm3, xmm3
00C92292 c5d857e4                       vxorps xmm4, xmm4, xmm4
00C92296 e9f0faffff                     jmp 0xc91d8b
00C9229B c5fa16e2                       vmovshdup xmm4, xmm2
00C9229F c5f82e253580fe08               vucomiss xmm4, dword ptr [rip + 0x8fe8035]
00C922A7 c5e9c6c201                     vshufpd xmm0, xmm2, xmm2, 1
00C922AC 0f87830c0000                   ja 0xc92f35
00C922B2 c5f82e052280fe08               vucomiss xmm0, dword ptr [rip + 0x8fe8022]
00C922BA 0f87750c0000                   ja 0xc92f35
00C922C0 c5d057ed                       vxorps xmm5, xmm5, xmm5
00C922C4 c5f82eea                       vucomiss xmm5, xmm2
00C922C8 0f87670c0000                   ja 0xc92f35
00C922CE c5f82eec                       vucomiss xmm5, xmm4
00C922D2 0f875d0c0000                   ja 0xc92f35
00C922D8 c5f82ee8                       vucomiss xmm5, xmm0
00C922DC 0f87530c0000                   ja 0xc92f35
00C922E2 c5f82e15f27ffe08               vucomiss xmm2, dword ptr [rip + 0x8fe7ff2]
00C922EA 0f87450c0000                   ja 0xc92f35
00C922F0 c5fa102d8c94fe08               vmovss xmm5, dword ptr [rip + 0x8fe948c]
00C922F8 c5f828f3                       vmovaps xmm6, xmm3
00C922FC 448b6dd4                       mov r13d, dword ptr [rbp - 0x2c]
00C92300 c4e261a9e5                     vfmadd213ss xmm4, xmm3, xmm5
00C92305 c4e261a9c5                     vfmadd213ss xmm0, xmm3, xmm5
00C9230A c4e269a9f5                     vfmadd213ss xmm6, xmm2, xmm5
00C9230F c5fa2cc4                       vcvttss2si eax, xmm4
00C92313 c5fa2cf0                       vcvttss2si esi, xmm0
00C92317 c5fa2cd6                       vcvttss2si edx, xmm6
00C9231B 25ff000000                     and eax, 0xff
00C92320 81e6ff000000                   and esi, 0xff
00C92326 81e2ff000000                   and edx, 0xff
00C9232C c1e008                         shl eax, 8
00C9232F c1e610                         shl esi, 0x10
00C92332 09d0                           or eax, edx
00C92334 09f0                           or eax, esi
00C92336 e93beeffff                     jmp 0xc91176
00C9233B 41ffc5                         inc r13d
00C9233E 0fbae112                       bt ecx, 0x12
00C92342 0f838e010000                   jae 0xc924d6
00C92348 c4c17b109650010000             vmovsd xmm2, qword ptr [r14 + 0x150]
00C92351 c4c17b108e58010000             vmovsd xmm1, qword ptr [r14 + 0x158]
00C9235A c4c17b109e60010000             vmovsd xmm3, qword ptr [r14 + 0x160]
00C92363 c4c17b10a668010000             vmovsd xmm4, qword ptr [r14 + 0x168]
00C9236C a810                           test al, 0x10
00C9236E 0f85410e0000                   jne 0xc931b5
00C92374 c5f828ea                       vmovaps xmm5, xmm2
00C92378 c5f828f1                       vmovaps xmm6, xmm1
00C9237C c4e34d18e401                   vinsertf128 ymm4, ymm6, xmm4, 1
00C92382 c4e35518db01                   vinsertf128 ymm3, ymm5, xmm3, 1
00C92388 c5e514dc                       vunpcklpd ymm3, ymm3, ymm4
00C9238C c5fc119b10010000               vmovups ymmword ptr [rbx + 0x110], ymm3
00C92394 c5e057db                       vxorps xmm3, xmm3, xmm3
00C92398 c5f82ed3                       vucomiss xmm2, xmm3
00C9239C 757e                           jne 0xc9241c
00C9239E 7a7c                           jp 0xc9241c
00C923A0 c5fa16d2                       vmovshdup xmm2, xmm2
00C923A4 c5f82ed3                       vucomiss xmm2, xmm3
00C923A8 7572                           jne 0xc9241c
00C923AA 7a70                           jp 0xc9241c
00C923AC c5e857d2                       vxorps xmm2, xmm2, xmm2
00C923B0 c5f82eca                       vucomiss xmm1, xmm2
00C923B4 7566                           jne 0xc9241c
00C923B6 7a64                           jp 0xc9241c
00C923B8 c5fa16c9                       vmovshdup xmm1, xmm1
00C923BC c5f2c2da04                     vcmpneqss xmm3, xmm1, xmm2
00C923C1 c5f97eda                       vmovd edx, xmm3
00C923C5 4129d5                         sub r13d, edx
00C923C8 c5f82eca                       vucomiss xmm1, xmm2
00C923CC 7551                           jne 0xc9241f
00C923CE 0f8b13e5ffff                   jnp 0xc908e7
00C923D4 eb49                           jmp 0xc9241f
00C923D6 c5e857d2                       vxorps xmm2, xmm2, xmm2
00C923DA c5f057c9                       vxorps xmm1, xmm1, xmm1
00C923DE c5e057db                       vxorps xmm3, xmm3, xmm3
00C923E2 c5d857e4                       vxorps xmm4, xmm4, xmm4
00C923E6 e964fbffff                     jmp 0xc91f4f
00C923EB 41f6467c08                     test byte ptr [r14 + 0x7c], 8
00C923F0 0f8502f0ffff                   jne 0xc913f8
00C923F6 c5fa1015caaefe08               vmovss xmm2, dword ptr [rip + 0x8feaeca]
00C923FE c4c1796ec7                     vmovd xmm0, r15d
00C92403 c4e27913c0                     vcvtph2ps xmm0, xmm0
00C92408 c5ea5fc0                       vmaxss xmm0, xmm2, xmm0
00C9240C c4e3791dc003                   vcvtps2ph xmm0, xmm0, 3
00C92412 c4c1797ec7                     vmovd r15d, xmm0
00C92417 e9dcefffff                     jmp 0xc913f8
00C9241C 41ffc5                         inc r13d
00C9241F 0fbae112                       bt ecx, 0x12
00C92423 0f83b5020000                   jae 0xc926de
00C92429 c4c17b109670010000             vmovsd xmm2, qword ptr [r14 + 0x170]
00C92432 c4c17b108e78010000             vmovsd xmm1, qword ptr [r14 + 0x178]
00C9243B c4c17b109e80010000             vmovsd xmm3, qword ptr [r14 + 0x180]
00C92444 c4c17b10a688010000             vmovsd xmm4, qword ptr [r14 + 0x188]
00C9244D a810                           test al, 0x10
00C9244F 0f850e0e0000                   jne 0xc93263
00C92455 c5f828ea                       vmovaps xmm5, xmm2
00C92459 c5f828f1                       vmovaps xmm6, xmm1
00C9245D c4e34d18e401                   vinsertf128 ymm4, ymm6, xmm4, 1
00C92463 c4e35518db01                   vinsertf128 ymm3, ymm5, xmm3, 1
00C92469 c5e514dc                       vunpcklpd ymm3, ymm3, ymm4
00C9246D c5fc119b30010000               vmovups ymmword ptr [rbx + 0x130], ymm3
00C92475 c5e057db                       vxorps xmm3, xmm3, xmm3
00C92479 c5f82ed3                       vucomiss xmm2, xmm3
00C9247D 0f85c0010000                   jne 0xc92643
00C92483 0f8aba010000                   jp 0xc92643
00C92489 c5fa16d2                       vmovshdup xmm2, xmm2
00C9248D c5f82ed3                       vucomiss xmm2, xmm3
00C92491 0f85ac010000                   jne 0xc92643
00C92497 0f8aa6010000                   jp 0xc92643
00C9249D c5e857d2                       vxorps xmm2, xmm2, xmm2
00C924A1 c5f82eca                       vucomiss xmm1, xmm2
00C924A5 0f8598010000                   jne 0xc92643
00C924AB 0f8a92010000                   jp 0xc92643
00C924B1 c5fa16c9                       vmovshdup xmm1, xmm1
00C924B5 c5f2c2da04                     vcmpneqss xmm3, xmm1, xmm2
00C924BA c5f97eda                       vmovd edx, xmm3
00C924BE 4129d5                         sub r13d, edx
00C924C1 c5f82eca                       vucomiss xmm1, xmm2
00C924C5 0f857b010000                   jne 0xc92646
00C924CB 0f8b16e4ffff                   jnp 0xc908e7
00C924D1 e970010000                     jmp 0xc92646
00C924D6 c5e857d2                       vxorps xmm2, xmm2, xmm2
00C924DA c5f057c9                       vxorps xmm1, xmm1, xmm1
00C924DE c5e057db                       vxorps xmm3, xmm3, xmm3
00C924E2 c5d857e4                       vxorps xmm4, xmm4, xmm4
00C924E6 e981feffff                     jmp 0xc9236c
00C924EB 418a8e60030000                 mov cl, byte ptr [r14 + 0x360]
00C924F2 84c9                           test cl, cl
00C924F4 0f85870d0000                   jne 0xc93281
00C924FA c4c17a10966c030000             vmovss xmm2, dword ptr [r14 + 0x36c]
00C92503 c4e27918d2                     vbroadcastss xmm2, xmm2
00C92508 c5f853da                       vrcpps xmm3, xmm2
00C9250C c4e261aad1                     vfmsub213ps xmm2, xmm3, xmm1
00C92511 c4e2619cd3                     vfnmadd132ps xmm2, xmm3, xmm3
00C92516 c5e057db                       vxorps xmm3, xmm3, xmm3
00C9251A c5e859d6                       vmulps xmm2, xmm2, xmm6
00C9251E c5e85fd3                       vmaxps xmm2, xmm2, xmm3
00C92522 c5e85dc9                       vminps xmm1, xmm2, xmm1
00C92526 c5fa1015ae7dfe08               vmovss xmm2, dword ptr [rip + 0x8fe7dae]
00C9252E c5e85cc9                       vsubps xmm1, xmm2, xmm1
00C92532 c5e816d1                       vmovlhps xmm2, xmm2, xmm1
00C92536 c5e8c6c902                     vshufps xmm1, xmm2, xmm1, 2
00C9253B c5f059c0                       vmulps xmm0, xmm1, xmm0
00C9253F e9a5e8ffff                     jmp 0xc90de9
00C92544 c4c1796e86b8030000             vmovd xmm0, dword ptr [r14 + 0x3b8]
00C9254D e933ecffff                     jmp 0xc91185
00C92552 c4c17a1096b4030000             vmovss xmm2, dword ptr [r14 + 0x3b4]
00C9255B e93eecffff                     jmp 0xc9119e
00C92560 c4417a1086a4030000             vmovss xmm8, dword ptr [r14 + 0x3a4]
00C92569 c4c1796ebea8030000             vmovd xmm7, dword ptr [r14 + 0x3a8]
00C92572 c4c1796eb6ac030000             vmovd xmm6, dword ptr [r14 + 0x3ac]
00C9257B c4c1796ea6b0030000             vmovd xmm4, dword ptr [r14 + 0x3b0]
00C92584 e9dbf8ffff                     jmp 0xc91e64
00C92589 c5fa10254b7dfe08               vmovss xmm4, dword ptr [rip + 0x8fe7d4b]
00C92591 c5f25fda                       vmaxss xmm3, xmm1, xmm2
00C92595 c5d057ed                       vxorps xmm5, xmm5, xmm5
00C92599 40b601                         mov sil, 1
00C9259C c745b0000000c0                 mov dword ptr [rbp - 0x50], 0xc0000000
00C925A3 c5e258db                       vaddss xmm3, xmm3, xmm3
00C925A7 8975d4                         mov dword ptr [rbp - 0x2c], esi
00C925AA 40b601                         mov sil, 1
00C925AD 8975b4                         mov dword ptr [rbp - 0x4c], esi
00C925B0 c5da5de3                       vminss xmm4, xmm4, xmm3
00C925B4 c5e2c2dd01                     vcmpltss xmm3, xmm3, xmm5
00C925B9 c5e055dc                       vandnps xmm3, xmm3, xmm4
00C925BD c5fa10256378fe08               vmovss xmm4, dword ptr [rip + 0x8fe7863]
00C925C5 c5f8299d40ffffff               vmovaps xmmword ptr [rbp - 0xc0], xmm3
00C925CD c5ea59d9                       vmulss xmm3, xmm2, xmm1
00C925D1 c5da5ee3                       vdivss xmm4, xmm4, xmm3
00C925D5 c5e2591d2b9ffe08               vmulss xmm3, xmm3, dword ptr [rip + 0x8fe9f2b]
00C925DD c5e251db                       vsqrtss xmm3, xmm3, xmm3
00C925E1 c5fa11a560ffffff               vmovss dword ptr [rbp - 0xa0], xmm4
00C925E9 c5fa10259391fe08               vmovss xmm4, dword ptr [rip + 0x8fe9193]
00C925F1 c57259f4                       vmulss xmm14, xmm1, xmm4
00C925F5 c56a59e4                       vmulss xmm12, xmm2, xmm4
00C925F9 c4c10a5fcc                     vmaxss xmm1, xmm14, xmm12
00C925FE c5fa114d90                     vmovss dword ptr [rbp - 0x70], xmm1
00C92603 c5f8299d30ffffff               vmovaps xmmword ptr [rbp - 0xd0], xmm3
00C9260B e942e5ffff                     jmp 0xc90b52
00C92610 663d0004                       cmp ax, 0x400
00C92614 0f83a5e7ffff                   jae 0xc90dbf
00C9261A e9b8e7ffff                     jmp 0xc90dd7
00C9261F 663d0004                       cmp ax, 0x400
00C92623 0f82c5f8ffff                   jb 0xc91eee
00C92629 31c9                           xor ecx, ecx
00C9262B c5e859c9                       vmulps xmm1, xmm2, xmm1
00C9262F e950e7ffff                     jmp 0xc90d84
00C92634 663d0004                       cmp ax, 0x400
00C92638 0f83abe6ffff                   jae 0xc90ce9
00C9263E e9c7e6ffff                     jmp 0xc90d0a
00C92643 41ffc5                         inc r13d
00C92646 0fbae112                       bt ecx, 0x12
00C9264A 0f8335010000                   jae 0xc92785
00C92650 c4c17b109690010000             vmovsd xmm2, qword ptr [r14 + 0x190]
00C92659 c4c17b108e98010000             vmovsd xmm1, qword ptr [r14 + 0x198]
00C92662 c4c17b109ea0010000             vmovsd xmm3, qword ptr [r14 + 0x1a0]
00C9266B c4c17b10a6a8010000             vmovsd xmm4, qword ptr [r14 + 0x1a8]
00C92674 a810                           test al, 0x10
00C92676 0f85110c0000                   jne 0xc9328d
00C9267C c5f828ea                       vmovaps xmm5, xmm2
00C92680 c5f828f1                       vmovaps xmm6, xmm1
00C92684 c4e34d18e401                   vinsertf128 ymm4, ymm6, xmm4, 1
00C9268A c4e35518db01                   vinsertf128 ymm3, ymm5, xmm3, 1
00C92690 c5e514dc                       vunpcklpd ymm3, ymm3, ymm4
00C92694 c5fc119b50010000               vmovups ymmword ptr [rbx + 0x150], ymm3
00C9269C c5e057db                       vxorps xmm3, xmm3, xmm3
00C926A0 c5f82ed3                       vucomiss xmm2, xmm3
00C926A4 754d                           jne 0xc926f3
00C926A6 7a4b                           jp 0xc926f3
00C926A8 c5fa16d2                       vmovshdup xmm2, xmm2
00C926AC c5f82ed3                       vucomiss xmm2, xmm3
00C926B0 7541                           jne 0xc926f3
00C926B2 7a3f                           jp 0xc926f3
00C926B4 c5e857d2                       vxorps xmm2, xmm2, xmm2
00C926B8 c5f82eca                       vucomiss xmm1, xmm2
00C926BC 7535                           jne 0xc926f3
00C926BE 7a33                           jp 0xc926f3
00C926C0 c5fa16c9                       vmovshdup xmm1, xmm1
00C926C4 c5f2c2da04                     vcmpneqss xmm3, xmm1, xmm2
00C926C9 c5f97eda                       vmovd edx, xmm3
00C926CD 4129d5                         sub r13d, edx
00C926D0 c5f82eca                       vucomiss xmm1, xmm2
00C926D4 7520                           jne 0xc926f6
00C926D6 0f8b0be2ffff                   jnp 0xc908e7
00C926DC eb18                           jmp 0xc926f6
00C926DE c5e857d2                       vxorps xmm2, xmm2, xmm2
00C926E2 c5f057c9                       vxorps xmm1, xmm1, xmm1
00C926E6 c5e057db                       vxorps xmm3, xmm3, xmm3
00C926EA c5d857e4                       vxorps xmm4, xmm4, xmm4
00C926EE e95afdffff                     jmp 0xc9244d
00C926F3 41ffc5                         inc r13d
00C926F6 0fbae112                       bt ecx, 0x12
00C926FA 0f83a2000000                   jae 0xc927a2
00C92700 c4c17b1096b0010000             vmovsd xmm2, qword ptr [r14 + 0x1b0]
00C92709 c4c17b108eb8010000             vmovsd xmm1, qword ptr [r14 + 0x1b8]
00C92712 c4c17b109ec0010000             vmovsd xmm3, qword ptr [r14 + 0x1c0]
00C9271B c4c17b10a6c8010000             vmovsd xmm4, qword ptr [r14 + 0x1c8]
00C92724 a810                           test al, 0x10
00C92726 0f859e0b0000                   jne 0xc932ca
00C9272C c5f828ea                       vmovaps xmm5, xmm2
00C92730 c5f828f1                       vmovaps xmm6, xmm1
00C92734 c4e34d18e401                   vinsertf128 ymm4, ymm6, xmm4, 1
00C9273A c4e35518db01                   vinsertf128 ymm3, ymm5, xmm3, 1
00C92740 c5e514dc                       vunpcklpd ymm3, ymm3, ymm4
00C92744 c5fc119b70010000               vmovups ymmword ptr [rbx + 0x170], ymm3
00C9274C c5e057db                       vxorps xmm3, xmm3, xmm3
00C92750 c5f82ed3                       vucomiss xmm2, xmm3
00C92754 7544                           jne 0xc9279a
00C92756 7a42                           jp 0xc9279a
00C92758 c5fa16d2                       vmovshdup xmm2, xmm2
00C9275C c5f82ed3                       vucomiss xmm2, xmm3
00C92760 7538                           jne 0xc9279a
00C92762 7a36                           jp 0xc9279a
00C92764 c5e857d2                       vxorps xmm2, xmm2, xmm2
00C92768 c5f82eca                       vucomiss xmm1, xmm2
00C9276C 752c                           jne 0xc9279a
00C9276E 7a2a                           jp 0xc9279a
00C92770 c5fa16c9                       vmovshdup xmm1, xmm1
00C92774 c5f2c2ca04                     vcmpneqss xmm1, xmm1, xmm2
00C92779 c5f97eca                       vmovd edx, xmm1
00C9277D 4129d5                         sub r13d, edx
00C92780 e962e1ffff                     jmp 0xc908e7
00C92785 c5e857d2                       vxorps xmm2, xmm2, xmm2
00C92789 c5f057c9                       vxorps xmm1, xmm1, xmm1
00C9278D c5e057db                       vxorps xmm3, xmm3, xmm3
00C92791 c5d857e4                       vxorps xmm4, xmm4, xmm4
00C92795 e9dafeffff                     jmp 0xc92674
00C9279A 41ffc5                         inc r13d
00C9279D e945e1ffff                     jmp 0xc908e7
00C927A2 c5e857d2                       vxorps xmm2, xmm2, xmm2
00C927A6 c5f057c9                       vxorps xmm1, xmm1, xmm1
00C927AA c5e057db                       vxorps xmm3, xmm3, xmm3
00C927AE c5d857e4                       vxorps xmm4, xmm4, xmm4
00C927B2 e96dffffff                     jmp 0xc92724
00C927B7 c5fa1010                       vmovss xmm2, dword ptr [rax]
00C927BB e93ee0ffff                     jmp 0xc907fe
00C927C0 c4417a105e40                   vmovss xmm11, dword ptr [r14 + 0x40]
00C927C6 418b4e7c                       mov ecx, dword ptr [r14 + 0x7c]
00C927CA 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C927CE c57829d9                       vmovaps xmm1, xmm11
00C927D2 e939e0ffff                     jmp 0xc90810
00C927D7 83fa02                         cmp edx, 2
00C927DA 0f8522060000                   jne 0xc92e02
00C927E0 c57a107590                     vmovss xmm14, dword ptr [rbp - 0x70]
00C927E5 c56a5f2593bafe08               vmaxss xmm12, xmm2, dword ptr [rip + 0x8feba93]
00C927ED c5e857d2                       vxorps xmm2, xmm2, xmm2
00C927F1 c5925dcb                       vminss xmm1, xmm13, xmm3
00C927F5 c5e2c2d201                     vcmpltss xmm2, xmm3, xmm2
00C927FA c745b000000040                 mov dword ptr [rbp - 0x50], 0x40000000
00C92801 c745d400000000                 mov dword ptr [rbp - 0x2c], 0
00C92808 c5e855c9                       vandnps xmm1, xmm2, xmm1
00C9280C c5f8298d40ffffff               vmovaps xmmword ptr [rbp - 0xc0], xmm1
00C92814 c4c10a59ce                     vmulss xmm1, xmm14, xmm14
00C92819 c5925ec9                       vdivss xmm1, xmm13, xmm1
00C9281D c5fa118d60ffffff               vmovss dword ptr [rbp - 0xa0], xmm1
00C92825 c745b400000000                 mov dword ptr [rbp - 0x4c], 0
00C9282C c57829b530ffffff               vmovaps xmmword ptr [rbp - 0xd0], xmm14
00C92834 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C92838 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C9283C 4c8b75b8                       mov r14, qword ptr [rbp - 0x48]
00C92840 e90de3ffff                     jmp 0xc90b52
00C92845 c5f82e2d8f7afe08               vucomiss xmm5, dword ptr [rip + 0x8fe7a8f]
00C9284D 0f87950a0000                   ja 0xc932e8
00C92853 c5c857f6                       vxorps xmm6, xmm6, xmm6
00C92857 c5f82ef5                       vucomiss xmm6, xmm5
00C9285B 0f87910a0000                   ja 0xc932f2
00C92861 c5fa1035a7a5fe08               vmovss xmm6, dword ptr [rip + 0x8fea5a7]
00C92869 c4e251a935128ffe08             vfmadd213ss xmm6, xmm5, dword ptr [rip + 0x8fe8f12]
00C92872 c5fa2cce                       vcvttss2si ecx, xmm6
00C92876 c1e118                         shl ecx, 0x18
00C92879 c57828a570ffffff               vmovaps xmm12, xmmword ptr [rbp - 0x90]
00C92881 c578287580                     vmovaps xmm14, xmmword ptr [rbp - 0x80]
00C92886 c578287da0                     vmovaps xmm15, xmmword ptr [rbp - 0x60]
00C9288B 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C9288F 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C92893 4c8b75b8                       mov r14, qword ptr [rbp - 0x48]
00C92897 e922e8ffff                     jmp 0xc910be
00C9289C c5f82e05387afe08               vucomiss xmm0, dword ptr [rip + 0x8fe7a38]
00C928A4 0f874f0a0000                   ja 0xc932f9
00C928AA c5e1efdb                       vpxor xmm3, xmm3, xmm3
00C928AE c5f82ed8                       vucomiss xmm3, xmm0
00C928B2 0f874b0a0000                   ja 0xc93303
00C928B8 c5fa101d50a5fe08               vmovss xmm3, dword ptr [rip + 0x8fea550]
00C928C0 c4e279a91dbb8efe08             vfmadd213ss xmm3, xmm0, dword ptr [rip + 0x8fe8ebb]
00C928C9 c5fa2cfb                       vcvttss2si edi, xmm3
00C928CD 400fb6ff                       movzx edi, dil
00C928D1 c1e710                         shl edi, 0x10
00C928D4 09f7                           or edi, esi
00C928D6 41c1e518                       shl r13d, 0x18
00C928DA 4109fd                         or r13d, edi
00C928DD 488b7dc0                       mov rdi, qword ptr [rbp - 0x40]
00C928E1 0fbae01e                       bt eax, 0x1e
00C928E5 894f30                         mov dword ptr [rdi + 0x30], ecx
00C928E8 488b4db8                       mov rcx, qword ptr [rbp - 0x48]
00C928EC 895734                         mov dword ptr [rdi + 0x34], edx
00C928EF c5fa116738                     vmovss dword ptr [rdi + 0x38], xmm4
00C928F4 44896f3c                       mov dword ptr [rdi + 0x3c], r13d
00C928F8 c5fa104174                     vmovss xmm0, dword ptr [rcx + 0x74]
00C928FD c4e3791dc003                   vcvtps2ph xmm0, xmm0, 3
00C92903 c5f97ec1                       vmovd ecx, xmm0
00C92907 0f8259070000                   jb 0xc93066
00C9290D 31c0                           xor eax, eax
00C9290F c57828a570ffffff               vmovaps xmm12, xmmword ptr [rbp - 0x90]
00C92917 c578287580                     vmovaps xmm14, xmmword ptr [rbp - 0x80]
00C9291C c578287da0                     vmovaps xmm15, xmmword ptr [rbp - 0x60]
00C92921 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C92925 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C92929 448b6dd4                       mov r13d, dword ptr [rbp - 0x2c]
00C9292D 8b55b4                         mov edx, dword ptr [rbp - 0x4c]
00C92930 4c8b75b8                       mov r14, qword ptr [rbp - 0x48]
00C92934 e940e8ffff                     jmp 0xc91179
00C92939 c5f82e3d9b79fe08               vucomiss xmm7, dword ptr [rip + 0x8fe799b]
00C92941 0f87c3090000                   ja 0xc9330a
00C92947 c4413857c0                     vxorps xmm8, xmm8, xmm8
00C9294C c5782ec7                       vucomiss xmm8, xmm7
00C92950 0f87be090000                   ja 0xc93314
00C92956 c57a1005b2a4fe08               vmovss xmm8, dword ptr [rip + 0x8fea4b2]
00C9295E c46241a9051d8efe08             vfmadd213ss xmm8, xmm7, dword ptr [rip + 0x8fe8e1d]
00C92967 c4c17a2cf0                     vcvttss2si esi, xmm8
00C9296C c1e618                         shl esi, 0x18
00C9296F c57828a570ffffff               vmovaps xmm12, xmmword ptr [rbp - 0x90]
00C92977 c578287580                     vmovaps xmm14, xmmword ptr [rbp - 0x80]
00C9297C 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C92980 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C92984 448b6dd4                       mov r13d, dword ptr [rbp - 0x2c]
00C92988 4c8b75b8                       mov r14, qword ptr [rbp - 0x48]
00C9298C e9fbe8ffff                     jmp 0xc9128c
00C92991 c5f82e054379fe08               vucomiss xmm0, dword ptr [rip + 0x8fe7943]
00C92999 0f877c090000                   ja 0xc9331b
00C9299F c5e1efdb                       vpxor xmm3, xmm3, xmm3
00C929A3 c5f82ed8                       vucomiss xmm3, xmm0
00C929A7 0f8778090000                   ja 0xc93325
00C929AD c5fa101d5ba4fe08               vmovss xmm3, dword ptr [rip + 0x8fea45b]
00C929B5 c4e279a91dc68dfe08             vfmadd213ss xmm3, xmm0, dword ptr [rip + 0x8fe8dc6]
00C929BE c5fa2cfb                       vcvttss2si edi, xmm3
00C929C2 c1e718                         shl edi, 0x18
00C929C5 c5fa10250f79fe08               vmovss xmm4, dword ptr [rip + 0x8fe790f]
00C929CD 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C929D1 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C929D5 448b6dd4                       mov r13d, dword ptr [rbp - 0x2c]
00C929D9 4c8b75b8                       mov r14, qword ptr [rbp - 0x48]
00C929DD e92ce9ffff                     jmp 0xc9130e
00C929E2 c5f82e05f278fe08               vucomiss xmm0, dword ptr [rip + 0x8fe78f2]
00C929EA 0f873c090000                   ja 0xc9332c
00C929F0 c5e9efd2                       vpxor xmm2, xmm2, xmm2
00C929F4 c5f82ed0                       vucomiss xmm2, xmm0
00C929F8 0f8739090000                   ja 0xc93337
00C929FE c5fa10150aa4fe08               vmovss xmm2, dword ptr [rip + 0x8fea40a]
00C92A06 c4e279a915758dfe08             vfmadd213ss xmm2, xmm0, dword ptr [rip + 0x8fe8d75]
00C92A0F c57a2cc2                       vcvttss2si r8d, xmm2
00C92A13 450fb6c0                       movzx r8d, r8b
00C92A17 41c1e009                       shl r8d, 9
00C92A1B c5fa1025b978fe08               vmovss xmm4, dword ptr [rip + 0x8fe78b9]
00C92A23 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C92A27 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C92A2B 448b6dd4                       mov r13d, dword ptr [rbp - 0x2c]
00C92A2F 4c8b75b8                       mov r14, qword ptr [rbp - 0x48]
00C92A33 e95be9ffff                     jmp 0xc91393
00C92A38 c5f82e1d9c78fe08               vucomiss xmm3, dword ptr [rip + 0x8fe789c]
00C92A40 0f87f9080000                   ja 0xc9333f
00C92A46 c5f9efc0                       vpxor xmm0, xmm0, xmm0
00C92A4A c5f82ec3                       vucomiss xmm0, xmm3
00C92A4E c5f828cb                       vmovaps xmm1, xmm3
00C92A52 0f87f1080000                   ja 0xc93349
00C92A58 c5fa1005b0a3fe08               vmovss xmm0, dword ptr [rip + 0x8fea3b0]
00C92A60 c4e271a9051b8dfe08             vfmadd213ss xmm0, xmm1, dword ptr [rip + 0x8fe8d1b]
00C92A69 c5fa2cc8                       vcvttss2si ecx, xmm0
00C92A6D c1e118                         shl ecx, 0x18
00C92A70 488b55c8                       mov rdx, qword ptr [rbp - 0x38]
00C92A74 4c8b55b8                       mov r10, qword ptr [rbp - 0x48]
00C92A78 410fb7ff                       movzx edi, r15w
00C92A7C 41b9ffff1f00                   mov r9d, 0x1fffff
00C92A82 0fb6722f                       movzx esi, byte ptr [rdx + 0x2f]
00C92A86 45238a90020000                 and r9d, dword ptr [r10 + 0x290]
00C92A8D 410fb79472bc030000             movzx edx, word ptr [r10 + rsi*2 + 0x3bc]
00C92A96 c1e210                         shl edx, 0x10
00C92A99 09fa                           or edx, edi
00C92A9B 418b7a7c                       mov edi, dword ptr [r10 + 0x7c]
00C92A9F 4189f8                         mov r8d, edi
00C92AA2 4183e040                       and r8d, 0x40
00C92AA6 41c1e00f                       shl r8d, 0xf
00C92AAA 41f682c203000080               test byte ptr [r10 + 0x3c2], 0x80
00C92AB2 41ba00002000                   mov r10d, 0x200000
00C92AB8 450f44d0                       cmove r10d, r8d
00C92ABC 4189f8                         mov r8d, edi
00C92ABF 41c1e804                       shr r8d, 4
00C92AC3 4181e000004000                 and r8d, 0x400000
00C92ACA 4509c8                         or r8d, r9d
00C92ACD 4509d0                         or r8d, r10d
00C92AD0 f7c708040004                   test edi, 0x4000408
00C92AD6 0f85f9020000                   jne 0xc92dd5
00C92ADC c5f8288520ffffff               vmovaps xmm0, xmmword ptr [rbp - 0xe0]
00C92AE4 c5fa1025f077fe08               vmovss xmm4, dword ptr [rip + 0x8fe77f0]
00C92AEC 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C92AF0 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C92AF4 448b6dd4                       mov r13d, dword ptr [rbp - 0x2c]
00C92AF8 4c8b75b8                       mov r14, qword ptr [rbp - 0x48]
00C92AFC e97eeaffff                     jmp 0xc9157f
00C92B01 c4627958051693fe08             vpbroadcastd xmm8, dword ptr [rip + 0x8fe9316]
00C92B0A c5b9eff1                       vpxor xmm6, xmm8, xmm1
00C92B0E c5b9effa                       vpxor xmm7, xmm8, xmm2
00C92B12 c5b9efdb                       vpxor xmm3, xmm8, xmm3
00C92B16 c5b857e4                       vxorps xmm4, xmm8, xmm4
00C92B1A e989ddffff                     jmp 0xc908a8
00C92B1F c57829e8                       vmovaps xmm0, xmm13
00C92B23 e9fee2ffff                     jmp 0xc90e26
00C92B28 31d2                           xor edx, edx
00C92B2A e9e7e8ffff                     jmp 0xc91416
00C92B2F c5f828c8                       vmovaps xmm1, xmm0
00C92B33 e9c4eaffff                     jmp 0xc915fc
00C92B38 c5e857d2                       vxorps xmm2, xmm2, xmm2
00C92B3C e923ebffff                     jmp 0xc91664
00C92B41 c578298500ffffff               vmovaps xmmword ptr [rbp - 0x100], xmm8
00C92B49 c5f829b540feffff               vmovaps xmmword ptr [rbp - 0x1c0], xmm6
00C92B51 c5f8298d50feffff               vmovaps xmmword ptr [rbp - 0x1b0], xmm1
00C92B59 c5f8299d60feffff               vmovaps xmmword ptr [rbp - 0x1a0], xmm3
00C92B61 c5f8299570feffff               vmovaps xmmword ptr [rbp - 0x190], xmm2
00C92B69 c5f829a580feffff               vmovaps xmmword ptr [rbp - 0x180], xmm4
00C92B71 e88ad436ff                     call 0
00C92B76 c5f828a580feffff               vmovaps xmm4, xmmword ptr [rbp - 0x180]
00C92B7E c5f8289570feffff               vmovaps xmm2, xmmword ptr [rbp - 0x190]
00C92B86 c5f8289d60feffff               vmovaps xmm3, xmmword ptr [rbp - 0x1a0]
00C92B8E c5f8288d50feffff               vmovaps xmm1, xmmword ptr [rbp - 0x1b0]
00C92B96 c5f828b540feffff               vmovaps xmm6, xmmword ptr [rbp - 0x1c0]
00C92B9E c578288500ffffff               vmovaps xmm8, xmmword ptr [rbp - 0x100]
00C92BA6 c578288de0feffff               vmovaps xmm9, xmmword ptr [rbp - 0x120]
00C92BAE c5782895d0feffff               vmovaps xmm10, xmmword ptr [rbp - 0x130]
00C92BB6 c5796fbdb0feffff               vmovdqa xmm15, xmmword ptr [rbp - 0x150]
00C92BBE c578287580                     vmovaps xmm14, xmmword ptr [rbp - 0x80]
00C92BC3 c57a102d1177fe08               vmovss xmm13, dword ptr [rip + 0x8fe7711]
00C92BCB c57828a570ffffff               vmovaps xmm12, xmmword ptr [rbp - 0x90]
00C92BD3 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C92BD7 e949e1ffff                     jmp 0xc90d25
00C92BDC 41f6467f02                     test byte ptr [r14 + 0x7f], 2
00C92BE1 0f8580e1ffff                   jne 0xc90d67
00C92BE7 410fb78e48030000               movzx ecx, word ptr [r14 + 0x348]
00C92BEF 410fb7864a030000               movzx eax, word ptr [r14 + 0x34a]
00C92BF7 c5e859c9                       vmulps xmm1, xmm2, xmm1
00C92BFB c1e90f                         shr ecx, 0xf
00C92BFE e981e1ffff                     jmp 0xc90d84
00C92C03 40f6c708                       test dil, 8
00C92C07 0f84a5e9ffff                   je 0xc915b2
00C92C0D 4589c1                         mov r9d, r8d
00C92C10 e99de9ffff                     jmp 0xc915b2
00C92C15 c5f8296d90                     vmovaps xmmword ptr [rbp - 0x70], xmm5
00C92C1A c5782945a0                     vmovaps xmmword ptr [rbp - 0x60], xmm8
00C92C1F c5f8299d60ffffff               vmovaps xmmword ptr [rbp - 0xa0], xmm3
00C92C27 e8d4d336ff                     call 0
00C92C2C 64488b042500000000             mov rax, qword ptr fs:[0]
00C92C35 c5f8289d60ffffff               vmovaps xmm3, xmmword ptr [rbp - 0xa0]
00C92C3D c5782845a0                     vmovaps xmm8, xmmword ptr [rbp - 0x60]
00C92C42 c5f8286d90                     vmovaps xmm5, xmmword ptr [rbp - 0x70]
00C92C47 c5fa10258d76fe08               vmovss xmm4, dword ptr [rip + 0x8fe768d]
00C92C4F c578289d50ffffff               vmovaps xmm11, xmmword ptr [rbp - 0xb0]
00C92C57 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C92C5B f68010ffffff06                 test byte ptr [rax - 0xf0], 6
00C92C62 0f85f8e7ffff                   jne 0xc91460
00C92C68 e893d336ff                     call 0
00C92C6D 64488b042500000000             mov rax, qword ptr fs:[0]
00C92C76 c5f8289d60ffffff               vmovaps xmm3, xmmword ptr [rbp - 0xa0]
00C92C7E c5782845a0                     vmovaps xmm8, xmmword ptr [rbp - 0x60]
00C92C83 c5f8286d90                     vmovaps xmm5, xmmword ptr [rbp - 0x70]
00C92C88 c5fa10254c76fe08               vmovss xmm4, dword ptr [rip + 0x8fe764c]
00C92C90 c578289d50ffffff               vmovaps xmm11, xmmword ptr [rbp - 0xb0]
00C92C98 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C92C9C 8b8010ffffff                   mov eax, dword ptr [rax - 0xf0]
00C92CA2 e9b0e7ffff                     jmp 0xc91457
00C92CA7 bf05000000                     mov edi, 5
00C92CAC 4989d0                         mov r8, rdx
00C92CAF e9f0e7ffff                     jmp 0xc914a4
00C92CB4 41b001                         mov r8b, 1
00C92CB7 e900e8ffff                     jmp 0xc914bc
00C92CBC bf80010000                     mov edi, 0x180
00C92CC1 41237e7c                       and edi, dword ptr [r14 + 0x7c]
00C92CC5 c5f828f3                       vmovaps xmm6, xmm3
00C92CC9 c57829c2                       vmovaps xmm2, xmm8
00C92CCD c5f828cd                       vmovaps xmm1, xmm5
00C92CD1 c57829d8                       vmovaps xmm0, xmm11
00C92CD5 81ff00010000                   cmp edi, 0x100
00C92CDB 0f84f5010000                   je 0xc92ed6
00C92CE1 c5fa1025f375fe08               vmovss xmm4, dword ptr [rip + 0x8fe75f3]
00C92CE9 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C92CED 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C92CF1 448b6dd4                       mov r13d, dword ptr [rbp - 0x2c]
00C92CF5 4c8b75b8                       mov r14, qword ptr [rbp - 0x48]
00C92CF9 c57828d8                       vmovaps xmm11, xmm0
00C92CFD c5f828e9                       vmovaps xmm5, xmm1
00C92D01 c57828c2                       vmovaps xmm8, xmm2
00C92D05 c5f828de                       vmovaps xmm3, xmm6
00C92D09 81ff80000000                   cmp edi, 0x80
00C92D0F 0f85b6e7ffff                   jne 0xc914cb
00C92D15 488b4110                       mov rax, qword ptr [rcx + 0x10]
00C92D19 e9bc010000                     jmp 0xc92eda
00C92D1E c5fa1025b675fe08               vmovss xmm4, dword ptr [rip + 0x8fe75b6]
00C92D26 4c8d056342a20d                 lea r8, [rip + 0xda24263]
00C92D2D 4d8b8e40030000                 mov r9, qword ptr [r14 + 0x340]
00C92D34 448b6dd4                       mov r13d, dword ptr [rbp - 0x2c]
00C92D38 4c8b75b8                       mov r14, qword ptr [rbp - 0x48]
00C92D3C 48c1e703                       shl rdi, 3
00C92D40 4c8d15c94a1e0b                 lea r10, [rip + 0xb1e4ac9]
00C92D47 4a633406                       movsxd rsi, dword ptr [rsi + r8]
00C92D4B 4531c0                         xor r8d, r8d
00C92D4E 48c1e602                       shl rsi, 2
00C92D52 4f3b4c4208                     cmp r9, qword ptr [r10 + r8*2 + 8]
00C92D57 7547                           jne 0xc92da0
00C92D59 4e8d1c46                       lea r11, [rsi + r8*2]
00C92D5D 43833c1a00                     cmp dword ptr [r10 + r11], 0
00C92D62 743c                           je 0xc92da0
00C92D64 4a8b440118                     mov rax, qword ptr [rcx + r8 + 0x18]
00C92D69 448b1d88136f0d                 mov r11d, dword ptr [rip + 0xd6f1388]
00C92D70 488b4018                       mov rax, qword ptr [rax + 0x18]
00C92D74 41c1e305                       shl r11d, 5
00C92D78 4901d3                         add r11, rdx
00C92D7B 4839d0                         cmp rax, rdx
00C92D7E 0f92c3                         setb bl
00C92D81 4c39d8                         cmp rax, r11
00C92D84 410f97c3                       seta r11b
00C92D88 4108db                         or r11b, bl
00C92D8B 4889d3                         mov rbx, rdx
00C92D8E 0f85bd020000                   jne 0xc93051
00C92D94 4829d8                         sub rax, rbx
00C92D97 4180f305                       xor r11b, 5
00C92D9B c4e2a3f7c0                     shrx rax, rax, r11
00C92DA0 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C92DA4 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C92DA8 4983c008                       add r8, 8
00C92DAC 4c39c7                         cmp rdi, r8
00C92DAF 75a1                           jne 0xc92d52
00C92DB1 e923e7ffff                     jmp 0xc914d9
00C92DB6 c5f96f85b0feffff               vmovdqa xmm0, xmmword ptr [rbp - 0x150]
00C92DBE c5f96f8df0feffff               vmovdqa xmm1, xmmword ptr [rbp - 0x110]
00C92DC6 c5f97e4590                     vmovd dword ptr [rbp - 0x70], xmm0
00C92DCB c4c1797ec9                     vmovd r9d, xmm1
00C92DD0 e90cedffff                     jmp 0xc91ae1
00C92DD5 4c8b75b8                       mov r14, qword ptr [rbp - 0x48]
00C92DD9 c5f8288520ffffff               vmovaps xmm0, xmmword ptr [rbp - 0xe0]
00C92DE1 c5fa1025f374fe08               vmovss xmm4, dword ptr [rip + 0x8fe74f3]
00C92DE9 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C92DED 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C92DF1 448b6dd4                       mov r13d, dword ptr [rbp - 0x2c]
00C92DF5 450fb68e68030000               movzx r9d, byte ptr [r14 + 0x368]
00C92DFD e922f0ffff                     jmp 0xc91e24
00C92E02 83fa04                         cmp edx, 4
00C92E05 0f85f7010000                   jne 0xc93002
00C92E0B c57a107590                     vmovss xmm14, dword ptr [rbp - 0x70]
00C92E10 c56a5f2568b4fe08               vmaxss xmm12, xmm2, dword ptr [rip + 0x8feb468]
00C92E18 40b601                         mov sil, 1
00C92E1B c745b000000080                 mov dword ptr [rbp - 0x50], 0x80000000
00C92E22 8975d4                         mov dword ptr [rbp - 0x2c], esi
00C92E25 c4c10a59ce                     vmulss xmm1, xmm14, xmm14
00C92E2A c5925ec9                       vdivss xmm1, xmm13, xmm1
00C92E2E c5fa118d60ffffff               vmovss dword ptr [rbp - 0xa0], xmm1
00C92E36 c5f057c9                       vxorps xmm1, xmm1, xmm1
00C92E3A c5f8298d40ffffff               vmovaps xmmword ptr [rbp - 0xc0], xmm1
00C92E42 e9def9ffff                     jmp 0xc92825
00C92E47 664183be4803000000             cmp word ptr [r14 + 0x348], 0
00C92E50 0f8924030000                   jns 0xc9317a
00C92E56 803ddfd8750a01                 cmp byte ptr [rip + 0xa75d8df], 1
00C92E5D 0f843fe7ffff                   je 0xc915a2
00C92E63 e9a5fdffff                     jmp 0xc92c0d
00C92E68 c4e279183daf8ffe08             vbroadcastss xmm7, dword ptr [rip + 0x8fe8faf]
00C92E71 c5e857ef                       vxorps xmm5, xmm2, xmm7
00C92E75 c5f057f7                       vxorps xmm6, xmm1, xmm7
00C92E79 c5e1efdf                       vpxor xmm3, xmm3, xmm7
00C92E7D c5d9efe7                       vpxor xmm4, xmm4, xmm7
00C92E81 e973eeffff                     jmp 0xc91cf9
00C92E86 c4c17a109670030000             vmovss xmm2, dword ptr [r14 + 0x370]
00C92E8F c5fa101d7976fe08               vmovss xmm3, dword ptr [rip + 0x8fe7679]
00C92E97 c4e269a91de07ffe08             vfmadd213ss xmm3, xmm2, dword ptr [rip + 0x8fe7fe0]
00C92EA0 c5fa10153474fe08               vmovss xmm2, dword ptr [rip + 0x8fe7434]
00C92EA8 c5d057ed                       vxorps xmm5, xmm5, xmm5
00C92EAC c5ea5de3                       vminss xmm4, xmm2, xmm3
00C92EB0 c5e2c2dd01                     vcmpltss xmm3, xmm3, xmm5
00C92EB5 c5ea5ce4                       vsubss xmm4, xmm2, xmm4
00C92EB9 c4e3594ada30                   vblendvps xmm3, xmm4, xmm2, xmm3
00C92EBF c5e814e3                       vunpcklps xmm4, xmm2, xmm3
00C92EC3 c5d816db                       vmovlhps xmm3, xmm4, xmm3
00C92EC7 c4e36121d230                   vinsertps xmm2, xmm3, xmm2, 0x30
00C92ECD c5e859c0                       vmulps xmm0, xmm2, xmm0
00C92ED1 e901dfffff                     jmp 0xc90dd7
00C92ED6 488b4108                       mov rax, qword ptr [rcx + 8]
00C92EDA 488b4018                       mov rax, qword ptr [rax + 0x18]
00C92EDE 4889c7                         mov rdi, rax
00C92EE1 4829d7                         sub rdi, rdx
00C92EE4 7217                           jb 0xc92efd
00C92EE6 448b050b126f0d                 mov r8d, dword ptr [rip + 0xd6f120b]
00C92EED 41c1e005                       shl r8d, 5
00C92EF1 4901d0                         add r8, rdx
00C92EF4 4c39c0                         cmp rax, r8
00C92EF7 0f8648010000                   jbe 0xc93045
00C92EFD 482b059ce2af0d                 sub rax, qword ptr [rip + 0xdafe29c]
00C92F04 48c1e804                       shr rax, 4
00C92F08 c5fa1025cc73fe08               vmovss xmm4, dword ptr [rip + 0x8fe73cc]
00C92F10 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C92F14 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C92F18 448b6dd4                       mov r13d, dword ptr [rbp - 0x2c]
00C92F1C 4c8b75b8                       mov r14, qword ptr [rbp - 0x48]
00C92F20 c57828d8                       vmovaps xmm11, xmm0
00C92F24 c5f828e9                       vmovaps xmm5, xmm1
00C92F28 c57828c2                       vmovaps xmm8, xmm2
00C92F2C c5f828de                       vmovaps xmm3, xmm6
00C92F30 e996e5ffff                     jmp 0xc914cb
00C92F35 c5f82e159f73fe08               vucomiss xmm2, dword ptr [rip + 0x8fe739f]
00C92F3D 0f870d040000                   ja 0xc93350
00C92F43 c5d057ed                       vxorps xmm5, xmm5, xmm5
00C92F47 c5f82eea                       vucomiss xmm5, xmm2
00C92F4B 0f8709040000                   ja 0xc9335a
00C92F51 c5fa102d2b88fe08               vmovss xmm5, dword ptr [rip + 0x8fe882b]
00C92F59 c4e269b9eb                     vfmadd231ss xmm5, xmm2, xmm3
00C92F5E c5fa2cc5                       vcvttss2si eax, xmm5
00C92F62 0fb6d0                         movzx edx, al
00C92F65 c5f82e256f73fe08               vucomiss xmm4, dword ptr [rip + 0x8fe736f]
00C92F6D 0f87ee030000                   ja 0xc93361
00C92F73 c5e857d2                       vxorps xmm2, xmm2, xmm2
00C92F77 c5f82ed4                       vucomiss xmm2, xmm4
00C92F7B 0f87ea030000                   ja 0xc9336b
00C92F81 c5fa1015fb87fe08               vmovss xmm2, dword ptr [rip + 0x8fe87fb]
00C92F89 c4e259b9d3                     vfmadd231ss xmm2, xmm4, xmm3
00C92F8E c5fa2cc2                       vcvttss2si eax, xmm2
00C92F92 0fb6c0                         movzx eax, al
00C92F95 c1e008                         shl eax, 8
00C92F98 c5f82e053c73fe08               vucomiss xmm0, dword ptr [rip + 0x8fe733c]
00C92FA0 0f87cc030000                   ja 0xc93372
00C92FA6 c5e857d2                       vxorps xmm2, xmm2, xmm2
00C92FAA c5f82ed0                       vucomiss xmm2, xmm0
00C92FAE 0f87c8030000                   ja 0xc9337c
00C92FB4 c4e279a91dc787fe08             vfmadd213ss xmm3, xmm0, dword ptr [rip + 0x8fe87c7]
00C92FBD c5fa2cf3                       vcvttss2si esi, xmm3
00C92FC1 400fb6f6                       movzx esi, sil
00C92FC5 c1e610                         shl esi, 0x10
00C92FC8 c57828a570ffffff               vmovaps xmm12, xmmword ptr [rbp - 0x90]
00C92FD0 c578287580                     vmovaps xmm14, xmmword ptr [rbp - 0x80]
00C92FD5 c578287da0                     vmovaps xmm15, xmmword ptr [rbp - 0x60]
00C92FDA 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C92FDE 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C92FE2 448b6dd4                       mov r13d, dword ptr [rbp - 0x2c]
00C92FE6 4c8b75b8                       mov r14, qword ptr [rbp - 0x48]
00C92FEA e943f3ffff                     jmp 0xc92332
00C92FEF 41f6866803000001               test byte ptr [r14 + 0x368], 1
00C92FF7 0f848ad7ffff                   je 0xc90787
00C92FFD e9f8d7ffff                     jmp 0xc907fa
00C93002 83fa20                         cmp edx, 0x20
00C93005 0f84c8010000                   je 0xc931d3
00C9300B c57a107590                     vmovss xmm14, dword ptr [rbp - 0x70]
00C93010 c56a5f2568b2fe08               vmaxss xmm12, xmm2, dword ptr [rip + 0x8feb268]
00C93018 40b601                         mov sil, 1
00C9301B c745b000000000                 mov dword ptr [rbp - 0x50], 0
00C93022 e9fbfdffff                     jmp 0xc92e22
00C93027 c4e279183df08dfe08             vbroadcastss xmm7, dword ptr [rip + 0x8fe8df0]
00C93030 c5e857ef                       vxorps xmm5, xmm2, xmm7
00C93034 c5f057f7                       vxorps xmm6, xmm1, xmm7
00C93038 c5e057df                       vxorps xmm3, xmm3, xmm7
00C9303C c5d857e7                       vxorps xmm4, xmm4, xmm7
00C93040 e956edffff                     jmp 0xc91d9b
00C93045 48c1ef05                       shr rdi, 5
00C93049 4889f8                         mov rax, rdi
00C9304C e9b7feffff                     jmp 0xc92f08
00C93051 488b1d48e1af0d                 mov rbx, qword ptr [rip + 0xdafe148]
00C93058 e937fdffff                     jmp 0xc92d94
00C9305D c5e859c9                       vmulps xmm1, xmm2, xmm1
00C93061 e988eeffff                     jmp 0xc91eee
00C93066 c5f82e156e72fe08               vucomiss xmm2, dword ptr [rip + 0x8fe726e]
00C9306E c5fa16da                       vmovshdup xmm3, xmm2
00C93072 c5e9c6c201                     vshufpd xmm0, xmm2, xmm2, 1
00C93077 0f8706030000                   ja 0xc93383
00C9307D c5d857e4                       vxorps xmm4, xmm4, xmm4
00C93081 c5f82ee2                       vucomiss xmm4, xmm2
00C93085 0f8702030000                   ja 0xc9338d
00C9308B c5fa10257d9dfe08               vmovss xmm4, dword ptr [rip + 0x8fe9d7d]
00C93093 c4e269a925e886fe08             vfmadd213ss xmm4, xmm2, dword ptr [rip + 0x8fe86e8]
00C9309C c5fa2cc4                       vcvttss2si eax, xmm4
00C930A0 0fb6d0                         movzx edx, al
00C930A3 c5f82e1d3172fe08               vucomiss xmm3, dword ptr [rip + 0x8fe7231]
00C930AB 0f87e3020000                   ja 0xc93394
00C930B1 c5e857d2                       vxorps xmm2, xmm2, xmm2
00C930B5 c5f82ed3                       vucomiss xmm2, xmm3
00C930B9 0f87df020000                   ja 0xc9339e
00C930BF c5fa1015499dfe08               vmovss xmm2, dword ptr [rip + 0x8fe9d49]
00C930C7 c4e261a915b486fe08             vfmadd213ss xmm2, xmm3, dword ptr [rip + 0x8fe86b4]
00C930D0 c5fa2cc2                       vcvttss2si eax, xmm2
00C930D4 0fb6c0                         movzx eax, al
00C930D7 c1e008                         shl eax, 8
00C930DA c5f82e05fa71fe08               vucomiss xmm0, dword ptr [rip + 0x8fe71fa]
00C930E2 0f87bd020000                   ja 0xc933a5
00C930E8 c5e857d2                       vxorps xmm2, xmm2, xmm2
00C930EC c5f82ed0                       vucomiss xmm2, xmm0
00C930F0 0f87b9020000                   ja 0xc933af
00C930F6 c5fa1015129dfe08               vmovss xmm2, dword ptr [rip + 0x8fe9d12]
00C930FE c4e279a9157d86fe08             vfmadd213ss xmm2, xmm0, dword ptr [rip + 0x8fe867d]
00C93107 c5fa2cf2                       vcvttss2si esi, xmm2
00C9310B 400fb6f6                       movzx esi, sil
00C9310F c1e610                         shl esi, 0x10
00C93112 09d0                           or eax, edx
00C93114 09f0                           or eax, esi
00C93116 e9f4f7ffff                     jmp 0xc9290f
00C9311B c4e279183dfc8cfe08             vbroadcastss xmm7, dword ptr [rip + 0x8fe8cfc]
00C93124 c5e857ef                       vxorps xmm5, xmm2, xmm7
00C93128 c5f057f7                       vxorps xmm6, xmm1, xmm7
00C9312C c5e057df                       vxorps xmm3, xmm3, xmm7
00C93130 c5d857e7                       vxorps xmm4, xmm4, xmm7
00C93134 e926eeffff                     jmp 0xc91f5f
00C93139 44894da0                       mov dword ptr [rbp - 0x60], r9d
00C9313D c578298550ffffff               vmovaps xmmword ptr [rbp - 0xb0], xmm8
00C93145 e8b6ce36ff                     call 0
00C9314A c578288550ffffff               vmovaps xmm8, xmmword ptr [rbp - 0xb0]
00C93152 c57a100d8271fe08               vmovss xmm9, dword ptr [rip + 0x8fe7182]
00C9315A 448b4da0                       mov r9d, dword ptr [rbp - 0x60]
00C9315E 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C93162 e986eeffff                     jmp 0xc91fed
00C93167 41f6826803000001               test byte ptr [r10 + 0x368], 1
00C9316F 0f8431ebffff                   je 0xc91ca6
00C93175 e926efffff                     jmp 0xc920a0
00C9317A 410fb7864a030000               movzx eax, word ptr [r14 + 0x34a]
00C93182 a801                           test al, 1
00C93184 0f8521010000                   jne 0xc932ab
00C9318A 6683f87c                       cmp ax, 0x7c
00C9318E 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C93192 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C93196 448b6dd4                       mov r13d, dword ptr [rbp - 0x2c]
00C9319A 4c8b75b8                       mov r14, qword ptr [rbp - 0x48]
00C9319E 410f92c2                       setb r10b
00C931A2 83e002                         and eax, 2
00C931A5 d1e8                           shr eax, 1
00C931A7 4408d0                         or al, r10b
00C931AA 0f855dfaffff                   jne 0xc92c0d
00C931B0 e9a1fcffff                     jmp 0xc92e56
00C931B5 c4e279183d628cfe08             vbroadcastss xmm7, dword ptr [rip + 0x8fe8c62]
00C931BE c5e857ef                       vxorps xmm5, xmm2, xmm7
00C931C2 c5f057f7                       vxorps xmm6, xmm1, xmm7
00C931C6 c5e057df                       vxorps xmm3, xmm3, xmm7
00C931CA c5d857e7                       vxorps xmm4, xmm4, xmm7
00C931CE e9a9f1ffff                     jmp 0xc9237c
00C931D3 c4e2791815b490fe08             vbroadcastss xmm2, dword ptr [rip + 0x8fe90b4]
00C931DC c5d057ed                       vxorps xmm5, xmm5, xmm5
00C931E0 40b601                         mov sil, 1
00C931E3 c745b0000000c0                 mov dword ptr [rbp - 0x50], 0xc0000000
00C931EA 8975d4                         mov dword ptr [rbp - 0x2c], esi
00C931ED 40b601                         mov sil, 1
00C931F0 8975b4                         mov dword ptr [rbp - 0x4c], esi
00C931F3 c5f05fca                       vmaxps xmm1, xmm1, xmm2
00C931F7 c5fa16d1                       vmovshdup xmm2, xmm1
00C931FB c5f25fda                       vmaxss xmm3, xmm1, xmm2
00C931FF c5e258db                       vaddss xmm3, xmm3, xmm3
00C93203 c5925de3                       vminss xmm4, xmm13, xmm3
00C93207 c5e2c2dd01                     vcmpltss xmm3, xmm3, xmm5
00C9320C c5e055dc                       vandnps xmm3, xmm3, xmm4
00C93210 c5fa1025106cfe08               vmovss xmm4, dword ptr [rip + 0x8fe6c10]
00C93218 c5f8299d40ffffff               vmovaps xmmword ptr [rbp - 0xc0], xmm3
00C93220 c5ea59d9                       vmulss xmm3, xmm2, xmm1
00C93224 c5da5ee3                       vdivss xmm4, xmm4, xmm3
00C93228 c5e2591dd892fe08               vmulss xmm3, xmm3, dword ptr [rip + 0x8fe92d8]
00C93230 c5e251db                       vsqrtss xmm3, xmm3, xmm3
00C93234 c5fa11a560ffffff               vmovss dword ptr [rbp - 0xa0], xmm4
00C9323C c5fa10254085fe08               vmovss xmm4, dword ptr [rip + 0x8fe8540]
00C93244 c57259f4                       vmulss xmm14, xmm1, xmm4
00C93248 c56a59e4                       vmulss xmm12, xmm2, xmm4
00C9324C c4c10a5fcc                     vmaxss xmm1, xmm14, xmm12
00C93251 c5fa114d90                     vmovss dword ptr [rbp - 0x70], xmm1
00C93256 c5f8299d30ffffff               vmovaps xmmword ptr [rbp - 0xd0], xmm3
00C9325E e9d1f5ffff                     jmp 0xc92834
00C93263 c4e279183db48bfe08             vbroadcastss xmm7, dword ptr [rip + 0x8fe8bb4]
00C9326C c5e857ef                       vxorps xmm5, xmm2, xmm7
00C93270 c5f057f7                       vxorps xmm6, xmm1, xmm7
00C93274 c5e057df                       vxorps xmm3, xmm3, xmm7
00C93278 c5d857e7                       vxorps xmm4, xmm4, xmm7
00C9327C e9dcf1ffff                     jmp 0xc9245d
00C93281 0fb6c9                         movzx ecx, cl
00C93284 c5a22ad1                       vcvtsi2ss xmm2, xmm11, ecx
00C93288 e976f2ffff                     jmp 0xc92503
00C9328D c4e279183d8a8bfe08             vbroadcastss xmm7, dword ptr [rip + 0x8fe8b8a]
00C93296 c5e857ef                       vxorps xmm5, xmm2, xmm7
00C9329A c5f057f7                       vxorps xmm6, xmm1, xmm7
00C9329E c5e057df                       vxorps xmm3, xmm3, xmm7
00C932A2 c5d857e7                       vxorps xmm4, xmm4, xmm7
00C932A6 e9d9f3ffff                     jmp 0xc92684
00C932AB 488b5dc0                       mov rbx, qword ptr [rbp - 0x40]
00C932AF 4c8b5dc8                       mov r11, qword ptr [rbp - 0x38]
00C932B3 448b6dd4                       mov r13d, dword ptr [rbp - 0x2c]
00C932B7 4c8b75b8                       mov r14, qword ptr [rbp - 0x48]
00C932BB 663d0004                       cmp ax, 0x400
00C932BF 0f8248f9ffff                   jb 0xc92c0d
00C932C5 e98cfbffff                     jmp 0xc92e56
00C932CA c4e279183d4d8bfe08             vbroadcastss xmm7, dword ptr [rip + 0x8fe8b4d]
00C932D3 c5e857ef                       vxorps xmm5, xmm2, xmm7
00C932D7 c5f057f7                       vxorps xmm6, xmm1, xmm7
00C932DB c5e057df                       vxorps xmm3, xmm3, xmm7
00C932DF c5d857e7                       vxorps xmm4, xmm4, xmm7
00C932E3 e94cf4ffff                     jmp 0xc92734
00C932E8 b9000000ff                     mov ecx, 0xff000000
00C932ED e987f5ffff                     jmp 0xc92879
00C932F2 31c9                           xor ecx, ecx
00C932F4 e980f5ffff                     jmp 0xc92879
00C932F9 bf0000ff00                     mov edi, 0xff0000
00C932FE e9d1f5ffff                     jmp 0xc928d4
00C93303 31ff                           xor edi, edi
00C93305 e9caf5ffff                     jmp 0xc928d4
00C9330A be000000ff                     mov esi, 0xff000000
00C9330F e95bf6ffff                     jmp 0xc9296f
00C93314 31f6                           xor esi, esi
00C93316 e954f6ffff                     jmp 0xc9296f
00C9331B bf000000ff                     mov edi, 0xff000000
00C93320 e9a0f6ffff                     jmp 0xc929c5
00C93325 31ff                           xor edi, edi
00C93327 e999f6ffff                     jmp 0xc929c5
00C9332C 41b800fe0100                   mov r8d, 0x1fe00
00C93332 e9e4f6ffff                     jmp 0xc92a1b
00C93337 4531c0                         xor r8d, r8d
00C9333A e9dcf6ffff                     jmp 0xc92a1b
00C9333F b9000000ff                     mov ecx, 0xff000000
00C93344 e927f7ffff                     jmp 0xc92a70
00C93349 31c9                           xor ecx, ecx
00C9334B e920f7ffff                     jmp 0xc92a70
00C93350 baff000000                     mov edx, 0xff
00C93355 e90bfcffff                     jmp 0xc92f65
00C9335A 31d2                           xor edx, edx
00C9335C e904fcffff                     jmp 0xc92f65
00C93361 b800ff0000                     mov eax, 0xff00
00C93366 e92dfcffff                     jmp 0xc92f98
00C9336B 31c0                           xor eax, eax
00C9336D e926fcffff                     jmp 0xc92f98
00C93372 be0000ff00                     mov esi, 0xff0000
00C93377 e94cfcffff                     jmp 0xc92fc8
00C9337C 31f6                           xor esi, esi
00C9337E e945fcffff                     jmp 0xc92fc8
00C93383 baff000000                     mov edx, 0xff
00C93388 e916fdffff                     jmp 0xc930a3
00C9338D 31d2                           xor edx, edx
00C9338F e90ffdffff                     jmp 0xc930a3
00C93394 b800ff0000                     mov eax, 0xff00
00C93399 e93cfdffff                     jmp 0xc930da
00C9339E 31c0                           xor eax, eax
00C933A0 e935fdffff                     jmp 0xc930da
00C933A5 be0000ff00                     mov esi, 0xff0000
00C933AA e963fdffff                     jmp 0xc93112
00C933AF 31f6                           xor esi, esi
00C933B1 e95cfdffff                     jmp 0xc93112
