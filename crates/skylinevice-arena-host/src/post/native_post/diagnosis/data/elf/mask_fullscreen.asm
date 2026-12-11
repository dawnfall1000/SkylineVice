0646CA00: 55 push rbp
0646CA01: 4889e5 mov rbp, rsp
0646CA04: 4157 push r15
0646CA06: 4156 push r14
0646CA08: 4155 push r13
0646CA0A: 4154 push r12
0646CA0C: 53 push rbx
0646CA0D: 4883ec38 sub rsp, 0x38
0646CA11: 488b0590d5f703 mov rax, qword ptr [rip + 0x3f7d590]
0646CA18: 48833da0d2f70300 cmp qword ptr [rip + 0x3f7d2a0], 0
0646CA20: 4889cb mov rbx, rcx
0646CA23: 4989d6 mov r14, rdx
0646CA26: 4989f7 mov r15, rsi
0646CA29: 4989fd mov r13, rdi
0646CA2C: 488b00 mov rax, qword ptr [rax]
0646CA2F: 488945d0 mov qword ptr [rbp - 0x30], rax
0646CA33: 7405 je 0x646ca3a
0646CA35: e8c635b9f9 call 0
0646CA3A: 64488b042500000000 mov rax, qword ptr fs:[0]
0646CA43: 4c8ba0d8ffffff mov r12, qword ptr [rax - 0x28]
0646CA4A: 0fb7059fc92f08 movzx eax, word ptr [rip + 0x82fc99f]
0646CA51: 664139842428220100 cmp word ptr [r12 + 0x12228], ax
0646CA5A: 7412 je 0x646ca6e
0646CA5C: 664189842428220100 mov word ptr [r12 + 0x12228], ax
0646CA65: 41808c24b223010020 or byte ptr [r12 + 0x123b2], 0x20
0646CA6E: 48833d4ad2f70300 cmp qword ptr [rip + 0x3f7d24a], 0
0646CA76: 7415 je 0x646ca8d
0646CA78: e88335b9f9 call 0
0646CA7D: 64488b042500000000 mov rax, qword ptr fs:[0]
0646CA86: 4c8ba0d8ffffff mov r12, qword ptr [rax - 0x28]
0646CA8D: 4983bc2410220100ff cmp qword ptr [r12 + 0x12210], -1
0646CA96: 7415 je 0x646caad
0646CA98: 49c7842410220100ffffffff mov qword ptr [r12 + 0x12210], 0xffffffffffffffff
0646CAA4: 41808c24b223010020 or byte ptr [r12 + 0x123b2], 0x20
0646CAAD: 48833d0bd2f70300 cmp qword ptr [rip + 0x3f7d20b], 0
0646CAB5: 7415 je 0x646cacc
0646CAB7: e84435b9f9 call 0
0646CABC: 64488b042500000000 mov rax, qword ptr fs:[0]
0646CAC5: 4c8ba0d8ffffff mov r12, qword ptr [rax - 0x28]
0646CACC: 4181bc2418220100ff000000 cmp dword ptr [r12 + 0x12218], 0xff
0646CAD8: 743b je 0x646cb15
0646CADA: b8ff000000 mov eax, 0xff
0646CADF: 48c7c1fffffffd mov rcx, 0xfffffffffdffffff
0646CAE6: 4189842418220100 mov dword ptr [r12 + 0x12218], eax
0646CAEE: 31c0 xor eax, eax
0646CAF0: 4181bc2488220100ff000000 cmp dword ptr [r12 + 0x12288], 0xff
0646CAFC: 0f95c0 setne al
0646CAFF: 49238c24b0230100 and rcx, qword ptr [r12 + 0x123b0]
0646CB07: c1e019 shl eax, 0x19
0646CB0A: 4809c8 or rax, rcx
0646CB0D: 49898424b0230100 mov qword ptr [r12 + 0x123b0], rax
0646CB15: 48833da3d1f70300 cmp qword ptr [rip + 0x3f7d1a3], 0
0646CB1D: 7415 je 0x646cb34
0646CB1F: e8dc34b9f9 call 0
0646CB24: 64488b042500000000 mov rax, qword ptr fs:[0]
0646CB2D: 4c8ba0d8ffffff mov r12, qword ptr [rax - 0x28]
0646CB34: 0fb705dd53a605 movzx eax, word ptr [rip + 0x5a653dd]
0646CB3B: 4d85ed test r13, r13
0646CB3E: 7406 je 0x646cb46
0646CB40: 498b4d28 mov rcx, qword ptr [r13 + 0x28]
0646CB44: eb02 jmp 0x646cb48
0646CB46: 31c9 xor ecx, ecx
0646CB48: 4885c0 test rax, rax
0646CB4B: 743c je 0x646cb89
0646CB4D: 4189c5 mov r13d, eax
0646CB50: 41c1ed02 shr r13d, 2
0646CB54: 4b394cec40 cmp qword ptr [r12 + r13*8 + 0x40], rcx
0646CB59: 742e je 0x646cb89
0646CB5B: 4b894cec40 mov qword ptr [r12 + r13*8 + 0x40], rcx
0646CB60: 2403 and al, 3
0646CB62: b901000000 mov ecx, 1
0646CB67: 4c89e7 mov rdi, r12
0646CB6A: 4c89ee mov rsi, r13
0646CB6D: 31d2 xor edx, edx
0646CB6F: c4e2f9f7c1 shlx rax, rcx, rax
0646CB74: 4909442420 or qword ptr [r12 + 0x20], rax
0646CB79: e852154cfa call 0x92e0d0
0646CB7E: 6643c7846c006200000000 mov word ptr [r12 + r13*2 + 0x6200], 0
0646CB89: 48833d2fd1f70300 cmp qword ptr [rip + 0x3f7d12f], 0
0646CB91: 7405 je 0x646cb98
0646CB93: e86834b9f9 call 0
0646CB98: 0fb7057b53a605 movzx eax, word ptr [rip + 0x5a6537b]
0646CB9F: 4d85ff test r15, r15
0646CBA2: 7406 je 0x646cbaa
0646CBA4: 498b4f28 mov rcx, qword ptr [r15 + 0x28]
0646CBA8: eb02 jmp 0x646cbac
0646CBAA: 31c9 xor ecx, ecx
0646CBAC: 4885c0 test rax, rax
0646CBAF: 744b je 0x646cbfc
0646CBB1: 64488b142500000000 mov rdx, qword ptr fs:[0]
0646CBBA: 4189c4 mov r12d, eax
0646CBBD: 41c1ec02 shr r12d, 2
0646CBC1: 4c8bbad8ffffff mov r15, qword ptr [rdx - 0x28]
0646CBC8: 4b394ce740 cmp qword ptr [r15 + r12*8 + 0x40], rcx
0646CBCD: 742d je 0x646cbfc
0646CBCF: 4b894ce740 mov qword ptr [r15 + r12*8 + 0x40], rcx
0646CBD4: 2403 and al, 3
0646CBD6: b901000000 mov ecx, 1
0646CBDB: 4c89ff mov rdi, r15
0646CBDE: 4c89e6 mov rsi, r12
0646CBE1: 31d2 xor edx, edx
0646CBE3: c4e2f9f7c1 shlx rax, rcx, rax
0646CBE8: 49094720 or qword ptr [r15 + 0x20], rax
0646CBEC: e8df144cfa call 0x92e0d0
0646CBF1: 6643c78467006200000000 mov word ptr [r15 + r12*2 + 0x6200], 0
0646CBFC: 48c745b800000000 mov qword ptr [rbp - 0x48], 0
0646CC04: 48833db4d0f70300 cmp qword ptr [rip + 0x3f7d0b4], 0
0646CC0C: c4c1781006 vmovups xmm0, xmmword ptr [r14]
0646CC11: c5f81145a0 vmovups xmmword ptr [rbp - 0x60], xmm0
0646CC16: 498b4610 mov rax, qword ptr [r14 + 0x10]
0646CC1A: 488945b0 mov qword ptr [rbp - 0x50], rax
0646CC1E: 7405 je 0x646cc25
0646CC20: e8db33b9f9 call 0
0646CC25: 0fb735dc52a605 movzx esi, word ptr [rip + 0x5a652dc]
0646CC2C: 4885f6 test rsi, rsi
0646CC2F: 7441 je 0x646cc72
0646CC31: 64488b042500000000 mov rax, qword ptr fs:[0]
0646CC3A: 4189f7 mov r15d, esi
0646CC3D: 488d55a0 lea rdx, [rbp - 0x60]
0646CC41: b920000000 mov ecx, 0x20
0646CC46: 41c1ef02 shr r15d, 2
0646CC4A: 4c8bb0d8ffffff mov r14, qword ptr [rax - 0x28]
0646CC51: 4c89f7 mov rdi, r14
0646CC54: e8c738c2f9 call 0x90520
0646CC59: 4c89f7 mov rdi, r14
0646CC5C: 4c89fe mov rsi, r15
0646CC5F: 4889c2 mov rdx, rax
0646CC62: e8693c4cfa call 0x9308d0
0646CC67: 6643c7847e807000000000 mov word ptr [r14 + r15*2 + 0x7080], 0
0646CC72: 48833d46d0f70300 cmp qword ptr [rip + 0x3f7d046], 0
0646CC7A: 7405 je 0x646cc81
0646CC7C: e87f33b9f9 call 0
0646CC81: 644c8b3c2500000000 mov r15, qword ptr fs:[0]
0646CC8A: 31f6 xor esi, esi
0646CC8C: 4885db test rbx, rbx
0646CC8F: 488d55c8 lea rdx, [rbp - 0x38]
0646CC93: b901000000 mov ecx, 1
0646CC98: 400f95c6 setne sil
0646CC9C: 48891a mov qword ptr [rdx], rbx
0646CC9F: 4d8bb7d8ffffff mov r14, qword ptr [r15 - 0x28]
0646CCA6: 4c89f7 mov rdi, r14
0646CCA9: e892f0d7fa call 0x11ebd40
0646CCAE: 4c89f7 mov rdi, r14
0646CCB1: ba01000000 mov edx, 1
0646CCB6: 31f6 xor esi, esi
0646CCB8: 31c9 xor ecx, ecx
0646CCBA: e811edd7fa call 0x11eb9d0
0646CCBF: b001 mov al, 1
0646CCC1: 4188862c220100 mov byte ptr [r14 + 0x1222c], al
0646CCC8: 41808eb223010040 or byte ptr [r14 + 0x123b2], 0x40
0646CCD0: 41888624210100 mov byte ptr [r14 + 0x12124], al
0646CCD7: 488b358a54a605 mov rsi, qword ptr [rip + 0x5a6548a]
0646CCDE: 498bbfd8ffffff mov rdi, qword ptr [r15 - 0x28]
0646CCE5: e8f61cd8fa call 0x11ee9e0
0646CCEA: 48833dcecff70300 cmp qword ptr [rip + 0x3f7cfce], 0
0646CCF2: 4c8b35df51a605 mov r14, qword ptr [rip + 0x5a651df]
0646CCF9: 742d je 0x646cd28
0646CCFB: e80033b9f9 call 0
0646CD00: 64488b042500000000 mov rax, qword ptr fs:[0]
0646CD09: 0fb615f451a605 movzx edx, byte ptr [rip + 0x5a651f4]
0646CD10: 4c89f7 mov rdi, r14
0646CD13: 31c9 xor ecx, ecx
0646CD15: 488bb0d8ffffff mov rsi, qword ptr [rax - 0x28]
0646CD1C: e86f13d7fa call 0x11de090
0646CD21: e8da32b9f9 call 0
0646CD26: eb21 jmp 0x646cd49
0646CD28: 64488b042500000000 mov rax, qword ptr fs:[0]
0646CD31: 0fb615cc51a605 movzx edx, byte ptr [rip + 0x5a651cc]
0646CD38: 4c89f7 mov rdi, r14
0646CD3B: 31c9 xor ecx, ecx
0646CD3D: 488bb0d8ffffff mov rsi, qword ptr [rax - 0x28]
0646CD44: e84713d7fa call 0x11de090
0646CD49: 64488b042500000000 mov rax, qword ptr fs:[0]
0646CD52: 4c8bb0d8ffffff mov r14, qword ptr [rax - 0x28]
0646CD59: 4180be2d22010004 cmp byte ptr [r14 + 0x1222d], 4
0646CD61: 7430 je 0x646cd93
0646CD63: 41c6862d22010004 mov byte ptr [r14 + 0x1222d], 4
0646CD6B: 31c0 xor eax, eax
0646CD6D: 48c7c1fffffbff mov rcx, 0xfffffffffffbffff
0646CD74: 4180be9d22010004 cmp byte ptr [r14 + 0x1229d], 4
0646CD7C: 0f95c0 setne al
0646CD7F: 49238eb0230100 and rcx, qword ptr [r14 + 0x123b0]
0646CD86: c1e012 shl eax, 0x12
0646CD89: 4809c8 or rax, rcx
0646CD8C: 498986b0230100 mov qword ptr [r14 + 0x123b0], rax
0646CD93: 48833d25cff70300 cmp qword ptr [rip + 0x3f7cf25], 0
0646CD9B: 7415 je 0x646cdb2
0646CD9D: e85e32b9f9 call 0
0646CDA2: 64488b042500000000 mov rax, qword ptr fs:[0]
0646CDAB: 4c8bb0d8ffffff mov r14, qword ptr [rax - 0x28]
0646CDB2: 4983bed021010000 cmp qword ptr [r14 + 0x121d0], 0
0646CDBA: 7413 je 0x646cdcf
0646CDBC: 49c786d021010000000000 mov qword ptr [r14 + 0x121d0], 0
0646CDC7: 41808eb223010080 or byte ptr [r14 + 0x123b2], 0x80
0646CDCF: 4183bec023010000 cmp dword ptr [r14 + 0x123c0], 0
0646CDD7: 0f849c000000 je 0x646ce79
0646CDDD: c5f857c0 vxorps xmm0, xmm0, xmm0
0646CDE1: c4c17c118690230100 vmovups ymmword ptr [r14 + 0x12390], ymm0
0646CDEA: c4c17c118670230100 vmovups ymmword ptr [r14 + 0x12370], ymm0
0646CDF3: c4c17c118650230100 vmovups ymmword ptr [r14 + 0x12350], ymm0
0646CDFC: c4c17c118630230100 vmovups ymmword ptr [r14 + 0x12330], ymm0
0646CE05: c4c17c118610230100 vmovups ymmword ptr [r14 + 0x12310], ymm0
0646CE0E: c4c17c1186f0220100 vmovups ymmword ptr [r14 + 0x122f0], ymm0
0646CE17: c4c17c1186d0220100 vmovups ymmword ptr [r14 + 0x122d0], ymm0
0646CE20: c4c17c1186b0220100 vmovups ymmword ptr [r14 + 0x122b0], ymm0
0646CE29: c4c17c1186c8230100 vmovups ymmword ptr [r14 + 0x123c8], ymm0
0646CE32: c4c17c1186e8230100 vmovups ymmword ptr [r14 + 0x123e8], ymm0
0646CE3B: c4c17c118608240100 vmovups ymmword ptr [r14 + 0x12408], ymm0
0646CE44: c4c17c118628240100 vmovups ymmword ptr [r14 + 0x12428], ymm0
0646CE4D: c4c17c118648240100 vmovups ymmword ptr [r14 + 0x12448], ymm0
0646CE56: c4c17c118668240100 vmovups ymmword ptr [r14 + 0x12468], ymm0
0646CE5F: c4c17c118688240100 vmovups ymmword ptr [r14 + 0x12488], ymm0
0646CE68: c4c17c1186a8240100 vmovups ymmword ptr [r14 + 0x124a8], ymm0
0646CE71: 41808eb323010020 or byte ptr [r14 + 0x123b3], 0x20
0646CE79: 4c89f7 mov rdi, r14
0646CE7C: be03000000 mov esi, 3
0646CE81: 31d2 xor edx, edx
0646CE83: 41c786c023010000000000 mov dword ptr [r14 + 0x123c0], 0
0646CE8E: e89d19c0f9 call 0x6e830
0646CE93: 4d8bbe18210100 mov r15, qword ptr [r14 + 0x12118]
0646CE9A: 418b07 mov eax, dword ptr [r15]
0646CE9D: a90000000c test eax, 0xc000000
0646CEA2: 753c jne 0x646cee0
0646CEA4: 8b057e717304 mov eax, dword ptr [rip + 0x473717e]
0646CEAA: 418b0f mov ecx, dword ptr [r15]
0646CEAD: 0fb6cd movzx ecx, ch
0646CEB0: d1e8 shr eax, 1
0646CEB2: 39c1 cmp ecx, eax
0646CEB4: 0f8769030000 ja 0x646d223
0646CEBA: 418b8638210100 mov eax, dword ptr [r14 + 0x12138]
0646CEC1: 418b8e40210100 mov ecx, dword ptr [r14 + 0x12140]
0646CEC8: 31d2 xor edx, edx
0646CECA: 412b8e3c210100 sub ecx, dword ptr [r14 + 0x1213c]
0646CED1: 0f42d0 cmovb edx, eax
0646CED4: d1e8 shr eax, 1
0646CED6: 01d1 add ecx, edx
0646CED8: 39c1 cmp ecx, eax
0646CEDA: 0f8743030000 ja 0x646d223
0646CEE0: 48833dd8cdf70300 cmp qword ptr [rip + 0x3f7cdd8], 0
0646CEE8: 0f84be000000 je 0x646cfac
0646CEEE: e80d31b9f9 call 0
0646CEF3: 64488b042500000000 mov rax, qword ptr fs:[0]
0646CEFC: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0646CF03: 488b88d8250100 mov rcx, qword ptr [rax + 0x125d8]
0646CF0A: 4885c9 test rcx, rcx
0646CF0D: 7478 je 0x646cf87
0646CF0F: 0fb6490a movzx ecx, byte ptr [rcx + 0xa]
0646CF13: f6c10f test cl, 0xf
0646CF16: 746f je 0x646cf87
0646CF18: f6c101 test cl, 1
0646CF1B: 0f857e020000 jne 0x646d19f
0646CF21: f6c102 test cl, 2
0646CF24: 0f85f1010000 jne 0x646d11b
0646CF2A: f6c108 test cl, 8
0646CF2D: 7435 je 0x646cf64
0646CF2F: 8bb0e8250100 mov esi, dword ptr [rax + 0x125e8]
0646CF35: 39b018220100 cmp dword ptr [rax + 0x12218], esi
0646CF3B: 7427 je 0x646cf64
0646CF3D: 89b018220100 mov dword ptr [rax + 0x12218], esi
0646CF43: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
0646CF4A: 39b088220100 cmp dword ptr [rax + 0x12288], esi
0646CF50: 0f842d030000 je 0x646d283
0646CF56: 4881ca00000002 or rdx, 0x2000000
0646CF5D: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
0646CF64: f6c104 test cl, 4
0646CF67: 741e je 0x646cf87
0646CF69: 0fb788e4250100 movzx ecx, word ptr [rax + 0x125e4]
0646CF70: 66398828220100 cmp word ptr [rax + 0x12228], cx
0646CF77: 740e je 0x646cf87
0646CF79: 66898828220100 mov word ptr [rax + 0x12228], cx
0646CF80: 8088b223010020 or byte ptr [rax + 0x123b2], 0x20
0646CF87: 48c780d825010000000000 mov qword ptr [rax + 0x125d8], 0
0646CF92: e86930b9f9 call 0
0646CF97: 64488b042500000000 mov rax, qword ptr fs:[0]
0646CFA0: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0646CFA7: e99f000000 jmp 0x646d04b
0646CFAC: 64488b042500000000 mov rax, qword ptr fs:[0]
0646CFB5: 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0646CFBC: 488b88d8250100 mov rcx, qword ptr [rax + 0x125d8]
0646CFC3: 4885c9 test rcx, rcx
0646CFC6: 7478 je 0x646d040
0646CFC8: 0fb6490a movzx ecx, byte ptr [rcx + 0xa]
0646CFCC: f6c10f test cl, 0xf
0646CFCF: 746f je 0x646d040
0646CFD1: f6c101 test cl, 1
0646CFD4: 0f8507020000 jne 0x646d1e1
0646CFDA: f6c102 test cl, 2
0646CFDD: 0f857a010000 jne 0x646d15d
0646CFE3: f6c108 test cl, 8
0646CFE6: 7435 je 0x646d01d
0646CFE8: 8bb0e8250100 mov esi, dword ptr [rax + 0x125e8]
0646CFEE: 39b018220100 cmp dword ptr [rax + 0x12218], esi
0646CFF4: 7427 je 0x646d01d
0646CFF6: 89b018220100 mov dword ptr [rax + 0x12218], esi
0646CFFC: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
0646D003: 39b088220100 cmp dword ptr [rax + 0x12288], esi
0646D009: 0f8480020000 je 0x646d28f
0646D00F: 4881ca00000002 or rdx, 0x2000000
0646D016: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
0646D01D: f6c104 test cl, 4
0646D020: 741e je 0x646d040
0646D022: 0fb788e4250100 movzx ecx, word ptr [rax + 0x125e4]
0646D029: 66398828220100 cmp word ptr [rax + 0x12228], cx
0646D030: 740e je 0x646d040
0646D032: 66898828220100 mov word ptr [rax + 0x12228], cx
0646D039: 8088b223010020 or byte ptr [rax + 0x123b2], 0x20
0646D040: 48c780d825010000000000 mov qword ptr [rax + 0x125d8], 0
0646D04B: 80b82c22010001 cmp byte ptr [rax + 0x1222c], 1
0646D052: 7507 jne 0x646d05b
0646D054: c6802c22010000 mov byte ptr [rax + 0x1222c], 0
0646D05B: 4883b8e021010000 cmp qword ptr [rax + 0x121e0], 0
0646D063: 7434 je 0x646d099
0646D065: 48c780e021010000000000 mov qword ptr [rax + 0x121e0], 0
0646D070: 4883b85022010000 cmp qword ptr [rax + 0x12250], 0
0646D078: 488b88b0230100 mov rcx, qword ptr [rax + 0x123b0]
0646D07F: 0f84ec010000 je 0x646d271
0646D085: 48ba0000b98004000000 movabs rdx, 0x480b90000
0646D08F: 4809d1 or rcx, rdx
0646D092: 488988b0230100 mov qword ptr [rax + 0x123b0], rcx
0646D099: 48833d1fccf70300 cmp qword ptr [rip + 0x3f7cc1f], 0
0646D0A1: 7405 je 0x646d0a8
0646D0A3: e8582fb9f9 call 0
0646D0A8: 488b4308 mov rax, qword ptr [rbx + 8]
0646D0AC: 4885c0 test rax, rax
0646D0AF: 7447 je 0x646d0f8
0646D0B1: 0fb74812 movzx ecx, word ptr [rax + 0x12]
0646D0B5: ffc9 dec ecx
0646D0B7: 663b0d92eb3408 cmp cx, word ptr [rip + 0x834eb92]
0646D0BE: 7338 jae 0x646d0f8
0646D0C0: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
0646D0C9: 8b5318 mov edx, dword ptr [rbx + 0x18]
0646D0CC: 41b883000000 mov r8d, 0x83
0646D0D2: 31f6 xor esi, esi
0646D0D4: 488bb9d8ffffff mov rdi, qword ptr [rcx - 0x28]
0646D0DB: 8b4b1c mov ecx, dword ptr [rbx + 0x1c]
0646D0DE: 48c1e120 shl rcx, 0x20
0646D0E2: c6872421010001 mov byte ptr [rdi + 0x12124], 1
0646D0E9: 4809d1 or rcx, rdx
0646D0EC: 4889c2 mov rdx, rax
0646D0EF: e89c27ddf9 call 0x23f890
0646D0F4: 488b4308 mov rax, qword ptr [rbx + 8]
0646D0F8: 488b0da9cef703 mov rcx, qword ptr [rip + 0x3f7cea9]
0646D0FF: 488b09 mov rcx, qword ptr [rcx]
0646D102: 483b4dd0 cmp rcx, qword ptr [rbp - 0x30]
0646D106: 0f855e010000 jne 0x646d26a
0646D10C: 4883c438 add rsp, 0x38
0646D110: 5b pop rbx
0646D111: 415c pop r12
0646D113: 415d pop r13
0646D115: 415e pop r14
0646D117: 415f pop r15
0646D119: 5d pop rbp
0646D11A: c3 ret
0646D11B: 0fb7b0e2250100 movzx esi, word ptr [rax + 0x125e2]
0646D122: 6639b01e220100 cmp word ptr [rax + 0x1221e], si
0646D129: 0f84fbfdffff je 0x646cf2a
0646D12F: 6689b01e220100 mov word ptr [rax + 0x1221e], si
0646D136: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
0646D13D: 6639b08e220100 cmp word ptr [rax + 0x1228e], si
0646D144: 0f8408010000 je 0x646d252
0646D14A: 4881ca00001000 or rdx, 0x100000
0646D151: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
0646D158: e9cdfdffff jmp 0x646cf2a
0646D15D: 0fb7b0e2250100 movzx esi, word ptr [rax + 0x125e2]
0646D164: 6639b01e220100 cmp word ptr [rax + 0x1221e], si
0646D16B: 0f8472feffff je 0x646cfe3
0646D171: 6689b01e220100 mov word ptr [rax + 0x1221e], si
0646D178: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
0646D17F: 6639b08e220100 cmp word ptr [rax + 0x1228e], si
0646D186: 0f84d2000000 je 0x646d25e
0646D18C: 4881ca00001000 or rdx, 0x100000
0646D193: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
0646D19A: e944feffff jmp 0x646cfe3
0646D19F: 408ab0e0250100 mov sil, byte ptr [rax + 0x125e0]
0646D1A6: 4038b01c220100 cmp byte ptr [rax + 0x1221c], sil
0646D1AD: 0f846efdffff je 0x646cf21
0646D1B3: 4088b01c220100 mov byte ptr [rax + 0x1221c], sil
0646D1BA: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
0646D1C1: 4038b08c220100 cmp byte ptr [rax + 0x1228c], sil
0646D1C8: 0f84cd000000 je 0x646d29b
0646D1CE: 4881ca00000800 or rdx, 0x80000
0646D1D5: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
0646D1DC: e940fdffff jmp 0x646cf21
0646D1E1: 408ab0e0250100 mov sil, byte ptr [rax + 0x125e0]
0646D1E8: 4038b01c220100 cmp byte ptr [rax + 0x1221c], sil
0646D1EF: 0f84e5fdffff je 0x646cfda
0646D1F5: 4088b01c220100 mov byte ptr [rax + 0x1221c], sil
0646D1FC: 488b90b0230100 mov rdx, qword ptr [rax + 0x123b0]
0646D203: 4038b08c220100 cmp byte ptr [rax + 0x1228c], sil
0646D20A: 0f8497000000 je 0x646d2a7
0646D210: 4881ca00000800 or rdx, 0x80000
0646D217: 488990b0230100 mov qword ptr [rax + 0x123b0], rdx
0646D21E: e9b7fdffff jmp 0x646cfda
0646D223: 41bc0000000e mov r12d, 0xe000000
0646D229: 418b07 mov eax, dword ptr [r15]
0646D22C: 4421e0 and eax, r12d
0646D22F: 3d00000002 cmp eax, 0x2000000
0646D234: 740a je 0x646d240
0646D236: 4c89ff mov rdi, r15
0646D239: e83286eafa call 0x1315870
0646D23E: ebe9 jmp 0x646d229
0646D240: 4c89f7 mov rdi, r14
0646D243: be01000000 mov esi, 1
0646D248: e8339fd8fa call 0x11f7180
0646D24D: e98efcffff jmp 0x646cee0
0646D252: 4881e2ffffefff and rdx, 0xffffffffffefffff
0646D259: e9f3feffff jmp 0x646d151
0646D25E: 4881e2ffffefff and rdx, 0xffffffffffefffff
0646D265: e929ffffff jmp 0x646d193
0646D26A: e891b7af02 call 0x8f68a00
0646D26F: 0f0b ud2
0646D271: 48baffff467ff3ffffff movabs rdx, 0xfffffff37f46ffff
0646D27B: 4821d1 and rcx, rdx
0646D27E: e90ffeffff jmp 0x646d092
0646D283: 4881e2fffffffd and rdx, 0xfffffffffdffffff
0646D28A: e9cefcffff jmp 0x646cf5d
0646D28F: 4881e2fffffffd and rdx, 0xfffffffffdffffff
0646D296: e97bfdffff jmp 0x646d016
0646D29B: 4881e2fffff7ff and rdx, 0xfffffffffff7ffff
0646D2A2: e92effffff jmp 0x646d1d5
0646D2A7: 4881e2fffff7ff and rdx, 0xfffffffffff7ffff
0646D2AE: e964ffffff jmp 0x646d217
