029A0330: 55 push rbp
029A0331: 4889e5 mov rbp, rsp
029A0334: 4157 push r15
029A0336: 4156 push r14
029A0338: 4155 push r13
029A033A: 4154 push r12
029A033C: 53 push rbx
029A033D: 4883ec28 sub rsp, 0x28
029A0341: 4c8b3d609ca407 mov r15, qword ptr [rip + 0x7a49c60]
029A0348: 498b07 mov rax, qword ptr [r15]
029A034B: 488945d0 mov qword ptr [rbp - 0x30], rax
029A034F: 893dd32da308 mov dword ptr [rip + 0x8a32dd3], edi
029A0355: 488d3db0402c07 lea rdi, [rip + 0x72c40b0]
029A035C: 8935ca2da308 mov dword ptr [rip + 0x8a32dca], esi
029A0362: 31f6 xor esi, esi
029A0364: 8915c62da308 mov dword ptr [rip + 0x8a32dc6], edx
029A036A: 890dc42da308 mov dword ptr [rip + 0x8a32dc4], ecx
029A0370: e84b8cfa00 call 0x3948fc0
029A0375: 488905bc2da308 mov qword ptr [rip + 0x8a32dbc], rax
029A037C: b1ff mov cl, 0xff
029A037E: 0fb790f80c0000 movzx edx, word ptr [rax + 0xcf8]
029A0385: 4885d2 test rdx, rdx
029A0388: 741e je 0x29a03a8
029A038A: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
029A0391: 31c0 xor eax, eax
029A0393: 813c86f6118168 cmp dword ptr [rsi + rax*4], 0x688111f6
029A039A: 740a je 0x29a03a6
029A039C: 48ffc0 inc rax
029A039F: 4839c2 cmp rdx, rax
029A03A2: 75ef jne 0x29a0393
029A03A4: eb02 jmp 0x29a03a8
029A03A6: 89c1 mov ecx, eax
029A03A8: bf23220364 mov edi, 0x64032223
029A03AD: 31f6 xor esi, esi
029A03AF: 880d8b2da308 mov byte ptr [rip + 0x8a32d8b], cl
029A03B5: e826aaffff call 0x299ade0
029A03BA: bf0504ca1f mov edi, 0x1fca0405
029A03BF: 31f6 xor esi, esi
029A03C1: 6689057a2da308 mov word ptr [rip + 0x8a32d7a], ax
029A03C8: e813aaffff call 0x299ade0
029A03CD: bf86d1d626 mov edi, 0x26d6d186
029A03D2: be01000000 mov esi, 1
029A03D7: 668905662da308 mov word ptr [rip + 0x8a32d66], ax
029A03DE: e8fda9ffff call 0x299ade0
029A03E3: bfcda4ba10 mov edi, 0x10baa4cd
029A03E8: 31f6 xor esi, esi
029A03EA: 668905552da308 mov word ptr [rip + 0x8a32d55], ax
029A03F1: e8eaa9ffff call 0x299ade0
029A03F6: bf7ad04960 mov edi, 0x6049d07a
029A03FB: be01000000 mov esi, 1
029A0400: 668905412da308 mov word ptr [rip + 0x8a32d41], ax
029A0407: e8d4a9ffff call 0x299ade0
029A040C: bf9f0cc21f mov edi, 0x1fc20c9f
029A0411: 31f6 xor esi, esi
029A0413: 668905302da308 mov word ptr [rip + 0x8a32d30], ax
029A041A: e8c1a9ffff call 0x299ade0
029A041F: bf74eb3ae0 mov edi, 0xe03aeb74
029A0424: 31f6 xor esi, esi
029A0426: 6689051f2da308 mov word ptr [rip + 0x8a32d1f], ax
029A042D: e8aea9ffff call 0x299ade0
029A0432: bf986ef829 mov edi, 0x29f86e98
029A0437: be01000000 mov esi, 1
029A043C: 6689050b2da308 mov word ptr [rip + 0x8a32d0b], ax
029A0443: e898a9ffff call 0x299ade0
029A0448: bf7da24e5c mov edi, 0x5c4ea27d
029A044D: 31f6 xor esi, esi
029A044F: 668905fa2ca308 mov word ptr [rip + 0x8a32cfa], ax
029A0456: e885a9ffff call 0x299ade0
029A045B: bfd9cfe753 mov edi, 0x53e7cfd9
029A0460: be01000000 mov esi, 1
029A0465: 668905e62ca308 mov word ptr [rip + 0x8a32ce6], ax
029A046C: e86fa9ffff call 0x299ade0
029A0471: bf92dcebe4 mov edi, 0xe4ebdc92
029A0476: be03000000 mov esi, 3
029A047B: 668905d22ca308 mov word ptr [rip + 0x8a32cd2], ax
029A0482: e859a9ffff call 0x299ade0
029A0487: bff4b37155 mov edi, 0x5571b3f4
029A048C: 31f6 xor esi, esi
029A048E: 668905c12ca308 mov word ptr [rip + 0x8a32cc1], ax
029A0495: e846a9ffff call 0x299ade0
029A049A: bf8551d25d mov edi, 0x5dd25185
029A049F: 31f6 xor esi, esi
029A04A1: 668905b02ca308 mov word ptr [rip + 0x8a32cb0], ax
029A04A8: e833a9ffff call 0x299ade0
029A04AD: bf2322e53a mov edi, 0x3ae52223
029A04B2: 31f6 xor esi, esi
029A04B4: 6689059f2ca308 mov word ptr [rip + 0x8a32c9f], ax
029A04BB: e820a9ffff call 0x299ade0
029A04C0: 0fb735612ca308 movzx esi, word ptr [rip + 0x8a32c61]
029A04C7: 0fb70d5e2ca308 movzx ecx, word ptr [rip + 0x8a32c5e]
029A04CE: 488d55b2 lea rdx, [rbp - 0x4e]
029A04D2: 668905832ca308 mov word ptr [rip + 0x8a32c83], ax
029A04D9: c5f857c0 vxorps xmm0, xmm0, xmm0
029A04DD: 668932 mov word ptr [rdx], si
029A04E0: 488b35792ca308 mov rsi, qword ptr [rip + 0x8a32c79]
029A04E7: 66894a02 mov word ptr [rdx + 2], cx
029A04EB: 488d4dc0 lea rcx, [rbp - 0x40]
029A04EF: 66c742040100 mov word ptr [rdx + 4], 1
029A04F5: c6420a01 mov byte ptr [rdx + 0xa], 1
029A04F9: c742060139ff00 mov dword ptr [rdx + 6], 0xff3901
029A0500: 66c7420b0000 mov word ptr [rdx + 0xb], 0
029A0506: c6420d00 mov byte ptr [rdx + 0xd], 0
029A050A: c5f81101 vmovups xmmword ptr [rcx], xmm0
029A050E: 4883ec08 sub rsp, 8
029A0512: 31ff xor edi, edi
029A0514: 41b801000000 mov r8d, 1
029A051A: 4531c9 xor r9d, r9d
029A051D: 6a00 push 0
029A051F: 6a00 push 0
029A0521: 68a8000000 push 0xa8
029A0526: e865a1ec00 call 0x386a690
029A052B: 4883c420 add rsp, 0x20
029A052F: 4889c3 mov rbx, rax
029A0532: 4885c0 test rax, rax
029A0535: 7416 je 0x29a054d
029A0537: 488b352a2ca308 mov rsi, qword ptr [rip + 0x8a32c2a]
029A053E: 4889df mov rdi, rbx
029A0541: e8ba9122ff call 0x1bc9700
029A0546: 4889051b2ca308 mov qword ptr [rip + 0x8a32c1b], rax
029A054D: 488b351c2ca308 mov rsi, qword ptr [rip + 0x8a32c1c]
029A0554: 488d55b2 lea rdx, [rbp - 0x4e]
029A0558: 488d4dc0 lea rcx, [rbp - 0x40]
029A055C: c5f857c0 vxorps xmm0, xmm0, xmm0
029A0560: 48891df92ba308 mov qword ptr [rip + 0x8a32bf9], rbx
029A0567: c642073e mov byte ptr [rdx + 7], 0x3e
029A056B: c5f81101 vmovups xmmword ptr [rcx], xmm0
029A056F: 4883ec08 sub rsp, 8
029A0573: 31ff xor edi, edi
029A0575: 41b801000000 mov r8d, 1
029A057B: 4531c9 xor r9d, r9d
029A057E: 6a00 push 0
029A0580: 6a00 push 0
029A0582: 68a8000000 push 0xa8
029A0587: e804a1ec00 call 0x386a690
029A058C: 4883c420 add rsp, 0x20
029A0590: 4889c3 mov rbx, rax
029A0593: 4885c0 test rax, rax
029A0596: 7416 je 0x29a05ae
029A0598: 488b35d92ba308 mov rsi, qword ptr [rip + 0x8a32bd9]
029A059F: 4889df mov rdi, rbx
029A05A2: e8599122ff call 0x1bc9700
029A05A7: 488905ca2ba308 mov qword ptr [rip + 0x8a32bca], rax
029A05AE: 48891dbb2ba308 mov qword ptr [rip + 0x8a32bbb], rbx
029A05B5: 8b05f5a5d50a mov eax, dword ptr [rip + 0xad5a5f5]
029A05BB: 3b059fedd50a cmp eax, dword ptr [rip + 0xad5ed9f]
029A05C1: 7542 jne 0x29a0605
029A05C3: 8b059bedd50a mov eax, dword ptr [rip + 0xad5ed9b]
029A05C9: 3905e5a5d50a cmp dword ptr [rip + 0xad5a5e5], eax
029A05CF: 7534 jne 0x29a0605
029A05D1: bf6e636a7c mov edi, 0x7c6a636e
029A05D6: be01000000 mov esi, 1
029A05DB: e870cecffd call 0x69d450
029A05E0: 880554c6f607 mov byte ptr [rip + 0x7f6c654], al
029A05E6: 498b07 mov rax, qword ptr [r15]
029A05E9: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
029A05ED: 750f jne 0x29a05fe
029A05EF: 4883c428 add rsp, 0x28
029A05F3: 5b pop rbx
029A05F4: 415c pop r12
029A05F6: 415d pop r13
029A05F8: 415e pop r14
029A05FA: 415f pop r15
029A05FC: 5d pop rbp
029A05FD: c3 ret
029A05FE: e8fd835c06 call 0x8f68a00
029A0603: 0f0b ud2
029A0605: 0fb7051c2ba308 movzx eax, word ptr [rip + 0x8a32b1c]
029A060C: 0fb70d192ba308 movzx ecx, word ptr [rip + 0x8a32b19]
029A0613: 488b35662ba308 mov rsi, qword ptr [rip + 0x8a32b66]
029A061A: 488d5db2 lea rbx, [rbp - 0x4e]
029A061E: 4c8d75c0 lea r14, [rbp - 0x40]
029A0622: c5f857c0 vxorps xmm0, xmm0, xmm0
029A0626: c4c1781106 vmovups xmmword ptr [r14], xmm0
029A062B: 668903 mov word ptr [rbx], ax
029A062E: 66894b02 mov word ptr [rbx + 2], cx
029A0632: 66c743040100 mov word ptr [rbx + 4], 1
029A0638: c6430a01 mov byte ptr [rbx + 0xa], 1
029A063C: c74306011cff00 mov dword ptr [rbx + 6], 0xff1c01
029A0643: 66c7430b0000 mov word ptr [rbx + 0xb], 0
029A0649: c6430d13 mov byte ptr [rbx + 0xd], 0x13
029A064D: 4883ec08 sub rsp, 8
029A0651: 4531e4 xor r12d, r12d
029A0654: 41bda8000000 mov r13d, 0xa8
029A065A: bf91009200 mov edi, 0x920091
029A065F: 4889da mov rdx, rbx
029A0662: 4c89f1 mov rcx, r14
029A0665: 41b801000000 mov r8d, 1
029A066B: 4531c9 xor r9d, r9d
029A066E: 4154 push r12
029A0670: 4154 push r12
029A0672: 4155 push r13
029A0674: e817a0ec00 call 0x386a690
029A0679: 4883c420 add rsp, 0x20
029A067D: 488b35042ba308 mov rsi, qword ptr [rip + 0x8a32b04]
029A0684: 4889c7 mov rdi, rax
029A0687: 488905f22aa308 mov qword ptr [rip + 0x8a32af2], rax
029A068E: e86d9022ff call 0x1bc9700
029A0693: 488b35f62aa308 mov rsi, qword ptr [rip + 0x8a32af6]
029A069A: c5f857c0 vxorps xmm0, xmm0, xmm0
029A069E: 488905e32aa308 mov qword ptr [rip + 0x8a32ae3], rax
029A06A5: c6430731 mov byte ptr [rbx + 7], 0x31
029A06A9: c4c1781106 vmovups xmmword ptr [r14], xmm0
029A06AE: 4883ec08 sub rsp, 8
029A06B2: 488d4dc0 lea rcx, [rbp - 0x40]
029A06B6: bf91009200 mov edi, 0x920091
029A06BB: 4889da mov rdx, rbx
029A06BE: 41b801000000 mov r8d, 1
029A06C4: 4531c9 xor r9d, r9d
029A06C7: 4154 push r12
029A06C9: 4154 push r12
029A06CB: 4155 push r13
029A06CD: e8be9fec00 call 0x386a690
029A06D2: 4883c420 add rsp, 0x20
029A06D6: 488b35bb2aa308 mov rsi, qword ptr [rip + 0x8a32abb]
029A06DD: 4889c7 mov rdi, rax
029A06E0: 488905a92aa308 mov qword ptr [rip + 0x8a32aa9], rax
029A06E7: e8149022ff call 0x1bc9700
029A06EC: 488905a52aa308 mov qword ptr [rip + 0x8a32aa5], rax
029A06F3: e9d9feffff jmp 0x29a05d1
029A06F8: cc int3
029A06F9: cc int3
