01969FC0 55 push rbp
01969FC1 4889e5 mov rbp, rsp
01969FC4 4157 push r15
01969FC6 4156 push r14
01969FC8 4155 push r13
01969FCA 4154 push r12
01969FCC 53 push rbx
01969FCD 4883e4e0 and rsp, 0xffffffffffffffe0
01969FD1 4881ec00030000 sub rsp, 0x300
01969FD8 4c8b05c9ffa708 mov r8, qword ptr [rip + 0x8a7ffc9]
01969FDF c5e857d2 vxorps xmm2, xmm2, xmm2
01969FE3 4c8d7740 lea r14, [rdi + 0x40]
01969FE7 498b00 mov rax, qword ptr [r8]
01969FEA 48898424e0020000 mov qword ptr [rsp + 0x2e0], rax
01969FF2 c5f8107e10 vmovups xmm7, xmmword ptr [rsi + 0x10]
01969FF7 c5f81036 vmovups xmm6, xmmword ptr [rsi]
01969FFB c578104620 vmovups xmm8, xmmword ptr [rsi + 0x20]
0196A000 c5f8104630 vmovups xmm0, xmmword ptr [rsi + 0x30]
0196A005 c4c14814c8 vunpcklps xmm1, xmm6, xmm8
0196A00A c5c014da vunpcklps xmm3, xmm7, xmm2
0196A00E c4c14815e0 vunpckhps xmm4, xmm6, xmm8
0196A013 c5c015ea vunpckhps xmm5, xmm7, xmm2
0196A017 c57014e3 vunpcklps xmm12, xmm1, xmm3
0196A01B c57015db vunpckhps xmm11, xmm1, xmm3
0196A01F c4e279184e30 vbroadcastss xmm1, dword ptr [rsi + 0x30]
0196A025 c4e279185e34 vbroadcastss xmm3, dword ptr [rsi + 0x34]
0196A02B c55814d5 vunpcklps xmm10, xmm4, xmm5
0196A02F c4e279186638 vbroadcastss xmm4, dword ptr [rsi + 0x38]
0196A035 c4e3390cea08 vblendps xmm5, xmm8, xmm2, 8
0196A03B c51859c9 vmulps xmm9, xmm12, xmm1
0196A03F c46221b8cb vfmadd231ps xmm9, xmm11, xmm3
0196A044 c4e3490cda08 vblendps xmm3, xmm6, xmm2, 8
0196A04A c5f8119fc0000000 vmovups xmmword ptr [rdi + 0xc0], xmm3
0196A052 c46229becc vfnmsub231ps xmm9, xmm10, xmm4
0196A057 c4e3410ce208 vblendps xmm4, xmm7, xmm2, 8
0196A05D c5fa101577023108 vmovss xmm2, dword ptr [rip + 0x8310277]
0196A065 c5f811a7d0000000 vmovups xmmword ptr [rdi + 0xd0], xmm4
0196A06D c5f811afe0000000 vmovups xmmword ptr [rdi + 0xe0], xmm5
0196A075 c4e37921ca30 vinsertps xmm1, xmm0, xmm2, 0x30
0196A07B c4633121ea30 vinsertps xmm13, xmm9, xmm2, 0x30
0196A081 c5f8118ff0000000 vmovups xmmword ptr [rdi + 0xf0], xmm1
0196A089 c578116740 vmovups xmmword ptr [rdi + 0x40], xmm12
0196A08E c578115f50 vmovups xmmword ptr [rdi + 0x50], xmm11
0196A093 c578115760 vmovups xmmword ptr [rdi + 0x60], xmm10
0196A098 c578116f70 vmovups xmmword ptr [rdi + 0x70], xmm13
0196A09D 85d2 test edx, edx
0196A09F 0f85ec0d0000 jne 0x196ae91
0196A0A5 c4417c102e vmovups ymm13, ymmword ptr [r14]
0196A0AA c4417c107620 vmovups ymm14, ymmword ptr [r14 + 0x20]
0196A0B0 4c8d8f80020000 lea r9, [rdi + 0x280]
0196A0B7 c57c11b760010000 vmovups ymmword ptr [rdi + 0x160], ymm14
0196A0BF c57c11af40010000 vmovups ymmword ptr [rdi + 0x140], ymm13
0196A0C7 c57811a780020000 vmovups xmmword ptr [rdi + 0x280], xmm12
0196A0CF c578119f90020000 vmovups xmmword ptr [rdi + 0x290], xmm11
0196A0D7 c5781197a0020000 vmovups xmmword ptr [rdi + 0x2a0], xmm10
0196A0DF c578109780020000 vmovups xmm10, xmmword ptr [rdi + 0x280]
0196A0E7 c578119780030000 vmovups xmmword ptr [rdi + 0x380], xmm10
0196A0EF c578109790020000 vmovups xmm10, xmmword ptr [rdi + 0x290]
0196A0F7 c578119790030000 vmovups xmmword ptr [rdi + 0x390], xmm10
0196A0FF c5781097a0020000 vmovups xmm10, xmmword ptr [rdi + 0x2a0]
0196A107 c5781197a0030000 vmovups xmmword ptr [rdi + 0x3a0], xmm10
0196A10F c5781097b0020000 vmovups xmm10, xmmword ptr [rdi + 0x2b0]
0196A117 c5781197b0030000 vmovups xmmword ptr [rdi + 0x3b0], xmm10
0196A11F c5f8119f00030000 vmovups xmmword ptr [rdi + 0x300], xmm3
0196A127 c5f811a710030000 vmovups xmmword ptr [rdi + 0x310], xmm4
0196A12F c5f811af20030000 vmovups xmmword ptr [rdi + 0x320], xmm5
0196A137 c57b1025411a1408 vmovsd xmm12, qword ptr [rip + 0x8141a41]
0196A13F c5fc101f vmovups ymm3, ymmword ptr [rdi]
0196A143 c5fc106720 vmovups ymm4, ymmword ptr [rdi + 0x20]
0196A148 c5fc10af00010000 vmovups ymm5, ymmword ptr [rdi + 0x100]
0196A150 c57c109720010000 vmovups ymm10, ymmword ptr [rdi + 0x120]
0196A158 c5fc11a760020000 vmovups ymmword ptr [rdi + 0x260], ymm4
0196A160 c5fc119f40020000 vmovups ymmword ptr [rdi + 0x240], ymm3
0196A168 c4e279592537b83208 vpbroadcastq xmm4, qword ptr [rip + 0x832b837]
0196A171 c5fa6f9f70040000 vmovdqu xmm3, xmmword ptr [rdi + 0x470]
0196A179 c4626100dc vpshufb xmm11, xmm3, xmm4
0196A17E c4c12172e310 vpsrad xmm11, xmm11, 0x10
0196A184 c441785bdb vcvtdq2ps xmm11, xmm11
0196A189 c46219a8db vfmadd213ps xmm11, xmm12, xmm3
0196A18E c5a05c5e30 vsubps xmm3, xmm11, xmmword ptr [rsi + 0x30]
0196A193 c4e36121da30 vinsertps xmm3, xmm3, xmm2, 0x30
0196A199 c5f8119f70020000 vmovups xmmword ptr [rdi + 0x270], xmm3
0196A1A1 c5fc11af40030000 vmovups ymmword ptr [rdi + 0x340], ymm5
0196A1A9 c57c119760030000 vmovups ymmword ptr [rdi + 0x360], ymm10
0196A1B1 c4e279182d4a3e3108 vbroadcastss xmm5, dword ptr [rip + 0x8313e4a]
0196A1BA c5fa6f9f80040000 vmovdqu xmm3, xmmword ptr [rdi + 0x480]
0196A1C2 c4e26100e4 vpshufb xmm4, xmm3, xmm4
0196A1C7 c5d972e410 vpsrad xmm4, xmm4, 0x10
0196A1CC c5f85be4 vcvtdq2ps xmm4, xmm4
0196A1D0 c4e219a8e3 vfmadd213ps xmm4, xmm12, xmm3
0196A1D5 c5d85c5e30 vsubps xmm3, xmm4, xmmword ptr [rsi + 0x30]
0196A1DA c4e2791825f9003108 vbroadcastss xmm4, dword ptr [rip + 0x83100f9]
0196A1E3 c4e36121d230 vinsertps xmm2, xmm3, xmm2, 0x30
0196A1E9 c5f853dd vrcpps xmm3, xmm5
0196A1ED c5f8119770030000 vmovups xmmword ptr [rdi + 0x370], xmm2
0196A1F5 80bf1607000000 cmp byte ptr [rdi + 0x716], 0
0196A1FC c4e261bce5 vfnmadd231ps xmm4, xmm3, xmm5
0196A201 c4e26198e3 vfmadd132ps xmm4, xmm3, xmm3
0196A206 c5f829642440 vmovaps xmmword ptr [rsp + 0x40], xmm4
0196A20C 0f84800d0000 je 0x196af92
0196A212 c4e279181db9173108 vbroadcastss xmm3, dword ptr [rip + 0x83117b9]
0196A21B c5d859d1 vmulps xmm2, xmm4, xmm1
0196A21F c4e37908d203 vroundps xmm2, xmm2, 3
0196A225 c4e269a8d9 vfmadd213ps xmm3, xmm2, xmm1
0196A22A c4e3790cc303 vblendps xmm0, xmm0, xmm3, 3
0196A230 c5fa5bca vcvttps2dq xmm1, xmm2
0196A234 c4c27918d8 vbroadcastss xmm3, xmm8
0196A239 c44138c6d055 vshufps xmm10, xmm8, xmm8, 0x55
0196A23F c5e857d2 vxorps xmm2, xmm2, xmm2
0196A243 48833d7dfaa70800 cmp qword ptr [rip + 0x8a7fa7d], 0
0196A24B c5f16bc9 vpackssdw xmm1, xmm1, xmm1
0196A24F c4e37921c130 vinsertps xmm0, xmm0, xmm1, 0x30
0196A255 c4e27918cf vbroadcastss xmm1, xmm7
0196A25A c5f8118700040000 vmovups xmmword ptr [rdi + 0x400], xmm0
0196A262 c4e27918c6 vbroadcastss xmm0, xmm6
0196A267 c57810af80000000 vmovups xmm13, xmmword ptr [rdi + 0x80]
0196A26F c578109fa0000000 vmovups xmm11, xmmword ptr [rdi + 0xa0]
0196A277 c5f810af90000000 vmovups xmm5, xmmword ptr [rdi + 0x90]
0196A27F c5f810a7b0000000 vmovups xmm4, xmmword ptr [rdi + 0xb0]
0196A287 c51059e0 vmulps xmm12, xmm13, xmm0
0196A28B c5c8c6c655 vshufps xmm0, xmm6, xmm6, 0x55
0196A290 c578296c2410 vmovaps xmmword ptr [rsp + 0x10], xmm13
0196A296 c578295c2430 vmovaps xmmword ptr [rsp + 0x30], xmm11
0196A29C c46221b8e3 vfmadd231ps xmm12, xmm11, xmm3
0196A2A1 c59059d8 vmulps xmm3, xmm13, xmm0
0196A2A5 c5c8c6c6aa vshufps xmm0, xmm6, xmm6, 0xaa
0196A2AA c4c138c6f0aa vshufps xmm6, xmm8, xmm8, 0xaa
0196A2B0 c51059f0 vmulps xmm14, xmm13, xmm0
0196A2B4 c4c27918c1 vbroadcastss xmm0, xmm9
0196A2B9 c4c221b8da vfmadd231ps xmm3, xmm11, xmm10
0196A2BE c46221b8f6 vfmadd231ps xmm14, xmm11, xmm6
0196A2C3 c46251b8e1 vfmadd231ps xmm12, xmm5, xmm1
0196A2C8 c5c0c6cf55 vshufps xmm1, xmm7, xmm7, 0x55
0196A2CD c4e251b8d9 vfmadd231ps xmm3, xmm5, xmm1
0196A2D2 c5c0c6cfaa vshufps xmm1, xmm7, xmm7, 0xaa
0196A2D7 c57829ef vmovaps xmm7, xmm13
0196A2DB c44130c6e955 vshufps xmm13, xmm9, xmm9, 0x55
0196A2E1 c46251b8f1 vfmadd231ps xmm14, xmm5, xmm1
0196A2E6 c46251a8ec vfmadd213ps xmm13, xmm5, xmm4
0196A2EB c4c130c6c9aa vshufps xmm1, xmm9, xmm9, 0xaa
0196A2F1 c46259b8e2 vfmadd231ps xmm12, xmm4, xmm2
0196A2F6 c4e259b8da vfmadd231ps xmm3, xmm4, xmm2
0196A2FB c46259b8f2 vfmadd231ps xmm14, xmm4, xmm2
0196A300 c5f8101558351508 vmovups xmm2, xmmword ptr [rip + 0x8153558]
0196A308 c46241b8e8 vfmadd231ps xmm13, xmm7, xmm0
0196A30D c4c118c6c4ff vshufps xmm0, xmm12, xmm12, 0xff
0196A313 c560c6c350 vshufps xmm8, xmm3, xmm3, 0x50
0196A318 c46221b8e9 vfmadd231ps xmm13, xmm11, xmm1
0196A31D c4c118c6cc50 vshufps xmm1, xmm12, xmm12, 0x50
0196A323 c44108c6de50 vshufps xmm11, xmm14, xmm14, 0x50
0196A329 c4411815e6 vunpckhps xmm12, xmm12, xmm14
0196A32E c4e269a8c8 vfmadd213ps xmm1, xmm2, xmm0
0196A333 c5e0c6c3ff vshufps xmm0, xmm3, xmm3, 0xff
0196A338 c46269a8c0 vfmadd213ps xmm8, xmm2, xmm0
0196A33D c4c108c6c6ff vshufps xmm0, xmm14, xmm14, 0xff
0196A343 c46269a8d8 vfmadd213ps xmm11, xmm2, xmm0
0196A348 c4c110c6c5ff vshufps xmm0, xmm13, xmm13, 0xff
0196A34E c44110c6fd50 vshufps xmm15, xmm13, xmm13, 0x50
0196A354 c46269a8f8 vfmadd213ps xmm15, xmm2, xmm0
0196A359 c5f059c1 vmulps xmm0, xmm1, xmm1
0196A35D c4c239b8c0 vfmadd231ps xmm0, xmm8, xmm8
0196A362 c4c221b8c3 vfmadd231ps xmm0, xmm11, xmm11
0196A367 c57852d0 vrsqrtps xmm10, xmm0
0196A36B c4c12859f2 vmulps xmm6, xmm10, xmm10
0196A370 c54859c8 vmulps xmm9, xmm6, xmm0
0196A374 c4e279180587183108 vbroadcastss xmm0, dword ptr [rip + 0x8311887]
0196A37D c46279aac8 vfmsub213ps xmm9, xmm0, xmm0
0196A382 c4422998ca vfmadd132ps xmm9, xmm10, xmm10
0196A387 c53059d1 vmulps xmm10, xmm9, xmm1
0196A38B c4413059db vmulps xmm11, xmm9, xmm11
0196A390 c4413059c0 vmulps xmm8, xmm9, xmm8
0196A395 c4413059ff vmulps xmm15, xmm9, xmm15
0196A39A c5781197c0050000 vmovups xmmword ptr [rdi + 0x5c0], xmm10
0196A3A2 c5781187d0050000 vmovups xmmword ptr [rdi + 0x5d0], xmm8
0196A3AA c578119fe0050000 vmovups xmmword ptr [rdi + 0x5e0], xmm11
0196A3B2 c57811bff0050000 vmovups xmmword ptr [rdi + 0x5f0], xmm15
0196A3BA c4412814f3 vunpcklps xmm14, xmm10, xmm11
0196A3BF c4e279184704 vbroadcastss xmm0, dword ptr [rdi + 4]
0196A3C5 c4e27918771c vbroadcastss xmm6, dword ptr [rdi + 0x1c]
0196A3CB c4e279187f2c vbroadcastss xmm7, dword ptr [rdi + 0x2c]
0196A3D1 c4e27918573c vbroadcastss xmm2, dword ptr [rdi + 0x3c]
0196A3D7 c5b859c8 vmulps xmm1, xmm8, xmm0
0196A3DB c4e27918470c vbroadcastss xmm0, dword ptr [rdi + 0xc]
0196A3E1 c4e201b8c8 vfmadd231ps xmm1, xmm15, xmm0
0196A3E6 c4e2791807 vbroadcastss xmm0, dword ptr [rdi]
0196A3EB c4e229b8c8 vfmadd231ps xmm1, xmm10, xmm0
0196A3F0 c4e279184708 vbroadcastss xmm0, dword ptr [rdi + 8]
0196A3F6 c4e221b8c8 vfmadd231ps xmm1, xmm11, xmm0
0196A3FB c4e279184714 vbroadcastss xmm0, dword ptr [rdi + 0x14]
0196A401 c5b859c0 vmulps xmm0, xmm8, xmm0
0196A405 c4e201b8c6 vfmadd231ps xmm0, xmm15, xmm6
0196A40A c4e279187710 vbroadcastss xmm6, dword ptr [rdi + 0x10]
0196A410 c4e229b8c6 vfmadd231ps xmm0, xmm10, xmm6
0196A415 c4e279187718 vbroadcastss xmm6, dword ptr [rdi + 0x18]
0196A41B c4e221b8c6 vfmadd231ps xmm0, xmm11, xmm6
0196A420 c4e279187724 vbroadcastss xmm6, dword ptr [rdi + 0x24]
0196A426 c5b859f6 vmulps xmm6, xmm8, xmm6
0196A42A c4e201b8f7 vfmadd231ps xmm6, xmm15, xmm7
0196A42F c4e279187f20 vbroadcastss xmm7, dword ptr [rdi + 0x20]
0196A435 c4e229b8f7 vfmadd231ps xmm6, xmm10, xmm7
0196A43A c4e279187f28 vbroadcastss xmm7, dword ptr [rdi + 0x28]
0196A440 c4e221b8f7 vfmadd231ps xmm6, xmm11, xmm7
0196A445 c4e279187f34 vbroadcastss xmm7, dword ptr [rdi + 0x34]
0196A44B c5b859ff vmulps xmm7, xmm8, xmm7
0196A44F c4e201b8fa vfmadd231ps xmm7, xmm15, xmm2
0196A454 c4e279185730 vbroadcastss xmm2, dword ptr [rdi + 0x30]
0196A45A c4e229b8fa vfmadd231ps xmm7, xmm10, xmm2
0196A45F c4e279185738 vbroadcastss xmm2, dword ptr [rdi + 0x38]
0196A465 c5f8118f10050000 vmovups xmmword ptr [rdi + 0x510], xmm1
0196A46D c5f8118720050000 vmovups xmmword ptr [rdi + 0x520], xmm0
0196A475 c4c13814c7 vunpcklps xmm0, xmm8, xmm15
0196A47A c5f811b730050000 vmovups xmmword ptr [rdi + 0x530], xmm6
0196A482 c58814c8 vunpcklps xmm1, xmm14, xmm0
0196A486 c58815c0 vunpckhps xmm0, xmm14, xmm0
0196A48A c4e221b8fa vfmadd231ps xmm7, xmm11, xmm2
0196A48F c5f811bf40050000 vmovups xmmword ptr [rdi + 0x540], xmm7
0196A497 c5f8118f60050000 vmovups xmmword ptr [rdi + 0x560], xmm1
0196A49F c5f8118770050000 vmovups xmmword ptr [rdi + 0x570], xmm0
0196A4A7 c4c13815c7 vunpckhps xmm0, xmm8, xmm15
0196A4AC c4412815fb vunpckhps xmm15, xmm10, xmm11
0196A4B1 c58014c8 vunpcklps xmm1, xmm15, xmm0
0196A4B5 c58015c0 vunpckhps xmm0, xmm15, xmm0
0196A4B9 c5f8118f80050000 vmovups xmmword ptr [rdi + 0x580], xmm1
0196A4C1 c4c16015cd vunpckhps xmm1, xmm3, xmm13
0196A4C6 c4411057ed vxorps xmm13, xmm13, xmm13
0196A4CB c5f8118790050000 vmovups xmmword ptr [rdi + 0x590], xmm0
0196A4D3 c59814d1 vunpcklps xmm2, xmm12, xmm1
0196A4D7 c59815c9 vunpckhps xmm1, xmm12, xmm1
0196A4DB c5e859f2 vmulps xmm6, xmm2, xmm2
0196A4DF c5f05cca vsubps xmm1, xmm1, xmm2
0196A4E3 c4c3490cf508 vblendps xmm6, xmm6, xmm13, 8
0196A4E9 c5cb7cf6 vhaddps xmm6, xmm6, xmm6
0196A4ED c5cb7cf6 vhaddps xmm6, xmm6, xmm6
0196A4F1 c5f852c6 vrsqrtps xmm0, xmm6
0196A4F5 c5f859f8 vmulps xmm7, xmm0, xmm0
0196A4F9 c5c059f6 vmulps xmm6, xmm7, xmm6
0196A4FD c5f059f9 vmulps xmm7, xmm1, xmm1
0196A501 c4c3410cfd08 vblendps xmm7, xmm7, xmm13, 8
0196A507 c46279182df4163108 vbroadcastss xmm13, dword ptr [rip + 0x83116f4]
0196A510 c5c37cff vhaddps xmm7, xmm7, xmm7
0196A514 c4c211aaf5 vfmsub213ps xmm6, xmm13, xmm13
0196A519 c5c37cff vhaddps xmm7, xmm7, xmm7
0196A51D c4e27998f0 vfmadd132ps xmm6, xmm0, xmm0
0196A522 c5c859c2 vmulps xmm0, xmm6, xmm2
0196A526 c5f852d7 vrsqrtps xmm2, xmm7
0196A52A c5f81187a0050000 vmovups xmmword ptr [rdi + 0x5a0], xmm0
0196A532 c5e859f2 vmulps xmm6, xmm2, xmm2
0196A536 c5c859f7 vmulps xmm6, xmm6, xmm7
0196A53A c4c211aaf5 vfmsub213ps xmm6, xmm13, xmm13
0196A53F c4e26998f2 vfmadd132ps xmm6, xmm2, xmm2
0196A544 c5c859c9 vmulps xmm1, xmm6, xmm1
0196A548 c5f8c6d100 vshufps xmm2, xmm0, xmm1, 0
0196A54D c5f8118fb0050000 vmovups xmmword ptr [rdi + 0x5b0], xmm1
0196A555 c5f8c6f155 vshufps xmm6, xmm0, xmm1, 0x55
0196A55A c5f8c6f9aa vshufps xmm7, xmm0, xmm1, 0xaa
0196A55F c5f8c6c1ff vshufps xmm0, xmm0, xmm1, 0xff
0196A564 c5e8c6cad8 vshufps xmm1, xmm2, xmm2, 0xd8
0196A569 c5f8c6c0d8 vshufps xmm0, xmm0, xmm0, 0xd8
0196A56E c5f8118f00060000 vmovups xmmword ptr [rdi + 0x600], xmm1
0196A576 c5c8c6ced8 vshufps xmm1, xmm6, xmm6, 0xd8
0196A57B c5c857f6 vxorps xmm6, xmm6, xmm6
0196A57F c5f8118f10060000 vmovups xmmword ptr [rdi + 0x610], xmm1
0196A587 c5c0c6cfd8 vshufps xmm1, xmm7, xmm7, 0xd8
0196A58C c5f8118f20060000 vmovups xmmword ptr [rdi + 0x620], xmm1
0196A594 c5f8118730060000 vmovups xmmword ptr [rdi + 0x630], xmm0
0196A59C c4e2791887b4020000 vbroadcastss xmm0, dword ptr [rdi + 0x2b4]
0196A5A5 c4e279188fbc020000 vbroadcastss xmm1, dword ptr [rdi + 0x2bc]
0196A5AE c5f859c5 vmulps xmm0, xmm0, xmm5
0196A5B2 c4e259b8c1 vfmadd231ps xmm0, xmm4, xmm1
0196A5B7 c4e279188fb0020000 vbroadcastss xmm1, dword ptr [rdi + 0x2b0]
0196A5C0 c4e271b8442410 vfmadd231ps xmm0, xmm1, xmmword ptr [rsp + 0x10]
0196A5C7 c4e279188fb8020000 vbroadcastss xmm1, dword ptr [rdi + 0x2b8]
0196A5D0 c578119790040000 vmovups xmmword ptr [rdi + 0x490], xmm10
0196A5D8 c5781187a0040000 vmovups xmmword ptr [rdi + 0x4a0], xmm8
0196A5E0 c578119fb0040000 vmovups xmmword ptr [rdi + 0x4b0], xmm11
0196A5E8 c4e271b8442430 vfmadd231ps xmm0, xmm1, xmmword ptr [rsp + 0x30]
0196A5EF c5f8c6c8ff vshufps xmm1, xmm0, xmm0, 0xff
0196A5F4 c5f8c6d050 vshufps xmm2, xmm0, xmm0, 0x50
0196A5F9 c4e27198155e321508 vfmadd132ps xmm2, xmm1, xmmword ptr [rip + 0x815325e]
0196A602 c5b059ca vmulps xmm1, xmm9, xmm2
0196A606 c5e015d0 vunpckhps xmm2, xmm3, xmm0
0196A60A c59814c2 vunpcklps xmm0, xmm12, xmm2
0196A60E c59815d2 vunpckhps xmm2, xmm12, xmm2
0196A612 c5e85cd0 vsubps xmm2, xmm2, xmm0
0196A616 c5b814d9 vunpcklps xmm3, xmm8, xmm1
0196A61A c5f8118fc0040000 vmovups xmmword ptr [rdi + 0x4c0], xmm1
0196A622 c5b815c9 vunpckhps xmm1, xmm8, xmm1
0196A626 c58814e3 vunpcklps xmm4, xmm14, xmm3
0196A62A c58815db vunpckhps xmm3, xmm14, xmm3
0196A62E c58014e9 vunpcklps xmm5, xmm15, xmm1
0196A632 c58015c9 vunpckhps xmm1, xmm15, xmm1
0196A636 c5f811a710040000 vmovups xmmword ptr [rdi + 0x410], xmm4
0196A63E c5f8119f20040000 vmovups xmmword ptr [rdi + 0x420], xmm3
0196A646 c5f859d8 vmulps xmm3, xmm0, xmm0
0196A64A c5f811af30040000 vmovups xmmword ptr [rdi + 0x430], xmm5
0196A652 c5f8118f40040000 vmovups xmmword ptr [rdi + 0x440], xmm1
0196A65A c4e3610cde08 vblendps xmm3, xmm3, xmm6, 8
0196A660 c5e37cdb vhaddps xmm3, xmm3, xmm3
0196A664 c5e37cdb vhaddps xmm3, xmm3, xmm3
0196A668 c5f852cb vrsqrtps xmm1, xmm3
0196A66C c5f059e1 vmulps xmm4, xmm1, xmm1
0196A670 c5d859db vmulps xmm3, xmm4, xmm3
0196A674 c5e859e2 vmulps xmm4, xmm2, xmm2
0196A678 c4e3590ce608 vblendps xmm4, xmm4, xmm6, 8
0196A67E c4c211aadd vfmsub213ps xmm3, xmm13, xmm13
0196A683 c5db7ce4 vhaddps xmm4, xmm4, xmm4
0196A687 c4e27198d9 vfmadd132ps xmm3, xmm1, xmm1
0196A68C c5db7ce4 vhaddps xmm4, xmm4, xmm4
0196A690 c5e059c0 vmulps xmm0, xmm3, xmm0
0196A694 c5f8118750040000 vmovups xmmword ptr [rdi + 0x450], xmm0
0196A69C c5f852cc vrsqrtps xmm1, xmm4
0196A6A0 c5f059d9 vmulps xmm3, xmm1, xmm1
0196A6A4 c5e059dc vmulps xmm3, xmm3, xmm4
0196A6A8 c4c211aadd vfmsub213ps xmm3, xmm13, xmm13
0196A6AD c4e27198d9 vfmadd132ps xmm3, xmm1, xmm1
0196A6B2 c5e059ca vmulps xmm1, xmm3, xmm2
0196A6B6 c5f8c6d955 vshufps xmm3, xmm0, xmm1, 0x55
0196A6BB c5f8c6d100 vshufps xmm2, xmm0, xmm1, 0
0196A6C0 c5f8c6e1aa vshufps xmm4, xmm0, xmm1, 0xaa
0196A6C5 c5f8c6c1ff vshufps xmm0, xmm0, xmm1, 0xff
0196A6CA c5f8118f60040000 vmovups xmmword ptr [rdi + 0x460], xmm1
0196A6D2 c5e8c6cad8 vshufps xmm1, xmm2, xmm2, 0xd8
0196A6D7 c5e0c6dbd8 vshufps xmm3, xmm3, xmm3, 0xd8
0196A6DC c5d8c6d4d8 vshufps xmm2, xmm4, xmm4, 0xd8
0196A6E1 c5f8c6c0d8 vshufps xmm0, xmm0, xmm0, 0xd8
0196A6E6 c5f8118fd0040000 vmovups xmmword ptr [rdi + 0x4d0], xmm1
0196A6EE c5f8119fe0040000 vmovups xmmword ptr [rdi + 0x4e0], xmm3
0196A6F6 c5f81197f0040000 vmovups xmmword ptr [rdi + 0x4f0], xmm2
0196A6FE c5f8118700050000 vmovups xmmword ptr [rdi + 0x500], xmm0
0196A706 0f85ac080000 jne 0x196afb8
0196A70C 64488b042500000000 mov rax, qword ptr fs:[0]
0196A715 4839b8e0ffffff cmp qword ptr [rax - 0x20], rdi
0196A71C 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
0196A723 0f94c1 sete cl
0196A726 4885db test rbx, rbx
0196A729 0f95c0 setne al
0196A72C 20c8 and al, cl
0196A72E 3c01 cmp al, 1
0196A730 7420 je 0x196a752
0196A732 498b00 mov rax, qword ptr [r8]
0196A735 483b8424e0020000 cmp rax, qword ptr [rsp + 0x2e0]
0196A73D 0f8572070000 jne 0x196aeb5
0196A743 488d65d8 lea rsp, [rbp - 0x28]
0196A747 5b pop rbx
0196A748 415c pop r12
0196A74A 415d pop r13
0196A74C 415e pop r14
0196A74E 415f pop r15
0196A750 5d pop rbp
0196A751 c3 ret
0196A752 80bf1607000001 cmp byte ptr [rdi + 0x716], 1
0196A759 0f8575080000 jne 0x196afd4
0196A75F c5fa6fa700040000 vmovdqu xmm4, xmmword ptr [rdi + 0x400]
0196A767 c4e259000560071408 vpshufb xmm0, xmm4, xmmword ptr [rip + 0x8140760]
0196A770 4c63b310210100 movsxd r14, dword ptr [rbx + 0x12110]
0196A777 8b8b14210100 mov ecx, dword ptr [rbx + 0x12114]
0196A77D 488d156c5ca60c lea rdx, [rip + 0xca65c6c]
0196A784 488d8740020000 lea rax, [rdi + 0x240]
0196A78B 4c8d3d8e5ca60c lea r15, [rip + 0xca65c8e]
0196A792 4c8d9f00030000 lea r11, [rdi + 0x300]
0196A799 42390cb2 cmp dword ptr [rdx + r14*4], ecx
0196A79D 42890cb2 mov dword ptr [rdx + r14*4], ecx
0196A7A1 c5fc104820 vmovups ymm1, ymmword ptr [rax + 0x20]
0196A7A6 c5f972e010 vpsrad xmm0, xmm0, 0x10
0196A7AB c5f85bc0 vcvtdq2ps xmm0, xmm0
0196A7AF c4e2599e05c8131408 vfnmsub132ps xmm0, xmm4, xmmword ptr [rip + 0x81413c8]
0196A7B8 400f95c6 setne sil
0196A7BC 85c9 test ecx, ecx
0196A7BE 410f94c2 sete r10b
0196A7C2 4108f2 or r10b, sil
0196A7C5 c4e379212d0dfb300830 vinsertps xmm5, xmm0, dword ptr [rip + 0x830fb0d], 0x30
0196A7CF c5fc1000 vmovups ymm0, ymmword ptr [rax]
0196A7D3 c5fc118c2480020000 vmovups ymmword ptr [rsp + 0x280], ymm1
0196A7DC 4c89f0 mov rax, r14
0196A7DF 48c1e007 shl rax, 7
0196A7E3 4901c7 add r15, rax
0196A7E6 c5fc11842460020000 vmovups ymmword ptr [rsp + 0x260], ymm0
0196A7EF c5fc108740030000 vmovups ymm0, ymmword ptr [rdi + 0x340]
0196A7F7 c5fc108f60030000 vmovups ymm1, ymmword ptr [rdi + 0x360]
0196A7FF c5fc118424a0020000 vmovups ymmword ptr [rsp + 0x2a0], ymm0
0196A808 c5fc118c24c0020000 vmovups ymmword ptr [rsp + 0x2c0], ymm1
0196A811 4584d2 test r10b, r10b
0196A814 7537 jne 0x196a84d
0196A816 31c0 xor eax, eax
0196A818 c4c17e6f0407 vmovdqu ymm0, ymmword ptr [r15 + rax]
0196A81E c5fd76840460020000 vpcmpeqd ymm0, ymm0, ymmword ptr [rsp + rax + 0x260]
0196A827 c5fc50c8 vmovmskps ecx, ymm0
0196A82B 81f1ff000000 xor ecx, 0xff
0196A831 0f94c2 sete dl
0196A834 4883f860 cmp rax, 0x60
0196A838 400f95c6 setne sil
0196A83C 4883c020 add rax, 0x20
0196A840 4084f2 test dl, sil
0196A843 75d3 jne 0x196a818
0196A845 84c9 test cl, cl
0196A847 0f84b7000000 je 0x196a904
0196A84D c5fc10842460020000 vmovups ymm0, ymmword ptr [rsp + 0x260]
0196A856 c5fc108c2480020000 vmovups ymm1, ymmword ptr [rsp + 0x280]
0196A85F c5fc109424a0020000 vmovups ymm2, ymmword ptr [rsp + 0x2a0]
0196A868 c5fc109c24c0020000 vmovups ymm3, ymmword ptr [rsp + 0x2c0]
0196A871 440fb72d9774a60c movzx r13d, word ptr [rip + 0xca67497]
0196A879 c4c17c115f60 vmovups ymmword ptr [r15 + 0x60], ymm3
0196A87F c4c17c115740 vmovups ymmword ptr [r15 + 0x40], ymm2
0196A885 c4c17c114f20 vmovups ymmword ptr [r15 + 0x20], ymm1
0196A88B c4c17c1107 vmovups ymmword ptr [r15], ymm0
0196A890 4d85ed test r13, r13
0196A893 746f je 0x196a904
0196A895 4589ec mov r12d, r13d
0196A898 41c1ec02 shr r12d, 2
0196A89C 4a8b84e380e70000 mov rax, qword ptr [rbx + r12*8 + 0xe780]
0196A8A4 4885c0 test rax, rax
0196A8A7 742d je 0x196a8d6
0196A8A9 482b05e044a50c sub rax, qword ptr [rip + 0xca544e0]
0196A8B0 8b0dee44a50c mov ecx, dword ptr [rip + 0xca544ee]
0196A8B6 31d2 xor edx, edx
0196A8B8 48f7f1 div rcx
0196A8BB 488b0dd644a50c mov rcx, qword ptr [rip + 0xca544d6]
0196A8C2 89c0 mov eax, eax
0196A8C4 488d0480 lea rax, [rax + rax*4]
0196A8C8 48c1e004 shl rax, 4
0196A8CC ff4c0120 dec dword ptr [rcx + rax + 0x20]
0196A8D0 0f84db040000 je 0x196adb1
0196A8D6 4180e503 and r13b, 3
0196A8DA b801000000 mov eax, 1
0196A8DF 4ac784e380e7000000000000 mov qword ptr [rbx + r12*8 + 0xe780], 0
0196A8EB 4e897ce340 mov qword ptr [rbx + r12*8 + 0x40], r15
0196A8F0 6642c78463006200008000 mov word ptr [rbx + r12*2 + 0x6200], 0x80
0196A8FB c4e291f7c0 shlx rax, rax, r13
0196A900 48094320 or qword ptr [rbx + 0x20], rax
0196A904 c4c17c1001 vmovups ymm0, ymmword ptr [r9]
0196A909 c4c17c104920 vmovups ymm1, ymmword ptr [r9 + 0x20]
0196A90F 4969c6e0010000 imul rax, r14, 0x1e0
0196A916 4c8d350360a60c lea r14, [rip + 0xca66003]
0196A91D 4901c6 add r14, rax
0196A920 c5fc118c24a0000000 vmovups ymmword ptr [rsp + 0xa0], ymm1
0196A929 c5fc11842480000000 vmovups ymmword ptr [rsp + 0x80], ymm0
0196A932 c5fc1087c0020000 vmovups ymm0, ymmword ptr [rdi + 0x2c0]
0196A93A c5fc108fe0020000 vmovups ymm1, ymmword ptr [rdi + 0x2e0]
0196A942 c5fc118424c0000000 vmovups ymmword ptr [rsp + 0xc0], ymm0
0196A94B c5fc118c24e0000000 vmovups ymmword ptr [rsp + 0xe0], ymm1
0196A954 c4c17c1003 vmovups ymm0, ymmword ptr [r11]
0196A959 c4c17c104b20 vmovups ymm1, ymmword ptr [r11 + 0x20]
0196A95F c5fc11842400010000 vmovups ymmword ptr [rsp + 0x100], ymm0
0196A968 c5fc118c2420010000 vmovups ymmword ptr [rsp + 0x120], ymm1
0196A971 c5f811ac2440010000 vmovups xmmword ptr [rsp + 0x140], xmm5
0196A97A c5f811a42450010000 vmovups xmmword ptr [rsp + 0x150], xmm4
0196A983 c5fc108780030000 vmovups ymm0, ymmword ptr [rdi + 0x380]
0196A98B c5fc108fa0030000 vmovups ymm1, ymmword ptr [rdi + 0x3a0]
0196A993 c5fc118c2480010000 vmovups ymmword ptr [rsp + 0x180], ymm1
0196A99C c5fc11842460010000 vmovups ymmword ptr [rsp + 0x160], ymm0
0196A9A5 c5fc1087c0030000 vmovups ymm0, ymmword ptr [rdi + 0x3c0]
0196A9AD c5fc108fe0030000 vmovups ymm1, ymmword ptr [rdi + 0x3e0]
0196A9B5 c5fc118424a0010000 vmovups ymmword ptr [rsp + 0x1a0], ymm0
0196A9BE c5fc118c24c0010000 vmovups ymmword ptr [rsp + 0x1c0], ymm1
0196A9C7 c4e279188f80020000 vbroadcastss xmm1, dword ptr [rdi + 0x280]
0196A9D0 c5f81087c0020000 vmovups xmm0, xmmword ptr [rdi + 0x2c0]
0196A9D8 c4e27918b788020000 vbroadcastss xmm6, dword ptr [rdi + 0x288]
0196A9E1 c5f81097e0020000 vmovups xmm2, xmmword ptr [rdi + 0x2e0]
0196A9E9 c5f810a7d0020000 vmovups xmm4, xmmword ptr [rdi + 0x2d0]
0196A9F1 c4e27918af84020000 vbroadcastss xmm5, dword ptr [rdi + 0x284]
0196A9FA c5f8109ff0020000 vmovups xmm3, xmmword ptr [rdi + 0x2f0]
0196AA02 c4627918879c020000 vbroadcastss xmm8, dword ptr [rdi + 0x29c]
0196AA0B c4e27918bf8c020000 vbroadcastss xmm7, dword ptr [rdi + 0x28c]
0196AA14 c46279188fac020000 vbroadcastss xmm9, dword ptr [rdi + 0x2ac]
0196AA1D c462791897bc020000 vbroadcastss xmm10, dword ptr [rdi + 0x2bc]
0196AA26 c5f059c8 vmulps xmm1, xmm1, xmm0
0196AA2A c4e269b8ce vfmadd231ps xmm1, xmm2, xmm6
0196AA2F c4e27918b794020000 vbroadcastss xmm6, dword ptr [rdi + 0x294]
0196AA38 c4e259b8cd vfmadd231ps xmm1, xmm4, xmm5
0196AA3D c4e27918af90020000 vbroadcastss xmm5, dword ptr [rdi + 0x290]
0196AA46 c5c859f4 vmulps xmm6, xmm6, xmm4
0196AA4A c4c261b8f0 vfmadd231ps xmm6, xmm3, xmm8
0196AA4F c4e261b8cf vfmadd231ps xmm1, xmm3, xmm7
0196AA54 c4e27918bf98020000 vbroadcastss xmm7, dword ptr [rdi + 0x298]
0196AA5D c462791887a8020000 vbroadcastss xmm8, dword ptr [rdi + 0x2a8]
0196AA66 c4e279b8f5 vfmadd231ps xmm6, xmm0, xmm5
0196AA6B c4e27918afa0020000 vbroadcastss xmm5, dword ptr [rdi + 0x2a0]
0196AA74 c4e269b8f7 vfmadd231ps xmm6, xmm2, xmm7
0196AA79 c4e27918bfa4020000 vbroadcastss xmm7, dword ptr [rdi + 0x2a4]
0196AA82 c5c059fc vmulps xmm7, xmm7, xmm4
0196AA86 c4c261b8f9 vfmadd231ps xmm7, xmm3, xmm9
0196AA8B c46279188fb8020000 vbroadcastss xmm9, dword ptr [rdi + 0x2b8]
0196AA94 c4e279b8fd vfmadd231ps xmm7, xmm0, xmm5
0196AA99 c4e27918afb0020000 vbroadcastss xmm5, dword ptr [rdi + 0x2b0]
0196AAA2 c4c269b8f8 vfmadd231ps xmm7, xmm2, xmm8
0196AAA7 c462791887b4020000 vbroadcastss xmm8, dword ptr [rdi + 0x2b4]
0196AAB0 c5f8118c24e0010000 vmovups xmmword ptr [rsp + 0x1e0], xmm1
0196AAB9 c5f811b424f0010000 vmovups xmmword ptr [rsp + 0x1f0], xmm6
0196AAC2 c5f811bc2400020000 vmovups xmmword ptr [rsp + 0x200], xmm7
0196AACB c5b859e4 vmulps xmm4, xmm8, xmm4
0196AACF c4c261b8e2 vfmadd231ps xmm4, xmm3, xmm10
0196AAD4 c4e279b8e5 vfmadd231ps xmm4, xmm0, xmm5
0196AAD9 c4c269b8e1 vfmadd231ps xmm4, xmm2, xmm9
0196AADE c5f811a42410020000 vmovups xmmword ptr [rsp + 0x210], xmm4
0196AAE7 c4e279189780030000 vbroadcastss xmm2, dword ptr [rdi + 0x380]
0196AAF0 c5f81087c0030000 vmovups xmm0, xmmword ptr [rdi + 0x3c0]
0196AAF8 c4e27918b788030000 vbroadcastss xmm6, dword ptr [rdi + 0x388]
0196AB01 c5f8108fe0030000 vmovups xmm1, xmmword ptr [rdi + 0x3e0]
0196AB09 c5f8109fd0030000 vmovups xmm3, xmmword ptr [rdi + 0x3d0]
0196AB11 c4e27918af84030000 vbroadcastss xmm5, dword ptr [rdi + 0x384]
0196AB1A c5f810a7f0030000 vmovups xmm4, xmmword ptr [rdi + 0x3f0]
0196AB22 c4627918879c030000 vbroadcastss xmm8, dword ptr [rdi + 0x39c]
0196AB2B c4e27918bf8c030000 vbroadcastss xmm7, dword ptr [rdi + 0x38c]
0196AB34 c46279188fac030000 vbroadcastss xmm9, dword ptr [rdi + 0x3ac]
0196AB3D c46279189fb4030000 vbroadcastss xmm11, dword ptr [rdi + 0x3b4]
0196AB46 c462791897bc030000 vbroadcastss xmm10, dword ptr [rdi + 0x3bc]
0196AB4F c5e859d0 vmulps xmm2, xmm2, xmm0
0196AB53 c4e271b8d6 vfmadd231ps xmm2, xmm1, xmm6
0196AB58 c4e27918b794030000 vbroadcastss xmm6, dword ptr [rdi + 0x394]
0196AB61 c4e261b8d5 vfmadd231ps xmm2, xmm3, xmm5
0196AB66 c4e27918af90030000 vbroadcastss xmm5, dword ptr [rdi + 0x390]
0196AB6F c5c859f3 vmulps xmm6, xmm6, xmm3
0196AB73 c4c259b8f0 vfmadd231ps xmm6, xmm4, xmm8
0196AB78 c4e259b8d7 vfmadd231ps xmm2, xmm4, xmm7
0196AB7D c4e27918bf98030000 vbroadcastss xmm7, dword ptr [rdi + 0x398]
0196AB86 c462791887a8030000 vbroadcastss xmm8, dword ptr [rdi + 0x3a8]
0196AB8F c4e279b8f5 vfmadd231ps xmm6, xmm0, xmm5
0196AB94 c4e27918afa0030000 vbroadcastss xmm5, dword ptr [rdi + 0x3a0]
0196AB9D c4e271b8f7 vfmadd231ps xmm6, xmm1, xmm7
0196ABA2 c4e27918bfa4030000 vbroadcastss xmm7, dword ptr [rdi + 0x3a4]
0196ABAB c5c059fb vmulps xmm7, xmm7, xmm3
0196ABAF c5a059db vmulps xmm3, xmm11, xmm3
0196ABB3 c4c259b8f9 vfmadd231ps xmm7, xmm4, xmm9
0196ABB8 c4c259b8da vfmadd231ps xmm3, xmm4, xmm10
0196ABBD c46279188fb8030000 vbroadcastss xmm9, dword ptr [rdi + 0x3b8]
0196ABC6 c4e279b8fd vfmadd231ps xmm7, xmm0, xmm5
0196ABCB c4e27918afb0030000 vbroadcastss xmm5, dword ptr [rdi + 0x3b0]
0196ABD4 c5f811942420020000 vmovups xmmword ptr [rsp + 0x220], xmm2
0196ABDD c5f811b42430020000 vmovups xmmword ptr [rsp + 0x230], xmm6
0196ABE6 c4c271b8f8 vfmadd231ps xmm7, xmm1, xmm8
0196ABEB c4e279b8dd vfmadd231ps xmm3, xmm0, xmm5
0196ABF0 c5f811bc2440020000 vmovups xmmword ptr [rsp + 0x240], xmm7
0196ABF9 c4c271b8d9 vfmadd231ps xmm3, xmm1, xmm9
0196ABFE c5f8119c2450020000 vmovups xmmword ptr [rsp + 0x250], xmm3
0196AC07 4584d2 test r10b, r10b
0196AC0A 7539 jne 0x196ac45
0196AC0C 31c0 xor eax, eax
0196AC0E c4c17e6f0406 vmovdqu ymm0, ymmword ptr [r14 + rax]
0196AC14 c5fd76840480000000 vpcmpeqd ymm0, ymm0, ymmword ptr [rsp + rax + 0x80]
0196AC1D c5fc50c8 vmovmskps ecx, ymm0
0196AC21 81f1ff000000 xor ecx, 0xff
0196AC27 0f94c2 sete dl
0196AC2A 483dc0010000 cmp rax, 0x1c0
0196AC30 400f95c6 setne sil
0196AC34 4883c020 add rax, 0x20
0196AC38 4084f2 test dl, sil
0196AC3B 75d1 jne 0x196ac0e
0196AC3D 84c9 test cl, cl
0196AC3F 0f84a0000000 je 0x196ace5
0196AC45 48897c2430 mov qword ptr [rsp + 0x30], rdi
0196AC4A 488db42480000000 lea rsi, [rsp + 0x80]
0196AC52 bae0010000 mov edx, 0x1e0
0196AC57 4c89f7 mov rdi, r14
0196AC5A 4d89c4 mov r12, r8
0196AC5D e8decb5f07 call 0x8f67840
0196AC62 488b7c2430 mov rdi, qword ptr [rsp + 0x30]
0196AC67 440fb73da370a60c movzx r15d, word ptr [rip + 0xca670a3]
0196AC6F 4d89e0 mov r8, r12
0196AC72 4d85ff test r15, r15
0196AC75 746e je 0x196ace5
0196AC77 4589fd mov r13d, r15d
0196AC7A 41c1ed02 shr r13d, 2
0196AC7E 4a8b84ebc0da0000 mov rax, qword ptr [rbx + r13*8 + 0xdac0]
0196AC86 4885c0 test rax, rax
0196AC89 7429 je 0x196acb4
0196AC8B 482b05fe40a50c sub rax, qword ptr [rip + 0xca540fe]
0196AC92 8b0d0c41a50c mov ecx, dword ptr [rip + 0xca5410c]
0196AC98 31d2 xor edx, edx
0196AC9A 48f7f1 div rcx
0196AC9D 488b0df440a50c mov rcx, qword ptr [rip + 0xca540f4]
0196ACA4 89c0 mov eax, eax
0196ACA6 488d0480 lea rax, [rax + rax*4]
0196ACAA 48c1e004 shl rax, 4
0196ACAE ff4c0120 dec dword ptr [rcx + rax + 0x20]
0196ACB2 745c je 0x196ad10
0196ACB4 4180e703 and r15b, 3
0196ACB8 b800100000 mov eax, 0x1000
0196ACBD 4ac784ebc0da000000000000 mov qword ptr [rbx + r13*8 + 0xdac0], 0
0196ACC9 4e89b4eb40550000 mov qword ptr [rbx + r13*8 + 0x5540], r14
0196ACD1 6642c7846b80700000e001 mov word ptr [rbx + r13*2 + 0x7080], 0x1e0
0196ACDC c4e281f7c0 shlx rax, rax, r15
0196ACE1 48094320 or qword ptr [rbx + 0x20], rax
0196ACE5 83bfc406000000 cmp dword ptr [rdi + 0x6c4], 0
0196ACEC 7512 jne 0x196ad00
0196ACEE 8b87c0060000 mov eax, dword ptr [rdi + 0x6c0]
0196ACF4 3b87c8060000 cmp eax, dword ptr [rdi + 0x6c8]
0196ACFA 0f8432faffff je 0x196a732
0196AD00 4c89c3 mov rbx, r8
0196AD03 e828290000 call 0x196d630
0196AD08 488b03 mov rax, qword ptr [rbx]
0196AD0B e925faffff jmp 0x196a735
0196AD10 4801c1 add rcx, rax
0196AD13 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0196AD1B 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0196AD22 488908 mov qword ptr [rax], rcx
0196AD25 4883c138 add rcx, 0x38
0196AD29 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0196AD30 ff8388210100 inc dword ptr [rbx + 0x12188]
0196AD36 488bb318210100 mov rsi, qword ptr [rbx + 0x12118]
0196AD3D 8b06 mov eax, dword ptr [rsi]
0196AD3F a90000000c test eax, 0xc000000
0196AD44 0f856affffff jne 0x196acb4
0196AD4A 8b05d8922309 mov eax, dword ptr [rip + 0x92392d8]
0196AD50 8b0e mov ecx, dword ptr [rsi]
0196AD52 0fb6cd movzx ecx, ch
0196AD55 d1e8 shr eax, 1
0196AD57 39c1 cmp ecx, eax
0196AD59 7723 ja 0x196ad7e
0196AD5B 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0196AD61 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0196AD67 31d2 xor edx, edx
0196AD69 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0196AD6F 0f42d0 cmovb edx, eax
0196AD72 d1e8 shr eax, 1
0196AD74 01d1 add ecx, edx
0196AD76 39c1 cmp ecx, eax
0196AD78 0f8636ffffff jbe 0x196acb4
0196AD7E 4889742410 mov qword ptr [rsp + 0x10], rsi
0196AD83 b90000000e mov ecx, 0xe000000
0196AD88 8b06 mov eax, dword ptr [rsi]
0196AD8A 21c8 and eax, ecx
0196AD8C 3d00000002 cmp eax, 0x2000000
0196AD91 0f8525010000 jne 0x196aebc
0196AD97 4889df mov rdi, rbx
0196AD9A be01000000 mov esi, 1
0196AD9F e8dcc388ff call 0x11f7180
0196ADA4 488b7c2430 mov rdi, qword ptr [rsp + 0x30]
0196ADA9 4d89e0 mov r8, r12
0196ADAC e903ffffff jmp 0x196acb4
0196ADB1 4801c1 add rcx, rax
0196ADB4 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0196ADBC 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0196ADC3 488908 mov qword ptr [rax], rcx
0196ADC6 4883c138 add rcx, 0x38
0196ADCA 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0196ADD1 ff8388210100 inc dword ptr [rbx + 0x12188]
0196ADD7 488bb318210100 mov rsi, qword ptr [rbx + 0x12118]
0196ADDE 8b06 mov eax, dword ptr [rsi]
0196ADE0 a90000000c test eax, 0xc000000
0196ADE5 0f85ebfaffff jne 0x196a8d6
0196ADEB 8b0537922309 mov eax, dword ptr [rip + 0x9239237]
0196ADF1 8b0e mov ecx, dword ptr [rsi]
0196ADF3 0fb6cd movzx ecx, ch
0196ADF6 d1e8 shr eax, 1
0196ADF8 39c1 cmp ecx, eax
0196ADFA 7723 ja 0x196ae1f
0196ADFC 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0196AE02 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0196AE08 31d2 xor edx, edx
0196AE0A 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0196AE10 0f42d0 cmovb edx, eax
0196AE13 d1e8 shr eax, 1
0196AE15 01d1 add ecx, edx
0196AE17 39c1 cmp ecx, eax
0196AE19 0f86b7faffff jbe 0x196a8d6
0196AE1F c5f8296c2460 vmovaps xmmword ptr [rsp + 0x60], xmm5
0196AE25 4c895c2458 mov qword ptr [rsp + 0x58], r11
0196AE2A c5f829642470 vmovaps xmmword ptr [rsp + 0x70], xmm4
0196AE30 4488542440 mov byte ptr [rsp + 0x40], r10b
0196AE35 4c894c2410 mov qword ptr [rsp + 0x10], r9
0196AE3A 48897c2430 mov qword ptr [rsp + 0x30], rdi
0196AE3F 4889742428 mov qword ptr [rsp + 0x28], rsi
0196AE44 b90000000e mov ecx, 0xe000000
0196AE49 8b06 mov eax, dword ptr [rsi]
0196AE4B 21c8 and eax, ecx
0196AE4D 3d00000002 cmp eax, 0x2000000
0196AE52 0f85cf000000 jne 0x196af27
0196AE58 4889df mov rdi, rbx
0196AE5B be01000000 mov esi, 1
0196AE60 e81bc388ff call 0x11f7180
0196AE65 c5f828642470 vmovaps xmm4, xmmword ptr [rsp + 0x70]
0196AE6B c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
0196AE71 488b7c2430 mov rdi, qword ptr [rsp + 0x30]
0196AE76 4c8b052bf1a708 mov r8, qword ptr [rip + 0x8a7f12b]
0196AE7D 4c8b4c2410 mov r9, qword ptr [rsp + 0x10]
0196AE82 448a542440 mov r10b, byte ptr [rsp + 0x40]
0196AE87 4c8b5c2458 mov r11, qword ptr [rsp + 0x58]
0196AE8C e945faffff jmp 0x196a8d6
0196AE91 c57811a780020000 vmovups xmmword ptr [rdi + 0x280], xmm12
0196AE99 c578119f90020000 vmovups xmmword ptr [rdi + 0x290], xmm11
0196AEA1 4c8d8f80020000 lea r9, [rdi + 0x280]
0196AEA8 c5781197a0020000 vmovups xmmword ptr [rdi + 0x2a0], xmm10
0196AEB0 e96af2ffff jmp 0x196a11f
0196AEB5 e846db5f07 call 0x8f68a00
0196AEBA 0f0b ud2
0196AEBC 64488b042500000000 mov rax, qword ptr fs:[0]
0196AEC5 488b7c2410 mov rdi, qword ptr [rsp + 0x10]
0196AECA 0fb690bcfeffff movzx edx, byte ptr [rax - 0x144]
0196AED1 8b0f mov ecx, dword ptr [rdi]
0196AED3 89d6 mov esi, edx
0196AED5 c1e61c shl esi, 0x1c
0196AED8 81c600000010 add esi, 0x10000000
0196AEDE 0fbae119 bt ecx, 0x19
0196AEE2 7232 jb 0x196af16
0196AEE4 4c8b442410 mov r8, qword ptr [rsp + 0x10]
0196AEE9 89cf mov edi, ecx
0196AEEB 89c8 mov eax, ecx
0196AEED 09f7 or edi, esi
0196AEEF f0410fb138 lock cmpxchg dword ptr [r8], edi
0196AEF4 39c1 cmp ecx, eax
0196AEF6 89c1 mov ecx, eax
0196AEF8 75e4 jne 0x196aede
0196AEFA 89d0 mov eax, edx
0196AEFC 488d0d4d3ca50c lea rcx, [rip + 0xca53c4d]
0196AF03 be01000000 mov esi, 1
0196AF08 31d2 xor edx, edx
0196AF0A 488b3cc1 mov rdi, qword ptr [rcx + rax*8]
0196AF0E 48ffcf dec rdi
0196AF11 e8dac65f07 call 0x8f675f0
0196AF16 488b442410 mov rax, qword ptr [rsp + 0x10]
0196AF1B b90000000e mov ecx, 0xe000000
0196AF20 8b00 mov eax, dword ptr [rax]
0196AF22 e963feffff jmp 0x196ad8a
0196AF27 64488b042500000000 mov rax, qword ptr fs:[0]
0196AF30 488b7c2428 mov rdi, qword ptr [rsp + 0x28]
0196AF35 0fb690bcfeffff movzx edx, byte ptr [rax - 0x144]
0196AF3C 8b0f mov ecx, dword ptr [rdi]
0196AF3E 89d6 mov esi, edx
0196AF40 c1e61c shl esi, 0x1c
0196AF43 81c600000010 add esi, 0x10000000
0196AF49 0fbae119 bt ecx, 0x19
0196AF4D 7232 jb 0x196af81
0196AF4F 4c8b442428 mov r8, qword ptr [rsp + 0x28]
0196AF54 89cf mov edi, ecx
0196AF56 89c8 mov eax, ecx
0196AF58 09f7 or edi, esi
0196AF5A f0410fb138 lock cmpxchg dword ptr [r8], edi
0196AF5F 39c1 cmp ecx, eax
0196AF61 89c1 mov ecx, eax
0196AF63 75e4 jne 0x196af49
0196AF65 89d0 mov eax, edx
0196AF67 488d0de23ba50c lea rcx, [rip + 0xca53be2]
0196AF6E be01000000 mov esi, 1
0196AF73 31d2 xor edx, edx
0196AF75 488b3cc1 mov rdi, qword ptr [rcx + rax*8]
0196AF79 48ffcf dec rdi
0196AF7C e86fc65f07 call 0x8f675f0
0196AF81 488b442428 mov rax, qword ptr [rsp + 0x28]
0196AF86 b90000000e mov ecx, 0xe000000
0196AF8B 8b00 mov eax, dword ptr [rax]
0196AF8D e9b9feffff jmp 0x196ae4b
0196AF92 c5f857c0 vxorps xmm0, xmm0, xmm0
0196AF96 c5d859c8 vmulps xmm1, xmm4, xmm0
0196AF9A c4e37908d103 vroundps xmm2, xmm1, 3
0196AFA0 c4e279180d2b0a3108 vbroadcastss xmm1, dword ptr [rip + 0x8310a2b]
0196AFA9 c5e859c9 vmulps xmm1, xmm2, xmm1
0196AFAD c4e3710cc004 vblendps xmm0, xmm1, xmm0, 4
0196AFB3 e978f2ffff jmp 0x196a230
0196AFB8 4889fb mov rbx, rdi
0196AFBB 4d89c7 mov r15, r8
0196AFBE 4d89cc mov r12, r9
0196AFC1 e83a5069fe call 0
0196AFC6 4d89e1 mov r9, r12
0196AFC9 4d89f8 mov r8, r15
0196AFCC 4889df mov rdi, rbx
0196AFCF e938f7ffff jmp 0x196a70c
0196AFD4 c5f857c0 vxorps xmm0, xmm0, xmm0
0196AFD8 c5f859442440 vmulps xmm0, xmm0, xmmword ptr [rsp + 0x40]
0196AFDE c4e279180ded093108 vbroadcastss xmm1, dword ptr [rip + 0x83109ed]
0196AFE7 4989ff mov r15, rdi
0196AFEA 4889df mov rdi, rbx
0196AFED 4c89f2 mov rdx, r14
0196AFF0 4c89c3 mov rbx, r8
0196AFF3 4c89fe mov rsi, r15
0196AFF6 c4e37908c003 vroundps xmm0, xmm0, 3
0196AFFC c5f859c9 vmulps xmm1, xmm0, xmm1
0196B000 c5fa5bc0 vcvttps2dq xmm0, xmm0
0196B004 c5f96bc0 vpackssdw xmm0, xmm0, xmm0
0196B008 c4e37121c034 vinsertps xmm0, xmm1, xmm0, 0x34
0196B00E e82dc07302 call 0x40a7040
0196B013 4989d8 mov r8, rbx
0196B016 4c89ff mov rdi, r15
0196B019 e9c7fcffff jmp 0x196ace5
