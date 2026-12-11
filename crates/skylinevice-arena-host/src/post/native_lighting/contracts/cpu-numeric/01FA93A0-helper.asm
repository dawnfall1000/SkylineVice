01FA93A0 55                             push rbp
01FA93A1 4889e5                         mov rbp, rsp
01FA93A4 4156                           push r14
01FA93A6 53                             push rbx
01FA93A7 4883ec10                       sub rsp, 0x10
01FA93AB 448b777c                       mov r14d, dword ptr [rdi + 0x7c]
01FA93AF 4889fb                         mov rbx, rdi
01FA93B2 410fbae609                     bt r14d, 9
01FA93B7 720d                           jb 0x1fa93c6
01FA93B9 c5fa101d1b0fcd07               vmovss xmm3, dword ptr [rip + 0x7cd0f1b]
01FA93C1 e991000000                     jmp 0x1fa9457
01FA93C6 c5fa105b78                     vmovss xmm3, dword ptr [rbx + 0x78]
01FA93CB 48833dc508440800               cmp qword ptr [rip + 0x84408c5], 0
01FA93D3 740f                           je 0x1fa93e4
01FA93D5 c5f8295de0                     vmovaps xmmword ptr [rbp - 0x20], xmm3
01FA93DA e8216c05fe                     call 0
01FA93DF c5f8285de0                     vmovaps xmm3, xmmword ptr [rbp - 0x20]
01FA93E4 64488b042500000000             mov rax, qword ptr fs:[0]
01FA93ED c4e27918052a2acd07             vbroadcastss xmm0, dword ptr [rip + 0x7cd2a2a]
01FA93F6 488d0d43187f0b                 lea rcx, [rip + 0xb7f1843]
01FA93FD f68010ffffff06                 test byte ptr [rax - 0xf0], 6
01FA9404 488d0575017f0b                 lea rax, [rip + 0xb7f0175]
01FA940B c5e057c0                       vxorps xmm0, xmm3, xmm0
01FA940F 480f44c8                       cmove rcx, rax
01FA9413 31c0                           xor eax, eax
01FA9415 c5f82ec3                       vucomiss xmm0, xmm3
01FA9419 0f97c0                         seta al
01FA941C c5fa108cc1d0030000             vmovss xmm1, dword ptr [rcx + rax*8 + 0x3d0]
01FA9425 c5fa1094c1d4030000             vmovss xmm2, dword ptr [rcx + rax*8 + 0x3d4]
01FA942E 41f6c601                       test r14b, 1
01FA9432 7504                           jne 0x1fa9438
01FA9434 c5f25fca                       vmaxss xmm1, xmm1, xmm2
01FA9438 41f6c602                       test r14b, 2
01FA943C 7404                           je 0x1fa9442
01FA943E c5f828ca                       vmovaps xmm1, xmm2
01FA9442 c5fa5fc3                       vmaxss xmm0, xmm0, xmm3
01FA9446 c5f2581d5e1ccd07               vaddss xmm3, xmm1, dword ptr [rip + 0x7cd1c5e]
01FA944E c4e279a91d850ecd07             vfmadd213ss xmm3, xmm0, dword ptr [rip + 0x7cd0e85]
01FA9457 48833d3908440800               cmp qword ptr [rip + 0x8440839], 0
01FA945F 740f                           je 0x1fa9470
01FA9461 c5fa115de0                     vmovss dword ptr [rbp - 0x20], xmm3
01FA9466 e8956b05fe                     call 0
01FA946B c5fa105de0                     vmovss xmm3, dword ptr [rbp - 0x20]
01FA9470 64488b042500000000             mov rax, qword ptr fs:[0]
01FA9479 488d158c1b7f0b                 lea rdx, [rip + 0xb7f1b8c]
01FA9480 488d35811b7f0b                 lea rsi, [rip + 0xb7f1b81]
01FA9487 8b8810ffffff                   mov ecx, dword ptr [rax - 0xf0]
01FA948D 488d05b8047f0b                 lea rax, [rip + 0xb7f04b8]
01FA9494 f6c106                         test cl, 6
01FA9497 480f44d0                       cmove rdx, rax
01FA949B 488d05a6047f0b                 lea rax, [rip + 0xb7f04a6]
01FA94A2 480f44f0                       cmove rsi, rax
01FA94A6 8b437c                         mov eax, dword ptr [rbx + 0x7c]
01FA94A9 a918040802                     test eax, 0x2080418
01FA94AE 740a                           je 0x1fa94ba
01FA94B0 c5fa1005240ecd07               vmovss xmm0, dword ptr [rip + 0x7cd0e24]
01FA94B8 eb38                           jmp 0x1fa94f2
01FA94BA c5fa100a                       vmovss xmm1, dword ptr [rdx]
01FA94BE c5fa1005160ecd07               vmovss xmm0, dword ptr [rip + 0x7cd0e16]
01FA94C6 c5fa1016                       vmovss xmm2, dword ptr [rsi]
01FA94CA c5f82ec8                       vucomiss xmm1, xmm0
01FA94CE 750e                           jne 0x1fa94de
01FA94D0 7a0c                           jp 0x1fa94de
01FA94D2 c5f82e15020ecd07               vucomiss xmm2, dword ptr [rip + 0x7cd0e02]
01FA94DA 7502                           jne 0x1fa94de
01FA94DC 7b14                           jnp 0x1fa94f2
01FA94DE a801                           test al, 1
01FA94E0 7504                           jne 0x1fa94e6
01FA94E2 c5f25fca                       vmaxss xmm1, xmm1, xmm2
01FA94E6 a802                           test al, 2
01FA94E8 7404                           je 0x1fa94ee
01FA94EA c5f828ca                       vmovaps xmm1, xmm2
01FA94EE c5f828c1                       vmovaps xmm0, xmm1
01FA94F2 488b15c7cbc80a                 mov rdx, qword ptr [rip + 0xac8cbc7]
01FA94F9 80ba8d01000001                 cmp byte ptr [rdx + 0x18d], 1
01FA9500 756e                           jne 0x1fa9570
01FA9502 f6c106                         test cl, 6
01FA9505 488d0db4047f0b                 lea rcx, [rip + 0xb7f04b4]
01FA950C 488d156d1b7f0b                 lea rdx, [rip + 0xb7f1b6d]
01FA9513 480f44d1                       cmove rdx, rcx
01FA9517 488d0d661b7f0b                 lea rcx, [rip + 0xb7f1b66]
01FA951E c5fa100a                       vmovss xmm1, dword ptr [rdx]
01FA9522 488d159b047f0b                 lea rdx, [rip + 0xb7f049b]
01FA9529 480f44ca                       cmove rcx, rdx
01FA952D a808                           test al, 8
01FA952F 7514                           jne 0x1fa9545
01FA9531 0fbae00a                       bt eax, 0xa
01FA9535 7251                           jb 0x1fa9588
01FA9537 a810                           test al, 0x10
01FA9539 752d                           jne 0x1fa9568
01FA953B c5fa1015990dcd07               vmovss xmm2, dword ptr [rip + 0x7cd0d99]
01FA9543 eb27                           jmp 0x1fa956c
01FA9545 c5fa10158f0dcd07               vmovss xmm2, dword ptr [rip + 0x7cd0d8f]
01FA954D f683cb0300000c                 test byte ptr [rbx + 0x3cb], 0xc
01FA9554 7516                           jne 0x1fa956c
01FA9556 f6838200000080                 test byte ptr [rbx + 0x82], 0x80
01FA955D 750d                           jne 0x1fa956c
01FA955F f683cb03000040                 test byte ptr [rbx + 0x3cb], 0x40
01FA9566 751a                           jne 0x1fa9582
01FA9568 c5f828d1                       vmovaps xmm2, xmm1
01FA956C c5fa5dc2                       vminss xmm0, xmm0, xmm2
01FA9570 c5e25dc0                       vminss xmm0, xmm3, xmm0
01FA9574 c5fa594340                     vmulss xmm0, xmm0, dword ptr [rbx + 0x40]
01FA9579 4883c410                       add rsp, 0x10
01FA957D 5b                             pop rbx
01FA957E 415e                           pop r14
01FA9580 5d                             pop rbp
01FA9581 c3                             ret
01FA9582 c5fa1011                       vmovss xmm2, dword ptr [rcx]
01FA9586 ebe4                           jmp 0x1fa956c
01FA9588 f6836803000001                 test byte ptr [rbx + 0x368], 1
01FA958F 74aa                           je 0x1fa953b
01FA9591 ebd5                           jmp 0x1fa9568
