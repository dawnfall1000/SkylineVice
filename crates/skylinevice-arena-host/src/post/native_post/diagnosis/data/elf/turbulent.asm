062BA480: 55 push rbp
062BA481: 4889e5 mov rbp, rsp
062BA484: 4157 push r15
062BA486: 4156 push r14
062BA488: 4155 push r13
062BA48A: 4154 push r12
062BA48C: 53 push rbx
062BA48D: 4883ec18 sub rsp, 0x18
062BA491: 488b0d10fb1204 mov rcx, qword ptr [rip + 0x412fb10]
062BA498: c5f857c0 vxorps xmm0, xmm0, xmm0
062BA49C: 488b01 mov rax, qword ptr [rcx]
062BA49F: 488945d0 mov qword ptr [rbp - 0x30], rax
062BA4A3: c5fa104e08 vmovss xmm1, dword ptr [rsi + 8]
062BA4A8: c5f82ec8 vucomiss xmm1, xmm0
062BA4AC: 0f8624060000 jbe 0x62baad6
062BA4B2: c5fa104e0c vmovss xmm1, dword ptr [rsi + 0xc]
062BA4B7: 4989f7 mov r15, rsi
062BA4BA: c5f82ec8 vucomiss xmm1, xmm0
062BA4BE: 0f8612060000 jbe 0x62baad6
062BA4C4: c4c17a104768 vmovss xmm0, dword ptr [r15 + 0x68]
062BA4CA: c5f057c9 vxorps xmm1, xmm1, xmm1
062BA4CE: c5f82ec1 vucomiss xmm0, xmm1
062BA4D2: 0f86fe050000 jbe 0x62baad6
062BA4D8: 41803f01 cmp byte ptr [r15], 1
062BA4DC: 0f85f4050000 jne 0x62baad6
062BA4E2: 48833dd6f7120400 cmp qword ptr [rip + 0x412f7d6], 0
062BA4EA: 4989d4 mov r12, rdx
062BA4ED: 4889fb mov rbx, rdi
062BA4F0: 7423 je 0x62ba515
062BA4F2: e8095bd4f9 call 0
062BA4F7: 644c8b2c2500000000 mov r13, qword ptr fs:[0]
062BA500: 4d8bb5d8ffffff mov r14, qword ptr [r13 - 0x28]
062BA507: e8f45ad4f9 call 0
062BA50C: 498b85d8ffffff mov rax, qword ptr [r13 - 0x28]
062BA513: eb13 jmp 0x62ba528
062BA515: 64488b042500000000 mov rax, qword ptr fs:[0]
062BA51E: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
062BA525: 4989c6 mov r14, rax
062BA528: 0fb70dc1ee4a08 movzx ecx, word ptr [rip + 0x84aeec1]
062BA52F: 66398828220100 cmp word ptr [rax + 0x12228], cx
062BA536: 740e je 0x62ba546
062BA538: 66898828220100 mov word ptr [rax + 0x12228], cx
062BA53F: 8088b223010020 or byte ptr [rax + 0x123b2], 0x20
062BA546: 48833d72f7120400 cmp qword ptr [rip + 0x412f772], 0
062BA54E: 7415 je 0x62ba565
062BA550: e8ab5ad4f9 call 0
062BA555: 64488b042500000000 mov rax, qword ptr fs:[0]
062BA55E: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
062BA565: 4883b810220100ff cmp qword ptr [rax + 0x12210], -1
062BA56D: 7412 je 0x62ba581
062BA56F: 48c78010220100ffffffff mov qword ptr [rax + 0x12210], 0xffffffffffffffff
062BA57A: 8088b223010020 or byte ptr [rax + 0x123b2], 0x20
062BA581: 48833d37f7120400 cmp qword ptr [rip + 0x412f737], 0
062BA589: 7415 je 0x62ba5a0
062BA58B: e8705ad4f9 call 0
062BA590: 64488b042500000000 mov rax, qword ptr fs:[0]
062BA599: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
062BA5A0: 81b818220100ff000000 cmp dword ptr [rax + 0x12218], 0xff
062BA5AA: 7435 je 0x62ba5e1
062BA5AC: b9ff000000 mov ecx, 0xff
062BA5B1: 48c7c2fffffffd mov rdx, 0xfffffffffdffffff
062BA5B8: 898818220100 mov dword ptr [rax + 0x12218], ecx
062BA5BE: 31c9 xor ecx, ecx
062BA5C0: 81b888220100ff000000 cmp dword ptr [rax + 0x12288], 0xff
062BA5CA: 0f95c1 setne cl
062BA5CD: 482390b0230100 and rdx, qword ptr [rax + 0x123b0]
062BA5D4: c1e119 shl ecx, 0x19
062BA5D7: 4809d1 or rcx, rdx
062BA5DA: 488988b0230100 mov qword ptr [rax + 0x123b0], rcx
062BA5E1: 488b5318 mov rdx, qword ptr [rbx + 0x18]
062BA5E5: 4c89ff mov rdi, r15
062BA5E8: 488b4208 mov rax, qword ptr [rdx + 8]
062BA5EC: 488955c0 mov qword ptr [rbp - 0x40], rdx
062BA5F0: 8a5212 mov dl, byte ptr [rdx + 0x12]
062BA5F3: 0fb74838 movzx ecx, word ptr [rax + 0x38]
062BA5F7: 0fb7403a movzx eax, word ptr [rax + 0x3a]
062BA5FB: d0ea shr dl, 1
062BA5FD: 80e20f and dl, 0xf
062BA600: c4e26bf7c9 shrx ecx, ecx, edx
062BA605: c4e26bf7c0 shrx eax, eax, edx
062BA60A: 83f901 cmp ecx, 1
062BA60D: 83d100 adc ecx, 0
062BA610: 83f801 cmp eax, 1
062BA613: c5ea2ac1 vcvtsi2ss xmm0, xmm2, ecx
062BA617: 83d000 adc eax, 0
062BA61A: c5ea2ac8 vcvtsi2ss xmm1, xmm2, eax
062BA61E: e8bd050000 call 0x62babe0
062BA623: 488b4330 mov rax, qword ptr [rbx + 0x30]
062BA627: 4885c0 test rax, rax
062BA62A: 7503 jne 0x62ba62f
062BA62C: 488b03 mov rax, qword ptr [rbx]
062BA62F: 488b5008 mov rdx, qword ptr [rax + 8]
062BA633: 4885d2 test rdx, rdx
062BA636: 7434 je 0x62ba66c
062BA638: 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
062BA63C: ffc9 dec ecx
062BA63E: 663b0d0b165008 cmp cx, word ptr [rip + 0x850160b]
062BA645: 7325 jae 0x62ba66c
062BA647: 8b481c mov ecx, dword ptr [rax + 0x1c]
062BA64A: 8b7018 mov esi, dword ptr [rax + 0x18]
062BA64D: 4c89f7 mov rdi, r14
062BA650: 41b883000000 mov r8d, 0x83
062BA656: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
062BA65E: 48c1e120 shl rcx, 0x20
062BA662: 4809f1 or rcx, rsi
062BA665: 31f6 xor esi, esi
062BA667: e82452f8f9 call 0x23f890
062BA66C: 4d85e4 test r12, r12
062BA66F: 7436 je 0x62ba6a7
062BA671: 410fb7442412 movzx eax, word ptr [r12 + 0x12]
062BA677: ffc8 dec eax
062BA679: 663b05d0155008 cmp ax, word ptr [rip + 0x85015d0]
062BA680: 7325 jae 0x62ba6a7
062BA682: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062BA68C: 4c89f7 mov rdi, r14
062BA68F: 4c89e2 mov rdx, r12
062BA692: 41b883000000 mov r8d, 0x83
062BA698: 31f6 xor esi, esi
062BA69A: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
062BA6A2: e8e951f8f9 call 0x23f890
062BA6A7: 0fb705b6dba606 movzx eax, word ptr [rip + 0x6a6dbb6]
062BA6AE: 488b4b30 mov rcx, qword ptr [rbx + 0x30]
062BA6B2: 4885c9 test rcx, rcx
062BA6B5: 7503 jne 0x62ba6ba
062BA6B7: 488b0b mov rcx, qword ptr [rbx]
062BA6BA: 4885c9 test rcx, rcx
062BA6BD: 740a je 0x62ba6c9
062BA6BF: 488b4908 mov rcx, qword ptr [rcx + 8]
062BA6C3: 488b4928 mov rcx, qword ptr [rcx + 0x28]
062BA6C7: eb02 jmp 0x62ba6cb
062BA6C9: 31c9 xor ecx, ecx
062BA6CB: 4885c0 test rax, rax
062BA6CE: 743b je 0x62ba70b
062BA6D0: 4189c5 mov r13d, eax
062BA6D3: 41c1ed02 shr r13d, 2
062BA6D7: 4b394cee40 cmp qword ptr [r14 + r13*8 + 0x40], rcx
062BA6DC: 742d je 0x62ba70b
062BA6DE: 4b894cee40 mov qword ptr [r14 + r13*8 + 0x40], rcx
062BA6E3: 2403 and al, 3
062BA6E5: b901000000 mov ecx, 1
062BA6EA: 4c89f7 mov rdi, r14
062BA6ED: 4c89ee mov rsi, r13
062BA6F0: 31d2 xor edx, edx
062BA6F2: c4e2f9f7c1 shlx rax, rcx, rax
062BA6F7: 49094620 or qword ptr [r14 + 0x20], rax
062BA6FB: e8d03967fa call 0x92e0d0
062BA700: 6643c7846e006200000000 mov word ptr [r14 + r13*2 + 0x6200], 0
062BA70B: 0fb70554dba606 movzx eax, word ptr [rip + 0x6a6db54]
062BA712: 4d85e4 test r12, r12
062BA715: 7507 jne 0x62ba71e
062BA717: 4c8b25d2f74a08 mov r12, qword ptr [rip + 0x84af7d2]
062BA71E: 4d85e4 test r12, r12
062BA721: 7407 je 0x62ba72a
062BA723: 498b4c2428 mov rcx, qword ptr [r12 + 0x28]
062BA728: eb02 jmp 0x62ba72c
062BA72A: 31c9 xor ecx, ecx
062BA72C: 4885c0 test rax, rax
062BA72F: 743b je 0x62ba76c
062BA731: 4189c4 mov r12d, eax
062BA734: 41c1ec02 shr r12d, 2
062BA738: 4b394ce640 cmp qword ptr [r14 + r12*8 + 0x40], rcx
062BA73D: 742d je 0x62ba76c
062BA73F: 4b894ce640 mov qword ptr [r14 + r12*8 + 0x40], rcx
062BA744: 2403 and al, 3
062BA746: b901000000 mov ecx, 1
062BA74B: 4c89f7 mov rdi, r14
062BA74E: 4c89e6 mov rsi, r12
062BA751: 31d2 xor edx, edx
062BA753: c4e2f9f7c1 shlx rax, rcx, rax
062BA758: 49094620 or qword ptr [r14 + 0x20], rax
062BA75C: e86f3967fa call 0x92e0d0
062BA761: 6643c78466006200000000 mov word ptr [r14 + r12*2 + 0x6200], 0
062BA76C: 48833d4cf5120400 cmp qword ptr [rip + 0x412f54c], 0
062BA774: 7405 je 0x62ba77b
062BA776: e88558d4f9 call 0
062BA77B: 644c8b2c2500000000 mov r13, qword ptr fs:[0]
062BA784: 488b45c0 mov rax, qword ptr [rbp - 0x40]
062BA788: 488d55c8 lea rdx, [rbp - 0x38]
062BA78C: be01000000 mov esi, 1
062BA791: b901000000 mov ecx, 1
062BA796: 4d8ba5d8ffffff mov r12, qword ptr [r13 - 0x28]
062BA79D: 488902 mov qword ptr [rdx], rax
062BA7A0: 4c89e7 mov rdi, r12
062BA7A3: e89815f3fa call 0x11ebd40
062BA7A8: 4c89e7 mov rdi, r12
062BA7AB: ba01000000 mov edx, 1
062BA7B0: 31f6 xor esi, esi
062BA7B2: 31c9 xor ecx, ecx
062BA7B4: e81712f3fa call 0x11eb9d0
062BA7B9: b001 mov al, 1
062BA7BB: 418884242c220100 mov byte ptr [r12 + 0x1222c], al
062BA7C3: 41808c24b223010040 or byte ptr [r12 + 0x123b2], 0x40
062BA7CC: 4188842424210100 mov byte ptr [r12 + 0x12124], al
062BA7D4: 4c8d25c5d6a606 lea r12, [rip + 0x6a6d6c5]
062BA7DB: 49634764 movsxd rax, dword ptr [r15 + 0x64]
062BA7DF: 498bbdd8ffffff mov rdi, qword ptr [r13 - 0x28]
062BA7E6: 498bb4c4d8030000 mov rsi, qword ptr [r12 + rax*8 + 0x3d8]
062BA7EE: e8ed41f3fa call 0x11ee9e0
062BA7F3: 49634764 movsxd rax, dword ptr [r15 + 0x64]
062BA7F7: 488b3d42daa606 mov rdi, qword ptr [rip + 0x6a6da42]
062BA7FE: 4c89f6 mov rsi, r14
062BA801: 31c9 xor ecx, ecx
062BA803: 420fb69420a8030000 movzx edx, byte ptr [rax + r12 + 0x3a8]
062BA80C: e87f38f2fa call 0x11de090
062BA811: 4180be2d22010004 cmp byte ptr [r14 + 0x1222d], 4
062BA819: 7430 je 0x62ba84b
062BA81B: 41c6862d22010004 mov byte ptr [r14 + 0x1222d], 4
062BA823: 31c0 xor eax, eax
062BA825: 48c7c1fffffbff mov rcx, 0xfffffffffffbffff
062BA82C: 4180be9d22010004 cmp byte ptr [r14 + 0x1229d], 4
062BA834: 0f95c0 setne al
062BA837: 49238eb0230100 and rcx, qword ptr [r14 + 0x123b0]
062BA83E: c1e012 shl eax, 0x12
062BA841: 4809c8 or rax, rcx
062BA844: 498986b0230100 mov qword ptr [r14 + 0x123b0], rax
062BA84B: 4983bec824010000 cmp qword ptr [r14 + 0x124c8], 0
062BA853: 7413 je 0x62ba868
062BA855: 49c786c824010000000000 mov qword ptr [r14 + 0x124c8], 0
062BA860: 41808eb323010001 or byte ptr [r14 + 0x123b3], 1
062BA868: 4983bed021010000 cmp qword ptr [r14 + 0x121d0], 0
062BA870: 7413 je 0x62ba885
062BA872: 49c786d021010000000000 mov qword ptr [r14 + 0x121d0], 0
062BA87D: 41808eb223010080 or byte ptr [r14 + 0x123b2], 0x80
062BA885: 4183bec023010000 cmp dword ptr [r14 + 0x123c0], 0
062BA88D: 0f849c000000 je 0x62ba92f
062BA893: c5f857c0 vxorps xmm0, xmm0, xmm0
062BA897: c4c17c118690230100 vmovups ymmword ptr [r14 + 0x12390], ymm0
062BA8A0: c4c17c118670230100 vmovups ymmword ptr [r14 + 0x12370], ymm0
062BA8A9: c4c17c118650230100 vmovups ymmword ptr [r14 + 0x12350], ymm0
062BA8B2: c4c17c118630230100 vmovups ymmword ptr [r14 + 0x12330], ymm0
062BA8BB: c4c17c118610230100 vmovups ymmword ptr [r14 + 0x12310], ymm0
062BA8C4: c4c17c1186f0220100 vmovups ymmword ptr [r14 + 0x122f0], ymm0
062BA8CD: c4c17c1186d0220100 vmovups ymmword ptr [r14 + 0x122d0], ymm0
062BA8D6: c4c17c1186b0220100 vmovups ymmword ptr [r14 + 0x122b0], ymm0
062BA8DF: c4c17c1186c8230100 vmovups ymmword ptr [r14 + 0x123c8], ymm0
062BA8E8: c4c17c1186e8230100 vmovups ymmword ptr [r14 + 0x123e8], ymm0
062BA8F1: c4c17c118608240100 vmovups ymmword ptr [r14 + 0x12408], ymm0
062BA8FA: c4c17c118628240100 vmovups ymmword ptr [r14 + 0x12428], ymm0
062BA903: c4c17c118648240100 vmovups ymmword ptr [r14 + 0x12448], ymm0
062BA90C: c4c17c118668240100 vmovups ymmword ptr [r14 + 0x12468], ymm0
062BA915: c4c17c118688240100 vmovups ymmword ptr [r14 + 0x12488], ymm0
062BA91E: c4c17c1186a8240100 vmovups ymmword ptr [r14 + 0x124a8], ymm0
062BA927: 41808eb323010020 or byte ptr [r14 + 0x123b3], 0x20
062BA92F: 4c89f7 mov rdi, r14
062BA932: be03000000 mov esi, 3
062BA937: 31d2 xor edx, edx
062BA939: 41c786c023010000000000 mov dword ptr [r14 + 0x123c0], 0
062BA944: e8e73edbf9 call 0x6e830
062BA949: 4d8bbe18210100 mov r15, qword ptr [r14 + 0x12118]
062BA950: 418b07 mov eax, dword ptr [r15]
062BA953: a90000000c test eax, 0xc000000
062BA958: 753c jne 0x62ba996
062BA95A: 8b05c8968e04 mov eax, dword ptr [rip + 0x48e96c8]
062BA960: 418b0f mov ecx, dword ptr [r15]
062BA963: 0fb6cd movzx ecx, ch
062BA966: d1e8 shr eax, 1
062BA968: 39c1 cmp ecx, eax
062BA96A: 0f8706020000 ja 0x62bab76
062BA970: 418b8638210100 mov eax, dword ptr [r14 + 0x12138]
062BA977: 418b8e40210100 mov ecx, dword ptr [r14 + 0x12140]
062BA97E: 31d2 xor edx, edx
062BA980: 412b8e3c210100 sub ecx, dword ptr [r14 + 0x1213c]
062BA987: 0f42d0 cmovb edx, eax
062BA98A: d1e8 shr eax, 1
062BA98C: 01d1 add ecx, edx
062BA98E: 39c1 cmp ecx, eax
062BA990: 0f87e0010000 ja 0x62bab76
062BA996: 498b86d8250100 mov rax, qword ptr [r14 + 0x125d8]
062BA99D: 4885c0 test rax, rax
062BA9A0: 747b je 0x62baa1d
062BA9A2: 0fb6400a movzx eax, byte ptr [rax + 0xa]
062BA9A6: a80f test al, 0xf
062BA9A8: 7473 je 0x62baa1d
062BA9AA: a801 test al, 1
062BA9AC: 0f8586010000 jne 0x62bab38
062BA9B2: a802 test al, 2
062BA9B4: 0f8538010000 jne 0x62baaf2
062BA9BA: a808 test al, 8
062BA9BC: 7439 je 0x62ba9f7
062BA9BE: 418b96e8250100 mov edx, dword ptr [r14 + 0x125e8]
062BA9C5: 41399618220100 cmp dword ptr [r14 + 0x12218], edx
062BA9CC: 7429 je 0x62ba9f7
062BA9CE: 41899618220100 mov dword ptr [r14 + 0x12218], edx
062BA9D5: 498b8eb0230100 mov rcx, qword ptr [r14 + 0x123b0]
062BA9DC: 41399688220100 cmp dword ptr [r14 + 0x12288], edx
062BA9E3: 0f84e1010000 je 0x62babca
062BA9E9: 4881c900000002 or rcx, 0x2000000
062BA9F0: 49898eb0230100 mov qword ptr [r14 + 0x123b0], rcx
062BA9F7: a804 test al, 4
062BA9F9: 7422 je 0x62baa1d
062BA9FB: 410fb786e4250100 movzx eax, word ptr [r14 + 0x125e4]
062BAA03: 6641398628220100 cmp word ptr [r14 + 0x12228], ax
062BAA0B: 7410 je 0x62baa1d
062BAA0D: 6641898628220100 mov word ptr [r14 + 0x12228], ax
062BAA15: 41808eb223010020 or byte ptr [r14 + 0x123b2], 0x20
062BAA1D: 48833d9bf2120400 cmp qword ptr [rip + 0x412f29b], 0
062BAA25: 49c786d825010000000000 mov qword ptr [r14 + 0x125d8], 0
062BAA30: 7405 je 0x62baa37
062BAA32: e8c955d4f9 call 0
062BAA37: 64488b042500000000 mov rax, qword ptr fs:[0]
062BAA40: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
062BAA47: 80b82c22010001 cmp byte ptr [rax + 0x1222c], 1
062BAA4E: 7507 jne 0x62baa57
062BAA50: c6802c22010000 mov byte ptr [rax + 0x1222c], 0
062BAA57: 64488b042500000000 mov rax, qword ptr fs:[0]
062BAA60: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
062BAA67: 4883b8e021010000 cmp qword ptr [rax + 0x121e0], 0
062BAA6F: 7434 je 0x62baaa5
062BAA71: 48c780e021010000000000 mov qword ptr [rax + 0x121e0], 0
062BAA7C: 4883b85022010000 cmp qword ptr [rax + 0x12250], 0
062BAA84: 488b88b0230100 mov rcx, qword ptr [rax + 0x123b0]
062BAA8B: 0f8427010000 je 0x62babb8
062BAA91: 48ba0000b98004000000 movabs rdx, 0x480b90000
062BAA9B: 4809d1 or rcx, rdx
062BAA9E: 488988b0230100 mov qword ptr [rax + 0x123b0], rcx
062BAAA5: 488b4318 mov rax, qword ptr [rbx + 0x18]
062BAAA9: 488b4b10 mov rcx, qword ptr [rbx + 0x10]
062BAAAD: c5f81003 vmovups xmm0, xmmword ptr [rbx]
062BAAB1: 488903 mov qword ptr [rbx], rax
062BAAB4: c5f8104b20 vmovups xmm1, xmmword ptr [rbx + 0x20]
062BAAB9: c5f8114318 vmovups xmmword ptr [rbx + 0x18], xmm0
062BAABE: c5f8114b08 vmovups xmmword ptr [rbx + 8], xmm1
062BAAC3: 48894b28 mov qword ptr [rbx + 0x28], rcx
062BAAC7: 488b0ddaf41204 mov rcx, qword ptr [rip + 0x412f4da]
062BAACE: 48c7433000000000 mov qword ptr [rbx + 0x30], 0
062BAAD6: 488b01 mov rax, qword ptr [rcx]
062BAAD9: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
062BAADD: 0f85c2000000 jne 0x62baba5
062BAAE3: 4883c418 add rsp, 0x18
062BAAE7: 5b pop rbx
062BAAE8: 415c pop r12
062BAAEA: 415d pop r13
062BAAEC: 415e pop r14
062BAAEE: 415f pop r15
062BAAF0: 5d pop rbp
062BAAF1: c3 ret
062BAAF2: 410fb796e2250100 movzx edx, word ptr [r14 + 0x125e2]
062BAAFA: 664139961e220100 cmp word ptr [r14 + 0x1221e], dx
062BAB02: 0f84b2feffff je 0x62ba9ba
062BAB08: 664189961e220100 mov word ptr [r14 + 0x1221e], dx
062BAB10: 498b8eb0230100 mov rcx, qword ptr [r14 + 0x123b0]
062BAB17: 664139968e220100 cmp word ptr [r14 + 0x1228e], dx
062BAB1F: 0f8487000000 je 0x62babac
062BAB25: 4881c900001000 or rcx, 0x100000
062BAB2C: 49898eb0230100 mov qword ptr [r14 + 0x123b0], rcx
062BAB33: e982feffff jmp 0x62ba9ba
062BAB38: 418a96e0250100 mov dl, byte ptr [r14 + 0x125e0]
062BAB3F: 4138961c220100 cmp byte ptr [r14 + 0x1221c], dl
062BAB46: 0f8466feffff je 0x62ba9b2
062BAB4C: 4188961c220100 mov byte ptr [r14 + 0x1221c], dl
062BAB53: 498b8eb0230100 mov rcx, qword ptr [r14 + 0x123b0]
062BAB5A: 4138968c220100 cmp byte ptr [r14 + 0x1228c], dl
062BAB61: 7473 je 0x62babd6
062BAB63: 4881c900000800 or rcx, 0x80000
062BAB6A: 49898eb0230100 mov qword ptr [r14 + 0x123b0], rcx
062BAB71: e93cfeffff jmp 0x62ba9b2
062BAB76: 41bc0000000e mov r12d, 0xe000000
062BAB7C: 418b07 mov eax, dword ptr [r15]
062BAB7F: 4421e0 and eax, r12d
062BAB82: 3d00000002 cmp eax, 0x2000000
062BAB87: 740a je 0x62bab93
062BAB89: 4c89ff mov rdi, r15
062BAB8C: e8dfac05fb call 0x1315870
062BAB91: ebe9 jmp 0x62bab7c
062BAB93: 4c89f7 mov rdi, r14
062BAB96: be01000000 mov esi, 1
062BAB9B: e8e0c5f3fa call 0x11f7180
062BABA0: e9f1fdffff jmp 0x62ba996
062BABA5: e856deca02 call 0x8f68a00
062BABAA: 0f0b ud2
062BABAC: 4881e1ffffefff and rcx, 0xffffffffffefffff
062BABB3: e974ffffff jmp 0x62bab2c
062BABB8: 48baffff467ff3ffffff movabs rdx, 0xfffffff37f46ffff
062BABC2: 4821d1 and rcx, rdx
062BABC5: e9d4feffff jmp 0x62baa9e
062BABCA: 4881e1fffffffd and rcx, 0xfffffffffdffffff
062BABD1: e91afeffff jmp 0x62ba9f0
062BABD6: 4881e1fffff7ff and rcx, 0xfffffffffff7ffff
062BABDD: eb8b jmp 0x62bab6a
