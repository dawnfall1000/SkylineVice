0197AF70: 55 push rbp
0197AF71: 4889e5 mov rbp, rsp
0197AF74: 4157 push r15
0197AF76: 4156 push r14
0197AF78: 4155 push r13
0197AF7A: 4154 push r12
0197AF7C: 53 push rbx
0197AF7D: 4883ec18 sub rsp, 0x18
0197AF81: c5f05cc8 vsubps xmm1, xmm1, xmm0
0197AF85: c5e05cda vsubps xmm3, xmm3, xmm2
0197AF89: c4e36d18c001 vinsertf128 ymm0, ymm2, xmm0, 1
0197AF8F: 48833d29eda60800 cmp qword ptr [rip + 0x8a6ed29], 0
0197AF97: 4889d3 mov rbx, rdx
0197AF9A: c4e36518c901 vinsertf128 ymm1, ymm3, xmm1, 1
0197AFA0: c5f514c0 vunpcklpd ymm0, ymm1, ymm0
0197AFA4: c4e279180d2ff32f08 vbroadcastss xmm1, dword ptr [rip + 0x82ff32f]
0197AFAD: c5fc1106 vmovups ymmword ptr [rsi], ymm0
0197AFB1: c5f8114e20 vmovups xmmword ptr [rsi + 0x20], xmm1
0197AFB6: c746580000803f mov dword ptr [rsi + 0x58], 0x3f800000
0197AFBD: 0f8536030000 jne 0x197b2f9
0197AFC3: 64488b042500000000 mov rax, qword ptr fs:[0]
0197AFCC: 448b152d37590a mov r10d, dword ptr [rip + 0xa59372d]
0197AFD3: 4c8bb0d8ffffff mov r14, qword ptr [rax - 0x28]
0197AFDA: 4d85f6 test r14, r14
0197AFDD: 0f95c0 setne al
0197AFE0: 4183fa02 cmp r10d, 2
0197AFE4: 0f94c2 sete dl
0197AFE7: 20c2 and dl, al
0197AFE9: 80fa01 cmp dl, 1
0197AFEC: 0f85ac000000 jne 0x197b09e
0197AFF2: 448b1dd736590a mov r11d, dword ptr [rip + 0xa5936d7]
0197AFF9: 41ba02000000 mov r10d, 2
0197AFFF: 4585db test r11d, r11d
0197B002: 0f8496000000 je 0x197b09e
0197B008: 4c8b3db936590a mov r15, qword ptr [rip + 0xa5936b9]
0197B00F: b850647167 mov eax, 0x67716450
0197B014: 31d2 xor edx, edx
0197B016: 41f7f3 div r11d
0197B019: 498b04d7 mov rax, qword ptr [r15 + rdx*8]
0197B01D: 4885c0 test rax, rax
0197B020: 747c je 0x197b09e
0197B022: 813850647167 cmp dword ptr [rax], 0x67716450
0197B028: 7406 je 0x197b030
0197B02A: 488b4008 mov rax, qword ptr [rax + 8]
0197B02E: ebed jmp 0x197b01d
0197B030: 0fb74004 movzx eax, word ptr [rax + 4]
0197B034: 4885c0 test rax, rax
0197B037: 7465 je 0x197b09e
0197B039: 4189c7 mov r15d, eax
0197B03C: 48894dd0 mov qword ptr [rbp - 0x30], rcx
0197B040: 48897dc8 mov qword ptr [rbp - 0x38], rdi
0197B044: 4889f2 mov rdx, rsi
0197B047: b960000000 mov ecx, 0x60
0197B04C: 4c89f7 mov rdi, r14
0197B04F: 89c6 mov esi, eax
0197B051: 4589cc mov r12d, r9d
0197B054: 4589c5 mov r13d, r8d
0197B057: 41c1ef02 shr r15d, 2
0197B05B: e8c05471fe call 0x90520
0197B060: 4c89f7 mov rdi, r14
0197B063: 4c89fe mov rsi, r15
0197B066: 4889c2 mov rdx, rax
0197B069: e86258fbfe call 0x9308d0
0197B06E: 6643c7847e807000000000 mov word ptr [r14 + r15*2 + 0x7080], 0
0197B079: 488b7dc8 mov rdi, qword ptr [rbp - 0x38]
0197B07D: 488b4dd0 mov rcx, qword ptr [rbp - 0x30]
0197B081: 4589e8 mov r8d, r13d
0197B084: 4589e1 mov r9d, r12d
0197B087: 64488b042500000000 mov rax, qword ptr fs:[0]
0197B090: 448b156936590a mov r10d, dword ptr [rip + 0xa593669]
0197B097: 4c8bb0d8ffffff mov r14, qword ptr [rax - 0x28]
0197B09E: 4d85f6 test r14, r14
0197B0A1: 0f8484000000 je 0x197b12b
0197B0A7: 4183fa02 cmp r10d, 2
0197B0AB: 757e jne 0x197b12b
0197B0AD: 8b351d36590a mov esi, dword ptr [rip + 0xa59361d]
0197B0B3: 85f6 test esi, esi
0197B0B5: 7474 je 0x197b12b
0197B0B7: 4c8b150a36590a mov r10, qword ptr [rip + 0xa59360a]
0197B0BE: b83fc6e74e mov eax, 0x4ee7c63f
0197B0C3: 31d2 xor edx, edx
0197B0C5: f7f6 div esi
0197B0C7: 498b04d2 mov rax, qword ptr [r10 + rdx*8]
0197B0CB: 4885c0 test rax, rax
0197B0CE: 745b je 0x197b12b
0197B0D0: 81383fc6e74e cmp dword ptr [rax], 0x4ee7c63f
0197B0D6: 7406 je 0x197b0de
0197B0D8: 488b4008 mov rax, qword ptr [rax + 8]
0197B0DC: ebed jmp 0x197b0cb
0197B0DE: 0fb77004 movzx esi, word ptr [rax + 4]
0197B0E2: 4885f6 test rsi, rsi
0197B0E5: 7444 je 0x197b12b
0197B0E7: 4189f7 mov r15d, esi
0197B0EA: 48894dd0 mov qword ptr [rbp - 0x30], rcx
0197B0EE: 4889fa mov rdx, rdi
0197B0F1: b970050000 mov ecx, 0x570
0197B0F6: 4c89f7 mov rdi, r14
0197B0F9: 4589cd mov r13d, r9d
0197B0FC: 4589c4 mov r12d, r8d
0197B0FF: 41c1ef02 shr r15d, 2
0197B103: e8185471fe call 0x90520
0197B108: 4c89f7 mov rdi, r14
0197B10B: 4c89fe mov rsi, r15
0197B10E: 4889c2 mov rdx, rax
0197B111: e8ba57fbfe call 0x9308d0
0197B116: 488b4dd0 mov rcx, qword ptr [rbp - 0x30]
0197B11A: 4589e0 mov r8d, r12d
0197B11D: 4589e9 mov r9d, r13d
0197B120: 6643c7847e807000000000 mov word ptr [r14 + r15*2 + 0x7080], 0
0197B12B: 644c8b342500000000 mov r14, qword ptr fs:[0]
0197B134: 488bbb680c0000 mov rdi, qword ptr [rbx + 0xc68]
0197B13B: 488bb3700c0000 mov rsi, qword ptr [rbx + 0xc70]
0197B142: 450fb6c0 movzx r8d, r8b
0197B146: 498b96d8ffffff mov rdx, qword ptr [r14 - 0x28]
0197B14D: e89ef6ffff call 0x197a7f0
0197B152: 418b9ec4f5ffff mov ebx, dword ptr [r14 - 0xa3c]
0197B159: 41c786c4f5ffff01000000 mov dword ptr [r14 - 0xa3c], 1
0197B164: e837020000 call 0x197b3a0
0197B169: 48833d4feba60800 cmp qword ptr [rip + 0x8a6eb4f], 0
0197B171: 41899ec4f5ffff mov dword ptr [r14 - 0xa3c], ebx
0197B178: 0f85e6010000 jne 0x197b364
0197B17E: 64488b042500000000 mov rax, qword ptr fs:[0]
0197B187: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0197B18E: 488b88d8250100 mov rcx, qword ptr [rax + 0x125d8]
0197B195: 4885c9 test rcx, rcx
0197B198: 7409 je 0x197b1a3
0197B19A: 0fb6490a movzx ecx, byte ptr [rcx + 0xa]
0197B19E: f6c10f test cl, 0xf
0197B1A1: 7558 jne 0x197b1fb
0197B1A3: 48c780d825010000000000 mov qword ptr [rax + 0x125d8], 0
0197B1AE: 4883b8e021010000 cmp qword ptr [rax + 0x121e0], 0
0197B1B6: 7434 je 0x197b1ec
0197B1B8: 48c780e021010000000000 mov qword ptr [rax + 0x121e0], 0
0197B1C3: 4883b85022010000 cmp qword ptr [rax + 0x12250], 0
0197B1CB: 488b88b0230100 mov rcx, qword ptr [rax + 0x123b0]
0197B1D2: 0f8496010000 je 0x197b36e
0197B1D8: 48ba0000b98004000000 movabs rdx, 0x480b90000
0197B1E2: 4809d1 or rcx, rdx
0197B1E5: 488988b0230100 mov qword ptr [rax + 0x123b0], rcx
0197B1EC: 4883c418 add rsp, 0x18
0197B1F0: 5b pop rbx
0197B1F1: 415c pop r12
0197B1F3: 415d pop r13
0197B1F5: 415e pop r14
0197B1F7: 415f pop r15
0197B1F9: 5d pop rbp
0197B1FA: c3 ret
0197B1FB: f6c101 test cl, 1
0197B1FE: 0f85a7000000 jne 0x197b2ab
0197B204: f6c102 test cl, 2
0197B207: 752d jne 0x197b236
0197B209: f6c108 test cl, 8
0197B20C: 7563 jne 0x197b271
0197B20E: f6c104 test cl, 4
0197B211: 7490 je 0x197b1a3
0197B213: 0fb788e4250100 movzx ecx, word ptr [rax + 0x125e4]
0197B21A: 66398828220100 cmp word ptr [rax + 0x12228], cx
0197B221: 7480 je 0x197b1a3
0197B223: 66898828220100 mov word ptr [rax + 0x12228], cx
0197B22A: 8088b223010020 or byte ptr [rax + 0x123b2], 0x20
0197B231: e96dffffff jmp 0x197b1a3
0197B236: 0fb7b0e2250100 movzx esi, word ptr [rax + 0x125e2]
0197B23D: 6639b01e220100 cmp word ptr [rax + 0x1221e], si
0197B244: 74c3 je 0x197b209
0197B246: 6689b01e220100 mov word ptr [rax + 0x1221e], si
0197B24D: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
0197B254: 6639b08e220100 cmp word ptr [rax + 0x1228e], si
0197B25B: 0f848c000000 je 0x197b2ed
0197B261: 4881ca00001000 or rdx, 0x100000
0197B268: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
0197B26F: eb98 jmp 0x197b209
0197B271: 8bb0e8250100 mov esi, dword ptr [rax + 0x125e8]
0197B277: 39b018220100 cmp dword ptr [rax + 0x12218], esi
0197B27D: 748f je 0x197b20e
0197B27F: 89b018220100 mov dword ptr [rax + 0x12218], esi
0197B285: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
0197B28C: 39b088220100 cmp dword ptr [rax + 0x12288], esi
0197B292: 0f84e8000000 je 0x197b380
0197B298: 4881ca00000002 or rdx, 0x2000000
0197B29F: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
0197B2A6: e963ffffff jmp 0x197b20e
0197B2AB: 408ab0e0250100 mov sil, byte ptr [rax + 0x125e0]
0197B2B2: 4038b01c220100 cmp byte ptr [rax + 0x1221c], sil
0197B2B9: 0f8445ffffff je 0x197b204
0197B2BF: 4088b01c220100 mov byte ptr [rax + 0x1221c], sil
0197B2C6: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
0197B2CD: 4038b08c220100 cmp byte ptr [rax + 0x1228c], sil
0197B2D4: 0f84b2000000 je 0x197b38c
0197B2DA: 4881ca00000800 or rdx, 0x80000
0197B2E1: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
0197B2E8: e917ffffff jmp 0x197b204
0197B2ED: 4881e2ffffefff and rdx, 0xffffffffffefffff
0197B2F4: e96fffffff jmp 0x197b268
0197B2F9: 44894dc8 mov dword ptr [rbp - 0x38], r9d
0197B2FD: 48894dd0 mov qword ptr [rbp - 0x30], rcx
0197B301: 4589c4 mov r12d, r8d
0197B304: 4989fe mov r14, rdi
0197B307: 4989f7 mov r15, rsi
0197B30A: e8f14c68fe call 0
0197B30F: 644c8b2c2500000000 mov r13, qword ptr fs:[0]
0197B318: b960000000 mov ecx, 0x60
0197B31D: be50647167 mov esi, 0x67716450
0197B322: 4c89fa mov rdx, r15
0197B325: 498bbdd8ffffff mov rdi, qword ptr [r13 - 0x28]
0197B32C: e89f3a9204 call 0x629edd0
0197B331: e8ca4c68fe call 0
0197B336: 498bbdd8ffffff mov rdi, qword ptr [r13 - 0x28]
0197B33D: b970050000 mov ecx, 0x570
0197B342: be3fc6e74e mov esi, 0x4ee7c63f
0197B347: 4c89f2 mov rdx, r14
0197B34A: e8813a9204 call 0x629edd0
0197B34F: e8ac4c68fe call 0
0197B354: 488b4dd0 mov rcx, qword ptr [rbp - 0x30]
0197B358: 448b4dc8 mov r9d, dword ptr [rbp - 0x38]
0197B35C: 4589e0 mov r8d, r12d
0197B35F: e9c7fdffff jmp 0x197b12b
0197B364: e8974c68fe call 0
0197B369: e910feffff jmp 0x197b17e
0197B36E: 48baffff467ff3ffffff movabs rdx, 0xfffffff37f46ffff
0197B378: 4821d1 and rcx, rdx
0197B37B: e965feffff jmp 0x197b1e5
0197B380: 4881e2fffffffd and rdx, 0xfffffffffdffffff
0197B387: e913ffffff jmp 0x197b29f
0197B38C: 4881e2fffff7ff and rdx, 0xfffffffffff7ffff
0197B393: e949ffffff jmp 0x197b2e1
