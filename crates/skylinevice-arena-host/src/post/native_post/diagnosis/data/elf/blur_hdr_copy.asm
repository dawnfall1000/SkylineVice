062A0F50: 55 push rbp
062A0F51: 4889e5 mov rbp, rsp
062A0F54: 4157 push r15
062A0F56: 4156 push r14
062A0F58: 4155 push r13
062A0F5A: 4154 push r12
062A0F5C: 53 push rbx
062A0F5D: 4881ecb8000000 sub rsp, 0xb8
062A0F64: 488b053d901404 mov rax, qword ptr [rip + 0x414903d]
062A0F6B: 48898d28ffffff mov qword ptr [rbp - 0xd8], rcx
062A0F72: 4c898520ffffff mov qword ptr [rbp - 0xe0], r8
062A0F79: 4c8d6510 lea r12, [rbp + 0x10]
062A0F7D: 4889d3 mov rbx, rdx
062A0F80: 4989f6 mov r14, rsi
062A0F83: 4989ff mov r15, rdi
062A0F86: 41bd31000000 mov r13d, 0x31
062A0F8C: 31c9 xor ecx, ecx
062A0F8E: c5f857c0 vxorps xmm0, xmm0, xmm0
062A0F92: 488b00 mov rax, qword ptr [rax]
062A0F95: 488945d0 mov qword ptr [rbp - 0x30], rax
062A0F99: 48898d64ffffff mov qword ptr [rbp - 0x9c], rcx
062A0FA0: c5f8118548ffffff vmovups xmmword ptr [rbp - 0xb8], xmm0
062A0FA8: c78558ffffff00000000 mov dword ptr [rbp - 0xa8], 0
062A0FB2: c5f8118570ffffff vmovups xmmword ptr [rbp - 0x90], xmm0
062A0FBA: 48894d80 mov qword ptr [rbp - 0x80], rcx
062A0FBE: 48894da0 mov qword ptr [rbp - 0x60], rcx
062A0FC2: c5f81145b8 vmovups xmmword ptr [rbp - 0x48], xmm0
062A0FC7: 418a44240c mov al, byte ptr [r12 + 0xc]
062A0FCC: 3c01 cmp al, 1
062A0FCE: 7544 jne 0x62a1014
062A0FD0: c4c17b10442420 vmovsd xmm0, qword ptr [r12 + 0x20]
062A0FD7: c4c17816442434 vmovhps xmm0, xmm0, qword ptr [r12 + 0x34]
062A0FDE: 498b442410 mov rax, qword ptr [r12 + 0x10]
062A0FE3: 41bd32000000 mov r13d, 0x32
062A0FE9: 48898570ffffff mov qword ptr [rbp - 0x90], rax
062A0FF0: 418b44243c mov eax, dword ptr [r12 + 0x3c]
062A0FF5: c5f8118578ffffff vmovups xmmword ptr [rbp - 0x88], xmm0
062A0FFD: c4c17a10442430 vmovss xmm0, dword ptr [r12 + 0x30]
062A1004: c5fa590588d29d03 vmulss xmm0, xmm0, dword ptr [rip + 0x39dd288]
062A100C: c5fa114588 vmovss dword ptr [rbp - 0x78], xmm0
062A1011: 89458c mov dword ptr [rbp - 0x74], eax
062A1014: 488b4330 mov rax, qword ptr [rbx + 0x30]
062A1018: 4885c0 test rax, rax
062A101B: 7503 jne 0x62a1020
062A101D: 488b03 mov rax, qword ptr [rbx]
062A1020: 488b4808 mov rcx, qword ptr [rax + 8]
062A1024: 0fb64012 movzx eax, byte ptr [rax + 0x12]
062A1028: c4e279791d7ba6a703 vpbroadcastw xmm3, word ptr [rip + 0x3a7a67b]
062A1031: ba01040000 mov edx, 0x401
062A1036: c4e27918159d929d03 vbroadcastss xmm2, dword ptr [rip + 0x39d929d]
062A103F: c5f96e4138 vmovd xmm0, dword ptr [rcx + 0x38]
062A1044: c4e268f7c0 bextr eax, eax, edx
062A1049: 48833d478c140400 cmp qword ptr [rip + 0x4148c47], 0
062A1051: c5f96ec8 vmovd xmm1, eax
062A1055: c5f9d1c1 vpsrlw xmm0, xmm0, xmm1
062A1059: c4e2793ec3 vpmaxuw xmm0, xmm0, xmm3
062A105E: c4e27933c0 vpmovzxwd xmm0, xmm0
062A1063: c5f85bc0 vcvtdq2ps xmm0, xmm0
062A1067: c5e85ec0 vdivps xmm0, xmm2, xmm0
062A106B: c5f8138530ffffff vmovlps qword ptr [rbp - 0xd0], xmm0
062A1073: 0f8546020000 jne 0x62a12bf
062A1079: 64488b042500000000 mov rax, qword ptr fs:[0]
062A1082: 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
062A1088: a806 test al, 6
062A108A: 7509 jne 0x62a1095
062A108C: b958000000 mov ecx, 0x58
062A1091: a820 test al, 0x20
062A1093: 7405 je 0x62a109a
062A1095: b95c000000 mov ecx, 0x5c
062A109A: 488d05ef5e4108 lea rax, [rip + 0x8415eef]
062A10A1: 488d15a872a207 lea rdx, [rip + 0x7a272a8]
062A10A8: 48630401 movsxd rax, dword ptr [rcx + rax]
062A10AC: 4869c830070000 imul rcx, rax, 0x730
062A10B3: c5fa108411d0060000 vmovss xmm0, dword ptr [rcx + rdx + 0x6d0]
062A10BC: c5fa109411d4060000 vmovss xmm2, dword ptr [rcx + rdx + 0x6d4]
062A10C5: 80bc111407000001 cmp byte ptr [rcx + rdx + 0x714], 1
062A10CD: 488d040a lea rax, [rdx + rcx]
062A10D1: 0f85b5010000 jne 0x62a128c
062A10D7: c5ea5cd8 vsubss xmm3, xmm2, xmm0
062A10DB: c5fb1088f0060000 vmovsd xmm1, qword ptr [rax + 0x6f0]
062A10E3: c5ea5ed3 vdivss xmm2, xmm2, xmm3
062A10E7: c4e279181d30ad9d03 vbroadcastss xmm3, dword ptr [rip + 0x39dad30]
062A10F0: c5f857c3 vxorps xmm0, xmm0, xmm3
062A10F4: c5ea59c0 vmulss xmm0, xmm2, xmm0
062A10F8: c5e857d3 vxorps xmm2, xmm2, xmm3
062A10FC: c5fb12c0 vmovddup xmm0, xmm0
062A1100: c4e37921c230 vinsertps xmm0, xmm0, xmm2, 0x30
062A1106: c4e3790cc103 vblendps xmm0, xmm0, xmm1, 3
062A110C: c4c17b100c24 vmovsd xmm1, qword ptr [r12]
062A1112: c5f8114590 vmovups xmmword ptr [rbp - 0x70], xmm0
062A1117: c5fb114dc8 vmovsd qword ptr [rbp - 0x38], xmm1
062A111C: 410fb7b7b2010000 movzx esi, word ptr [r15 + 0x1b2]
062A1124: 4885f6 test rsi, rsi
062A1127: 7434 je 0x62a115d
062A1129: 4189f4 mov r12d, esi
062A112C: 488d9530ffffff lea rdx, [rbp - 0xd0]
062A1133: b9a0000000 mov ecx, 0xa0
062A1138: 4c89f7 mov rdi, r14
062A113B: 41c1ec02 shr r12d, 2
062A113F: e8dcf3def9 call 0x90520
062A1144: 4c89f7 mov rdi, r14
062A1147: 4c89e6 mov rsi, r12
062A114A: 4889c2 mov rdx, rax
062A114D: e87ef768fa call 0x9308d0
062A1152: 6643c78466807000000000 mov word ptr [r14 + r12*2 + 0x7080], 0
062A115D: 488b4b30 mov rcx, qword ptr [rbx + 0x30]
062A1161: 4889c8 mov rax, rcx
062A1164: 4885c9 test rcx, rcx
062A1167: 7503 jne 0x62a116c
062A1169: 488b03 mov rax, qword ptr [rbx]
062A116C: 488b5008 mov rdx, qword ptr [rax + 8]
062A1170: 4885d2 test rdx, rdx
062A1173: 7438 je 0x62a11ad
062A1175: 0fb77212 movzx esi, word ptr [rdx + 0x12]
062A1179: ffce dec esi
062A117B: 663b35ceaa5108 cmp si, word ptr [rip + 0x851aace]
062A1182: 7329 jae 0x62a11ad
062A1184: 8b481c mov ecx, dword ptr [rax + 0x1c]
062A1187: 8b7018 mov esi, dword ptr [rax + 0x18]
062A118A: 4c89f7 mov rdi, r14
062A118D: 41b883000000 mov r8d, 0x83
062A1193: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
062A119B: 48c1e120 shl rcx, 0x20
062A119F: 4809f1 or rcx, rsi
062A11A2: 31f6 xor esi, esi
062A11A4: e8e7e6f9f9 call 0x23f890
062A11A9: 488b4b30 mov rcx, qword ptr [rbx + 0x30]
062A11AD: 410fb787a6010000 movzx eax, word ptr [r15 + 0x1a6]
062A11B5: 4885c9 test rcx, rcx
062A11B8: 740a je 0x62a11c4
062A11BA: 488b4908 mov rcx, qword ptr [rcx + 8]
062A11BE: 488b4928 mov rcx, qword ptr [rcx + 0x28]
062A11C2: eb0d jmp 0x62a11d1
062A11C4: 488b4b10 mov rcx, qword ptr [rbx + 0x10]
062A11C8: 4885c9 test rcx, rcx
062A11CB: 0f84b3000000 je 0x62a1284
062A11D1: 4885c0 test rax, rax
062A11D4: 7439 je 0x62a120f
062A11D6: 89c3 mov ebx, eax
062A11D8: c1eb02 shr ebx, 2
062A11DB: 49394cde40 cmp qword ptr [r14 + rbx*8 + 0x40], rcx
062A11E0: 742d je 0x62a120f
062A11E2: 49894cde40 mov qword ptr [r14 + rbx*8 + 0x40], rcx
062A11E7: 2403 and al, 3
062A11E9: b901000000 mov ecx, 1
062A11EE: 4c89f7 mov rdi, r14
062A11F1: 4889de mov rsi, rbx
062A11F4: 31d2 xor edx, edx
062A11F6: c4e2f9f7c1 shlx rax, rcx, rax
062A11FB: 49094620 or qword ptr [r14 + 0x20], rax
062A11FF: e8ccce68fa call 0x92e0d0
062A1204: 6641c7845e006200000000 mov word ptr [r14 + rbx*2 + 0x6200], 0
062A120F: 0fb705b27f4c08 movzx eax, word ptr [rip + 0x84c7fb2]
062A1216: 6641398628220100 cmp word ptr [r14 + 0x12228], ax
062A121E: 7410 je 0x62a1230
062A1220: 6641898628220100 mov word ptr [r14 + 0x12228], ax
062A1228: 41808eb223010020 or byte ptr [r14 + 0x123b2], 0x20
062A1230: 488b8528ffffff mov rax, qword ptr [rbp - 0xd8]
062A1237: 488b5030 mov rdx, qword ptr [rax + 0x30]
062A123B: 4885d2 test rdx, rdx
062A123E: 7503 jne 0x62a1243
062A1240: 488b10 mov rdx, qword ptr [rax]
062A1243: 4c8b8d20ffffff mov r9, qword ptr [rbp - 0xe0]
062A124A: 31c0 xor eax, eax
062A124C: 4c89ff mov rdi, r15
062A124F: 4c89f6 mov rsi, r14
062A1252: 31c9 xor ecx, ecx
062A1254: 4589e8 mov r8d, r13d
062A1257: 50 push rax
062A1258: 50 push rax
062A1259: e822f7ffff call 0x62a0980
062A125E: 4883c410 add rsp, 0x10
062A1262: 488b053f8d1404 mov rax, qword ptr [rip + 0x4148d3f]
062A1269: 488b00 mov rax, qword ptr [rax]
062A126C: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
062A1270: 7546 jne 0x62a12b8
062A1272: 4881c4b8000000 add rsp, 0xb8
062A1279: 5b pop rbx
062A127A: 415c pop r12
062A127C: 415d pop r13
062A127E: 415e pop r14
062A1280: 415f pop r15
062A1282: 5d pop rbp
062A1283: c3 ret
062A1284: 488b0b mov rcx, qword ptr [rbx]
062A1287: e92effffff jmp 0x62a11ba
062A128C: c5f8108850050000 vmovups xmm1, xmmword ptr [rax + 0x550]
062A1294: c4e2791825e7a49d03 vbroadcastss xmm4, dword ptr [rip + 0x39da4e7]
062A129D: c5ea5cd0 vsubss xmm2, xmm2, xmm0
062A12A1: c5f0c6d9e9 vshufps xmm3, xmm1, xmm1, 0xe9
062A12A6: c5f0c6c9ec vshufps xmm1, xmm1, xmm1, 0xec
062A12AB: c5e05cc9 vsubps xmm1, xmm3, xmm1
062A12AF: c5f059cc vmulps xmm1, xmm1, xmm4
062A12B3: e944feffff jmp 0x62a10fc
062A12B8: e84377cc02 call 0x8f68a00
062A12BD: 0f0b ud2
062A12BF: e83cedd5f9 call 0
062A12C4: 64488b042500000000 mov rax, qword ptr fs:[0]
062A12CD: f68010ffffff06 test byte ptr [rax - 0xf0], 6
062A12D4: 0f85bbfdffff jne 0x62a1095
062A12DA: e821edd5f9 call 0
062A12DF: 64488b042500000000 mov rax, qword ptr fs:[0]
062A12E8: 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
062A12EE: e999fdffff jmp 0x62a108c
