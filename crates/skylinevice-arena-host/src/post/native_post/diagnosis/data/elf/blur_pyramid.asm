062B3420: 55 push rbp
062B3421: 4889e5 mov rbp, rsp
062B3424: 4157 push r15
062B3426: 4156 push r14
062B3428: 4155 push r13
062B342A: 4154 push r12
062B342C: 53 push rbx
062B342D: 4881eca8000000 sub rsp, 0xa8
062B3434: 4c8b2d6d6b1304 mov r13, qword ptr [rip + 0x4136b6d]
062B343B: c5f057c9 vxorps xmm1, xmm1, xmm1
062B343F: 41ffc8 dec r8d
062B3442: 498b4500 mov rax, qword ptr [r13]
062B3446: 488945d0 mov qword ptr [rbp - 0x30], rax
062B344A: c5f81005eedd1105 vmovups xmm0, xmmword ptr [rip + 0x511ddee]
062B3452: c4e3fd01c064 vpermpd ymm0, ymm0, 0x64
062B3458: c4e37d0cc13c vblendps ymm0, ymm0, ymm1, 0x3c
062B345E: c5f057c9 vxorps xmm1, xmm1, xmm1
062B3462: c5fc114598 vmovups ymmword ptr [rbp - 0x68], ymm0
062B3467: c5f857c0 vxorps xmm0, xmm0, xmm0
062B346B: c5f81145b8 vmovups xmmword ptr [rbp - 0x48], xmm0
062B3470: 48c745c800000000 mov qword ptr [rbp - 0x38], 0
062B3478: c5fa104204 vmovss xmm0, dword ptr [rdx + 4]
062B347D: 4183f802 cmp r8d, 2
062B3481: 0f83c6000000 jae 0x62b354d
062B3487: c5f82ec1 vucomiss xmm0, xmm1
062B348B: 0f8739010000 ja 0x62b35ca
062B3491: 4531f6 xor r14d, r14d
062B3494: c5fa108214010000 vmovss xmm0, dword ptr [rdx + 0x114]
062B349C: c5f82ec1 vucomiss xmm0, xmm1
062B34A0: 0f879e010000 ja 0x62b3644
062B34A6: c5fa108224020000 vmovss xmm0, dword ptr [rdx + 0x224]
062B34AE: c5f057c9 vxorps xmm1, xmm1, xmm1
062B34B2: c5f82ec1 vucomiss xmm0, xmm1
062B34B6: 0f87c9010000 ja 0x62b3685
062B34BC: c5fa108234030000 vmovss xmm0, dword ptr [rdx + 0x334]
062B34C4: c5f82ec1 vucomiss xmm0, xmm1
062B34C8: 0f87f8010000 ja 0x62b36c6
062B34CE: c5fa108244040000 vmovss xmm0, dword ptr [rdx + 0x444]
062B34D6: c5f057c9 vxorps xmm1, xmm1, xmm1
062B34DA: c5f82ec1 vucomiss xmm0, xmm1
062B34DE: 0f8723020000 ja 0x62b3707
062B34E4: 4584f6 test r14b, r14b
062B34E7: 0f84ba000000 je 0x62b35a7
062B34ED: 48833dcb67130400 cmp qword ptr [rip + 0x41367cb], 0
062B34F5: 4989fe mov r14, rdi
062B34F8: 4889cb mov rbx, rcx
062B34FB: 7405 je 0x62b3502
062B34FD: e8fecad4f9 call 0
062B3502: 64488b042500000000 mov rax, qword ptr fs:[0]
062B350B: 488b3d46ada906 mov rdi, qword ptr [rip + 0x6a9ad46]
062B3512: 488bb0d8ffffff mov rsi, qword ptr [rax - 0x28]
062B3519: 4883ec40 sub rsp, 0x40
062B351D: c5fc108550ffffff vmovups ymm0, ymmword ptr [rbp - 0xb0]
062B3525: c5fc108d70ffffff vmovups ymm1, ymmword ptr [rbp - 0x90]
062B352D: 488d5598 lea rdx, [rbp - 0x68]
062B3531: 4c89f1 mov rcx, r14
062B3534: 4989d8 mov r8, rbx
062B3537: c5fc114c2420 vmovups ymmword ptr [rsp + 0x20], ymm1
062B353D: c5fc110424 vmovups ymmword ptr [rsp], ymm0
062B3542: e809dafeff call 0x62a0f50
062B3547: 4883c440 add rsp, 0x40
062B354B: eb5a jmp 0x62b35a7
062B354D: c5f82ec1 vucomiss xmm0, xmm1
062B3551: 0f87ea010000 ja 0x62b3741
062B3557: c5fa108214010000 vmovss xmm0, dword ptr [rdx + 0x114]
062B355F: c5f82ec1 vucomiss xmm0, xmm1
062B3563: 0f8728020000 ja 0x62b3791
062B3569: c5fa108224020000 vmovss xmm0, dword ptr [rdx + 0x224]
062B3571: c5f057c9 vxorps xmm1, xmm1, xmm1
062B3575: c5f82ec1 vucomiss xmm0, xmm1
062B3579: 0f8768020000 ja 0x62b37e7
062B357F: c5fa108234030000 vmovss xmm0, dword ptr [rdx + 0x334]
062B3587: c5f82ec1 vucomiss xmm0, xmm1
062B358B: 0f87b0020000 ja 0x62b3841
062B3591: c5fa108244040000 vmovss xmm0, dword ptr [rdx + 0x444]
062B3599: c5f057c9 vxorps xmm1, xmm1, xmm1
062B359D: c5f82ec1 vucomiss xmm0, xmm1
062B35A1: 0f87f0020000 ja 0x62b3897
062B35A7: 498b4500 mov rax, qword ptr [r13]
062B35AB: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
062B35AF: 7512 jne 0x62b35c3
062B35B1: 4881c4a8000000 add rsp, 0xa8
062B35B8: 5b pop rbx
062B35B9: 415c pop r12
062B35BB: 415d pop r13
062B35BD: 415e pop r14
062B35BF: 415f pop r15
062B35C1: 5d pop rbp
062B35C2: c3 ret
062B35C3: e83854cb02 call 0x8f68a00
062B35C8: 0f0b ud2
062B35CA: 807a0201 cmp byte ptr [rdx + 2], 1
062B35CE: 4989d4 mov r12, rdx
062B35D1: 4889b540ffffff mov qword ptr [rbp - 0xc0], rsi
062B35D8: 4889bd48ffffff mov qword ptr [rbp - 0xb8], rdi
062B35DF: 48898d38ffffff mov qword ptr [rbp - 0xc8], rcx
062B35E6: 0f85f1020000 jne 0x62b38dd
062B35EC: 48833dcc66130400 cmp qword ptr [rip + 0x41366cc], 0
062B35F4: 7405 je 0x62b35fb
062B35F6: e805cad4f9 call 0
062B35FB: 64488b042500000000 mov rax, qword ptr fs:[0]
062B3604: 488b3d4daca906 mov rdi, qword ptr [rip + 0x6a9ac4d]
062B360B: 488b9548ffffff mov rdx, qword ptr [rbp - 0xb8]
062B3612: 4c8b8538ffffff mov r8, qword ptr [rbp - 0xc8]
062B3619: 4c8d7d98 lea r15, [rbp - 0x68]
062B361D: 4c89f9 mov rcx, r15
062B3620: 488bb0d8ffffff mov rsi, qword ptr [rax - 0x28]
062B3627: e814d8feff call 0x62a0e40
062B362C: 41b601 mov r14b, 1
062B362F: 31c0 xor eax, eax
062B3631: 48898555ffffff mov qword ptr [rbp - 0xab], rax
062B3638: 48898550ffffff mov qword ptr [rbp - 0xb0], rax
062B363F: e9a3020000 jmp 0x62b38e7
062B3644: 80ba1201000000 cmp byte ptr [rdx + 0x112], 0
062B364B: 488d8210010000 lea rax, [rdx + 0x110]
062B3652: 4889fb mov rbx, rdi
062B3655: 4989cf mov r15, rcx
062B3658: 4889b540ffffff mov qword ptr [rbp - 0xc0], rsi
062B365F: 48899548ffffff mov qword ptr [rbp - 0xb8], rdx
062B3666: 48898538ffffff mov qword ptr [rbp - 0xc8], rax
062B366D: 0f84c1020000 je 0x62b3934
062B3673: 4584f6 test r14b, r14b
062B3676: 0f8474040000 je 0x62b3af0
062B367C: 4c8d6598 lea r12, [rbp - 0x68]
062B3680: e9b6040000 jmp 0x62b3b3b
062B3685: 80ba2202000000 cmp byte ptr [rdx + 0x222], 0
062B368C: 488d8220020000 lea rax, [rdx + 0x220]
062B3693: 4889fb mov rbx, rdi
062B3696: 4989cf mov r15, rcx
062B3699: 4889b540ffffff mov qword ptr [rbp - 0xc0], rsi
062B36A0: 48899548ffffff mov qword ptr [rbp - 0xb8], rdx
062B36A7: 48898538ffffff mov qword ptr [rbp - 0xc8], rax
062B36AE: 0f84ef020000 je 0x62b39a3
062B36B4: 4584f6 test r14b, r14b
062B36B7: 0f84c8040000 je 0x62b3b85
062B36BD: 4c8d6598 lea r12, [rbp - 0x68]
062B36C1: e90a050000 jmp 0x62b3bd0
062B36C6: 80ba3203000000 cmp byte ptr [rdx + 0x332], 0
062B36CD: 488d8230030000 lea rax, [rdx + 0x330]
062B36D4: 4889fb mov rbx, rdi
062B36D7: 4989cf mov r15, rcx
062B36DA: 4889b540ffffff mov qword ptr [rbp - 0xc0], rsi
062B36E1: 48899548ffffff mov qword ptr [rbp - 0xb8], rdx
062B36E8: 48898538ffffff mov qword ptr [rbp - 0xc8], rax
062B36EF: 0f841d030000 je 0x62b3a12
062B36F5: 4584f6 test r14b, r14b
062B36F8: 0f8420050000 je 0x62b3c1e
062B36FE: 4c8d6598 lea r12, [rbp - 0x68]
062B3702: e962050000 jmp 0x62b3c69
062B3707: 80ba4204000000 cmp byte ptr [rdx + 0x442], 0
062B370E: 488d8240040000 lea rax, [rdx + 0x440]
062B3715: 4889fb mov rbx, rdi
062B3718: 4989cc mov r12, rcx
062B371B: 4889b540ffffff mov qword ptr [rbp - 0xc0], rsi
062B3722: 48898548ffffff mov qword ptr [rbp - 0xb8], rax
062B3729: 0f8452030000 je 0x62b3a81
062B372F: 4584f6 test r14b, r14b
062B3732: 0f847b050000 je 0x62b3cb3
062B3738: 4c8d7d98 lea r15, [rbp - 0x68]
062B373C: e9bd050000 jmp 0x62b3cfe
062B3741: c6420200 mov byte ptr [rdx + 2], 0
062B3745: 4889fb mov rbx, rdi
062B3748: 4989f6 mov r14, rsi
062B374B: 4989d7 mov r15, rdx
062B374E: 4c8d9550ffffff lea r10, [rbp - 0xb0]
062B3755: 4989cc mov r12, rcx
062B3758: 31f6 xor esi, esi
062B375A: 31c9 xor ecx, ecx
062B375C: 488b05f5aaa906 mov rax, qword ptr [rip + 0x6a9aaf5]
062B3763: 4889da mov rdx, rbx
062B3766: 4d89f0 mov r8, r14
062B3769: 4d89f9 mov r9, r15
062B376C: 4889c7 mov rdi, rax
062B376F: 4152 push r10
062B3771: 4154 push r12
062B3773: e888dbfeff call 0x62a1300
062B3778: 4c89fa mov rdx, r15
062B377B: 4c89f6 mov rsi, r14
062B377E: 4889df mov rdi, rbx
062B3781: 4c89e1 mov rcx, r12
062B3784: c5f057c9 vxorps xmm1, xmm1, xmm1
062B3788: 4883c410 add rsp, 0x10
062B378C: e9c6fdffff jmp 0x62b3557
062B3791: c6821201000000 mov byte ptr [rdx + 0x112], 0
062B3798: 4889fb mov rbx, rdi
062B379B: 4989f6 mov r14, rsi
062B379E: 4c8d8a10010000 lea r9, [rdx + 0x110]
062B37A5: 4989d7 mov r15, rdx
062B37A8: 4c8d9550ffffff lea r10, [rbp - 0xb0]
062B37AF: be01000000 mov esi, 1
062B37B4: 4989cc mov r12, rcx
062B37B7: 31c9 xor ecx, ecx
062B37B9: 488b0598aaa906 mov rax, qword ptr [rip + 0x6a9aa98]
062B37C0: 4889da mov rdx, rbx
062B37C3: 4d89f0 mov r8, r14
062B37C6: 4889c7 mov rdi, rax
062B37C9: 4152 push r10
062B37CB: 4154 push r12
062B37CD: e82edbfeff call 0x62a1300
062B37D2: 4c89fa mov rdx, r15
062B37D5: 4c89f6 mov rsi, r14
062B37D8: 4889df mov rdi, rbx
062B37DB: 4c89e1 mov rcx, r12
062B37DE: 4883c410 add rsp, 0x10
062B37E2: e982fdffff jmp 0x62b3569
062B37E7: c6822202000000 mov byte ptr [rdx + 0x222], 0
062B37EE: 4889fb mov rbx, rdi
062B37F1: 4989f6 mov r14, rsi
062B37F4: 4c8d8a20020000 lea r9, [rdx + 0x220]
062B37FB: 4989d7 mov r15, rdx
062B37FE: 4c8d9550ffffff lea r10, [rbp - 0xb0]
062B3805: be02000000 mov esi, 2
062B380A: 4989cc mov r12, rcx
062B380D: 31c9 xor ecx, ecx
062B380F: 488b0542aaa906 mov rax, qword ptr [rip + 0x6a9aa42]
062B3816: 4889da mov rdx, rbx
062B3819: 4d89f0 mov r8, r14
062B381C: 4889c7 mov rdi, rax
062B381F: 4152 push r10
062B3821: 4154 push r12
062B3823: e8d8dafeff call 0x62a1300
062B3828: 4c89fa mov rdx, r15
062B382B: 4c89f6 mov rsi, r14
062B382E: 4889df mov rdi, rbx
062B3831: 4c89e1 mov rcx, r12
062B3834: c5f057c9 vxorps xmm1, xmm1, xmm1
062B3838: 4883c410 add rsp, 0x10
062B383C: e93efdffff jmp 0x62b357f
062B3841: c6823203000000 mov byte ptr [rdx + 0x332], 0
062B3848: 4889fb mov rbx, rdi
062B384B: 4989f6 mov r14, rsi
062B384E: 4c8d8a30030000 lea r9, [rdx + 0x330]
062B3855: 4989d7 mov r15, rdx
062B3858: 4c8d9550ffffff lea r10, [rbp - 0xb0]
062B385F: be03000000 mov esi, 3
062B3864: 4989cc mov r12, rcx
062B3867: 31c9 xor ecx, ecx
062B3869: 488b05e8a9a906 mov rax, qword ptr [rip + 0x6a9a9e8]
062B3870: 4889da mov rdx, rbx
062B3873: 4d89f0 mov r8, r14
062B3876: 4889c7 mov rdi, rax
062B3879: 4152 push r10
062B387B: 4154 push r12
062B387D: e87edafeff call 0x62a1300
062B3882: 4c89fa mov rdx, r15
062B3885: 4c89f6 mov rsi, r14
062B3888: 4889df mov rdi, rbx
062B388B: 4c89e1 mov rcx, r12
062B388E: 4883c410 add rsp, 0x10
062B3892: e9fafcffff jmp 0x62b3591
062B3897: c6824204000000 mov byte ptr [rdx + 0x442], 0
062B389E: 4881c240040000 add rdx, 0x440
062B38A5: 4c8d9d50ffffff lea r11, [rbp - 0xb0]
062B38AC: 4989fa mov r10, rdi
062B38AF: 4989f0 mov r8, rsi
062B38B2: be04000000 mov esi, 4
062B38B7: 488b059aa9a906 mov rax, qword ptr [rip + 0x6a9a99a]
062B38BE: 4989d1 mov r9, rdx
062B38C1: 4c89d2 mov rdx, r10
062B38C4: 4889c7 mov rdi, rax
062B38C7: 4889c8 mov rax, rcx
062B38CA: 31c9 xor ecx, ecx
062B38CC: 4153 push r11
062B38CE: 50 push rax
062B38CF: e82cdafeff call 0x62a1300
062B38D4: 4883c410 add rsp, 0x10
062B38D8: e9cafcffff jmp 0x62b35a7
062B38DD: 4c8bbd48ffffff mov r15, qword ptr [rbp - 0xb8]
062B38E4: 4531f6 xor r14d, r14d
062B38E7: 4c89fa mov rdx, r15
062B38EA: 4c8bbd40ffffff mov r15, qword ptr [rbp - 0xc0]
062B38F1: 488b3d60a9a906 mov rdi, qword ptr [rip + 0x6a9a960]
062B38F8: 488d8550ffffff lea rax, [rbp - 0xb0]
062B38FF: 31f6 xor esi, esi
062B3901: 31c9 xor ecx, ecx
062B3903: 4d89e1 mov r9, r12
062B3906: 4d89f8 mov r8, r15
062B3909: 50 push rax
062B390A: 488b9d38ffffff mov rbx, qword ptr [rbp - 0xc8]
062B3911: 53 push rbx
062B3912: e8e9d9feff call 0x62a1300
062B3917: 4c89e2 mov rdx, r12
062B391A: 4c89fe mov rsi, r15
062B391D: 4889d9 mov rcx, rbx
062B3920: 4883c410 add rsp, 0x10
062B3924: 488bbd48ffffff mov rdi, qword ptr [rbp - 0xb8]
062B392B: c5f057c9 vxorps xmm1, xmm1, xmm1
062B392F: e960fbffff jmp 0x62b3494
062B3934: 4989dc mov r12, rbx
062B3937: 4584f6 test r14b, r14b
062B393A: 0f84fb010000 je 0x62b3b3b
062B3940: 48833d7863130400 cmp qword ptr [rip + 0x4136378], 0
062B3948: 7405 je 0x62b394f
062B394A: e8b1c6d4f9 call 0
062B394F: 64488b042500000000 mov rax, qword ptr fs:[0]
062B3958: 488b3df9a8a906 mov rdi, qword ptr [rip + 0x6a9a8f9]
062B395F: 488bb0d8ffffff mov rsi, qword ptr [rax - 0x28]
062B3966: 4883ec40 sub rsp, 0x40
062B396A: c5fc108550ffffff vmovups ymm0, ymmword ptr [rbp - 0xb0]
062B3972: c5fc108d70ffffff vmovups ymm1, ymmword ptr [rbp - 0x90]
062B397A: 488d5598 lea rdx, [rbp - 0x68]
062B397E: 4889d9 mov rcx, rbx
062B3981: 4d89f8 mov r8, r15
062B3984: 4989dc mov r12, rbx
062B3987: c5fc114c2420 vmovups ymmword ptr [rsp + 0x20], ymm1
062B398D: c5fc110424 vmovups ymmword ptr [rsp], ymm0
062B3992: e8b9d5feff call 0x62a0f50
062B3997: 4883c440 add rsp, 0x40
062B399B: 4531f6 xor r14d, r14d
062B399E: e998010000 jmp 0x62b3b3b
062B39A3: 4989dc mov r12, rbx
062B39A6: 4584f6 test r14b, r14b
062B39A9: 0f8421020000 je 0x62b3bd0
062B39AF: 48833d0963130400 cmp qword ptr [rip + 0x4136309], 0
062B39B7: 7405 je 0x62b39be
062B39B9: e842c6d4f9 call 0
062B39BE: 64488b042500000000 mov rax, qword ptr fs:[0]
062B39C7: 488b3d8aa8a906 mov rdi, qword ptr [rip + 0x6a9a88a]
062B39CE: 488bb0d8ffffff mov rsi, qword ptr [rax - 0x28]
062B39D5: 4883ec40 sub rsp, 0x40
062B39D9: c5fc108550ffffff vmovups ymm0, ymmword ptr [rbp - 0xb0]
062B39E1: c5fc108d70ffffff vmovups ymm1, ymmword ptr [rbp - 0x90]
062B39E9: 488d5598 lea rdx, [rbp - 0x68]
062B39ED: 4889d9 mov rcx, rbx
062B39F0: 4d89f8 mov r8, r15
062B39F3: 4989dc mov r12, rbx
062B39F6: c5fc114c2420 vmovups ymmword ptr [rsp + 0x20], ymm1
062B39FC: c5fc110424 vmovups ymmword ptr [rsp], ymm0
062B3A01: e84ad5feff call 0x62a0f50
062B3A06: 4883c440 add rsp, 0x40
062B3A0A: 4531f6 xor r14d, r14d
062B3A0D: e9be010000 jmp 0x62b3bd0
062B3A12: 4989dc mov r12, rbx
062B3A15: 4584f6 test r14b, r14b
062B3A18: 0f844b020000 je 0x62b3c69
062B3A1E: 48833d9a62130400 cmp qword ptr [rip + 0x413629a], 0
062B3A26: 7405 je 0x62b3a2d
062B3A28: e8d3c5d4f9 call 0
062B3A2D: 64488b042500000000 mov rax, qword ptr fs:[0]
062B3A36: 488b3d1ba8a906 mov rdi, qword ptr [rip + 0x6a9a81b]
062B3A3D: 488bb0d8ffffff mov rsi, qword ptr [rax - 0x28]
062B3A44: 4883ec40 sub rsp, 0x40
062B3A48: c5fc108550ffffff vmovups ymm0, ymmword ptr [rbp - 0xb0]
062B3A50: c5fc108d70ffffff vmovups ymm1, ymmword ptr [rbp - 0x90]
062B3A58: 488d5598 lea rdx, [rbp - 0x68]
062B3A5C: 4889d9 mov rcx, rbx
062B3A5F: 4d89f8 mov r8, r15
062B3A62: 4989dc mov r12, rbx
062B3A65: c5fc114c2420 vmovups ymmword ptr [rsp + 0x20], ymm1
062B3A6B: c5fc110424 vmovups ymmword ptr [rsp], ymm0
062B3A70: e8dbd4feff call 0x62a0f50
062B3A75: 4883c440 add rsp, 0x40
062B3A79: 4531f6 xor r14d, r14d
062B3A7C: e9e8010000 jmp 0x62b3c69
062B3A81: 4989df mov r15, rbx
062B3A84: 4584f6 test r14b, r14b
062B3A87: 0f8471020000 je 0x62b3cfe
062B3A8D: 48833d2b62130400 cmp qword ptr [rip + 0x413622b], 0
062B3A95: 7405 je 0x62b3a9c
062B3A97: e864c5d4f9 call 0
062B3A9C: 64488b042500000000 mov rax, qword ptr fs:[0]
062B3AA5: 488b3daca7a906 mov rdi, qword ptr [rip + 0x6a9a7ac]
062B3AAC: 488bb0d8ffffff mov rsi, qword ptr [rax - 0x28]
062B3AB3: 4883ec40 sub rsp, 0x40
062B3AB7: c5fc108550ffffff vmovups ymm0, ymmword ptr [rbp - 0xb0]
062B3ABF: c5fc108d70ffffff vmovups ymm1, ymmword ptr [rbp - 0x90]
062B3AC7: 488d5598 lea rdx, [rbp - 0x68]
062B3ACB: 4889d9 mov rcx, rbx
062B3ACE: 4d89e0 mov r8, r12
062B3AD1: 4989df mov r15, rbx
062B3AD4: c5fc114c2420 vmovups ymmword ptr [rsp + 0x20], ymm1
062B3ADA: c5fc110424 vmovups ymmword ptr [rsp], ymm0
062B3ADF: e86cd4feff call 0x62a0f50
062B3AE4: 4883c440 add rsp, 0x40
062B3AE8: 4531f6 xor r14d, r14d
062B3AEB: e90e020000 jmp 0x62b3cfe
062B3AF0: 48833dc861130400 cmp qword ptr [rip + 0x41361c8], 0
062B3AF8: 7405 je 0x62b3aff
062B3AFA: e801c5d4f9 call 0
062B3AFF: 64488b042500000000 mov rax, qword ptr fs:[0]
062B3B08: 488b3d49a7a906 mov rdi, qword ptr [rip + 0x6a9a749]
062B3B0F: 4c8d6598 lea r12, [rbp - 0x68]
062B3B13: 4889da mov rdx, rbx
062B3B16: 4d89f8 mov r8, r15
062B3B19: 4c89e1 mov rcx, r12
062B3B1C: 488bb0d8ffffff mov rsi, qword ptr [rax - 0x28]
062B3B23: e818d3feff call 0x62a0e40
062B3B28: 41b601 mov r14b, 1
062B3B2B: 31c0 xor eax, eax
062B3B2D: 48898555ffffff mov qword ptr [rbp - 0xab], rax
062B3B34: 48898550ffffff mov qword ptr [rbp - 0xb0], rax
062B3B3B: 4c89e2 mov rdx, r12
062B3B3E: 4c8ba540ffffff mov r12, qword ptr [rbp - 0xc0]
062B3B45: 488b3d0ca7a906 mov rdi, qword ptr [rip + 0x6a9a70c]
062B3B4C: 4c8b8d38ffffff mov r9, qword ptr [rbp - 0xc8]
062B3B53: 488d8550ffffff lea rax, [rbp - 0xb0]
062B3B5A: be01000000 mov esi, 1
062B3B5F: 31c9 xor ecx, ecx
062B3B61: 4d89e0 mov r8, r12
062B3B64: 50 push rax
062B3B65: 4157 push r15
062B3B67: e894d7feff call 0x62a1300
062B3B6C: 4c89e6 mov rsi, r12
062B3B6F: 4c89f9 mov rcx, r15
062B3B72: 4883c410 add rsp, 0x10
062B3B76: 488b9548ffffff mov rdx, qword ptr [rbp - 0xb8]
062B3B7D: 4889df mov rdi, rbx
062B3B80: e921f9ffff jmp 0x62b34a6
062B3B85: 48833d3361130400 cmp qword ptr [rip + 0x4136133], 0
062B3B8D: 7405 je 0x62b3b94
062B3B8F: e86cc4d4f9 call 0
062B3B94: 64488b042500000000 mov rax, qword ptr fs:[0]
062B3B9D: 488b3db4a6a906 mov rdi, qword ptr [rip + 0x6a9a6b4]
062B3BA4: 4c8d6598 lea r12, [rbp - 0x68]
062B3BA8: 4889da mov rdx, rbx
062B3BAB: 4d89f8 mov r8, r15
062B3BAE: 4c89e1 mov rcx, r12
062B3BB1: 488bb0d8ffffff mov rsi, qword ptr [rax - 0x28]
062B3BB8: e883d2feff call 0x62a0e40
062B3BBD: 41b601 mov r14b, 1
062B3BC0: 31c0 xor eax, eax
062B3BC2: 48898555ffffff mov qword ptr [rbp - 0xab], rax
062B3BC9: 48898550ffffff mov qword ptr [rbp - 0xb0], rax
062B3BD0: 4c89e2 mov rdx, r12
062B3BD3: 4c8ba540ffffff mov r12, qword ptr [rbp - 0xc0]
062B3BDA: 488b3d77a6a906 mov rdi, qword ptr [rip + 0x6a9a677]
062B3BE1: 4c8b8d38ffffff mov r9, qword ptr [rbp - 0xc8]
062B3BE8: 488d8550ffffff lea rax, [rbp - 0xb0]
062B3BEF: be02000000 mov esi, 2
062B3BF4: 31c9 xor ecx, ecx
062B3BF6: 4d89e0 mov r8, r12
062B3BF9: 50 push rax
062B3BFA: 4157 push r15
062B3BFC: e8ffd6feff call 0x62a1300
062B3C01: 4c89e6 mov rsi, r12
062B3C04: 4c89f9 mov rcx, r15
062B3C07: 4883c410 add rsp, 0x10
062B3C0B: 488b9548ffffff mov rdx, qword ptr [rbp - 0xb8]
062B3C12: 4889df mov rdi, rbx
062B3C15: c5f057c9 vxorps xmm1, xmm1, xmm1
062B3C19: e99ef8ffff jmp 0x62b34bc
062B3C1E: 48833d9a60130400 cmp qword ptr [rip + 0x413609a], 0
062B3C26: 7405 je 0x62b3c2d
062B3C28: e8d3c3d4f9 call 0
062B3C2D: 64488b042500000000 mov rax, qword ptr fs:[0]
062B3C36: 488b3d1ba6a906 mov rdi, qword ptr [rip + 0x6a9a61b]
062B3C3D: 4c8d6598 lea r12, [rbp - 0x68]
062B3C41: 4889da mov rdx, rbx
062B3C44: 4d89f8 mov r8, r15
062B3C47: 4c89e1 mov rcx, r12
062B3C4A: 488bb0d8ffffff mov rsi, qword ptr [rax - 0x28]
062B3C51: e8ead1feff call 0x62a0e40
062B3C56: 41b601 mov r14b, 1
062B3C59: 31c0 xor eax, eax
062B3C5B: 48898555ffffff mov qword ptr [rbp - 0xab], rax
062B3C62: 48898550ffffff mov qword ptr [rbp - 0xb0], rax
062B3C69: 4c89e2 mov rdx, r12
062B3C6C: 4c8ba540ffffff mov r12, qword ptr [rbp - 0xc0]
062B3C73: 488b3ddea5a906 mov rdi, qword ptr [rip + 0x6a9a5de]
062B3C7A: 4c8b8d38ffffff mov r9, qword ptr [rbp - 0xc8]
062B3C81: 488d8550ffffff lea rax, [rbp - 0xb0]
062B3C88: be03000000 mov esi, 3
062B3C8D: 31c9 xor ecx, ecx
062B3C8F: 4d89e0 mov r8, r12
062B3C92: 50 push rax
062B3C93: 4157 push r15
062B3C95: e866d6feff call 0x62a1300
062B3C9A: 4c89e6 mov rsi, r12
062B3C9D: 4c89f9 mov rcx, r15
062B3CA0: 4883c410 add rsp, 0x10
062B3CA4: 488b9548ffffff mov rdx, qword ptr [rbp - 0xb8]
062B3CAB: 4889df mov rdi, rbx
062B3CAE: e91bf8ffff jmp 0x62b34ce
062B3CB3: 48833d0560130400 cmp qword ptr [rip + 0x4136005], 0
062B3CBB: 7405 je 0x62b3cc2
062B3CBD: e83ec3d4f9 call 0
062B3CC2: 64488b042500000000 mov rax, qword ptr fs:[0]
062B3CCB: 488b3d86a5a906 mov rdi, qword ptr [rip + 0x6a9a586]
062B3CD2: 4c8d7d98 lea r15, [rbp - 0x68]
062B3CD6: 4889da mov rdx, rbx
062B3CD9: 4d89e0 mov r8, r12
062B3CDC: 4c89f9 mov rcx, r15
062B3CDF: 488bb0d8ffffff mov rsi, qword ptr [rax - 0x28]
062B3CE6: e855d1feff call 0x62a0e40
062B3CEB: 41b601 mov r14b, 1
062B3CEE: 31c0 xor eax, eax
062B3CF0: 48898555ffffff mov qword ptr [rbp - 0xab], rax
062B3CF7: 48898550ffffff mov qword ptr [rbp - 0xb0], rax
062B3CFE: 488b3d53a5a906 mov rdi, qword ptr [rip + 0x6a9a553]
062B3D05: 4c8b8540ffffff mov r8, qword ptr [rbp - 0xc0]
062B3D0C: 4c8b8d48ffffff mov r9, qword ptr [rbp - 0xb8]
062B3D13: 488d8550ffffff lea rax, [rbp - 0xb0]
062B3D1A: 31c9 xor ecx, ecx
062B3D1C: be04000000 mov esi, 4
062B3D21: 4c89fa mov rdx, r15
062B3D24: 50 push rax
062B3D25: 4154 push r12
062B3D27: e8d4d5feff call 0x62a1300
062B3D2C: 4c89e1 mov rcx, r12
062B3D2F: 4883c410 add rsp, 0x10
062B3D33: 4889df mov rdi, rbx
062B3D36: e9a9f7ffff jmp 0x62b34e4
