062BB350: 55 push rbp
062BB351: 4889e5 mov rbp, rsp
062BB354: 4157 push r15
062BB356: 4156 push r14
062BB358: 4154 push r12
062BB35A: 53 push rbx
062BB35B: 4189f7 mov r15d, esi
062BB35E: 4189d6 mov r14d, edx
062BB361: 4189fc mov r12d, edi
062BB364: 418d470f lea eax, [r15 + 0xf]
062BB368: 4183c71e add r15d, 0x1e
062BB36C: 418d4e0f lea ecx, [r14 + 0xf]
062BB370: 85c0 test eax, eax
062BB372: 440f49f8 cmovns r15d, eax
062BB376: 4183c61e add r14d, 0x1e
062BB37A: 85c9 test ecx, ecx
062BB37C: 440f49f1 cmovns r14d, ecx
062BB380: 48833d38e9120400 cmp qword ptr [rip + 0x412e938], 0
062BB388: 7405 je 0x62bb38f
062BB38A: e8714cd4f9 call 0
062BB38F: 4c8b05a27d1105 mov r8, qword ptr [rip + 0x5117da2]
062BB396: 0fb60da37d1105 movzx ecx, byte ptr [rip + 0x5117da3]
062BB39D: ba0f090000 mov edx, 0x90f
062BB3A2: 64488b042500000000 mov rax, qword ptr fs:[0]
062BB3AB: 41c1ff04 sar r15d, 4
062BB3AF: 41c1fe04 sar r14d, 4
062BB3B3: 498bb0680c0000 mov rsi, qword ptr [r8 + 0xc68]
062BB3BA: 498bb8700c0000 mov rdi, qword ptr [r8 + 0xc70]
062BB3C1: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
062BB3C8: c4e268f70c8e bextr ecx, dword ptr [rsi + rcx*4], edx
062BB3CE: 4401e1 add ecx, r12d
062BB3D1: 488d0c49 lea rcx, [rcx + rcx*2]
062BB3D5: 488d0ccf lea rcx, [rdi + rcx*8]
062BB3D9: 48898b98210100 mov qword ptr [rbx + 0x12198], rcx
062BB3E0: 498b80600c0000 mov rax, qword ptr [r8 + 0xc60]
062BB3E7: 0fb64905 movzx ecx, byte ptr [rcx + 5]
062BB3EB: 488b04c8 mov rax, qword ptr [rax + rcx*8]
062BB3EF: 488b4b10 mov rcx, qword ptr [rbx + 0x10]
062BB3F3: 4839c1 cmp rcx, rax
062BB3F6: 0f8407010000 je 0x62bb503
062BB3FC: 48bafff0020070000000 movabs rdx, 0x700002f0ff
062BB406: 4885c0 test rax, rax
062BB409: 0f84ec000000 je 0x62bb4fb
062BB40F: 4885c9 test rcx, rcx
062BB412: 0f84e3000000 je 0x62bb4fb
062BB418: 488b91d0000000 mov rdx, qword ptr [rcx + 0xd0]
062BB41F: 4885d2 test rdx, rdx
062BB422: 7426 je 0x62bb44a
062BB424: 488bb0d0000000 mov rsi, qword ptr [rax + 0xd0]
062BB42B: 4885f6 test rsi, rsi
062BB42E: 741a je 0x62bb44a
062BB430: 488b12 mov rdx, qword ptr [rdx]
062BB433: 483b16 cmp rdx, qword ptr [rsi]
062BB436: 7512 jne 0x62bb44a
062BB438: 8a90f0000000 mov dl, byte ptr [rax + 0xf0]
062BB43E: 3a91f0000000 cmp dl, byte ptr [rcx + 0xf0]
062BB444: 7504 jne 0x62bb44a
062BB446: 31d2 xor edx, edx
062BB448: eb05 jmp 0x62bb44f
062BB44A: ba11100000 mov edx, 0x1011
062BB44F: 488bb1d8000000 mov rsi, qword ptr [rcx + 0xd8]
062BB456: 4885f6 test rsi, rsi
062BB459: 7424 je 0x62bb47f
062BB45B: 488bb8d8000000 mov rdi, qword ptr [rax + 0xd8]
062BB462: 4885ff test rdi, rdi
062BB465: 7418 je 0x62bb47f
062BB467: 488b36 mov rsi, qword ptr [rsi]
062BB46A: 483b37 cmp rsi, qword ptr [rdi]
062BB46D: 7510 jne 0x62bb47f
062BB46F: 408ab0f1000000 mov sil, byte ptr [rax + 0xf1]
062BB476: 403ab1f1000000 cmp sil, byte ptr [rcx + 0xf1]
062BB47D: 7407 je 0x62bb486
062BB47F: 4881ca22200000 or rdx, 0x2022
062BB486: 488bb1e0000000 mov rsi, qword ptr [rcx + 0xe0]
062BB48D: 4885f6 test rsi, rsi
062BB490: 7424 je 0x62bb4b6
062BB492: 488bb8e0000000 mov rdi, qword ptr [rax + 0xe0]
062BB499: 4885ff test rdi, rdi
062BB49C: 7418 je 0x62bb4b6
062BB49E: 488b36 mov rsi, qword ptr [rsi]
062BB4A1: 483b37 cmp rsi, qword ptr [rdi]
062BB4A4: 7510 jne 0x62bb4b6
062BB4A6: 408ab0f2000000 mov sil, byte ptr [rax + 0xf2]
062BB4AD: 403ab1f2000000 cmp sil, byte ptr [rcx + 0xf2]
062BB4B4: 7407 je 0x62bb4bd
062BB4B6: 4881ca44400000 or rdx, 0x4044
062BB4BD: 488bb1e8000000 mov rsi, qword ptr [rcx + 0xe8]
062BB4C4: 4885f6 test rsi, rsi
062BB4C7: 7424 je 0x62bb4ed
062BB4C9: 488bb8e8000000 mov rdi, qword ptr [rax + 0xe8]
062BB4D0: 4885ff test rdi, rdi
062BB4D3: 7418 je 0x62bb4ed
062BB4D5: 488b36 mov rsi, qword ptr [rsi]
062BB4D8: 483b37 cmp rsi, qword ptr [rdi]
062BB4DB: 7510 jne 0x62bb4ed
062BB4DD: 408ab0f3000000 mov sil, byte ptr [rax + 0xf3]
062BB4E4: 403ab1f3000000 cmp sil, byte ptr [rcx + 0xf3]
062BB4EB: 7407 je 0x62bb4f4
062BB4ED: 4881ca88800000 or rdx, 0x8088
062BB4F4: 4881ca00000200 or rdx, 0x20000
062BB4FB: 48894310 mov qword ptr [rbx + 0x10], rax
062BB4FF: 48095320 or qword ptr [rbx + 0x20], rdx
062BB503: 4889df mov rdi, rbx
062BB506: 4489fe mov esi, r15d
062BB509: 4489f2 mov edx, r14d
062BB50C: b901000000 mov ecx, 1
062BB511: c6832421010001 mov byte ptr [rbx + 0x12124], 1
062BB518: e8635666fa call 0x920b80
062BB51D: 4c8bb318210100 mov r14, qword ptr [rbx + 0x12118]
062BB524: 418b06 mov eax, dword ptr [r14]
062BB527: a90000000c test eax, 0xc000000
062BB52C: 7531 jne 0x62bb55f
062BB52E: 8b05f48a8e04 mov eax, dword ptr [rip + 0x48e8af4]
062BB534: 418b0e mov ecx, dword ptr [r14]
062BB537: 0fb6cd movzx ecx, ch
062BB53A: d1e8 shr eax, 1
062BB53C: 39c1 cmp ecx, eax
062BB53E: 7733 ja 0x62bb573
062BB540: 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
062BB546: 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
062BB54C: 31d2 xor edx, edx
062BB54E: 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
062BB554: 0f42d0 cmovb edx, eax
062BB557: d1e8 shr eax, 1
062BB559: 01d1 add ecx, edx
062BB55B: 39c1 cmp ecx, eax
062BB55D: 7714 ja 0x62bb573
062BB55F: 48c783d825010000000000 mov qword ptr [rbx + 0x125d8], 0
062BB56A: 5b pop rbx
062BB56B: 415c pop r12
062BB56D: 415e pop r14
062BB56F: 415f pop r15
062BB571: 5d pop rbp
062BB572: c3 ret
062BB573: 41bf0000000e mov r15d, 0xe000000
062BB579: 418b06 mov eax, dword ptr [r14]
062BB57C: 4421f8 and eax, r15d
062BB57F: 3d00000002 cmp eax, 0x2000000
062BB584: 740a je 0x62bb590
062BB586: 4c89f7 mov rdi, r14
062BB589: e8e2a205fb call 0x1315870
062BB58E: ebe9 jmp 0x62bb579
062BB590: 4889df mov rdi, rbx
062BB593: be01000000 mov esi, 1
062BB598: e8e3bbf3fa call 0x11f7180
062BB59D: ebc0 jmp 0x62bb55f
