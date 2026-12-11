03FCFED0: 55 push rbp
03FCFED1: 4889e5 mov rbp, rsp
03FCFED4: 4157 push r15
03FCFED6: 4156 push r14
03FCFED8: 4155 push r13
03FCFEDA: 4154 push r12
03FCFEDC: 53 push rbx
03FCFEDD: 4881ecc8000000 sub rsp, 0xc8
03FCFEE4: 488b05bda04106 mov rax, qword ptr [rip + 0x641a0bd]
03FCFEEB: 48899528ffffff mov qword ptr [rbp - 0xd8], rdx
03FCFEF2: 4189fe mov r14d, edi
03FCFEF5: 4889cf mov rdi, rcx
03FCFEF8: 4889cb mov rbx, rcx
03FCFEFB: 4189f7 mov r15d, esi
03FCFEFE: 488b00 mov rax, qword ptr [rax]
03FCFF01: 488945d0 mov qword ptr [rbp - 0x30], rax
03FCFF05: e896baa5ff call 0x3a2b9a0
03FCFF0A: 4889df mov rdi, rbx
03FCFF0D: 898558ffffff mov dword ptr [rbp - 0xa8], eax
03FCFF13: e8e8baa5ff call 0x3a2ba00
03FCFF18: 4489f7 mov edi, r14d
03FCFF1B: 4489fe mov esi, r15d
03FCFF1E: 4889da mov rdx, rbx
03FCFF21: 89855cffffff mov dword ptr [rbp - 0xa4], eax
03FCFF27: e8644e89ff call 0x3864d90
03FCFF2C: 4489f0 mov eax, r14d
03FCFF2F: 4c89bd60ffffff mov qword ptr [rbp - 0xa0], r15
03FCFF36: 488b35abf2f307 mov rsi, qword ptr [rip + 0x7f3f2ab]
03FCFF3D: 488d5d90 lea rbx, [rbp - 0x70]
03FCFF41: 4c89b568ffffff mov qword ptr [rbp - 0x98], r14
03FCFF48: c5f857c0 vxorps xmm0, xmm0, xmm0
03FCFF4C: c1e81f shr eax, 0x1f
03FCFF4F: 66c743040100 mov word ptr [rbx + 4], 1
03FCFF55: c6430a01 mov byte ptr [rbx + 0xa], 1
03FCFF59: c74306011aff00 mov dword ptr [rbx + 6], 0xff1a01
03FCFF60: 66c7430b0000 mov word ptr [rbx + 0xb], 0
03FCFF66: c6430d00 mov byte ptr [rbx + 0xd], 0
03FCFF6A: 4401f0 add eax, r14d
03FCFF6D: d1e8 shr eax, 1
03FCFF6F: 898550ffffff mov dword ptr [rbp - 0xb0], eax
03FCFF75: 4c89f8 mov rax, r15
03FCFF78: 458d7e03 lea r15d, [r14 + 3]
03FCFF7C: 89c1 mov ecx, eax
03FCFF7E: 448d6803 lea r13d, [rax + 3]
03FCFF82: 448d6007 lea r12d, [rax + 7]
03FCFF86: c1e91f shr ecx, 0x1f
03FCFF89: 01c1 add ecx, eax
03FCFF8B: d1e9 shr ecx, 1
03FCFF8D: 85c0 test eax, eax
03FCFF8F: 898d54ffffff mov dword ptr [rbp - 0xac], ecx
03FCFF95: 418d4e07 lea ecx, [r14 + 7]
03FCFF99: 440f49e8 cmovns r13d, eax
03FCFF9D: 440f49e0 cmovns r12d, eax
03FCFFA1: 4585f6 test r14d, r14d
03FCFFA4: 450f49fe cmovns r15d, r14d
03FCFFA8: 410f49ce cmovns ecx, r14d
03FCFFAC: 41c1ed02 shr r13d, 2
03FCFFB0: 4189ce mov r14d, ecx
03FCFFB3: 41c1ef02 shr r15d, 2
03FCFFB7: 488d4db0 lea rcx, [rbp - 0x50]
03FCFFBB: 6644893b mov word ptr [rbx], r15w
03FCFFBF: 6644896b02 mov word ptr [rbx + 2], r13w
03FCFFC4: c5f81101 vmovups xmmword ptr [rcx], xmm0
03FCFFC8: 4883ec08 sub rsp, 8
03FCFFCC: 31c0 xor eax, eax
03FCFFCE: bf93009600 mov edi, 0x960093
03FCFFD3: 4889da mov rdx, rbx
03FCFFD6: 41b801000000 mov r8d, 1
03FCFFDC: 4531c9 xor r9d, r9d
03FCFFDF: 50 push rax
03FCFFE0: 50 push rax
03FCFFE1: 6a28 push 0x28
03FCFFE3: e8a8a689ff call 0x386a690
03FCFFE8: 4883c420 add rsp, 0x20
03FCFFEC: 41c1ee03 shr r14d, 3
03FCFFF0: 41c1ec03 shr r12d, 3
03FCFFF4: 488905edf1f307 mov qword ptr [rip + 0x7f3f1ed], rax
03FCFFFB: 488d45b0 lea rax, [rbp - 0x50]
03FCFFFF: c5f857c0 vxorps xmm0, xmm0, xmm0
03FD0003: 488b35cef1f307 mov rsi, qword ptr [rip + 0x7f3f1ce]
03FD000A: 66448933 mov word ptr [rbx], r14w
03FD000E: 6644896302 mov word ptr [rbx + 2], r12w
03FD0013: c5f81100 vmovups xmmword ptr [rax], xmm0
03FD0017: 0fb6430d movzx eax, byte ptr [rbx + 0xd]
03FD001B: 83e010 and eax, 0x10
03FD001E: 8d04c528000000 lea eax, [rax*8 + 0x28]
03FD0025: 4883ec08 sub rsp, 8
03FD0029: 4531d2 xor r10d, r10d
03FD002C: 488d4db0 lea rcx, [rbp - 0x50]
03FD0030: bf93009600 mov edi, 0x960093
03FD0035: 4889da mov rdx, rbx
03FD0038: 41b801000000 mov r8d, 1
03FD003E: 4531c9 xor r9d, r9d
03FD0041: 4152 push r10
03FD0043: 4152 push r10
03FD0045: 50 push rax
03FD0046: e845a689ff call 0x386a690
03FD004B: 4883c420 add rsp, 0x20
03FD004F: 48890582f1f307 mov qword ptr [rip + 0x7f3f182], rax
03FD0056: c6430736 mov byte ptr [rbx + 7], 0x36
03FD005A: 6644893b mov word ptr [rbx], r15w
03FD005E: 6644896b02 mov word ptr [rbx + 2], r13w
03FD0063: 488d45b0 lea rax, [rbp - 0x50]
03FD0067: c5f857c0 vxorps xmm0, xmm0, xmm0
03FD006B: 488b359ee6f307 mov rsi, qword ptr [rip + 0x7f3e69e]
03FD0072: 4489bd48ffffff mov dword ptr [rbp - 0xb8], r15d
03FD0079: 4489ad4cffffff mov dword ptr [rbp - 0xb4], r13d
03FD0080: c5f81100 vmovups xmmword ptr [rax], xmm0
03FD0084: 0fb6430d movzx eax, byte ptr [rbx + 0xd]
03FD0088: 83e010 and eax, 0x10
03FD008B: 8d04c528000000 lea eax, [rax*8 + 0x28]
03FD0092: 4883ec08 sub rsp, 8
03FD0096: 4c8d7db0 lea r15, [rbp - 0x50]
03FD009A: 4531d2 xor r10d, r10d
03FD009D: bf7000af00 mov edi, 0xaf0070
03FD00A2: 4889da mov rdx, rbx
03FD00A5: 41b801000000 mov r8d, 1
03FD00AB: 4531c9 xor r9d, r9d
03FD00AE: 4c89f9 mov rcx, r15
03FD00B1: 4152 push r10
03FD00B3: 4152 push r10
03FD00B5: 50 push rax
03FD00B6: e8d5a589ff call 0x386a690
03FD00BB: 4883c420 add rsp, 0x20
03FD00BF: 66448933 mov word ptr [rbx], r14w
03FD00C3: 6644896302 mov word ptr [rbx + 2], r12w
03FD00C8: 48890541e6f307 mov qword ptr [rip + 0x7f3e641], rax
03FD00CF: 488b350af1f307 mov rsi, qword ptr [rip + 0x7f3f10a]
03FD00D6: c5f857c0 vxorps xmm0, xmm0, xmm0
03FD00DA: 4489b540ffffff mov dword ptr [rbp - 0xc0], r14d
03FD00E1: 4489a544ffffff mov dword ptr [rbp - 0xbc], r12d
03FD00E8: c4c1781107 vmovups xmmword ptr [r15], xmm0
03FD00ED: 0fb6430d movzx eax, byte ptr [rbx + 0xd]
03FD00F1: 83e010 and eax, 0x10
03FD00F4: 8d04c528000000 lea eax, [rax*8 + 0x28]
03FD00FB: 4883ec08 sub rsp, 8
03FD00FF: 4c8d6db0 lea r13, [rbp - 0x50]
03FD0103: 4531d2 xor r10d, r10d
03FD0106: bf93009600 mov edi, 0x960093
03FD010B: 4889da mov rdx, rbx
03FD010E: 41b801000000 mov r8d, 1
03FD0114: 4531c9 xor r9d, r9d
03FD0117: 4c89e9 mov rcx, r13
03FD011A: 4152 push r10
03FD011C: 4152 push r10
03FD011E: 4531ff xor r15d, r15d
03FD0121: 50 push rax
03FD0122: e869a589ff call 0x386a690
03FD0127: 4883c420 add rsp, 0x20
03FD012B: 488905aef0f307 mov qword ptr [rip + 0x7f3f0ae], rax
03FD0132: 488b8560ffffff mov rax, qword ptr [rbp - 0xa0]
03FD0139: c643071a mov byte ptr [rbx + 7], 0x1a
03FD013D: 488b3514f0f307 mov rsi, qword ptr [rip + 0x7f3f014]
03FD0144: c5f857c0 vxorps xmm0, xmm0, xmm0
03FD0148: c4c178114500 vmovups xmmword ptr [r13], xmm0
03FD014E: 4189c4 mov r12d, eax
03FD0151: 440ba568ffffff or r12d, dword ptr [rbp - 0x98]
03FD0158: 0fb6430d movzx eax, byte ptr [rbx + 0xd]
03FD015C: 83e0ef and eax, 0xffffffef
03FD015F: 4589e6 mov r14d, r12d
03FD0162: 4183e601 and r14d, 1
03FD0166: 4489f1 mov ecx, r14d
03FD0169: c1e104 shl ecx, 4
03FD016C: 09c8 or eax, ecx
03FD016E: 8b8d50ffffff mov ecx, dword ptr [rbp - 0xb0]
03FD0174: 83f010 xor eax, 0x10
03FD0177: 88430d mov byte ptr [rbx + 0xd], al
03FD017A: 83e010 and eax, 0x10
03FD017D: 8d04c528000000 lea eax, [rax*8 + 0x28]
03FD0184: 66890b mov word ptr [rbx], cx
03FD0187: 8b8d54ffffff mov ecx, dword ptr [rbp - 0xac]
03FD018D: 66894b02 mov word ptr [rbx + 2], cx
03FD0191: 4883ec08 sub rsp, 8
03FD0195: 488d4db0 lea rcx, [rbp - 0x50]
03FD0199: bf9400a400 mov edi, 0xa40094
03FD019E: 4889da mov rdx, rbx
03FD01A1: 41b801000000 mov r8d, 1
03FD01A7: 4531c9 xor r9d, r9d
03FD01AA: 4157 push r15
03FD01AC: 4157 push r15
03FD01AE: 50 push rax
03FD01AF: e8dca489ff call 0x386a690
03FD01B4: 4883c420 add rsp, 0x20
03FD01B8: 488b1dd9eff307 mov rbx, qword ptr [rip + 0x7f3efd9]
03FD01BF: 48890592eff307 mov qword ptr [rip + 0x7f3ef92], rax
03FD01C6: 41f6c401 test r12b, 1
03FD01CA: 7555 jne 0x3fd0221
03FD01CC: c5f810058c0aae05 vmovups xmm0, xmmword ptr [rip + 0x5ae0a8c]
03FD01D4: c5f81145b0 vmovups xmmword ptr [rbp - 0x50], xmm0
03FD01D9: c745c0ff0f0000 mov dword ptr [rbp - 0x40], 0xfff
03FD01E0: 48c745c400000000 mov qword ptr [rbp - 0x3c], 0
03FD01E8: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD01EC: 4883f937 cmp rcx, 0x37
03FD01F0: 7714 ja 0x3fd0206
03FD01F2: 48ba0000100000018000 movabs rdx, 0x80010000100000
03FD01FC: 480fa3ca bt rdx, rcx
03FD0200: 0f8214160000 jb 0x3fd181a
03FD0206: 83f976 cmp ecx, 0x76
03FD0209: 0f840b160000 je 0x3fd181a
03FD020F: 488b7808 mov rdi, qword ptr [rax + 8]
03FD0213: 488d75b0 lea rsi, [rbp - 0x50]
03FD0217: 4889da mov rdx, rbx
03FD021A: e86195bffd call 0x1bc9780
03FD021F: eb4e jmp 0x3fd026f
03FD0221: 4885db test rbx, rbx
03FD0224: 7450 je 0x3fd0276
03FD0226: 488b4308 mov rax, qword ptr [rbx + 8]
03FD022A: 4885c0 test rax, rax
03FD022D: 7429 je 0x3fd0258
03FD022F: f6401004 test byte ptr [rax + 0x10], 4
03FD0233: 7523 jne 0x3fd0258
03FD0235: 488b4030 mov rax, qword ptr [rax + 0x30]
03FD0239: 4885c0 test rax, rax
03FD023C: 741a je 0x3fd0258
03FD023E: 488b08 mov rcx, qword ptr [rax]
03FD0241: 89ca mov edx, ecx
03FD0243: 83e207 and edx, 7
03FD0246: 83fa02 cmp edx, 2
03FD0249: 0f8433160000 je 0x3fd1882
03FD024F: 4883e1f8 and rcx, 0xfffffffffffffff8
03FD0253: 4889c8 mov rax, rcx
03FD0256: 75e6 jne 0x3fd023e
03FD0258: 4889df mov rdi, rbx
03FD025B: e850b8bffd call 0x1bcbab0
03FD0260: be20000000 mov esi, 0x20
03FD0265: 4889df mov rdi, rbx
03FD0268: e8334a3dfc call 0x3a4ca0
03FD026D: 31c0 xor eax, eax
03FD026F: 48890522eff307 mov qword ptr [rip + 0x7f3ef22], rax
03FD0276: 488b8568ffffff mov rax, qword ptr [rbp - 0x98]
03FD027D: 83e003 and eax, 3
03FD0280: 4109c6 or r14d, eax
03FD0283: 7516 jne 0x3fd029b
03FD0285: f68560ffffff03 test byte ptr [rbp - 0xa0], 3
03FD028C: 8a4d9d mov cl, byte ptr [rbp - 0x63]
03FD028F: 410f94c6 sete r14b
03FD0293: 4489f0 mov eax, r14d
03FD0296: c0e004 shl al, 4
03FD0299: eb08 jmp 0x3fd02a3
03FD029B: 8a4d9d mov cl, byte ptr [rbp - 0x63]
03FD029E: 4531f6 xor r14d, r14d
03FD02A1: 31c0 xor eax, eax
03FD02A3: 8bb548ffffff mov esi, dword ptr [rbp - 0xb8]
03FD02A9: 488d5590 lea rdx, [rbp - 0x70]
03FD02AD: 80e1ef and cl, 0xef
03FD02B0: c5f857c0 vxorps xmm0, xmm0, xmm0
03FD02B4: 08c1 or cl, al
03FD02B6: c0e003 shl al, 3
03FD02B9: 0c28 or al, 0x28
03FD02BB: 0fb6c0 movzx eax, al
03FD02BE: 668932 mov word ptr [rdx], si
03FD02C1: 8bb54cffffff mov esi, dword ptr [rbp - 0xb4]
03FD02C7: 66897202 mov word ptr [rdx + 2], si
03FD02CB: 488b358eeef307 mov rsi, qword ptr [rip + 0x7f3ee8e]
03FD02D2: 884a0d mov byte ptr [rdx + 0xd], cl
03FD02D5: 488d4db0 lea rcx, [rbp - 0x50]
03FD02D9: c5f81101 vmovups xmmword ptr [rcx], xmm0
03FD02DD: 4883ec08 sub rsp, 8
03FD02E1: bf94009500 mov edi, 0x950094
03FD02E6: 41b801000000 mov r8d, 1
03FD02EC: 4531c9 xor r9d, r9d
03FD02EF: 6a00 push 0
03FD02F1: 6a00 push 0
03FD02F3: 50 push rax
03FD02F4: e897a389ff call 0x386a690
03FD02F9: 4883c420 add rsp, 0x20
03FD02FD: 488b1d9ceef307 mov rbx, qword ptr [rip + 0x7f3ee9c]
03FD0304: 48890555eef307 mov qword ptr [rip + 0x7f3ee55], rax
03FD030B: 4584f6 test r14b, r14b
03FD030E: 7479 je 0x3fd0389
03FD0310: c5f810054809ae05 vmovups xmm0, xmmword ptr [rip + 0x5ae0948]
03FD0318: c5f81145b0 vmovups xmmword ptr [rbp - 0x50], xmm0
03FD031D: c745c0ff0f0000 mov dword ptr [rbp - 0x40], 0xfff
03FD0324: 48c745c400000000 mov qword ptr [rbp - 0x3c], 0
03FD032C: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD0330: 4883f937 cmp rcx, 0x37
03FD0334: 7714 ja 0x3fd034a
03FD0336: 48ba0000100000018000 movabs rdx, 0x80010000100000
03FD0340: 480fa3ca bt rdx, rcx
03FD0344: 0f82d9140000 jb 0x3fd1823
03FD034A: 83f976 cmp ecx, 0x76
03FD034D: 0f84d0140000 je 0x3fd1823
03FD0353: 488b7808 mov rdi, qword ptr [rax + 8]
03FD0357: 488d75b0 lea rsi, [rbp - 0x50]
03FD035B: 4889da mov rdx, rbx
03FD035E: e81d94bffd call 0x1bc9780
03FD0363: f68568ffffff07 test byte ptr [rbp - 0x98], 7
03FD036A: 4889052feef307 mov qword ptr [rip + 0x7f3ee2f], rax
03FD0371: 756d jne 0x3fd03e0
03FD0373: f68560ffffff07 test byte ptr [rbp - 0xa0], 7
03FD037A: 8a4d9d mov cl, byte ptr [rbp - 0x63]
03FD037D: 410f94c6 sete r14b
03FD0381: 4489f0 mov eax, r14d
03FD0384: c0e004 shl al, 4
03FD0387: eb5f jmp 0x3fd03e8
03FD0389: 4885db test rbx, rbx
03FD038C: 7452 je 0x3fd03e0
03FD038E: 488b4308 mov rax, qword ptr [rbx + 8]
03FD0392: 4885c0 test rax, rax
03FD0395: 7429 je 0x3fd03c0
03FD0397: f6401004 test byte ptr [rax + 0x10], 4
03FD039B: 7523 jne 0x3fd03c0
03FD039D: 488b4030 mov rax, qword ptr [rax + 0x30]
03FD03A1: 4885c0 test rax, rax
03FD03A4: 741a je 0x3fd03c0
03FD03A6: 488b08 mov rcx, qword ptr [rax]
03FD03A9: 89ca mov edx, ecx
03FD03AB: 83e207 and edx, 7
03FD03AE: 83fa02 cmp edx, 2
03FD03B1: 0f84e2140000 je 0x3fd1899
03FD03B7: 4883e1f8 and rcx, 0xfffffffffffffff8
03FD03BB: 4889c8 mov rax, rcx
03FD03BE: 75e6 jne 0x3fd03a6
03FD03C0: 4889df mov rdi, rbx
03FD03C3: e8e8b6bffd call 0x1bcbab0
03FD03C8: be20000000 mov esi, 0x20
03FD03CD: 4889df mov rdi, rbx
03FD03D0: e8cb483dfc call 0x3a4ca0
03FD03D5: 48c705c0edf30700000000 mov qword ptr [rip + 0x7f3edc0], 0
03FD03E0: 8a4d9d mov cl, byte ptr [rbp - 0x63]
03FD03E3: 4531f6 xor r14d, r14d
03FD03E6: 31c0 xor eax, eax
03FD03E8: 80e1ef and cl, 0xef
03FD03EB: 488d5590 lea rdx, [rbp - 0x70]
03FD03EF: 488b3572edf307 mov rsi, qword ptr [rip + 0x7f3ed72]
03FD03F6: c5f857c0 vxorps xmm0, xmm0, xmm0
03FD03FA: 08c1 or cl, al
03FD03FC: c0e003 shl al, 3
03FD03FF: 884a0d mov byte ptr [rdx + 0xd], cl
03FD0402: 8b8d40ffffff mov ecx, dword ptr [rbp - 0xc0]
03FD0408: 0c28 or al, 0x28
03FD040A: 0fb6c0 movzx eax, al
03FD040D: 66890a mov word ptr [rdx], cx
03FD0410: 8b8d44ffffff mov ecx, dword ptr [rbp - 0xbc]
03FD0416: 66894a02 mov word ptr [rdx + 2], cx
03FD041A: 488d4db0 lea rcx, [rbp - 0x50]
03FD041E: c5f81101 vmovups xmmword ptr [rcx], xmm0
03FD0422: 4883ec08 sub rsp, 8
03FD0426: bf9400a400 mov edi, 0xa40094
03FD042B: 41b801000000 mov r8d, 1
03FD0431: 4531c9 xor r9d, r9d
03FD0434: 6a00 push 0
03FD0436: 6a00 push 0
03FD0438: 50 push rax
03FD0439: e852a289ff call 0x386a690
03FD043E: 4883c420 add rsp, 0x20
03FD0442: 488b1d5fedf307 mov rbx, qword ptr [rip + 0x7f3ed5f]
03FD0449: 48890518edf307 mov qword ptr [rip + 0x7f3ed18], rax
03FD0450: 4584f6 test r14b, r14b
03FD0453: 7479 je 0x3fd04ce
03FD0455: c5f810050308ae05 vmovups xmm0, xmmword ptr [rip + 0x5ae0803]
03FD045D: c5f81145b0 vmovups xmmword ptr [rbp - 0x50], xmm0
03FD0462: c745c0ff0f0000 mov dword ptr [rbp - 0x40], 0xfff
03FD0469: 48c745c400000000 mov qword ptr [rbp - 0x3c], 0
03FD0471: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD0475: 4883f937 cmp rcx, 0x37
03FD0479: 7714 ja 0x3fd048f
03FD047B: 48ba0000100000018000 movabs rdx, 0x80010000100000
03FD0485: 480fa3ca bt rdx, rcx
03FD0489: 0f829d130000 jb 0x3fd182c
03FD048F: 83f976 cmp ecx, 0x76
03FD0492: 0f8494130000 je 0x3fd182c
03FD0498: 488b7808 mov rdi, qword ptr [rax + 8]
03FD049C: 488d75b0 lea rsi, [rbp - 0x50]
03FD04A0: 4889da mov rdx, rbx
03FD04A3: e8d892bffd call 0x1bc9780
03FD04A8: f68568ffffff0f test byte ptr [rbp - 0x98], 0xf
03FD04AF: 488905f2ecf307 mov qword ptr [rip + 0x7f3ecf2], rax
03FD04B6: 756d jne 0x3fd0525
03FD04B8: f68560ffffff0f test byte ptr [rbp - 0xa0], 0xf
03FD04BF: 8a4d9d mov cl, byte ptr [rbp - 0x63]
03FD04C2: 410f94c6 sete r14b
03FD04C6: 4489f0 mov eax, r14d
03FD04C9: c0e004 shl al, 4
03FD04CC: eb5f jmp 0x3fd052d
03FD04CE: 4885db test rbx, rbx
03FD04D1: 7452 je 0x3fd0525
03FD04D3: 488b4308 mov rax, qword ptr [rbx + 8]
03FD04D7: 4885c0 test rax, rax
03FD04DA: 7429 je 0x3fd0505
03FD04DC: f6401004 test byte ptr [rax + 0x10], 4
03FD04E0: 7523 jne 0x3fd0505
03FD04E2: 488b4030 mov rax, qword ptr [rax + 0x30]
03FD04E6: 4885c0 test rax, rax
03FD04E9: 741a je 0x3fd0505
03FD04EB: 488b08 mov rcx, qword ptr [rax]
03FD04EE: 89ca mov edx, ecx
03FD04F0: 83e207 and edx, 7
03FD04F3: 83fa02 cmp edx, 2
03FD04F6: 0f84b4130000 je 0x3fd18b0
03FD04FC: 4883e1f8 and rcx, 0xfffffffffffffff8
03FD0500: 4889c8 mov rax, rcx
03FD0503: 75e6 jne 0x3fd04eb
03FD0505: 4889df mov rdi, rbx
03FD0508: e8a3b5bffd call 0x1bcbab0
03FD050D: be20000000 mov esi, 0x20
03FD0512: 4889df mov rdi, rbx
03FD0515: e886473dfc call 0x3a4ca0
03FD051A: 48c70583ecf30700000000 mov qword ptr [rip + 0x7f3ec83], 0
03FD0525: 8a4d9d mov cl, byte ptr [rbp - 0x63]
03FD0528: 4531f6 xor r14d, r14d
03FD052B: 31c0 xor eax, eax
03FD052D: c5f96e8568ffffff vmovd xmm0, dword ptr [rbp - 0x98]
03FD0535: 80e1ef and cl, 0xef
03FD0538: 488b3531ecf307 mov rsi, qword ptr [rip + 0x7f3ec31]
03FD053F: 488d5590 lea rdx, [rbp - 0x70]
03FD0543: 08c1 or cl, al
03FD0545: c0e003 shl al, 3
03FD0548: 0c28 or al, 0x28
03FD054A: 884a0d mov byte ptr [rdx + 0xd], cl
03FD054D: 488d4db0 lea rcx, [rbp - 0x50]
03FD0551: c4e379228d60ffffff01 vpinsrd xmm1, xmm0, dword ptr [rbp - 0xa0], 1
03FD055B: 0fb6c0 movzx eax, al
03FD055E: c5f972e11f vpsrad xmm0, xmm1, 0x1f
03FD0563: c5f97f8d30ffffff vmovdqa xmmword ptr [rbp - 0xd0], xmm1
03FD056B: c5f97f8510ffffff vmovdqa xmmword ptr [rbp - 0xf0], xmm0
03FD0573: c5f972d01c vpsrld xmm0, xmm0, 0x1c
03FD0578: c5f1fec0 vpaddd xmm0, xmm1, xmm0
03FD057C: c5f972d004 vpsrld xmm0, xmm0, 4
03FD0581: c5fb70c0e8 vpshuflw xmm0, xmm0, 0xe8
03FD0586: c5f97e02 vmovd dword ptr [rdx], xmm0
03FD058A: c5f9efc0 vpxor xmm0, xmm0, xmm0
03FD058E: c5fa7f01 vmovdqu xmmword ptr [rcx], xmm0
03FD0592: 4883ec08 sub rsp, 8
03FD0596: bf94009500 mov edi, 0x950094
03FD059B: 41b801000000 mov r8d, 1
03FD05A1: 4531c9 xor r9d, r9d
03FD05A4: 6a00 push 0
03FD05A6: 6a00 push 0
03FD05A8: 50 push rax
03FD05A9: e8e2a089ff call 0x386a690
03FD05AE: 4883c420 add rsp, 0x20
03FD05B2: 488b1df7ebf307 mov rbx, qword ptr [rip + 0x7f3ebf7]
03FD05B9: 488905b0ebf307 mov qword ptr [rip + 0x7f3ebb0], rax
03FD05C0: 4584f6 test r14b, r14b
03FD05C3: 747a je 0x3fd063f
03FD05C5: c4e2792205eeb0d405 vpmovsxbq xmm0, word ptr [rip + 0x5d4b0ee]
03FD05CE: c5fa7f45b0 vmovdqu xmmword ptr [rbp - 0x50], xmm0
03FD05D3: c745c0ff0f0000 mov dword ptr [rbp - 0x40], 0xfff
03FD05DA: 48c745c400000000 mov qword ptr [rbp - 0x3c], 0
03FD05E2: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD05E6: 4883f937 cmp rcx, 0x37
03FD05EA: 7714 ja 0x3fd0600
03FD05EC: 48ba0000100000018000 movabs rdx, 0x80010000100000
03FD05F6: 480fa3ca bt rdx, rcx
03FD05FA: 0f8235120000 jb 0x3fd1835
03FD0600: 83f976 cmp ecx, 0x76
03FD0603: 0f842c120000 je 0x3fd1835
03FD0609: 488b7808 mov rdi, qword ptr [rax + 8]
03FD060D: 488d75b0 lea rsi, [rbp - 0x50]
03FD0611: 4889da mov rdx, rbx
03FD0614: e86791bffd call 0x1bc9780
03FD0619: f68568ffffff1f test byte ptr [rbp - 0x98], 0x1f
03FD0620: 48890589ebf307 mov qword ptr [rip + 0x7f3eb89], rax
03FD0627: 756d jne 0x3fd0696
03FD0629: f68560ffffff1f test byte ptr [rbp - 0xa0], 0x1f
03FD0630: 8a4d9d mov cl, byte ptr [rbp - 0x63]
03FD0633: 410f94c6 sete r14b
03FD0637: 4489f0 mov eax, r14d
03FD063A: c0e004 shl al, 4
03FD063D: eb5f jmp 0x3fd069e
03FD063F: 4885db test rbx, rbx
03FD0642: 7452 je 0x3fd0696
03FD0644: 488b4308 mov rax, qword ptr [rbx + 8]
03FD0648: 4885c0 test rax, rax
03FD064B: 7429 je 0x3fd0676
03FD064D: f6401004 test byte ptr [rax + 0x10], 4
03FD0651: 7523 jne 0x3fd0676
03FD0653: 488b4030 mov rax, qword ptr [rax + 0x30]
03FD0657: 4885c0 test rax, rax
03FD065A: 741a je 0x3fd0676
03FD065C: 488b08 mov rcx, qword ptr [rax]
03FD065F: 89ca mov edx, ecx
03FD0661: 83e207 and edx, 7
03FD0664: 83fa02 cmp edx, 2
03FD0667: 0f845a120000 je 0x3fd18c7
03FD066D: 4883e1f8 and rcx, 0xfffffffffffffff8
03FD0671: 4889c8 mov rax, rcx
03FD0674: 75e6 jne 0x3fd065c
03FD0676: 4889df mov rdi, rbx
03FD0679: e832b4bffd call 0x1bcbab0
03FD067E: be20000000 mov esi, 0x20
03FD0683: 4889df mov rdi, rbx
03FD0686: e815463dfc call 0x3a4ca0
03FD068B: 48c7051aebf30700000000 mov qword ptr [rip + 0x7f3eb1a], 0
03FD0696: 8a4d9d mov cl, byte ptr [rbp - 0x63]
03FD0699: 4531f6 xor r14d, r14d
03FD069C: 31c0 xor eax, eax
03FD069E: c5f96f8510ffffff vmovdqa xmm0, xmmword ptr [rbp - 0xf0]
03FD06A6: 80e1ef and cl, 0xef
03FD06A9: 488b35c8eaf307 mov rsi, qword ptr [rip + 0x7f3eac8]
03FD06B0: 488d5590 lea rdx, [rbp - 0x70]
03FD06B4: 08c1 or cl, al
03FD06B6: c0e003 shl al, 3
03FD06B9: 0c28 or al, 0x28
03FD06BB: 884a0d mov byte ptr [rdx + 0xd], cl
03FD06BE: 488d4db0 lea rcx, [rbp - 0x50]
03FD06C2: 0fb6c0 movzx eax, al
03FD06C5: c5f972d01b vpsrld xmm0, xmm0, 0x1b
03FD06CA: c5f9fe8530ffffff vpaddd xmm0, xmm0, xmmword ptr [rbp - 0xd0]
03FD06D2: c5f972d005 vpsrld xmm0, xmm0, 5
03FD06D7: c5fb70c0e8 vpshuflw xmm0, xmm0, 0xe8
03FD06DC: c5f97e02 vmovd dword ptr [rdx], xmm0
03FD06E0: c5f9efc0 vpxor xmm0, xmm0, xmm0
03FD06E4: c5fa7f01 vmovdqu xmmword ptr [rcx], xmm0
03FD06E8: 4883ec08 sub rsp, 8
03FD06EC: bf94009500 mov edi, 0x950094
03FD06F1: 41b801000000 mov r8d, 1
03FD06F7: 4531c9 xor r9d, r9d
03FD06FA: 6a00 push 0
03FD06FC: 6a00 push 0
03FD06FE: 50 push rax
03FD06FF: e88c9f89ff call 0x386a690
03FD0704: 4883c420 add rsp, 0x20
03FD0708: 488b1da9eaf307 mov rbx, qword ptr [rip + 0x7f3eaa9]
03FD070F: 48890562eaf307 mov qword ptr [rip + 0x7f3ea62], rax
03FD0716: 4584f6 test r14b, r14b
03FD0719: 747a je 0x3fd0795
03FD071B: c4e279220598afd405 vpmovsxbq xmm0, word ptr [rip + 0x5d4af98]
03FD0724: c5fa7f45b0 vmovdqu xmmword ptr [rbp - 0x50], xmm0
03FD0729: c745c0ff0f0000 mov dword ptr [rbp - 0x40], 0xfff
03FD0730: 48c745c400000000 mov qword ptr [rbp - 0x3c], 0
03FD0738: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD073C: 4883f937 cmp rcx, 0x37
03FD0740: 7714 ja 0x3fd0756
03FD0742: 48ba0000100000018000 movabs rdx, 0x80010000100000
03FD074C: 480fa3ca bt rdx, rcx
03FD0750: 0f82e8100000 jb 0x3fd183e
03FD0756: 83f976 cmp ecx, 0x76
03FD0759: 0f84df100000 je 0x3fd183e
03FD075F: 488b7808 mov rdi, qword ptr [rax + 8]
03FD0763: 488d75b0 lea rsi, [rbp - 0x50]
03FD0767: 4889da mov rdx, rbx
03FD076A: e81190bffd call 0x1bc9780
03FD076F: f68568ffffff3f test byte ptr [rbp - 0x98], 0x3f
03FD0776: 4889053beaf307 mov qword ptr [rip + 0x7f3ea3b], rax
03FD077D: 756d jne 0x3fd07ec
03FD077F: f68560ffffff3f test byte ptr [rbp - 0xa0], 0x3f
03FD0786: 8a4d9d mov cl, byte ptr [rbp - 0x63]
03FD0789: 410f94c6 sete r14b
03FD078D: 4489f0 mov eax, r14d
03FD0790: c0e004 shl al, 4
03FD0793: eb5f jmp 0x3fd07f4
03FD0795: 4885db test rbx, rbx
03FD0798: 7452 je 0x3fd07ec
03FD079A: 488b4308 mov rax, qword ptr [rbx + 8]
03FD079E: 4885c0 test rax, rax
03FD07A1: 7429 je 0x3fd07cc
03FD07A3: f6401004 test byte ptr [rax + 0x10], 4
03FD07A7: 7523 jne 0x3fd07cc
03FD07A9: 488b4030 mov rax, qword ptr [rax + 0x30]
03FD07AD: 4885c0 test rax, rax
03FD07B0: 741a je 0x3fd07cc
03FD07B2: 488b08 mov rcx, qword ptr [rax]
03FD07B5: 89ca mov edx, ecx
03FD07B7: 83e207 and edx, 7
03FD07BA: 83fa02 cmp edx, 2
03FD07BD: 0f841b110000 je 0x3fd18de
03FD07C3: 4883e1f8 and rcx, 0xfffffffffffffff8
03FD07C7: 4889c8 mov rax, rcx
03FD07CA: 75e6 jne 0x3fd07b2
03FD07CC: 4889df mov rdi, rbx
03FD07CF: e8dcb2bffd call 0x1bcbab0
03FD07D4: be20000000 mov esi, 0x20
03FD07D9: 4889df mov rdi, rbx
03FD07DC: e8bf443dfc call 0x3a4ca0
03FD07E1: 48c705cce9f30700000000 mov qword ptr [rip + 0x7f3e9cc], 0
03FD07EC: 8a4d9d mov cl, byte ptr [rbp - 0x63]
03FD07EF: 4531f6 xor r14d, r14d
03FD07F2: 31c0 xor eax, eax
03FD07F4: c5f96f8510ffffff vmovdqa xmm0, xmmword ptr [rbp - 0xf0]
03FD07FC: 80e1ef and cl, 0xef
03FD07FF: 488b357ae9f307 mov rsi, qword ptr [rip + 0x7f3e97a]
03FD0806: 488d5590 lea rdx, [rbp - 0x70]
03FD080A: 08c1 or cl, al
03FD080C: c0e003 shl al, 3
03FD080F: 0c28 or al, 0x28
03FD0811: 884a0d mov byte ptr [rdx + 0xd], cl
03FD0814: 488d4db0 lea rcx, [rbp - 0x50]
03FD0818: 0fb6c0 movzx eax, al
03FD081B: c5f972d01a vpsrld xmm0, xmm0, 0x1a
03FD0820: c5f9fe8530ffffff vpaddd xmm0, xmm0, xmmword ptr [rbp - 0xd0]
03FD0828: c5f972d006 vpsrld xmm0, xmm0, 6
03FD082D: c5fb70c0e8 vpshuflw xmm0, xmm0, 0xe8
03FD0832: c5f97e02 vmovd dword ptr [rdx], xmm0
03FD0836: c5f9efc0 vpxor xmm0, xmm0, xmm0
03FD083A: c5fa7f01 vmovdqu xmmword ptr [rcx], xmm0
03FD083E: 4883ec08 sub rsp, 8
03FD0842: bf94009500 mov edi, 0x950094
03FD0847: 41b801000000 mov r8d, 1
03FD084D: 4531c9 xor r9d, r9d
03FD0850: 6a00 push 0
03FD0852: 6a00 push 0
03FD0854: 50 push rax
03FD0855: e8369e89ff call 0x386a690
03FD085A: 4883c420 add rsp, 0x20
03FD085E: 488b1d5be9f307 mov rbx, qword ptr [rip + 0x7f3e95b]
03FD0865: 48890514e9f307 mov qword ptr [rip + 0x7f3e914], rax
03FD086C: 4584f6 test r14b, r14b
03FD086F: 747a je 0x3fd08eb
03FD0871: c4e279220542aed405 vpmovsxbq xmm0, word ptr [rip + 0x5d4ae42]
03FD087A: c5fa7f45b0 vmovdqu xmmword ptr [rbp - 0x50], xmm0
03FD087F: c745c0ff0f0000 mov dword ptr [rbp - 0x40], 0xfff
03FD0886: 48c745c400000000 mov qword ptr [rbp - 0x3c], 0
03FD088E: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD0892: 4883f937 cmp rcx, 0x37
03FD0896: 7714 ja 0x3fd08ac
03FD0898: 48ba0000100000018000 movabs rdx, 0x80010000100000
03FD08A2: 480fa3ca bt rdx, rcx
03FD08A6: 0f829b0f0000 jb 0x3fd1847
03FD08AC: 83f976 cmp ecx, 0x76
03FD08AF: 0f84920f0000 je 0x3fd1847
03FD08B5: 488b7808 mov rdi, qword ptr [rax + 8]
03FD08B9: 488d75b0 lea rsi, [rbp - 0x50]
03FD08BD: 4889da mov rdx, rbx
03FD08C0: e8bb8ebffd call 0x1bc9780
03FD08C5: f68568ffffff7f test byte ptr [rbp - 0x98], 0x7f
03FD08CC: 488905ede8f307 mov qword ptr [rip + 0x7f3e8ed], rax
03FD08D3: 756d jne 0x3fd0942
03FD08D5: f68560ffffff7f test byte ptr [rbp - 0xa0], 0x7f
03FD08DC: 8a4d9d mov cl, byte ptr [rbp - 0x63]
03FD08DF: 410f94c6 sete r14b
03FD08E3: 4489f0 mov eax, r14d
03FD08E6: c0e004 shl al, 4
03FD08E9: eb5f jmp 0x3fd094a
03FD08EB: 4885db test rbx, rbx
03FD08EE: 7452 je 0x3fd0942
03FD08F0: 488b4308 mov rax, qword ptr [rbx + 8]
03FD08F4: 4885c0 test rax, rax
03FD08F7: 7429 je 0x3fd0922
03FD08F9: f6401004 test byte ptr [rax + 0x10], 4
03FD08FD: 7523 jne 0x3fd0922
03FD08FF: 488b4030 mov rax, qword ptr [rax + 0x30]
03FD0903: 4885c0 test rax, rax
03FD0906: 741a je 0x3fd0922
03FD0908: 488b08 mov rcx, qword ptr [rax]
03FD090B: 89ca mov edx, ecx
03FD090D: 83e207 and edx, 7
03FD0910: 83fa02 cmp edx, 2
03FD0913: 0f84dc0f0000 je 0x3fd18f5
03FD0919: 4883e1f8 and rcx, 0xfffffffffffffff8
03FD091D: 4889c8 mov rax, rcx
03FD0920: 75e6 jne 0x3fd0908
03FD0922: 4889df mov rdi, rbx
03FD0925: e886b1bffd call 0x1bcbab0
03FD092A: be20000000 mov esi, 0x20
03FD092F: 4889df mov rdi, rbx
03FD0932: e869433dfc call 0x3a4ca0
03FD0937: 48c7057ee8f30700000000 mov qword ptr [rip + 0x7f3e87e], 0
03FD0942: 8a4d9d mov cl, byte ptr [rbp - 0x63]
03FD0945: 4531f6 xor r14d, r14d
03FD0948: 31c0 xor eax, eax
03FD094A: c5f96f8510ffffff vmovdqa xmm0, xmmword ptr [rbp - 0xf0]
03FD0952: 80e1ef and cl, 0xef
03FD0955: 488b352ce8f307 mov rsi, qword ptr [rip + 0x7f3e82c]
03FD095C: 488d5590 lea rdx, [rbp - 0x70]
03FD0960: 08c1 or cl, al
03FD0962: c0e003 shl al, 3
03FD0965: 0c28 or al, 0x28
03FD0967: 884a0d mov byte ptr [rdx + 0xd], cl
03FD096A: 488d4db0 lea rcx, [rbp - 0x50]
03FD096E: 0fb6c0 movzx eax, al
03FD0971: c5f972d019 vpsrld xmm0, xmm0, 0x19
03FD0976: c5f9fe8530ffffff vpaddd xmm0, xmm0, xmmword ptr [rbp - 0xd0]
03FD097E: c5f972d007 vpsrld xmm0, xmm0, 7
03FD0983: c5fb70c0e8 vpshuflw xmm0, xmm0, 0xe8
03FD0988: c5f97e02 vmovd dword ptr [rdx], xmm0
03FD098C: c5f9efc0 vpxor xmm0, xmm0, xmm0
03FD0990: c5fa7f01 vmovdqu xmmword ptr [rcx], xmm0
03FD0994: 4883ec08 sub rsp, 8
03FD0998: bf94009500 mov edi, 0x950094
03FD099D: 41b801000000 mov r8d, 1
03FD09A3: 4531c9 xor r9d, r9d
03FD09A6: 6a00 push 0
03FD09A8: 6a00 push 0
03FD09AA: 50 push rax
03FD09AB: e8e09c89ff call 0x386a690
03FD09B0: 4883c420 add rsp, 0x20
03FD09B4: 488b1d0de8f307 mov rbx, qword ptr [rip + 0x7f3e80d]
03FD09BB: 488905c6e7f307 mov qword ptr [rip + 0x7f3e7c6], rax
03FD09C2: 4584f6 test r14b, r14b
03FD09C5: 747a je 0x3fd0a41
03FD09C7: c4e2792205ecacd405 vpmovsxbq xmm0, word ptr [rip + 0x5d4acec]
03FD09D0: c5fa7f45b0 vmovdqu xmmword ptr [rbp - 0x50], xmm0
03FD09D5: c745c0ff0f0000 mov dword ptr [rbp - 0x40], 0xfff
03FD09DC: 48c745c400000000 mov qword ptr [rbp - 0x3c], 0
03FD09E4: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD09E8: 4883f937 cmp rcx, 0x37
03FD09EC: 7714 ja 0x3fd0a02
03FD09EE: 48ba0000100000018000 movabs rdx, 0x80010000100000
03FD09F8: 480fa3ca bt rdx, rcx
03FD09FC: 0f824e0e0000 jb 0x3fd1850
03FD0A02: 83f976 cmp ecx, 0x76
03FD0A05: 0f84450e0000 je 0x3fd1850
03FD0A0B: 488b7808 mov rdi, qword ptr [rax + 8]
03FD0A0F: 488d75b0 lea rsi, [rbp - 0x50]
03FD0A13: 4889da mov rdx, rbx
03FD0A16: e8658dbffd call 0x1bc9780
03FD0A1B: 80bd68ffffff00 cmp byte ptr [rbp - 0x98], 0
03FD0A22: 4889059fe7f307 mov qword ptr [rip + 0x7f3e79f], rax
03FD0A29: 756d jne 0x3fd0a98
03FD0A2B: 80bd60ffffff00 cmp byte ptr [rbp - 0xa0], 0
03FD0A32: 8a4d9d mov cl, byte ptr [rbp - 0x63]
03FD0A35: 410f94c6 sete r14b
03FD0A39: 4489f0 mov eax, r14d
03FD0A3C: c0e004 shl al, 4
03FD0A3F: eb5f jmp 0x3fd0aa0
03FD0A41: 4885db test rbx, rbx
03FD0A44: 7452 je 0x3fd0a98
03FD0A46: 488b4308 mov rax, qword ptr [rbx + 8]
03FD0A4A: 4885c0 test rax, rax
03FD0A4D: 7429 je 0x3fd0a78
03FD0A4F: f6401004 test byte ptr [rax + 0x10], 4
03FD0A53: 7523 jne 0x3fd0a78
03FD0A55: 488b4030 mov rax, qword ptr [rax + 0x30]
03FD0A59: 4885c0 test rax, rax
03FD0A5C: 741a je 0x3fd0a78
03FD0A5E: 488b08 mov rcx, qword ptr [rax]
03FD0A61: 89ca mov edx, ecx
03FD0A63: 83e207 and edx, 7
03FD0A66: 83fa02 cmp edx, 2
03FD0A69: 0f849d0e0000 je 0x3fd190c
03FD0A6F: 4883e1f8 and rcx, 0xfffffffffffffff8
03FD0A73: 4889c8 mov rax, rcx
03FD0A76: 75e6 jne 0x3fd0a5e
03FD0A78: 4889df mov rdi, rbx
03FD0A7B: e830b0bffd call 0x1bcbab0
03FD0A80: be20000000 mov esi, 0x20
03FD0A85: 4889df mov rdi, rbx
03FD0A88: e813423dfc call 0x3a4ca0
03FD0A8D: 48c70530e7f30700000000 mov qword ptr [rip + 0x7f3e730], 0
03FD0A98: 8a4d9d mov cl, byte ptr [rbp - 0x63]
03FD0A9B: 4531f6 xor r14d, r14d
03FD0A9E: 31c0 xor eax, eax
03FD0AA0: c5f96f8510ffffff vmovdqa xmm0, xmmword ptr [rbp - 0xf0]
03FD0AA8: 80e1ef and cl, 0xef
03FD0AAB: 488b35dee6f307 mov rsi, qword ptr [rip + 0x7f3e6de]
03FD0AB2: 488d5590 lea rdx, [rbp - 0x70]
03FD0AB6: 08c1 or cl, al
03FD0AB8: c0e003 shl al, 3
03FD0ABB: 0c28 or al, 0x28
03FD0ABD: 884a0d mov byte ptr [rdx + 0xd], cl
03FD0AC0: 488d4db0 lea rcx, [rbp - 0x50]
03FD0AC4: 0fb6c0 movzx eax, al
03FD0AC7: c5f972d018 vpsrld xmm0, xmm0, 0x18
03FD0ACC: c5f9fe8530ffffff vpaddd xmm0, xmm0, xmmword ptr [rbp - 0xd0]
03FD0AD4: c4e279000543f8ae05 vpshufb xmm0, xmm0, xmmword ptr [rip + 0x5aef843]
03FD0ADD: c5f97e02 vmovd dword ptr [rdx], xmm0
03FD0AE1: c5f9efc0 vpxor xmm0, xmm0, xmm0
03FD0AE5: c5fa7f01 vmovdqu xmmword ptr [rcx], xmm0
03FD0AE9: 4883ec08 sub rsp, 8
03FD0AED: bf94009500 mov edi, 0x950094
03FD0AF2: 41b801000000 mov r8d, 1
03FD0AF8: 4531c9 xor r9d, r9d
03FD0AFB: 6a00 push 0
03FD0AFD: 6a00 push 0
03FD0AFF: 50 push rax
03FD0B00: e88b9b89ff call 0x386a690
03FD0B05: 4883c420 add rsp, 0x20
03FD0B09: 488b1dc0e6f307 mov rbx, qword ptr [rip + 0x7f3e6c0]
03FD0B10: 48890579e6f307 mov qword ptr [rip + 0x7f3e679], rax
03FD0B17: 4584f6 test r14b, r14b
03FD0B1A: 7456 je 0x3fd0b72
03FD0B1C: c4e279220597abd405 vpmovsxbq xmm0, word ptr [rip + 0x5d4ab97]
03FD0B25: c5fa7f45b0 vmovdqu xmmword ptr [rbp - 0x50], xmm0
03FD0B2A: c745c0ff0f0000 mov dword ptr [rbp - 0x40], 0xfff
03FD0B31: 48c745c400000000 mov qword ptr [rbp - 0x3c], 0
03FD0B39: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD0B3D: 4883f937 cmp rcx, 0x37
03FD0B41: 7714 ja 0x3fd0b57
03FD0B43: 48ba0000100000018000 movabs rdx, 0x80010000100000
03FD0B4D: 480fa3ca bt rdx, rcx
03FD0B51: 0f82020d0000 jb 0x3fd1859
03FD0B57: 83f976 cmp ecx, 0x76
03FD0B5A: 0f84f90c0000 je 0x3fd1859
03FD0B60: 488b7808 mov rdi, qword ptr [rax + 8]
03FD0B64: 488d75b0 lea rsi, [rbp - 0x50]
03FD0B68: 4889da mov rdx, rbx
03FD0B6B: e8108cbffd call 0x1bc9780
03FD0B70: eb4e jmp 0x3fd0bc0
03FD0B72: 4885db test rbx, rbx
03FD0B75: 7450 je 0x3fd0bc7
03FD0B77: 488b4308 mov rax, qword ptr [rbx + 8]
03FD0B7B: 4885c0 test rax, rax
03FD0B7E: 7429 je 0x3fd0ba9
03FD0B80: f6401004 test byte ptr [rax + 0x10], 4
03FD0B84: 7523 jne 0x3fd0ba9
03FD0B86: 488b4030 mov rax, qword ptr [rax + 0x30]
03FD0B8A: 4885c0 test rax, rax
03FD0B8D: 741a je 0x3fd0ba9
03FD0B8F: 488b08 mov rcx, qword ptr [rax]
03FD0B92: 89ca mov edx, ecx
03FD0B94: 83e207 and edx, 7
03FD0B97: 83fa02 cmp edx, 2
03FD0B9A: 0f84830d0000 je 0x3fd1923
03FD0BA0: 4883e1f8 and rcx, 0xfffffffffffffff8
03FD0BA4: 4889c8 mov rax, rcx
03FD0BA7: 75e6 jne 0x3fd0b8f
03FD0BA9: 4889df mov rdi, rbx
03FD0BAC: e8ffaebffd call 0x1bcbab0
03FD0BB1: be20000000 mov esi, 0x20
03FD0BB6: 4889df mov rdi, rbx
03FD0BB9: e8e2403dfc call 0x3a4ca0
03FD0BBE: 31c0 xor eax, eax
03FD0BC0: 48890509e6f307 mov qword ptr [rip + 0x7f3e609], rax
03FD0BC7: 80659def and byte ptr [rbp - 0x63], 0xef
03FD0BCB: 488b8568ffffff mov rax, qword ptr [rbp - 0x98]
03FD0BD2: 4c8bad60ffffff mov r13, qword ptr [rbp - 0xa0]
03FD0BD9: 488d5d82 lea rbx, [rbp - 0x7e]
03FD0BDD: 488b3524e6f307 mov rsi, qword ptr [rip + 0x7f3e624]
03FD0BE4: 4c8d7db0 lea r15, [rbp - 0x50]
03FD0BE8: c5f9efc0 vpxor xmm0, xmm0, xmm0
03FD0BEC: c4c17a7f07 vmovdqu xmmword ptr [r15], xmm0
03FD0BF1: 668903 mov word ptr [rbx], ax
03FD0BF4: 66b80100 mov ax, 1
03FD0BF8: 6644896b02 mov word ptr [rbx + 2], r13w
03FD0BFD: 66894304 mov word ptr [rbx + 4], ax
03FD0C01: b001 mov al, 1
03FD0C03: 88430a mov byte ptr [rbx + 0xa], al
03FD0C06: c74306011aff00 mov dword ptr [rbx + 6], 0xff1a01
03FD0C0D: 66c7430b0000 mov word ptr [rbx + 0xb], 0
03FD0C13: c6430d00 mov byte ptr [rbx + 0xd], 0
03FD0C17: 4883ec08 sub rsp, 8
03FD0C1B: 4531e4 xor r12d, r12d
03FD0C1E: b828000000 mov eax, 0x28
03FD0C23: c78530ffffff01000000 mov dword ptr [rbp - 0xd0], 1
03FD0C2D: bfa300ae00 mov edi, 0xae00a3
03FD0C32: 4889da mov rdx, rbx
03FD0C35: 4c89f9 mov rcx, r15
03FD0C38: 41b801000000 mov r8d, 1
03FD0C3E: 4531c9 xor r9d, r9d
03FD0C41: 4154 push r12
03FD0C43: 4154 push r12
03FD0C45: 50 push rax
03FD0C46: e8459a89ff call 0x386a690
03FD0C4B: 4883c420 add rsp, 0x20
03FD0C4F: 488b35aae5f307 mov rsi, qword ptr [rip + 0x7f3e5aa]
03FD0C56: c5f9efc0 vpxor xmm0, xmm0, xmm0
03FD0C5A: 488905a7e5f307 mov qword ptr [rip + 0x7f3e5a7], rax
03FD0C61: c4c17a7f07 vmovdqu xmmword ptr [r15], xmm0
03FD0C66: 4883ec08 sub rsp, 8
03FD0C6A: 4c8d75b0 lea r14, [rbp - 0x50]
03FD0C6E: bf9c00a400 mov edi, 0xa4009c
03FD0C73: 4889da mov rdx, rbx
03FD0C76: 41b801000000 mov r8d, 1
03FD0C7C: 4531c9 xor r9d, r9d
03FD0C7F: 4c89f1 mov rcx, r14
03FD0C82: 4154 push r12
03FD0C84: 4154 push r12
03FD0C86: b828000000 mov eax, 0x28
03FD0C8B: 50 push rax
03FD0C8C: e8ff9989ff call 0x386a690
03FD0C91: 4883c420 add rsp, 0x20
03FD0C95: 48890564e5f307 mov qword ptr [rip + 0x7f3e564], rax
03FD0C9C: 8b8558ffffff mov eax, dword ptr [rbp - 0xa8]
03FD0CA2: 488b3597e6f307 mov rsi, qword ptr [rip + 0x7f3e697]
03FD0CA9: c5f9efc0 vpxor xmm0, xmm0, xmm0
03FD0CAD: c4c17a7f06 vmovdqu xmmword ptr [r14], xmm0
03FD0CB2: 668903 mov word ptr [rbx], ax
03FD0CB5: 8b855cffffff mov eax, dword ptr [rbp - 0xa4]
03FD0CBB: 66894302 mov word ptr [rbx + 2], ax
03FD0CBF: 4883ec08 sub rsp, 8
03FD0CC3: 488d4db0 lea rcx, [rbp - 0x50]
03FD0CC7: bfb800b900 mov edi, 0xb900b8
03FD0CCC: 4889da mov rdx, rbx
03FD0CCF: 41b801000000 mov r8d, 1
03FD0CD5: 4531c9 xor r9d, r9d
03FD0CD8: 4154 push r12
03FD0CDA: 4154 push r12
03FD0CDC: b828000000 mov eax, 0x28
03FD0CE1: 50 push rax
03FD0CE2: e8a99989ff call 0x386a690
03FD0CE7: 4883c420 add rsp, 0x20
03FD0CEB: 488bbd28ffffff mov rdi, qword ptr [rbp - 0xd8]
03FD0CF2: 48890547e6f307 mov qword ptr [rip + 0x7f3e647], rax
03FD0CF9: e8e2a489ff call 0x386b1e0
03FD0CFE: 4489ee mov esi, r13d
03FD0D01: 488bbd68ffffff mov rdi, qword ptr [rbp - 0x98]
03FD0D08: e8f39089ff call 0x3869e00
03FD0D0D: 488d45a0 lea rax, [rbp - 0x60]
03FD0D11: 66b90100 mov cx, 1
03FD0D15: b201 mov dl, 1
03FD0D17: 4531f6 xor r14d, r14d
03FD0D1A: c7400900010000 mov dword ptr [rax + 9], 0x100
03FD0D21: c64008ff mov byte ptr [rax + 8], 0xff
03FD0D25: 66894804 mov word ptr [rax + 4], cx
03FD0D29: 885006 mov byte ptr [rax + 6], dl
03FD0D2C: c6400d10 mov byte ptr [rax + 0xd], 0x10
03FD0D30: 8b8530ffffff mov eax, dword ptr [rbp - 0xd0]
03FD0D36: 408a3577ae7e0a mov sil, byte ptr [rip + 0xa7eae77]
03FD0D3D: 4c8d25dce4f307 lea r12, [rip + 0x7f3e4dc]
03FD0D44: c5f9efc0 vpxor xmm0, xmm0, xmm0
03FD0D48: c5fa7f45b0 vmovdqu xmmword ptr [rbp - 0x50], xmm0
03FD0D4D: 01c0 add eax, eax
03FD0D4F: 4000f6 add sil, sil
03FD0D52: f3440fbce8 tzcnt r13d, eax
03FD0D57: 898530ffffff mov dword ptr [rbp - 0xd0], eax
03FD0D5D: 4080ce18 or sil, 0x18
03FD0D61: c4e213f78568ffffff shrx eax, dword ptr [rbp - 0x98], r13d
03FD0D6A: c4e213f78d60ffffff shrx ecx, dword ptr [rbp - 0xa0], r13d
03FD0D73: 668945a0 mov word ptr [rbp - 0x60], ax
03FD0D77: 66894da2 mov word ptr [rbp - 0x5e], cx
03FD0D7B: 408875a7 mov byte ptr [rbp - 0x59], sil
03FD0D7F: 4b8b3426 mov rsi, qword ptr [r14 + r12]
03FD0D83: 898510ffffff mov dword ptr [rbp - 0xf0], eax
03FD0D89: 898d28ffffff mov dword ptr [rbp - 0xd8], ecx
03FD0D8F: 4883ec08 sub rsp, 8
03FD0D93: 488d55a0 lea rdx, [rbp - 0x60]
03FD0D97: 4c89f9 mov rcx, r15
03FD0D9A: 31db xor ebx, ebx
03FD0D9C: bfab00ac00 mov edi, 0xac00ab
03FD0DA1: 41b801000000 mov r8d, 1
03FD0DA7: 4531c9 xor r9d, r9d
03FD0DAA: 53 push rbx
03FD0DAB: 6a00 push 0
03FD0DAD: 68a8000000 push 0xa8
03FD0DB2: e8d99889ff call 0x386a690
03FD0DB7: 4883c420 add rsp, 0x20
03FD0DBB: c5f810059dfead05 vmovups xmm0, xmmword ptr [rip + 0x5adfe9d]
03FD0DC3: 488d0d86e4f307 lea rcx, [rip + 0x7f3e486]
03FD0DCA: 4b890426 mov qword ptr [r14 + r12], rax
03FD0DCE: 498b140e mov rdx, qword ptr [r14 + rcx]
03FD0DD2: c5f81145b0 vmovups xmmword ptr [rbp - 0x50], xmm0
03FD0DD7: c745c0ff0f0000 mov dword ptr [rbp - 0x40], 0xfff
03FD0DDE: 48895dc4 mov qword ptr [rbp - 0x3c], rbx
03FD0DE2: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD0DE6: 4883f937 cmp rcx, 0x37
03FD0DEA: 7714 ja 0x3fd0e00
03FD0DEC: 48be0000100000018000 movabs rsi, 0x80010000100000
03FD0DF6: 480fa3ce bt rsi, rcx
03FD0DFA: 0f8248020000 jb 0x3fd1048
03FD0E00: 83f976 cmp ecx, 0x76
03FD0E03: 0f843f020000 je 0x3fd1048
03FD0E09: c46213f7bd58ffffff shrx r15d, dword ptr [rbp - 0xa8], r13d
03FD0E12: c46213f7ad5cffffff shrx r13d, dword ptr [rbp - 0xa4], r13d
03FD0E1B: 488b7808 mov rdi, qword ptr [rax + 8]
03FD0E1F: 488d5db0 lea rbx, [rbp - 0x50]
03FD0E23: 4889de mov rsi, rbx
03FD0E26: e85589bffd call 0x1bc9780
03FD0E2B: 4c8d25aee4f307 lea r12, [rip + 0x7f3e4ae]
03FD0E32: 488d0d17e4f307 lea rcx, [rip + 0x7f3e417]
03FD0E39: c5f857c0 vxorps xmm0, xmm0, xmm0
03FD0E3D: c5f81145b0 vmovups xmmword ptr [rbp - 0x50], xmm0
03FD0E42: 4b8b3426 mov rsi, qword ptr [r14 + r12]
03FD0E46: 4989040e mov qword ptr [r14 + rcx], rax
03FD0E4A: 4883ec08 sub rsp, 8
03FD0E4E: 4889d9 mov rcx, rbx
03FD0E51: 488d55a0 lea rdx, [rbp - 0x60]
03FD0E55: 31db xor ebx, ebx
03FD0E57: bfad00ad00 mov edi, 0xad00ad
03FD0E5C: 41b801000000 mov r8d, 1
03FD0E62: 4531c9 xor r9d, r9d
03FD0E65: 53 push rbx
03FD0E66: 6a00 push 0
03FD0E68: 68a8000000 push 0xa8
03FD0E6D: e81e9889ff call 0x386a690
03FD0E72: 4883c420 add rsp, 0x20
03FD0E76: c5f81005e2fdad05 vmovups xmm0, xmmword ptr [rip + 0x5adfde2]
03FD0E7E: 488d0d8be4f307 lea rcx, [rip + 0x7f3e48b]
03FD0E85: 4b890426 mov qword ptr [r14 + r12], rax
03FD0E89: 498b140e mov rdx, qword ptr [r14 + rcx]
03FD0E8D: c5f81145b0 vmovups xmmword ptr [rbp - 0x50], xmm0
03FD0E92: c745c0ff0f0000 mov dword ptr [rbp - 0x40], 0xfff
03FD0E99: 48895dc4 mov qword ptr [rbp - 0x3c], rbx
03FD0E9D: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD0EA1: 4883f937 cmp rcx, 0x37
03FD0EA5: 7714 ja 0x3fd0ebb
03FD0EA7: 48be0000100000018000 movabs rsi, 0x80010000100000
03FD0EB1: 480fa3ce bt rsi, rcx
03FD0EB5: 0f8296010000 jb 0x3fd1051
03FD0EBB: 83f976 cmp ecx, 0x76
03FD0EBE: 0f848d010000 je 0x3fd1051
03FD0EC4: 488b7808 mov rdi, qword ptr [rax + 8]
03FD0EC8: 488d5db0 lea rbx, [rbp - 0x50]
03FD0ECC: 4889de mov rsi, rbx
03FD0ECF: e8ac88bffd call 0x1bc9780
03FD0ED4: 6644897da0 mov word ptr [rbp - 0x60], r15w
03FD0ED9: 6644896da2 mov word ptr [rbp - 0x5e], r13w
03FD0EDE: 4c8d2d6be4f307 lea r13, [rip + 0x7f3e46b]
03FD0EE5: 488d0d24e4f307 lea rcx, [rip + 0x7f3e424]
03FD0EEC: 4989df mov r15, rbx
03FD0EEF: c5f857c0 vxorps xmm0, xmm0, xmm0
03FD0EF3: c5f81145b0 vmovups xmmword ptr [rbp - 0x50], xmm0
03FD0EF8: 4b8b342e mov rsi, qword ptr [r14 + r13]
03FD0EFC: 4989040e mov qword ptr [r14 + rcx], rax
03FD0F00: 4883ec08 sub rsp, 8
03FD0F04: 4889d9 mov rcx, rbx
03FD0F07: 488d55a0 lea rdx, [rbp - 0x60]
03FD0F0B: 31db xor ebx, ebx
03FD0F0D: bfb800b800 mov edi, 0xb800b8
03FD0F12: 41b801000000 mov r8d, 1
03FD0F18: 4531c9 xor r9d, r9d
03FD0F1B: 53 push rbx
03FD0F1C: 6a00 push 0
03FD0F1E: 68a8000000 push 0xa8
03FD0F23: e8689789ff call 0x386a690
03FD0F28: 4883c420 add rsp, 0x20
03FD0F2C: c5f810052cfdad05 vmovups xmm0, xmmword ptr [rip + 0x5adfd2c]
03FD0F34: 4c8d2545e4f307 lea r12, [rip + 0x7f3e445]
03FD0F3B: 4b89042e mov qword ptr [r14 + r13], rax
03FD0F3F: 4b8b1426 mov rdx, qword ptr [r14 + r12]
03FD0F43: c5f81145b0 vmovups xmmword ptr [rbp - 0x50], xmm0
03FD0F48: c745c0ff0f0000 mov dword ptr [rbp - 0x40], 0xfff
03FD0F4F: 48895dc4 mov qword ptr [rbp - 0x3c], rbx
03FD0F53: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD0F57: 4883f937 cmp rcx, 0x37
03FD0F5B: 7714 ja 0x3fd0f71
03FD0F5D: 48be0000100000018000 movabs rsi, 0x80010000100000
03FD0F67: 480fa3ce bt rsi, rcx
03FD0F6B: 0f82e9000000 jb 0x3fd105a
03FD0F71: 83f976 cmp ecx, 0x76
03FD0F74: 0f84e0000000 je 0x3fd105a
03FD0F7A: 488b7808 mov rdi, qword ptr [rax + 8]
03FD0F7E: 4c89fe mov rsi, r15
03FD0F81: e8fa87bffd call 0x1bc9780
03FD0F86: 4b890426 mov qword ptr [r14 + r12], rax
03FD0F8A: 8b8510ffffff mov eax, dword ptr [rbp - 0xf0]
03FD0F90: 4c8d25e9e2f307 lea r12, [rip + 0x7f3e2e9]
03FD0F97: c5f857c0 vxorps xmm0, xmm0, xmm0
03FD0F9B: c5f81145b0 vmovups xmmword ptr [rbp - 0x50], xmm0
03FD0FA0: 4b8b3426 mov rsi, qword ptr [r14 + r12]
03FD0FA4: 668945a0 mov word ptr [rbp - 0x60], ax
03FD0FA8: 8b8528ffffff mov eax, dword ptr [rbp - 0xd8]
03FD0FAE: 668945a2 mov word ptr [rbp - 0x5e], ax
03FD0FB2: c645a736 mov byte ptr [rbp - 0x59], 0x36
03FD0FB6: 4883ec08 sub rsp, 8
03FD0FBA: 488d55a0 lea rdx, [rbp - 0x60]
03FD0FBE: 4c89f9 mov rcx, r15
03FD0FC1: 31db xor ebx, ebx
03FD0FC3: bfab00ac00 mov edi, 0xac00ab
03FD0FC8: 41b801000000 mov r8d, 1
03FD0FCE: 4531c9 xor r9d, r9d
03FD0FD1: 53 push rbx
03FD0FD2: 6a00 push 0
03FD0FD4: 68a8000000 push 0xa8
03FD0FD9: e8b29689ff call 0x386a690
03FD0FDE: 4883c420 add rsp, 0x20
03FD0FE2: c4e2792205d1a6d405 vpmovsxbq xmm0, word ptr [rip + 0x5d4a6d1]
03FD0FEB: 4b890426 mov qword ptr [r14 + r12], rax
03FD0FEF: 4c8d25bae2f307 lea r12, [rip + 0x7f3e2ba]
03FD0FF6: 4b8b1426 mov rdx, qword ptr [r14 + r12]
03FD0FFA: c5fa7f45b0 vmovdqu xmmword ptr [rbp - 0x50], xmm0
03FD0FFF: c745c0ff0f0000 mov dword ptr [rbp - 0x40], 0xfff
03FD1006: 48895dc4 mov qword ptr [rbp - 0x3c], rbx
03FD100A: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD100E: 4883f937 cmp rcx, 0x37
03FD1012: 7710 ja 0x3fd1024
03FD1014: 48be0000100000018000 movabs rsi, 0x80010000100000
03FD101E: 480fa3ce bt rsi, rcx
03FD1022: 723f jb 0x3fd1063
03FD1024: 83f976 cmp ecx, 0x76
03FD1027: 743a je 0x3fd1063
03FD1029: 488b7808 mov rdi, qword ptr [rax + 8]
03FD102D: 4c89fe mov rsi, r15
03FD1030: e84b87bffd call 0x1bc9780
03FD1035: 4b890426 mov qword ptr [r14 + r12], rax
03FD1039: 4983c608 add r14, 8
03FD103D: 4983fe28 cmp r14, 0x28
03FD1041: 7426 je 0x3fd1069
03FD1043: e9e8fcffff jmp 0x3fd0d30
03FD1048: c645c801 mov byte ptr [rbp - 0x38], 1
03FD104C: e9b8fdffff jmp 0x3fd0e09
03FD1051: c645c801 mov byte ptr [rbp - 0x38], 1
03FD1055: e96afeffff jmp 0x3fd0ec4
03FD105A: c645c801 mov byte ptr [rbp - 0x38], 1
03FD105E: e917ffffff jmp 0x3fd0f7a
03FD1063: c645c801 mov byte ptr [rbp - 0x38], 1
03FD1067: ebc0 jmp 0x3fd1029
03FD1069: 8b8550ffffff mov eax, dword ptr [rbp - 0xb0]
03FD106F: 488d5d82 lea rbx, [rbp - 0x7e]
03FD1073: 488b35c6014007 mov rsi, qword ptr [rip + 0x74001c6]
03FD107A: 4c8d75b0 lea r14, [rbp - 0x50]
03FD107E: c5f9efc0 vpxor xmm0, xmm0, xmm0
03FD1082: c4c17a7f06 vmovdqu xmmword ptr [r14], xmm0
03FD1087: 668903 mov word ptr [rbx], ax
03FD108A: 8b8554ffffff mov eax, dword ptr [rbp - 0xac]
03FD1090: 66894302 mov word ptr [rbx + 2], ax
03FD1094: 8a051aab7e0a mov al, byte ptr [rip + 0xa7eab1a]
03FD109A: 00c0 add al, al
03FD109C: 0c18 or al, 0x18
03FD109E: 884307 mov byte ptr [rbx + 7], al
03FD10A1: 4883ec08 sub rsp, 8
03FD10A5: b828000000 mov eax, 0x28
03FD10AA: 4889da mov rdx, rbx
03FD10AD: 4c89f1 mov rcx, r14
03FD10B0: 4531ff xor r15d, r15d
03FD10B3: bfab00ae00 mov edi, 0xae00ab
03FD10B8: 41b801000000 mov r8d, 1
03FD10BE: 4531c9 xor r9d, r9d
03FD10C1: 4157 push r15
03FD10C3: 4157 push r15
03FD10C5: 50 push rax
03FD10C6: 41bc28000000 mov r12d, 0x28
03FD10CC: e8bf9589ff call 0x386a690
03FD10D1: 4883c420 add rsp, 0x20
03FD10D5: 48890564014007 mov qword ptr [rip + 0x7400164], rax
03FD10DC: c5f9efc0 vpxor xmm0, xmm0, xmm0
03FD10E0: c4c17a7f06 vmovdqu xmmword ptr [r14], xmm0
03FD10E5: 488b355c014007 mov rsi, qword ptr [rip + 0x740015c]
03FD10EC: 4883ec08 sub rsp, 8
03FD10F0: 4c8d6db0 lea r13, [rbp - 0x50]
03FD10F4: 4889da mov rdx, rbx
03FD10F7: bfab00ae00 mov edi, 0xae00ab
03FD10FC: 41b801000000 mov r8d, 1
03FD1102: 4531c9 xor r9d, r9d
03FD1105: 4c89e9 mov rcx, r13
03FD1108: 4157 push r15
03FD110A: 4157 push r15
03FD110C: 4154 push r12
03FD110E: e87d9589ff call 0x386a690
03FD1113: 4883c420 add rsp, 0x20
03FD1117: 8b8d48ffffff mov ecx, dword ptr [rbp - 0xb8]
03FD111D: 48890524014007 mov qword ptr [rip + 0x7400124], rax
03FD1124: 8a058aaa7e0a mov al, byte ptr [rip + 0xa7eaa8a]
03FD112A: 488d5da0 lea rbx, [rbp - 0x60]
03FD112E: 488b35a3e1f307 mov rsi, qword ptr [rip + 0x7f3e1a3]
03FD1135: 41b401 mov r12b, 1
03FD1138: c5f9efc0 vpxor xmm0, xmm0, xmm0
03FD113C: c4c17a7f4500 vmovdqu xmmword ptr [r13], xmm0
03FD1142: 66890b mov word ptr [rbx], cx
03FD1145: 8b8d4cffffff mov ecx, dword ptr [rbp - 0xb4]
03FD114B: 00c0 add al, al
03FD114D: 0c18 or al, 0x18
03FD114F: 66894b02 mov word ptr [rbx + 2], cx
03FD1153: 66b90100 mov cx, 1
03FD1157: 66c74308ff00 mov word ptr [rbx + 8], 0xff
03FD115D: 66894b04 mov word ptr [rbx + 4], cx
03FD1161: 884307 mov byte ptr [rbx + 7], al
03FD1164: 4488630a mov byte ptr [rbx + 0xa], r12b
03FD1168: 44886306 mov byte ptr [rbx + 6], r12b
03FD116C: 6644897b0b mov word ptr [rbx + 0xb], r15w
03FD1171: 44887b0d mov byte ptr [rbx + 0xd], r15b
03FD1175: 4883ec08 sub rsp, 8
03FD1179: 4889da mov rdx, rbx
03FD117C: 4c89f1 mov rcx, r14
03FD117F: bfab00ac00 mov edi, 0xac00ab
03FD1184: 41b801000000 mov r8d, 1
03FD118A: 4531c9 xor r9d, r9d
03FD118D: 4157 push r15
03FD118F: 4157 push r15
03FD1191: b828000000 mov eax, 0x28
03FD1196: 50 push rax
03FD1197: 41bd28000000 mov r13d, 0x28
03FD119D: e8ee9489ff call 0x386a690
03FD11A2: 4883c420 add rsp, 0x20
03FD11A6: 4889052be1f307 mov qword ptr [rip + 0x7f3e12b], rax
03FD11AD: 488b8568ffffff mov rax, qword ptr [rbp - 0x98]
03FD11B4: 66be0100 mov si, 1
03FD11B8: c5f9efc0 vpxor xmm0, xmm0, xmm0
03FD11BC: c4c17a7f06 vmovdqu xmmword ptr [r14], xmm0
03FD11C1: 668903 mov word ptr [rbx], ax
03FD11C4: 488b8560ffffff mov rax, qword ptr [rbp - 0xa0]
03FD11CB: 66894302 mov word ptr [rbx + 2], ax
03FD11CF: 66897304 mov word ptr [rbx + 4], si
03FD11D3: 488b3516e0f307 mov rsi, qword ptr [rip + 0x7f3e016]
03FD11DA: 4488630a mov byte ptr [rbx + 0xa], r12b
03FD11DE: c743060123ff00 mov dword ptr [rbx + 6], 0xff2301
03FD11E5: 6644897b0b mov word ptr [rbx + 0xb], r15w
03FD11EA: 44887b0d mov byte ptr [rbx + 0xd], r15b
03FD11EE: 4883ec08 sub rsp, 8
03FD11F2: 4889da mov rdx, rbx
03FD11F5: 4c89f1 mov rcx, r14
03FD11F8: bf9800a400 mov edi, 0xa40098
03FD11FD: 41b801000000 mov r8d, 1
03FD1203: 4531c9 xor r9d, r9d
03FD1206: 4157 push r15
03FD1208: 4157 push r15
03FD120A: 4155 push r13
03FD120C: e87f9489ff call 0x386a690
03FD1211: 4883c420 add rsp, 0x20
03FD1215: 488b35dcdff307 mov rsi, qword ptr [rip + 0x7f3dfdc]
03FD121C: c5f9efc0 vpxor xmm0, xmm0, xmm0
03FD1220: 488905c9dff307 mov qword ptr [rip + 0x7f3dfc9], rax
03FD1227: c4c17a7f06 vmovdqu xmmword ptr [r14], xmm0
03FD122C: 4883ec08 sub rsp, 8
03FD1230: 4889da mov rdx, rbx
03FD1233: 4c89f1 mov rcx, r14
03FD1236: bf9800a400 mov edi, 0xa40098
03FD123B: 41b801000000 mov r8d, 1
03FD1241: 4531c9 xor r9d, r9d
03FD1244: 4157 push r15
03FD1246: 4157 push r15
03FD1248: 4155 push r13
03FD124A: e8419489ff call 0x386a690
03FD124F: 4883c420 add rsp, 0x20
03FD1253: 440fb71555997209 movzx r10d, word ptr [rip + 0x9729955]
03FD125B: 0fb70d52997209 movzx ecx, word ptr [rip + 0x9729952]
03FD1262: 66be0100 mov si, 1
03FD1266: c5f9efc0 vpxor xmm0, xmm0, xmm0
03FD126A: 48890587dff307 mov qword ptr [rip + 0x7f3df87], rax
03FD1271: c4c17a7f06 vmovdqu xmmword ptr [r14], xmm0
03FD1276: 66448913 mov word ptr [rbx], r10w
03FD127A: 66894b02 mov word ptr [rbx + 2], cx
03FD127E: 66897304 mov word ptr [rbx + 4], si
03FD1282: 488b35bfdef307 mov rsi, qword ptr [rip + 0x7f3debf]
03FD1289: 4488630a mov byte ptr [rbx + 0xa], r12b
03FD128D: c74306010aff00 mov dword ptr [rbx + 6], 0xff0a01
03FD1294: 6644897b0b mov word ptr [rbx + 0xb], r15w
03FD1299: c6430d10 mov byte ptr [rbx + 0xd], 0x10
03FD129D: 4883ec08 sub rsp, 8
03FD12A1: 488d5db0 lea rbx, [rbp - 0x50]
03FD12A5: 488d55a0 lea rdx, [rbp - 0x60]
03FD12A9: bf8f00a400 mov edi, 0xa4008f
03FD12AE: 41b801000000 mov r8d, 1
03FD12B4: 4531c9 xor r9d, r9d
03FD12B7: 4889d9 mov rcx, rbx
03FD12BA: 4157 push r15
03FD12BC: 4157 push r15
03FD12BE: 68a8000000 push 0xa8
03FD12C3: e8c89389ff call 0x386a690
03FD12C8: 4883c420 add rsp, 0x20
03FD12CC: c5f810058cf9ad05 vmovups xmm0, xmmword ptr [rip + 0x5adf98c]
03FD12D4: 4889056ddef307 mov qword ptr [rip + 0x7f3de6d], rax
03FD12DB: 488b156edef307 mov rdx, qword ptr [rip + 0x7f3de6e]
03FD12E2: c5f81103 vmovups xmmword ptr [rbx], xmm0
03FD12E6: c74310ff0f0000 mov dword ptr [rbx + 0x10], 0xfff
03FD12ED: 4c897b14 mov qword ptr [rbx + 0x14], r15
03FD12F1: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD12F5: 4883f937 cmp rcx, 0x37
03FD12F9: 7714 ja 0x3fd130f
03FD12FB: 48be0000100000018000 movabs rsi, 0x80010000100000
03FD1305: 480fa3ce bt rsi, rcx
03FD1309: 0f82f3040000 jb 0x3fd1802
03FD130F: 83f976 cmp ecx, 0x76
03FD1312: 0f84ea040000 je 0x3fd1802
03FD1318: 488b7808 mov rdi, qword ptr [rax + 8]
03FD131C: 4889de mov rsi, rbx
03FD131F: e85c84bffd call 0x1bc9780
03FD1324: 488b8d68ffffff mov rcx, qword ptr [rbp - 0x98]
03FD132B: 4889051edef307 mov qword ptr [rip + 0x7f3de1e], rax
03FD1332: 8a057ca87e0a mov al, byte ptr [rip + 0xa7ea87c]
03FD1338: 488d9574ffffff lea rdx, [rbp - 0x8c]
03FD133F: 488b353a4dd508 mov rsi, qword ptr [rip + 0x8d54d3a]
03FD1346: c5f857c0 vxorps xmm0, xmm0, xmm0
03FD134A: 66890a mov word ptr [rdx], cx
03FD134D: 488b8d60ffffff mov rcx, qword ptr [rbp - 0xa0]
03FD1354: 00c0 add al, al
03FD1356: 0c18 or al, 0x18
03FD1358: 66894a02 mov word ptr [rdx + 2], cx
03FD135C: b101 mov cl, 1
03FD135E: 66c74208ff00 mov word ptr [rdx + 8], 0xff
03FD1364: 66c742040100 mov word ptr [rdx + 4], 1
03FD136A: 884207 mov byte ptr [rdx + 7], al
03FD136D: 884a0a mov byte ptr [rdx + 0xa], cl
03FD1370: 884a06 mov byte ptr [rdx + 6], cl
03FD1373: 488d4da0 lea rcx, [rbp - 0x60]
03FD1377: 66c7420b0000 mov word ptr [rdx + 0xb], 0
03FD137D: c6420d10 mov byte ptr [rdx + 0xd], 0x10
03FD1381: c5f81101 vmovups xmmword ptr [rcx], xmm0
03FD1385: 4883ec08 sub rsp, 8
03FD1389: 4531f6 xor r14d, r14d
03FD138C: bfa500af00 mov edi, 0xaf00a5
03FD1391: 41b801000000 mov r8d, 1
03FD1397: 4531c9 xor r9d, r9d
03FD139A: 4156 push r14
03FD139C: 6a00 push 0
03FD139E: 68a8000000 push 0xa8
03FD13A3: e8e89289ff call 0x386a690
03FD13A8: 4883c420 add rsp, 0x20
03FD13AC: c5f81005acf8ad05 vmovups xmm0, xmmword ptr [rip + 0x5adf8ac]
03FD13B4: 488905c54cd508 mov qword ptr [rip + 0x8d54cc5], rax
03FD13BB: 488b154edef307 mov rdx, qword ptr [rip + 0x7f3de4e]
03FD13C2: c5f81103 vmovups xmmword ptr [rbx], xmm0
03FD13C6: c74310ff0f0000 mov dword ptr [rbx + 0x10], 0xfff
03FD13CD: 4c897314 mov qword ptr [rbx + 0x14], r14
03FD13D1: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD13D5: 4883f937 cmp rcx, 0x37
03FD13D9: 7714 ja 0x3fd13ef
03FD13DB: 48be0000100000018000 movabs rsi, 0x80010000100000
03FD13E5: 480fa3ce bt rsi, rcx
03FD13E9: 0f821c040000 jb 0x3fd180b
03FD13EF: 83f976 cmp ecx, 0x76
03FD13F2: 0f8413040000 je 0x3fd180b
03FD13F8: 488b7808 mov rdi, qword ptr [rax + 8]
03FD13FC: 488d75b0 lea rsi, [rbp - 0x50]
03FD1400: e87b83bffd call 0x1bc9780
03FD1405: 48890504def307 mov qword ptr [rip + 0x7f3de04], rax
03FD140C: 488b8568ffffff mov rax, qword ptr [rbp - 0x98]
03FD1413: 8b0d97977209 mov ecx, dword ptr [rip + 0x9729797]
03FD1419: 66898574ffffff mov word ptr [rbp - 0x8c], ax
03FD1420: 488b8560ffffff mov rax, qword ptr [rbp - 0xa0]
03FD1427: 66898576ffffff mov word ptr [rbp - 0x8a], ax
03FD142E: 66c78578ffffff0100 mov word ptr [rbp - 0x88], 1
03FD1437: c6857effffff01 mov byte ptr [rbp - 0x82], 1
03FD143E: c7857affffff0128ff00 mov dword ptr [rbp - 0x86], 0xff2801
03FD1448: c6458100 mov byte ptr [rbp - 0x7f], 0
03FD144C: 66c7857fffffff0000 mov word ptr [rbp - 0x81], 0
03FD1455: 3b0d05df7209 cmp ecx, dword ptr [rip + 0x972df05]
03FD145B: 7513 jne 0x3fd1470
03FD145D: 8b0d01df7209 mov ecx, dword ptr [rip + 0x972df01]
03FD1463: b848010000 mov eax, 0x148
03FD1468: 390d46977209 cmp dword ptr [rip + 0x9729746], ecx
03FD146E: 7409 je 0x3fd1479
03FD1470: b8c8010000 mov eax, 0x1c8
03FD1475: c6458110 mov byte ptr [rbp - 0x7f], 0x10
03FD1479: 488b35b0dcf307 mov rsi, qword ptr [rip + 0x7f3dcb0]
03FD1480: 488d4db0 lea rcx, [rbp - 0x50]
03FD1484: 31db xor ebx, ebx
03FD1486: 488919 mov qword ptr [rcx], rbx
03FD1489: 4883ec08 sub rsp, 8
03FD148D: 488d9574ffffff lea rdx, [rbp - 0x8c]
03FD1494: bfa500ae00 mov edi, 0xae00a5
03FD1499: 41b801000000 mov r8d, 1
03FD149F: 4531c9 xor r9d, r9d
03FD14A2: 53 push rbx
03FD14A3: 6a00 push 0
03FD14A5: 50 push rax
03FD14A6: e8e59189ff call 0x386a690
03FD14AB: 4883c420 add rsp, 0x20
03FD14AF: 488d75a0 lea rsi, [rbp - 0x60]
03FD14B3: 48890576dcf307 mov qword ptr [rip + 0x7f3dc76], rax
03FD14BA: 488b157fdcf307 mov rdx, qword ptr [rip + 0x7f3dc7f]
03FD14C1: 48891e mov qword ptr [rsi], rbx
03FD14C4: c74608ff0f0000 mov dword ptr [rsi + 8], 0xfff
03FD14CB: 66c7460c0001 mov word ptr [rsi + 0xc], 0x100
03FD14D1: c6460e01 mov byte ptr [rsi + 0xe], 1
03FD14D5: 488b7808 mov rdi, qword ptr [rax + 8]
03FD14D9: e8728dbffd call 0x1bca250
03FD14DE: 4889055bdcf307 mov qword ptr [rip + 0x7f3dc5b], rax
03FD14E5: 8b05c5967209 mov eax, dword ptr [rip + 0x97296c5]
03FD14EB: 3b056fde7209 cmp eax, dword ptr [rip + 0x972de6f]
03FD14F1: 7569 jne 0x3fd155c
03FD14F3: 8b056bde7209 mov eax, dword ptr [rip + 0x972de6b]
03FD14F9: 3905b5967209 cmp dword ptr [rip + 0x97296b5], eax
03FD14FF: 755b jne 0x3fd155c
03FD1501: 488b1d30dcf307 mov rbx, qword ptr [rip + 0x7f3dc30]
03FD1508: 4885db test rbx, rbx
03FD150B: 0f84b0000000 je 0x3fd15c1
03FD1511: 488b4308 mov rax, qword ptr [rbx + 8]
03FD1515: 4885c0 test rax, rax
03FD1518: 7429 je 0x3fd1543
03FD151A: f6401004 test byte ptr [rax + 0x10], 4
03FD151E: 7523 jne 0x3fd1543
03FD1520: 488b4030 mov rax, qword ptr [rax + 0x30]
03FD1524: 4885c0 test rax, rax
03FD1527: 741a je 0x3fd1543
03FD1529: 488b08 mov rcx, qword ptr [rax]
03FD152C: 89ca mov edx, ecx
03FD152E: 83e207 and edx, 7
03FD1531: 83fa02 cmp edx, 2
03FD1534: 0f8431030000 je 0x3fd186b
03FD153A: 4883e1f8 and rcx, 0xfffffffffffffff8
03FD153E: 4889c8 mov rax, rcx
03FD1541: 75e6 jne 0x3fd1529
03FD1543: 4889df mov rdi, rbx
03FD1546: e865a5bffd call 0x1bcbab0
03FD154B: be20000000 mov esi, 0x20
03FD1550: 4889df mov rdi, rbx
03FD1553: e848373dfc call 0x3a4ca0
03FD1558: 31c0 xor eax, eax
03FD155A: eb5e jmp 0x3fd15ba
03FD155C: c5f81005fcf6ad05 vmovups xmm0, xmmword ptr [rip + 0x5adf6fc]
03FD1564: 488b05c5dbf307 mov rax, qword ptr [rip + 0x7f3dbc5]
03FD156B: 488b15c6dbf307 mov rdx, qword ptr [rip + 0x7f3dbc6]
03FD1572: c5f81145b0 vmovups xmmword ptr [rbp - 0x50], xmm0
03FD1577: c745c0ff0f0000 mov dword ptr [rbp - 0x40], 0xfff
03FD157E: 48c745c400000000 mov qword ptr [rbp - 0x3c], 0
03FD1586: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD158A: 4883f937 cmp rcx, 0x37
03FD158E: 7714 ja 0x3fd15a4
03FD1590: 48be0000100000018000 movabs rsi, 0x80010000100000
03FD159A: 480fa3ce bt rsi, rcx
03FD159E: 0f82be020000 jb 0x3fd1862
03FD15A4: 83f976 cmp ecx, 0x76
03FD15A7: 0f84b5020000 je 0x3fd1862
03FD15AD: 488b7808 mov rdi, qword ptr [rax + 8]
03FD15B1: 488d75b0 lea rsi, [rbp - 0x50]
03FD15B5: e8c681bffd call 0x1bc9780
03FD15BA: 48890577dbf307 mov qword ptr [rip + 0x7f3db77], rax
03FD15C1: 8a05eda57e0a mov al, byte ptr [rip + 0xa7ea5ed]
03FD15C7: 448bad40ffffff mov r13d, dword ptr [rbp - 0xc0]
03FD15CE: 448ba544ffffff mov r12d, dword ptr [rbp - 0xbc]
03FD15D5: 488d5da0 lea rbx, [rbp - 0x60]
03FD15D9: 66b9ff00 mov cx, 0xff
03FD15DD: 488b355cccd708 mov rsi, qword ptr [rip + 0x8d7cc5c]
03FD15E4: 4c8d7db0 lea r15, [rbp - 0x50]
03FD15E8: c5f857c0 vxorps xmm0, xmm0, xmm0
03FD15EC: 4531f6 xor r14d, r14d
03FD15EF: c4c1781107 vmovups xmmword ptr [r15], xmm0
03FD15F4: 00c0 add al, al
03FD15F6: 6644892b mov word ptr [rbx], r13w
03FD15FA: 6644896302 mov word ptr [rbx + 2], r12w
03FD15FF: 66894b08 mov word ptr [rbx + 8], cx
03FD1603: 66b90100 mov cx, 1
03FD1607: 0c18 or al, 0x18
03FD1609: 66894b04 mov word ptr [rbx + 4], cx
03FD160D: 884307 mov byte ptr [rbx + 7], al
03FD1610: b001 mov al, 1
03FD1612: 88430a mov byte ptr [rbx + 0xa], al
03FD1615: 884306 mov byte ptr [rbx + 6], al
03FD1618: 664489730b mov word ptr [rbx + 0xb], r14w
03FD161D: 4488730d mov byte ptr [rbx + 0xd], r14b
03FD1621: 4883ec08 sub rsp, 8
03FD1625: b828000000 mov eax, 0x28
03FD162A: 4889da mov rdx, rbx
03FD162D: 4c89f9 mov rcx, r15
03FD1630: bfa500a600 mov edi, 0xa600a5
03FD1635: 41b801000000 mov r8d, 1
03FD163B: 4531c9 xor r9d, r9d
03FD163E: 4156 push r14
03FD1640: 4156 push r14
03FD1642: 50 push rax
03FD1643: e8489089ff call 0x386a690
03FD1648: 4883c420 add rsp, 0x20
03FD164C: 488b35f5cbd708 mov rsi, qword ptr [rip + 0x8d7cbf5]
03FD1653: 488905e6cbd708 mov qword ptr [rip + 0x8d7cbe6], rax
03FD165A: 4883ec08 sub rsp, 8
03FD165E: 4889da mov rdx, rbx
03FD1661: 4c89f9 mov rcx, r15
03FD1664: bfa500a600 mov edi, 0xa600a5
03FD1669: 41b801000000 mov r8d, 1
03FD166F: 4531c9 xor r9d, r9d
03FD1672: 4156 push r14
03FD1674: 4156 push r14
03FD1676: b828000000 mov eax, 0x28
03FD167B: 50 push rax
03FD167C: e80f9089ff call 0x386a690
03FD1681: 4883c420 add rsp, 0x20
03FD1685: 488b35fc49d508 mov rsi, qword ptr [rip + 0x8d549fc]
03FD168C: 488905b5cbd708 mov qword ptr [rip + 0x8d7cbb5], rax
03FD1693: 66b80100 mov ax, 1
03FD1697: 6644892b mov word ptr [rbx], r13w
03FD169B: 6644896302 mov word ptr [rbx + 2], r12w
03FD16A0: c5f857c0 vxorps xmm0, xmm0, xmm0
03FD16A4: 6641bc0100 mov r12w, 1
03FD16A9: c4c1781107 vmovups xmmword ptr [r15], xmm0
03FD16AE: 66894304 mov word ptr [rbx + 4], ax
03FD16B2: b001 mov al, 1
03FD16B4: 88430a mov byte ptr [rbx + 0xa], al
03FD16B7: c74306013dff00 mov dword ptr [rbx + 6], 0xff3d01
03FD16BE: 664489730b mov word ptr [rbx + 0xb], r14w
03FD16C3: 4488730d mov byte ptr [rbx + 0xd], r14b
03FD16C7: 4883ec08 sub rsp, 8
03FD16CB: 4c8d7da0 lea r15, [rbp - 0x60]
03FD16CF: 488d5db0 lea rbx, [rbp - 0x50]
03FD16D3: bfa500a600 mov edi, 0xa600a5
03FD16D8: 41b801000000 mov r8d, 1
03FD16DE: 4531c9 xor r9d, r9d
03FD16E1: 4c89fa mov rdx, r15
03FD16E4: 4889d9 mov rcx, rbx
03FD16E7: 4156 push r14
03FD16E9: 4156 push r14
03FD16EB: b828000000 mov eax, 0x28
03FD16F0: 50 push rax
03FD16F1: e89a8f89ff call 0x386a690
03FD16F6: 4883c420 add rsp, 0x20
03FD16FA: 8b8d58ffffff mov ecx, dword ptr [rbp - 0xa8]
03FD1700: 4889058149d508 mov qword ptr [rip + 0x8d54981], rax
03FD1707: 8a05a7a47e0a mov al, byte ptr [rip + 0xa7ea4a7]
03FD170D: 40b601 mov sil, 1
03FD1710: c5f857c0 vxorps xmm0, xmm0, xmm0
03FD1714: c5f81103 vmovups xmmword ptr [rbx], xmm0
03FD1718: 6641890f mov word ptr [r15], cx
03FD171C: 8b8d5cffffff mov ecx, dword ptr [rbp - 0xa4]
03FD1722: 00c0 add al, al
03FD1724: 0c18 or al, 0x18
03FD1726: 6641894f02 mov word ptr [r15 + 2], cx
03FD172B: 66b9ff00 mov cx, 0xff
03FD172F: 6641894f08 mov word ptr [r15 + 8], cx
03FD1734: 6645896704 mov word ptr [r15 + 4], r12w
03FD1739: 41884707 mov byte ptr [r15 + 7], al
03FD173D: 4188770a mov byte ptr [r15 + 0xa], sil
03FD1741: 41887706 mov byte ptr [r15 + 6], sil
03FD1745: 488b35a4d9f307 mov rsi, qword ptr [rip + 0x7f3d9a4]
03FD174C: 664589770b mov word ptr [r15 + 0xb], r14w
03FD1751: 41c6470d10 mov byte ptr [r15 + 0xd], 0x10
03FD1756: 4883ec08 sub rsp, 8
03FD175A: 488d55a0 lea rdx, [rbp - 0x60]
03FD175E: 4889d9 mov rcx, rbx
03FD1761: bfad00b900 mov edi, 0xb900ad
03FD1766: 41b801000000 mov r8d, 1
03FD176C: 4531c9 xor r9d, r9d
03FD176F: 4156 push r14
03FD1771: 4156 push r14
03FD1773: 68a8000000 push 0xa8
03FD1778: e8138f89ff call 0x386a690
03FD177D: 4883c420 add rsp, 0x20
03FD1781: c5f81005d7f4ad05 vmovups xmm0, xmmword ptr [rip + 0x5adf4d7]
03FD1789: 48890560d9f307 mov qword ptr [rip + 0x7f3d960], rax
03FD1790: 488b15a1dbf307 mov rdx, qword ptr [rip + 0x7f3dba1]
03FD1797: c5f81103 vmovups xmmword ptr [rbx], xmm0
03FD179B: c74310ff0f0000 mov dword ptr [rbx + 0x10], 0xfff
03FD17A2: 4c897314 mov qword ptr [rbx + 0x14], r14
03FD17A6: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD17AA: 4883f937 cmp rcx, 0x37
03FD17AE: 7710 ja 0x3fd17c0
03FD17B0: 48be0000100000018000 movabs rsi, 0x80010000100000
03FD17BA: 480fa3ce bt rsi, rcx
03FD17BE: 7254 jb 0x3fd1814
03FD17C0: 83f976 cmp ecx, 0x76
03FD17C3: 744f je 0x3fd1814
03FD17C5: 488b7808 mov rdi, qword ptr [rax + 8]
03FD17C9: 488d75b0 lea rsi, [rbp - 0x50]
03FD17CD: e8ae7fbffd call 0x1bc9780
03FD17D2: 488b0dcf874106 mov rcx, qword ptr [rip + 0x64187cf]
03FD17D9: 48890558dbf307 mov qword ptr [rip + 0x7f3db58], rax
03FD17E0: 488b01 mov rax, qword ptr [rcx]
03FD17E3: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
03FD17E7: 7512 jne 0x3fd17fb
03FD17E9: 4881c4c8000000 add rsp, 0xc8
03FD17F0: 5b pop rbx
03FD17F1: 415c pop r12
03FD17F3: 415d pop r13
03FD17F5: 415e pop r14
03FD17F7: 415f pop r15
03FD17F9: 5d pop rbp
03FD17FA: c3 ret
03FD17FB: e80072f904 call 0x8f68a00
03FD1800: 0f0b ud2
03FD1802: c645c801 mov byte ptr [rbp - 0x38], 1
03FD1806: e90dfbffff jmp 0x3fd1318
03FD180B: c645c801 mov byte ptr [rbp - 0x38], 1
03FD180F: e9e4fbffff jmp 0x3fd13f8
03FD1814: c645c801 mov byte ptr [rbp - 0x38], 1
03FD1818: ebab jmp 0x3fd17c5
03FD181A: c645c801 mov byte ptr [rbp - 0x38], 1
03FD181E: e9ece9ffff jmp 0x3fd020f
03FD1823: c645c801 mov byte ptr [rbp - 0x38], 1
03FD1827: e927ebffff jmp 0x3fd0353
03FD182C: c645c801 mov byte ptr [rbp - 0x38], 1
03FD1830: e963ecffff jmp 0x3fd0498
03FD1835: c645c801 mov byte ptr [rbp - 0x38], 1
03FD1839: e9cbedffff jmp 0x3fd0609
03FD183E: c645c801 mov byte ptr [rbp - 0x38], 1
03FD1842: e918efffff jmp 0x3fd075f
03FD1847: c645c801 mov byte ptr [rbp - 0x38], 1
03FD184B: e965f0ffff jmp 0x3fd08b5
03FD1850: c645c801 mov byte ptr [rbp - 0x38], 1
03FD1854: e9b2f1ffff jmp 0x3fd0a0b
03FD1859: c645c801 mov byte ptr [rbp - 0x38], 1
03FD185D: e9fef2ffff jmp 0x3fd0b60
03FD1862: c645c801 mov byte ptr [rbp - 0x38], 1
03FD1866: e942fdffff jmp 0x3fd15ad
03FD186B: 807811ff cmp byte ptr [rax + 0x11], 0xff
03FD186F: 0f84cefcffff je 0x3fd1543
03FD1875: 4889df mov rdi, rbx
03FD1878: e823025504 call 0x8521aa0
03FD187D: e9d6fcffff jmp 0x3fd1558
03FD1882: 807811ff cmp byte ptr [rax + 0x11], 0xff
03FD1886: 0f84cce9ffff je 0x3fd0258
03FD188C: 4889df mov rdi, rbx
03FD188F: e80c025504 call 0x8521aa0
03FD1894: e9d4e9ffff jmp 0x3fd026d
03FD1899: 807811ff cmp byte ptr [rax + 0x11], 0xff
03FD189D: 0f841debffff je 0x3fd03c0
03FD18A3: 4889df mov rdi, rbx
03FD18A6: e8f5015504 call 0x8521aa0
03FD18AB: e925ebffff jmp 0x3fd03d5
03FD18B0: 807811ff cmp byte ptr [rax + 0x11], 0xff
03FD18B4: 0f844becffff je 0x3fd0505
03FD18BA: 4889df mov rdi, rbx
03FD18BD: e8de015504 call 0x8521aa0
03FD18C2: e953ecffff jmp 0x3fd051a
03FD18C7: 807811ff cmp byte ptr [rax + 0x11], 0xff
03FD18CB: 0f84a5edffff je 0x3fd0676
03FD18D1: 4889df mov rdi, rbx
03FD18D4: e8c7015504 call 0x8521aa0
03FD18D9: e9adedffff jmp 0x3fd068b
03FD18DE: 807811ff cmp byte ptr [rax + 0x11], 0xff
03FD18E2: 0f84e4eeffff je 0x3fd07cc
03FD18E8: 4889df mov rdi, rbx
03FD18EB: e8b0015504 call 0x8521aa0
03FD18F0: e9eceeffff jmp 0x3fd07e1
03FD18F5: 807811ff cmp byte ptr [rax + 0x11], 0xff
03FD18F9: 0f8423f0ffff je 0x3fd0922
03FD18FF: 4889df mov rdi, rbx
03FD1902: e899015504 call 0x8521aa0
03FD1907: e92bf0ffff jmp 0x3fd0937
03FD190C: 807811ff cmp byte ptr [rax + 0x11], 0xff
03FD1910: 0f8462f1ffff je 0x3fd0a78
03FD1916: 4889df mov rdi, rbx
03FD1919: e882015504 call 0x8521aa0
03FD191E: e96af1ffff jmp 0x3fd0a8d
03FD1923: 807811ff cmp byte ptr [rax + 0x11], 0xff
03FD1927: 0f847cf2ffff je 0x3fd0ba9
03FD192D: 4889df mov rdi, rbx
03FD1930: e86b015504 call 0x8521aa0
03FD1935: e984f2ffff jmp 0x3fd0bbe
