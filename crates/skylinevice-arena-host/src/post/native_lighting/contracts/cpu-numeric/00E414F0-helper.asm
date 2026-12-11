00E414F0 488b8f40030000                 mov rcx, qword ptr [rdi + 0x340]
00E414F7 b8ffffffff                     mov eax, 0xffffffff
00E414FC 4885c9                         test rcx, rcx
00E414FF 0f8481020000                   je 0xe41786
00E41505 55                             push rbp
00E41506 4157                           push r15
00E41508 4156                           push r14
00E4150A 4154                           push r12
00E4150C 53                             push rbx
00E4150D 448b4f7c                       mov r9d, dword ptr [rdi + 0x7c]
00E41511 448b8780000000                 mov r8d, dword ptr [rdi + 0x80]
00E41518 48639754030000                 movsxd rdx, dword ptr [rdi + 0x354]
00E4151F 4589ca                         mov r10d, r9d
00E41522 41c1ea1a                       shr r10d, 0x1a
00E41526 41f6c001                       test r8b, 1
00E4152A 410f94c3                       sete r11b
00E4152E 4520d3                         and r11b, r10b
00E41531 4885d2                         test rdx, rdx
00E41534 0f8839010000                   js 0xe41673
00E4153A 41f6c001                       test r8b, 1
00E4153E 0f852f010000                   jne 0xe41673
00E41544 488b1d754bdf0b                 mov rbx, qword ptr [rip + 0xbdf4b75]
00E4154B 448b158e98000b                 mov r10d, dword ptr [rip + 0xb00988e]
00E41552 80bb8d01000001                 cmp byte ptr [rbx + 0x18d], 1
00E41559 750d                           jne 0xe41568
00E4155B 80bb4801000000                 cmp byte ptr [rbx + 0x148], 0
00E41562 0f850b010000                   jne 0xe41673
00E41568 410fbae11a                     bt r9d, 0x1a
00E4156D 0f828a030000                   jb 0xe418fd
00E41573 4d69d280880000                 imul r10, r10, 0x8880
00E4157A 4c69f250010000                 imul r14, rdx, 0x150
00E41581 488d1da849010b                 lea rbx, [rip + 0xb0149a8]
00E41588 8baf84000000                   mov ebp, dword ptr [rdi + 0x84]
00E4158E 4c01d3                         add rbx, r10
00E41591 4d8d641e10                     lea r12, [r14 + rbx + 0x10]
00E41596 83fd02                         cmp ebp, 2
00E41599 0f85e8010000                   jne 0xe41787
00E4159F c4e279180d78a8e308             vbroadcastss xmm1, dword ptr [rip + 0x8e3a878]
00E415A8 c4c170574c2430                 vxorps xmm1, xmm1, xmmword ptr [r12 + 0x30]
00E415AF c5fa104760                     vmovss xmm0, dword ptr [rdi + 0x60]
00E415B4 c5fa5e4764                     vdivss xmm0, xmm0, dword ptr [rdi + 0x64]
00E415B9 c5e857d2                       vxorps xmm2, xmm2, xmm2
00E415BD c5f0594f20                     vmulps xmm1, xmm1, xmmword ptr [rdi + 0x20]
00E415C2 c4c17ac244240404               vcmpneqss xmm0, xmm0, dword ptr [r12 + 4]
00E415CA c4e3710cca08                   vblendps xmm1, xmm1, xmm2, 8
00E415D0 c4e279181583c1e308             vbroadcastss xmm2, dword ptr [rip + 0x8e3c183]
00E415D9 c5f37cc9                       vhaddps xmm1, xmm1, xmm1
00E415DD c4c1797ec2                     vmovd r10d, xmm0
00E415E2 c5f81007                       vmovups xmm0, xmmword ptr [rdi]
00E415E6 c4c178c244244000               vcmpeqps xmm0, xmm0, xmmword ptr [r12 + 0x40]
00E415EE c5f37cc9                       vhaddps xmm1, xmm1, xmm1
00E415F2 4183e201                       and r10d, 1
00E415F6 c5f0c2ca06                     vcmpnleps xmm1, xmm1, xmm2
00E415FB c4e2790ec9                     vtestps xmm1, xmm1
00E41600 0f94c3                         sete bl
00E41603 c5fa100d85ace308               vmovss xmm1, dword ptr [rip + 0x8e3ac85]
00E4160B c5f972f01f                     vpslld xmm0, xmm0, 0x1f
00E41610 c5f25f8f74030000               vmaxss xmm1, xmm1, dword ptr [rdi + 0x374]
00E41618 c5fa105740                     vmovss xmm2, dword ptr [rdi + 0x40]
00E4161D c57850f0                       vmovmskps r14d, xmm0
00E41621 c4c17a1044240c                 vmovss xmm0, dword ptr [r12 + 0xc]
00E41628 4180e607                       and r14b, 7
00E4162C 83fd04                         cmp ebp, 4
00E4162F 0f84d0020000                   je 0xe41905
00E41635 c5f25fca                       vmaxss xmm1, xmm1, xmm2
00E41639 458b2424                       mov r12d, dword ptr [r12]
00E4163D c5fac2c104                     vcmpneqss xmm0, xmm0, xmm1
00E41642 c4c1797ec7                     vmovd r15d, xmm0
00E41647 4183e701                       and r15d, 1
00E4164B 83fd01                         cmp ebp, 1
00E4164E 7447                           je 0xe41697
00E41650 83fd20                         cmp ebp, 0x20
00E41653 0f847e020000                   je 0xe418d7
00E41659 c5fa104760                     vmovss xmm0, dword ptr [rdi + 0x60]
00E4165E c5fa5e4764                     vdivss xmm0, xmm0, dword ptr [rdi + 0x64]
00E41663 41f6c102                       test r9b, 2
00E41667 740f                           je 0xe41678
00E41669 c5fa100d7797000b               vmovss xmm1, dword ptr [rip + 0xb009777]
00E41671 eb0d                           jmp 0xe41680
00E41673 4531d2                         xor r10d, r10d
00E41676 eb3a                           jmp 0xe416b2
00E41678 c5fa100dbc9fe308               vmovss xmm1, dword ptr [rip + 0x8e39fbc]
00E41680 c5f82ec1                       vucomiss xmm0, xmm1
00E41684 760c                           jbe 0xe41692
00E41686 31ed                           xor ebp, ebp
00E41688 410fbae01d                     bt r8d, 0x1d
00E4168D 83d502                         adc ebp, 2
00E41690 eb05                           jmp 0xe41697
00E41692 bd03000000                     mov ebp, 3
00E41697 4180fe07                       cmp r14b, 7
00E4169B 400f95c7                       setne dil
00E4169F 4139ec                         cmp r12d, ebp
00E416A2 400f95c5                       setne bpl
00E416A6 4008eb                         or bl, bpl
00E416A9 4108da                         or r10b, bl
00E416AC 4508fa                         or r10b, r15b
00E416AF 4108fa                         or r10b, dil
00E416B2 bf08010000                     mov edi, 0x108
00E416B7 c4c240f7d9                     bextr ebx, r9d, edi
00E416BC 8b3dd6d1120b                   mov edi, dword ptr [rip + 0xb12d1d6]
00E416C2 4408db                         or bl, r11b
00E416C5 80fb01                         cmp bl, 1
00E416C8 7566                           jne 0xe41730
00E416CA 4c69dfc03a0000                 imul r11, rdi, 0x3ac0
00E416D1 4c8d35d8d2000b                 lea r14, [rip + 0xb00d2d8]
00E416D8 4f8db43340020000               lea r14, [r11 + r14 + 0x240]
00E416E0 4531db                         xor r11d, r11d
00E416E3 493b4ef8                       cmp rcx, qword ptr [r14 - 8]
00E416E7 418b2e                         mov ebp, dword ptr [r14]
00E416EA 410f94c7                       sete r15b
00E416EE 0fbae50a                       bt ebp, 0xa
00E416F2 410f93c4                       setae r12b
00E416F6 4520fc                         and r12b, r15b
00E416F9 4180fc01                       cmp r12b, 1
00E416FD 7412                           je 0xe41711
00E416FF 49ffc3                         inc r11
00E41702 4981c6f0020000                 add r14, 0x2f0
00E41709 4983fb14                       cmp r11, 0x14
00E4170D 75d4                           jne 0xe416e3
00E4170F eb1f                           jmp 0xe41730
00E41711 4189ef                         mov r15d, ebp
00E41714 f7d5                           not ebp
00E41716 4183e704                       and r15d, 4
00E4171A 41c1ef02                       shr r15d, 2
00E4171E 40f6c542                       test bpl, 0x42
00E41722 400f94c5                       sete bpl
00E41726 4408fd                         or bpl, r15b
00E41729 74d4                           je 0xe416ff
00E4172B 4489d8                         mov eax, r11d
00E4172E eb4e                           jmp 0xe4177e
00E41730 4181e000001000                 and r8d, 0x100000
00E41737 4181e180000000                 and r9d, 0x80
00E4173E 4509c1                         or r9d, r8d
00E41741 743b                           je 0xe4177e
00E41743 83faff                         cmp edx, -1
00E41746 7455                           je 0xe4179d
00E41748 4c69cf80880000                 imul r9, rdi, 0x8880
00E4174F 488d3dda47010b                 lea rdi, [rip + 0xb0147da]
00E41756 4c01cf                         add rdi, r9
00E41759 4c69ca50010000                 imul r9, rdx, 0x150
00E41760 49398c3930010000               cmp qword ptr [r9 + rdi + 0x130], rcx
00E41768 7514                           jne 0xe4177e
00E4176A 4585c0                         test r8d, r8d
00E4176D 0f95c1                         setne cl
00E41770 4008f1                         or cl, sil
00E41773 0f8468010000                   je 0xe418e1
00E41779 83c214                         add edx, 0x14
00E4177C 89d0                           mov eax, edx
00E4177E 5b                             pop rbx
00E4177F 415c                           pop r12
00E41781 415e                           pop r14
00E41783 415f                           pop r15
00E41785 5d                             pop rbp
00E41786 c3                             ret
00E41787 c5f81007                       vmovups xmm0, xmmword ptr [rdi]
00E4178B c4c178c244244000               vcmpeqps xmm0, xmm0, xmmword ptr [r12 + 0x40]
00E41793 4531d2                         xor r10d, r10d
00E41796 31db                           xor ebx, ebx
00E41798 e966feffff                     jmp 0xe41603
00E4179D 84db                           test bl, bl
00E4179F 75dd                           jne 0xe4177e
00E417A1 4869c7c03a0000                 imul rax, rdi, 0x3ac0
00E417A8 488d1501d2000b                 lea rdx, [rip + 0xb00d201]
00E417AF 483b8c1038020000               cmp rcx, qword ptr [rax + rdx + 0x238]
00E417B7 0f8476010000                   je 0xe41933
00E417BD 4869f7c03a0000                 imul rsi, rdi, 0x3ac0
00E417C4 483b8c1628050000               cmp rcx, qword ptr [rsi + rdx + 0x528]
00E417CC 0f8468010000                   je 0xe4193a
00E417D2 483b8c1618080000               cmp rcx, qword ptr [rsi + rdx + 0x818]
00E417DA 0f8464010000                   je 0xe41944
00E417E0 483b8c16080b0000               cmp rcx, qword ptr [rsi + rdx + 0xb08]
00E417E8 0f8460010000                   je 0xe4194e
00E417EE 483b8c16f80d0000               cmp rcx, qword ptr [rsi + rdx + 0xdf8]
00E417F6 0f845c010000                   je 0xe41958
00E417FC 483b8c16e8100000               cmp rcx, qword ptr [rsi + rdx + 0x10e8]
00E41804 0f8458010000                   je 0xe41962
00E4180A 483b8c16d8130000               cmp rcx, qword ptr [rsi + rdx + 0x13d8]
00E41812 0f8454010000                   je 0xe4196c
00E41818 483b8c16c8160000               cmp rcx, qword ptr [rsi + rdx + 0x16c8]
00E41820 0f8450010000                   je 0xe41976
00E41826 483b8c16b8190000               cmp rcx, qword ptr [rsi + rdx + 0x19b8]
00E4182E 0f844c010000                   je 0xe41980
00E41834 483b8c16a81c0000               cmp rcx, qword ptr [rsi + rdx + 0x1ca8]
00E4183C 0f8448010000                   je 0xe4198a
00E41842 483b8c16981f0000               cmp rcx, qword ptr [rsi + rdx + 0x1f98]
00E4184A 0f8444010000                   je 0xe41994
00E41850 483b8c1688220000               cmp rcx, qword ptr [rsi + rdx + 0x2288]
00E41858 0f8440010000                   je 0xe4199e
00E4185E 483b8c1678250000               cmp rcx, qword ptr [rsi + rdx + 0x2578]
00E41866 0f843c010000                   je 0xe419a8
00E4186C 483b8c1668280000               cmp rcx, qword ptr [rsi + rdx + 0x2868]
00E41874 0f8438010000                   je 0xe419b2
00E4187A 483b8c16582b0000               cmp rcx, qword ptr [rsi + rdx + 0x2b58]
00E41882 0f8434010000                   je 0xe419bc
00E41888 483b8c16482e0000               cmp rcx, qword ptr [rsi + rdx + 0x2e48]
00E41890 0f8430010000                   je 0xe419c6
00E41896 483b8c1638310000               cmp rcx, qword ptr [rsi + rdx + 0x3138]
00E4189E 0f842c010000                   je 0xe419d0
00E418A4 483b8c1628340000               cmp rcx, qword ptr [rsi + rdx + 0x3428]
00E418AC 0f8428010000                   je 0xe419da
00E418B2 483b8c1618370000               cmp rcx, qword ptr [rsi + rdx + 0x3718]
00E418BA 0f8424010000                   je 0xe419e4
00E418C0 31c0                           xor eax, eax
00E418C2 483b8c16083a0000               cmp rcx, qword ptr [rsi + rdx + 0x3a08]
00E418CA 0f95c0                         setne al
00E418CD f7d8                           neg eax
00E418CF 83c813                         or eax, 0x13
00E418D2 e9a7feffff                     jmp 0xe4177e
00E418D7 bd02000000                     mov ebp, 2
00E418DC e9b6fdffff                     jmp 0xe41697
00E418E1 4c01cf                         add rdi, r9
00E418E4 6683bf3c01000000               cmp word ptr [rdi + 0x13c], 0
00E418EC 0f95c1                         setne cl
00E418EF 4184ca                         test r10b, cl
00E418F2 0f8481feffff                   je 0xe41779
00E418F8 e981feffff                     jmp 0xe4177e
00E418FD 41b201                         mov r10b, 1
00E41900 e9adfdffff                     jmp 0xe416b2
00E41905 c5fa105f70                     vmovss xmm3, dword ptr [rdi + 0x70]
00E4190A c4e261b915719ee308             vfmadd231ss xmm2, xmm3, dword ptr [rip + 0x8e39e71]
00E41913 458b2424                       mov r12d, dword ptr [r12]
00E41917 bd01000000                     mov ebp, 1
00E4191C c5f25fca                       vmaxss xmm1, xmm1, xmm2
00E41920 c5fac2c104                     vcmpneqss xmm0, xmm0, xmm1
00E41925 c4c1797ec7                     vmovd r15d, xmm0
00E4192A 4183e701                       and r15d, 1
00E4192E e964fdffff                     jmp 0xe41697
00E41933 31c0                           xor eax, eax
00E41935 e944feffff                     jmp 0xe4177e
00E4193A b801000000                     mov eax, 1
00E4193F e93afeffff                     jmp 0xe4177e
00E41944 b802000000                     mov eax, 2
00E41949 e930feffff                     jmp 0xe4177e
00E4194E b803000000                     mov eax, 3
00E41953 e926feffff                     jmp 0xe4177e
00E41958 b804000000                     mov eax, 4
00E4195D e91cfeffff                     jmp 0xe4177e
00E41962 b805000000                     mov eax, 5
00E41967 e912feffff                     jmp 0xe4177e
00E4196C b806000000                     mov eax, 6
00E41971 e908feffff                     jmp 0xe4177e
00E41976 b807000000                     mov eax, 7
00E4197B e9fefdffff                     jmp 0xe4177e
00E41980 b808000000                     mov eax, 8
00E41985 e9f4fdffff                     jmp 0xe4177e
00E4198A b809000000                     mov eax, 9
00E4198F e9eafdffff                     jmp 0xe4177e
00E41994 b80a000000                     mov eax, 0xa
00E41999 e9e0fdffff                     jmp 0xe4177e
00E4199E b80b000000                     mov eax, 0xb
00E419A3 e9d6fdffff                     jmp 0xe4177e
00E419A8 b80c000000                     mov eax, 0xc
00E419AD e9ccfdffff                     jmp 0xe4177e
00E419B2 b80d000000                     mov eax, 0xd
00E419B7 e9c2fdffff                     jmp 0xe4177e
00E419BC b80e000000                     mov eax, 0xe
00E419C1 e9b8fdffff                     jmp 0xe4177e
00E419C6 b80f000000                     mov eax, 0xf
00E419CB e9aefdffff                     jmp 0xe4177e
00E419D0 b810000000                     mov eax, 0x10
00E419D5 e9a4fdffff                     jmp 0xe4177e
00E419DA b811000000                     mov eax, 0x11
00E419DF e99afdffff                     jmp 0xe4177e
00E419E4 b812000000                     mov eax, 0x12
00E419E9 e990fdffff                     jmp 0xe4177e
