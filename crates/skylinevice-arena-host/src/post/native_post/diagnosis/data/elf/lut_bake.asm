06492830: 55 push rbp
06492831: 4889e5 mov rbp, rsp
06492834: 4157 push r15
06492836: 4156 push r14
06492838: 4155 push r13
0649283A: 4154 push r12
0649283C: 53 push rbx
0649283D: 4881ecf80a0000 sub rsp, 0xaf8
06492844: 488b055d77f503 mov rax, qword ptr [rip + 0x3f5775d]
0649284B: 4c898528f5ffff mov qword ptr [rbp - 0xad8], r8
06492852: 898d10f5ffff mov dword ptr [rbp - 0xaf0], ecx
06492858: 4989d6 mov r14, rdx
0649285B: 4989f5 mov r13, rsi
0649285E: 4989fc mov r12, rdi
06492861: 488b00 mov rax, qword ptr [rax]
06492864: 488945d0 mov qword ptr [rbp - 0x30], rax
06492868: 8a8680080000 mov al, byte ptr [rsi + 0x880]
0649286E: 88853ff5ffff mov byte ptr [rbp - 0xac1], al
06492874: 4885d2 test rdx, rdx
06492877: 0f84b3000000 je 0x6492930
0649287D: 48833d3b74f50300 cmp qword ptr [rip + 0x3f5743b], 0
06492885: 7405 je 0x649288c
06492887: e874d7b6f9 call 0
0649288C: 498b5608 mov rdx, qword ptr [r14 + 8]
06492890: 0fb74212 movzx eax, word ptr [rdx + 0x12]
06492894: ffc8 dec eax
06492896: 663b05b3933208 cmp ax, word ptr [rip + 0x83293b3]
0649289D: 7337 jae 0x64928d6
0649289F: 64488b042500000000 mov rax, qword ptr fs:[0]
064928A8: 410fb74e16 movzx ecx, word ptr [r14 + 0x16]
064928AD: be01000000 mov esi, 1
064928B2: 41b885000000 mov r8d, 0x85
064928B8: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
064928BF: 418b4612 mov eax, dword ptr [r14 + 0x12]
064928C3: 48c1e120 shl rcx, 0x20
064928C7: 4809c1 or rcx, rax
064928CA: c6872421010001 mov byte ptr [rdi + 0x12124], 1
064928D1: e8bacfdaf9 call 0x23f890
064928D6: 48833de273f50300 cmp qword ptr [rip + 0x3f573e2], 0
064928DE: 7405 je 0x64928e5
064928E0: e81bd7b6f9 call 0
064928E5: 410fb784241e990000 movzx eax, word ptr [r12 + 0x991e]
064928EE: 4885c0 test rax, rax
064928F1: 0f849b000000 je 0x6492992
064928F7: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
06492900: 89c2 mov edx, eax
06492902: c1ea02 shr edx, 2
06492905: 488b89d8ffffff mov rcx, qword ptr [rcx - 0x28]
0649290C: 4c39b4d1c0390000 cmp qword ptr [rcx + rdx*8 + 0x39c0], r14
06492914: 747c je 0x6492992
06492916: 4c89b4d1c0390000 mov qword ptr [rcx + rdx*8 + 0x39c0], r14
0649291E: 2403 and al, 3
06492920: ba10000000 mov edx, 0x10
06492925: c4e2f9f7c2 shlx rax, rdx, rax
0649292A: 48094120 or qword ptr [rcx + 0x20], rax
0649292E: eb62 jmp 0x6492992
06492930: 48833d8873f50300 cmp qword ptr [rip + 0x3f57388], 0
06492938: 7405 je 0x649293f
0649293A: e8c1d6b6f9 call 0
0649293F: 64488b042500000000 mov rax, qword ptr fs:[0]
06492948: 488d9540f5ffff lea rdx, [rbp - 0xac0]
0649294F: b901000000 mov ecx, 1
06492954: 31f6 xor esi, esi
06492956: 48c70200000000 mov qword ptr [rdx], 0
0649295D: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
06492964: 4889df mov rdi, rbx
06492967: e8d493d5fa call 0x11ebd40
0649296C: 4889df mov rdi, rbx
0649296F: ba01000000 mov edx, 1
06492974: 31f6 xor esi, esi
06492976: 31c9 xor ecx, ecx
06492978: e85390d5fa call 0x11eb9d0
0649297D: b001 mov al, 1
0649297F: 88832c220100 mov byte ptr [rbx + 0x1222c], al
06492985: 808bb223010040 or byte ptr [rbx + 0x123b2], 0x40
0649298C: 888324210100 mov byte ptr [rbx + 0x12124], al
06492992: 4181bd800000003fd9ab97 cmp dword ptr [r13 + 0x80], 0x97abd93f
0649299D: 4c89a530f5ffff mov qword ptr [rbp - 0xad0], r12
064929A4: 4c89b500f5ffff mov qword ptr [rbp - 0xb00], r14
064929AB: 751f jne 0x64929cc
064929AD: c4c17a108590000000 vmovss xmm0, dword ptr [r13 + 0x90]
064929B6: c5f057c9 vxorps xmm1, xmm1, xmm1
064929BA: c5f82ec1 vucomiss xmm0, xmm1
064929BE: 760c jbe 0x64929cc
064929C0: 498d8580000000 lea rax, [r13 + 0x80]
064929C7: e9c0020000 jmp 0x6492c8c
064929CC: 4181bd000100003fd9ab97 cmp dword ptr [r13 + 0x100], 0x97abd93f
064929D7: 751f jne 0x64929f8
064929D9: c4c17a108510010000 vmovss xmm0, dword ptr [r13 + 0x110]
064929E2: c5f057c9 vxorps xmm1, xmm1, xmm1
064929E6: c5f82ec1 vucomiss xmm0, xmm1
064929EA: 760c jbe 0x64929f8
064929EC: 498d8500010000 lea rax, [r13 + 0x100]
064929F3: e994020000 jmp 0x6492c8c
064929F8: 4181bd800100003fd9ab97 cmp dword ptr [r13 + 0x180], 0x97abd93f
06492A03: 751f jne 0x6492a24
06492A05: c4c17a108590010000 vmovss xmm0, dword ptr [r13 + 0x190]
06492A0E: c5f057c9 vxorps xmm1, xmm1, xmm1
06492A12: c5f82ec1 vucomiss xmm0, xmm1
06492A16: 760c jbe 0x6492a24
06492A18: 498d8580010000 lea rax, [r13 + 0x180]
06492A1F: e968020000 jmp 0x6492c8c
06492A24: 4181bd000200003fd9ab97 cmp dword ptr [r13 + 0x200], 0x97abd93f
06492A2F: 751f jne 0x6492a50
06492A31: c4c17a108510020000 vmovss xmm0, dword ptr [r13 + 0x210]
06492A3A: c5f057c9 vxorps xmm1, xmm1, xmm1
06492A3E: c5f82ec1 vucomiss xmm0, xmm1
06492A42: 760c jbe 0x6492a50
06492A44: 498d8500020000 lea rax, [r13 + 0x200]
06492A4B: e93c020000 jmp 0x6492c8c
06492A50: 4181bd800200003fd9ab97 cmp dword ptr [r13 + 0x280], 0x97abd93f
06492A5B: 751f jne 0x6492a7c
06492A5D: c4c17a108590020000 vmovss xmm0, dword ptr [r13 + 0x290]
06492A66: c5f057c9 vxorps xmm1, xmm1, xmm1
06492A6A: c5f82ec1 vucomiss xmm0, xmm1
06492A6E: 760c jbe 0x6492a7c
06492A70: 498d8580020000 lea rax, [r13 + 0x280]
06492A77: e910020000 jmp 0x6492c8c
06492A7C: 4181bd000300003fd9ab97 cmp dword ptr [r13 + 0x300], 0x97abd93f
06492A87: 751f jne 0x6492aa8
06492A89: c4c17a108510030000 vmovss xmm0, dword ptr [r13 + 0x310]
06492A92: c5f057c9 vxorps xmm1, xmm1, xmm1
06492A96: c5f82ec1 vucomiss xmm0, xmm1
06492A9A: 760c jbe 0x6492aa8
06492A9C: 498d8500030000 lea rax, [r13 + 0x300]
06492AA3: e9e4010000 jmp 0x6492c8c
06492AA8: 4181bd800300003fd9ab97 cmp dword ptr [r13 + 0x380], 0x97abd93f
06492AB3: 751f jne 0x6492ad4
06492AB5: c4c17a108590030000 vmovss xmm0, dword ptr [r13 + 0x390]
06492ABE: c5f057c9 vxorps xmm1, xmm1, xmm1
06492AC2: c5f82ec1 vucomiss xmm0, xmm1
06492AC6: 760c jbe 0x6492ad4
06492AC8: 498d8580030000 lea rax, [r13 + 0x380]
06492ACF: e9b8010000 jmp 0x6492c8c
06492AD4: 4181bd000400003fd9ab97 cmp dword ptr [r13 + 0x400], 0x97abd93f
06492ADF: 751f jne 0x6492b00
06492AE1: c4c17a108510040000 vmovss xmm0, dword ptr [r13 + 0x410]
06492AEA: c5f057c9 vxorps xmm1, xmm1, xmm1
06492AEE: c5f82ec1 vucomiss xmm0, xmm1
06492AF2: 760c jbe 0x6492b00
06492AF4: 498d8500040000 lea rax, [r13 + 0x400]
06492AFB: e98c010000 jmp 0x6492c8c
06492B00: 4181bd800400003fd9ab97 cmp dword ptr [r13 + 0x480], 0x97abd93f
06492B0B: 751f jne 0x6492b2c
06492B0D: c4c17a108590040000 vmovss xmm0, dword ptr [r13 + 0x490]
06492B16: c5f057c9 vxorps xmm1, xmm1, xmm1
06492B1A: c5f82ec1 vucomiss xmm0, xmm1
06492B1E: 760c jbe 0x6492b2c
06492B20: 498d8580040000 lea rax, [r13 + 0x480]
06492B27: e960010000 jmp 0x6492c8c
06492B2C: 4181bd000500003fd9ab97 cmp dword ptr [r13 + 0x500], 0x97abd93f
06492B37: 751f jne 0x6492b58
06492B39: c4c17a108510050000 vmovss xmm0, dword ptr [r13 + 0x510]
06492B42: c5f057c9 vxorps xmm1, xmm1, xmm1
06492B46: c5f82ec1 vucomiss xmm0, xmm1
06492B4A: 760c jbe 0x6492b58
06492B4C: 498d8500050000 lea rax, [r13 + 0x500]
06492B53: e934010000 jmp 0x6492c8c
06492B58: 4181bd800500003fd9ab97 cmp dword ptr [r13 + 0x580], 0x97abd93f
06492B63: 751f jne 0x6492b84
06492B65: c4c17a108590050000 vmovss xmm0, dword ptr [r13 + 0x590]
06492B6E: c5f057c9 vxorps xmm1, xmm1, xmm1
06492B72: c5f82ec1 vucomiss xmm0, xmm1
06492B76: 760c jbe 0x6492b84
06492B78: 498d8580050000 lea rax, [r13 + 0x580]
06492B7F: e908010000 jmp 0x6492c8c
06492B84: 4181bd000600003fd9ab97 cmp dword ptr [r13 + 0x600], 0x97abd93f
06492B8F: 751f jne 0x6492bb0
06492B91: c4c17a108510060000 vmovss xmm0, dword ptr [r13 + 0x610]
06492B9A: c5f057c9 vxorps xmm1, xmm1, xmm1
06492B9E: c5f82ec1 vucomiss xmm0, xmm1
06492BA2: 760c jbe 0x6492bb0
06492BA4: 498d8500060000 lea rax, [r13 + 0x600]
06492BAB: e9dc000000 jmp 0x6492c8c
06492BB0: 4181bd800600003fd9ab97 cmp dword ptr [r13 + 0x680], 0x97abd93f
06492BBB: 751f jne 0x6492bdc
06492BBD: c4c17a108590060000 vmovss xmm0, dword ptr [r13 + 0x690]
06492BC6: c5f057c9 vxorps xmm1, xmm1, xmm1
06492BCA: c5f82ec1 vucomiss xmm0, xmm1
06492BCE: 760c jbe 0x6492bdc
06492BD0: 498d8580060000 lea rax, [r13 + 0x680]
06492BD7: e9b0000000 jmp 0x6492c8c
06492BDC: 4181bd000700003fd9ab97 cmp dword ptr [r13 + 0x700], 0x97abd93f
06492BE7: 751f jne 0x6492c08
06492BE9: c4c17a108510070000 vmovss xmm0, dword ptr [r13 + 0x710]
06492BF2: c5f057c9 vxorps xmm1, xmm1, xmm1
06492BF6: c5f82ec1 vucomiss xmm0, xmm1
06492BFA: 760c jbe 0x6492c08
06492BFC: 498d8500070000 lea rax, [r13 + 0x700]
06492C03: e984000000 jmp 0x6492c8c
06492C08: 4181bd800700003fd9ab97 cmp dword ptr [r13 + 0x780], 0x97abd93f
06492C13: 7523 jne 0x6492c38
06492C15: c4c17a108590070000 vmovss xmm0, dword ptr [r13 + 0x790]
06492C1E: c5f057c9 vxorps xmm1, xmm1, xmm1
06492C22: c5f82ec1 vucomiss xmm0, xmm1
06492C26: 7610 jbe 0x6492c38
06492C28: 4c8ba530f5ffff mov r12, qword ptr [rbp - 0xad0]
06492C2F: 498d8580070000 lea rax, [r13 + 0x780]
06492C36: eb54 jmp 0x6492c8c
06492C38: 4181bd000800003fd9ab97 cmp dword ptr [r13 + 0x800], 0x97abd93f
06492C43: c78514f5ffff00000000 mov dword ptr [rbp - 0xaec], 0
06492C4D: c5f857c0 vxorps xmm0, xmm0, xmm0
06492C51: c5f82985e0f4ffff vmovaps xmmword ptr [rbp - 0xb20], xmm0
06492C59: c5f857c0 vxorps xmm0, xmm0, xmm0
06492C5D: c5f82985f0f4ffff vmovaps xmmword ptr [rbp - 0xb10], xmm0
06492C65: 0f852f0d0000 jne 0x649399a
06492C6B: c4c17a108510080000 vmovss xmm0, dword ptr [r13 + 0x810]
06492C74: 4c8ba530f5ffff mov r12, qword ptr [rbp - 0xad0]
06492C7B: c5f057c9 vxorps xmm1, xmm1, xmm1
06492C7F: c5f82ec1 vucomiss xmm0, xmm1
06492C83: 7624 jbe 0x6492ca9
06492C85: 498d8500080000 lea rax, [r13 + 0x800]
06492C8C: c5f8104820 vmovups xmm1, xmmword ptr [rax + 0x20]
06492C91: b001 mov al, 1
06492C93: c5f8298de0f4ffff vmovaps xmmword ptr [rbp - 0xb20], xmm1
06492C9B: 898514f5ffff mov dword ptr [rbp - 0xaec], eax
06492CA1: c5f82985f0f4ffff vmovaps xmmword ptr [rbp - 0xb10], xmm0
06492CA9: 498d442420 lea rax, [r12 + 0x20]
06492CAE: 4d8dbd88000000 lea r15, [r13 + 0x88]
06492CB5: 498d4c2428 lea rcx, [r12 + 0x28]
06492CBA: 4531f6 xor r14d, r14d
06492CBD: 48898518f5ffff mov qword ptr [rbp - 0xae8], rax
06492CC4: 48898d20f5ffff mov qword ptr [rbp - 0xae0], rcx
06492CCB: 498b1f mov rbx, qword ptr [r15]
06492CCE: 4885db test rbx, rbx
06492CD1: 7522 jne 0x6492cf5
06492CD3: 418b442430 mov eax, dword ptr [r12 + 0x30]
06492CD8: 488b8d20f5ffff mov rcx, qword ptr [rbp - 0xae0]
06492CDF: 83bd28f5ffff21 cmp dword ptr [rbp - 0xad8], 0x21
06492CE6: 488d04c1 lea rax, [rcx + rax*8]
06492CEA: 480f448518f5ffff cmove rax, qword ptr [rbp - 0xae8]
06492CF2: 488b18 mov rbx, qword ptr [rax]
06492CF5: 48833dc36ff50300 cmp qword ptr [rip + 0x3f56fc3], 0
06492CFD: 7405 je 0x6492d04
06492CFF: e8fcd2b6f9 call 0
06492D04: 64488b042500000000 mov rax, qword ptr fs:[0]
06492D0D: 440fb7053b8f3208 movzx r8d, word ptr [rip + 0x8328f3b]
06492D15: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
06492D1C: 488b4328 mov rax, qword ptr [rbx + 0x28]
06492D20: 488b5008 mov rdx, qword ptr [rax + 8]
06492D24: 0fb74a10 movzx ecx, word ptr [rdx + 0x10]
06492D28: 0fb77212 movzx esi, word ptr [rdx + 0x12]
06492D2C: 81e1801f0000 and ecx, 0x1f80
06492D32: ffce dec esi
06492D34: 6681f98009 cmp cx, 0x980
06492D39: 7516 jne 0x6492d51
06492D3B: 664439c6 cmp si, r8w
06492D3F: 7334 jae 0x6492d75
06492D41: 0fb74816 movzx ecx, word ptr [rax + 0x16]
06492D45: 8b7012 mov esi, dword ptr [rax + 0x12]
06492D48: 48c1e120 shl rcx, 0x20
06492D4C: 4809f1 or rcx, rsi
06492D4F: eb10 jmp 0x6492d61
06492D51: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
06492D5B: 664439c6 cmp si, r8w
06492D5F: 7314 jae 0x6492d75
06492D61: 41b883000000 mov r8d, 0x83
06492D67: 31f6 xor esi, esi
06492D69: c6872421010001 mov byte ptr [rdi + 0x12124], 1
06492D70: e81bcbdaf9 call 0x23f890
06492D75: 48833d436ff50300 cmp qword ptr [rip + 0x3f56f43], 0
06492D7D: 7405 je 0x6492d84
06492D7F: e87cd2b6f9 call 0
06492D84: 430fb78474ce980000 movzx eax, word ptr [r12 + r14*2 + 0x98ce]
06492D8D: 4885c0 test rax, rax
06492D90: 744e je 0x6492de0
06492D92: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
06492D9B: 4c8ba1d8ffffff mov r12, qword ptr [rcx - 0x28]
06492DA2: 488b4b28 mov rcx, qword ptr [rbx + 0x28]
06492DA6: 89c3 mov ebx, eax
06492DA8: c1eb02 shr ebx, 2
06492DAB: 49394cdc40 cmp qword ptr [r12 + rbx*8 + 0x40], rcx
06492DB0: 742e je 0x6492de0
06492DB2: 49894cdc40 mov qword ptr [r12 + rbx*8 + 0x40], rcx
06492DB7: 2403 and al, 3
06492DB9: b901000000 mov ecx, 1
06492DBE: 4c89e7 mov rdi, r12
06492DC1: 4889de mov rsi, rbx
06492DC4: 31d2 xor edx, edx
06492DC6: c4e2f9f7c1 shlx rax, rcx, rax
06492DCB: 4909442420 or qword ptr [r12 + 0x20], rax
06492DD0: e8fbb249fa call 0x92e0d0
06492DD5: 6641c7845c006200000000 mov word ptr [r12 + rbx*2 + 0x6200], 0
06492DE0: 4c8ba530f5ffff mov r12, qword ptr [rbp - 0xad0]
06492DE7: 49ffc6 inc r14
06492DEA: 4983ef80 sub r15, -0x80
06492DEE: 4983fe10 cmp r14, 0x10
06492DF2: 0f85d3feffff jne 0x6492ccb
06492DF8: c5fb100d481e8003 vmovsd xmm1, qword ptr [rip + 0x3801e48]
06492E00: 488b8d28f5ffff mov rcx, qword ptr [rbp - 0xad8]
06492E07: 80bd3ff5ffff00 cmp byte ptr [rbp - 0xac1], 0
06492E0E: 4c8bbd00f5ffff mov r15, qword ptr [rbp - 0xb00]
06492E15: 8d41ff lea eax, [rcx - 1]
06492E18: c5eb2ac0 vcvtsi2sd xmm0, xmm2, eax
06492E1C: c5f35ec0 vdivsd xmm0, xmm1, xmm0
06492E20: c5f157c9 vxorpd xmm1, xmm1, xmm1
06492E24: c5fd118da0fcffff vmovupd ymmword ptr [rbp - 0x360], ymm1
06492E2C: c5fd118d90fcffff vmovupd ymmword ptr [rbp - 0x370], ymm1
06492E34: c5fd118d70fcffff vmovupd ymmword ptr [rbp - 0x390], ymm1
06492E3C: c5fd118df0fcffff vmovupd ymmword ptr [rbp - 0x310], ymm1
06492E44: c5fd118dd0fcffff vmovupd ymmword ptr [rbp - 0x330], ymm1
06492E4C: c5fd118d00fdffff vmovupd ymmword ptr [rbp - 0x300], ymm1
06492E54: c5fd118d50fdffff vmovupd ymmword ptr [rbp - 0x2b0], ymm1
06492E5C: c5fd118d30fdffff vmovupd ymmword ptr [rbp - 0x2d0], ymm1
06492E64: c5fd118d60fdffff vmovupd ymmword ptr [rbp - 0x2a0], ymm1
06492E6C: c5fd118dc0fdffff vmovupd ymmword ptr [rbp - 0x240], ymm1
06492E74: c5fd118da0fdffff vmovupd ymmword ptr [rbp - 0x260], ymm1
06492E7C: c5fd118dd0fdffff vmovupd ymmword ptr [rbp - 0x230], ymm1
06492E84: c5fd118d20feffff vmovupd ymmword ptr [rbp - 0x1e0], ymm1
06492E8C: c5fd118d00feffff vmovupd ymmword ptr [rbp - 0x200], ymm1
06492E94: c5fd118d30feffff vmovupd ymmword ptr [rbp - 0x1d0], ymm1
06492E9C: c5fd118d80feffff vmovupd ymmword ptr [rbp - 0x180], ymm1
06492EA4: c5fd118d60feffff vmovupd ymmword ptr [rbp - 0x1a0], ymm1
06492EAC: c5fd118d90feffff vmovupd ymmword ptr [rbp - 0x170], ymm1
06492EB4: c5fb5ac0 vcvtsd2ss xmm0, xmm0, xmm0
06492EB8: c5fa118560fcffff vmovss dword ptr [rbp - 0x3a0], xmm0
06492EC0: 898d64fcffff mov dword ptr [rbp - 0x39c], ecx
06492EC6: 0f844a010000 je 0x6493016
06492ECC: 4d8b7508 mov r14, qword ptr [r13 + 8]
06492ED0: 4d85f6 test r14, r14
06492ED3: 7522 jne 0x6492ef7
06492ED5: 418b442430 mov eax, dword ptr [r12 + 0x30]
06492EDA: 488b8d20f5ffff mov rcx, qword ptr [rbp - 0xae0]
06492EE1: 83bd28f5ffff21 cmp dword ptr [rbp - 0xad8], 0x21
06492EE8: 488d04c1 lea rax, [rcx + rax*8]
06492EEC: 480f448518f5ffff cmove rax, qword ptr [rbp - 0xae8]
06492EF4: 4c8b30 mov r14, qword ptr [rax]
06492EF7: 48833dc16df50300 cmp qword ptr [rip + 0x3f56dc1], 0
06492EFF: 7405 je 0x6492f06
06492F01: e8fad0b6f9 call 0
06492F06: 64488b042500000000 mov rax, qword ptr fs:[0]
06492F0F: 0fb7353a8d3208 movzx esi, word ptr [rip + 0x8328d3a]
06492F16: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
06492F1D: 498b4628 mov rax, qword ptr [r14 + 0x28]
06492F21: 488b5008 mov rdx, qword ptr [rax + 8]
06492F25: 440fb74210 movzx r8d, word ptr [rdx + 0x10]
06492F2A: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
06492F2E: 4181e0801f0000 and r8d, 0x1f80
06492F35: ffc9 dec ecx
06492F37: 664181f88009 cmp r8w, 0x980
06492F3D: 7515 jne 0x6492f54
06492F3F: 6639f1 cmp cx, si
06492F42: 7333 jae 0x6492f77
06492F44: 0fb74816 movzx ecx, word ptr [rax + 0x16]
06492F48: 8b7012 mov esi, dword ptr [rax + 0x12]
06492F4B: 48c1e120 shl rcx, 0x20
06492F4F: 4809f1 or rcx, rsi
06492F52: eb0f jmp 0x6492f63
06492F54: 6639f1 cmp cx, si
06492F57: 731e jae 0x6492f77
06492F59: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
06492F63: 41b883000000 mov r8d, 0x83
06492F69: 31f6 xor esi, esi
06492F6B: c6872421010001 mov byte ptr [rdi + 0x12124], 1
06492F72: e819c9daf9 call 0x23f890
06492F77: 48833d416df50300 cmp qword ptr [rip + 0x3f56d41], 0
06492F7F: 7405 je 0x6492f86
06492F81: e87ad0b6f9 call 0
06492F86: 410fb78424ec980000 movzx eax, word ptr [r12 + 0x98ec]
06492F8F: 4885c0 test rax, rax
06492F92: 744e je 0x6492fe2
06492F94: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
06492F9D: 89c3 mov ebx, eax
06492F9F: c1eb02 shr ebx, 2
06492FA2: 4c8ba1d8ffffff mov r12, qword ptr [rcx - 0x28]
06492FA9: 498b4e28 mov rcx, qword ptr [r14 + 0x28]
06492FAD: 49394cdc40 cmp qword ptr [r12 + rbx*8 + 0x40], rcx
06492FB2: 742e je 0x6492fe2
06492FB4: 49894cdc40 mov qword ptr [r12 + rbx*8 + 0x40], rcx
06492FB9: 2403 and al, 3
06492FBB: b901000000 mov ecx, 1
06492FC0: 4c89e7 mov rdi, r12
06492FC3: 4889de mov rsi, rbx
06492FC6: 31d2 xor edx, edx
06492FC8: c4e2f9f7c1 shlx rax, rcx, rax
06492FCD: 4909442420 or qword ptr [r12 + 0x20], rax
06492FD2: e8f9b049fa call 0x92e0d0
06492FD7: 6641c7845c006200000000 mov word ptr [r12 + rbx*2 + 0x6200], 0
06492FE2: 410fb7463a movzx eax, word ptr [r14 + 0x3a]
06492FE7: 4c8ba530f5ffff mov r12, qword ptr [rbp - 0xad0]
06492FEE: c5ea2ac0 vcvtsi2ss xmm0, xmm2, eax
06492FF2: c5fa580db2807e03 vaddss xmm1, xmm0, dword ptr [rip + 0x37e80b2]
06492FFA: c4e27918c0 vbroadcastss xmm0, xmm0
06492FFF: c4e3710c0dd74162030e vblendps xmm1, xmm1, xmmword ptr [rip + 0x36241d7], 0xe
06493009: c5f05ec0 vdivps xmm0, xmm1, xmm0
0649300D: c5fa7ec0 vmovq xmm0, xmm0
06493011: c5fa7f45c0 vmovdqu xmmword ptr [rbp - 0x40], xmm0
06493016: c4c17a108588080000 vmovss xmm0, dword ptr [r13 + 0x888]
0649301F: 83bd28f5ffff21 cmp dword ptr [rbp - 0xad8], 0x21
06493026: 418b442430 mov eax, dword ptr [r12 + 0x30]
0649302B: c5e857d2 vxorps xmm2, xmm2, xmm2
0649302F: c5fa11850cf5ffff vmovss dword ptr [rbp - 0xaf4], xmm0
06493037: 488b8d20f5ffff mov rcx, qword ptr [rbp - 0xae0]
0649303E: 488d1cc1 lea rbx, [rcx + rax*8]
06493042: 480f449d18f5ffff cmove rbx, qword ptr [rbp - 0xae8]
0649304A: 4531f6 xor r14d, r14d
0649304D: 4d85ff test r15, r15
06493050: 7441 je 0x6493093
06493052: 4b8b84f588000000 mov rax, qword ptr [r13 + r14*8 + 0x88]
0649305A: 4885c0 test rax, rax
0649305D: 7503 jne 0x6493062
0649305F: 488b03 mov rax, qword ptr [rbx]
06493062: 0fb7403a movzx eax, word ptr [rax + 0x3a]
06493066: c5da2ac0 vcvtsi2ss xmm0, xmm4, eax
0649306A: c5fa580d3a807e03 vaddss xmm1, xmm0, dword ptr [rip + 0x37e803a]
06493072: c4e27918c0 vbroadcastss xmm0, xmm0
06493077: c4e3710c0d5f4162030e vblendps xmm1, xmm1, xmmword ptr [rip + 0x362415f], 0xe
06493081: c5f05ec0 vdivps xmm0, xmm1, xmm0
06493085: c5fa7ec0 vmovq xmm0, xmm0
06493089: c4a17a7f8435d0feffff vmovdqu xmmword ptr [rbp + r14 - 0x130], xmm0
06493093: c5fa10850cf5ffff vmovss xmm0, dword ptr [rbp - 0xaf4]
0649309B: c4817a5984f590000000 vmulss xmm0, xmm0, dword ptr [r13 + r14*8 + 0x90]
064930A5: c5f157c9 vxorpd xmm1, xmm1, xmm1
064930A9: c4a179118c3540f5ffff vmovupd xmmword ptr [rbp + r14 - 0xac0], xmm1
064930B3: c4a17a11843540f5ffff vmovss dword ptr [rbp + r14 - 0xac0], xmm0
064930BD: c5fa58d2 vaddss xmm2, xmm0, xmm2
064930C1: c4817b1084f5b8000000 vmovsd xmm0, qword ptr [r13 + r14*8 + 0xb8]
064930CB: c4817a108cf5b4000000 vmovss xmm1, dword ptr [r13 + r14*8 + 0xb4]
064930D5: c5fa119518f5ffff vmovss dword ptr [rbp - 0xae8], xmm2
064930DD: c5f016d0 vmovlhps xmm2, xmm1, xmm0
064930E1: c5e8c6c0d8 vshufps xmm0, xmm2, xmm0, 0xd8
064930E6: c4e37921c130 vinsertps xmm0, xmm0, xmm1, 0x30
064930EC: c4a17811843550f6ffff vmovups xmmword ptr [rbp + r14 - 0x9b0], xmm0
064930F6: c4817b1084f5c4000000 vmovsd xmm0, qword ptr [r13 + r14*8 + 0xc4]
06493100: c4817a108cf5c0000000 vmovss xmm1, dword ptr [r13 + r14*8 + 0xc0]
0649310A: c5f016d0 vmovlhps xmm2, xmm1, xmm0
0649310E: c5e8c6c0d8 vshufps xmm0, xmm2, xmm0, 0xd8
06493113: c4e37921c130 vinsertps xmm0, xmm0, xmm1, 0x30
06493119: c4a17811843550f7ffff vmovups xmmword ptr [rbp + r14 - 0x8b0], xmm0
06493123: c5fa1005b1717e03 vmovss xmm0, dword ptr [rip + 0x37e71b1]
0649312B: c4817a108cf5cc000000 vmovss xmm1, dword ptr [r13 + r14*8 + 0xcc]
06493135: c5fa5dc1 vminss xmm0, xmm0, xmm1
06493139: c5fa118d20f5ffff vmovss dword ptr [rbp - 0xae0], xmm1
06493141: c5fa58c0 vaddss xmm0, xmm0, xmm0
06493145: e84657ad02 call 0x8f68890
0649314A: c5fa108d20f5ffff vmovss xmm1, dword ptr [rbp - 0xae0]
06493152: c5f2c20d517f7e0301 vcmpltss xmm1, xmm1, dword ptr [rip + 0x37e7f51]
0649315B: c4e279181d74817e03 vbroadcastss xmm3, dword ptr [rip + 0x37e8174]
06493164: c5fa109518f5ffff vmovss xmm2, dword ptr [rbp - 0xae8]
0649316C: c4e3794ac310 vblendvps xmm0, xmm0, xmm3, xmm1
06493172: c4e27918c0 vbroadcastss xmm0, xmm0
06493177: c4a17811843550faffff vmovups xmmword ptr [rbp + r14 - 0x5b0], xmm0
06493181: c481781084f5d0000000 vmovups xmm0, xmmword ptr [r13 + r14*8 + 0xd0]
0649318B: c4a17811843550f8ffff vmovups xmmword ptr [rbp + r14 - 0x7b0], xmm0
06493195: c481781084f5e0000000 vmovups xmm0, xmmword ptr [r13 + r14*8 + 0xe0]
0649319F: c4a17811843550f9ffff vmovups xmmword ptr [rbp + r14 - 0x6b0], xmm0
064931A9: c482791884f5f0000000 vbroadcastss xmm0, dword ptr [r13 + r14*8 + 0xf0]
064931B3: c4a17811843550fbffff vmovups xmmword ptr [rbp + r14 - 0x4b0], xmm0
064931BD: 4983c610 add r14, 0x10
064931C1: 4981fe00010000 cmp r14, 0x100
064931C8: 0f857ffeffff jne 0x649304d
064931CE: c5fa100d06717e03 vmovss xmm1, dword ptr [rip + 0x37e7106]
064931D6: c4e279181dfd707e03 vbroadcastss xmm3, dword ptr [rip + 0x37e70fd]
064931DF: c5f857c0 vxorps xmm0, xmm0, xmm0
064931E3: c5f8118540f6ffff vmovups xmmword ptr [rbp - 0x9c0], xmm0
064931EB: 48833dcd6af50300 cmp qword ptr [rip + 0x3f56acd], 0
064931F3: c5f25dc2 vminss xmm0, xmm1, xmm2
064931F7: c5f25cc0 vsubss xmm0, xmm1, xmm0
064931FB: c5f057c9 vxorps xmm1, xmm1, xmm1
064931FF: c5eac2c901 vcmpltss xmm1, xmm2, xmm1
06493204: c4e3794ac310 vblendvps xmm0, xmm0, xmm3, xmm1
0649320A: c5fa118540f6ffff vmovss dword ptr [rbp - 0x9c0], xmm0
06493212: c5f82885e0f4ffff vmovaps xmm0, xmmword ptr [rbp - 0xb20]
0649321A: c4e3792185f0f4ffff30 vinsertps xmm0, xmm0, dword ptr [rbp - 0xb10], 0x30
06493224: c5f8118550fcffff vmovups xmmword ptr [rbp - 0x3b0], xmm0
0649322C: 7405 je 0x6493233
0649322E: e8cdcdb6f9 call 0
06493233: 410fb7b42422990000 movzx esi, word ptr [r12 + 0x9922]
0649323C: 4885f6 test rsi, rsi
0649323F: 744b je 0x649328c
06493241: 64488b042500000000 mov rax, qword ptr fs:[0]
0649324A: 4189f4 mov r12d, esi
0649324D: 488d9540f5ffff lea rdx, [rbp - 0xac0]
06493254: b9900a0000 mov ecx, 0xa90
06493259: 41c1ec02 shr r12d, 2
0649325D: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
06493264: 4889df mov rdi, rbx
06493267: e8b4d2bff9 call 0x90520
0649326C: 4889df mov rdi, rbx
0649326F: 4c89e6 mov rsi, r12
06493272: 4889c2 mov rdx, rax
06493275: e856d649fa call 0x9308d0
0649327A: 6642c78463807000000000 mov word ptr [rbx + r12*2 + 0x7080], 0
06493285: 4c8ba530f5ffff mov r12, qword ptr [rbp - 0xad0]
0649328C: 418b8584080000 mov eax, dword ptr [r13 + 0x884]
06493293: 85c0 test eax, eax
06493295: 0f9fc1 setg cl
06493298: 0a8d3ff5ffff or cl, byte ptr [rbp - 0xac1]
0649329E: b906000000 mov ecx, 6
064932A3: 7430 je 0x64932d5
064932A5: 80bd10f5ffff00 cmp byte ptr [rbp - 0xaf0], 0
064932AC: 7413 je 0x64932c1
064932AE: 31d2 xor edx, edx
064932B0: 83f805 cmp eax, 5
064932B3: b905000000 mov ecx, 5
064932B8: 0f9dc2 setge dl
064932BB: 4883c203 add rdx, 3
064932BF: eb0d jmp 0x64932ce
064932C1: 31d2 xor edx, edx
064932C3: 83f805 cmp eax, 5
064932C6: b902000000 mov ecx, 2
064932CB: 0f9dc2 setge dl
064932CE: 83f809 cmp eax, 9
064932D1: 480f4cca cmovl rcx, rdx
064932D5: 80bd14f5ffff00 cmp byte ptr [rbp - 0xaec], 0
064932DC: b807000000 mov eax, 7
064932E1: 480f44c1 cmove rax, rcx
064932E5: 0fb68d3ff5ffff movzx ecx, byte ptr [rbp - 0xac1]
064932EC: 4d85ff test r15, r15
064932EF: 488d5cc90a lea rbx, [rcx + rcx*8 + 0xa]
064932F4: 490f44df cmove rbx, r15
064932F8: 4801c3 add rbx, rax
064932FB: 4c89e0 mov rax, r12
064932FE: 450fb6a41cb8980000 movzx r12d, byte ptr [r12 + rbx + 0x98b8]
06493307: 4d85ff test r15, r15
0649330A: 0f84d6000000 je 0x64933e6
06493310: 48833da869f50300 cmp qword ptr [rip + 0x3f569a8], 0
06493318: 488b98b0980000 mov rbx, qword ptr [rax + 0x98b0]
0649331F: 7405 je 0x6493326
06493321: e8daccb6f9 call 0
06493326: 488b8528f5ffff mov rax, qword ptr [rbp - 0xad8]
0649332D: 488b8b680c0000 mov rcx, qword ptr [rbx + 0xc68]
06493334: be0f090000 mov esi, 0x90f
06493339: 64488b3c2500000000 mov rdi, qword ptr fs:[0]
06493342: 488b93700c0000 mov rdx, qword ptr [rbx + 0xc70]
06493349: 448d7807 lea r15d, [rax + 7]
0649334D: c4a248f704a1 bextr eax, dword ptr [rcx + r12*4], esi
06493353: 4c8bb7d8ffffff mov r14, qword ptr [rdi - 0x28]
0649335A: 488d0440 lea rax, [rax + rax*2]
0649335E: 488d04c2 lea rax, [rdx + rax*8]
06493362: 49898698210100 mov qword ptr [r14 + 0x12198], rax
06493369: 488b8b600c0000 mov rcx, qword ptr [rbx + 0xc60]
06493370: 0fb64005 movzx eax, byte ptr [rax + 5]
06493374: 488b04c1 mov rax, qword ptr [rcx + rax*8]
06493378: 498b4e10 mov rcx, qword ptr [r14 + 0x10]
0649337C: 4839c1 cmp rcx, rax
0649337F: 0f8467040000 je 0x64937ec
06493385: 48bafff0020070000000 movabs rdx, 0x700002f0ff
0649338F: 4885c0 test rax, rax
06493392: 0f844c040000 je 0x64937e4
06493398: 4885c9 test rcx, rcx
0649339B: 0f8443040000 je 0x64937e4
064933A1: 488b91d0000000 mov rdx, qword ptr [rcx + 0xd0]
064933A8: 4885d2 test rdx, rdx
064933AB: 0f8482030000 je 0x6493733
064933B1: 488bb0d0000000 mov rsi, qword ptr [rax + 0xd0]
064933B8: 4885f6 test rsi, rsi
064933BB: 0f8472030000 je 0x6493733
064933C1: 488b12 mov rdx, qword ptr [rdx]
064933C4: 483b16 cmp rdx, qword ptr [rsi]
064933C7: 0f8566030000 jne 0x6493733
064933CD: 8a90f0000000 mov dl, byte ptr [rax + 0xf0]
064933D3: 3a91f0000000 cmp dl, byte ptr [rcx + 0xf0]
064933D9: 0f8554030000 jne 0x6493733
064933DF: 31d2 xor edx, edx
064933E1: e952030000 jmp 0x6493738
064933E6: 48833dd268f50300 cmp qword ptr [rip + 0x3f568d2], 0
064933EE: 4c8bb0b0980000 mov r14, qword ptr [rax + 0x98b0]
064933F5: 7405 je 0x64933fc
064933F7: e804ccb6f9 call 0
064933FC: 644c8b3c2500000000 mov r15, qword ptr fs:[0]
06493405: 488b8530f5ffff mov rax, qword ptr [rbp - 0xad0]
0649340C: 498bbe680c0000 mov rdi, qword ptr [r14 + 0xc68]
06493413: 498bb6700c0000 mov rsi, qword ptr [r14 + 0xc70]
0649341A: 4589e0 mov r8d, r12d
0649341D: 4531c9 xor r9d, r9d
06493420: 498b97d8ffffff mov rdx, qword ptr [r15 - 0x28]
06493427: 488b8cd830990000 mov rcx, qword ptr [rax + rbx*8 + 0x9930]
0649342F: e8bc734efb call 0x197a7f0
06493434: 48833d8468f50300 cmp qword ptr [rip + 0x3f56884], 0
0649343C: 458ba7c4f5ffff mov r12d, dword ptr [r15 - 0xa3c]
06493443: 41c787c4f5ffff01000000 mov dword ptr [r15 - 0xa3c], 1
0649344E: 7405 je 0x6493455
06493450: e8abcbb6f9 call 0
06493455: 64488b042500000000 mov rax, qword ptr fs:[0]
0649345E: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
06493465: 4c8bbbd0210100 mov r15, qword ptr [rbx + 0x121d0]
0649346C: 4d85ff test r15, r15
0649346F: 7412 je 0x6493483
06493471: 48c783d021010000000000 mov qword ptr [rbx + 0x121d0], 0
0649347C: 808bb223010080 or byte ptr [rbx + 0x123b2], 0x80
06493483: 48833d3568f50300 cmp qword ptr [rip + 0x3f56835], 0
0649348B: 7431 je 0x64934be
0649348D: e86ecbb6f9 call 0
06493492: 64488b042500000000 mov rax, qword ptr fs:[0]
0649349B: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
064934A2: 4883bbd021010000 cmp qword ptr [rbx + 0x121d0], 0
064934AA: 7412 je 0x64934be
064934AC: 48c783d021010000000000 mov qword ptr [rbx + 0x121d0], 0
064934B7: 808bb223010080 or byte ptr [rbx + 0x123b2], 0x80
064934BE: 83bbc023010000 cmp dword ptr [rbx + 0x123c0], 0
064934C5: 0f848b000000 je 0x6493556
064934CB: c5f857c0 vxorps xmm0, xmm0, xmm0
064934CF: c5fc118390230100 vmovups ymmword ptr [rbx + 0x12390], ymm0
064934D7: c5fc118370230100 vmovups ymmword ptr [rbx + 0x12370], ymm0
064934DF: c5fc118350230100 vmovups ymmword ptr [rbx + 0x12350], ymm0
064934E7: c5fc118330230100 vmovups ymmword ptr [rbx + 0x12330], ymm0
064934EF: c5fc118310230100 vmovups ymmword ptr [rbx + 0x12310], ymm0
064934F7: c5fc1183f0220100 vmovups ymmword ptr [rbx + 0x122f0], ymm0
064934FF: c5fc1183d0220100 vmovups ymmword ptr [rbx + 0x122d0], ymm0
06493507: c5fc1183b0220100 vmovups ymmword ptr [rbx + 0x122b0], ymm0
0649350F: c5fc1183c8230100 vmovups ymmword ptr [rbx + 0x123c8], ymm0
06493517: c5fc1183e8230100 vmovups ymmword ptr [rbx + 0x123e8], ymm0
0649351F: c5fc118308240100 vmovups ymmword ptr [rbx + 0x12408], ymm0
06493527: c5fc118328240100 vmovups ymmword ptr [rbx + 0x12428], ymm0
0649352F: c5fc118348240100 vmovups ymmword ptr [rbx + 0x12448], ymm0
06493537: c5fc118368240100 vmovups ymmword ptr [rbx + 0x12468], ymm0
0649353F: c5fc118388240100 vmovups ymmword ptr [rbx + 0x12488], ymm0
06493547: c5fc1183a8240100 vmovups ymmword ptr [rbx + 0x124a8], ymm0
0649354F: 808bb323010020 or byte ptr [rbx + 0x123b3], 0x20
06493556: 4889df mov rdi, rbx
06493559: be03000000 mov esi, 3
0649355E: 31d2 xor edx, edx
06493560: c783c023010000000000 mov dword ptr [rbx + 0x123c0], 0
0649356A: e8c1b2bdf9 call 0x6e830
0649356F: 4c8bb318210100 mov r14, qword ptr [rbx + 0x12118]
06493576: 418b06 mov eax, dword ptr [r14]
06493579: a90000000c test eax, 0xc000000
0649357E: 7539 jne 0x64935b9
06493580: 8b05a20a7104 mov eax, dword ptr [rip + 0x4710aa2]
06493586: 418b0e mov ecx, dword ptr [r14]
06493589: 0fb6cd movzx ecx, ch
0649358C: d1e8 shr eax, 1
0649358E: 39c1 cmp ecx, eax
06493590: 0f87d5030000 ja 0x649396b
06493596: 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0649359C: 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
064935A2: 31d2 xor edx, edx
064935A4: 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
064935AA: 0f42d0 cmovb edx, eax
064935AD: d1e8 shr eax, 1
064935AF: 01d1 add ecx, edx
064935B1: 39c1 cmp ecx, eax
064935B3: 0f87b2030000 ja 0x649396b
064935B9: 48833dff66f50300 cmp qword ptr [rip + 0x3f566ff], 0
064935C1: 64488b042500000000 mov rax, qword ptr fs:[0]
064935CA: 4489a0c4f5ffff mov dword ptr [rax - 0xa3c], r12d
064935D1: 7405 je 0x64935d8
064935D3: e828cab6f9 call 0
064935D8: 64488b042500000000 mov rax, qword ptr fs:[0]
064935E1: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
064935E8: 488b88d8250100 mov rcx, qword ptr [rax + 0x125d8]
064935EF: 4885c9 test rcx, rcx
064935F2: 7478 je 0x649366c
064935F4: 0fb6490a movzx ecx, byte ptr [rcx + 0xa]
064935F8: f6c10f test cl, 0xf
064935FB: 746f je 0x649366c
064935FD: f6c101 test cl, 1
06493600: 0f85d9020000 jne 0x64938df
06493606: f6c102 test cl, 2
06493609: 0f858e020000 jne 0x649389d
0649360F: f6c108 test cl, 8
06493612: 7435 je 0x6493649
06493614: 8bb0e8250100 mov esi, dword ptr [rax + 0x125e8]
0649361A: 39b018220100 cmp dword ptr [rax + 0x12218], esi
06493620: 7427 je 0x6493649
06493622: 89b018220100 mov dword ptr [rax + 0x12218], esi
06493628: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
0649362F: 39b088220100 cmp dword ptr [rax + 0x12288], esi
06493635: 0f847e030000 je 0x64939b9
0649363B: 4881ca00000002 or rdx, 0x2000000
06493642: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
06493649: f6c104 test cl, 4
0649364C: 741e je 0x649366c
0649364E: 0fb788e4250100 movzx ecx, word ptr [rax + 0x125e4]
06493655: 66398828220100 cmp word ptr [rax + 0x12228], cx
0649365C: 740e je 0x649366c
0649365E: 66898828220100 mov word ptr [rax + 0x12228], cx
06493665: 8088b223010020 or byte ptr [rax + 0x123b2], 0x20
0649366C: 48c780d825010000000000 mov qword ptr [rax + 0x125d8], 0
06493677: 4883b8e021010000 cmp qword ptr [rax + 0x121e0], 0
0649367F: 743f je 0x64936c0
06493681: 48c780e021010000000000 mov qword ptr [rax + 0x121e0], 0
0649368C: 48baffff467ff3ffffff movabs rdx, 0xfffffff37f46ffff
06493696: 48be0000b98004000000 movabs rsi, 0x480b90000
064936A0: 488b88b0230100 mov rcx, qword ptr [rax + 0x123b0]
064936A7: 4821ca and rdx, rcx
064936AA: 4809ce or rsi, rcx
064936AD: 4883b85022010000 cmp qword ptr [rax + 0x12250], 0
064936B5: 480f44f2 cmove rsi, rdx
064936B9: 4889b0b0230100 mov qword ptr [rax + 0x123b0], rsi
064936C0: 4d85ff test r15, r15
064936C3: 7436 je 0x64936fb
064936C5: 48833df365f50300 cmp qword ptr [rip + 0x3f565f3], 0
064936CD: 7415 je 0x64936e4
064936CF: e82cc9b6f9 call 0
064936D4: 64488b042500000000 mov rax, qword ptr fs:[0]
064936DD: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
064936E4: 4c39b8d0210100 cmp qword ptr [rax + 0x121d0], r15
064936EB: 740e je 0x64936fb
064936ED: 4c89b8d0210100 mov qword ptr [rax + 0x121d0], r15
064936F4: 8088b223010080 or byte ptr [rax + 0x123b2], 0x80
064936FB: 48833dbd65f50300 cmp qword ptr [rip + 0x3f565bd], 0
06493703: 7415 je 0x649371a
06493705: e8f6c8b6f9 call 0
0649370A: 64488b042500000000 mov rax, qword ptr fs:[0]
06493713: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0649371A: 80b82c22010001 cmp byte ptr [rax + 0x1222c], 1
06493721: 0f8550010000 jne 0x6493877
06493727: c6802c22010000 mov byte ptr [rax + 0x1222c], 0
0649372E: e944010000 jmp 0x6493877
06493733: ba11100000 mov edx, 0x1011
06493738: 488bb1d8000000 mov rsi, qword ptr [rcx + 0xd8]
0649373F: 4885f6 test rsi, rsi
06493742: 7424 je 0x6493768
06493744: 488bb8d8000000 mov rdi, qword ptr [rax + 0xd8]
0649374B: 4885ff test rdi, rdi
0649374E: 7418 je 0x6493768
06493750: 488b36 mov rsi, qword ptr [rsi]
06493753: 483b37 cmp rsi, qword ptr [rdi]
06493756: 7510 jne 0x6493768
06493758: 408ab0f1000000 mov sil, byte ptr [rax + 0xf1]
0649375F: 403ab1f1000000 cmp sil, byte ptr [rcx + 0xf1]
06493766: 7407 je 0x649376f
06493768: 4881ca22200000 or rdx, 0x2022
0649376F: 488bb1e0000000 mov rsi, qword ptr [rcx + 0xe0]
06493776: 4885f6 test rsi, rsi
06493779: 7424 je 0x649379f
0649377B: 488bb8e0000000 mov rdi, qword ptr [rax + 0xe0]
06493782: 4885ff test rdi, rdi
06493785: 7418 je 0x649379f
06493787: 488b36 mov rsi, qword ptr [rsi]
0649378A: 483b37 cmp rsi, qword ptr [rdi]
0649378D: 7510 jne 0x649379f
0649378F: 408ab0f2000000 mov sil, byte ptr [rax + 0xf2]
06493796: 403ab1f2000000 cmp sil, byte ptr [rcx + 0xf2]
0649379D: 7407 je 0x64937a6
0649379F: 4881ca44400000 or rdx, 0x4044
064937A6: 488bb1e8000000 mov rsi, qword ptr [rcx + 0xe8]
064937AD: 4885f6 test rsi, rsi
064937B0: 7424 je 0x64937d6
064937B2: 488bb8e8000000 mov rdi, qword ptr [rax + 0xe8]
064937B9: 4885ff test rdi, rdi
064937BC: 7418 je 0x64937d6
064937BE: 488b36 mov rsi, qword ptr [rsi]
064937C1: 483b37 cmp rsi, qword ptr [rdi]
064937C4: 7510 jne 0x64937d6
064937C6: 408ab0f3000000 mov sil, byte ptr [rax + 0xf3]
064937CD: 403ab1f3000000 cmp sil, byte ptr [rcx + 0xf3]
064937D4: 7407 je 0x64937dd
064937D6: 4881ca88800000 or rdx, 0x8088
064937DD: 4881ca00000200 or rdx, 0x20000
064937E4: 49894610 mov qword ptr [r14 + 0x10], rax
064937E8: 49095620 or qword ptr [r14 + 0x20], rdx
064937EC: 41c1ef03 shr r15d, 3
064937F0: 48833dc864f50300 cmp qword ptr [rip + 0x3f564c8], 0
064937F8: 7415 je 0x649380f
064937FA: e801c8b6f9 call 0
064937FF: 64488b042500000000 mov rax, qword ptr fs:[0]
06493808: 4c8bb0d8ffffff mov r14, qword ptr [rax - 0x28]
0649380F: 4c89f7 mov rdi, r14
06493812: 4489fe mov esi, r15d
06493815: 4489fa mov edx, r15d
06493818: 488b8d28f5ffff mov rcx, qword ptr [rbp - 0xad8]
0649381F: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
06493827: e854d348fa call 0x920b80
0649382C: 498b9e18210100 mov rbx, qword ptr [r14 + 0x12118]
06493833: 8b03 mov eax, dword ptr [rbx]
06493835: a90000000c test eax, 0xc000000
0649383A: 753b jne 0x6493877
0649383C: 8b05e6077104 mov eax, dword ptr [rip + 0x47107e6]
06493842: 8b0b mov ecx, dword ptr [rbx]
06493844: 0fb6cd movzx ecx, ch
06493847: d1e8 shr eax, 1
06493849: 39c1 cmp ecx, eax
0649384B: 0f87d0000000 ja 0x6493921
06493851: 418b8638210100 mov eax, dword ptr [r14 + 0x12138]
06493858: 418b8e40210100 mov ecx, dword ptr [r14 + 0x12140]
0649385F: 31d2 xor edx, edx
06493861: 412b8e3c210100 sub ecx, dword ptr [r14 + 0x1213c]
06493868: 0f42d0 cmovb edx, eax
0649386B: d1e8 shr eax, 1
0649386D: 01d1 add ecx, edx
0649386F: 39c1 cmp ecx, eax
06493871: 0f87aa000000 ja 0x6493921
06493877: 488b052a67f503 mov rax, qword ptr [rip + 0x3f5672a]
0649387E: 488b00 mov rax, qword ptr [rax]
06493881: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
06493885: 0f8527010000 jne 0x64939b2
0649388B: 4881c4f80a0000 add rsp, 0xaf8
06493892: 5b pop rbx
06493893: 415c pop r12
06493895: 415d pop r13
06493897: 415e pop r14
06493899: 415f pop r15
0649389B: 5d pop rbp
0649389C: c3 ret
0649389D: 0fb7b0e2250100 movzx esi, word ptr [rax + 0x125e2]
064938A4: 6639b01e220100 cmp word ptr [rax + 0x1221e], si
064938AB: 0f845efdffff je 0x649360f
064938B1: 6689b01e220100 mov word ptr [rax + 0x1221e], si
064938B8: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
064938BF: 6639b08e220100 cmp word ptr [rax + 0x1228e], si
064938C6: 0f84da000000 je 0x64939a6
064938CC: 4881ca00001000 or rdx, 0x100000
064938D3: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
064938DA: e930fdffff jmp 0x649360f
064938DF: 408ab0e0250100 mov sil, byte ptr [rax + 0x125e0]
064938E6: 4038b01c220100 cmp byte ptr [rax + 0x1221c], sil
064938ED: 0f8413fdffff je 0x6493606
064938F3: 4088b01c220100 mov byte ptr [rax + 0x1221c], sil
064938FA: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
06493901: 4038b08c220100 cmp byte ptr [rax + 0x1228c], sil
06493908: 0f84b7000000 je 0x64939c5
0649390E: 4881ca00000800 or rdx, 0x80000
06493915: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
0649391C: e9e5fcffff jmp 0x6493606
06493921: 41bf0000000e mov r15d, 0xe000000
06493927: 8b03 mov eax, dword ptr [rbx]
06493929: 4421f8 and eax, r15d
0649392C: 3d00000002 cmp eax, 0x2000000
06493931: 740a je 0x649393d
06493933: 4889df mov rdi, rbx
06493936: e8351fe8fa call 0x1315870
0649393B: ebea jmp 0x6493927
0649393D: 488b056466f503 mov rax, qword ptr [rip + 0x3f56664]
06493944: 488b00 mov rax, qword ptr [rax]
06493947: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
0649394B: 7565 jne 0x64939b2
0649394D: 4c89f7 mov rdi, r14
06493950: be01000000 mov esi, 1
06493955: 4881c4f80a0000 add rsp, 0xaf8
0649395C: 5b pop rbx
0649395D: 415c pop r12
0649395F: 415d pop r13
06493961: 415e pop r14
06493963: 415f pop r15
06493965: 5d pop rbp
06493966: e91538d6fa jmp 0x11f7180
0649396B: 41bd0000000e mov r13d, 0xe000000
06493971: 418b06 mov eax, dword ptr [r14]
06493974: 4421e8 and eax, r13d
06493977: 3d00000002 cmp eax, 0x2000000
0649397C: 740a je 0x6493988
0649397E: 4c89f7 mov rdi, r14
06493981: e8ea1ee8fa call 0x1315870
06493986: ebe9 jmp 0x6493971
06493988: 4889df mov rdi, rbx
0649398B: be01000000 mov esi, 1
06493990: e8eb37d6fa call 0x11f7180
06493995: e91ffcffff jmp 0x64935b9
0649399A: 4c8ba530f5ffff mov r12, qword ptr [rbp - 0xad0]
064939A1: e903f3ffff jmp 0x6492ca9
064939A6: 4881e2ffffefff and rdx, 0xffffffffffefffff
064939AD: e921ffffff jmp 0x64938d3
064939B2: e84950ad02 call 0x8f68a00
064939B7: 0f0b ud2
064939B9: 4881e2fffffffd and rdx, 0xfffffffffdffffff
064939C0: e97dfcffff jmp 0x6493642
064939C5: 4881e2fffff7ff and rdx, 0xfffffffffff7ffff
064939CC: e944ffffff jmp 0x6493915
