062F7526 c4c271b94770                   vfmadd231ss xmm0, xmm1, dword ptr [r15 + 0x70]
062F752C c5f8100c30                     vmovups xmm1, xmmword ptr [rax + rsi]
062F7531 c5f05c8ba0000000               vsubps xmm1, xmm1, xmmword ptr [rbx + 0xa0]
062F7539 c5e057db                       vxorps xmm3, xmm3, xmm3
062F753D c4c17a59973c030000             vmulss xmm2, xmm0, dword ptr [r15 + 0x33c]
062F7546 c5fa10258e2d9803               vmovss xmm4, dword ptr [rip + 0x3982d8e]
062F754E c5fa102d5e599803               vmovss xmm5, dword ptr [rip + 0x398595e]
062F7556 41b8ff030000                   mov r8d, 0x3ff
062F755C c7431000000000                 mov dword ptr [rbx + 0x10], 0
062F7563 c5f0598b90000000               vmulps xmm1, xmm1, xmmword ptr [rbx + 0x90]
062F756B c5fa5fc2                       vmaxss xmm0, xmm0, xmm2
062F756F c4e3710ccb08                   vblendps xmm1, xmm1, xmm3, 8
062F7575 c5f37cc9                       vhaddps xmm1, xmm1, xmm1
062F7579 c5f37cc9                       vhaddps xmm1, xmm1, xmm1
062F757D c5f25cd0                       vsubss xmm2, xmm1, xmm0
062F7581 c5fa58c1                       vaddss xmm0, xmm0, xmm1
062F7585 c5da5e8b1c010000               vdivss xmm1, xmm4, dword ptr [rbx + 0x11c]
062F758D c4e37921c210                   vinsertps xmm0, xmm0, xmm2, 0x10
062F7593 c4e27918c9                     vbroadcastss xmm1, xmm1
062F7598 c5f859c1                       vmulps xmm0, xmm0, xmm1
062F759C c5fa16c8                       vmovshdup xmm1, xmm0
062F75A0 c5f8c2d301                     vcmpltps xmm2, xmm0, xmm3
062F75A5 c5da5dc0                       vminss xmm0, xmm4, xmm0
062F75A9 c5da5dc9                       vminss xmm1, xmm4, xmm1
062F75AD c5fa59c5                       vmulss xmm0, xmm0, xmm5
062F75B1 c5e8c6d250                     vshufps xmm2, xmm2, xmm2, 0x50
062F75B6 c5f259cd                       vmulss xmm1, xmm1, xmm5
062F75BA c5f950c2                       vmovmskpd eax, xmm2
062F75BE c5fa2cf8                       vcvttss2si edi, xmm0
062F75C2 c5fa2cf1                       vcvttss2si esi, xmm1
062F75C6 4439c6                         cmp esi, r8d
062F75C9 410f4df0                       cmovge esi, r8d
062F75CD 4531c9                         xor r9d, r9d
062F75D0 a802                           test al, 2
062F75D2 410f45f1                       cmovne esi, r9d
062F75D6 4439c7                         cmp edi, r8d
062F75D9 410f4df8                       cmovge edi, r8d
062F75DD a801                           test al, 1
062F75DF 418b477c                       mov eax, dword ptr [r15 + 0x7c]
062F75E3 410f45f9                       cmovne edi, r9d
062F75E7 0fbae00c                       bt eax, 0xc
062F75EB 7319                           jae 0x62f7606
062F75ED c4c17a108738030000             vmovss xmm0, dword ptr [r15 + 0x338]
062F75F6 c5f82e05ea2c9803               vucomiss xmm0, dword ptr [rip + 0x3982cea]
062F75FE 410f97c0                       seta r8b
062F7602 44894310                       mov dword ptr [rbx + 0x10], r8d
062F7606 4189f8                         mov r8d, edi
062F7609 41c1f81f                       sar r8d, 0x1f
062F760D c46238f2c7                     andn r8d, r8d, edi
062F7612 4439c6                         cmp esi, r8d
062F7615 0f8fc8000000                   jg 0x62f76e3
062F761B 4189f0                         mov r8d, esi
062F761E 4863ff                         movsxd rdi, edi
062F7621 c4c1796ec5                     vmovd xmm0, r13d
062F7626 41c1f81f                       sar r8d, 0x1f
062F762A c4e27d58c0                     vpbroadcastd ymm0, xmm0
062F762F c4e238f2f6                     andn esi, r8d, esi
062F7634 4189f0                         mov r8d, esi
062F7637 4c39c7                         cmp rdi, r8
062F763A 490f4ef8                       cmovle rdi, r8
062F763E 4531c9                         xor r9d, r9d
062F7641 4c29c7                         sub rdi, r8
062F7644 488d7708                       lea rsi, [rdi + 8]
062F7648 c4e1f96ecf                     vmovq xmm1, rdi
062F764D 4a8dbc8340120000               lea rdi, [rbx + r8*4 + 0x1240]
062F7655 4e8d848340220000               lea r8, [rbx + r8*4 + 0x2240]
062F765D 4883e6f8                       and rsi, 0xfffffffffffffff8
062F7661 c4e27d59c9                     vpbroadcastq ymm1, xmm1
062F7666 c4e27d5925b9d99903             vpbroadcastq ymm4, qword ptr [rip + 0x399d9b9]
062F766F c4c1f96ed1                     vmovq xmm2, r9
062F7674 c4e27d59d2                     vpbroadcastq ymm2, xmm2
062F7679 c5edebde                       vpor ymm3, ymm2, ymm6
062F767D c5edebd7                       vpor ymm2, ymm2, ymm7
062F7681 c5f5efec                       vpxor ymm5, ymm1, ymm4
062F7685 c5edefd4                       vpxor ymm2, ymm2, ymm4
062F7689 c5e5efdc                       vpxor ymm3, ymm3, ymm4
062F768D c4e26d37d5                     vpcmpgtq ymm2, ymm2, ymm5
062F7692 c4e26537dd                     vpcmpgtq ymm3, ymm3, ymm5
062F7697 c5e56bd2                       vpackssdw ymm2, ymm3, ymm2
062F769B c5bdefd2                       vpxor ymm2, ymm8, ymm2
062F769F c4e37d39d301                   vextracti128 xmm3, ymm2, 1
062F76A5 c5e96bd3                       vpackssdw xmm2, xmm2, xmm3
062F76A9 c5f970d2d8                     vpshufd xmm2, xmm2, 0xd8
062F76AE c4e27d33d2                     vpmovzxwd ymm2, xmm2
062F76B3 c5ed72f21f                     vpslld ymm2, ymm2, 0x1f
062F76B8 c4826d8c1c88                   vpmaskmovd ymm3, ymm2, ymmword ptr [r8 + r9*4]
062F76BE c4e26539d8                     vpminsd ymm3, ymm3, ymm0
062F76C3 c4826d8e1c88                   vpmaskmovd ymmword ptr [r8 + r9*4], ymm2, ymm3
062F76C9 c4a26d8c1c8f                   vpmaskmovd ymm3, ymm2, ymmword ptr [rdi + r9*4]
062F76CF c4e2653dd8                     vpmaxsd ymm3, ymm3, ymm0
062F76D4 c4a26d8e1c8f                   vpmaskmovd ymmword ptr [rdi + r9*4], ymm2, ymm3
062F76DA 4983c108                       add r9, 8
062F76DE 4c39ce                         cmp rsi, r9
062F76E1 7583                           jne 0x62f7666
