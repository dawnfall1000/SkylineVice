0384AE66: 64488b042500000000 mov rax, qword ptr fs:[0]
0384AE6F: bea5000000 mov esi, 0xa5
0384AE74: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0384AE7B: e8a0a29afd call 0x11f5120
0384AE80: 488b05a1f56c08 mov rax, qword ptr [rip + 0x86cf5a1]
0384AE87: 4c8b3daa426c08 mov r15, qword ptr [rip + 0x86c42aa]
0384AE8E: 8b0d1cfdea09 mov ecx, dword ptr [rip + 0x9eafd1c]
0384AE94: 4c8b6008 mov r12, qword ptr [rax + 8]
0384AE98: 488b0591426c08 mov rax, qword ptr [rip + 0x86c4291]
0384AE9F: 4c8b7008 mov r14, qword ptr [rax + 8]
0384AEA3: 3b0db744eb09 cmp ecx, dword ptr [rip + 0x9eb44b7]
0384AEA9: 0f85f3010000 jne 0x384b0a2
0384AEAF: 8b0daf44eb09 mov ecx, dword ptr [rip + 0x9eb44af]
0384AEB5: 390df9fcea09 cmp dword ptr [rip + 0x9eafcf9], ecx
0384AEBB: 0f85e1010000 jne 0x384b0a2
0384AEC1: 48833df7edb90600 cmp qword ptr [rip + 0x6b9edf7], 0
0384AEC9: 7405 je 0x384aed0
0384AECB: e830517bfc call 0
0384AED0: 4c8b6c2418 mov r13, qword ptr [rsp + 0x18]
0384AED5: 4d85e4 test r12, r12
0384AED8: 7442 je 0x384af1c
0384AEDA: 410fb7442412 movzx eax, word ptr [r12 + 0x12]
0384AEE0: ffc8 dec eax
0384AEE2: 663b05670df70a cmp ax, word ptr [rip + 0xaf70d67]
0384AEE9: 7331 jae 0x384af1c
0384AEEB: 64488b042500000000 mov rax, qword ptr fs:[0]
0384AEF4: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
0384AEFE: 4c89e2 mov rdx, r12
0384AF01: 41b898000000 mov r8d, 0x98
0384AF07: 31f6 xor esi, esi
0384AF09: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0384AF10: c6872421010001 mov byte ptr [rdi + 0x12124], 1
0384AF17: e874499ffc call 0x23f890
0384AF1C: 48833d9cedb90600 cmp qword ptr [rip + 0x6b9ed9c], 0
0384AF24: 7405 je 0x384af2b
0384AF26: e8d5507bfc call 0
0384AF2B: 4d85f6 test r14, r14
0384AF2E: 7441 je 0x384af71
0384AF30: 410fb74612 movzx eax, word ptr [r14 + 0x12]
0384AF35: ffc8 dec eax
0384AF37: 663b05120df70a cmp ax, word ptr [rip + 0xaf70d12]
0384AF3E: 7331 jae 0x384af71
0384AF40: 64488b042500000000 mov rax, qword ptr fs:[0]
0384AF49: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
0384AF53: 4c89f2 mov rdx, r14
0384AF56: 41b899000000 mov r8d, 0x99
0384AF5C: 31f6 xor esi, esi
0384AF5E: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0384AF65: c6872421010001 mov byte ptr [rdi + 0x12124], 1
0384AF6C: e81f499ffc call 0x23f890
0384AF71: 48833d47edb90600 cmp qword ptr [rip + 0x6b9ed47], 0
0384AF79: 7405 je 0x384af80
0384AF7B: e880507bfc call 0
0384AF80: 64488b042500000000 mov rax, qword ptr fs:[0]
0384AF89: 488db424c0140000 lea rsi, [rsp + 0x14c0]
0384AF91: 488d9424900d0000 lea rdx, [rsp + 0xd90]
0384AF99: 31db xor ebx, ebx
0384AF9B: c5f9efc0 vpxor xmm0, xmm0, xmm0
0384AF9F: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0384AFA6: 48c7c0ffffffff mov rax, 0xffffffffffffffff
0384AFAD: c6872421010001 mov byte ptr [rdi + 0x12124], 1
0384AFB4: 891e mov dword ptr [rsi], ebx
0384AFB6: 4c897608 mov qword ptr [rsi + 8], r14
0384AFBA: 48895e10 mov qword ptr [rsi + 0x10], rbx
0384AFBE: c5fa7f4620 vmovdqu xmmword ptr [rsi + 0x20], xmm0
0384AFC3: c5fa7f462c vmovdqu xmmword ptr [rsi + 0x2c], xmm0
0384AFC8: 891a mov dword ptr [rdx], ebx
0384AFCA: 4c896208 mov qword ptr [rdx + 8], r12
0384AFCE: 48895a10 mov qword ptr [rdx + 0x10], rbx
0384AFD2: c5fa7f4220 vmovdqu xmmword ptr [rdx + 0x20], xmm0
0384AFD7: c5fa7f422c vmovdqu xmmword ptr [rdx + 0x2c], xmm0
0384AFDC: 48894618 mov qword ptr [rsi + 0x18], rax
0384AFE0: 48894218 mov qword ptr [rdx + 0x18], rax
0384AFE4: e817f9a1fc call 0x26a900
0384AFE9: 48391dd0ecb906 cmp qword ptr [rip + 0x6b9ecd0], rbx
0384AFF0: 7405 je 0x384aff7
0384AFF2: e809507bfc call 0
0384AFF7: 4d85e4 test r12, r12
0384AFFA: 7442 je 0x384b03e
0384AFFC: 410fb7442412 movzx eax, word ptr [r12 + 0x12]
0384B002: ffc8 dec eax
0384B004: 663b05450cf70a cmp ax, word ptr [rip + 0xaf70c45]
0384B00B: 7331 jae 0x384b03e
0384B00D: 64488b042500000000 mov rax, qword ptr fs:[0]
0384B016: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
0384B020: 4c89e2 mov rdx, r12
0384B023: 41b881000000 mov r8d, 0x81
0384B029: 31f6 xor esi, esi
0384B02B: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0384B032: c6872421010001 mov byte ptr [rdi + 0x12124], 1
0384B039: e852489ffc call 0x23f890
0384B03E: 48833d7aecb90600 cmp qword ptr [rip + 0x6b9ec7a], 0
0384B046: 7405 je 0x384b04d
0384B048: e8b34f7bfc call 0
0384B04D: 4c8b7c2440 mov r15, qword ptr [rsp + 0x40]
0384B052: 4c8ba424a0000000 mov r12, qword ptr [rsp + 0xa0]
0384B05A: 4d85f6 test r14, r14
0384B05D: 0f849f050000 je 0x384b602
0384B063: 410fb74612 movzx eax, word ptr [r14 + 0x12]
0384B068: ffc8 dec eax
0384B06A: 663b05df0bf70a cmp ax, word ptr [rip + 0xaf70bdf]
0384B071: 0f838b050000 jae 0x384b602
0384B077: 64488b042500000000 mov rax, qword ptr fs:[0]
0384B080: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
0384B08A: 4c89f2 mov rdx, r14
0384B08D: 31f6 xor esi, esi
0384B08F: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0384B096: c6872421010001 mov byte ptr [rdi + 0x12124], 1
0384B09D: e955050000 jmp 0x384b5f7
0384B0A2: 48c78424c814000000000000 mov qword ptr [rsp + 0x14c8], 0
0384B0AE: b901040000 mov ecx, 0x401
0384B0B3: c4c1796e4638 vmovd xmm0, dword ptr [r14 + 0x38]
0384B0B9: 0fb64012 movzx eax, byte ptr [rax + 0x12]
0384B0BD: c4e270f7c0 bextr eax, eax, ecx
0384B0C2: 48833df6ebb90600 cmp qword ptr [rip + 0x6b9ebf6], 0
0384B0CA: c5f96ec8 vmovd xmm1, eax
0384B0CE: c5f9d1c1 vpsrlw xmm0, xmm0, xmm1
0384B0D2: c4e2793e842440010000 vpmaxuw xmm0, xmm0, xmmword ptr [rsp + 0x140]
0384B0DC: c4e27933c0 vpmovzxwd xmm0, xmm0
0384B0E1: c5f9d68424c0140000 vmovq qword ptr [rsp + 0x14c0], xmm0
0384B0EA: 7405 je 0x384b0f1
0384B0EC: e80f4f7bfc call 0
0384B0F1: 4d85e4 test r12, r12
0384B0F4: 7442 je 0x384b138
0384B0F6: 410fb7442412 movzx eax, word ptr [r12 + 0x12]
0384B0FC: ffc8 dec eax
0384B0FE: 663b054b0bf70a cmp ax, word ptr [rip + 0xaf70b4b]
0384B105: 7331 jae 0x384b138
0384B107: 64488b042500000000 mov rax, qword ptr fs:[0]
0384B110: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
0384B11A: 4c89e2 mov rdx, r12
0384B11D: 41b881000000 mov r8d, 0x81
0384B123: 31f6 xor esi, esi
0384B125: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0384B12C: c6872421010001 mov byte ptr [rdi + 0x12124], 1
0384B133: e858479ffc call 0x23f890
0384B138: 48833d80ebb90600 cmp qword ptr [rip + 0x6b9eb80], 0
0384B140: 7405 je 0x384b147
0384B142: e8b94e7bfc call 0
0384B147: 498b5708 mov rdx, qword ptr [r15 + 8]
0384B14B: 4885d2 test rdx, rdx
0384B14E: 7446 je 0x384b196
0384B150: 0fb74212 movzx eax, word ptr [rdx + 0x12]
0384B154: ffc8 dec eax
0384B156: 663b05f30af70a cmp ax, word ptr [rip + 0xaf70af3]
0384B15D: 7337 jae 0x384b196
0384B15F: 64488b042500000000 mov rax, qword ptr fs:[0]
0384B168: 410fb74f16 movzx ecx, word ptr [r15 + 0x16]
0384B16D: be01000000 mov esi, 1
0384B172: 41b885000000 mov r8d, 0x85
0384B178: 488bb8d8ffffff mov rdi, qword ptr [rax - 0x28]
0384B17F: 418b4712 mov eax, dword ptr [r15 + 0x12]
0384B183: 48c1e120 shl rcx, 0x20
0384B187: 4809c1 or rcx, rax
0384B18A: c6872421010001 mov byte ptr [rdi + 0x12124], 1
0384B191: e8fa469ffc call 0x23f890
0384B196: 48833d22ebb90600 cmp qword ptr [rip + 0x6b9eb22], 0
0384B19E: 7405 je 0x384b1a5
0384B1A0: e85b4e7bfc call 0
0384B1A5: 833d54356c0802 cmp dword ptr [rip + 0x86c3554], 2
0384B1AC: 0f8589000000 jne 0x384b23b
0384B1B2: 8b0d18356c08 mov ecx, dword ptr [rip + 0x86c3518]
0384B1B8: 85c9 test ecx, ecx
0384B1BA: 747f je 0x384b23b
0384B1BC: 488b3505356c08 mov rsi, qword ptr [rip + 0x86c3505]
0384B1C3: b87f669c31 mov eax, 0x319c667f
0384B1C8: 31d2 xor edx, edx
0384B1CA: f7f1 div ecx
0384B1CC: 488b04d6 mov rax, qword ptr [rsi + rdx*8]
0384B1D0: 4885c0 test rax, rax
0384B1D3: 7466 je 0x384b23b
0384B1D5: 81387f669c31 cmp dword ptr [rax], 0x319c667f
0384B1DB: 7406 je 0x384b1e3
0384B1DD: 488b4008 mov rax, qword ptr [rax + 8]
0384B1E1: ebed jmp 0x384b1d0
0384B1E3: 0fb77004 movzx esi, word ptr [rax + 4]
0384B1E7: 4885f6 test rsi, rsi
0384B1EA: 744f je 0x384b23b
0384B1EC: 64488b042500000000 mov rax, qword ptr fs:[0]
0384B1F5: 4189f5 mov r13d, esi
0384B1F8: 488d9424c0140000 lea rdx, [rsp + 0x14c0]
0384B200: b910000000 mov ecx, 0x10
0384B205: 41c1ed02 shr r13d, 2
0384B209: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
0384B210: 4889df mov rdi, rbx
0384B213: e8085384fc call 0x90520
0384B218: 4889df mov rdi, rbx
0384B21B: 4c89ee mov rsi, r13
0384B21E: 4889c2 mov rdx, rax
0384B221: e8aa560efd call 0x9308d0
0384B226: 6642c7846b807000000000 mov word ptr [rbx + r13*2 + 0x7080], 0
0384B231: 49bdfff0020070000000 movabs r13, 0x700002f0ff
0384B23B: 48833d7deab90600 cmp qword ptr [rip + 0x6b9ea7d], 0
0384B243: 7405 je 0x384b24a
0384B245: e8b64d7bfc call 0
0384B24A: 833daf346c0802 cmp dword ptr [rip + 0x86c34af], 2
0384B251: 0f8593000000 jne 0x384b2ea
0384B257: 8b0d8b346c08 mov ecx, dword ptr [rip + 0x86c348b]
0384B25D: 85c9 test ecx, ecx
0384B25F: 0f8485000000 je 0x384b2ea
0384B265: 488b3574346c08 mov rsi, qword ptr [rip + 0x86c3474]
0384B26C: b818e46bd0 mov eax, 0xd06be418
0384B271: 31d2 xor edx, edx
0384B273: f7f1 div ecx
0384B275: 488b04d6 mov rax, qword ptr [rsi + rdx*8]
0384B279: 4885c0 test rax, rax
0384B27C: 746c je 0x384b2ea
0384B27E: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
0384B287: 488b99d8ffffff mov rbx, qword ptr [rcx - 0x28]
0384B28E: 813818e46bd0 cmp dword ptr [rax], 0xd06be418
0384B294: 740b je 0x384b2a1
0384B296: 488b4008 mov rax, qword ptr [rax + 8]
0384B29A: 4885c0 test rax, rax
0384B29D: 75ef jne 0x384b28e
0384B29F: eb49 jmp 0x384b2ea
0384B2A1: 0fb74004 movzx eax, word ptr [rax + 4]
0384B2A5: 4885c0 test rax, rax
0384B2A8: 7440 je 0x384b2ea
0384B2AA: 498b4c2428 mov rcx, qword ptr [r12 + 0x28]
0384B2AF: 4189c4 mov r12d, eax
0384B2B2: 41c1ec02 shr r12d, 2
0384B2B6: 4a394ce340 cmp qword ptr [rbx + r12*8 + 0x40], rcx
0384B2BB: 742d je 0x384b2ea
0384B2BD: 4a894ce340 mov qword ptr [rbx + r12*8 + 0x40], rcx
0384B2C2: 2403 and al, 3
0384B2C4: b901000000 mov ecx, 1
0384B2C9: 4889df mov rdi, rbx
0384B2CC: 4c89e6 mov rsi, r12
0384B2CF: 31d2 xor edx, edx
0384B2D1: c4e2f9f7c1 shlx rax, rcx, rax
0384B2D6: 48094320 or qword ptr [rbx + 0x20], rax
0384B2DA: e8f12d0efd call 0x92e0d0
0384B2DF: 6642c78463006200000000 mov word ptr [rbx + r12*2 + 0x6200], 0
0384B2EA: 48833dcee9b90600 cmp qword ptr [rip + 0x6b9e9ce], 0
0384B2F2: 7405 je 0x384b2f9
0384B2F4: e8074d7bfc call 0
0384B2F9: 64488b042500000000 mov rax, qword ptr fs:[0]
0384B302: 833df7336c0802 cmp dword ptr [rip + 0x86c33f7], 2
0384B309: 4c8ba0d8ffffff mov r12, qword ptr [rax - 0x28]
0384B310: 7562 jne 0x384b374
0384B312: 8b0da0336c08 mov ecx, dword ptr [rip + 0x86c33a0]
0384B318: 85c9 test ecx, ecx
0384B31A: 7458 je 0x384b374
0384B31C: 488b358d336c08 mov rsi, qword ptr [rip + 0x86c338d]
0384B323: b8c37522c2 mov eax, 0xc22275c3
0384B328: 31d2 xor edx, edx
0384B32A: f7f1 div ecx
0384B32C: 488b04d6 mov rax, qword ptr [rsi + rdx*8]
0384B330: 4885c0 test rax, rax
0384B333: 743f je 0x384b374
0384B335: 8138c37522c2 cmp dword ptr [rax], 0xc22275c3
0384B33B: 7406 je 0x384b343
0384B33D: 488b4008 mov rax, qword ptr [rax + 8]
0384B341: ebed jmp 0x384b330
0384B343: 0fb74004 movzx eax, word ptr [rax + 4]
0384B347: 4885c0 test rax, rax
0384B34A: 7428 je 0x384b374
0384B34C: 89c1 mov ecx, eax
0384B34E: c1e902 shr ecx, 2
0384B351: 4d39bcccc0390000 cmp qword ptr [r12 + rcx*8 + 0x39c0], r15
0384B359: 7419 je 0x384b374
0384B35B: 4d89bcccc0390000 mov qword ptr [r12 + rcx*8 + 0x39c0], r15
0384B363: 2403 and al, 3
0384B365: b910000000 mov ecx, 0x10
0384B36A: c4e2f9f7c1 shlx rax, rcx, rax
0384B36F: 4909442420 or qword ptr [r12 + 0x20], rax
0384B374: 48833d44e9b90600 cmp qword ptr [rip + 0x6b9e944], 0
0384B37C: 488b1d85336c08 mov rbx, qword ptr [rip + 0x86c3385]
0384B383: 7415 je 0x384b39a
0384B385: e8764c7bfc call 0
0384B38A: 64488b042500000000 mov rax, qword ptr fs:[0]
0384B393: 4c8ba0d8ffffff mov r12, qword ptr [rax - 0x28]
0384B39A: 0fb60539190d07 movzx eax, byte ptr [rip + 0x70d1939]
0384B3A1: 488b93680c0000 mov rdx, qword ptr [rbx + 0xc68]
0384B3A8: b90f090000 mov ecx, 0x90f
0384B3AD: 488bb3700c0000 mov rsi, qword ptr [rbx + 0xc70]
0384B3B4: c4e270f70482 bextr eax, dword ptr [rdx + rax*4], ecx
0384B3BA: 488d0440 lea rax, [rax + rax*2]
0384B3BE: 488d84c6b0010000 lea rax, [rsi + rax*8 + 0x1b0]
0384B3C6: 4989842498210100 mov qword ptr [r12 + 0x12198], rax
0384B3CE: 488b8b600c0000 mov rcx, qword ptr [rbx + 0xc60]
0384B3D5: 0fb64005 movzx eax, byte ptr [rax + 5]
0384B3D9: 488b04c1 mov rax, qword ptr [rcx + rax*8]
0384B3DD: 498b4c2410 mov rcx, qword ptr [r12 + 0x10]
0384B3E2: 4839c1 cmp rcx, rax
0384B3E5: 0f8405010000 je 0x384b4f0
0384B3EB: 4c89ea mov rdx, r13
0384B3EE: 4885c0 test rax, rax
0384B3F1: 0f84ef000000 je 0x384b4e6
0384B3F7: 4c89ea mov rdx, r13
0384B3FA: 4885c9 test rcx, rcx
0384B3FD: 0f84e3000000 je 0x384b4e6
0384B403: 488b91d0000000 mov rdx, qword ptr [rcx + 0xd0]
0384B40A: 4885d2 test rdx, rdx
0384B40D: 7426 je 0x384b435
0384B40F: 488bb0d0000000 mov rsi, qword ptr [rax + 0xd0]
0384B416: 4885f6 test rsi, rsi
0384B419: 741a je 0x384b435
0384B41B: 488b12 mov rdx, qword ptr [rdx]
0384B41E: 483b16 cmp rdx, qword ptr [rsi]
0384B421: 7512 jne 0x384b435
0384B423: 8a90f0000000 mov dl, byte ptr [rax + 0xf0]
0384B429: 3a91f0000000 cmp dl, byte ptr [rcx + 0xf0]
0384B42F: 7504 jne 0x384b435
0384B431: 31d2 xor edx, edx
0384B433: eb05 jmp 0x384b43a
0384B435: ba11100000 mov edx, 0x1011
0384B43A: 488bb1d8000000 mov rsi, qword ptr [rcx + 0xd8]
0384B441: 4885f6 test rsi, rsi
0384B444: 7424 je 0x384b46a
0384B446: 488bb8d8000000 mov rdi, qword ptr [rax + 0xd8]
0384B44D: 4885ff test rdi, rdi
0384B450: 7418 je 0x384b46a
0384B452: 488b36 mov rsi, qword ptr [rsi]
0384B455: 483b37 cmp rsi, qword ptr [rdi]
0384B458: 7510 jne 0x384b46a
0384B45A: 408ab0f1000000 mov sil, byte ptr [rax + 0xf1]
0384B461: 403ab1f1000000 cmp sil, byte ptr [rcx + 0xf1]
0384B468: 7407 je 0x384b471
0384B46A: 4881ca22200000 or rdx, 0x2022
0384B471: 488bb1e0000000 mov rsi, qword ptr [rcx + 0xe0]
0384B478: 4885f6 test rsi, rsi
0384B47B: 7424 je 0x384b4a1
0384B47D: 488bb8e0000000 mov rdi, qword ptr [rax + 0xe0]
0384B484: 4885ff test rdi, rdi
0384B487: 7418 je 0x384b4a1
0384B489: 488b36 mov rsi, qword ptr [rsi]
0384B48C: 483b37 cmp rsi, qword ptr [rdi]
0384B48F: 7510 jne 0x384b4a1
0384B491: 408ab0f2000000 mov sil, byte ptr [rax + 0xf2]
0384B498: 403ab1f2000000 cmp sil, byte ptr [rcx + 0xf2]
0384B49F: 7407 je 0x384b4a8
0384B4A1: 4881ca44400000 or rdx, 0x4044
0384B4A8: 488bb1e8000000 mov rsi, qword ptr [rcx + 0xe8]
0384B4AF: 4885f6 test rsi, rsi
0384B4B2: 7424 je 0x384b4d8
0384B4B4: 488bb8e8000000 mov rdi, qword ptr [rax + 0xe8]
0384B4BB: 4885ff test rdi, rdi
0384B4BE: 7418 je 0x384b4d8
0384B4C0: 488b36 mov rsi, qword ptr [rsi]
0384B4C3: 483b37 cmp rsi, qword ptr [rdi]
0384B4C6: 7510 jne 0x384b4d8
0384B4C8: 408ab0f3000000 mov sil, byte ptr [rax + 0xf3]
0384B4CF: 403ab1f3000000 cmp sil, byte ptr [rcx + 0xf3]
0384B4D6: 7407 je 0x384b4df
0384B4D8: 4881ca88800000 or rdx, 0x8088
0384B4DF: 4881ca00000200 or rdx, 0x20000
0384B4E6: 4989442410 mov qword ptr [r12 + 0x10], rax
0384B4EB: 4909542420 or qword ptr [r12 + 0x20], rdx
0384B4F0: 410fb75e38 movzx ebx, word ptr [r14 + 0x38]
0384B4F5: 450fb7763a movzx r14d, word ptr [r14 + 0x3a]
0384B4FA: 83c307 add ebx, 7
0384B4FD: 4183c607 add r14d, 7
0384B501: c1eb03 shr ebx, 3
0384B504: 41c1ee03 shr r14d, 3
0384B508: 48833db0e7b90600 cmp qword ptr [rip + 0x6b9e7b0], 0
0384B510: 7415 je 0x384b527
0384B512: e8e94a7bfc call 0
0384B517: 64488b042500000000 mov rax, qword ptr fs:[0]
0384B520: 4c8ba0d8ffffff mov r12, qword ptr [rax - 0x28]
0384B527: 4c89e7 mov rdi, r12
0384B52A: 89de mov esi, ebx
0384B52C: 4489f2 mov edx, r14d
0384B52F: b901000000 mov ecx, 1
0384B534: 41c684242421010001 mov byte ptr [r12 + 0x12124], 1
0384B53D: e83e560dfd call 0x920b80
0384B542: 498b9c2418210100 mov rbx, qword ptr [r12 + 0x12118]
0384B54A: 8b03 mov eax, dword ptr [rbx]
0384B54C: 4c8b6c2418 mov r13, qword ptr [rsp + 0x18]
0384B551: a90000000c test eax, 0xc000000
0384B556: 753e jne 0x384b596
0384B558: 8b05ca8a3507 mov eax, dword ptr [rip + 0x7358aca]
0384B55E: 8b0b mov ecx, dword ptr [rbx]
0384B560: 0fb6cd movzx ecx, ch
0384B563: d1e8 shr eax, 1
0384B565: 39c1 cmp ecx, eax
0384B567: 0f872d040000 ja 0x384b99a
0384B56D: 418b842438210100 mov eax, dword ptr [r12 + 0x12138]
0384B575: 418b8c2440210100 mov ecx, dword ptr [r12 + 0x12140]
0384B57D: 31d2 xor edx, edx
0384B57F: 412b8c243c210100 sub ecx, dword ptr [r12 + 0x1213c]
0384B587: 0f42d0 cmovb edx, eax
0384B58A: d1e8 shr eax, 1
0384B58C: 01d1 add ecx, edx
0384B58E: 39c1 cmp ecx, eax
0384B590: 0f8704040000 ja 0x384b99a
0384B596: 48833d22e7b90600 cmp qword ptr [rip + 0x6b9e722], 0
0384B59E: 7405 je 0x384b5a5
0384B5A0: e85b4a7bfc call 0
0384B5A5: 488b05843b6c08 mov rax, qword ptr [rip + 0x86c3b84]
0384B5AC: 4c8b7c2440 mov r15, qword ptr [rsp + 0x40]
0384B5B1: 4c8ba424a0000000 mov r12, qword ptr [rsp + 0xa0]
0384B5B9: 488b5008 mov rdx, qword ptr [rax + 8]
0384B5BD: 4885d2 test rdx, rdx
0384B5C0: 7440 je 0x384b602
0384B5C2: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
0384B5C6: ffc9 dec ecx
0384B5C8: 663b0d8106f70a cmp cx, word ptr [rip + 0xaf70681]
0384B5CF: 7331 jae 0x384b602
0384B5D1: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
0384B5DA: 8b7018 mov esi, dword ptr [rax + 0x18]
0384B5DD: 488bb9d8ffffff mov rdi, qword ptr [rcx - 0x28]
0384B5E4: 8b481c mov ecx, dword ptr [rax + 0x1c]
0384B5E7: 48c1e120 shl rcx, 0x20
0384B5EB: c6872421010001 mov byte ptr [rdi + 0x12124], 1
0384B5F2: 4809f1 or rcx, rsi
0384B5F5: 31f6 xor esi, esi
0384B5F7: 41b88f000000 mov r8d, 0x8f
0384B5FD: e88e429ffc call 0x23f890
