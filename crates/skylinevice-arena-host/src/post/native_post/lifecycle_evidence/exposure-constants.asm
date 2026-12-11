# ELF SHA256 8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a
0385674F: e81c4812fe                       call 0x197af70
03856754: 48833d6435b90600                 cmp qword ptr [rip + 0x6b93564], 0
0385675C: 7405                             je 0x3856763
0385675E: e89d987afc                       call 0
03856763: 64488b042500000000               mov rax, qword ptr fs:[0]
0385676C: 488b9c2400010000                 mov rbx, qword ptr [rsp + 0x100]
03856774: 488b80d8ffffff                   mov rax, qword ptr [rax - 0x28]
0385677B: 80b82c22010001                   cmp byte ptr [rax + 0x1222c], 1
03856782: 7507                             jne 0x385678b
03856784: c6802c22010000                   mov byte ptr [rax + 0x1222c], 0
0385678B: 48833d2d35b90600                 cmp qword ptr [rip + 0x6b9352d], 0
03856793: 7405                             je 0x385679a
03856795: e866987afc                       call 0
0385679A: 488b054f896b08                   mov rax, qword ptr [rip + 0x86b894f]
038567A1: 488b4808                         mov rcx, qword ptr [rax + 8]
038567A5: 4885c9                           test rcx, rcx
038567A8: 7451                             je 0x38567fb
038567AA: 0fb75112                         movzx edx, word ptr [rcx + 0x12]
038567AE: ffca                             dec edx
038567B0: 663b159954f60a                   cmp dx, word ptr [rip + 0xaf65499]
038567B7: 7342                             jae 0x38567fb
038567B9: 64488b142500000000               mov rdx, qword ptr fs:[0]
038567C2: 41b883000000                     mov r8d, 0x83
038567C8: 31f6                             xor esi, esi
038567CA: 488bbad8ffffff                   mov rdi, qword ptr [rdx - 0x28]
038567D1: 8b5018                           mov edx, dword ptr [rax + 0x18]
038567D4: 8b401c                           mov eax, dword ptr [rax + 0x1c]
038567D7: 48c1e020                         shl rax, 0x20
038567DB: c6872421010001                   mov byte ptr [rdi + 0x12124], 1
038567E2: 4809d0                           or rax, rdx
038567E5: 4889ca                           mov rdx, rcx
038567E8: 4889c1                           mov rcx, rax
038567EB: e8a0909efc                       call 0x23f890
038567F0: 488b05f9886b08                   mov rax, qword ptr [rip + 0x86b88f9]
038567F7: 488b4808                         mov rcx, qword ptr [rax + 8]
038567FB: 4c8b0dceaeb707                   mov r9, qword ptr [rip + 0x7b7aece]
03856802: 488dbc2480030000                 lea rdi, [rsp + 0x380]
0385680A: 488db42420030000                 lea rsi, [rsp + 0x320]
03856812: 4889da                           mov rdx, rbx
03856815: 41b819000000                     mov r8d, 0x19
0385681B: e8b07ea8fd                       call 0x12de6d0
03856820: 4c8b6c2418                       mov r13, qword ptr [rsp + 0x18]
03856825: 4180bd641d010001                 cmp byte ptr [r13 + 0x11d64], 1
0385682D: 0f8515010000                     jne 0x3856948
03856833: 48833d8534b90600                 cmp qword ptr [rip + 0x6b93485], 0
0385683B: 7405                             je 0x3856842
0385683D: e8be977afc                       call 0
03856842: 488b8c24b0020000                 mov rcx, qword ptr [rsp + 0x2b0]
0385684A: 488b842480020000                 mov rax, qword ptr [rsp + 0x280]
03856852: 4885c9                           test rcx, rcx
03856855: 4889ce                           mov rsi, rcx
03856858: 480f44f0                         cmove rsi, rax
0385685C: 488b5608                         mov rdx, qword ptr [rsi + 8]
03856860: 4885d2                           test rdx, rdx
03856863: 7450                             je 0x38568b5
03856865: 0fb77a12                         movzx edi, word ptr [rdx + 0x12]
03856869: ffcf                             dec edi
0385686B: 663b3dde53f60a                   cmp di, word ptr [rip + 0xaf653de]
03856872: 7341                             jae 0x38568b5
03856874: 64488b042500000000               mov rax, qword ptr fs:[0]
0385687D: 8b4e1c                           mov ecx, dword ptr [rsi + 0x1c]
03856880: 41b883000000                     mov r8d, 0x83
03856886: 488bb8d8ffffff                   mov rdi, qword ptr [rax - 0x28]
0385688D: 8b4618                           mov eax, dword ptr [rsi + 0x18]
03856890: 48c1e120                         shl rcx, 0x20
03856894: 31f6                             xor esi, esi
03856896: 4809c1                           or rcx, rax
03856899: c6872421010001                   mov byte ptr [rdi + 0x12124], 1
038568A0: e8eb8f9efc                       call 0x23f890
038568A5: 488b842480020000                 mov rax, qword ptr [rsp + 0x280]
038568AD: 488b8c24b0020000                 mov rcx, qword ptr [rsp + 0x2b0]
038568B5: 4885c9                           test rcx, rcx
038568B8: 488b1531886b08                   mov rdx, qword ptr [rip + 0x86b8831]
038568BF: 4c8b0d52acb707                   mov r9, qword ptr [rip + 0x7b7ac52]
038568C6: 488dbc2480030000                 lea rdi, [rsp + 0x380]
038568CE: 488db42420030000                 lea rsi, [rsp + 0x320]
038568D6: 41b819000000                     mov r8d, 0x19
038568DC: 480f45c1                         cmovne rax, rcx
038568E0: 488b4808                         mov rcx, qword ptr [rax + 8]
038568E4: e8e77da8fd                       call 0x12de6d0
038568E9: 48833dcf33b90600                 cmp qword ptr [rip + 0x6b933cf], 0
038568F1: 7405                             je 0x38568f8
038568F3: e808977afc                       call 0
038568F8: 488b05f1876b08                   mov rax, qword ptr [rip + 0x86b87f1]
038568FF: 488b5008                         mov rdx, qword ptr [rax + 8]
03856903: 4885d2                           test rdx, rdx
03856906: 7440                             je 0x3856948
03856908: 0fb74a12                         movzx ecx, word ptr [rdx + 0x12]
0385690C: ffc9                             dec ecx
0385690E: 663b0d3b53f60a                   cmp cx, word ptr [rip + 0xaf6533b]
03856915: 7331                             jae 0x3856948
03856917: 64488b0c2500000000               mov rcx, qword ptr fs:[0]
03856920: 8b7018                           mov esi, dword ptr [rax + 0x18]
03856923: 488bb9d8ffffff                   mov rdi, qword ptr [rcx - 0x28]
0385692A: 8b481c                           mov ecx, dword ptr [rax + 0x1c]
0385692D: 48c1e120                         shl rcx, 0x20
03856931: 4809f1                           or rcx, rsi
03856934: 41b883000000                     mov r8d, 0x83
0385693A: 31f6                             xor esi, esi
0385693C: c6872421010001                   mov byte ptr [rdi + 0x12124], 1
03856943: e8488f9efc                       call 0x23f890
03856948: c4c17a108d10020000               vmovss xmm1, dword ptr [r13 + 0x210]
03856951: c5f857c0                         vxorps xmm0, xmm0, xmm0
03856955: c5f82ec8                         vucomiss xmm1, xmm0
03856959: 0f87ff1d0000                     ja 0x385875e
0385695F: c4c379049518020000e1             vpermilps xmm2, xmmword ptr [r13 + 0x218], 0xe1
03856969: c5e057db                         vxorps xmm3, xmm3, xmm3
0385696D: c4c17a108d28020000               vmovss xmm1, dword ptr [r13 + 0x228]
03856976: c5fc119c24e0140000               vmovups ymmword ptr [rsp + 0x14e0], ymm3
0385697F: c5fc119c24c0140000               vmovups ymmword ptr [rsp + 0x14c0], ymm3
03856988: c5fb101d50852606                 vmovsd xmm3, qword ptr [rip + 0x6268550]
03856990: f6056a2df40a01                   test byte ptr [rip + 0xaf42d6a], 1
03856997: 8a05151df00a                     mov al, byte ptr [rip + 0xaf01d15]
0385699D: c5fb119c2438150000               vmovsd qword ptr [rsp + 0x1538], xmm3
038569A6: 48c78424401500000000803f         mov qword ptr [rsp + 0x1540], 0x3f800000
038569B2: c784244815000000000000           mov dword ptr [rsp + 0x1548], 0
038569BD: 48c784246015000000000000         mov qword ptr [rsp + 0x1560], 0
038569C9: c5e057db                         vxorps xmm3, xmm3, xmm3
038569CD: c5f8119c2490150000               vmovups xmmword ptr [rsp + 0x1590], xmm3
038569D6: c5f811942400150000               vmovups xmmword ptr [rsp + 0x1500], xmm2
038569DF: c5fa118c2410150000               vmovss dword ptr [rsp + 0x1510], xmm1
038569E8: c5fa100d2c2cf40a                 vmovss xmm1, dword ptr [rip + 0xaf42c2c]
038569F0: c5e857d2                         vxorps xmm2, xmm2, xmm2
038569F4: 7504                             jne 0x38569fa
038569F6: c5f828d1                         vmovaps xmm2, xmm1
038569FA: 488b0dc796ea09                   mov rcx, qword ptr [rip + 0x9ea96c7]
03856A01: 84c0                             test al, al
03856A03: 7404                             je 0x3856a09
03856A05: c5e857d2                         vxorps xmm2, xmm2, xmm2
03856A09: 803df02cf40a00                   cmp byte ptr [rip + 0xaf42cf0], 0
03856A10: 8b01                             mov eax, dword ptr [rcx]
03856A12: 7504                             jne 0x3856a18
03856A14: c5f828c2                         vmovaps xmm0, xmm2
03856A18: 83f802                           cmp eax, 2
03856A1B: 7404                             je 0x3856a21
03856A1D: c5f828c8                         vmovaps xmm1, xmm0
03856A21: 48833d9732b90600                 cmp qword ptr [rip + 0x6b93297], 0
03856A29: c5fa118c24a4150000               vmovss dword ptr [rsp + 0x15a4], xmm1
03856A32: 7405                             je 0x3856a39
03856A34: e8c7957afc                       call 0
