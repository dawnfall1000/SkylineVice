062F77A3 4c8d2d46830f05                 lea r13, [rip + 0x50f8346]
062F77AA 4189f2                         mov r10d, esi
062F77AD c5fa6f4708                     vmovdqu xmm0, xmmword ptr [rdi + 8]
062F77B2 8b7f18                         mov edi, dword ptr [rdi + 0x18]
062F77B5 4183e202                       and r10d, 2
062F77B9 41d1ea                         shr r10d, 1
062F77BC 4508d6                         or r14b, r10b
062F77BF 4589f3                         mov r11d, r14d
062F77C2 4180e301                       and r11b, 1
062F77C6 4180fb01                       cmp r11b, 1
062F77CA 4c8d9b6c620000                 lea r11, [rbx + 0x626c]
062F77D1 4519e4                         sbb r12d, r12d
062F77D4 440b6328                       or r12d, dword ptr [rbx + 0x28]
062F77D8 31d2                           xor edx, edx
062F77DA 88936a620000                   mov byte ptr [rbx + 0x626a], dl
062F77E0 41885304                       mov byte ptr [r11 + 4], dl
062F77E4 41c70300000000                 mov dword ptr [r11], 0
062F77EB 44898340620000                 mov dword ptr [rbx + 0x6240], r8d
062F77F2 4489a344620000                 mov dword ptr [rbx + 0x6244], r12d
062F77F9 44896348                       mov dword ptr [rbx + 0x48], r12d
062F77FD 458b870c030000                 mov r8d, dword ptr [r15 + 0x30c]
062F7804 44898348620000                 mov dword ptr [rbx + 0x6248], r8d
062F780B c5fa7f834c620000               vmovdqu xmmword ptr [rbx + 0x624c], xmm0
062F7813 89bb5c620000                   mov dword ptr [rbx + 0x625c], edi
062F7819 888b68620000                   mov byte ptr [rbx + 0x6268], cl
062F781F 8b4b10                         mov ecx, dword ptr [rbx + 0x10]
062F7822 888b69620000                   mov byte ptr [rbx + 0x6269], cl
062F7828 88936b620000                   mov byte ptr [rbx + 0x626b], dl
062F782E 44898b64620000                 mov dword ptr [rbx + 0x6264], r9d
062F7835 4488936c620000                 mov byte ptr [rbx + 0x626c], r10b
062F783C a808                           test al, 8
062F783E 750e                           jne 0x62f784e
062F7840 0fbae00a                       bt eax, 0xa
062F7844 7216                           jb 0x62f785c
062F7846 83e010                         and eax, 0x10
062F7849 c1e804                         shr eax, 4
062F784C eb1e                           jmp 0x62f786c
062F784E 41f687cb0300000c               test byte ptr [r15 + 0x3cb], 0xc
062F7856 740d                           je 0x62f7865
062F7858 31c0                           xor eax, eax
062F785A eb10                           jmp 0x62f786c
062F785C 418a8768030000                 mov al, byte ptr [r15 + 0x368]
062F7863 eb07                           jmp 0x62f786c
062F7865 0fbae617                       bt esi, 0x17
062F7869 0f93c0                         setae al
062F786C bf01000000                     mov edi, 1
062F7871 2b3d99820f05                   sub edi, dword ptr [rip + 0x50f8299]
062F7877 2401                           and al, 1
062F7879 4d89ec                         mov r12, r13
062F787C 44887330                       mov byte ptr [rbx + 0x30], r14b
062F7880 88836e620000                   mov byte ptr [rbx + 0x626e], al
062F7886 8a4350                         mov al, byte ptr [rbx + 0x50]
062F7889 c1e704                         shl edi, 4
062F788C 88836d620000                   mov byte ptr [rbx + 0x626d], al
062F7892 b8ffffffff                     mov eax, 0xffffffff
062F7897 428b0c2f                       mov ecx, dword ptr [rdi + r13]
062F789B 4c8b6b70                       mov r13, qword ptr [rbx + 0x70]
062F789F 85c9                           test ecx, ecx
062F78A1 0f84d5000000                   je 0x62f797c
062F78A7 498bb740030000                 mov rsi, qword ptr [r15 + 0x340]
062F78AE 49b8cd8c55edd7af51ff           movabs r8, 0xff51afd7ed558ccd
062F78B8 4c01e7                         add rdi, r12
062F78BB ffc9                           dec ecx
062F78BD 488b7f08                       mov rdi, qword ptr [rdi + 8]
062F78C1 4889f2                         mov rdx, rsi
062F78C4 48c1ea21                       shr rdx, 0x21
062F78C8 4831f2                         xor rdx, rsi
062F78CB 490fafd0                       imul rdx, r8
062F78CF 4989d0                         mov r8, rdx
062F78D2 49c1e821                       shr r8, 0x21
062F78D6 4931d0                         xor r8, rdx
062F78D9 48ba53ec851afeb9cec4           movabs rdx, 0xc4ceb9fe1a85ec53
062F78E3 4c0fafc2                       imul r8, rdx
062F78E7 4c89c2                         mov rdx, r8
062F78EA 48c1ea21                       shr rdx, 0x21
062F78EE 4c31c2                         xor rdx, r8
062F78F1 4189d0                         mov r8d, edx
062F78F4 c1ea07                         shr edx, 7
062F78F7 4180e07f                       and r8b, 0x7f
062F78FB c4c1796ec0                     vmovd xmm0, r8d
062F7900 c4e27978c0                     vpbroadcastb xmm0, xmm0
062F7905 21ca                           and edx, ecx
062F7907 4c69c210010000                 imul r8, rdx, 0x110
062F790E c4a17a6f0c07                   vmovdqu xmm1, xmmword ptr [rdi + r8]
062F7914 c5f174d0                       vpcmpeqb xmm2, xmm1, xmm0
062F7918 c579d7ca                       vpmovmskb r9d, xmm2
062F791C 4585c9                         test r9d, r9d
062F791F 7424                           je 0x62f7945
062F7921 4901f8                         add r8, rdi
062F7924 450fb7d1                       movzx r10d, r9w
062F7928 4983c010                       add r8, 0x10
062F792C f3450fbcca                     tzcnt r9d, r10d
062F7931 4589cb                         mov r11d, r9d
062F7934 41c1e304                       shl r11d, 4
062F7938 4b393418                       cmp qword ptr [r8 + r11], rsi
062F793C 7419                           je 0x62f7957
062F793E c4c228f3ca                     blsr r10d, r10d
062F7943 75e7                           jne 0x62f792c
062F7945 c4e27108c9                     vpsignb xmm1, xmm1, xmm1
062F794A c579d7c1                       vpmovmskb r8d, xmm1
062F794E 4585c0                         test r8d, r8d
062F7951 7529                           jne 0x62f797c
062F7953 ffc2                           inc edx
062F7955 ebae                           jmp 0x62f7905
062F7957 c1e204                         shl edx, 4
062F795A 4409ca                         or edx, r9d
062F795D 83faff                         cmp edx, -1
062F7960 741a                           je 0x62f797c
062F7962 c1ea04                         shr edx, 4
062F7965 4183e10f                       and r9d, 0xf
062F7969 4869c210010000                 imul rax, rdx, 0x110
062F7970 41c1e104                       shl r9d, 4
062F7974 4801c7                         add rdi, rax
062F7977 418b443918                     mov eax, dword ptr [r9 + rdi + 0x18]
062F797C c5f96f83a0000000               vmovdqa xmm0, xmmword ptr [rbx + 0xa0]
062F7984 4c8db3b0010000                 lea r14, [rbx + 0x1b0]
062F798B 4c89fe                         mov rsi, r15
062F798E 488d9340620000                 lea rdx, [rbx + 0x6240]
062F7995 898360620000                   mov dword ptr [rbx + 0x6260], eax
062F799B 4c89f7                         mov rdi, r14
062F799E e86d8b99fa                     call 0xc90510
