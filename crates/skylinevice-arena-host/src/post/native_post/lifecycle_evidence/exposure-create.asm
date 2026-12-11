# ELF SHA256 8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a
029936B0: 55                               push rbp
029936B1: 4889e5                           mov rbp, rsp
029936B4: 4157                             push r15
029936B6: 4156                             push r14
029936B8: 4155                             push r13
029936BA: 4154                             push r12
029936BC: 53                               push rbx
029936BD: 4881ecc8050000                   sub rsp, 0x5c8
029936C4: 488b05dd68a507                   mov rax, qword ptr [rip + 0x7a568dd]
029936CB: 89b51cfaffff                     mov dword ptr [rbp - 0x5e4], esi
029936D1: 488d8d52faffff                   lea rcx, [rbp - 0x5ae]
029936D8: c5f857c0                         vxorps xmm0, xmm0, xmm0
029936DC: 4889fb                           mov rbx, rdi
029936DF: 4c8d8580fbffff                   lea r8, [rbp - 0x480]
029936E6: 31f6                             xor esi, esi
029936E8: 4531c9                           xor r9d, r9d
029936EB: 488b00                           mov rax, qword ptr [rax]
029936EE: 488945d0                         mov qword ptr [rbp - 0x30], rax
029936F2: 488d45c0                         lea rax, [rbp - 0x40]
029936F6: 66c741040100                     mov word ptr [rcx + 4], 1
029936FC: c6410a01                         mov byte ptr [rcx + 0xa], 1
02993700: c741060102ff00                   mov dword ptr [rcx + 6], 0xff0201
02993707: 66c7410b0000                     mov word ptr [rcx + 0xb], 0
0299370D: c6410d10                         mov byte ptr [rcx + 0xd], 0x10
02993711: c70105000100                     mov dword ptr [rcx], 0x10005
02993717: 48898528fbffff                   mov qword ptr [rbp - 0x4d8], rax
0299371E: c5f81100                         vmovups xmmword ptr [rax], xmm0
02993722: 48c78530fbffff10000000           mov qword ptr [rbp - 0x4d0], 0x10
0299372D: c5f8118538fbffff                 vmovups xmmword ptr [rbp - 0x4c8], xmm0
02993735: 31c0                             xor eax, eax
02993737: 48898545fbffff                   mov qword ptr [rbp - 0x4bb], rax
0299373E: 488b5728                         mov rdx, qword ptr [rdi + 0x28]
02993742: c4c1781100                       vmovups xmmword ptr [r8], xmm0
02993747: 31ff                             xor edi, edi
02993749: 50                               push rax
0299374A: 6888010000                       push 0x188
0299374F: e8ec2d23ff                       call 0x1bc6540
02993754: 4883c410                         add rsp, 0x10
02993758: 4989c7                           mov r15, rax
0299375B: 4885c0                           test rax, rax
0299375E: 7410                             je 0x2993770
02993760: 488b7330                         mov rsi, qword ptr [rbx + 0x30]
02993764: 4c89ff                           mov rdi, r15
02993767: e8945f23ff                       call 0x1bc9700
0299376C: 48894330                         mov qword ptr [rbx + 0x30], rax
02993770: 4c897b28                         mov qword ptr [rbx + 0x28], r15
02993774: e857fdffff                       call 0x29934d0
02993779: 83f805                           cmp eax, 5
0299377C: 0f844b070000                     je 0x2993ecd
02993782: c5fc1005c6554307                 vmovups ymm0, ymmword ptr [rip + 0x74355c6]
0299378A: 488d4580                         lea rax, [rbp - 0x80]
0299378E: 488d8d52faffff                   lea rcx, [rbp - 0x5ae]
02993795: 4c8d8d00fbffff                   lea r9, [rbp - 0x500]
0299379C: 4c8d8580fbffff                   lea r8, [rbp - 0x480]
029937A3: 31ff                             xor edi, edi
029937A5: 31f6                             xor esi, esi
029937A7: c6410702                         mov byte ptr [rcx + 7], 2
029937AB: c70102000200                     mov dword ptr [rcx], 0x20002
029937B1: 498901                           mov qword ptr [r9], rax
029937B4: c6410d10                         mov byte ptr [rcx + 0xd], 0x10
029937B8: 49c7410840000000                 mov qword ptr [r9 + 8], 0x40
029937C0: c5fc114020                       vmovups ymmword ptr [rax + 0x20], ymm0
029937C5: c5fc100563554307                 vmovups ymm0, ymmword ptr [rip + 0x7435563]
029937CD: c5fc1100                         vmovups ymmword ptr [rax], ymm0
029937D1: c5f857c0                         vxorps xmm0, xmm0, xmm0
029937D5: c4c178114110                     vmovups xmmword ptr [r9 + 0x10], xmm0
029937DB: 31c0                             xor eax, eax
029937DD: 4989411d                         mov qword ptr [r9 + 0x1d], rax
029937E1: 488b5308                         mov rdx, qword ptr [rbx + 8]
029937E5: c4c1781100                       vmovups xmmword ptr [r8], xmm0
029937EA: 50                               push rax
029937EB: 6888010000                       push 0x188
029937F0: e84b2d23ff                       call 0x1bc6540
029937F5: 4883c410                         add rsp, 0x10
029937F9: 4989c7                           mov r15, rax
029937FC: 4885c0                           test rax, rax
029937FF: 7410                             je 0x2993811
02993801: 488b7318                         mov rsi, qword ptr [rbx + 0x18]
02993805: 4c89ff                           mov rdi, r15
02993808: e8f35e23ff                       call 0x1bc9700
0299380D: 48894318                         mov qword ptr [rbx + 0x18], rax
02993811: 4c897b08                         mov qword ptr [rbx + 8], r15
02993815: 4c8d8580fbffff                   lea r8, [rbp - 0x480]
0299381C: c5f857c0                         vxorps xmm0, xmm0, xmm0
02993820: 488d8d52faffff                   lea rcx, [rbp - 0x5ae]
02993827: 4c8d8d00fbffff                   lea r9, [rbp - 0x500]
0299382E: 31ff                             xor edi, edi
02993830: 31f6                             xor esi, esi
02993832: 488b5310                         mov rdx, qword ptr [rbx + 0x10]
02993836: c4c1781100                       vmovups xmmword ptr [r8], xmm0
0299383B: 6a00                             push 0
0299383D: 6888010000                       push 0x188
02993842: e8f92c23ff                       call 0x1bc6540
02993847: 4883c410                         add rsp, 0x10
0299384B: 4989c7                           mov r15, rax
0299384E: 4885c0                           test rax, rax
02993851: 7410                             je 0x2993863
02993853: 488b7320                         mov rsi, qword ptr [rbx + 0x20]
02993857: 4c89ff                           mov rdi, r15
0299385A: e8a15e23ff                       call 0x1bc9700
0299385F: 48894320                         mov qword ptr [rbx + 0x20], rax
02993863: 4c897b10                         mov qword ptr [rbx + 0x10], r15
02993867: c78552faffff01000100             mov dword ptr [rbp - 0x5ae], 0x10001
02993871: c6855ffaffff10                   mov byte ptr [rbp - 0x5a1], 0x10
02993878: e853fcffff                       call 0x29934d0
0299387D: 83f805                           cmp eax, 5
02993880: 0f84aa060000                     je 0x2993f30
02993886: 4c8da5d8faffff                   lea r12, [rbp - 0x528]
0299388D: 488d8540faffff                   lea rax, [rbp - 0x5c0]
02993894: c5f857c0                         vxorps xmm0, xmm0, xmm0
02993898: c605f9bfa30801                   mov byte ptr [rip + 0x8a3bff9], 1
0299389F: c78552faffff01000100             mov dword ptr [rbp - 0x5ae], 0x10001
029938A9: 4531f6                           xor r14d, r14d
029938AC: c5f81100                         vmovups xmmword ptr [rax], xmm0
029938B0: 49890424                         mov qword ptr [r12], rax
029938B4: b810000000                       mov eax, 0x10
029938B9: 4989442408                       mov qword ptr [r12 + 8], rax
029938BE: c4c17811442410                   vmovups xmmword ptr [r12 + 0x10], xmm0
029938C5: 4d8974241d                       mov qword ptr [r12 + 0x1d], r14
029938CA: 4883ec08                         sub rsp, 8
029938CE: b82d000000                       mov eax, 0x2d
029938D3: bf01000000                       mov edi, 1
029938D8: be10000000                       mov esi, 0x10
029938DD: ba01000000                       mov edx, 1
029938E2: 4c89e1                           mov rcx, r12
029938E5: 41b888010000                     mov r8d, 0x188
029938EB: 4531c9                           xor r9d, r9d
029938EE: 4156                             push r14
029938F0: 4156                             push r14
029938F2: 50                               push rax
029938F3: e8d81fc4ff                       call 0x25d58d0
029938F8: 4883c420                         add rsp, 0x20
029938FC: 48894338                         mov qword ptr [rbx + 0x38], rax
02993900: 4c8dbd80fbffff                   lea r15, [rbp - 0x480]
02993907: 49bd00000000ffffffff             movabs r13, 0xffffffff00000000
02993911: 4889c7                           mov rdi, rax
02993914: 488b5348                         mov rdx, qword ptr [rbx + 0x48]
02993918: 4c89fe                           mov rsi, r15
0299391B: 4d892f                           mov qword ptr [r15], r13
0299391E: 45897708                         mov dword ptr [r15 + 8], r14d
02993922: e819a29cfe                       call 0x135db40
02993927: 48894348                         mov qword ptr [rbx + 0x48], rax
0299392B: 4883ec08                         sub rsp, 8
0299392F: 4c89e1                           mov rcx, r12
02993932: 4d89ec                           mov r12, r13
02993935: bf01000000                       mov edi, 1
0299393A: be10000000                       mov esi, 0x10
0299393F: ba01000000                       mov edx, 1
02993944: 41b888010000                     mov r8d, 0x188
0299394A: 4531c9                           xor r9d, r9d
0299394D: 4156                             push r14
0299394F: 4156                             push r14
02993951: b82d000000                       mov eax, 0x2d
02993956: 50                               push rax
02993957: 41bd2d000000                     mov r13d, 0x2d
0299395D: e86e1fc4ff                       call 0x25d58d0
02993962: 4883c420                         add rsp, 0x20
02993966: 48894340                         mov qword ptr [rbx + 0x40], rax
0299396A: 4889c7                           mov rdi, rax
0299396D: 4c89fe                           mov rsi, r15
02993970: 488b5350                         mov rdx, qword ptr [rbx + 0x50]
02993974: 4d8927                           mov qword ptr [r15], r12
02993977: 45897708                         mov dword ptr [r15 + 8], r14d
0299397B: e8c0a19cfe                       call 0x135db40
02993980: c4e279180553692e07               vbroadcastss xmm0, dword ptr [rip + 0x72e6953]
02993989: 48894350                         mov qword ptr [rbx + 0x50], rax
0299398D: 488d8530faffff                   lea rax, [rbp - 0x5d0]
02993994: 488d8db0faffff                   lea rcx, [rbp - 0x550]
0299399B: 488901                           mov qword ptr [rcx], rax
0299399E: c5f81100                         vmovups xmmword ptr [rax], xmm0
029939A2: b810000000                       mov eax, 0x10
029939A7: c5f857c0                         vxorps xmm0, xmm0, xmm0
029939AB: 48894108                         mov qword ptr [rcx + 8], rax
029939AF: c5f8114110                       vmovups xmmword ptr [rcx + 0x10], xmm0
029939B4: 4c89711d                         mov qword ptr [rcx + 0x1d], r14
029939B8: 4883ec08                         sub rsp, 8
029939BC: bf01000000                       mov edi, 1
029939C1: be10000000                       mov esi, 0x10
029939C6: 31d2                             xor edx, edx
029939C8: 41b808000000                     mov r8d, 8
029939CE: 4531c9                           xor r9d, r9d
029939D1: 4156                             push r14
029939D3: 4156                             push r14
029939D5: 4155                             push r13
029939D7: e8b45fb3fe                       call 0x14c9990
029939DC: 4883c420                         add rsp, 0x20
029939E0: ba00040000                       mov edx, 0x400
029939E5: 4c89ff                           mov rdi, r15
029939E8: 31f6                             xor esi, esi
029939EA: 48894358                         mov qword ptr [rbx + 0x58], rax
029939EE: e83d3e5d06                       call 0x8f67830
029939F3: 4c89bd88faffff                   mov qword ptr [rbp - 0x578], r15
029939FA: 48c78590faffff00040000           mov qword ptr [rbp - 0x570], 0x400
02993A05: c5f857c0                         vxorps xmm0, xmm0, xmm0
02993A09: c5f8118598faffff                 vmovups xmmword ptr [rbp - 0x568], xmm0
