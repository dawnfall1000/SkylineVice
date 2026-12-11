029A0F70: 55 push rbp
029A0F71: 4889e5 mov rbp, rsp
029A0F74: 4156 push r14
029A0F76: 53 push rbx
029A0F77: 4883ec40 sub rsp, 0x40
029A0F7B: 488b1d2690a407 mov rbx, qword ptr [rip + 0x7a49026]
029A0F82: 488b03 mov rax, qword ptr [rbx]
029A0F85: 488945e8 mov qword ptr [rbp - 0x18], rax
029A0F89: e8d2bc2fff call 0x1c9cc60
029A0F8E: c5f810058ae04707 vmovups xmm0, xmmword ptr [rip + 0x747e08a]
029A0F96: 488d75c6 lea rsi, [rbp - 0x3a]
029A0F9A: 48b90c0e1c1edb23e0af movabs rcx, 0xafe023db1e1c0e0c
029A0FA4: 31d2 xor edx, edx
029A0FA6: c5f81146ea vmovups xmmword ptr [rsi - 0x16], xmm0
029A0FAB: 48894ef7 mov qword ptr [rsi - 9], rcx
029A0FAF: b165 mov cl, 0x65
029A0FB1: c646ff01 mov byte ptr [rsi - 1], 1
029A0FB5: 408a7c15b0 mov dil, byte ptr [rbp + rdx - 0x50]
029A0FBA: 4000cf add dil, cl
029A0FBD: fec9 dec cl
029A0FBF: 40887c15c6 mov byte ptr [rbp + rdx - 0x3a], dil
029A0FC4: 48ffc2 inc rdx
029A0FC7: 4883fa15 cmp rdx, 0x15
029A0FCB: 75e8 jne 0x29a0fb5
029A0FCD: 4889c7 mov rdi, rax
029A0FD0: e8db8707ff call 0x1a197b0
029A0FD5: b816000000 mov eax, 0x16
029A0FDA: c64405b000 mov byte ptr [rbp + rax - 0x50], 0
029A0FDF: 48ffc0 inc rax
029A0FE2: 4883f82b cmp rax, 0x2b
029A0FE6: 75f2 jne 0x29a0fda
029A0FE8: 488d3d00a22b07 lea rdi, [rip + 0x72ba200]
029A0FEF: 31f6 xor esi, esi
029A0FF1: e8ca7ffa00 call 0x3948fc0
029A0FF6: 488905db0e5309 mov qword ptr [rip + 0x9530edb], rax
029A0FFD: e85ebc2fff call 0x1c9cc60
029A1002: ff88000c0000 dec dword ptr [rax + 0xc00]
029A1008: 488b0dc90e5309 mov rcx, qword ptr [rip + 0x9530ec9]
029A100F: 0fb781f80c0000 movzx eax, word ptr [rcx + 0xcf8]
029A1016: 4885c0 test rax, rax
029A1019: 0f84de030000 je 0x29a13fd
029A101F: 488b89800c0000 mov rcx, qword ptr [rcx + 0xc80]
029A1026: 31d2 xor edx, edx
029A1028: 813c91ad2fad3c cmp dword ptr [rcx + rdx*4], 0x3cad2fad
029A102F: 740a je 0x29a103b
029A1031: 48ffc2 inc rdx
029A1034: 4839d0 cmp rax, rdx
029A1037: 75ef jne 0x29a1028
029A1039: b2ff mov dl, 0xff
029A103B: 8815b70e5309 mov byte ptr [rip + 0x9530eb7], dl
029A1041: 31d2 xor edx, edx
029A1043: 813c9134958d4d cmp dword ptr [rcx + rdx*4], 0x4d8d9534
029A104A: 740a je 0x29a1056
029A104C: 48ffc2 inc rdx
029A104F: 4839d0 cmp rax, rdx
029A1052: 75ef jne 0x29a1043
029A1054: b2ff mov dl, 0xff
029A1056: 88159d0e5309 mov byte ptr [rip + 0x9530e9d], dl
029A105C: 4885c0 test rax, rax
029A105F: 0f84a1030000 je 0x29a1406
029A1065: 31d2 xor edx, edx
029A1067: 813c9112550dac cmp dword ptr [rcx + rdx*4], 0xac0d5512
029A106E: 740a je 0x29a107a
029A1070: 48ffc2 inc rdx
029A1073: 4839d0 cmp rax, rdx
029A1076: 75ef jne 0x29a1067
029A1078: b2ff mov dl, 0xff
029A107A: 88157a0e5309 mov byte ptr [rip + 0x9530e7a], dl
029A1080: 4885c0 test rax, rax
029A1083: 0f84ac030000 je 0x29a1435
029A1089: 31d2 xor edx, edx
029A108B: 813c91ab8d1ade cmp dword ptr [rcx + rdx*4], 0xde1a8dab
029A1092: 740a je 0x29a109e
029A1094: 48ffc2 inc rdx
029A1097: 4839d0 cmp rax, rdx
029A109A: 75ef jne 0x29a108b
029A109C: b2ff mov dl, 0xff
029A109E: 8815570e5309 mov byte ptr [rip + 0x9530e57], dl
029A10A4: 4885c0 test rax, rax
029A10A7: 0f8462030000 je 0x29a140f
029A10AD: 31d2 xor edx, edx
029A10AF: 813c91201087fc cmp dword ptr [rcx + rdx*4], 0xfc871020
029A10B6: 740a je 0x29a10c2
029A10B8: 48ffc2 inc rdx
029A10BB: 4839d0 cmp rax, rdx
029A10BE: 75ef jne 0x29a10af
029A10C0: b2ff mov dl, 0xff
029A10C2: 8815340e5309 mov byte ptr [rip + 0x9530e34], dl
029A10C8: 4885c0 test rax, rax
029A10CB: 0f846d030000 je 0x29a143e
029A10D1: 31d2 xor edx, edx
029A10D3: 813c91ea17af44 cmp dword ptr [rcx + rdx*4], 0x44af17ea
029A10DA: 740a je 0x29a10e6
029A10DC: 48ffc2 inc rdx
029A10DF: 4839d0 cmp rax, rdx
029A10E2: 75ef jne 0x29a10d3
029A10E4: b2ff mov dl, 0xff
029A10E6: 8815110e5309 mov byte ptr [rip + 0x9530e11], dl
029A10EC: 4885c0 test rax, rax
029A10EF: 0f8423030000 je 0x29a1418
029A10F5: 31d2 xor edx, edx
029A10F7: 813c91eaba5c3c cmp dword ptr [rcx + rdx*4], 0x3c5cbaea
029A10FE: 740a je 0x29a110a
029A1100: 48ffc2 inc rdx
029A1103: 4839d0 cmp rax, rdx
029A1106: 75ef jne 0x29a10f7
029A1108: b2ff mov dl, 0xff
029A110A: 8815ee0d5309 mov byte ptr [rip + 0x9530dee], dl
029A1110: 4885c0 test rax, rax
029A1113: 0f842e030000 je 0x29a1447
029A1119: 31d2 xor edx, edx
029A111B: 813c912bdbea11 cmp dword ptr [rcx + rdx*4], 0x11eadb2b
029A1122: 740a je 0x29a112e
029A1124: 48ffc2 inc rdx
029A1127: 4839d0 cmp rax, rdx
029A112A: 75ef jne 0x29a111b
029A112C: b2ff mov dl, 0xff
029A112E: 8815cb0d5309 mov byte ptr [rip + 0x9530dcb], dl
029A1134: 4885c0 test rax, rax
029A1137: 0f84e4020000 je 0x29a1421
029A113D: 31d2 xor edx, edx
029A113F: 813c9182e615c0 cmp dword ptr [rcx + rdx*4], 0xc015e682
029A1146: 740a je 0x29a1152
029A1148: 48ffc2 inc rdx
029A114B: 4839d0 cmp rax, rdx
029A114E: 75ef jne 0x29a113f
029A1150: b2ff mov dl, 0xff
029A1152: 8815a80d5309 mov byte ptr [rip + 0x9530da8], dl
029A1158: 4885c0 test rax, rax
029A115B: 0f84ef020000 je 0x29a1450
029A1161: 31d2 xor edx, edx
029A1163: 813c91f56ad4b4 cmp dword ptr [rcx + rdx*4], 0xb4d46af5
029A116A: 740a je 0x29a1176
029A116C: 48ffc2 inc rdx
029A116F: 4839d0 cmp rax, rdx
029A1172: 75ef jne 0x29a1163
029A1174: b2ff mov dl, 0xff
029A1176: 8815850d5309 mov byte ptr [rip + 0x9530d85], dl
029A117C: 4885c0 test rax, rax
029A117F: 0f84a5020000 je 0x29a142a
029A1185: 31d2 xor edx, edx
029A1187: 813c917fe98fd5 cmp dword ptr [rcx + rdx*4], 0xd58fe97f
029A118E: 740a je 0x29a119a
029A1190: 48ffc2 inc rdx
029A1193: 4839d0 cmp rax, rdx
029A1196: 75ef jne 0x29a1187
029A1198: b2ff mov dl, 0xff
029A119A: 8815620d5309 mov byte ptr [rip + 0x9530d62], dl
029A11A0: 4885c0 test rax, rax
029A11A3: 0f84b0020000 je 0x29a1459
029A11A9: 31d2 xor edx, edx
029A11AB: 813c91c9dd78db cmp dword ptr [rcx + rdx*4], 0xdb78ddc9
029A11B2: 740a je 0x29a11be
029A11B4: 48ffc2 inc rdx
029A11B7: 4839d0 cmp rax, rdx
029A11BA: 75ef jne 0x29a11ab
029A11BC: b2ff mov dl, 0xff
029A11BE: 88153f0d5309 mov byte ptr [rip + 0x9530d3f], dl
029A11C4: b2ff mov dl, 0xff
029A11C6: 4885c0 test rax, rax
029A11C9: 7417 je 0x29a11e2
029A11CB: 31f6 xor esi, esi
029A11CD: 813cb1febf3743 cmp dword ptr [rcx + rsi*4], 0x4337bffe
029A11D4: 740a je 0x29a11e0
029A11D6: 48ffc6 inc rsi
029A11D9: 4839f0 cmp rax, rsi
029A11DC: 75ef jne 0x29a11cd
029A11DE: eb02 jmp 0x29a11e2
029A11E0: 89f2 mov edx, esi
029A11E2: bf5d53ea2a mov edi, 0x2aea535d
029A11E7: be03000000 mov esi, 3
029A11EC: 8815120d5309 mov byte ptr [rip + 0x9530d12], dl
029A11F2: e8e99bffff call 0x299ade0
029A11F7: bf24802421 mov edi, 0x21248024
029A11FC: be03000000 mov esi, 3
029A1201: 668905fe0c5309 mov word ptr [rip + 0x9530cfe], ax
029A1208: e8d39bffff call 0x299ade0
029A120D: bfd3a9b9c2 mov edi, 0xc2b9a9d3
029A1212: be03000000 mov esi, 3
029A1217: 668905ea0c5309 mov word ptr [rip + 0x9530cea], ax
029A121E: e8bd9bffff call 0x299ade0
029A1223: bf7604e12f mov edi, 0x2fe10476
029A1228: be03000000 mov esi, 3
029A122D: 668905d60c5309 mov word ptr [rip + 0x9530cd6], ax
029A1234: e8a79bffff call 0x299ade0
029A1239: bfac9f5d70 mov edi, 0x705d9fac
029A123E: be03000000 mov esi, 3
029A1243: 668905c40c5309 mov word ptr [rip + 0x9530cc4], ax
029A124A: e8919bffff call 0x299ade0
029A124F: bfc3cab6f3 mov edi, 0xf3b6cac3
029A1254: 31f6 xor esi, esi
029A1256: 668905af0c5309 mov word ptr [rip + 0x9530caf], ax
029A125D: 4531f6 xor r14d, r14d
029A1260: e87b9bffff call 0x299ade0
029A1265: bf1bf5db02 mov edi, 0x2dbf51b
029A126A: 31f6 xor esi, esi
029A126C: 6689059d0c5309 mov word ptr [rip + 0x9530c9d], ax
029A1273: e8689bffff call 0x299ade0
029A1278: bf8c58a8cc mov edi, 0xcca8588c
029A127D: 31f6 xor esi, esi
029A127F: 6689058c0c5309 mov word ptr [rip + 0x9530c8c], ax
029A1286: e8559bffff call 0x299ade0
029A128B: bf753ec1d8 mov edi, 0xd8c13e75
029A1290: 31f6 xor esi, esi
029A1292: 6689057b0c5309 mov word ptr [rip + 0x9530c7b], ax
029A1299: e8429bffff call 0x299ade0
029A129E: bfcdac7e7e mov edi, 0x7e7eaccd
029A12A3: 31f6 xor esi, esi
029A12A5: 6689056a0c5309 mov word ptr [rip + 0x9530c6a], ax
029A12AC: e82f9bffff call 0x299ade0
029A12B1: bfeb9261c2 mov edi, 0xc26192eb
029A12B6: 31f6 xor esi, esi
029A12B8: 668905590c5309 mov word ptr [rip + 0x9530c59], ax
029A12BF: e81c9bffff call 0x299ade0
029A12C4: bf16f2c078 mov edi, 0x78c0f216
029A12C9: be01000000 mov esi, 1
029A12CE: 668905450c5309 mov word ptr [rip + 0x9530c45], ax
029A12D5: e8069bffff call 0x299ade0
029A12DA: bf8a812455 mov edi, 0x5524818a
029A12DF: be01000000 mov esi, 1
029A12E4: 668905310c5309 mov word ptr [rip + 0x9530c31], ax
029A12EB: e8f09affff call 0x299ade0
029A12F0: bfebf18337 mov edi, 0x3783f1eb
029A12F5: be01000000 mov esi, 1
029A12FA: 6689051d0c5309 mov word ptr [rip + 0x9530c1d], ax
029A1301: e8da9affff call 0x299ade0
029A1306: 668905130c5309 mov word ptr [rip + 0x9530c13], ax
029A130D: e84eb92fff call 0x1c9cc60
029A1312: c5f810053db14b07 vmovups xmm0, xmmword ptr [rip + 0x74bb13d]
029A131A: 488d75c6 lea rsi, [rbp - 0x3a]
029A131E: 48b9484a585a175f1ceb movabs rcx, 0xeb1c5f175a584a48
029A1328: c5f81146ea vmovups xmmword ptr [rsi - 0x16], xmm0
029A132D: 48894ef7 mov qword ptr [rsi - 9], rcx
029A1331: b129 mov cl, 0x29
029A1333: c646ff01 mov byte ptr [rsi - 1], 1
029A1337: 428a5435b0 mov dl, byte ptr [rbp + r14 - 0x50]
029A133C: 00ca add dl, cl
029A133E: fec9 dec cl
029A1340: 42885435c6 mov byte ptr [rbp + r14 - 0x3a], dl
029A1345: 49ffc6 inc r14
029A1348: 4983fe15 cmp r14, 0x15
029A134C: 75e9 jne 0x29a1337
029A134E: 4889c7 mov rdi, rax
029A1351: e85a8407ff call 0x1a197b0
029A1356: b816000000 mov eax, 0x16
029A135B: c64405b000 mov byte ptr [rbp + rax - 0x50], 0
029A1360: 48ffc0 inc rax
029A1363: 4883f82b cmp rax, 0x2b
029A1367: 75f2 jne 0x29a135b
029A1369: 488d3df31d2b07 lea rdi, [rip + 0x72b1df3]
029A1370: 31f6 xor esi, esi
029A1372: e8497cfa00 call 0x3948fc0
029A1377: 488905da0b5309 mov qword ptr [rip + 0x9530bda], rax
029A137E: e8ddb82fff call 0x1c9cc60
029A1383: ff88000c0000 dec dword ptr [rax + 0xc00]
029A1389: b0ff mov al, 0xff
029A138B: 488b15c60b5309 mov rdx, qword ptr [rip + 0x9530bc6]
029A1392: 0fb78af80c0000 movzx ecx, word ptr [rdx + 0xcf8]
029A1399: 4885c9 test rcx, rcx
029A139C: 741e je 0x29a13bc
029A139E: 488bb2800c0000 mov rsi, qword ptr [rdx + 0xc80]
029A13A5: 31d2 xor edx, edx
029A13A7: 813c96c62ffdaf cmp dword ptr [rsi + rdx*4], 0xaffd2fc6
029A13AE: 740a je 0x29a13ba
029A13B0: 48ffc2 inc rdx
029A13B3: 4839d1 cmp rcx, rdx
029A13B6: 75ef jne 0x29a13a7
029A13B8: eb02 jmp 0x29a13bc
029A13BA: 89d0 mov eax, edx
029A13BC: bfa4692421 mov edi, 0x212469a4
029A13C1: 31f6 xor esi, esi
029A13C3: 8805970b5309 mov byte ptr [rip + 0x9530b97], al
029A13C9: e8129affff call 0x299ade0
029A13CE: bfb6e96f7e mov edi, 0x7e6fe9b6
029A13D3: be03000000 mov esi, 3
029A13D8: 668905830b5309 mov word ptr [rip + 0x9530b83], ax
029A13DF: e8fc99ffff call 0x299ade0
029A13E4: 668905790b5309 mov word ptr [rip + 0x9530b79], ax
029A13EB: 488b03 mov rax, qword ptr [rbx]
029A13EE: 483b45e8 cmp rax, qword ptr [rbp - 0x18]
029A13F2: 7573 jne 0x29a1467
029A13F4: 4883c440 add rsp, 0x40
029A13F8: 5b pop rbx
029A13F9: 415e pop r14
029A13FB: 5d pop rbp
029A13FC: c3 ret
029A13FD: 66c705f20a5309ffff mov word ptr [rip + 0x9530af2], 0xffff
029A1406: 66c705eb0a5309ffff mov word ptr [rip + 0x9530aeb], 0xffff
029A140F: 66c705e40a5309ffff mov word ptr [rip + 0x9530ae4], 0xffff
029A1418: 66c705dd0a5309ffff mov word ptr [rip + 0x9530add], 0xffff
029A1421: 66c705d60a5309ffff mov word ptr [rip + 0x9530ad6], 0xffff
029A142A: 66c705cf0a5309ffff mov word ptr [rip + 0x9530acf], 0xffff
029A1433: eb2b jmp 0x29a1460
029A1435: 66c705bd0a5309ffff mov word ptr [rip + 0x9530abd], 0xffff
029A143E: 66c705b60a5309ffff mov word ptr [rip + 0x9530ab6], 0xffff
029A1447: 66c705af0a5309ffff mov word ptr [rip + 0x9530aaf], 0xffff
029A1450: 66c705a80a5309ffff mov word ptr [rip + 0x9530aa8], 0xffff
029A1459: c605a30a5309ff mov byte ptr [rip + 0x9530aa3], 0xff
029A1460: b2ff mov dl, 0xff
029A1462: e97bfdffff jmp 0x29a11e2
029A1467: e894755c06 call 0x8f68a00
029A146C: 0f0b ud2
