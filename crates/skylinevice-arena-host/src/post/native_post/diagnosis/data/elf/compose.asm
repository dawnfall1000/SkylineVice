02F5F0C0: 55 push rbp
02F5F0C1: 4889e5 mov rbp, rsp
02F5F0C4: 4157 push r15
02F5F0C6: 4156 push r14
02F5F0C8: 4155 push r13
02F5F0CA: 4154 push r12
02F5F0CC: 53 push rbx
02F5F0CD: 4883ec78 sub rsp, 0x78
02F5F0D1: 488b05d0ae4807 mov rax, qword ptr [rip + 0x748aed0]
02F5F0D8: 48833de0ab480700 cmp qword ptr [rip + 0x748abe0], 0
02F5F0E0: 4989f7 mov r15, rsi
02F5F0E3: 4889fb mov rbx, rdi
02F5F0E6: 488b00 mov rax, qword ptr [rax]
02F5F0E9: 488945d0 mov qword ptr [rbp - 0x30], rax
02F5F0ED: 7405 je 0x2f5f0f4
02F5F0EF: e80c0f0afd call 0
02F5F0F4: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F0FD: 8a0dc3a0800b mov cl, byte ptr [rip + 0xb80a0c3]
02F5F103: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
02F5F10A: 38881c220100 cmp byte ptr [rax + 0x1221c], cl
02F5F110: 742c je 0x2f5f13e
02F5F112: 88881c220100 mov byte ptr [rax + 0x1221c], cl
02F5F118: 31d2 xor edx, edx
02F5F11A: 38888c220100 cmp byte ptr [rax + 0x1228c], cl
02F5F120: 48c7c1fffff7ff mov rcx, 0xfffffffffff7ffff
02F5F127: 0f95c2 setne dl
02F5F12A: 482388b0230100 and rcx, qword ptr [rax + 0x123b0]
02F5F131: c1e213 shl edx, 0x13
02F5F134: 4809ca or rdx, rcx
02F5F137: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
02F5F13E: 48833d7aab480700 cmp qword ptr [rip + 0x748ab7a], 0
02F5F146: 7415 je 0x2f5f15d
02F5F148: e8b30e0afd call 0
02F5F14D: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F156: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
02F5F15D: 0fb70d5cc6850b movzx ecx, word ptr [rip + 0xb85c65c]
02F5F164: 6639881e220100 cmp word ptr [rax + 0x1221e], cx
02F5F16B: 742e je 0x2f5f19b
02F5F16D: 6689881e220100 mov word ptr [rax + 0x1221e], cx
02F5F174: 31d2 xor edx, edx
02F5F176: 6639888e220100 cmp word ptr [rax + 0x1228e], cx
02F5F17D: 48c7c1ffffefff mov rcx, 0xffffffffffefffff
02F5F184: 0f95c2 setne dl
02F5F187: 482388b0230100 and rcx, qword ptr [rax + 0x123b0]
02F5F18E: c1e214 shl edx, 0x14
02F5F191: 4809ca or rdx, rcx
02F5F194: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
02F5F19B: 48833d1dab480700 cmp qword ptr [rip + 0x748ab1d], 0
02F5F1A3: 7415 je 0x2f5f1ba
02F5F1A5: e8560e0afd call 0
02F5F1AA: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F1B3: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
02F5F1BA: 0fb70d9d38430b movzx ecx, word ptr [rip + 0xb43389d]
02F5F1C1: 66398828220100 cmp word ptr [rax + 0x12228], cx
02F5F1C8: 740e je 0x2f5f1d8
02F5F1CA: 66898828220100 mov word ptr [rax + 0x12228], cx
02F5F1D1: 8088b223010020 or byte ptr [rax + 0x123b2], 0x20
02F5F1D8: 48833de0aa480700 cmp qword ptr [rip + 0x748aae0], 0
02F5F1E0: 7405 je 0x2f5f1e7
02F5F1E2: e8190e0afd call 0
02F5F1E7: 488b5308 mov rdx, qword ptr [rbx + 8]
02F5F1EB: 4885d2 test rdx, rdx
02F5F1EE: 7440 je 0x2f5f230
02F5F1F0: 0fb74212 movzx eax, word ptr [rdx + 0x12]
02F5F1F4: ffc8 dec eax
02F5F1F6: 663b0553ca850b cmp ax, word ptr [rip + 0xb85ca53]
02F5F1FD: 7331 jae 0x2f5f230
02F5F1FF: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F208: 8b4b1c mov ecx, dword ptr [rbx + 0x1c]
02F5F20B: 41b883000000 mov r8d, 0x83
02F5F211: 31f6 xor esi, esi
02F5F213: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
02F5F21A: 8b4318 mov eax, dword ptr [rbx + 0x18]
02F5F21D: 48c1e120 shl rcx, 0x20
02F5F221: 4809c1 or rcx, rax
02F5F224: c6872421010001 mov byte ptr [rdi + 0x12124], 1
02F5F22B: e860062efd call 0x23f890
02F5F230: 48899d68ffffff mov qword ptr [rbp - 0x98], rbx
02F5F237: 4d85ff test r15, r15
02F5F23A: 752c jne 0x2f5f268
02F5F23C: 803d71c9850b01 cmp byte ptr [rip + 0xb85c971], 1
02F5F243: 0f84cf080000 je 0x2f5fb18
02F5F249: 48833d6faa480700 cmp qword ptr [rip + 0x748aa6f], 0
02F5F251: 0f8500090000 jne 0x2f5fb57
02F5F257: 8b050bc7850b mov eax, dword ptr [rip + 0xb85c70b]
02F5F25D: 488b0df4c8850b mov rcx, qword ptr [rip + 0xb85c8f4]
02F5F264: 4c8b3cc1 mov r15, qword ptr [rcx + rax*8]
02F5F268: 48833d50aa480700 cmp qword ptr [rip + 0x748aa50], 0
02F5F270: 7405 je 0x2f5f277
02F5F272: e8890d0afd call 0
02F5F277: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F280: 31f6 xor esi, esi
02F5F282: 4d85ff test r15, r15
02F5F285: 488d9570ffffff lea rdx, [rbp - 0x90]
02F5F28C: b901000000 mov ecx, 1
02F5F291: 400f95c6 setne sil
02F5F295: 4c893a mov qword ptr [rdx], r15
02F5F298: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
02F5F29F: 4889df mov rdi, rbx
02F5F2A2: e899ca28fe call 0x11ebd40
02F5F2A7: 4889df mov rdi, rbx
02F5F2AA: ba01000000 mov edx, 1
02F5F2AF: 31f6 xor esi, esi
02F5F2B1: 31c9 xor ecx, ecx
02F5F2B3: e818c728fe call 0x11eb9d0
02F5F2B8: b001 mov al, 1
02F5F2BA: 88832c220100 mov byte ptr [rbx + 0x1222c], al
02F5F2C0: 808bb223010040 or byte ptr [rbx + 0x123b2], 0x40
02F5F2C7: 48833df9a9480700 cmp qword ptr [rip + 0x748a9f9], 0
02F5F2CF: 888324210100 mov byte ptr [rbx + 0x12124], al
02F5F2D5: 7425 je 0x2f5f2fc
02F5F2D7: e8240d0afd call 0
02F5F2DC: 644c8b242500000000 mov r12, qword ptr fs:[0]
02F5F2E5: 498b9c24e0ffffff mov rbx, qword ptr [r12 - 0x20]
02F5F2ED: e80e0d0afd call 0
02F5F2F2: 4d8ba424e0ffffff mov r12, qword ptr [r12 - 0x20]
02F5F2FA: eb13 jmp 0x2f5f30f
02F5F2FC: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F305: 4c8ba0e0ffffff mov r12, qword ptr [rax - 0x20]
02F5F30C: 4c89e3 mov rbx, r12
02F5F30F: 48833db9a9480700 cmp qword ptr [rip + 0x748a9b9], 0
02F5F317: 7405 je 0x2f5f31e
02F5F319: e8e20c0afd call 0
02F5F31E: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F327: 48833da9a9480700 cmp qword ptr [rip + 0x748a9a9], 0
02F5F32F: 440fb6a808fcffff movzx r13d, byte ptr [rax - 0x3f8]
02F5F337: 7405 je 0x2f5f33e
02F5F339: e8c20c0afd call 0
02F5F33E: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F347: 4983fc01 cmp r12, 1
02F5F34B: 4c8d251e10470b lea r12, [rip + 0xb47101e]
02F5F352: 4183ddff sbb r13d, -1
02F5F356: 0fb680bcfeffff movzx eax, byte ptr [rax - 0x144]
02F5F35D: 4401e8 add eax, r13d
02F5F360: c1e003 shl eax, 3
02F5F363: 4a3b1c20 cmp rbx, qword ptr [rax + r12]
02F5F367: 0f8480000000 je 0x2f5f3ed
02F5F36D: 48833d53a9480700 cmp qword ptr [rip + 0x748a953], 0
02F5F375: 4d89e6 mov r14, r12
02F5F378: 7405 je 0x2f5f37f
02F5F37A: e8810c0afd call 0
02F5F37F: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F388: 48833d40a9480700 cmp qword ptr [rip + 0x748a940], 0
02F5F390: 4c8ba0e0ffffff mov r12, qword ptr [rax - 0x20]
02F5F397: 7405 je 0x2f5f39e
02F5F399: e8620c0afd call 0
02F5F39E: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F3A7: 48833d29a9480700 cmp qword ptr [rip + 0x748a929], 0
02F5F3AF: 440fb6a808fcffff movzx r13d, byte ptr [rax - 0x3f8]
02F5F3B7: 7405 je 0x2f5f3be
02F5F3B9: e8420c0afd call 0
02F5F3BE: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F3C7: 4983fc01 cmp r12, 1
02F5F3CB: be01000000 mov esi, 1
02F5F3D0: 4d89f4 mov r12, r14
02F5F3D3: 4183ddff sbb r13d, -1
02F5F3D7: 0fb680bcfeffff movzx eax, byte ptr [rax - 0x144]
02F5F3DE: 4401e8 add eax, r13d
02F5F3E1: c1e003 shl eax, 3
02F5F3E4: 4a8b3c30 mov rdi, qword ptr [rax + r14]
02F5F3E8: e8f3761dfd call 0x136ae0
02F5F3ED: 803dc0c7850b01 cmp byte ptr [rip + 0xb85c7c0], 1
02F5F3F4: 49bd00000000ffffffff movabs r13, 0xffffffff00000000
02F5F3FE: 0f85af020000 jne 0x2f5f6b3
02F5F404: 48833db4a8480700 cmp qword ptr [rip + 0x748a8b4], 0
02F5F40C: 4c8bb568ffffff mov r14, qword ptr [rbp - 0x98]
02F5F413: 7405 je 0x2f5f41a
02F5F415: e8e60b0afd call 0
02F5F41A: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F423: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
02F5F42A: e871b4c7ff call 0x2bda8a0
02F5F42F: 486305b67b750b movsxd rax, dword ptr [rip + 0xb757bb6]
02F5F436: 488d0d8fedfa08 lea rcx, [rip + 0x8faed8f]
02F5F43D: c5f857c0 vxorps xmm0, xmm0, xmm0
02F5F441: 803c0800 cmp byte ptr [rax + rcx], 0
02F5F445: 751b jne 0x2f5f462
02F5F447: 803dc2e1fa0801 cmp byte ptr [rip + 0x8fae1c2], 1
02F5F44E: 7512 jne 0x2f5f462
02F5F450: 48833d78770d0900 cmp qword ptr [rip + 0x90d7778], 0
02F5F458: 7408 je 0x2f5f462
02F5F45A: c5fa10057aaed106 vmovss xmm0, dword ptr [rip + 0x6d1ae7a]
02F5F462: c5f22a0da2e1fa08 vcvtsi2ss xmm1, xmm1, dword ptr [rip + 0x8fae1a2]
02F5F46A: c5fa10156aaed106 vmovss xmm2, dword ptr [rip + 0x6d1ae6a]
02F5F472: 0fbe057d6cdc09 movsx eax, byte ptr [rip + 0x9dc6c7d]
02F5F479: c5d857e4 vxorps xmm4, xmm4, xmm4
02F5F47D: c5fc11a570ffffff vmovups ymmword ptr [rbp - 0x90], ymm4
02F5F485: c5d857e4 vxorps xmm4, xmm4, xmm4
02F5F489: c5f81165b0 vmovups xmmword ptr [rbp - 0x50], xmm4
02F5F48E: c4e279582545aed106 vpbroadcastd xmm4, dword ptr [rip + 0x6d1ae45]
02F5F497: 48833d21a8480700 cmp qword ptr [rip + 0x748a821], 0
02F5F49F: c5fa114590 vmovss dword ptr [rbp - 0x70], xmm0
02F5F4A4: c5e22ad8 vcvtsi2ss xmm3, xmm3, eax
02F5F4A8: 0fb70562e1fa08 movzx eax, word ptr [rip + 0x8fae162]
02F5F4AF: c5ea5ec9 vdivss xmm1, xmm2, xmm1
02F5F4B3: c5fa1015516cdc09 vmovss xmm2, dword ptr [rip + 0x9dc6c51]
02F5F4BB: c5f96ec0 vmovd xmm0, eax
02F5F4BF: c4e27931c0 vpmovzxbd xmm0, xmm0
02F5F4C4: c5f972f01f vpslld xmm0, xmm0, 0x1f
02F5F4C9: c5f972e01f vpsrad xmm0, xmm0, 0x1f
02F5F4CE: c5f9dbc4 vpand xmm0, xmm0, xmm4
02F5F4D2: c5f9d64594 vmovq qword ptr [rbp - 0x6c], xmm0
02F5F4D7: c5fa114d9c vmovss dword ptr [rbp - 0x64], xmm1
02F5F4DC: c5fa1155a0 vmovss dword ptr [rbp - 0x60], xmm2
02F5F4E1: c5fa115da4 vmovss dword ptr [rbp - 0x5c], xmm3
02F5F4E6: 48c745a800000000 mov qword ptr [rbp - 0x58], 0
02F5F4EE: 7405 je 0x2f5f4f5
02F5F4F0: e80b0b0afd call 0
02F5F4F5: 498b5608 mov rdx, qword ptr [r14 + 8]
02F5F4F9: 4885d2 test rdx, rdx
02F5F4FC: 7441 je 0x2f5f53f
02F5F4FE: 0fb74212 movzx eax, word ptr [rdx + 0x12]
02F5F502: ffc8 dec eax
02F5F504: 663b0545c7850b cmp ax, word ptr [rip + 0xb85c745]
02F5F50B: 7332 jae 0x2f5f53f
02F5F50D: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F516: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
02F5F520: 41b883000000 mov r8d, 0x83
02F5F526: 31f6 xor esi, esi
02F5F528: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
02F5F52F: c6872421010001 mov byte ptr [rdi + 0x12124], 1
02F5F536: e855032efd call 0x23f890
02F5F53B: 498b5608 mov rdx, qword ptr [r14 + 8]
02F5F53F: 488b5228 mov rdx, qword ptr [rdx + 0x28]
02F5F543: 488dbd70ffffff lea rdi, [rbp - 0x90]
02F5F54A: be05000000 mov esi, 5
02F5F54F: e81cd428fe call 0x11ec970
02F5F554: 48833d64a7480700 cmp qword ptr [rip + 0x748a764], 0
02F5F55C: 7405 je 0x2f5f563
02F5F55E: e89d0a0afd call 0
02F5F563: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F56C: 4c8bb0d8ffffff mov r14, qword ptr [rax - 0x28]
02F5F573: 488b05fec2850b mov rax, qword ptr [rip + 0xb85c2fe]
02F5F57A: 493986d0210100 cmp qword ptr [r14 + 0x121d0], rax
02F5F581: 740f je 0x2f5f592
02F5F583: 498986d0210100 mov qword ptr [r14 + 0x121d0], rax
02F5F58A: 41808eb223010080 or byte ptr [r14 + 0x123b2], 0x80
02F5F592: 4180be2d22010011 cmp byte ptr [r14 + 0x1222d], 0x11
02F5F59A: 7430 je 0x2f5f5cc
02F5F59C: 41c6862d22010011 mov byte ptr [r14 + 0x1222d], 0x11
02F5F5A4: 31c0 xor eax, eax
02F5F5A6: 48c7c1fffffbff mov rcx, 0xfffffffffffbffff
02F5F5AD: 4180be9d22010011 cmp byte ptr [r14 + 0x1229d], 0x11
02F5F5B5: 0f95c0 setne al
02F5F5B8: 49238eb0230100 and rcx, qword ptr [r14 + 0x123b0]
02F5F5BF: c1e012 shl eax, 0x12
02F5F5C2: 4809c8 or rax, rcx
02F5F5C5: 498986b0230100 mov qword ptr [r14 + 0x123b0], rax
02F5F5CC: 458bbe10210100 mov r15d, dword ptr [r14 + 0x12110]
02F5F5D3: 488d0d06c3850b lea rcx, [rip + 0xb85c306]
02F5F5DA: 488d3dcfc2850b lea rdi, [rip + 0xb85c2cf]
02F5F5E1: 488d0598c2850b lea rax, [rip + 0xb85c298]
02F5F5E8: ba01000000 mov edx, 1
02F5F5ED: be03000000 mov esi, 3
02F5F5F2: 4a8d0cb9 lea rcx, [rcx + r15*4]
02F5F5F6: 42c704bf03000000 mov dword ptr [rdi + r15*4], 3
02F5F5FE: 428914b8 mov dword ptr [rax + r15*4], edx
02F5F602: 418996c0230100 mov dword ptr [r14 + 0x123c0], edx
02F5F609: 4c89f7 mov rdi, r14
02F5F60C: ba18000000 mov edx, 0x18
02F5F611: e8facc19fd call 0xfc310
02F5F616: 488d0df3c2850b lea rcx, [rip + 0xb85c2f3]
02F5F61D: c5fb1005fbb8b406 vmovsd xmm0, qword ptr [rip + 0x6b4b8fb]
02F5F625: c5f8100d4315b606 vmovups xmm1, xmmword ptr [rip + 0x6b61543]
02F5F62D: c5f810159bc8b406 vmovups xmm2, xmmword ptr [rip + 0x6b4c89b]
02F5F635: 4c89f7 mov rdi, r14
02F5F638: 4a8904f9 mov qword ptr [rcx + r15*8], rax
02F5F63C: 418b8610210100 mov eax, dword ptr [r14 + 0x12110]
02F5F643: 488b14c1 mov rdx, qword ptr [rcx + rax*8]
02F5F647: c5fb1102 vmovsd qword ptr [rdx], xmm0
02F5F64B: 4c896a08 mov qword ptr [rdx + 8], r13
02F5F64F: c5f8114a10 vmovups xmmword ptr [rdx + 0x10], xmm1
02F5F654: c4e279180d7facd106 vbroadcastss xmm1, dword ptr [rip + 0x6d1ac7f]
02F5F65D: 488d7248 lea rsi, [rdx + 0x48]
02F5F661: 4c896a20 mov qword ptr [rdx + 0x20], r13
02F5F665: 488934c1 mov qword ptr [rcx + rax*8], rsi
02F5F669: c5f8115228 vmovups xmmword ptr [rdx + 0x28], xmm2
02F5F66E: 4c896a38 mov qword ptr [rdx + 0x38], r13
02F5F672: c5f8134a40 vmovlps qword ptr [rdx + 0x40], xmm1
02F5F677: e824dd28fe call 0x11ed3a0
02F5F67C: 488dbd70ffffff lea rdi, [rbp - 0x90]
02F5F683: e8a8de28fe call 0x11ed530
02F5F688: 48833d30a6480700 cmp qword ptr [rip + 0x748a630], 0
02F5F690: 7405 je 0x2f5f697
02F5F692: e869090afd call 0
02F5F697: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F6A0: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
02F5F6A7: c6802c22010000 mov byte ptr [rax + 0x1222c], 0
02F5F6AE: e908030000 jmp 0x2f5f9bb
02F5F6B3: 488b8568ffffff mov rax, qword ptr [rbp - 0x98]
02F5F6BA: 4c8b6808 mov r13, qword ptr [rax + 8]
02F5F6BE: 4d85ed test r13, r13
02F5F6C1: 746a je 0x2f5f72d
02F5F6C3: 48833df5a5480700 cmp qword ptr [rip + 0x748a5f5], 0
02F5F6CB: 7405 je 0x2f5f6d2
02F5F6CD: e82e090afd call 0
02F5F6D2: 0fb705b95a490b movzx eax, word ptr [rip + 0xb495ab9]
02F5F6D9: 4885c0 test rax, rax
02F5F6DC: 744f je 0x2f5f72d
02F5F6DE: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
02F5F6E7: 4189c4 mov r12d, eax
02F5F6EA: 41c1ec02 shr r12d, 2
02F5F6EE: 4c8bb1d8ffffff mov r14, qword ptr [rcx - 0x28]
02F5F6F5: 498b4d28 mov rcx, qword ptr [r13 + 0x28]
02F5F6F9: 4b394ce640 cmp qword ptr [r14 + r12*8 + 0x40], rcx
02F5F6FE: 742d je 0x2f5f72d
02F5F700: 4b894ce640 mov qword ptr [r14 + r12*8 + 0x40], rcx
02F5F705: 2403 and al, 3
02F5F707: b901000000 mov ecx, 1
02F5F70C: 4c89f7 mov rdi, r14
02F5F70F: 4c89e6 mov rsi, r12
02F5F712: 31d2 xor edx, edx
02F5F714: c4e2f9f7c1 shlx rax, rcx, rax
02F5F719: 49094620 or qword ptr [r14 + 0x20], rax
02F5F71D: e8aee99cfd call 0x92e0d0
02F5F722: 6643c78466006200000000 mov word ptr [r14 + r12*2 + 0x6200], 0
02F5F72D: 48833d8ba5480700 cmp qword ptr [rip + 0x748a58b], 0
02F5F735: 4c8b352cc1850b mov r14, qword ptr [rip + 0xb85c12c]
02F5F73C: 7405 je 0x2f5f743
02F5F73E: e8bd080afd call 0
02F5F743: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F74C: 4d85ed test r13, r13
02F5F74F: 488d3d3a5a490b lea rdi, [rip + 0xb495a3a]
02F5F756: 488d0d13c1850b lea rcx, [rip + 0xb85c113]
02F5F75D: 480f45cf cmovne rcx, rdi
02F5F761: 4c89f7 mov rdi, r14
02F5F764: 0fb611 movzx edx, byte ptr [rcx]
02F5F767: 31c9 xor ecx, ecx
02F5F769: 488bb0d8ffffff mov rsi, qword ptr [rax - 0x28]
02F5F770: e81be927fe call 0x11de090
02F5F775: 498b4708 mov rax, qword ptr [r15 + 8]
02F5F779: 418a5712 mov dl, byte ptr [r15 + 0x12]
02F5F77D: 0fb74838 movzx ecx, word ptr [rax + 0x38]
02F5F781: 0fb7403a movzx eax, word ptr [rax + 0x3a]
02F5F785: d0ea shr dl, 1
02F5F787: 80e20f and dl, 0xf
02F5F78A: c4626bf7f9 shrx r15d, ecx, edx
02F5F78F: c4626bf7e0 shrx r12d, eax, edx
02F5F794: 4183ff01 cmp r15d, 1
02F5F798: 4183d700 adc r15d, 0
02F5F79C: 4183fc01 cmp r12d, 1
02F5F7A0: 4183d400 adc r12d, 0
02F5F7A4: 48833d14a5480700 cmp qword ptr [rip + 0x748a514], 0
02F5F7AC: 7405 je 0x2f5f7b3
02F5F7AE: e84d080afd call 0
02F5F7B3: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F7BC: 49bd00000000ffffffff movabs r13, 0xffffffff00000000
02F5F7C6: 4c8bb0d8ffffff mov r14, qword ptr [rax - 0x28]
02F5F7CD: 488b05a4c0850b mov rax, qword ptr [rip + 0xb85c0a4]
02F5F7D4: 493986d0210100 cmp qword ptr [r14 + 0x121d0], rax
02F5F7DB: 740f je 0x2f5f7ec
02F5F7DD: 498986d0210100 mov qword ptr [r14 + 0x121d0], rax
02F5F7E4: 41808eb223010080 or byte ptr [r14 + 0x123b2], 0x80
02F5F7EC: 4180be2d22010011 cmp byte ptr [r14 + 0x1222d], 0x11
02F5F7F4: c4c17a2ac7 vcvtsi2ss xmm0, xmm0, r15d
02F5F7F9: c5fa118568ffffff vmovss dword ptr [rbp - 0x98], xmm0
02F5F801: c4c1722ac4 vcvtsi2ss xmm0, xmm1, r12d
02F5F806: c5fa118564ffffff vmovss dword ptr [rbp - 0x9c], xmm0
02F5F80E: 7430 je 0x2f5f840
02F5F810: 41c6862d22010011 mov byte ptr [r14 + 0x1222d], 0x11
02F5F818: 31c0 xor eax, eax
02F5F81A: 48c7c1fffffbff mov rcx, 0xfffffffffffbffff
02F5F821: 4180be9d22010011 cmp byte ptr [r14 + 0x1229d], 0x11
02F5F829: 0f95c0 setne al
02F5F82C: 49238eb0230100 and rcx, qword ptr [r14 + 0x123b0]
02F5F833: c1e012 shl eax, 0x12
02F5F836: 4809c8 or rax, rcx
02F5F839: 498986b0230100 mov qword ptr [r14 + 0x123b0], rax
02F5F840: 458bbe10210100 mov r15d, dword ptr [r14 + 0x12110]
02F5F847: 488d0d92c0850b lea rcx, [rip + 0xb85c092]
02F5F84E: 488d3d5bc0850b lea rdi, [rip + 0xb85c05b]
02F5F855: 488d0524c0850b lea rax, [rip + 0xb85c024]
02F5F85C: ba01000000 mov edx, 1
02F5F861: be03000000 mov esi, 3
02F5F866: 4a8d0cb9 lea rcx, [rcx + r15*4]
02F5F86A: 42c704bf03000000 mov dword ptr [rdi + r15*4], 3
02F5F872: 428914b8 mov dword ptr [rax + r15*4], edx
02F5F876: 418996c0230100 mov dword ptr [r14 + 0x123c0], edx
02F5F87D: 4c89f7 mov rdi, r14
02F5F880: ba18000000 mov edx, 0x18
02F5F885: e886ca19fd call 0xfc310
02F5F88A: 488d0d7fc0850b lea rcx, [rip + 0xb85c07f]
02F5F891: c5fa108d64ffffff vmovss xmm1, dword ptr [rbp - 0x9c]
02F5F899: c5fb10053ff6b506 vmovsd xmm0, qword ptr [rip + 0x6b5f63f]
02F5F8A1: c5fa109568ffffff vmovss xmm2, dword ptr [rbp - 0x98]
02F5F8A9: 4c89f7 mov rdi, r14
02F5F8AC: 4a8904f9 mov qword ptr [rcx + r15*8], rax
02F5F8B0: 4531ff xor r15d, r15d
02F5F8B3: 418b8610210100 mov eax, dword ptr [r14 + 0x12110]
02F5F8BA: 488b14c1 mov rdx, qword ptr [rcx + rax*8]
02F5F8BE: 488d7248 lea rsi, [rdx + 0x48]
02F5F8C2: 4c893a mov qword ptr [rdx], r15
02F5F8C5: 4c896a08 mov qword ptr [rdx + 8], r13
02F5F8C9: 4c897a10 mov qword ptr [rdx + 0x10], r15
02F5F8CD: c7421800000000 mov dword ptr [rdx + 0x18], 0
02F5F8D4: c5fa114a1c vmovss dword ptr [rdx + 0x1c], xmm1
02F5F8D9: 4c896a20 mov qword ptr [rdx + 0x20], r13
02F5F8DD: c5fb114228 vmovsd qword ptr [rdx + 0x28], xmm0
02F5F8E2: 488934c1 mov qword ptr [rcx + rax*8], rsi
02F5F8E6: c5fa115230 vmovss dword ptr [rdx + 0x30], xmm2
02F5F8EB: c5fa114a34 vmovss dword ptr [rdx + 0x34], xmm1
02F5F8F0: c4e279180de3a9d106 vbroadcastss xmm1, dword ptr [rip + 0x6d1a9e3]
02F5F8F9: 4c896a38 mov qword ptr [rdx + 0x38], r13
02F5F8FD: c5f8134a40 vmovlps qword ptr [rdx + 0x40], xmm1
02F5F902: e899da28fe call 0x11ed3a0
02F5F907: 4c8d25620a470b lea r12, [rip + 0xb470a62]
02F5F90E: 4c393daba34807 cmp qword ptr [rip + 0x748a3ab], r15
02F5F915: 7405 je 0x2f5f91c
02F5F917: e8e4060afd call 0
02F5F91C: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F925: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
02F5F92C: 488b88d8250100 mov rcx, qword ptr [rax + 0x125d8]
02F5F933: 4885c9 test rcx, rcx
02F5F936: 7478 je 0x2f5f9b0
02F5F938: 0fb6490a movzx ecx, byte ptr [rcx + 0xa]
02F5F93C: f6c10f test cl, 0xf
02F5F93F: 746f je 0x2f5f9b0
02F5F941: f6c101 test cl, 1
02F5F944: 0f8580010000 jne 0x2f5faca
02F5F94A: f6c102 test cl, 2
02F5F94D: 0f8539010000 jne 0x2f5fa8c
02F5F953: f6c108 test cl, 8
02F5F956: 7435 je 0x2f5f98d
02F5F958: 8bb0e8250100 mov esi, dword ptr [rax + 0x125e8]
02F5F95E: 39b018220100 cmp dword ptr [rax + 0x12218], esi
02F5F964: 7427 je 0x2f5f98d
02F5F966: 89b018220100 mov dword ptr [rax + 0x12218], esi
02F5F96C: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
02F5F973: 39b088220100 cmp dword ptr [rax + 0x12288], esi
02F5F979: 0f84e2010000 je 0x2f5fb61
02F5F97F: 4881ca00000002 or rdx, 0x2000000
02F5F986: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
02F5F98D: f6c104 test cl, 4
02F5F990: 741e je 0x2f5f9b0
02F5F992: 0fb788e4250100 movzx ecx, word ptr [rax + 0x125e4]
02F5F999: 66398828220100 cmp word ptr [rax + 0x12228], cx
02F5F9A0: 740e je 0x2f5f9b0
02F5F9A2: 66898828220100 mov word ptr [rax + 0x12228], cx
02F5F9A9: 8088b223010020 or byte ptr [rax + 0x123b2], 0x20
02F5F9B0: 48c780d825010000000000 mov qword ptr [rax + 0x125d8], 0
02F5F9BB: 48833d05a3480700 cmp qword ptr [rip + 0x748a305], 0
02F5F9C3: 7405 je 0x2f5f9ca
02F5F9C5: e836060afd call 0
02F5F9CA: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F9D3: 48833df5a2480700 cmp qword ptr [rip + 0x748a2f5], 0
02F5F9DB: 4c8bb0e0ffffff mov r14, qword ptr [rax - 0x20]
02F5F9E2: 7405 je 0x2f5f9e9
02F5F9E4: e817060afd call 0
02F5F9E9: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5F9F2: 48833ddea2480700 cmp qword ptr [rip + 0x748a2de], 0
02F5F9FA: 440fb6b808fcffff movzx r15d, byte ptr [rax - 0x3f8]
02F5FA02: 7405 je 0x2f5fa09
02F5FA04: e8f7050afd call 0
02F5FA09: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5FA12: 4983fe01 cmp r14, 1
02F5FA16: 4183dfff sbb r15d, -1
02F5FA1A: 0fb680bcfeffff movzx eax, byte ptr [rax - 0x144]
02F5FA21: 4401f8 add eax, r15d
02F5FA24: c1e003 shl eax, 3
02F5FA27: 4a3b1c20 cmp rbx, qword ptr [rax + r12]
02F5FA2B: 740d je 0x2f5fa3a
02F5FA2D: 4889df mov rdi, rbx
02F5FA30: be01000000 mov esi, 1
02F5FA35: e8a6701dfd call 0x136ae0
02F5FA3A: 48833d7ea2480700 cmp qword ptr [rip + 0x748a27e], 0
02F5FA42: 7405 je 0x2f5fa49
02F5FA44: e8b7050afd call 0
02F5FA49: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5FA52: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
02F5FA59: 80b82c22010001 cmp byte ptr [rax + 0x1222c], 1
02F5FA60: 7507 jne 0x2f5fa69
02F5FA62: c6802c22010000 mov byte ptr [rax + 0x1222c], 0
02F5FA69: 488b0538a54807 mov rax, qword ptr [rip + 0x748a538]
02F5FA70: 488b00 mov rax, qword ptr [rax]
02F5FA73: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
02F5FA77: 0f8594000000 jne 0x2f5fb11
02F5FA7D: 4883c478 add rsp, 0x78
02F5FA81: 5b pop rbx
02F5FA82: 415c pop r12
02F5FA84: 415d pop r13
02F5FA86: 415e pop r14
02F5FA88: 415f pop r15
02F5FA8A: 5d pop rbp
02F5FA8B: c3 ret
02F5FA8C: 0fb7b0e2250100 movzx esi, word ptr [rax + 0x125e2]
02F5FA93: 6639b01e220100 cmp word ptr [rax + 0x1221e], si
02F5FA9A: 0f84b3feffff je 0x2f5f953
02F5FAA0: 6689b01e220100 mov word ptr [rax + 0x1221e], si
02F5FAA7: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
02F5FAAE: 6639b08e220100 cmp word ptr [rax + 0x1228e], si
02F5FAB5: 7451 je 0x2f5fb08
02F5FAB7: 4881ca00001000 or rdx, 0x100000
02F5FABE: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
02F5FAC5: e989feffff jmp 0x2f5f953
02F5FACA: 408ab0e0250100 mov sil, byte ptr [rax + 0x125e0]
02F5FAD1: 4038b01c220100 cmp byte ptr [rax + 0x1221c], sil
02F5FAD8: 0f846cfeffff je 0x2f5f94a
02F5FADE: 4088b01c220100 mov byte ptr [rax + 0x1221c], sil
02F5FAE5: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
02F5FAEC: 4038b08c220100 cmp byte ptr [rax + 0x1228c], sil
02F5FAF3: 7478 je 0x2f5fb6d
02F5FAF5: 4881ca00000800 or rdx, 0x80000
02F5FAFC: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
02F5FB03: e942feffff jmp 0x2f5f94a
02F5FB08: 4881e2ffffefff and rdx, 0xffffffffffefffff
02F5FB0F: ebad jmp 0x2f5fabe
02F5FB11: e8ea8e0006 call 0x8f68a00
02F5FB16: 0f0b ud2
02F5FB18: 803d3946420b01 cmp byte ptr [rip + 0xb424639], 1
02F5FB1F: 0f8524f7ffff jne 0x2f5f249
02F5FB25: 48833d8ba2480700 cmp qword ptr [rip + 0x748a28b], 0
02F5FB2D: 7405 je 0x2f5fb34
02F5FB2F: e8cc040afd call 0
02F5FB34: 64488b042500000000 mov rax, qword ptr fs:[0]
02F5FB3D: 4883b8e8fbffff00 cmp qword ptr [rax - 0x418], 0
02F5FB45: 0f84fef6ffff je 0x2f5f249
02F5FB4B: 4c8b3d5eaafb08 mov r15, qword ptr [rip + 0x8fbaa5e]
02F5FB52: e911f7ffff jmp 0x2f5f268
02F5FB57: e8a4040afd call 0
02F5FB5C: e9f6f6ffff jmp 0x2f5f257
02F5FB61: 4881e2fffffffd and rdx, 0xfffffffffdffffff
02F5FB68: e919feffff jmp 0x2f5f986
02F5FB6D: 4881e2fffff7ff and rdx, 0xfffffffffff7ffff
02F5FB74: eb86 jmp 0x2f5fafc
