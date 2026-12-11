029936B0: 55 push rbp
029936B1: 4889e5 mov rbp, rsp
029936B4: 4157 push r15
029936B6: 4156 push r14
029936B8: 4155 push r13
029936BA: 4154 push r12
029936BC: 53 push rbx
029936BD: 4881ecc8050000 sub rsp, 0x5c8
029936C4: 488b05dd68a507 mov rax, qword ptr [rip + 0x7a568dd]
029936CB: 89b51cfaffff mov dword ptr [rbp - 0x5e4], esi
029936D1: 488d8d52faffff lea rcx, [rbp - 0x5ae]
029936D8: c5f857c0 vxorps xmm0, xmm0, xmm0
029936DC: 4889fb mov rbx, rdi
029936DF: 4c8d8580fbffff lea r8, [rbp - 0x480]
029936E6: 31f6 xor esi, esi
029936E8: 4531c9 xor r9d, r9d
029936EB: 488b00 mov rax, qword ptr [rax]
029936EE: 488945d0 mov qword ptr [rbp - 0x30], rax
029936F2: 488d45c0 lea rax, [rbp - 0x40]
029936F6: 66c741040100 mov word ptr [rcx + 4], 1
029936FC: c6410a01 mov byte ptr [rcx + 0xa], 1
02993700: c741060102ff00 mov dword ptr [rcx + 6], 0xff0201
02993707: 66c7410b0000 mov word ptr [rcx + 0xb], 0
0299370D: c6410d10 mov byte ptr [rcx + 0xd], 0x10
02993711: c70105000100 mov dword ptr [rcx], 0x10005
02993717: 48898528fbffff mov qword ptr [rbp - 0x4d8], rax
0299371E: c5f81100 vmovups xmmword ptr [rax], xmm0
02993722: 48c78530fbffff10000000 mov qword ptr [rbp - 0x4d0], 0x10
0299372D: c5f8118538fbffff vmovups xmmword ptr [rbp - 0x4c8], xmm0
02993735: 31c0 xor eax, eax
02993737: 48898545fbffff mov qword ptr [rbp - 0x4bb], rax
0299373E: 488b5728 mov rdx, qword ptr [rdi + 0x28]
02993742: c4c1781100 vmovups xmmword ptr [r8], xmm0
02993747: 31ff xor edi, edi
02993749: 50 push rax
0299374A: 6888010000 push 0x188
0299374F: e8ec2d23ff call 0x1bc6540
02993754: 4883c410 add rsp, 0x10
02993758: 4989c7 mov r15, rax
0299375B: 4885c0 test rax, rax
0299375E: 7410 je 0x2993770
02993760: 488b7330 mov rsi, qword ptr [rbx + 0x30]
02993764: 4c89ff mov rdi, r15
02993767: e8945f23ff call 0x1bc9700
0299376C: 48894330 mov qword ptr [rbx + 0x30], rax
02993770: 4c897b28 mov qword ptr [rbx + 0x28], r15
02993774: e857fdffff call 0x29934d0
02993779: 83f805 cmp eax, 5
0299377C: 0f844b070000 je 0x2993ecd
02993782: c5fc1005c6554307 vmovups ymm0, ymmword ptr [rip + 0x74355c6]
0299378A: 488d4580 lea rax, [rbp - 0x80]
0299378E: 488d8d52faffff lea rcx, [rbp - 0x5ae]
02993795: 4c8d8d00fbffff lea r9, [rbp - 0x500]
0299379C: 4c8d8580fbffff lea r8, [rbp - 0x480]
029937A3: 31ff xor edi, edi
029937A5: 31f6 xor esi, esi
029937A7: c6410702 mov byte ptr [rcx + 7], 2
029937AB: c70102000200 mov dword ptr [rcx], 0x20002
029937B1: 498901 mov qword ptr [r9], rax
029937B4: c6410d10 mov byte ptr [rcx + 0xd], 0x10
029937B8: 49c7410840000000 mov qword ptr [r9 + 8], 0x40
029937C0: c5fc114020 vmovups ymmword ptr [rax + 0x20], ymm0
029937C5: c5fc100563554307 vmovups ymm0, ymmword ptr [rip + 0x7435563]
029937CD: c5fc1100 vmovups ymmword ptr [rax], ymm0
029937D1: c5f857c0 vxorps xmm0, xmm0, xmm0
029937D5: c4c178114110 vmovups xmmword ptr [r9 + 0x10], xmm0
029937DB: 31c0 xor eax, eax
029937DD: 4989411d mov qword ptr [r9 + 0x1d], rax
029937E1: 488b5308 mov rdx, qword ptr [rbx + 8]
029937E5: c4c1781100 vmovups xmmword ptr [r8], xmm0
029937EA: 50 push rax
029937EB: 6888010000 push 0x188
029937F0: e84b2d23ff call 0x1bc6540
029937F5: 4883c410 add rsp, 0x10
029937F9: 4989c7 mov r15, rax
029937FC: 4885c0 test rax, rax
029937FF: 7410 je 0x2993811
02993801: 488b7318 mov rsi, qword ptr [rbx + 0x18]
02993805: 4c89ff mov rdi, r15
02993808: e8f35e23ff call 0x1bc9700
0299380D: 48894318 mov qword ptr [rbx + 0x18], rax
02993811: 4c897b08 mov qword ptr [rbx + 8], r15
02993815: 4c8d8580fbffff lea r8, [rbp - 0x480]
0299381C: c5f857c0 vxorps xmm0, xmm0, xmm0
02993820: 488d8d52faffff lea rcx, [rbp - 0x5ae]
02993827: 4c8d8d00fbffff lea r9, [rbp - 0x500]
0299382E: 31ff xor edi, edi
02993830: 31f6 xor esi, esi
02993832: 488b5310 mov rdx, qword ptr [rbx + 0x10]
02993836: c4c1781100 vmovups xmmword ptr [r8], xmm0
0299383B: 6a00 push 0
0299383D: 6888010000 push 0x188
02993842: e8f92c23ff call 0x1bc6540
02993847: 4883c410 add rsp, 0x10
0299384B: 4989c7 mov r15, rax
0299384E: 4885c0 test rax, rax
02993851: 7410 je 0x2993863
02993853: 488b7320 mov rsi, qword ptr [rbx + 0x20]
02993857: 4c89ff mov rdi, r15
0299385A: e8a15e23ff call 0x1bc9700
0299385F: 48894320 mov qword ptr [rbx + 0x20], rax
02993863: 4c897b10 mov qword ptr [rbx + 0x10], r15
02993867: c78552faffff01000100 mov dword ptr [rbp - 0x5ae], 0x10001
02993871: c6855ffaffff10 mov byte ptr [rbp - 0x5a1], 0x10
02993878: e853fcffff call 0x29934d0
0299387D: 83f805 cmp eax, 5
02993880: 0f84aa060000 je 0x2993f30
02993886: 4c8da5d8faffff lea r12, [rbp - 0x528]
0299388D: 488d8540faffff lea rax, [rbp - 0x5c0]
02993894: c5f857c0 vxorps xmm0, xmm0, xmm0
02993898: c605f9bfa30801 mov byte ptr [rip + 0x8a3bff9], 1
0299389F: c78552faffff01000100 mov dword ptr [rbp - 0x5ae], 0x10001
029938A9: 4531f6 xor r14d, r14d
029938AC: c5f81100 vmovups xmmword ptr [rax], xmm0
029938B0: 49890424 mov qword ptr [r12], rax
029938B4: b810000000 mov eax, 0x10
029938B9: 4989442408 mov qword ptr [r12 + 8], rax
029938BE: c4c17811442410 vmovups xmmword ptr [r12 + 0x10], xmm0
029938C5: 4d8974241d mov qword ptr [r12 + 0x1d], r14
029938CA: 4883ec08 sub rsp, 8
029938CE: b82d000000 mov eax, 0x2d
029938D3: bf01000000 mov edi, 1
029938D8: be10000000 mov esi, 0x10
029938DD: ba01000000 mov edx, 1
029938E2: 4c89e1 mov rcx, r12
029938E5: 41b888010000 mov r8d, 0x188
029938EB: 4531c9 xor r9d, r9d
029938EE: 4156 push r14
029938F0: 4156 push r14
029938F2: 50 push rax
029938F3: e8d81fc4ff call 0x25d58d0
029938F8: 4883c420 add rsp, 0x20
029938FC: 48894338 mov qword ptr [rbx + 0x38], rax
02993900: 4c8dbd80fbffff lea r15, [rbp - 0x480]
02993907: 49bd00000000ffffffff movabs r13, 0xffffffff00000000
02993911: 4889c7 mov rdi, rax
02993914: 488b5348 mov rdx, qword ptr [rbx + 0x48]
02993918: 4c89fe mov rsi, r15
0299391B: 4d892f mov qword ptr [r15], r13
0299391E: 45897708 mov dword ptr [r15 + 8], r14d
02993922: e819a29cfe call 0x135db40
02993927: 48894348 mov qword ptr [rbx + 0x48], rax
0299392B: 4883ec08 sub rsp, 8
0299392F: 4c89e1 mov rcx, r12
02993932: 4d89ec mov r12, r13
02993935: bf01000000 mov edi, 1
0299393A: be10000000 mov esi, 0x10
0299393F: ba01000000 mov edx, 1
02993944: 41b888010000 mov r8d, 0x188
0299394A: 4531c9 xor r9d, r9d
0299394D: 4156 push r14
0299394F: 4156 push r14
02993951: b82d000000 mov eax, 0x2d
02993956: 50 push rax
02993957: 41bd2d000000 mov r13d, 0x2d
0299395D: e86e1fc4ff call 0x25d58d0
02993962: 4883c420 add rsp, 0x20
02993966: 48894340 mov qword ptr [rbx + 0x40], rax
0299396A: 4889c7 mov rdi, rax
0299396D: 4c89fe mov rsi, r15
02993970: 488b5350 mov rdx, qword ptr [rbx + 0x50]
02993974: 4d8927 mov qword ptr [r15], r12
02993977: 45897708 mov dword ptr [r15 + 8], r14d
0299397B: e8c0a19cfe call 0x135db40
02993980: c4e279180553692e07 vbroadcastss xmm0, dword ptr [rip + 0x72e6953]
02993989: 48894350 mov qword ptr [rbx + 0x50], rax
0299398D: 488d8530faffff lea rax, [rbp - 0x5d0]
02993994: 488d8db0faffff lea rcx, [rbp - 0x550]
0299399B: 488901 mov qword ptr [rcx], rax
0299399E: c5f81100 vmovups xmmword ptr [rax], xmm0
029939A2: b810000000 mov eax, 0x10
029939A7: c5f857c0 vxorps xmm0, xmm0, xmm0
029939AB: 48894108 mov qword ptr [rcx + 8], rax
029939AF: c5f8114110 vmovups xmmword ptr [rcx + 0x10], xmm0
029939B4: 4c89711d mov qword ptr [rcx + 0x1d], r14
029939B8: 4883ec08 sub rsp, 8
029939BC: bf01000000 mov edi, 1
029939C1: be10000000 mov esi, 0x10
029939C6: 31d2 xor edx, edx
029939C8: 41b808000000 mov r8d, 8
029939CE: 4531c9 xor r9d, r9d
029939D1: 4156 push r14
029939D3: 4156 push r14
029939D5: 4155 push r13
029939D7: e8b45fb3fe call 0x14c9990
029939DC: 4883c420 add rsp, 0x20
029939E0: ba00040000 mov edx, 0x400
029939E5: 4c89ff mov rdi, r15
029939E8: 31f6 xor esi, esi
029939EA: 48894358 mov qword ptr [rbx + 0x58], rax
029939EE: e83d3e5d06 call 0x8f67830
029939F3: 4c89bd88faffff mov qword ptr [rbp - 0x578], r15
029939FA: 48c78590faffff00040000 mov qword ptr [rbp - 0x570], 0x400
02993A05: c5f857c0 vxorps xmm0, xmm0, xmm0
02993A09: c5f8118598faffff vmovups xmmword ptr [rbp - 0x568], xmm0
02993A11: 4c89b5a5faffff mov qword ptr [rbp - 0x55b], r14
02993A18: 4c397360 cmp qword ptr [rbx + 0x60], r14
02993A1C: 755a jne 0x2993a78
02993A1E: 4883ec08 sub rsp, 8
02993A22: 488d8d88faffff lea rcx, [rbp - 0x578]
02993A29: bf00010000 mov edi, 0x100
02993A2E: be04000000 mov esi, 4
02993A33: ba01000000 mov edx, 1
02993A38: 41b888010000 mov r8d, 0x188
02993A3E: 4531c9 xor r9d, r9d
02993A41: 6a00 push 0
02993A43: 6a2a push 0x2a
02993A45: 68ff000000 push 0xff
02993A4A: e8811ec4ff call 0x25d58d0
02993A4F: 4883c420 add rsp, 0x20
02993A53: 48894360 mov qword ptr [rbx + 0x60], rax
02993A57: 488db550fbffff lea rsi, [rbp - 0x4b0]
02993A5E: 4889c7 mov rdi, rax
02993A61: 488b5368 mov rdx, qword ptr [rbx + 0x68]
02993A65: 4c8926 mov qword ptr [rsi], r12
02993A68: c7460800000000 mov dword ptr [rsi + 8], 0
02993A6F: e8cca09cfe call 0x135db40
02993A74: 48894368 mov qword ptr [rbx + 0x68], rax
02993A78: 48837b7000 cmp qword ptr [rbx + 0x70], 0
02993A7D: 755a jne 0x2993ad9
02993A7F: 4883ec08 sub rsp, 8
02993A83: 488d8d88faffff lea rcx, [rbp - 0x578]
02993A8A: bf00010000 mov edi, 0x100
02993A8F: be04000000 mov esi, 4
02993A94: ba01000000 mov edx, 1
02993A99: 41b888010000 mov r8d, 0x188
02993A9F: 4531c9 xor r9d, r9d
02993AA2: 6a00 push 0
02993AA4: 6a2a push 0x2a
02993AA6: 68ff000000 push 0xff
02993AAB: e8201ec4ff call 0x25d58d0
02993AB0: 4883c420 add rsp, 0x20
02993AB4: 48894370 mov qword ptr [rbx + 0x70], rax
02993AB8: 488db550fbffff lea rsi, [rbp - 0x4b0]
02993ABF: 4889c7 mov rdi, rax
02993AC2: 488b5378 mov rdx, qword ptr [rbx + 0x78]
02993AC6: 4c8926 mov qword ptr [rsi], r12
02993AC9: c7460800000000 mov dword ptr [rsi + 8], 0
02993AD0: e86ba09cfe call 0x135db40
02993AD5: 48894378 mov qword ptr [rbx + 0x78], rax
02993AD9: 488b9380000000 mov rdx, qword ptr [rbx + 0x80]
02993AE0: 4c8d8550fbffff lea r8, [rbp - 0x4b0]
02993AE7: c5f857c0 vxorps xmm0, xmm0, xmm0
02993AEB: 488d8d52faffff lea rcx, [rbp - 0x5ae]
02993AF2: 4c8d8d28fbffff lea r9, [rbp - 0x4d8]
02993AF9: 31ff xor edi, edi
02993AFB: 31f6 xor esi, esi
02993AFD: c4c1781100 vmovups xmmword ptr [r8], xmm0
02993B02: 6a00 push 0
02993B04: 6888010000 push 0x188
02993B09: e8322a23ff call 0x1bc6540
02993B0E: 4883c410 add rsp, 0x10
02993B12: 4989c7 mov r15, rax
02993B15: 4885c0 test rax, rax
02993B18: 7416 je 0x2993b30
02993B1A: 488bb388000000 mov rsi, qword ptr [rbx + 0x88]
02993B21: 4c89ff mov rdi, r15
02993B24: e8d75b23ff call 0x1bc9700
02993B29: 48898388000000 mov qword ptr [rbx + 0x88], rax
02993B30: 488d8520faffff lea rax, [rbp - 0x5e0]
02993B37: 488d8d60faffff lea rcx, [rbp - 0x5a0]
02993B3E: 4c89bb80000000 mov qword ptr [rbx + 0x80], r15
02993B45: c5f857c0 vxorps xmm0, xmm0, xmm0
02993B49: 488901 mov qword ptr [rcx], rax
02993B4C: 48c7410810000000 mov qword ptr [rcx + 8], 0x10
02993B54: c5f8114110 vmovups xmmword ptr [rcx + 0x10], xmm0
02993B59: c5f81100 vmovups xmmword ptr [rax], xmm0
02993B5D: 48c7411d00000000 mov qword ptr [rcx + 0x1d], 0
02993B65: 4883ec08 sub rsp, 8
02993B69: bf01000000 mov edi, 1
02993B6E: be10000000 mov esi, 0x10
02993B73: ba01000000 mov edx, 1
02993B78: 41b888000000 mov r8d, 0x88
02993B7E: 4531c9 xor r9d, r9d
02993B81: ffb370030000 push qword ptr [rbx + 0x370]
02993B87: 6a02 push 2
02993B89: 68ff000000 push 0xff
02993B8E: e83d1dc4ff call 0x25d58d0
02993B93: 4883c420 add rsp, 0x20
02993B97: 48898370030000 mov qword ptr [rbx + 0x370], rax
02993B9E: 488db550fbffff lea rsi, [rbp - 0x4b0]
02993BA5: 4889c7 mov rdi, rax
02993BA8: 488b9378030000 mov rdx, qword ptr [rbx + 0x378]
02993BAF: 4c8926 mov qword ptr [rsi], r12
02993BB2: c7460800000000 mov dword ptr [rsi + 8], 0
02993BB9: e8829f9cfe call 0x135db40
02993BBE: 80bd1cfaffff00 cmp byte ptr [rbp - 0x5e4], 0
02993BC5: 48898378030000 mov qword ptr [rbx + 0x378], rax
02993BCC: 0f85d2020000 jne 0x2993ea4
02993BD2: e8899030ff call 0x1c9cc60
02993BD7: c5f81005b3b44807 vmovups xmm0, xmmword ptr [rip + 0x748b4b3]
02993BDF: 488db566fbffff lea rsi, [rbp - 0x49a]
02993BE6: 48b97274828441894615 movabs rcx, 0x1546894184827472
02993BF0: 31d2 xor edx, edx
02993BF2: c5f81146ea vmovups xmmword ptr [rsi - 0x16], xmm0
02993BF7: 48894ef7 mov qword ptr [rsi - 9], rcx
02993BFB: b1ff mov cl, 0xff
02993BFD: c646ff01 mov byte ptr [rsi - 1], 1
02993C01: 408abc1550fbffff mov dil, byte ptr [rbp + rdx - 0x4b0]
02993C09: 4000cf add dil, cl
02993C0C: fec9 dec cl
02993C0E: 4088bc1566fbffff mov byte ptr [rbp + rdx - 0x49a], dil
02993C16: 48ffc2 inc rdx
02993C19: 4883fa15 cmp rdx, 0x15
02993C1D: 75e2 jne 0x2993c01
02993C1F: 4889c7 mov rdi, rax
02993C22: e8895b08ff call 0x1a197b0
02993C27: b816000000 mov eax, 0x16
02993C2C: c6840550fbffff00 mov byte ptr [rbp + rax - 0x4b0], 0
02993C34: 48ffc0 inc rax
02993C37: 4883f82b cmp rax, 0x2b
02993C3B: 75ef jne 0x2993c2c
02993C3D: 488d3de1fe2b07 lea rdi, [rip + 0x72bfee1]
02993C44: 31f6 xor esi, esi
02993C46: e87553fb00 call 0x3948fc0
02993C4B: 48898390000000 mov qword ptr [rbx + 0x90], rax
02993C52: e8099030ff call 0x1c9cc60
02993C57: ff88000c0000 dec dword ptr [rax + 0xc00]
02993C5D: b0ff mov al, 0xff
02993C5F: 488b9390000000 mov rdx, qword ptr [rbx + 0x90]
02993C66: 0fb78af80c0000 movzx ecx, word ptr [rdx + 0xcf8]
02993C6D: 4885c9 test rcx, rcx
02993C70: 741e je 0x2993c90
02993C72: 488bb2800c0000 mov rsi, qword ptr [rdx + 0xc80]
02993C79: 31d2 xor edx, edx
02993C7B: 813c96aa8415b7 cmp dword ptr [rsi + rdx*4], 0xb71584aa
02993C82: 740a je 0x2993c8e
02993C84: 48ffc2 inc rdx
02993C87: 4839d1 cmp rcx, rdx
02993C8A: 75ef jne 0x2993c7b
02993C8C: eb02 jmp 0x2993c90
02993C8E: 89d0 mov eax, edx
02993C90: bf089f1639 mov edi, 0x39169f08
02993C95: be03000000 mov esi, 3
02993C9A: 888398000000 mov byte ptr [rbx + 0x98], al
02993CA0: e83b710000 call 0x299ade0
02993CA5: bf7bcbd640 mov edi, 0x40d6cb7b
02993CAA: 31f6 xor esi, esi
02993CAC: 668903 mov word ptr [rbx], ax
02993CAF: e82c710000 call 0x299ade0
02993CB4: bf62798437 mov edi, 0x37847962
02993CB9: 31f6 xor esi, esi
02993CBB: 668983a4000000 mov word ptr [rbx + 0xa4], ax
02993CC2: e819710000 call 0x299ade0
02993CC7: bf24ead78c mov edi, 0x8cd7ea24
02993CCC: 31f6 xor esi, esi
02993CCE: 668983a6000000 mov word ptr [rbx + 0xa6], ax
02993CD5: e806710000 call 0x299ade0
02993CDA: bf09d71513 mov edi, 0x1315d709
02993CDF: 31f6 xor esi, esi
02993CE1: 6689839c000000 mov word ptr [rbx + 0x9c], ax
02993CE8: e8f3700000 call 0x299ade0
02993CED: bf7aed87f0 mov edi, 0xf087ed7a
02993CF2: 31f6 xor esi, esi
02993CF4: 6689839e000000 mov word ptr [rbx + 0x9e], ax
02993CFB: e8e0700000 call 0x299ade0
02993D00: bf5e11f11f mov edi, 0x1ff1115e
02993D05: 31f6 xor esi, esi
02993D07: 668983a0000000 mov word ptr [rbx + 0xa0], ax
02993D0E: e8cd700000 call 0x299ade0
02993D13: bf2c7014e7 mov edi, 0xe714702c
02993D18: 31f6 xor esi, esi
02993D1A: 668983a2000000 mov word ptr [rbx + 0xa2], ax
02993D21: e8ba700000 call 0x299ade0
02993D26: bfd239cb26 mov edi, 0x26cb39d2
02993D2B: 31f6 xor esi, esi
02993D2D: 6689839a000000 mov word ptr [rbx + 0x9a], ax
02993D34: e8a7700000 call 0x299ade0
02993D39: bf043f4811 mov edi, 0x11483f04
02993D3E: 31f6 xor esi, esi
02993D40: 668983a8000000 mov word ptr [rbx + 0xa8], ax
02993D47: e894700000 call 0x299ade0
02993D4C: bfc0de9c62 mov edi, 0x629cdec0
02993D51: be01000000 mov esi, 1
02993D56: 668983ca000000 mov word ptr [rbx + 0xca], ax
02993D5D: e87e700000 call 0x299ade0
02993D62: bf96348b26 mov edi, 0x268b3496
02993D67: be01000000 mov esi, 1
02993D6C: 668983aa000000 mov word ptr [rbx + 0xaa], ax
02993D73: e868700000 call 0x299ade0
02993D78: bf315612e0 mov edi, 0xe0125631
02993D7D: be01000000 mov esi, 1
02993D82: 668983ac000000 mov word ptr [rbx + 0xac], ax
02993D89: e852700000 call 0x299ade0
02993D8E: bf566a6608 mov edi, 0x8666a56
02993D93: be01000000 mov esi, 1
02993D98: 668983ae000000 mov word ptr [rbx + 0xae], ax
02993D9F: e83c700000 call 0x299ade0
02993DA4: bfb2c65072 mov edi, 0x7250c6b2
02993DA9: be01000000 mov esi, 1
02993DAE: 668983b0000000 mov word ptr [rbx + 0xb0], ax
02993DB5: e826700000 call 0x299ade0
02993DBA: bf003dd705 mov edi, 0x5d73d00
02993DBF: be01000000 mov esi, 1
02993DC4: 668983b2000000 mov word ptr [rbx + 0xb2], ax
02993DCB: e810700000 call 0x299ade0
02993DD0: bf2f44fba5 mov edi, 0xa5fb442f
02993DD5: be01000000 mov esi, 1
02993DDA: 668983b4000000 mov word ptr [rbx + 0xb4], ax
02993DE1: e8fa6f0000 call 0x299ade0
02993DE6: bf99a7ef13 mov edi, 0x13efa799
02993DEB: 31f6 xor esi, esi
02993DED: 668983ba000000 mov word ptr [rbx + 0xba], ax
02993DF4: e8e76f0000 call 0x299ade0
02993DF9: bf8e17d78c mov edi, 0x8cd7178e
02993DFE: 31f6 xor esi, esi
02993E00: 668983c0000000 mov word ptr [rbx + 0xc0], ax
02993E07: e8d46f0000 call 0x299ade0
02993E0C: bf37f157f5 mov edi, 0xf557f137
02993E11: 31f6 xor esi, esi
02993E13: 668983c2000000 mov word ptr [rbx + 0xc2], ax
02993E1A: e8c16f0000 call 0x299ade0
02993E1F: bf2c55c3c3 mov edi, 0xc3c3552c
02993E24: 31f6 xor esi, esi
02993E26: 668983c4000000 mov word ptr [rbx + 0xc4], ax
02993E2D: e8ae6f0000 call 0x299ade0
02993E32: bf335eebe7 mov edi, 0xe7eb5e33
02993E37: 31f6 xor esi, esi
02993E39: 668983c6000000 mov word ptr [rbx + 0xc6], ax
02993E40: e89b6f0000 call 0x299ade0
02993E45: bff76a8ffd mov edi, 0xfd8f6af7
02993E4A: be01000000 mov esi, 1
02993E4F: 668983c8000000 mov word ptr [rbx + 0xc8], ax
02993E56: e8856f0000 call 0x299ade0
02993E5B: bfbd7e02e8 mov edi, 0xe8027ebd
02993E60: be01000000 mov esi, 1
02993E65: 668983b6000000 mov word ptr [rbx + 0xb6], ax
02993E6C: e86f6f0000 call 0x299ade0
02993E71: bf9ce45344 mov edi, 0x4453e49c
02993E76: be01000000 mov esi, 1
02993E7B: 668983b8000000 mov word ptr [rbx + 0xb8], ax
02993E82: e8596f0000 call 0x299ade0
02993E87: bf41233ed4 mov edi, 0xd43e2341
02993E8C: be01000000 mov esi, 1
02993E91: 668983bc000000 mov word ptr [rbx + 0xbc], ax
02993E98: e8436f0000 call 0x299ade0
02993E9D: 668983be000000 mov word ptr [rbx + 0xbe], ax
02993EA4: 488b05fd60a507 mov rax, qword ptr [rip + 0x7a560fd]
02993EAB: 488b00 mov rax, qword ptr [rax]
02993EAE: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
02993EB2: 7512 jne 0x2993ec6
02993EB4: 4881c4c8050000 add rsp, 0x5c8
02993EBB: 5b pop rbx
02993EBC: 415c pop r12
02993EBE: 415d pop r13
02993EC0: 415e pop r14
02993EC2: 415f pop r15
02993EC4: 5d pop rbp
02993EC5: c3 ret
02993EC6: e8354b5d06 call 0x8f68a00
02993ECB: 0f0b ud2
02993ECD: 488d8d52faffff lea rcx, [rbp - 0x5ae]
02993ED4: 4c8d8580fbffff lea r8, [rbp - 0x480]
02993EDB: c5f857c0 vxorps xmm0, xmm0, xmm0
02993EDF: 31ff xor edi, edi
02993EE1: 31f6 xor esi, esi
02993EE3: 4531c9 xor r9d, r9d
02993EE6: c6410729 mov byte ptr [rcx + 7], 0x29
02993EEA: 488b9350030000 mov rdx, qword ptr [rbx + 0x350]
02993EF1: c4c1781100 vmovups xmmword ptr [r8], xmm0
02993EF6: 6a00 push 0
02993EF8: 6888010000 push 0x188
02993EFD: e83e2623ff call 0x1bc6540
02993F02: 4883c410 add rsp, 0x10
02993F06: 4989c7 mov r15, rax
02993F09: 4885c0 test rax, rax
02993F0C: 7416 je 0x2993f24
02993F0E: 488bb358030000 mov rsi, qword ptr [rbx + 0x358]
02993F15: 4c89ff mov rdi, r15
02993F18: e8e35723ff call 0x1bc9700
02993F1D: 48898358030000 mov qword ptr [rbx + 0x358], rax
02993F24: 4c89bb50030000 mov qword ptr [rbx + 0x350], r15
02993F2B: e952f8ffff jmp 0x2993782
02993F30: 488b9360030000 mov rdx, qword ptr [rbx + 0x360]
02993F37: 4c8d8580fbffff lea r8, [rbp - 0x480]
02993F3E: c5f857c0 vxorps xmm0, xmm0, xmm0
02993F42: 488d8d52faffff lea rcx, [rbp - 0x5ae]
02993F49: 31ff xor edi, edi
02993F4B: 31f6 xor esi, esi
02993F4D: 4531c9 xor r9d, r9d
02993F50: c4c1781100 vmovups xmmword ptr [r8], xmm0
02993F55: 6a00 push 0
02993F57: 6888010000 push 0x188
02993F5C: e8df2523ff call 0x1bc6540
02993F61: 4883c410 add rsp, 0x10
02993F65: 4989c7 mov r15, rax
02993F68: 4885c0 test rax, rax
02993F6B: 7416 je 0x2993f83
02993F6D: 488bb368030000 mov rsi, qword ptr [rbx + 0x368]
02993F74: 4c89ff mov rdi, r15
02993F77: e8845723ff call 0x1bc9700
02993F7C: 48898368030000 mov qword ptr [rbx + 0x368], rax
02993F83: 4c89bb60030000 mov qword ptr [rbx + 0x360], r15
02993F8A: e9f7f8ffff jmp 0x2993886
