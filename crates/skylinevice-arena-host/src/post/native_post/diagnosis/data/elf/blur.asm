062A1300: 55 push rbp
062A1301: 4889e5 mov rbp, rsp
062A1304: 4157 push r15
062A1306: 4156 push r14
062A1308: 4155 push r13
062A130A: 4154 push r12
062A130C: 53 push rbx
062A130D: 4881ec98020000 sub rsp, 0x298
062A1314: 488b058d8c1404 mov rax, qword ptr [rip + 0x4148c8d]
062A131B: 4c8985b8feffff mov qword ptr [rbp - 0x148], r8
062A1322: 48898d98feffff mov qword ptr [rbp - 0x168], rcx
062A1329: 4889bdd0feffff mov qword ptr [rbp - 0x130], rdi
062A1330: 4989d5 mov r13, rdx
062A1333: 488b00 mov rax, qword ptr [rax]
062A1336: 488945d0 mov qword ptr [rbp - 0x30], rax
062A133A: 4c8b4230 mov r8, qword ptr [rdx + 0x30]
062A133E: 4d85c0 test r8, r8
062A1341: 7504 jne 0x62a1347
062A1343: 4d8b4500 mov r8, qword ptr [r13]
062A1347: 418b4920 mov ecx, dword ptr [r9 + 0x20]
062A134B: c4c17a104104 vmovss xmm0, dword ptr [r9 + 4]
062A1351: c4c17b104930 vmovsd xmm1, qword ptr [r9 + 0x30]
062A1357: c4c17b105950 vmovsd xmm3, qword ptr [r9 + 0x50]
062A135D: 418a01 mov al, byte ptr [r9]
062A1360: 410fb67902 movzx edi, byte ptr [r9 + 2]
062A1365: 458a5140 mov r10b, byte ptr [r9 + 0x40]
062A1369: 898d30feffff mov dword ptr [rbp - 0x1d0], ecx
062A136F: 498b4958 mov rcx, qword ptr [r9 + 0x58]
062A1373: c5fa1185a0feffff vmovss dword ptr [rbp - 0x160], xmm0
062A137B: c4c17a7e4110 vmovq xmm0, qword ptr [r9 + 0x10]
062A1381: c5f8298d40feffff vmovaps xmmword ptr [rbp - 0x1c0], xmm1
062A1389: c5f8299d00feffff vmovaps xmmword ptr [rbp - 0x200], xmm3
062A1391: 48894dc8 mov qword ptr [rbp - 0x38], rcx
062A1395: c4c17b105160 vmovsd xmm2, qword ptr [r9 + 0x60]
062A139B: 498b4968 mov rcx, qword ptr [r9 + 0x68]
062A139F: 48894dc0 mov qword ptr [rbp - 0x40], rcx
062A13A3: c5f82995f0fdffff vmovaps xmmword ptr [rbp - 0x210], xmm2
062A13AB: 85f6 test esi, esi
062A13AD: 7405 je 0x62a13b4
062A13AF: 4531db xor r11d, r11d
062A13B2: eb13 jmp 0x62a13c7
062A13B4: c5f97ec1 vmovd ecx, xmm0
062A13B8: 85c9 test ecx, ecx
062A13BA: 0f94c2 sete dl
062A13BD: 83f906 cmp ecx, 6
062A13C0: 410f94c3 sete r11b
062A13C4: 4108d3 or r11b, dl
062A13C7: 4889bd78feffff mov qword ptr [rbp - 0x188], rdi
062A13CE: c5f97f8580feffff vmovdqa xmmword ptr [rbp - 0x180], xmm0
062A13D6: a801 test al, 1
062A13D8: 7467 je 0x62a1441
062A13DA: 498b4008 mov rax, qword ptr [r8 + 8]
062A13DE: 418a4812 mov cl, byte ptr [r8 + 0x12]
062A13E2: 0fb7403a movzx eax, word ptr [rax + 0x3a]
062A13E6: d0e9 shr cl, 1
062A13E8: 80e10f and cl, 0xf
062A13EB: c4e273f7c0 shrx eax, eax, ecx
062A13F0: 83f801 cmp eax, 1
062A13F3: 83d000 adc eax, 0
062A13F6: c5da2ac0 vcvtsi2ss xmm0, xmm4, eax
062A13FA: c5fa5985a0feffff vmulss xmm0, xmm0, dword ptr [rbp - 0x160]
062A1402: c5fa590d4eca9d03 vmulss xmm1, xmm0, dword ptr [rip + 0x39dca4e]
062A140A: c5fa118da0feffff vmovss dword ptr [rbp - 0x160], xmm1
062A1412: 40f6c701 test dil, 1
062A1416: 743f je 0x62a1457
062A1418: 89f0 mov eax, esi
062A141A: 4489d9 mov ecx, r11d
062A141D: 83e006 and eax, 6
062A1420: 83f802 cmp eax, 2
062A1423: 0f95c0 setne al
062A1426: 80f101 xor cl, 1
062A1429: 84c8 test al, cl
062A142B: 7571 jne 0x62a149e
062A142D: c5fa59059bca9d03 vmulss xmm0, xmm0, dword ptr [rip + 0x39dca9b]
062A1435: b001 mov al, 1
062A1437: c5fa1185a0feffff vmovss dword ptr [rbp - 0x160], xmm0
062A143F: eb18 jmp 0x62a1459
062A1441: 85f6 test esi, esi
062A1443: 89f9 mov ecx, edi
062A1445: 0f95c0 setne al
062A1448: f6d1 not cl
062A144A: 4408d8 or al, r11b
062A144D: 08c8 or al, cl
062A144F: a801 test al, 1
062A1451: 7433 je 0x62a1486
062A1453: 89f8 mov eax, edi
062A1455: eb02 jmp 0x62a1459
062A1457: 31c0 xor eax, eax
062A1459: a801 test al, 1
062A145B: 750a jne 0x62a1467
062A145D: c5fa1085a0feffff vmovss xmm0, dword ptr [rbp - 0x160]
062A1465: eb10 jmp 0x62a1477
062A1467: c5fa1085a0feffff vmovss xmm0, dword ptr [rbp - 0x160]
062A146F: c5fa59050da39d03 vmulss xmm0, xmm0, dword ptr [rip + 0x39da30d]
062A1477: 83fe03 cmp esi, 3
062A147A: 741a je 0x62a1496
062A147C: c5fa1085a0feffff vmovss xmm0, dword ptr [rbp - 0x160]
062A1484: eb10 jmp 0x62a1496
062A1486: c5fa1085a0feffff vmovss xmm0, dword ptr [rbp - 0x160]
062A148E: c5fa5905eea29d03 vmulss xmm0, xmm0, dword ptr [rip + 0x39da2ee]
062A1496: c5fa1185a0feffff vmovss dword ptr [rbp - 0x160], xmm0
062A149E: c4c17b104974 vmovsd xmm1, qword ptr [r9 + 0x74]
062A14A4: c4c17a109184000000 vmovss xmm2, dword ptr [r9 + 0x84]
062A14AD: 418b417c mov eax, dword ptr [r9 + 0x7c]
062A14B1: c4c17a104170 vmovss xmm0, dword ptr [r9 + 0x70]
062A14B7: 48833d0188140400 cmp qword ptr [rip + 0x4148801], 0
062A14BF: 4d8bb1b0000000 mov r14, qword ptr [r9 + 0xb0]
062A14C6: 418a99e0000000 mov bl, byte ptr [r9 + 0xe0]
062A14CD: 458ab9e1000000 mov r15b, byte ptr [r9 + 0xe1]
062A14D4: 44899d34feffff mov dword ptr [rbp - 0x1cc], r11d
062A14DB: 4889b560feffff mov qword ptr [rbp - 0x1a0], rsi
062A14E2: 4c898568feffff mov qword ptr [rbp - 0x198], r8
062A14E9: 448895dffeffff mov byte ptr [rbp - 0x121], r10b
062A14F0: 898590feffff mov dword ptr [rbp - 0x170], eax
062A14F6: 418a8180000000 mov al, byte ptr [r9 + 0x80]
062A14FD: c5f8298d10feffff vmovaps xmmword ptr [rbp - 0x1f0], xmm1
062A1505: c4c17a108988000000 vmovss xmm1, dword ptr [r9 + 0x88]
062A150E: c5fa11955cfeffff vmovss dword ptr [rbp - 0x1a4], xmm2
062A1516: c4c178109190000000 vmovups xmm2, xmmword ptr [r9 + 0x90]
062A151F: c5fa118520feffff vmovss dword ptr [rbp - 0x1e0], xmm0
062A1527: 8885c7feffff mov byte ptr [rbp - 0x139], al
062A152D: 410fb681a0000000 movzx eax, byte ptr [r9 + 0xa0]
062A1535: 898524feffff mov dword ptr [rbp - 0x1dc], eax
062A153B: 418b81a4000000 mov eax, dword ptr [r9 + 0xa4]
062A1542: c5fa118d28feffff vmovss dword ptr [rbp - 0x1d8], xmm1
062A154A: c4c17a1089bc000000 vmovss xmm1, dword ptr [r9 + 0xbc]
062A1553: c5f8299550fdffff vmovaps xmmword ptr [rbp - 0x2b0], xmm2
062A155B: c4c17b1091c0000000 vmovsd xmm2, qword ptr [r9 + 0xc0]
062A1564: 898594feffff mov dword ptr [rbp - 0x16c], eax
062A156A: 498b81a8000000 mov rax, qword ptr [r9 + 0xa8]
062A1571: 48898570feffff mov qword ptr [rbp - 0x190], rax
062A1578: 410fb681b8000000 movzx eax, byte ptr [r9 + 0xb8]
062A1580: c5fa118d2cfeffff vmovss dword ptr [rbp - 0x1d4], xmm1
062A1588: c4c17b1089d0000000 vmovsd xmm1, qword ptr [r9 + 0xd0]
062A1591: c5f8299560fdffff vmovaps xmmword ptr [rbp - 0x2a0], xmm2
062A1599: c4c1781091e4000000 vmovups xmm2, xmmword ptr [r9 + 0xe4]
062A15A2: 898558feffff mov dword ptr [rbp - 0x1a8], eax
062A15A8: 418a81e2000000 mov al, byte ptr [r9 + 0xe2]
062A15AF: c5f8298d70fdffff vmovaps xmmword ptr [rbp - 0x290], xmm1
062A15B7: c4c17b1089f4000000 vmovsd xmm1, qword ptr [r9 + 0xf4]
062A15C0: c5f8299580fdffff vmovaps xmmword ptr [rbp - 0x280], xmm2
062A15C8: c4c17b1091fc000000 vmovsd xmm2, qword ptr [r9 + 0xfc]
062A15D1: 8885c6feffff mov byte ptr [rbp - 0x13a], al
062A15D7: 410fb681e3000000 movzx eax, byte ptr [r9 + 0xe3]
062A15DF: 898538feffff mov dword ptr [rbp - 0x1c8], eax
062A15E5: c5f8298d90fdffff vmovaps xmmword ptr [rbp - 0x270], xmm1
062A15ED: c4c17a108904010000 vmovss xmm1, dword ptr [r9 + 0x104]
062A15F6: c5f82995a0fdffff vmovaps xmmword ptr [rbp - 0x260], xmm2
062A15FE: c5fa118d3cfeffff vmovss dword ptr [rbp - 0x1c4], xmm1
062A1606: 7405 je 0x62a160d
062A1608: e8f3e9d5f9 call 0
062A160D: 64488b042500000000 mov rax, qword ptr fs:[0]
062A1616: 4c8ba0d8ffffff mov r12, qword ptr [rax - 0x28]
062A161D: 8a05a37b4c08 mov al, byte ptr [rip + 0x84c7ba3]
062A1623: 413884241c220100 cmp byte ptr [r12 + 0x1221c], al
062A162B: 7432 je 0x62a165f
062A162D: 418884241c220100 mov byte ptr [r12 + 0x1221c], al
062A1635: 31c9 xor ecx, ecx
062A1637: 413884248c220100 cmp byte ptr [r12 + 0x1228c], al
062A163F: 48c7c0fffff7ff mov rax, 0xfffffffffff7ffff
062A1646: 0f95c1 setne cl
062A1649: 49238424b0230100 and rax, qword ptr [r12 + 0x123b0]
062A1651: c1e113 shl ecx, 0x13
062A1654: 4809c1 or rcx, rax
062A1657: 49898c24b0230100 mov qword ptr [r12 + 0x123b0], rcx
062A165F: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A1666: 0fb74008 movzx eax, word ptr [rax + 8]
062A166A: 664139842428220100 cmp word ptr [r12 + 0x12228], ax
062A1673: 7412 je 0x62a1687
062A1675: 664189842428220100 mov word ptr [r12 + 0x12228], ax
062A167E: 41808c24b223010020 or byte ptr [r12 + 0x123b2], 0x20
062A1687: 0fb70532a15108 movzx eax, word ptr [rip + 0x851a132]
062A168E: 66413984241e220100 cmp word ptr [r12 + 0x1221e], ax
062A1697: 7434 je 0x62a16cd
062A1699: 66418984241e220100 mov word ptr [r12 + 0x1221e], ax
062A16A2: 31c9 xor ecx, ecx
062A16A4: 66413984248e220100 cmp word ptr [r12 + 0x1228e], ax
062A16AD: 48c7c0ffffefff mov rax, 0xffffffffffefffff
062A16B4: 0f95c1 setne cl
062A16B7: 49238424b0230100 and rax, qword ptr [r12 + 0x123b0]
062A16BF: c1e114 shl ecx, 0x14
062A16C2: 4809c1 or rcx, rax
062A16C5: 49898c24b0230100 mov qword ptr [r12 + 0x123b0], rcx
062A16CD: 488b8dd0feffff mov rcx, qword ptr [rbp - 0x130]
062A16D4: 4c89b5e8fdffff mov qword ptr [rbp - 0x218], r14
062A16DB: 0fb781b6010000 movzx eax, word ptr [rcx + 0x1b6]
062A16E2: 488b89c0010000 mov rcx, qword ptr [rcx + 0x1c0]
062A16E9: 4885c9 test rcx, rcx
062A16EC: 7406 je 0x62a16f4
062A16EE: 488b4928 mov rcx, qword ptr [rcx + 0x28]
062A16F2: eb02 jmp 0x62a16f6
062A16F4: 31c9 xor ecx, ecx
062A16F6: 4885c0 test rax, rax
062A16F9: 743c je 0x62a1737
062A16FB: 4189c6 mov r14d, eax
062A16FE: 41c1ee02 shr r14d, 2
062A1702: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A1707: 742e je 0x62a1737
062A1709: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A170E: 2403 and al, 3
062A1710: b901000000 mov ecx, 1
062A1715: 4c89e7 mov rdi, r12
062A1718: 4c89f6 mov rsi, r14
062A171B: 31d2 xor edx, edx
062A171D: c4e2f9f7c1 shlx rax, rcx, rax
062A1722: 4909442420 or qword ptr [r12 + 0x20], rax
062A1727: e8a4c968fa call 0x92e0d0
062A172C: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A1737: 488b8dd0feffff mov rcx, qword ptr [rbp - 0x130]
062A173E: 0fb781b8010000 movzx eax, word ptr [rcx + 0x1b8]
062A1745: 488b89c8010000 mov rcx, qword ptr [rcx + 0x1c8]
062A174C: 4885c9 test rcx, rcx
062A174F: 7406 je 0x62a1757
062A1751: 488b4928 mov rcx, qword ptr [rcx + 0x28]
062A1755: eb02 jmp 0x62a1759
062A1757: 31c9 xor ecx, ecx
062A1759: 4885c0 test rax, rax
062A175C: 743c je 0x62a179a
062A175E: 4189c6 mov r14d, eax
062A1761: 41c1ee02 shr r14d, 2
062A1765: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A176A: 742e je 0x62a179a
062A176C: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A1771: 2403 and al, 3
062A1773: b901000000 mov ecx, 1
062A1778: 4c89e7 mov rdi, r12
062A177B: 4c89f6 mov rsi, r14
062A177E: 31d2 xor edx, edx
062A1780: c4e2f9f7c1 shlx rax, rcx, rax
062A1785: 4909442420 or qword ptr [r12 + 0x20], rax
062A178A: e841c968fa call 0x92e0d0
062A178F: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A179A: 488b0d878cc705 mov rcx, qword ptr [rip + 0x5c78c87]
062A17A1: 4c89adc8feffff mov qword ptr [rbp - 0x138], r13
062A17A8: 488b5108 mov rdx, qword ptr [rcx + 8]
062A17AC: 4885d2 test rdx, rdx
062A17AF: 745c je 0x62a180d
062A17B1: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062A17B5: ffc8 dec eax
062A17B7: 663b0592a45108 cmp ax, word ptr [rip + 0x851a492]
062A17BE: 734d jae 0x62a180d
062A17C0: 8b4118 mov eax, dword ptr [rcx + 0x18]
062A17C3: 8b491c mov ecx, dword ptr [rcx + 0x1c]
062A17C6: 4c89e7 mov rdi, r12
062A17C9: 41b883000000 mov r8d, 0x83
062A17CF: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062A17D8: 4531ed xor r13d, r13d
062A17DB: 31f6 xor esi, esi
062A17DD: 48c1e120 shl rcx, 0x20
062A17E1: 4809c1 or rcx, rax
062A17E4: e8a7e0f9f9 call 0x23f890
062A17E9: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A17F0: 488b0d318cc705 mov rcx, qword ptr [rip + 0x5c78c31]
062A17F7: 0fb780b0010000 movzx eax, word ptr [rax + 0x1b0]
062A17FE: 4885c9 test rcx, rcx
062A1801: 7518 jne 0x62a181b
062A1803: c5f96f8580feffff vmovdqa xmm0, xmmword ptr [rbp - 0x180]
062A180B: eb1e jmp 0x62a182b
062A180D: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A1814: 0fb780b0010000 movzx eax, word ptr [rax + 0x1b0]
062A181B: 488b4908 mov rcx, qword ptr [rcx + 8]
062A181F: c5f96f8580feffff vmovdqa xmm0, xmmword ptr [rbp - 0x180]
062A1827: 4c8b6928 mov r13, qword ptr [rcx + 0x28]
062A182B: 6685c0 test ax, ax
062A182E: 7445 je 0x62a1875
062A1830: 440fb7f0 movzx r14d, ax
062A1834: 41c1ee02 shr r14d, 2
062A1838: 4f396cf440 cmp qword ptr [r12 + r14*8 + 0x40], r13
062A183D: 7436 je 0x62a1875
062A183F: 2403 and al, 3
062A1841: b901000000 mov ecx, 1
062A1846: 4f896cf440 mov qword ptr [r12 + r14*8 + 0x40], r13
062A184B: 4c89e7 mov rdi, r12
062A184E: 4c89f6 mov rsi, r14
062A1851: 31d2 xor edx, edx
062A1853: c4e2f9f7c1 shlx rax, rcx, rax
062A1858: 4909442420 or qword ptr [r12 + 0x20], rax
062A185D: e86ec868fa call 0x92e0d0
062A1862: c5f96f8580feffff vmovdqa xmm0, xmmword ptr [rbp - 0x180]
062A186A: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A1875: 488b8560feffff mov rax, qword ptr [rbp - 0x1a0]
062A187C: ffc8 dec eax
062A187E: 83f804 cmp eax, 4
062A1881: 730b jae 0x62a188e
062A1883: 89c0 mov eax, eax
062A1885: 488d0dfc8fb203 lea rcx, [rip + 0x3b28ffc]
062A188C: eb16 jmp 0x62a18a4
062A188E: c5f97ec1 vmovd ecx, xmm0
062A1892: 31c0 xor eax, eax
062A1894: ffc9 dec ecx
062A1896: 83f908 cmp ecx, 8
062A1899: 730c jae 0x62a18a7
062A189B: 89c8 mov eax, ecx
062A189D: 488d0dfc089f03 lea rcx, [rip + 0x39f08fc]
062A18A4: 8b0481 mov eax, dword ptr [rcx + rax*4]
062A18A7: c5fa10052d8a9d03 vmovss xmm0, dword ptr [rip + 0x39d8a2d]
062A18AF: c5fa1095a0feffff vmovss xmm2, dword ptr [rbp - 0x160]
062A18B7: c5f057c9 vxorps xmm1, xmm1, xmm1
062A18BB: 488b8d68feffff mov rcx, qword ptr [rbp - 0x198]
062A18C2: 4c8db5f8feffff lea r14, [rbp - 0x108]
062A18C9: c4e279792ddc9da703 vpbroadcastw xmm5, word ptr [rip + 0x3a79ddc]
062A18D2: ba01040000 mov edx, 0x401
062A18D7: c4e2791825fc899d03 vbroadcastss xmm4, dword ptr [rip + 0x39d89fc]
062A18E0: 4c89f6 mov rsi, r14
062A18E3: c5fa5dc2 vminss xmm0, xmm0, xmm2
062A18E7: c5eac2c901 vcmpltss xmm1, xmm2, xmm1
062A18EC: c5f97fadd0fdffff vmovdqa xmmword ptr [rbp - 0x230], xmm5
062A18F4: c5e22ad8 vcvtsi2ss xmm3, xmm3, eax
062A18F8: c5f055c0 vandnps xmm0, xmm1, xmm0
062A18FC: c5f82985c0fdffff vmovaps xmmword ptr [rbp - 0x240], xmm0
062A1904: c5fa59c3 vmulss xmm0, xmm0, xmm3
062A1908: c57a2ce8 vcvttss2si r13d, xmm0
062A190C: c5f857c0 vxorps xmm0, xmm0, xmm0
062A1910: 4183cd01 or r13d, 1
062A1914: 4139c5 cmp r13d, eax
062A1917: 440f4de8 cmovge r13d, eax
062A191B: 31c0 xor eax, eax
062A191D: 4989461c mov qword ptr [r14 + 0x1c], rax
062A1921: c4c178114628 vmovups xmmword ptr [r14 + 0x28], xmm0
062A1927: 49894638 mov qword ptr [r14 + 0x38], rax
062A192B: c4c178114648 vmovups xmmword ptr [r14 + 0x48], xmm0
062A1931: 49894658 mov qword ptr [r14 + 0x58], rax
062A1935: 80e301 and bl, 1
062A1938: 4180e701 and r15b, 1
062A193C: 488b4108 mov rax, qword ptr [rcx + 8]
062A1940: 0fb64912 movzx ecx, byte ptr [rcx + 0x12]
062A1944: c5f96e4038 vmovd xmm0, dword ptr [rax + 0x38]
062A1949: c4e268f7c9 bextr ecx, ecx, edx
062A194E: 8b8558feffff mov eax, dword ptr [rbp - 0x1a8]
062A1954: c5fa119d58feffff vmovss dword ptr [rbp - 0x1a8], xmm3
062A195C: c5f96ec9 vmovd xmm1, ecx
062A1960: c5f9d1c1 vpsrlw xmm0, xmm0, xmm1
062A1964: c4e2793ec5 vpmaxuw xmm0, xmm0, xmm5
062A1969: c4e27933c0 vpmovzxwd xmm0, xmm0
062A196E: c5f85bc0 vcvtdq2ps xmm0, xmm0
062A1972: c5d85ec0 vdivps xmm0, xmm4, xmm0
062A1976: c4c1781346e8 vmovlps qword ptr [r14 - 0x18], xmm0
062A197C: c5f82985b0fdffff vmovaps xmmword ptr [rbp - 0x250], xmm0
062A1984: c5fa10852cfeffff vmovss xmm0, dword ptr [rbp - 0x1d4]
062A198C: 45896ef0 mov dword ptr [r14 - 0x10], r13d
062A1990: c4c17a1156f8 vmovss dword ptr [r14 - 8], xmm2
062A1996: c4c17a1146fc vmovss dword ptr [r14 - 4], xmm0
062A199C: c5f8288560fdffff vmovaps xmm0, xmmword ptr [rbp - 0x2a0]
062A19A4: c5f9148570fdffff vunpcklpd xmm0, xmm0, xmmword ptr [rbp - 0x290]
062A19AC: 41894664 mov dword ptr [r14 + 0x64], eax
062A19B0: 0fb6c3 movzx eax, bl
062A19B3: c4c178114670 vmovups xmmword ptr [r14 + 0x70], xmm0
062A19B9: c5ca2ac0 vcvtsi2ss xmm0, xmm6, eax
062A19BD: 410fb6c7 movzx eax, r15b
062A19C1: 4c8dbde0fdffff lea r15, [rbp - 0x220]
062A19C8: c4c17a114668 vmovss dword ptr [r14 + 0x68], xmm0
062A19CE: c5ca2ac0 vcvtsi2ss xmm0, xmm6, eax
062A19D2: 4c89ff mov rdi, r15
062A19D5: c4c17a11466c vmovss dword ptr [r14 + 0x6c], xmm0
062A19DB: c5fa10855cfeffff vmovss xmm0, dword ptr [rbp - 0x1a4]
062A19E3: c4c17a115ef4 vmovss dword ptr [r14 - 0xc], xmm3
062A19E9: c4c17a114618 vmovss dword ptr [r14 + 0x18], xmm0
062A19EF: c5fa108528feffff vmovss xmm0, dword ptr [rbp - 0x1d8]
062A19F7: c5fa590595c89d03 vmulss xmm0, xmm0, dword ptr [rip + 0x39dc895]
062A19FF: e87c6fcc02 call 0x8f68980
062A1A04: 8b9d60feffff mov ebx, dword ptr [rbp - 0x1a0]
062A1A0A: c4e279180d0da49d03 vbroadcastss xmm1, dword ptr [rip + 0x39da40d]
062A1A13: c4c17a1007 vmovss xmm0, dword ptr [r15]
062A1A18: c5f8289550fdffff vmovaps xmm2, xmmword ptr [rbp - 0x2b0]
062A1A20: 488d1551d5a803 lea rdx, [rip + 0x3a8d551]
062A1A27: 8b8524feffff mov eax, dword ptr [rbp - 0x1dc]
062A1A2D: 48630c9a movsxd rcx, dword ptr [rdx + rbx*4]
062A1A31: c5f857c1 vxorps xmm0, xmm0, xmm1
062A1A35: 4801d1 add rcx, rdx
062A1A38: c4c17a114604 vmovss dword ptr [r14 + 4], xmm0
062A1A3E: c4c178135608 vmovlps qword ptr [r14 + 8], xmm2
062A1A44: c4c37917561002 vextractps dword ptr [r14 + 0x10], xmm2, 2
062A1A4B: 41894614 mov dword ptr [r14 + 0x14], eax
062A1A4F: ffe1 jmp rcx
062A1A51: c5f96f8580feffff vmovdqa xmm0, xmmword ptr [rbp - 0x180]
062A1A59: c5f97ec0 vmovd eax, xmm0
062A1A5D: 83f807 cmp eax, 7
062A1A60: 7720 ja 0x62a1a82
062A1A62: b99a000000 mov ecx, 0x9a
062A1A67: 0fa3c1 bt ecx, eax
062A1A6A: 7316 jae 0x62a1a82
062A1A6C: 418d4d03 lea ecx, [r13 + 3]
062A1A70: 4585ed test r13d, r13d
062A1A73: 410f49cd cmovns ecx, r13d
062A1A77: c1f902 sar ecx, 2
062A1A7A: ffc1 inc ecx
062A1A7C: 898de8feffff mov dword ptr [rbp - 0x118], ecx
062A1A82: c5f8288d40feffff vmovaps xmm1, xmmword ptr [rbp - 0x1c0]
062A1A8A: 4c8bbd78feffff mov r15, qword ptr [rbp - 0x188]
062A1A91: 41f6c701 test r15b, 1
062A1A95: 0f840a020000 je 0x62a1ca5
062A1A9B: 80bd34feffff00 cmp byte ptr [rbp - 0x1cc], 0
062A1AA2: 4c8badc8feffff mov r13, qword ptr [rbp - 0x138]
062A1AA9: 7418 je 0x62a1ac3
062A1AAB: c5fa10855cfeffff vmovss xmm0, dword ptr [rbp - 0x1a4]
062A1AB3: c5fa5905c99c9d03 vmulss xmm0, xmm0, dword ptr [rip + 0x39d9cc9]
062A1ABB: c5fa118510ffffff vmovss dword ptr [rbp - 0xf0], xmm0
062A1AC3: 8d48ff lea ecx, [rax - 1]
062A1AC6: 83f905 cmp ecx, 5
062A1AC9: 0f83df010000 jae 0x62a1cae
062A1ACF: c5fa100525c89d03 vmovss xmm0, dword ptr [rip + 0x39dc825]
062A1AD7: e9e9010000 jmp 0x62a1cc5
062A1ADC: c5fa1005f8879d03 vmovss xmm0, dword ptr [rip + 0x39d87f8]
062A1AE4: 4c8bbd78feffff mov r15, qword ptr [rbp - 0x188]
062A1AEB: 41f6c701 test r15b, 1
062A1AEF: 0f849b010000 je 0x62a1c90
062A1AF5: c5f8288d40feffff vmovaps xmm1, xmmword ptr [rbp - 0x1c0]
062A1AFD: f685dffeffff01 test byte ptr [rbp - 0x121], 1
062A1B04: 4c8badc8feffff mov r13, qword ptr [rbp - 0x138]
062A1B0B: 0f85df010000 jne 0x62a1cf0
062A1B11: 488b4518 mov rax, qword ptr [rbp + 0x18]
062A1B15: c7000000803f mov dword ptr [rax], 0x3f800000
062A1B1B: e9cc010000 jmp 0x62a1cec
062A1B20: c5f8288580feffff vmovaps xmm0, xmmword ptr [rbp - 0x180]
062A1B28: c5f8288db0fdffff vmovaps xmm1, xmmword ptr [rbp - 0x250]
062A1B30: 8b8530feffff mov eax, dword ptr [rbp - 0x1d0]
062A1B36: 4c8bbd78feffff mov r15, qword ptr [rbp - 0x188]
062A1B3D: c5f8138514ffffff vmovlps qword ptr [rbp - 0xec], xmm0
062A1B45: 89851cffffff mov dword ptr [rbp - 0xe4], eax
062A1B4B: 41f6c701 test r15b, 1
062A1B4F: 0f843b010000 je 0x62a1c90
062A1B55: c5fa16c1 vmovshdup xmm0, xmm1
062A1B59: f685dffeffff01 test byte ptr [rbp - 0x121], 1
062A1B60: 4c8badc8feffff mov r13, qword ptr [rbp - 0x138]
062A1B67: c5f25dc0 vminss xmm0, xmm1, xmm0
062A1B6B: c5fa108da0feffff vmovss xmm1, dword ptr [rbp - 0x160]
062A1B73: c5f25ec0 vdivss xmm0, xmm1, xmm0
062A1B77: c5fa108d5cfeffff vmovss xmm1, dword ptr [rbp - 0x1a4]
062A1B7F: c5f2590dfd9b9d03 vmulss xmm1, xmm1, dword ptr [rip + 0x39d9bfd]
062A1B87: c5fa5fc1 vmaxss xmm0, xmm0, xmm1
062A1B8B: 0f84f1000000 je 0x62a1c82
062A1B91: c5fa5905f3a69d03 vmulss xmm0, xmm0, dword ptr [rip + 0x39da6f3]
062A1B99: e9fd000000 jmp 0x62a1c9b
062A1B9E: c5fa108558feffff vmovss xmm0, dword ptr [rbp - 0x1a8]
062A1BA6: 4c8bbd78feffff mov r15, qword ptr [rbp - 0x188]
062A1BAD: 41f6c701 test r15b, 1
062A1BB1: 0f84d9000000 je 0x62a1c90
062A1BB7: c5fa5985a0feffff vmulss xmm0, xmm0, dword ptr [rbp - 0x160]
062A1BBF: c5f8288d40feffff vmovaps xmm1, xmmword ptr [rbp - 0x1c0]
062A1BC7: f685dffeffff01 test byte ptr [rbp - 0x121], 1
062A1BCE: 4c8badc8feffff mov r13, qword ptr [rbp - 0x138]
062A1BD5: 0f8405010000 je 0x62a1ce0
062A1BDB: e910010000 jmp 0x62a1cf0
062A1BE0: c5f8288580feffff vmovaps xmm0, xmmword ptr [rbp - 0x180]
062A1BE8: c5fa5905a4c69d03 vmulss xmm0, xmm0, dword ptr [rip + 0x39dc6a4]
062A1BF0: 4c8dbde4fdffff lea r15, [rbp - 0x21c]
062A1BF7: 4c89f6 mov rsi, r14
062A1BFA: c5f8298da0feffff vmovaps xmmword ptr [rbp - 0x160], xmm1
062A1C02: 4c89ff mov rdi, r15
062A1C05: e8766dcc02 call 0x8f68980
062A1C0A: c4c17a1007 vmovss xmm0, dword ptr [r15]
062A1C0F: c5f85785a0feffff vxorps xmm0, xmm0, xmmword ptr [rbp - 0x160]
062A1C17: 4c8bbd78feffff mov r15, qword ptr [rbp - 0x188]
062A1C1E: c4c17a114604 vmovss dword ptr [r14 + 4], xmm0
062A1C24: c4e379048580fefffff5 vpermilps xmm0, xmmword ptr [rbp - 0x180], 0xf5
062A1C2E: c4c17a1146f8 vmovss dword ptr [r14 - 8], xmm0
062A1C34: 41f6c701 test r15b, 1
062A1C38: 7456 je 0x62a1c90
062A1C3A: c5fa10955cfeffff vmovss xmm2, dword ptr [rbp - 0x1a4]
062A1C42: c5ea590d3a9b9d03 vmulss xmm1, xmm2, dword ptr [rip + 0x39d9b3a]
062A1C4A: c5f8289db0fdffff vmovaps xmm3, xmmword ptr [rbp - 0x250]
062A1C52: c5ea59157e969d03 vmulss xmm2, xmm2, dword ptr [rip + 0x39d967e]
062A1C5A: f685dffeffff01 test byte ptr [rbp - 0x121], 1
062A1C61: 4c8badc8feffff mov r13, qword ptr [rbp - 0x138]
062A1C68: c5fa118d10ffffff vmovss dword ptr [rbp - 0xf0], xmm1
062A1C70: c5fa16cb vmovshdup xmm1, xmm3
062A1C74: c5e25dc9 vminss xmm1, xmm3, xmm1
062A1C78: c5fa5ec1 vdivss xmm0, xmm0, xmm1
062A1C7C: c5fa5fc2 vmaxss xmm0, xmm0, xmm2
062A1C80: 7519 jne 0x62a1c9b
062A1C82: 488b4518 mov rax, qword ptr [rbp + 0x18]
062A1C86: c5fa5800 vaddss xmm0, xmm0, dword ptr [rax]
062A1C8A: c5fa1100 vmovss dword ptr [rax], xmm0
062A1C8E: eb07 jmp 0x62a1c97
062A1C90: 4c8badc8feffff mov r13, qword ptr [rbp - 0x138]
062A1C97: c5f857c0 vxorps xmm0, xmm0, xmm0
062A1C9B: c5f8288d40feffff vmovaps xmm1, xmmword ptr [rbp - 0x1c0]
062A1CA3: eb4b jmp 0x62a1cf0
062A1CA5: 4c8badc8feffff mov r13, qword ptr [rbp - 0x138]
062A1CAC: eb3e jmp 0x62a1cec
062A1CAE: 8d48f9 lea ecx, [rax - 7]
062A1CB1: 31d2 xor edx, edx
062A1CB3: 83f902 cmp ecx, 2
062A1CB6: 488d0ddb2b9f03 lea rcx, [rip + 0x39f2bdb]
062A1CBD: 0f92c2 setb dl
062A1CC0: c5fa100491 vmovss xmm0, dword ptr [rcx + rdx*4]
062A1CC5: c5fa5985a0feffff vmulss xmm0, xmm0, dword ptr [rbp - 0x160]
062A1CCD: f685dffeffff01 test byte ptr [rbp - 0x121], 1
062A1CD4: 740a je 0x62a1ce0
062A1CD6: 83f808 cmp eax, 8
062A1CD9: 7405 je 0x62a1ce0
062A1CDB: 83f802 cmp eax, 2
062A1CDE: 7510 jne 0x62a1cf0
062A1CE0: 488b4518 mov rax, qword ptr [rbp + 0x18]
062A1CE4: c5fa5800 vaddss xmm0, xmm0, dword ptr [rax]
062A1CE8: c5fa1100 vmovss dword ptr [rax], xmm0
062A1CEC: c5f857c0 vxorps xmm0, xmm0, xmm0
062A1CF0: 48833da07f140400 cmp qword ptr [rip + 0x4147fa0], 0
062A1CF8: c5f8138d50ffffff vmovlps qword ptr [rbp - 0xb0], xmm1
062A1D00: c5fa1185a0feffff vmovss dword ptr [rbp - 0x160], xmm0
062A1D08: 0f85e0190000 jne 0x62a36ee
062A1D0E: 64488b042500000000 mov rax, qword ptr fs:[0]
062A1D17: 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
062A1D1D: a806 test al, 6
062A1D1F: 7509 jne 0x62a1d2a
062A1D21: b958000000 mov ecx, 0x58
062A1D26: a820 test al, 0x20
062A1D28: 7405 je 0x62a1d2f
062A1D2A: b95c000000 mov ecx, 0x5c
062A1D2F: 488d055a524108 lea rax, [rip + 0x841525a]
062A1D36: 488d151366a207 lea rdx, [rip + 0x7a26613]
062A1D3D: 48630401 movsxd rax, dword ptr [rcx + rax]
062A1D41: 4869c830070000 imul rcx, rax, 0x730
062A1D48: c5fa108411d0060000 vmovss xmm0, dword ptr [rcx + rdx + 0x6d0]
062A1D51: c5fa109411d4060000 vmovss xmm2, dword ptr [rcx + rdx + 0x6d4]
062A1D5A: 80bc111407000001 cmp byte ptr [rcx + rdx + 0x714], 1
062A1D62: 488d040a lea rax, [rdx + rcx]
062A1D66: 0f852f0f0000 jne 0x62a2c9b
062A1D6C: c5ea5cd8 vsubss xmm3, xmm2, xmm0
062A1D70: c5fb1088f0060000 vmovsd xmm1, qword ptr [rax + 0x6f0]
062A1D78: c5ea5ed3 vdivss xmm2, xmm2, xmm3
062A1D7C: c4e279181d9ba09d03 vbroadcastss xmm3, dword ptr [rip + 0x39da09b]
062A1D85: c5f857c3 vxorps xmm0, xmm0, xmm3
062A1D89: c5ea59c0 vmulss xmm0, xmm2, xmm0
062A1D8D: c5e857d3 vxorps xmm2, xmm2, xmm3
062A1D91: c5fb12c0 vmovddup xmm0, xmm0
062A1D95: 8b8590feffff mov eax, dword ptr [rbp - 0x170]
062A1D9B: c4e37921c230 vinsertps xmm0, xmm0, xmm2, 0x30
062A1DA1: c4e3790cc103 vblendps xmm0, xmm0, xmm1, 3
062A1DA7: c5f8118540ffffff vmovups xmmword ptr [rbp - 0xc0], xmm0
062A1DAF: c5f8288500feffff vmovaps xmm0, xmmword ptr [rbp - 0x200]
062A1DB7: c5f8138520ffffff vmovlps qword ptr [rbp - 0xe0], xmm0
062A1DBF: c5f82885f0fdffff vmovaps xmm0, xmmword ptr [rbp - 0x210]
062A1DC7: c5f9148510feffff vunpcklpd xmm0, xmm0, xmmword ptr [rbp - 0x1f0]
062A1DCF: c5f8118528ffffff vmovups xmmword ptr [rbp - 0xd8], xmm0
062A1DD7: c5fa108520feffff vmovss xmm0, dword ptr [rbp - 0x1e0]
062A1DDF: c5fa5905adc49d03 vmulss xmm0, xmm0, dword ptr [rip + 0x39dc4ad]
062A1DE7: c5fa118538ffffff vmovss dword ptr [rbp - 0xc8], xmm0
062A1DEF: 89853cffffff mov dword ptr [rbp - 0xc4], eax
062A1DF5: c5fa118560feffff vmovss dword ptr [rbp - 0x1a0], xmm0
062A1DFD: c5f857c0 vxorps xmm0, xmm0, xmm0
062A1E01: 49837d1000 cmp qword ptr [r13 + 0x10], 0
062A1E06: 7519 jne 0x62a1e21
062A1E08: 488b8568feffff mov rax, qword ptr [rbp - 0x198]
062A1E0F: b901040000 mov ecx, 0x401
062A1E14: 0fb64012 movzx eax, byte ptr [rax + 0x12]
062A1E18: c4e270f7c0 bextr eax, eax, ecx
062A1E1D: c5d22ac0 vcvtsi2ss xmm0, xmm5, eax
062A1E21: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A1E28: c5fa118558ffffff vmovss dword ptr [rbp - 0xa8], xmm0
062A1E30: 0fb7b0b2010000 movzx esi, word ptr [rax + 0x1b2]
062A1E37: 4885f6 test rsi, rsi
062A1E3A: 7434 je 0x62a1e70
062A1E3C: 4189f6 mov r14d, esi
062A1E3F: 488d95e0feffff lea rdx, [rbp - 0x120]
062A1E46: b9a0000000 mov ecx, 0xa0
062A1E4B: 4c89e7 mov rdi, r12
062A1E4E: 41c1ee02 shr r14d, 2
062A1E52: e8c9e6def9 call 0x90520
062A1E57: 4c89e7 mov rdi, r12
062A1E5A: 4c89f6 mov rsi, r14
062A1E5D: 4889c2 mov rdx, rax
062A1E60: e86bea68fa call 0x9308d0
062A1E65: 6643c78474807000000000 mov word ptr [r12 + r14*2 + 0x7080], 0
062A1E70: 488b8d68feffff mov rcx, qword ptr [rbp - 0x198]
062A1E77: 41f6c701 test r15b, 1
062A1E7B: 7473 je 0x62a1ef0
062A1E7D: 488b5518 mov rdx, qword ptr [rbp + 0x18]
062A1E81: c5fa108da0feffff vmovss xmm1, dword ptr [rbp - 0x160]
062A1E89: c5f82e4a08 vucomiss xmm1, dword ptr [rdx + 8]
062A1E8E: 7656 jbe 0x62a1ee6
062A1E90: c5f8288500feffff vmovaps xmm0, xmmword ptr [rbp - 0x200]
062A1E98: c5f82895f0fdffff vmovaps xmm2, xmmword ptr [rbp - 0x210]
062A1EA0: c5fa114a08 vmovss dword ptr [rdx + 8], xmm1
062A1EA5: c6420c01 mov byte ptr [rdx + 0xc], 1
062A1EA9: c5f8289d10feffff vmovaps xmm3, xmmword ptr [rbp - 0x1f0]
062A1EB1: c5f8134210 vmovlps qword ptr [rdx + 0x10], xmm0
062A1EB6: 488b45c8 mov rax, qword ptr [rbp - 0x38]
062A1EBA: 48894218 mov qword ptr [rdx + 0x18], rax
062A1EBE: c5f8135220 vmovlps qword ptr [rdx + 0x20], xmm2
062A1EC3: c5fa109560feffff vmovss xmm2, dword ptr [rbp - 0x1a0]
062A1ECB: 488b45c0 mov rax, qword ptr [rbp - 0x40]
062A1ECF: 48894228 mov qword ptr [rdx + 0x28], rax
062A1ED3: 8b8590feffff mov eax, dword ptr [rbp - 0x170]
062A1ED9: c5f8135a34 vmovlps qword ptr [rdx + 0x34], xmm3
062A1EDE: c5fa115230 vmovss dword ptr [rdx + 0x30], xmm2
062A1EE3: 89423c mov dword ptr [rdx + 0x3c], eax
062A1EE6: c5f2584204 vaddss xmm0, xmm1, dword ptr [rdx + 4]
062A1EEB: c5fa114204 vmovss dword ptr [rdx + 4], xmm0
062A1EF0: 488b5108 mov rdx, qword ptr [rcx + 8]
062A1EF4: 4885d2 test rdx, rdx
062A1EF7: 7435 je 0x62a1f2e
062A1EF9: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062A1EFD: ffc8 dec eax
062A1EFF: 663b054a9d5108 cmp ax, word ptr [rip + 0x8519d4a]
062A1F06: 7326 jae 0x62a1f2e
062A1F08: 8b4118 mov eax, dword ptr [rcx + 0x18]
062A1F0B: 8b491c mov ecx, dword ptr [rcx + 0x1c]
062A1F0E: 4c89e7 mov rdi, r12
062A1F11: 41b883000000 mov r8d, 0x83
062A1F17: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062A1F20: 31f6 xor esi, esi
062A1F22: 48c1e120 shl rcx, 0x20
062A1F26: 4809c1 or rcx, rax
062A1F29: e862d9f9f9 call 0x23f890
062A1F2E: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A1F35: 498b4d30 mov rcx, qword ptr [r13 + 0x30]
062A1F39: 0fb780a6010000 movzx eax, word ptr [rax + 0x1a6]
062A1F40: 4885c9 test rcx, rcx
062A1F43: 740a je 0x62a1f4f
062A1F45: 488b4908 mov rcx, qword ptr [rcx + 8]
062A1F49: 488b4928 mov rcx, qword ptr [rcx + 0x28]
062A1F4D: eb0d jmp 0x62a1f5c
062A1F4F: 498b4d10 mov rcx, qword ptr [r13 + 0x10]
062A1F53: 4885c9 test rcx, rcx
062A1F56: 0f844a050000 je 0x62a24a6
062A1F5C: 4c63bd90feffff movsxd r15, dword ptr [rbp - 0x170]
062A1F63: 4885c0 test rax, rax
062A1F66: 743c je 0x62a1fa4
062A1F68: 4189c6 mov r14d, eax
062A1F6B: 41c1ee02 shr r14d, 2
062A1F6F: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A1F74: 742e je 0x62a1fa4
062A1F76: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A1F7B: 2403 and al, 3
062A1F7D: b901000000 mov ecx, 1
062A1F82: 4c89e7 mov rdi, r12
062A1F85: 4c89f6 mov rsi, r14
062A1F88: 31d2 xor edx, edx
062A1F8A: c4e2f9f7c1 shlx rax, rcx, rax
062A1F8F: 4909442420 or qword ptr [r12 + 0x20], rax
062A1F94: e837c168fa call 0x92e0d0
062A1F99: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A1FA4: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A1FAB: 488b0d3e515807 mov rcx, qword ptr [rip + 0x758513e]
062A1FB2: 0fb780a4010000 movzx eax, word ptr [rax + 0x1a4]
062A1FB9: 4a8b8cf908020000 mov rcx, qword ptr [rcx + r15*8 + 0x208]
062A1FC1: 4885c9 test rcx, rcx
062A1FC4: 0f8458170000 je 0x62a3722
062A1FCA: 4c8bbd70feffff mov r15, qword ptr [rbp - 0x190]
062A1FD1: 4885c0 test rax, rax
062A1FD4: 7440 je 0x62a2016
062A1FD6: 488b4928 mov rcx, qword ptr [rcx + 0x28]
062A1FDA: 4189c6 mov r14d, eax
062A1FDD: 41c1ee02 shr r14d, 2
062A1FE1: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A1FE6: 742e je 0x62a2016
062A1FE8: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A1FED: 2403 and al, 3
062A1FEF: b901000000 mov ecx, 1
062A1FF4: 4c89e7 mov rdi, r12
062A1FF7: 4c89f6 mov rsi, r14
062A1FFA: 31d2 xor edx, edx
062A1FFC: c4e2f9f7c1 shlx rax, rcx, rax
062A2001: 4909442420 or qword ptr [r12 + 0x20], rax
062A2006: e8c5c068fa call 0x92e0d0
062A200B: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A2016: c5f96f8580feffff vmovdqa xmm0, xmmword ptr [rbp - 0x180]
062A201E: 4d85ff test r15, r15
062A2021: 0f84c6000000 je 0x62a20ed
062A2027: 498b4728 mov rax, qword ptr [r15 + 0x28]
062A202B: 0fb7351e9c5108 movzx esi, word ptr [rip + 0x8519c1e]
062A2032: 488b5008 mov rdx, qword ptr [rax + 8]
062A2036: 0fb77a10 movzx edi, word ptr [rdx + 0x10]
062A203A: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062A203E: 81e7801f0000 and edi, 0x1f80
062A2044: ffc9 dec ecx
062A2046: 6681ff8009 cmp di, 0x980
062A204B: 7515 jne 0x62a2062
062A204D: 6639f1 cmp cx, si
062A2050: 7340 jae 0x62a2092
062A2052: 0fb74816 movzx ecx, word ptr [rax + 0x16]
062A2056: 8b7012 mov esi, dword ptr [rax + 0x12]
062A2059: 48c1e120 shl rcx, 0x20
062A205D: 4809f1 or rcx, rsi
062A2060: eb0f jmp 0x62a2071
062A2062: 6639f1 cmp cx, si
062A2065: 732b jae 0x62a2092
062A2067: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062A2071: 4c89e7 mov rdi, r12
062A2074: 41b883000000 mov r8d, 0x83
062A207A: 31f6 xor esi, esi
062A207C: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062A2085: e806d8f9f9 call 0x23f890
062A208A: c5f96f8580feffff vmovdqa xmm0, xmmword ptr [rbp - 0x180]
062A2092: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A2099: 0fb780a8010000 movzx eax, word ptr [rax + 0x1a8]
062A20A0: 4885c0 test rax, rax
062A20A3: 7448 je 0x62a20ed
062A20A5: 498b4f28 mov rcx, qword ptr [r15 + 0x28]
062A20A9: 4189c6 mov r14d, eax
062A20AC: 41c1ee02 shr r14d, 2
062A20B0: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A20B5: 7436 je 0x62a20ed
062A20B7: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A20BC: 2403 and al, 3
062A20BE: b901000000 mov ecx, 1
062A20C3: 4c89e7 mov rdi, r12
062A20C6: 4c89f6 mov rsi, r14
062A20C9: 31d2 xor edx, edx
062A20CB: c4e2f9f7c1 shlx rax, rcx, rax
062A20D0: 4909442420 or qword ptr [r12 + 0x20], rax
062A20D5: e8f6bf68fa call 0x92e0d0
062A20DA: c5f96f8580feffff vmovdqa xmm0, xmmword ptr [rbp - 0x180]
062A20E2: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A20ED: 4c8bb5e8fdffff mov r14, qword ptr [rbp - 0x218]
062A20F4: 4d85f6 test r14, r14
062A20F7: 0f84c6000000 je 0x62a21c3
062A20FD: 498b4628 mov rax, qword ptr [r14 + 0x28]
062A2101: 0fb735489b5108 movzx esi, word ptr [rip + 0x8519b48]
062A2108: 488b5008 mov rdx, qword ptr [rax + 8]
062A210C: 0fb77a10 movzx edi, word ptr [rdx + 0x10]
062A2110: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062A2114: 81e7801f0000 and edi, 0x1f80
062A211A: ffc9 dec ecx
062A211C: 6681ff8009 cmp di, 0x980
062A2121: 7515 jne 0x62a2138
062A2123: 6639f1 cmp cx, si
062A2126: 7340 jae 0x62a2168
062A2128: 0fb74816 movzx ecx, word ptr [rax + 0x16]
062A212C: 8b7012 mov esi, dword ptr [rax + 0x12]
062A212F: 48c1e120 shl rcx, 0x20
062A2133: 4809f1 or rcx, rsi
062A2136: eb0f jmp 0x62a2147
062A2138: 6639f1 cmp cx, si
062A213B: 732b jae 0x62a2168
062A213D: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062A2147: 4c89e7 mov rdi, r12
062A214A: 41b883000000 mov r8d, 0x83
062A2150: 31f6 xor esi, esi
062A2152: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062A215B: e830d7f9f9 call 0x23f890
062A2160: c5f96f8580feffff vmovdqa xmm0, xmmword ptr [rbp - 0x180]
062A2168: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A216F: 0fb780aa010000 movzx eax, word ptr [rax + 0x1aa]
062A2176: 4885c0 test rax, rax
062A2179: 7448 je 0x62a21c3
062A217B: 498b4e28 mov rcx, qword ptr [r14 + 0x28]
062A217F: 4189c6 mov r14d, eax
062A2182: 41c1ee02 shr r14d, 2
062A2186: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A218B: 7436 je 0x62a21c3
062A218D: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A2192: 2403 and al, 3
062A2194: b901000000 mov ecx, 1
062A2199: 4c89e7 mov rdi, r12
062A219C: 4c89f6 mov rsi, r14
062A219F: 31d2 xor edx, edx
062A21A1: c4e2f9f7c1 shlx rax, rcx, rax
062A21A6: 4909442420 or qword ptr [r12 + 0x20], rax
062A21AB: e820bf68fa call 0x92e0d0
062A21B0: c5f96f8580feffff vmovdqa xmm0, xmmword ptr [rbp - 0x180]
062A21B8: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A21C3: 488d05c2cda803 lea rax, [rip + 0x3a8cdc2]
062A21CA: 4c8b4d10 mov r9, qword ptr [rbp + 0x10]
062A21CE: 48630c98 movsxd rcx, dword ptr [rax + rbx*4]
062A21D2: 4801c1 add rcx, rax
062A21D5: ffe1 jmp rcx
062A21D7: f685c7feffff01 test byte ptr [rbp - 0x139], 1
062A21DE: 8a9ddffeffff mov bl, byte ptr [rbp - 0x121]
062A21E4: c4c1797ec7 vmovd r15d, xmm0
062A21E9: 0f84d1030000 je 0x62a25c0
062A21EF: 0fb6c3 movzx eax, bl
062A21F2: 498b5518 mov rdx, qword ptr [r13 + 0x18]
062A21F6: 488bbdd0feffff mov rdi, qword ptr [rbp - 0x130]
062A21FD: 488b8d98feffff mov rcx, qword ptr [rbp - 0x168]
062A2204: 41b80e000000 mov r8d, 0xe
062A220A: 4c89e6 mov rsi, r12
062A220D: 83c80c or eax, 0xc
062A2210: 4883bd70feffff00 cmp qword ptr [rbp - 0x190], 0
062A2218: 440f44c0 cmove r8d, eax
062A221C: 6a01 push 1
062A221E: 6a02 push 2
062A2220: e85be7ffff call 0x62a0980
062A2225: 4883c410 add rsp, 0x10
062A2229: 498b4518 mov rax, qword ptr [r13 + 0x18]
062A222D: 498b4d10 mov rcx, qword ptr [r13 + 0x10]
062A2231: c4c178104d00 vmovups xmm1, xmmword ptr [r13]
062A2237: 49894500 mov qword ptr [r13], rax
062A223B: c4c17a6f4520 vmovdqu xmm0, xmmword ptr [r13 + 0x20]
062A2241: c4c178114d18 vmovups xmmword ptr [r13 + 0x18], xmm1
062A2247: c4c17a7f4508 vmovdqu xmmword ptr [r13 + 8], xmm0
062A224D: 49894d28 mov qword ptr [r13 + 0x28], rcx
062A2251: 49c7453000000000 mov qword ptr [r13 + 0x30], 0
062A2259: 488b5008 mov rdx, qword ptr [rax + 8]
062A225D: 4885d2 test rdx, rdx
062A2260: 0f845f020000 je 0x62a24c5
062A2266: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062A226A: ffc9 dec ecx
062A226C: 663b0ddd995108 cmp cx, word ptr [rip + 0x85199dd]
062A2273: 0f834c020000 jae 0x62a24c5
062A2279: 8b481c mov ecx, dword ptr [rax + 0x1c]
062A227C: 8b7018 mov esi, dword ptr [rax + 0x18]
062A227F: 4c89e7 mov rdi, r12
062A2282: 41b883000000 mov r8d, 0x83
062A2288: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062A2291: 48c1e120 shl rcx, 0x20
062A2295: 4809f1 or rcx, rsi
062A2298: 31f6 xor esi, esi
062A229A: e8f1d5f9f9 call 0x23f890
062A229F: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A22A6: 498b4d30 mov rcx, qword ptr [r13 + 0x30]
062A22AA: 0fb780a6010000 movzx eax, word ptr [rax + 0x1a6]
062A22B1: 4885c9 test rcx, rcx
062A22B4: 0f84a7020000 je 0x62a2561
062A22BA: 4c8b4d10 mov r9, qword ptr [rbp + 0x10]
062A22BE: e9af020000 jmp 0x62a2572
062A22C3: 498b5518 mov rdx, qword ptr [r13 + 0x18]
062A22C7: 488bbdd0feffff mov rdi, qword ptr [rbp - 0x130]
062A22CE: 488b8d98feffff mov rcx, qword ptr [rbp - 0x168]
062A22D5: 4c89e6 mov rsi, r12
062A22D8: 41b82f000000 mov r8d, 0x2f
062A22DE: e9d6070000 jmp 0x62a2ab9
062A22E3: f685c7feffff01 test byte ptr [rbp - 0x139], 1
062A22EA: 8a9ddffeffff mov bl, byte ptr [rbp - 0x121]
062A22F0: 0f845e020000 je 0x62a2554
062A22F6: 498b5518 mov rdx, qword ptr [r13 + 0x18]
062A22FA: 488bbdd0feffff mov rdi, qword ptr [rbp - 0x130]
062A2301: 488b8d98feffff mov rcx, qword ptr [rbp - 0x168]
062A2308: 4d89cf mov r15, r9
062A230B: 4c89e6 mov rsi, r12
062A230E: 41b80a000000 mov r8d, 0xa
062A2314: 6a01 push 1
062A2316: 6a02 push 2
062A2318: e863e6ffff call 0x62a0980
062A231D: 4883c410 add rsp, 0x10
062A2321: 498b4518 mov rax, qword ptr [r13 + 0x18]
062A2325: 498b4d10 mov rcx, qword ptr [r13 + 0x10]
062A2329: c4c178104d00 vmovups xmm1, xmmword ptr [r13]
062A232F: 49894500 mov qword ptr [r13], rax
062A2333: c4c17a6f4520 vmovdqu xmm0, xmmword ptr [r13 + 0x20]
062A2339: c4c178114d18 vmovups xmmword ptr [r13 + 0x18], xmm1
062A233F: c4c17a7f4508 vmovdqu xmmword ptr [r13 + 8], xmm0
062A2345: 49894d28 mov qword ptr [r13 + 0x28], rcx
062A2349: 49c7453000000000 mov qword ptr [r13 + 0x30], 0
062A2351: 488b5008 mov rdx, qword ptr [rax + 8]
062A2355: 4885d2 test rdx, rdx
062A2358: 0f8451010000 je 0x62a24af
062A235E: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062A2362: ffc9 dec ecx
062A2364: 663b0de5985108 cmp cx, word ptr [rip + 0x85198e5]
062A236B: 0f833e010000 jae 0x62a24af
062A2371: 8b481c mov ecx, dword ptr [rax + 0x1c]
062A2374: 8b7018 mov esi, dword ptr [rax + 0x18]
062A2377: 4c89e7 mov rdi, r12
062A237A: 41b883000000 mov r8d, 0x83
062A2380: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062A2389: 48c1e120 shl rcx, 0x20
062A238D: 4809f1 or rcx, rsi
062A2390: 31f6 xor esi, esi
062A2392: e8f9d4f9f9 call 0x23f890
062A2397: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A239E: 498b4d30 mov rcx, qword ptr [r13 + 0x30]
062A23A2: 0fb780a6010000 movzx eax, word ptr [rax + 0x1a6]
062A23A9: 4885c9 test rcx, rcx
062A23AC: 0f8445010000 je 0x62a24f7
062A23B2: 4d89f9 mov r9, r15
062A23B5: e94d010000 jmp 0x62a2507
062A23BA: 4d85ff test r15, r15
062A23BD: b803000000 mov eax, 3
062A23C2: 41b82e000000 mov r8d, 0x2e
062A23C8: 440f44c0 cmove r8d, eax
062A23CC: e9d3060000 jmp 0x62a2aa4
062A23D1: f685c7feffff01 test byte ptr [rbp - 0x139], 1
062A23D8: 8a9ddffeffff mov bl, byte ptr [rbp - 0x121]
062A23DE: 0f84a3060000 je 0x62a2a87
062A23E4: 498b5518 mov rdx, qword ptr [r13 + 0x18]
062A23E8: 488bbdd0feffff mov rdi, qword ptr [rbp - 0x130]
062A23EF: 488b8d98feffff mov rcx, qword ptr [rbp - 0x168]
062A23F6: 4c89e6 mov rsi, r12
062A23F9: 41b809000000 mov r8d, 9
062A23FF: 6a01 push 1
062A2401: 6a02 push 2
062A2403: e878e5ffff call 0x62a0980
062A2408: 4883c410 add rsp, 0x10
062A240C: 498b4518 mov rax, qword ptr [r13 + 0x18]
062A2410: 498b4d10 mov rcx, qword ptr [r13 + 0x10]
062A2414: c4c178104d00 vmovups xmm1, xmmword ptr [r13]
062A241A: 49894500 mov qword ptr [r13], rax
062A241E: c4c17a6f4520 vmovdqu xmm0, xmmword ptr [r13 + 0x20]
062A2424: c4c178114d18 vmovups xmmword ptr [r13 + 0x18], xmm1
062A242A: c4c17a7f4508 vmovdqu xmmword ptr [r13 + 8], xmm0
062A2430: 49894d28 mov qword ptr [r13 + 0x28], rcx
062A2434: 49c7453000000000 mov qword ptr [r13 + 0x30], 0
062A243C: 488b5008 mov rdx, qword ptr [rax + 8]
062A2440: 4885d2 test rdx, rdx
062A2443: 0f8495000000 je 0x62a24de
062A2449: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062A244D: ffc9 dec ecx
062A244F: 663b0dfa975108 cmp cx, word ptr [rip + 0x85197fa]
062A2456: 0f8382000000 jae 0x62a24de
062A245C: 8b481c mov ecx, dword ptr [rax + 0x1c]
062A245F: 8b7018 mov esi, dword ptr [rax + 0x18]
062A2462: 4c89e7 mov rdi, r12
062A2465: 41b883000000 mov r8d, 0x83
062A246B: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062A2474: 48c1e120 shl rcx, 0x20
062A2478: 4809f1 or rcx, rsi
062A247B: 31f6 xor esi, esi
062A247D: e80ed4f9f9 call 0x23f890
062A2482: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A2489: 498b4d30 mov rcx, qword ptr [r13 + 0x30]
062A248D: 0fb780a6010000 movzx eax, word ptr [rax + 0x1a6]
062A2494: 4885c9 test rcx, rcx
062A2497: 0f848b050000 je 0x62a2a28
062A249D: 4c8b4d10 mov r9, qword ptr [rbp + 0x10]
062A24A1: e993050000 jmp 0x62a2a39
062A24A6: 498b4d00 mov rcx, qword ptr [r13]
062A24AA: e996faffff jmp 0x62a1f45
062A24AF: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A24B6: c4e3f916c101 vpextrq rcx, xmm0, 1
062A24BC: 0fb780a6010000 movzx eax, word ptr [rax + 0x1a6]
062A24C3: eb36 jmp 0x62a24fb
062A24C5: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A24CC: c4e3f916c101 vpextrq rcx, xmm0, 1
062A24D2: 0fb780a6010000 movzx eax, word ptr [rax + 0x1a6]
062A24D9: e987000000 jmp 0x62a2565
062A24DE: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A24E5: c4e3f916c101 vpextrq rcx, xmm0, 1
062A24EB: 0fb780a6010000 movzx eax, word ptr [rax + 0x1a6]
062A24F2: e935050000 jmp 0x62a2a2c
062A24F7: 498b4d10 mov rcx, qword ptr [r13 + 0x10]
062A24FB: 4d89f9 mov r9, r15
062A24FE: 4885c9 test rcx, rcx
062A2501: 750c jne 0x62a250f
062A2503: 498b4d00 mov rcx, qword ptr [r13]
062A2507: 488b4908 mov rcx, qword ptr [rcx + 8]
062A250B: 488b4928 mov rcx, qword ptr [rcx + 0x28]
062A250F: 6685c0 test ax, ax
062A2512: 7440 je 0x62a2554
062A2514: 440fb7f0 movzx r14d, ax
062A2518: 41c1ee02 shr r14d, 2
062A251C: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A2521: 7431 je 0x62a2554
062A2523: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A2528: 2403 and al, 3
062A252A: b901000000 mov ecx, 1
062A252F: 4c89e7 mov rdi, r12
062A2532: 4c89f6 mov rsi, r14
062A2535: 31d2 xor edx, edx
062A2537: c4e2f9f7c1 shlx rax, rcx, rax
062A253C: 4909442420 or qword ptr [r12 + 0x20], rax
062A2541: e88abb68fa call 0x92e0d0
062A2546: 4d89f9 mov r9, r15
062A2549: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A2554: 0fb6c3 movzx eax, bl
062A2557: 448d44c002 lea r8d, [rax + rax*8 + 2]
062A255C: e943050000 jmp 0x62a2aa4
062A2561: 498b4d10 mov rcx, qword ptr [r13 + 0x10]
062A2565: 4c8b4d10 mov r9, qword ptr [rbp + 0x10]
062A2569: 4885c9 test rcx, rcx
062A256C: 750c jne 0x62a257a
062A256E: 498b4d00 mov rcx, qword ptr [r13]
062A2572: 488b4908 mov rcx, qword ptr [rcx + 8]
062A2576: 488b4928 mov rcx, qword ptr [rcx + 0x28]
062A257A: 6685c0 test ax, ax
062A257D: 7441 je 0x62a25c0
062A257F: 440fb7f0 movzx r14d, ax
062A2583: 41c1ee02 shr r14d, 2
062A2587: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A258C: 7432 je 0x62a25c0
062A258E: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A2593: 2403 and al, 3
062A2595: b901000000 mov ecx, 1
062A259A: 4c89e7 mov rdi, r12
062A259D: 4c89f6 mov rsi, r14
062A25A0: 31d2 xor edx, edx
062A25A2: c4e2f9f7c1 shlx rax, rcx, rax
062A25A7: 4909442420 or qword ptr [r12 + 0x20], rax
062A25AC: e81fbb68fa call 0x92e0d0
062A25B1: 4c8b4d10 mov r9, qword ptr [rbp + 0x10]
062A25B5: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A25C0: 4183ff08 cmp r15d, 8
062A25C4: 0f8798030000 ja 0x62a2962
062A25CA: b8ba000000 mov eax, 0xba
062A25CF: 440fa3f8 bt eax, r15d
062A25D3: 733b jae 0x62a2610
062A25D5: 488b8d70feffff mov rcx, qword ptr [rbp - 0x190]
062A25DC: 4885c9 test rcx, rcx
062A25DF: 0f95c0 setne al
062A25E2: 08d8 or al, bl
062A25E4: a801 test al, 1
062A25E6: 0f8425010000 je 0x62a2711
062A25EC: 4885c9 test rcx, rcx
062A25EF: 0f84e1010000 je 0x62a27d6
062A25F5: 31c0 xor eax, eax
062A25F7: 83bd94feffff04 cmp dword ptr [rbp - 0x16c], 4
062A25FE: 0f94c0 sete al
062A2601: 448d6c0023 lea r13d, [rax + rax + 0x23]
062A2606: 448d440022 lea r8d, [rax + rax + 0x22]
062A260B: e9e0010000 jmp 0x62a27f0
062A2610: b804010000 mov eax, 0x104
062A2615: 440fa3f8 bt eax, r15d
062A2619: 0f8343030000 jae 0x62a2962
062A261F: 31c0 xor eax, eax
062A2621: 83bd94feffff04 cmp dword ptr [rbp - 0x16c], 4
062A2628: 4c89eb mov rbx, r13
062A262B: 41bd29000000 mov r13d, 0x29
062A2631: 488bbdd0feffff mov rdi, qword ptr [rbp - 0x130]
062A2638: 41b828000000 mov r8d, 0x28
062A263E: 4d89cf mov r15, r9
062A2641: 4c89e6 mov rsi, r12
062A2644: 488b5318 mov rdx, qword ptr [rbx + 0x18]
062A2648: 0f94c0 sete al
062A264B: 4883bd70feffff00 cmp qword ptr [rbp - 0x190], 0
062A2653: 8d4c002b lea ecx, [rax + rax + 0x2b]
062A2657: 8d44002a lea eax, [rax + rax + 0x2a]
062A265B: 440f45e9 cmovne r13d, ecx
062A265F: 488b8d98feffff mov rcx, qword ptr [rbp - 0x168]
062A2666: 440f45c0 cmovne r8d, eax
062A266A: 6a00 push 0
062A266C: 6a01 push 1
062A266E: e80de3ffff call 0x62a0980
062A2673: 4883c410 add rsp, 0x10
062A2677: 488b4318 mov rax, qword ptr [rbx + 0x18]
062A267B: 488b4b10 mov rcx, qword ptr [rbx + 0x10]
062A267F: c5f8100b vmovups xmm1, xmmword ptr [rbx]
062A2683: 488903 mov qword ptr [rbx], rax
062A2686: c5fa6f4320 vmovdqu xmm0, xmmword ptr [rbx + 0x20]
062A268B: c5f8114b18 vmovups xmmword ptr [rbx + 0x18], xmm1
062A2690: c5fa7f4308 vmovdqu xmmword ptr [rbx + 8], xmm0
062A2695: 48894b28 mov qword ptr [rbx + 0x28], rcx
062A2699: 48c7433000000000 mov qword ptr [rbx + 0x30], 0
062A26A1: 488b5008 mov rdx, qword ptr [rax + 8]
062A26A5: 4885d2 test rdx, rdx
062A26A8: 0f8461030000 je 0x62a2a0f
062A26AE: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062A26B2: ffc9 dec ecx
062A26B4: 663b0d95955108 cmp cx, word ptr [rip + 0x8519595]
062A26BB: 0f834e030000 jae 0x62a2a0f
062A26C1: 8b481c mov ecx, dword ptr [rax + 0x1c]
062A26C4: 8b7018 mov esi, dword ptr [rax + 0x18]
062A26C7: 4c89e7 mov rdi, r12
062A26CA: 41b883000000 mov r8d, 0x83
062A26D0: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062A26D9: 48c1e120 shl rcx, 0x20
062A26DD: 4809f1 or rcx, rsi
062A26E0: 31f6 xor esi, esi
062A26E2: e8a9d1f9f9 call 0x23f890
062A26E7: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A26EE: 488b95c8feffff mov rdx, qword ptr [rbp - 0x138]
062A26F5: 488b4a30 mov rcx, qword ptr [rdx + 0x30]
062A26F9: 0fb780a6010000 movzx eax, word ptr [rax + 0x1a6]
062A2700: 4885c9 test rcx, rcx
062A2703: 0f84d4040000 je 0x62a2bdd
062A2709: 4d89f9 mov r9, r15
062A270C: e9e2040000 jmp 0x62a2bf3
062A2711: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A2718: 0fb7b0b6010000 movzx esi, word ptr [rax + 0x1b6]
062A271F: 4885f6 test rsi, rsi
062A2722: 0f84ae000000 je 0x62a27d6
062A2728: 418d47ff lea eax, [r15 - 1]
062A272C: 488d0d6dfa9e03 lea rcx, [rip + 0x39efa6d]
062A2733: bf03000000 mov edi, 3
062A2738: 4189f6 mov r14d, esi
062A273B: 41b808000000 mov r8d, 8
062A2741: 4d89cd mov r13, r9
062A2744: 8b0481 mov eax, dword ptr [rcx + rax*4]
062A2747: c5d22ac0 vcvtsi2ss xmm0, xmm5, eax
062A274B: c5fa5985c0fdffff vmulss xmm0, xmm0, dword ptr [rbp - 0x240]
062A2753: c5fa2cc8 vcvttss2si ecx, xmm0
062A2757: 83c901 or ecx, 1
062A275A: 39c1 cmp ecx, eax
062A275C: 0f4dc8 cmovge ecx, eax
062A275F: 8d5103 lea edx, [rcx + 3]
062A2762: 85c9 test ecx, ecx
062A2764: 0f49d1 cmovns edx, ecx
062A2767: c1fa02 sar edx, 2
062A276A: 83f904 cmp ecx, 4
062A276D: 0f4df9 cmovge edi, ecx
062A2770: 4863ca movsxd rcx, edx
062A2773: 41c1ee02 shr r14d, 2
062A2777: 4531c9 xor r9d, r9d
062A277A: 4080c7fd add dil, 0xfd
062A277E: 488d0ccd08000000 lea rcx, [rcx*8 + 8]
062A2786: 400fb6c7 movzx eax, dil
062A278A: 4080e701 and dil, 1
062A278E: 4080cf02 or dil, 2
062A2792: 40f6f7 div dil
062A2795: 488bbdd0feffff mov rdi, qword ptr [rbp - 0x130]
062A279C: 0fb6c0 movzx eax, al
062A279F: 48639487d8010000 movsxd rdx, dword ptr [rdi + rax*4 + 0x1d8]
062A27A7: 48c1e203 shl rdx, 3
062A27AB: 480397d0010000 add rdx, qword ptr [rdi + 0x1d0]
062A27B2: 4c89e7 mov rdi, r12
062A27B5: e856e4def9 call 0x90c10
062A27BA: 4c89e7 mov rdi, r12
062A27BD: 4c89f6 mov rsi, r14
062A27C0: 4889c2 mov rdx, rax
062A27C3: e808b968fa call 0x92e0d0
062A27C8: 4d89e9 mov r9, r13
062A27CB: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A27D6: 4183ff05 cmp r15d, 5
062A27DA: 0f95c0 setne al
062A27DD: 08d8 or al, bl
062A27DF: a801 test al, 1
062A27E1: 743f je 0x62a2822
062A27E3: 0fb6c3 movzx eax, bl
062A27E6: 448d6c001f lea r13d, [rax + rax + 0x1f]
062A27EB: 448d44001e lea r8d, [rax + rax + 0x1e]
062A27F0: 4183ff04 cmp r15d, 4
062A27F4: 0f8437010000 je 0x62a2931
062A27FA: bb02000000 mov ebx, 2
062A27FF: 4183ff03 cmp r15d, 3
062A2803: 7552 jne 0x62a2857
062A2805: 488b85c8feffff mov rax, qword ptr [rbp - 0x138]
062A280C: 488bbdd0feffff mov rdi, qword ptr [rbp - 0x130]
062A2813: 488b8d98feffff mov rcx, qword ptr [rbp - 0x168]
062A281A: 4c89e6 mov rsi, r12
062A281D: e92a010000 jmp 0x62a294c
062A2822: 0fb705c76b4c08 movzx eax, word ptr [rip + 0x84c6bc7]
062A2829: bb01000000 mov ebx, 1
062A282E: 41bd27000000 mov r13d, 0x27
062A2834: 41b826000000 mov r8d, 0x26
062A283A: 664139842428220100 cmp word ptr [r12 + 0x12228], ax
062A2843: 7412 je 0x62a2857
062A2845: 664189842428220100 mov word ptr [r12 + 0x12228], ax
062A284E: 41808c24b223010020 or byte ptr [r12 + 0x123b2], 0x20
062A2857: 4c8bb5c8feffff mov r14, qword ptr [rbp - 0x138]
062A285E: 488bbdd0feffff mov rdi, qword ptr [rbp - 0x130]
062A2865: 488b8d98feffff mov rcx, qword ptr [rbp - 0x168]
062A286C: 4d89cf mov r15, r9
062A286F: 4c89e6 mov rsi, r12
062A2872: 498b5618 mov rdx, qword ptr [r14 + 0x18]
062A2876: 6a01 push 1
062A2878: 53 push rbx
062A2879: e802e1ffff call 0x62a0980
062A287E: 4883c410 add rsp, 0x10
062A2882: 498b4618 mov rax, qword ptr [r14 + 0x18]
062A2886: 498b4e10 mov rcx, qword ptr [r14 + 0x10]
062A288A: c4c178100e vmovups xmm1, xmmword ptr [r14]
062A288F: 498906 mov qword ptr [r14], rax
062A2892: c4c17a6f4620 vmovdqu xmm0, xmmword ptr [r14 + 0x20]
062A2898: c4c178114e18 vmovups xmmword ptr [r14 + 0x18], xmm1
062A289E: c4c17a7f4608 vmovdqu xmmword ptr [r14 + 8], xmm0
062A28A4: 49894e28 mov qword ptr [r14 + 0x28], rcx
062A28A8: 49c7463000000000 mov qword ptr [r14 + 0x30], 0
062A28B0: 488b5008 mov rdx, qword ptr [rax + 8]
062A28B4: 4885d2 test rdx, rdx
062A28B7: 745f je 0x62a2918
062A28B9: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062A28BD: ffc9 dec ecx
062A28BF: 663b0d8a935108 cmp cx, word ptr [rip + 0x851938a]
062A28C6: 7350 jae 0x62a2918
062A28C8: 8b481c mov ecx, dword ptr [rax + 0x1c]
062A28CB: 8b7018 mov esi, dword ptr [rax + 0x18]
062A28CE: 4c89e7 mov rdi, r12
062A28D1: 41b883000000 mov r8d, 0x83
062A28D7: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062A28E0: 48c1e120 shl rcx, 0x20
062A28E4: 4809f1 or rcx, rsi
062A28E7: 31f6 xor esi, esi
062A28E9: e8a2cff9f9 call 0x23f890
062A28EE: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A28F5: 488b95c8feffff mov rdx, qword ptr [rbp - 0x138]
062A28FC: 488b4a30 mov rcx, qword ptr [rdx + 0x30]
062A2900: 0fb780a6010000 movzx eax, word ptr [rax + 0x1a6]
062A2907: 4885c9 test rcx, rcx
062A290A: 0f840c020000 je 0x62a2b1c
062A2910: 4d89f9 mov r9, r15
062A2913: e91a020000 jmp 0x62a2b32
062A2918: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A291F: c4e3f916c101 vpextrq rcx, xmm0, 1
062A2925: 0fb780a6010000 movzx eax, word ptr [rax + 0x1a6]
062A292C: e9ef010000 jmp 0x62a2b20
062A2931: 488b85c8feffff mov rax, qword ptr [rbp - 0x138]
062A2938: 488bbdd0feffff mov rdi, qword ptr [rbp - 0x130]
062A293F: 488b8d98feffff mov rcx, qword ptr [rbp - 0x168]
062A2946: 4c89e6 mov rsi, r12
062A2949: 4589e8 mov r8d, r13d
062A294C: 488b5018 mov rdx, qword ptr [rax + 0x18]
062A2950: 6a01 push 1
062A2952: 6a02 push 2
062A2954: e827e0ffff call 0x62a0980
062A2959: 4883c410 add rsp, 0x10
062A295D: e994010000 jmp 0x62a2af6
062A2962: 488b85b8feffff mov rax, qword ptr [rbp - 0x148]
062A2969: 4885c0 test rax, rax
062A296C: 0f8484010000 je 0x62a2af6
062A2972: 48833800 cmp qword ptr [rax], 0
062A2976: 0f847a010000 je 0x62a2af6
062A297C: 4883782800 cmp qword ptr [rax + 0x28], 0
062A2981: 0f846f010000 je 0x62a2af6
062A2987: 4883780800 cmp qword ptr [rax + 8], 0
062A298C: 0f8464010000 je 0x62a2af6
062A2992: 4883783000 cmp qword ptr [rax + 0x30], 0
062A2997: 0f8459010000 je 0x62a2af6
062A299D: 4883781000 cmp qword ptr [rax + 0x10], 0
062A29A2: 0f844e010000 je 0x62a2af6
062A29A8: 4883783800 cmp qword ptr [rax + 0x38], 0
062A29AD: 0f8443010000 je 0x62a2af6
062A29B3: 4883781800 cmp qword ptr [rax + 0x18], 0
062A29B8: 0f8438010000 je 0x62a2af6
062A29BE: 4883784000 cmp qword ptr [rax + 0x40], 0
062A29C3: 0f842d010000 je 0x62a2af6
062A29C9: 4883782000 cmp qword ptr [rax + 0x20], 0
062A29CE: 0f8422010000 je 0x62a2af6
062A29D4: 4883784800 cmp qword ptr [rax + 0x48], 0
062A29D9: 0f8417010000 je 0x62a2af6
062A29DF: c5fa100545a49d03 vmovss xmm0, dword ptr [rip + 0x39da445]
062A29E7: c5f8288dc0fdffff vmovaps xmm1, xmmword ptr [rbp - 0x240]
062A29EF: c5f82ec1 vucomiss xmm0, xmm1
062A29F3: c5f828c1 vmovaps xmm0, xmm1
062A29F7: 0f83ca020000 jae 0x62a2cc7
062A29FD: e80e5fcc02 call 0x8f68910
062A2A02: c5fa5805c6a19d03 vaddss xmm0, xmm0, dword ptr [rip + 0x39da1c6]
062A2A0A: e9c0020000 jmp 0x62a2ccf
062A2A0F: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A2A16: c4e3f916c101 vpextrq rcx, xmm0, 1
062A2A1C: 0fb780a6010000 movzx eax, word ptr [rax + 0x1a6]
062A2A23: e9b9010000 jmp 0x62a2be1
062A2A28: 498b4d10 mov rcx, qword ptr [r13 + 0x10]
062A2A2C: 4c8b4d10 mov r9, qword ptr [rbp + 0x10]
062A2A30: 4885c9 test rcx, rcx
062A2A33: 750c jne 0x62a2a41
062A2A35: 498b4d00 mov rcx, qword ptr [r13]
062A2A39: 488b4908 mov rcx, qword ptr [rcx + 8]
062A2A3D: 488b4928 mov rcx, qword ptr [rcx + 0x28]
062A2A41: 6685c0 test ax, ax
062A2A44: 7441 je 0x62a2a87
062A2A46: 440fb7f0 movzx r14d, ax
062A2A4A: 41c1ee02 shr r14d, 2
062A2A4E: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A2A53: 7432 je 0x62a2a87
062A2A55: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A2A5A: 2403 and al, 3
062A2A5C: b901000000 mov ecx, 1
062A2A61: 4c89e7 mov rdi, r12
062A2A64: 4c89f6 mov rsi, r14
062A2A67: 31d2 xor edx, edx
062A2A69: c4e2f9f7c1 shlx rax, rcx, rax
062A2A6E: 4909442420 or qword ptr [r12 + 0x20], rax
062A2A73: e858b668fa call 0x92e0d0
062A2A78: 4c8b4d10 mov r9, qword ptr [rbp + 0x10]
062A2A7C: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A2A87: f6c301 test bl, 1
062A2A8A: b807000000 mov eax, 7
062A2A8F: b901000000 mov ecx, 1
062A2A94: 41b808000000 mov r8d, 8
062A2A9A: 0f45c8 cmovne ecx, eax
062A2A9D: 4d85ff test r15, r15
062A2AA0: 440f44c1 cmove r8d, ecx
062A2AA4: 498b5518 mov rdx, qword ptr [r13 + 0x18]
062A2AA8: 488bbdd0feffff mov rdi, qword ptr [rbp - 0x130]
062A2AAF: 488b8d98feffff mov rcx, qword ptr [rbp - 0x168]
062A2AB6: 4c89e6 mov rsi, r12
062A2AB9: 6a01 push 1
062A2ABB: 6a02 push 2
062A2ABD: e8bedeffff call 0x62a0980
062A2AC2: 4883c410 add rsp, 0x10
062A2AC6: 498b4518 mov rax, qword ptr [r13 + 0x18]
062A2ACA: 498b4d10 mov rcx, qword ptr [r13 + 0x10]
062A2ACE: c4c178104500 vmovups xmm0, xmmword ptr [r13]
062A2AD4: 49894500 mov qword ptr [r13], rax
062A2AD8: c4c178104d20 vmovups xmm1, xmmword ptr [r13 + 0x20]
062A2ADE: c4c178114d08 vmovups xmmword ptr [r13 + 8], xmm1
062A2AE4: c4c178114518 vmovups xmmword ptr [r13 + 0x18], xmm0
062A2AEA: 49894d28 mov qword ptr [r13 + 0x28], rcx
062A2AEE: 49c7453000000000 mov qword ptr [r13 + 0x30], 0
062A2AF6: 488b05ab741404 mov rax, qword ptr [rip + 0x41474ab]
062A2AFD: 488b00 mov rax, qword ptr [rax]
062A2B00: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
062A2B04: 0f85dd0b0000 jne 0x62a36e7
062A2B0A: 4881c498020000 add rsp, 0x298
062A2B11: 5b pop rbx
062A2B12: 415c pop r12
062A2B14: 415d pop r13
062A2B16: 415e pop r14
062A2B18: 415f pop r15
062A2B1A: 5d pop rbp
062A2B1B: c3 ret
062A2B1C: 488b4a10 mov rcx, qword ptr [rdx + 0x10]
062A2B20: 4d89f9 mov r9, r15
062A2B23: 4885c9 test rcx, rcx
062A2B26: 7512 jne 0x62a2b3a
062A2B28: 488b8dc8feffff mov rcx, qword ptr [rbp - 0x138]
062A2B2F: 488b09 mov rcx, qword ptr [rcx]
062A2B32: 488b4908 mov rcx, qword ptr [rcx + 8]
062A2B36: 488b4928 mov rcx, qword ptr [rcx + 0x28]
062A2B3A: 6685c0 test ax, ax
062A2B3D: 7440 je 0x62a2b7f
062A2B3F: 440fb7f0 movzx r14d, ax
062A2B43: 41c1ee02 shr r14d, 2
062A2B47: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A2B4C: 7431 je 0x62a2b7f
062A2B4E: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A2B53: 2403 and al, 3
062A2B55: b901000000 mov ecx, 1
062A2B5A: 4c89e7 mov rdi, r12
062A2B5D: 4c89f6 mov rsi, r14
062A2B60: 31d2 xor edx, edx
062A2B62: c4e2f9f7c1 shlx rax, rcx, rax
062A2B67: 4909442420 or qword ptr [r12 + 0x20], rax
062A2B6C: e85fb568fa call 0x92e0d0
062A2B71: 4d89f9 mov r9, r15
062A2B74: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A2B7F: 4c8bb5c8feffff mov r14, qword ptr [rbp - 0x138]
062A2B86: 488bbdd0feffff mov rdi, qword ptr [rbp - 0x130]
062A2B8D: 488b8d98feffff mov rcx, qword ptr [rbp - 0x168]
062A2B94: 4c89e6 mov rsi, r12
062A2B97: 4589e8 mov r8d, r13d
062A2B9A: 498b5618 mov rdx, qword ptr [r14 + 0x18]
062A2B9E: 6a01 push 1
062A2BA0: 53 push rbx
062A2BA1: e8daddffff call 0x62a0980
062A2BA6: 4883c410 add rsp, 0x10
062A2BAA: 498b4618 mov rax, qword ptr [r14 + 0x18]
062A2BAE: 498b4e10 mov rcx, qword ptr [r14 + 0x10]
062A2BB2: c4c1781006 vmovups xmm0, xmmword ptr [r14]
062A2BB7: 498906 mov qword ptr [r14], rax
062A2BBA: c4c178104e20 vmovups xmm1, xmmword ptr [r14 + 0x20]
062A2BC0: c4c178114618 vmovups xmmword ptr [r14 + 0x18], xmm0
062A2BC6: c4c178114e08 vmovups xmmword ptr [r14 + 8], xmm1
062A2BCC: 49894e28 mov qword ptr [r14 + 0x28], rcx
062A2BD0: 49c7463000000000 mov qword ptr [r14 + 0x30], 0
062A2BD8: e919ffffff jmp 0x62a2af6
062A2BDD: 488b4a10 mov rcx, qword ptr [rdx + 0x10]
062A2BE1: 4d89f9 mov r9, r15
062A2BE4: 4885c9 test rcx, rcx
062A2BE7: 7512 jne 0x62a2bfb
062A2BE9: 488b8dc8feffff mov rcx, qword ptr [rbp - 0x138]
062A2BF0: 488b09 mov rcx, qword ptr [rcx]
062A2BF3: 488b4908 mov rcx, qword ptr [rcx + 8]
062A2BF7: 488b4928 mov rcx, qword ptr [rcx + 0x28]
062A2BFB: 6685c0 test ax, ax
062A2BFE: 7440 je 0x62a2c40
062A2C00: 440fb7f0 movzx r14d, ax
062A2C04: 41c1ee02 shr r14d, 2
062A2C08: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A2C0D: 7431 je 0x62a2c40
062A2C0F: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A2C14: 2403 and al, 3
062A2C16: b901000000 mov ecx, 1
062A2C1B: 4c89e7 mov rdi, r12
062A2C1E: 4c89f6 mov rsi, r14
062A2C21: 31d2 xor edx, edx
062A2C23: c4e2f9f7c1 shlx rax, rcx, rax
062A2C28: 4909442420 or qword ptr [r12 + 0x20], rax
062A2C2D: e89eb468fa call 0x92e0d0
062A2C32: 4d89f9 mov r9, r15
062A2C35: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A2C40: 488b9dc8feffff mov rbx, qword ptr [rbp - 0x138]
062A2C47: 488bbdd0feffff mov rdi, qword ptr [rbp - 0x130]
062A2C4E: 488b8d98feffff mov rcx, qword ptr [rbp - 0x168]
062A2C55: 4c89e6 mov rsi, r12
062A2C58: 4589e8 mov r8d, r13d
062A2C5B: 488b5318 mov rdx, qword ptr [rbx + 0x18]
062A2C5F: 6a00 push 0
062A2C61: 6a02 push 2
062A2C63: e818ddffff call 0x62a0980
062A2C68: 4883c410 add rsp, 0x10
062A2C6C: 488b4318 mov rax, qword ptr [rbx + 0x18]
062A2C70: 488b4b10 mov rcx, qword ptr [rbx + 0x10]
062A2C74: c5f81003 vmovups xmm0, xmmword ptr [rbx]
062A2C78: 488903 mov qword ptr [rbx], rax
062A2C7B: c5f8104b20 vmovups xmm1, xmmword ptr [rbx + 0x20]
062A2C80: c5f8114318 vmovups xmmword ptr [rbx + 0x18], xmm0
062A2C85: c5f8114b08 vmovups xmmword ptr [rbx + 8], xmm1
062A2C8A: 48894b28 mov qword ptr [rbx + 0x28], rcx
062A2C8E: 48c7433000000000 mov qword ptr [rbx + 0x30], 0
062A2C96: e95bfeffff jmp 0x62a2af6
062A2C9B: c5f8108850050000 vmovups xmm1, xmmword ptr [rax + 0x550]
062A2CA3: c4e2791825d88a9d03 vbroadcastss xmm4, dword ptr [rip + 0x39d8ad8]
062A2CAC: c5ea5cd0 vsubss xmm2, xmm2, xmm0
062A2CB0: c5f0c6d9e9 vshufps xmm3, xmm1, xmm1, 0xe9
062A2CB5: c5f0c6c9ec vshufps xmm1, xmm1, xmm1, 0xec
062A2CBA: c5e05cc9 vsubps xmm1, xmm3, xmm1
062A2CBE: c5f059cc vmulps xmm1, xmm1, xmm4
062A2CC2: e9caf0ffff jmp 0x62a1d91
062A2CC7: c5fa59053d869d03 vmulss xmm0, xmm0, dword ptr [rip + 0x39d863d]
062A2CCF: c5f8288d80feffff vmovaps xmm1, xmmword ptr [rbp - 0x180]
062A2CD7: 4883bd70feffff00 cmp qword ptr [rbp - 0x190], 0
062A2CDF: c5fa118590feffff vmovss dword ptr [rbp - 0x170], xmm0
062A2CE7: c4e3790ac00a vroundss xmm0, xmm0, xmm0, 0xa
062A2CED: c4e37917c801 vextractps eax, xmm1, 1
062A2CF3: 0f84b5000000 je 0x62a2dae
062A2CF9: a801 test al, 1
062A2CFB: 0f84ad000000 je 0x62a2dae
062A2D01: 488b8db8feffff mov rcx, qword ptr [rbp - 0x148]
062A2D08: 4883795000 cmp qword ptr [rcx + 0x50], 0
062A2D0D: 0f84a7000000 je 0x62a2dba
062A2D13: 488b8db8feffff mov rcx, qword ptr [rbp - 0x148]
062A2D1A: 4883797800 cmp qword ptr [rcx + 0x78], 0
062A2D1F: 0f8495000000 je 0x62a2dba
062A2D25: 488b8db8feffff mov rcx, qword ptr [rbp - 0x148]
062A2D2C: 4883795800 cmp qword ptr [rcx + 0x58], 0
062A2D31: 0f8483000000 je 0x62a2dba
062A2D37: 488b8db8feffff mov rcx, qword ptr [rbp - 0x148]
062A2D3E: 4883b98000000000 cmp qword ptr [rcx + 0x80], 0
062A2D46: 7472 je 0x62a2dba
062A2D48: 488b8db8feffff mov rcx, qword ptr [rbp - 0x148]
062A2D4F: 4883796000 cmp qword ptr [rcx + 0x60], 0
062A2D54: 7464 je 0x62a2dba
062A2D56: 488b8db8feffff mov rcx, qword ptr [rbp - 0x148]
062A2D5D: 4883b98800000000 cmp qword ptr [rcx + 0x88], 0
062A2D65: 7453 je 0x62a2dba
062A2D67: 488b8db8feffff mov rcx, qword ptr [rbp - 0x148]
062A2D6E: 4883796800 cmp qword ptr [rcx + 0x68], 0
062A2D73: 7445 je 0x62a2dba
062A2D75: 488b8db8feffff mov rcx, qword ptr [rbp - 0x148]
062A2D7C: 4883b99000000000 cmp qword ptr [rcx + 0x90], 0
062A2D84: 7434 je 0x62a2dba
062A2D86: 488b8db8feffff mov rcx, qword ptr [rbp - 0x148]
062A2D8D: 4883797000 cmp qword ptr [rcx + 0x70], 0
062A2D92: 7426 je 0x62a2dba
062A2D94: 488b8db8feffff mov rcx, qword ptr [rbp - 0x148]
062A2D9B: 4883b99800000000 cmp qword ptr [rcx + 0x98], 0
062A2DA3: 0f95c1 setne cl
062A2DA6: 898da0feffff mov dword ptr [rbp - 0x160], ecx
062A2DAC: eb16 jmp 0x62a2dc4
062A2DAE: c785a0feffff00000000 mov dword ptr [rbp - 0x160], 0
062A2DB8: eb11 jmp 0x62a2dcb
062A2DBA: c785a0feffff00000000 mov dword ptr [rbp - 0x160], 0
062A2DC4: 4c8badc8feffff mov r13, qword ptr [rbp - 0x138]
062A2DCB: c5fa2cd8 vcvttss2si ebx, xmm0
062A2DCF: b908010000 mov ecx, 0x108
062A2DD4: c4e270f7c0 bextr eax, eax, ecx
062A2DD9: 898510feffff mov dword ptr [rbp - 0x1f0], eax
062A2DDF: 0f8404010000 je 0x62a2ee9
062A2DE5: 498b4d30 mov rcx, qword ptr [r13 + 0x30]
062A2DE9: 4889c8 mov rax, rcx
062A2DEC: 4885c9 test rcx, rcx
062A2DEF: 7504 jne 0x62a2df5
062A2DF1: 498b4500 mov rax, qword ptr [r13]
062A2DF5: 488b5008 mov rdx, qword ptr [rax + 8]
062A2DF9: 4885d2 test rdx, rdx
062A2DFC: 7440 je 0x62a2e3e
062A2DFE: 0fb77212 movzx esi, word ptr [rdx + 0x12]
062A2E02: ffce dec esi
062A2E04: 663b35458e5108 cmp si, word ptr [rip + 0x8518e45]
062A2E0B: 7331 jae 0x62a2e3e
062A2E0D: 8b481c mov ecx, dword ptr [rax + 0x1c]
062A2E10: 8b7018 mov esi, dword ptr [rax + 0x18]
062A2E13: 4c89e7 mov rdi, r12
062A2E16: 41b883000000 mov r8d, 0x83
062A2E1C: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062A2E25: 48c1e120 shl rcx, 0x20
062A2E29: 4809f1 or rcx, rsi
062A2E2C: 31f6 xor esi, esi
062A2E2E: e85dcaf9f9 call 0x23f890
062A2E33: 488b85c8feffff mov rax, qword ptr [rbp - 0x138]
062A2E3A: 488b4830 mov rcx, qword ptr [rax + 0x30]
062A2E3E: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A2E45: 0fb780a6010000 movzx eax, word ptr [rax + 0x1a6]
062A2E4C: 4885c9 test rcx, rcx
062A2E4F: 740a je 0x62a2e5b
062A2E51: 488b4908 mov rcx, qword ptr [rcx + 8]
062A2E55: 488b4928 mov rcx, qword ptr [rcx + 0x28]
062A2E59: eb14 jmp 0x62a2e6f
062A2E5B: 488b8dc8feffff mov rcx, qword ptr [rbp - 0x138]
062A2E62: 488b4910 mov rcx, qword ptr [rcx + 0x10]
062A2E66: 4885c9 test rcx, rcx
062A2E69: 0f8469080000 je 0x62a36d8
062A2E6F: 4885c0 test rax, rax
062A2E72: 743c je 0x62a2eb0
062A2E74: 4189c6 mov r14d, eax
062A2E77: 41c1ee02 shr r14d, 2
062A2E7B: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A2E80: 742e je 0x62a2eb0
062A2E82: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A2E87: 2403 and al, 3
062A2E89: b901000000 mov ecx, 1
062A2E8E: 4c89e7 mov rdi, r12
062A2E91: 4c89f6 mov rsi, r14
062A2E94: 31d2 xor edx, edx
062A2E96: c4e2f9f7c1 shlx rax, rcx, rax
062A2E9B: 4909442420 or qword ptr [r12 + 0x20], rax
062A2EA0: e82bb268fa call 0x92e0d0
062A2EA5: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A2EB0: 4c8badc8feffff mov r13, qword ptr [rbp - 0x138]
062A2EB7: 440fb685c6feffff movzx r8d, byte ptr [rbp - 0x13a]
062A2EBF: 488bbdd0feffff mov rdi, qword ptr [rbp - 0x130]
062A2EC6: 488b8d98feffff mov rcx, qword ptr [rbp - 0x168]
062A2ECD: 4c8b4d10 mov r9, qword ptr [rbp + 0x10]
062A2ED1: 4c89e6 mov rsi, r12
062A2ED4: 498b5518 mov rdx, qword ptr [r13 + 0x18]
062A2ED8: 4183c005 add r8d, 5
062A2EDC: 6a00 push 0
062A2EDE: 6a02 push 2
062A2EE0: e89bdaffff call 0x62a0980
062A2EE5: 4883c410 add rsp, 0x10
062A2EE9: 48899d68feffff mov qword ptr [rbp - 0x198], rbx
062A2EF0: 399d78feffff cmp dword ptr [rbp - 0x188], ebx
062A2EF6: 0f8d0b040000 jge 0x62a3307
062A2EFC: 498b5d30 mov rbx, qword ptr [r13 + 0x30]
062A2F00: 4885db test rbx, rbx
062A2F03: 7504 jne 0x62a2f09
062A2F05: 498b5d00 mov rbx, qword ptr [r13]
062A2F09: 4585ff test r15d, r15d
062A2F0C: b819000000 mov eax, 0x19
062A2F11: b90f000000 mov ecx, 0xf
062A2F16: 0f44c8 cmove ecx, eax
062A2F19: 8b8568feffff mov eax, dword ptr [rbp - 0x198]
062A2F1F: 4531f6 xor r14d, r14d
062A2F22: 898d00feffff mov dword ptr [rbp - 0x200], ecx
062A2F28: 488b8d78feffff mov rcx, qword ptr [rbp - 0x188]
062A2F2F: 488985f0fdffff mov qword ptr [rbp - 0x210], rax
062A2F36: 48898d80feffff mov qword ptr [rbp - 0x180], rcx
062A2F3D: 488b5308 mov rdx, qword ptr [rbx + 8]
062A2F41: 4989dd mov r13, rbx
062A2F44: 4885d2 test rdx, rdx
062A2F47: 743b je 0x62a2f84
062A2F49: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062A2F4D: ffc8 dec eax
062A2F4F: 663b05fa8c5108 cmp ax, word ptr [rip + 0x8518cfa]
062A2F56: 732c jae 0x62a2f84
062A2F58: 418b4d1c mov ecx, dword ptr [r13 + 0x1c]
062A2F5C: 418b4518 mov eax, dword ptr [r13 + 0x18]
062A2F60: 4c89e7 mov rdi, r12
062A2F63: 41b883000000 mov r8d, 0x83
062A2F69: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062A2F72: 31f6 xor esi, esi
062A2F74: 48c1e120 shl rcx, 0x20
062A2F78: 4809c1 or rcx, rax
062A2F7B: e810c9f9f9 call 0x23f890
062A2F80: 498b5508 mov rdx, qword ptr [r13 + 8]
062A2F84: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A2F8B: 4c89b560feffff mov qword ptr [rbp - 0x1a0], r14
062A2F92: 0fb780a6010000 movzx eax, word ptr [rax + 0x1a6]
062A2F99: 4885c0 test rax, rax
062A2F9C: 7440 je 0x62a2fde
062A2F9E: 488b4a28 mov rcx, qword ptr [rdx + 0x28]
062A2FA2: 4189c6 mov r14d, eax
062A2FA5: 41c1ee02 shr r14d, 2
062A2FA9: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A2FAE: 742e je 0x62a2fde
062A2FB0: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A2FB5: 2403 and al, 3
062A2FB7: b901000000 mov ecx, 1
062A2FBC: 4c89e7 mov rdi, r12
062A2FBF: 4c89f6 mov rsi, r14
062A2FC2: 31d2 xor edx, edx
062A2FC4: c4e2f9f7c1 shlx rax, rcx, rax
062A2FC9: 4909442420 or qword ptr [r12 + 0x20], rax
062A2FCE: e8fdb068fa call 0x92e0d0
062A2FD3: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A2FDE: 80bda0feffff00 cmp byte ptr [rbp - 0x160], 0
062A2FE5: 0f8485010000 je 0x62a3170
062A2FEB: 488b85b8feffff mov rax, qword ptr [rbp - 0x148]
062A2FF2: 488b8d80feffff mov rcx, qword ptr [rbp - 0x180]
062A2FF9: 488b44c878 mov rax, qword ptr [rax + rcx*8 + 0x78]
062A2FFE: 488b5008 mov rdx, qword ptr [rax + 8]
062A3002: 4885d2 test rdx, rdx
062A3005: 744c je 0x62a3053
062A3007: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062A300B: ffc9 dec ecx
062A300D: 663b0d3c8c5108 cmp cx, word ptr [rip + 0x8518c3c]
062A3014: 733d jae 0x62a3053
062A3016: 0fb74816 movzx ecx, word ptr [rax + 0x16]
062A301A: 8b7012 mov esi, dword ptr [rax + 0x12]
062A301D: 4c89e7 mov rdi, r12
062A3020: 41b885000000 mov r8d, 0x85
062A3026: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062A302F: 48c1e120 shl rcx, 0x20
062A3033: 4809f1 or rcx, rsi
062A3036: be01000000 mov esi, 1
062A303B: e850c8f9f9 call 0x23f890
062A3040: 488b85b8feffff mov rax, qword ptr [rbp - 0x148]
062A3047: 488b8d80feffff mov rcx, qword ptr [rbp - 0x180]
062A304E: 488b44c878 mov rax, qword ptr [rax + rcx*8 + 0x78]
062A3053: 488b8dd0feffff mov rcx, qword ptr [rbp - 0x130]
062A305A: 0fb789ae010000 movzx ecx, word ptr [rcx + 0x1ae]
062A3061: 4885c9 test rcx, rcx
062A3064: 7429 je 0x62a308f
062A3066: 89ca mov edx, ecx
062A3068: c1ea02 shr edx, 2
062A306B: 493984d4c0390000 cmp qword ptr [r12 + rdx*8 + 0x39c0], rax
062A3073: 741a je 0x62a308f
062A3075: 498984d4c0390000 mov qword ptr [r12 + rdx*8 + 0x39c0], rax
062A307D: 80e103 and cl, 3
062A3080: b810000000 mov eax, 0x10
062A3085: c4e2f1f7c0 shlx rax, rax, rcx
062A308A: 4909442420 or qword ptr [r12 + 0x20], rax
062A308F: 4883bd80feffff00 cmp qword ptr [rbp - 0x180], 0
062A3097: 0f84d3000000 je 0x62a3170
062A309D: 488b85b8feffff mov rax, qword ptr [rbp - 0x148]
062A30A4: 488b8d80feffff mov rcx, qword ptr [rbp - 0x180]
062A30AB: 488b44c848 mov rax, qword ptr [rax + rcx*8 + 0x48]
062A30B0: 488b5008 mov rdx, qword ptr [rax + 8]
062A30B4: 4885d2 test rdx, rdx
062A30B7: 7463 je 0x62a311c
062A30B9: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062A30BD: ffc9 dec ecx
062A30BF: 663b0d8a8b5108 cmp cx, word ptr [rip + 0x8518b8a]
062A30C6: 7354 jae 0x62a311c
062A30C8: 8b481c mov ecx, dword ptr [rax + 0x1c]
062A30CB: 8b7018 mov esi, dword ptr [rax + 0x18]
062A30CE: 4c89e7 mov rdi, r12
062A30D1: 41b883000000 mov r8d, 0x83
062A30D7: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062A30E0: 48c1e120 shl rcx, 0x20
062A30E4: 4809f1 or rcx, rsi
062A30E7: 31f6 xor esi, esi
062A30E9: e8a2c7f9f9 call 0x23f890
062A30EE: 488b85b8feffff mov rax, qword ptr [rbp - 0x148]
062A30F5: 488b8d80feffff mov rcx, qword ptr [rbp - 0x180]
062A30FC: 488b44c848 mov rax, qword ptr [rax + rcx*8 + 0x48]
062A3101: 488b8dd0feffff mov rcx, qword ptr [rbp - 0x130]
062A3108: 488b5008 mov rdx, qword ptr [rax + 8]
062A310C: 0fb781ac010000 movzx eax, word ptr [rcx + 0x1ac]
062A3113: 4885d2 test rdx, rdx
062A3116: 7512 jne 0x62a312a
062A3118: 31c9 xor ecx, ecx
062A311A: eb12 jmp 0x62a312e
062A311C: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A3123: 0fb780ac010000 movzx eax, word ptr [rax + 0x1ac]
062A312A: 488b4a28 mov rcx, qword ptr [rdx + 0x28]
062A312E: 6685c0 test ax, ax
062A3131: 743d je 0x62a3170
062A3133: 440fb7f0 movzx r14d, ax
062A3137: 41c1ee02 shr r14d, 2
062A313B: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A3140: 742e je 0x62a3170
062A3142: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A3147: 2403 and al, 3
062A3149: b901000000 mov ecx, 1
062A314E: 4c89e7 mov rdi, r12
062A3151: 4c89f6 mov rsi, r14
062A3154: 31d2 xor edx, edx
062A3156: c4e2f9f7c1 shlx rax, rcx, rax
062A315B: 4909442420 or qword ptr [r12 + 0x20], rax
062A3160: e86baf68fa call 0x92e0d0
062A3165: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A3170: 498b7d08 mov rdi, qword ptr [r13 + 8]
062A3174: 410fb64d12 movzx ecx, byte ptr [r13 + 0x12]
062A3179: ba01040000 mov edx, 0x401
062A317E: 488b85b8feffff mov rax, qword ptr [rbp - 0x148]
062A3185: 488bb580feffff mov rsi, qword ptr [rbp - 0x180]
062A318C: c5f8289580fdffff vmovaps xmm2, xmmword ptr [rbp - 0x280]
062A3194: c5f96e4738 vmovd xmm0, dword ptr [rdi + 0x38]
062A3199: c4e268f7c9 bextr ecx, ecx, edx
062A319E: 488b1cf0 mov rbx, qword ptr [rax + rsi*8]
062A31A2: 488b8568feffff mov rax, qword ptr [rbp - 0x198]
062A31A9: c5f96ec9 vmovd xmm1, ecx
062A31AD: c5f9d1c1 vpsrlw xmm0, xmm0, xmm1
062A31B1: c4e2793e85d0fdffff vpmaxuw xmm0, xmm0, xmmword ptr [rbp - 0x230]
062A31BA: c4e279180de5879d03 vbroadcastss xmm1, dword ptr [rip + 0x39d87e5]
062A31C3: c4e27933c0 vpmovzxwd xmm0, xmm0
062A31C8: c5f85bc0 vcvtdq2ps xmm0, xmm0
062A31CC: c5f05ec0 vdivps xmm0, xmm1, xmm0
062A31D0: c5fa108d90feffff vmovss xmm1, dword ptr [rbp - 0x170]
062A31D8: c5f8134580 vmovlps qword ptr [rbp - 0x80], xmm0
062A31DD: 897588 mov dword ptr [rbp - 0x78], esi
062A31E0: c7458c05000000 mov dword ptr [rbp - 0x74], 5
062A31E7: 894590 mov dword ptr [rbp - 0x70], eax
062A31EA: c5fa114d94 vmovss dword ptr [rbp - 0x6c], xmm1
062A31EF: c5f8288d90fdffff vmovaps xmm1, xmmword ptr [rbp - 0x270]
062A31F7: c5f8115598 vmovups xmmword ptr [rbp - 0x68], xmm2
062A31FC: 8b8538feffff mov eax, dword ptr [rbp - 0x1c8]
062A3202: c5f82895a0fdffff vmovaps xmm2, xmmword ptr [rbp - 0x260]
062A320A: c5f8134da8 vmovlps qword ptr [rbp - 0x58], xmm1
062A320F: c5fa108d3cfeffff vmovss xmm1, dword ptr [rbp - 0x1c4]
062A3217: 8945b0 mov dword ptr [rbp - 0x50], eax
062A321A: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A3221: c5f81355b4 vmovlps qword ptr [rbp - 0x4c], xmm2
062A3226: c5fa114dbc vmovss dword ptr [rbp - 0x44], xmm1
062A322B: 0fb7b0b4010000 movzx esi, word ptr [rax + 0x1b4]
062A3232: 4885f6 test rsi, rsi
062A3235: 7431 je 0x62a3268
062A3237: 4189f6 mov r14d, esi
062A323A: b940000000 mov ecx, 0x40
062A323F: 4c89e7 mov rdi, r12
062A3242: 488d5580 lea rdx, [rbp - 0x80]
062A3246: 41c1ee02 shr r14d, 2
062A324A: e8d1d2def9 call 0x90520
062A324F: 4c89e7 mov rdi, r12
062A3252: 4c89f6 mov rsi, r14
062A3255: 4889c2 mov rdx, rax
062A3258: e873d668fa call 0x9308d0
062A325D: 6643c78474807000000000 mov word ptr [r12 + r14*2 + 0x7080], 0
062A3268: 80bda0feffff00 cmp byte ptr [rbp - 0x160], 0
062A326F: 8b8500feffff mov eax, dword ptr [rbp - 0x200]
062A3275: 4c8badc8feffff mov r13, qword ptr [rbp - 0x138]
062A327C: 4c8b4d10 mov r9, qword ptr [rbp + 0x10]
062A3280: 4c8bb560feffff mov r14, qword ptr [rbp - 0x1a0]
062A3287: 7424 je 0x62a32ad
062A3289: 83bd94feffff00 cmp dword ptr [rbp - 0x16c], 0
062A3290: 8b8500feffff mov eax, dword ptr [rbp - 0x200]
062A3296: 7415 je 0x62a32ad
062A3298: 83bd94feffff04 cmp dword ptr [rbp - 0x16c], 4
062A329F: 7507 jne 0x62a32a8
062A32A1: b811000000 mov eax, 0x11
062A32A6: eb05 jmp 0x62a32ad
062A32A8: b810000000 mov eax, 0x10
062A32AD: f685c6feffff01 test byte ptr [rbp - 0x13a], 1
062A32B4: 4189c0 mov r8d, eax
062A32B7: b912000000 mov ecx, 0x12
062A32BC: 488bbdd0feffff mov rdi, qword ptr [rbp - 0x130]
062A32C3: 4c89e6 mov rsi, r12
062A32C6: 4889da mov rdx, rbx
062A32C9: 440f45c1 cmovne r8d, ecx
062A32CD: 488b8d98feffff mov rcx, qword ptr [rbp - 0x168]
062A32D4: 4983ee01 sub r14, 1
062A32D8: 440f43c0 cmovae r8d, eax
062A32DC: 6a00 push 0
062A32DE: 6a02 push 2
062A32E0: e89bd6ffff call 0x62a0980
062A32E5: 4883c410 add rsp, 0x10
062A32E9: 488b8d80feffff mov rcx, qword ptr [rbp - 0x180]
062A32F0: 48ffc1 inc rcx
062A32F3: 48898d80feffff mov qword ptr [rbp - 0x180], rcx
062A32FA: 48398df0fdffff cmp qword ptr [rbp - 0x210], rcx
062A3301: 0f8536fcffff jne 0x62a2f3d
062A3307: 4883bd70feffff00 cmp qword ptr [rbp - 0x190], 0
062A330F: 741a je 0x62a332b
062A3311: 4585ff test r15d, r15d
062A3314: 7444 je 0x62a335a
062A3316: 83bd94feffff04 cmp dword ptr [rbp - 0x16c], 4
062A331D: 754c jne 0x62a336b
062A331F: 0fb685a0feffff movzx eax, byte ptr [rbp - 0x160]
062A3326: 83c017 add eax, 0x17
062A3329: eb4a jmp 0x62a3375
062A332B: 4585ff test r15d, r15d
062A332E: b81a000000 mov eax, 0x1a
062A3333: b913000000 mov ecx, 0x13
062A3338: be1b000000 mov esi, 0x1b
062A333D: ba14000000 mov edx, 0x14
062A3342: 0f44c8 cmove ecx, eax
062A3345: 0f44d6 cmove edx, esi
062A3348: f685dffeffff01 test byte ptr [rbp - 0x121], 1
062A334F: 0f44d1 cmove edx, ecx
062A3352: 899570feffff mov dword ptr [rbp - 0x190], edx
062A3358: eb21 jmp 0x62a337b
062A335A: 31c0 xor eax, eax
062A335C: 83bd94feffff04 cmp dword ptr [rbp - 0x16c], 4
062A3363: 0f94c0 sete al
062A3366: 83c81c or eax, 0x1c
062A3369: eb0a jmp 0x62a3375
062A336B: 0fb685a0feffff movzx eax, byte ptr [rbp - 0x160]
062A3372: 83c015 add eax, 0x15
062A3375: 898570feffff mov dword ptr [rbp - 0x190], eax
062A337B: 488b8d78feffff mov rcx, qword ptr [rbp - 0x188]
062A3382: 488b9568feffff mov rdx, qword ptr [rbp - 0x198]
062A3389: 0fb705385e4c08 movzx eax, word ptr [rip + 0x84c5e38]
062A3390: 664139842428220100 cmp word ptr [r12 + 0x12228], ax
062A3399: 7412 je 0x62a33ad
062A339B: 664189842428220100 mov word ptr [r12 + 0x12228], ax
062A33A4: 41808c24b223010020 or byte ptr [r12 + 0x123b2], 0x20
062A33AD: 39d1 cmp ecx, edx
062A33AF: 0f8df3020000 jge 0x62a36a8
062A33B5: 8b85a0feffff mov eax, dword ptr [rbp - 0x160]
062A33BB: 4c8d7101 lea r14, [rcx + 1]
062A33BF: 89d3 mov ebx, edx
062A33C1: 4c89b580feffff mov qword ptr [rbp - 0x180], r14
062A33C8: 3401 xor al, 1
062A33CA: 8985a0feffff mov dword ptr [rbp - 0x160], eax
062A33D0: 4139de cmp r14d, ebx
062A33D3: 4189df mov r15d, ebx
062A33D6: 0f94c0 sete al
062A33D9: 0a85a0feffff or al, byte ptr [rbp - 0x160]
062A33DF: 0f85c5000000 jne 0x62a34aa
062A33E5: 488b85b8feffff mov rax, qword ptr [rbp - 0x148]
062A33EC: 488b44d840 mov rax, qword ptr [rax + rbx*8 + 0x40]
062A33F1: 488b5008 mov rdx, qword ptr [rax + 8]
062A33F5: 4885d2 test rdx, rdx
062A33F8: 745c je 0x62a3456
062A33FA: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062A33FE: ffc9 dec ecx
062A3400: 663b0d49885108 cmp cx, word ptr [rip + 0x8518849]
062A3407: 734d jae 0x62a3456
062A3409: 8b481c mov ecx, dword ptr [rax + 0x1c]
062A340C: 8b7018 mov esi, dword ptr [rax + 0x18]
062A340F: 4c89e7 mov rdi, r12
062A3412: 41b883000000 mov r8d, 0x83
062A3418: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062A3421: 48c1e120 shl rcx, 0x20
062A3425: 4809f1 or rcx, rsi
062A3428: 31f6 xor esi, esi
062A342A: e861c4f9f9 call 0x23f890
062A342F: 488b85b8feffff mov rax, qword ptr [rbp - 0x148]
062A3436: 488b8dd0feffff mov rcx, qword ptr [rbp - 0x130]
062A343D: 488b44d840 mov rax, qword ptr [rax + rbx*8 + 0x40]
062A3442: 488b5008 mov rdx, qword ptr [rax + 8]
062A3446: 0fb781ac010000 movzx eax, word ptr [rcx + 0x1ac]
062A344D: 4885d2 test rdx, rdx
062A3450: 7512 jne 0x62a3464
062A3452: 31c9 xor ecx, ecx
062A3454: eb12 jmp 0x62a3468
062A3456: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A345D: 0fb780ac010000 movzx eax, word ptr [rax + 0x1ac]
062A3464: 488b4a28 mov rcx, qword ptr [rdx + 0x28]
062A3468: 6685c0 test ax, ax
062A346B: 743d je 0x62a34aa
062A346D: 440fb7f0 movzx r14d, ax
062A3471: 41c1ee02 shr r14d, 2
062A3475: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A347A: 742e je 0x62a34aa
062A347C: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A3481: 2403 and al, 3
062A3483: b901000000 mov ecx, 1
062A3488: 4c89e7 mov rdi, r12
062A348B: 4c89f6 mov rsi, r14
062A348E: 31d2 xor edx, edx
062A3490: c4e2f9f7c1 shlx rax, rcx, rax
062A3495: 4909442420 or qword ptr [r12 + 0x20], rax
062A349A: e831ac68fa call 0x92e0d0
062A349F: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A34AA: 488b85b8feffff mov rax, qword ptr [rbp - 0x148]
062A34B1: 4c8b6cd8f8 mov r13, qword ptr [rax + rbx*8 - 8]
062A34B6: 4439bd80feffff cmp dword ptr [rbp - 0x180], r15d
062A34BD: 751a jne 0x62a34d9
062A34BF: 80bd10feffff00 cmp byte ptr [rbp - 0x1f0], 0
062A34C6: 0f84b0010000 je 0x62a367c
062A34CC: 488b85c8feffff mov rax, qword ptr [rbp - 0x138]
062A34D3: 488b4018 mov rax, qword ptr [rax + 0x18]
062A34D7: eb05 jmp 0x62a34de
062A34D9: 488b44d8f0 mov rax, qword ptr [rax + rbx*8 - 0x10]
062A34DE: 498b5508 mov rdx, qword ptr [r13 + 8]
062A34E2: 48898560feffff mov qword ptr [rbp - 0x1a0], rax
062A34E9: 4885d2 test rdx, rdx
062A34EC: 743b je 0x62a3529
062A34EE: 0fb74212 movzx eax, word ptr [rdx + 0x12]
062A34F2: ffc8 dec eax
062A34F4: 663b0555875108 cmp ax, word ptr [rip + 0x8518755]
062A34FB: 732c jae 0x62a3529
062A34FD: 418b4d1c mov ecx, dword ptr [r13 + 0x1c]
062A3501: 418b4518 mov eax, dword ptr [r13 + 0x18]
062A3505: 4c89e7 mov rdi, r12
062A3508: 41b883000000 mov r8d, 0x83
062A350E: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
062A3517: 31f6 xor esi, esi
062A3519: 48c1e120 shl rcx, 0x20
062A351D: 4809c1 or rcx, rax
062A3520: e86bc3f9f9 call 0x23f890
062A3525: 498b5508 mov rdx, qword ptr [r13 + 8]
062A3529: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A3530: 0fb780a6010000 movzx eax, word ptr [rax + 0x1a6]
062A3537: 4885c0 test rax, rax
062A353A: 7444 je 0x62a3580
062A353C: 488b4a28 mov rcx, qword ptr [rdx + 0x28]
062A3540: 4189c6 mov r14d, eax
062A3543: 41c1ee02 shr r14d, 2
062A3547: 4b394cf440 cmp qword ptr [r12 + r14*8 + 0x40], rcx
062A354C: 7432 je 0x62a3580
062A354E: 4b894cf440 mov qword ptr [r12 + r14*8 + 0x40], rcx
062A3553: 2403 and al, 3
062A3555: b901000000 mov ecx, 1
062A355A: 4c89e7 mov rdi, r12
062A355D: 4c89f6 mov rsi, r14
062A3560: 31d2 xor edx, edx
062A3562: c4e2f9f7c1 shlx rax, rcx, rax
062A3567: 4909442420 or qword ptr [r12 + 0x20], rax
062A356C: e85fab68fa call 0x92e0d0
062A3571: 6643c78474006200000000 mov word ptr [r12 + r14*2 + 0x6200], 0
062A357C: 498b5508 mov rdx, qword ptr [r13 + 8]
062A3580: c5f96e4238 vmovd xmm0, dword ptr [rdx + 0x38]
062A3585: 410fb64512 movzx eax, byte ptr [r13 + 0x12]
062A358A: b901040000 mov ecx, 0x401
062A358F: 48ffcb dec rbx
062A3592: c4e270f7c0 bextr eax, eax, ecx
062A3597: c5f96ec8 vmovd xmm1, eax
062A359B: 488b8568feffff mov rax, qword ptr [rbp - 0x198]
062A35A2: c5f9d1c1 vpsrlw xmm0, xmm0, xmm1
062A35A6: c4e2793e85d0fdffff vpmaxuw xmm0, xmm0, xmmword ptr [rbp - 0x230]
062A35AF: c4e279180d246d9d03 vbroadcastss xmm1, dword ptr [rip + 0x39d6d24]
062A35B8: c4e27933c0 vpmovzxwd xmm0, xmm0
062A35BD: c5f85bc0 vcvtdq2ps xmm0, xmm0
062A35C1: c5f05ec0 vdivps xmm0, xmm1, xmm0
062A35C5: c5fa108d90feffff vmovss xmm1, dword ptr [rbp - 0x170]
062A35CD: c5f8134580 vmovlps qword ptr [rbp - 0x80], xmm0
062A35D2: 895d88 mov dword ptr [rbp - 0x78], ebx
062A35D5: c7458c05000000 mov dword ptr [rbp - 0x74], 5
062A35DC: 894590 mov dword ptr [rbp - 0x70], eax
062A35DF: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
062A35E6: c5fa114d94 vmovss dword ptr [rbp - 0x6c], xmm1
062A35EB: 0fb7b0b4010000 movzx esi, word ptr [rax + 0x1b4]
062A35F2: 4885f6 test rsi, rsi
062A35F5: 7431 je 0x62a3628
062A35F7: 4189f6 mov r14d, esi
062A35FA: b940000000 mov ecx, 0x40
062A35FF: 4c89e7 mov rdi, r12
062A3602: 488d5580 lea rdx, [rbp - 0x80]
062A3606: 41c1ee02 shr r14d, 2
062A360A: e811cfdef9 call 0x90520
062A360F: 4c89e7 mov rdi, r12
062A3612: 4c89f6 mov rsi, r14
062A3615: 4889c2 mov rdx, rax
062A3618: e8b3d268fa call 0x9308d0
062A361D: 6643c78474807000000000 mov word ptr [r12 + r14*2 + 0x7080], 0
062A3628: 4c8bb580feffff mov r14, qword ptr [rbp - 0x180]
062A362F: 488bbdd0feffff mov rdi, qword ptr [rbp - 0x130]
062A3636: 488b9560feffff mov rdx, qword ptr [rbp - 0x1a0]
062A363D: 488b8d98feffff mov rcx, qword ptr [rbp - 0x168]
062A3644: 448b8570feffff mov r8d, dword ptr [rbp - 0x190]
062A364B: 4c8b4d10 mov r9, qword ptr [rbp + 0x10]
062A364F: 31c0 xor eax, eax
062A3651: 4c89e6 mov rsi, r12
062A3654: 4539fe cmp r14d, r15d
062A3657: 0f94c0 sete al
062A365A: 50 push rax
062A365B: 6a00 push 0
062A365D: e81ed3ffff call 0x62a0980
062A3662: 4883c410 add rsp, 0x10
062A3666: 4c8badc8feffff mov r13, qword ptr [rbp - 0x138]
062A366D: 483b9d78feffff cmp rbx, qword ptr [rbp - 0x188]
062A3674: 0f8f56fdffff jg 0x62a33d0
062A367A: eb23 jmp 0x62a369f
062A367C: 488b85c8feffff mov rax, qword ptr [rbp - 0x138]
062A3683: 488b4030 mov rax, qword ptr [rax + 0x30]
062A3687: 4885c0 test rax, rax
062A368A: 0f854efeffff jne 0x62a34de
062A3690: 488b85c8feffff mov rax, qword ptr [rbp - 0x138]
062A3697: 488b00 mov rax, qword ptr [rax]
062A369A: e93ffeffff jmp 0x62a34de
062A369F: 410fb7842428220100 movzx eax, word ptr [r12 + 0x12228]
062A36A8: 0fb70d415d4c08 movzx ecx, word ptr [rip + 0x84c5d41]
062A36AF: 6639c8 cmp ax, cx
062A36B2: 7412 je 0x62a36c6
062A36B4: 6641898c2428220100 mov word ptr [r12 + 0x12228], cx
062A36BD: 41808c24b223010020 or byte ptr [r12 + 0x123b2], 0x20
062A36C6: 80bd10feffff00 cmp byte ptr [rbp - 0x1f0], 0
062A36CD: 0f85f3f3ffff jne 0x62a2ac6
062A36D3: e91ef4ffff jmp 0x62a2af6
062A36D8: 488b8dc8feffff mov rcx, qword ptr [rbp - 0x138]
062A36DF: 488b09 mov rcx, qword ptr [rcx]
062A36E2: e96af7ffff jmp 0x62a2e51
062A36E7: e81453cc02 call 0x8f68a00
062A36EC: 0f0b ud2
062A36EE: e80dc9d5f9 call 0
062A36F3: 64488b042500000000 mov rax, qword ptr fs:[0]
062A36FC: f68010ffffff06 test byte ptr [rax - 0xf0], 6
062A3703: 0f8521e6ffff jne 0x62a1d2a
062A3709: e8f2c8d5f9 call 0
062A370E: 64488b042500000000 mov rax, qword ptr fs:[0]
062A3717: 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
062A371D: e9ffe5ffff jmp 0x62a1d21
062A3722: 488b0dbf674c08 mov rcx, qword ptr [rip + 0x84c67bf]
062A3729: e99ce8ffff jmp 0x62a1fca
