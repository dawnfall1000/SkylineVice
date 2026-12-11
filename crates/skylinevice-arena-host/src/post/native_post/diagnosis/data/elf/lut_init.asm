029A0700: 55 push rbp
029A0701: 4889e5 mov rbp, rsp
029A0704: 4156 push r14
029A0706: 53 push rbx
029A0707: 4883ec40 sub rsp, 0x40
029A070B: 4c8b359698a407 mov r14, qword ptr [rip + 0x7a49896]
029A0712: 4889fb mov rbx, rdi
029A0715: 498b06 mov rax, qword ptr [r14]
029A0718: 488945e8 mov qword ptr [rbp - 0x18], rax
029A071C: e83fc52fff call 0x1c9cc60
029A0721: c5f81005d4cc4b07 vmovups xmm0, xmmword ptr [rip + 0x74bccd4]
029A0729: 488d75c6 lea rsi, [rbp - 0x3a]
029A072D: 48b9d9dbe9eba8f0ad7c movabs rcx, 0x7cadf0a8ebe9dbd9
029A0737: 31d2 xor edx, edx
029A0739: c5f81146ea vmovups xmmword ptr [rsi - 0x16], xmm0
029A073E: 48894ef7 mov qword ptr [rsi - 9], rcx
029A0742: b198 mov cl, 0x98
029A0744: c646ff01 mov byte ptr [rsi - 1], 1
029A0748: 408a7c15b0 mov dil, byte ptr [rbp + rdx - 0x50]
029A074D: 4000cf add dil, cl
029A0750: fec9 dec cl
029A0752: 40887c15c6 mov byte ptr [rbp + rdx - 0x3a], dil
029A0757: 48ffc2 inc rdx
029A075A: 4883fa15 cmp rdx, 0x15
029A075E: 75e8 jne 0x29a0748
029A0760: 4889c7 mov rdi, rax
029A0763: e8489007ff call 0x1a197b0
029A0768: b816000000 mov eax, 0x16
029A076D: c64405b000 mov byte ptr [rbp + rax - 0x50], 0
029A0772: 48ffc0 inc rax
029A0775: 4883f82b cmp rax, 0x2b
029A0779: 75f2 jne 0x29a076d
029A077B: 488d3d228f2b07 lea rdi, [rip + 0x72b8f22]
029A0782: 31f6 xor esi, esi
029A0784: e83788fa00 call 0x3948fc0
029A0789: 488983b0980000 mov qword ptr [rbx + 0x98b0], rax
029A0790: e8cbc42fff call 0x1c9cc60
029A0795: ff88000c0000 dec dword ptr [rax + 0xc00]
029A079B: 488b8bb0980000 mov rcx, qword ptr [rbx + 0x98b0]
029A07A2: 0fb781f80c0000 movzx eax, word ptr [rcx + 0xcf8]
029A07A9: 4885c0 test rax, rax
029A07AC: 0f8496050000 je 0x29a0d48
029A07B2: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A07B9: 31d2 xor edx, edx
029A07BB: 813c961d6811e3 cmp dword ptr [rsi + rdx*4], 0xe311681d
029A07C2: 740a je 0x29a07ce
029A07C4: 48ffc2 inc rdx
029A07C7: 4839d0 cmp rax, rdx
029A07CA: 75ef jne 0x29a07bb
029A07CC: b2ff mov dl, 0xff
029A07CE: 8893b8980000 mov byte ptr [rbx + 0x98b8], dl
029A07D4: 4885c0 test rax, rax
029A07D7: 0f8472050000 je 0x29a0d4f
029A07DD: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A07E4: 31d2 xor edx, edx
029A07E6: 813c96accd0bb5 cmp dword ptr [rsi + rdx*4], 0xb50bcdac
029A07ED: 740a je 0x29a07f9
029A07EF: 48ffc2 inc rdx
029A07F2: 4839d0 cmp rax, rdx
029A07F5: 75ef jne 0x29a07e6
029A07F7: b2ff mov dl, 0xff
029A07F9: 8893b9980000 mov byte ptr [rbx + 0x98b9], dl
029A07FF: 4885c0 test rax, rax
029A0802: 0f844e050000 je 0x29a0d56
029A0808: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A080F: 31d2 xor edx, edx
029A0811: 813c96d768adcc cmp dword ptr [rsi + rdx*4], 0xccad68d7
029A0818: 740a je 0x29a0824
029A081A: 48ffc2 inc rdx
029A081D: 4839d0 cmp rax, rdx
029A0820: 75ef jne 0x29a0811
029A0822: b2ff mov dl, 0xff
029A0824: 8893ba980000 mov byte ptr [rbx + 0x98ba], dl
029A082A: 4885c0 test rax, rax
029A082D: 0f842a050000 je 0x29a0d5d
029A0833: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A083A: 31d2 xor edx, edx
029A083C: 813c9632fa9826 cmp dword ptr [rsi + rdx*4], 0x2698fa32
029A0843: 740a je 0x29a084f
029A0845: 48ffc2 inc rdx
029A0848: 4839d0 cmp rax, rdx
029A084B: 75ef jne 0x29a083c
029A084D: b2ff mov dl, 0xff
029A084F: 8893bb980000 mov byte ptr [rbx + 0x98bb], dl
029A0855: 4885c0 test rax, rax
029A0858: 0f8406050000 je 0x29a0d64
029A085E: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A0865: 31d2 xor edx, edx
029A0867: 813c96defa35f5 cmp dword ptr [rsi + rdx*4], 0xf535fade
029A086E: 740a je 0x29a087a
029A0870: 48ffc2 inc rdx
029A0873: 4839d0 cmp rax, rdx
029A0876: 75ef jne 0x29a0867
029A0878: b2ff mov dl, 0xff
029A087A: 8893bc980000 mov byte ptr [rbx + 0x98bc], dl
029A0880: 4885c0 test rax, rax
029A0883: 0f84e2040000 je 0x29a0d6b
029A0889: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A0890: 31d2 xor edx, edx
029A0892: 813c9659d0bd86 cmp dword ptr [rsi + rdx*4], 0x86bdd059
029A0899: 740a je 0x29a08a5
029A089B: 48ffc2 inc rdx
029A089E: 4839d0 cmp rax, rdx
029A08A1: 75ef jne 0x29a0892
029A08A3: b2ff mov dl, 0xff
029A08A5: 8893bd980000 mov byte ptr [rbx + 0x98bd], dl
029A08AB: 4885c0 test rax, rax
029A08AE: 0f84be040000 je 0x29a0d72
029A08B4: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A08BB: 31d2 xor edx, edx
029A08BD: 813c96214b5fc9 cmp dword ptr [rsi + rdx*4], 0xc95f4b21
029A08C4: 740a je 0x29a08d0
029A08C6: 48ffc2 inc rdx
029A08C9: 4839d0 cmp rax, rdx
029A08CC: 75ef jne 0x29a08bd
029A08CE: b2ff mov dl, 0xff
029A08D0: 8893be980000 mov byte ptr [rbx + 0x98be], dl
029A08D6: 4885c0 test rax, rax
029A08D9: 0f849a040000 je 0x29a0d79
029A08DF: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A08E6: 31d2 xor edx, edx
029A08E8: 813c96477ca571 cmp dword ptr [rsi + rdx*4], 0x71a57c47
029A08EF: 740a je 0x29a08fb
029A08F1: 48ffc2 inc rdx
029A08F4: 4839d0 cmp rax, rdx
029A08F7: 75ef jne 0x29a08e8
029A08F9: b2ff mov dl, 0xff
029A08FB: 8893bf980000 mov byte ptr [rbx + 0x98bf], dl
029A0901: 4885c0 test rax, rax
029A0904: 0f8476040000 je 0x29a0d80
029A090A: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A0911: 31d2 xor edx, edx
029A0913: 813c967492abf7 cmp dword ptr [rsi + rdx*4], 0xf7ab9274
029A091A: 740a je 0x29a0926
029A091C: 48ffc2 inc rdx
029A091F: 4839d0 cmp rax, rdx
029A0922: 75ef jne 0x29a0913
029A0924: b2ff mov dl, 0xff
029A0926: 8893c0980000 mov byte ptr [rbx + 0x98c0], dl
029A092C: 4885c0 test rax, rax
029A092F: 0f8452040000 je 0x29a0d87
029A0935: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A093C: 31d2 xor edx, edx
029A093E: 813c965fcc66db cmp dword ptr [rsi + rdx*4], 0xdb66cc5f
029A0945: 740a je 0x29a0951
029A0947: 48ffc2 inc rdx
029A094A: 4839d0 cmp rax, rdx
029A094D: 75ef jne 0x29a093e
029A094F: b2ff mov dl, 0xff
029A0951: 8893c1980000 mov byte ptr [rbx + 0x98c1], dl
029A0957: 4885c0 test rax, rax
029A095A: 0f842e040000 je 0x29a0d8e
029A0960: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A0967: 31d2 xor edx, edx
029A0969: 813c964661b6d1 cmp dword ptr [rsi + rdx*4], 0xd1b66146
029A0970: 740a je 0x29a097c
029A0972: 48ffc2 inc rdx
029A0975: 4839d0 cmp rax, rdx
029A0978: 75ef jne 0x29a0969
029A097A: b2ff mov dl, 0xff
029A097C: 8893c2980000 mov byte ptr [rbx + 0x98c2], dl
029A0982: 4885c0 test rax, rax
029A0985: 0f840a040000 je 0x29a0d95
029A098B: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A0992: 31d2 xor edx, edx
029A0994: 813c960e335d88 cmp dword ptr [rsi + rdx*4], 0x885d330e
029A099B: 740a je 0x29a09a7
029A099D: 48ffc2 inc rdx
029A09A0: 4839d0 cmp rax, rdx
029A09A3: 75ef jne 0x29a0994
029A09A5: b2ff mov dl, 0xff
029A09A7: 8893c3980000 mov byte ptr [rbx + 0x98c3], dl
029A09AD: 4885c0 test rax, rax
029A09B0: 0f84e6030000 je 0x29a0d9c
029A09B6: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A09BD: 31d2 xor edx, edx
029A09BF: 813c96a86c1eb1 cmp dword ptr [rsi + rdx*4], 0xb11e6ca8
029A09C6: 740a je 0x29a09d2
029A09C8: 48ffc2 inc rdx
029A09CB: 4839d0 cmp rax, rdx
029A09CE: 75ef jne 0x29a09bf
029A09D0: b2ff mov dl, 0xff
029A09D2: 8893c4980000 mov byte ptr [rbx + 0x98c4], dl
029A09D8: 4885c0 test rax, rax
029A09DB: 0f84c2030000 je 0x29a0da3
029A09E1: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A09E8: 31d2 xor edx, edx
029A09EA: 813c9628cc48fa cmp dword ptr [rsi + rdx*4], 0xfa48cc28
029A09F1: 740a je 0x29a09fd
029A09F3: 48ffc2 inc rdx
029A09F6: 4839d0 cmp rax, rdx
029A09F9: 75ef jne 0x29a09ea
029A09FB: b2ff mov dl, 0xff
029A09FD: 8893cb980000 mov byte ptr [rbx + 0x98cb], dl
029A0A03: 4885c0 test rax, rax
029A0A06: 0f849e030000 je 0x29a0daa
029A0A0C: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A0A13: 31d2 xor edx, edx
029A0A15: 813c96319ae820 cmp dword ptr [rsi + rdx*4], 0x20e89a31
029A0A1C: 740a je 0x29a0a28
029A0A1E: 48ffc2 inc rdx
029A0A21: 4839d0 cmp rax, rdx
029A0A24: 75ef jne 0x29a0a15
029A0A26: b2ff mov dl, 0xff
029A0A28: 8893cc980000 mov byte ptr [rbx + 0x98cc], dl
029A0A2E: 4885c0 test rax, rax
029A0A31: 0f847a030000 je 0x29a0db1
029A0A37: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A0A3E: 31d2 xor edx, edx
029A0A40: 813c96f4e3a1b5 cmp dword ptr [rsi + rdx*4], 0xb5a1e3f4
029A0A47: 740a je 0x29a0a53
029A0A49: 48ffc2 inc rdx
029A0A4C: 4839d0 cmp rax, rdx
029A0A4F: 75ef jne 0x29a0a40
029A0A51: b2ff mov dl, 0xff
029A0A53: 8893cd980000 mov byte ptr [rbx + 0x98cd], dl
029A0A59: 4885c0 test rax, rax
029A0A5C: 0f8456030000 je 0x29a0db8
029A0A62: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A0A69: 31d2 xor edx, edx
029A0A6B: 813c9663f763fb cmp dword ptr [rsi + rdx*4], 0xfb63f763
029A0A72: 740a je 0x29a0a7e
029A0A74: 48ffc2 inc rdx
029A0A77: 4839d0 cmp rax, rdx
029A0A7A: 75ef jne 0x29a0a6b
029A0A7C: b2ff mov dl, 0xff
029A0A7E: 8893c5980000 mov byte ptr [rbx + 0x98c5], dl
029A0A84: 4885c0 test rax, rax
029A0A87: 0f8432030000 je 0x29a0dbf
029A0A8D: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A0A94: 31d2 xor edx, edx
029A0A96: 813c96af354ef4 cmp dword ptr [rsi + rdx*4], 0xf44e35af
029A0A9D: 740a je 0x29a0aa9
029A0A9F: 48ffc2 inc rdx
029A0AA2: 4839d0 cmp rax, rdx
029A0AA5: 75ef jne 0x29a0a96
029A0AA7: b2ff mov dl, 0xff
029A0AA9: 8893c6980000 mov byte ptr [rbx + 0x98c6], dl
029A0AAF: 4885c0 test rax, rax
029A0AB2: 0f840e030000 je 0x29a0dc6
029A0AB8: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A0ABF: 31d2 xor edx, edx
029A0AC1: 813c9693fd4da6 cmp dword ptr [rsi + rdx*4], 0xa64dfd93
029A0AC8: 740a je 0x29a0ad4
029A0ACA: 48ffc2 inc rdx
029A0ACD: 4839d0 cmp rax, rdx
029A0AD0: 75ef jne 0x29a0ac1
029A0AD2: b2ff mov dl, 0xff
029A0AD4: 8893c7980000 mov byte ptr [rbx + 0x98c7], dl
029A0ADA: 4885c0 test rax, rax
029A0ADD: 0f84ea020000 je 0x29a0dcd
029A0AE3: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A0AEA: 31d2 xor edx, edx
029A0AEC: 813c96323e53a1 cmp dword ptr [rsi + rdx*4], 0xa1533e32
029A0AF3: 740a je 0x29a0aff
029A0AF5: 48ffc2 inc rdx
029A0AF8: 4839d0 cmp rax, rdx
029A0AFB: 75ef jne 0x29a0aec
029A0AFD: b2ff mov dl, 0xff
029A0AFF: 8893c8980000 mov byte ptr [rbx + 0x98c8], dl
029A0B05: 4885c0 test rax, rax
029A0B08: 0f84c6020000 je 0x29a0dd4
029A0B0E: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A0B15: 31d2 xor edx, edx
029A0B17: 813c96f3a47be4 cmp dword ptr [rsi + rdx*4], 0xe47ba4f3
029A0B1E: 740a je 0x29a0b2a
029A0B20: 48ffc2 inc rdx
029A0B23: 4839d0 cmp rax, rdx
029A0B26: 75ef jne 0x29a0b17
029A0B28: b2ff mov dl, 0xff
029A0B2A: 8893c9980000 mov byte ptr [rbx + 0x98c9], dl
029A0B30: b2ff mov dl, 0xff
029A0B32: 4885c0 test rax, rax
029A0B35: 741e je 0x29a0b55
029A0B37: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A0B3E: 31c9 xor ecx, ecx
029A0B40: 813c8e3c7f65a6 cmp dword ptr [rsi + rcx*4], 0xa6657f3c
029A0B47: 740a je 0x29a0b53
029A0B49: 48ffc1 inc rcx
029A0B4C: 4839c8 cmp rax, rcx
029A0B4F: 75ef jne 0x29a0b40
029A0B51: eb02 jmp 0x29a0b55
029A0B53: 89ca mov edx, ecx
029A0B55: bf792b6811 mov edi, 0x11682b79
029A0B5A: 31f6 xor esi, esi
029A0B5C: 8893ca980000 mov byte ptr [rbx + 0x98ca], dl
029A0B62: e879a2ffff call 0x299ade0
029A0B67: bfcccf9123 mov edi, 0x2391cfcc
029A0B6C: 31f6 xor esi, esi
029A0B6E: 668983ce980000 mov word ptr [rbx + 0x98ce], ax
029A0B75: e866a2ffff call 0x299ade0
029A0B7A: bf091f320b mov edi, 0xb321f09
029A0B7F: 31f6 xor esi, esi
029A0B81: 668983d0980000 mov word ptr [rbx + 0x98d0], ax
029A0B88: e853a2ffff call 0x299ade0
029A0B8D: bf9530f813 mov edi, 0x13f83095
029A0B92: 31f6 xor esi, esi
029A0B94: 668983d2980000 mov word ptr [rbx + 0x98d2], ax
029A0B9B: e840a2ffff call 0x299ade0
029A0BA0: bf2044bc5d mov edi, 0x5dbc4420
029A0BA5: 31f6 xor esi, esi
029A0BA7: 668983d4980000 mov word ptr [rbx + 0x98d4], ax
029A0BAE: e82da2ffff call 0x299ade0
029A0BB3: bfde799b78 mov edi, 0x789b79de
029A0BB8: 31f6 xor esi, esi
029A0BBA: 668983d6980000 mov word ptr [rbx + 0x98d6], ax
029A0BC1: e81aa2ffff call 0x299ade0
029A0BC6: bfd7899740 mov edi, 0x409789d7
029A0BCB: 31f6 xor esi, esi
029A0BCD: 668983d8980000 mov word ptr [rbx + 0x98d8], ax
029A0BD4: e807a2ffff call 0x299ade0
029A0BD9: bf5a2d5952 mov edi, 0x52592d5a
029A0BDE: 31f6 xor esi, esi
029A0BE0: 668983da980000 mov word ptr [rbx + 0x98da], ax
029A0BE7: e8f4a1ffff call 0x299ade0
029A0BEC: bfd2b61597 mov edi, 0x9715b6d2
029A0BF1: 31f6 xor esi, esi
029A0BF3: 668983dc980000 mov word ptr [rbx + 0x98dc], ax
029A0BFA: e8e1a1ffff call 0x299ade0
029A0BFF: bf50ead4b0 mov edi, 0xb0d4ea50
029A0C04: 31f6 xor esi, esi
029A0C06: 668983de980000 mov word ptr [rbx + 0x98de], ax
029A0C0D: e8cea1ffff call 0x299ade0
029A0C12: bfb9aaf6f8 mov edi, 0xf8f6aab9
029A0C17: 31f6 xor esi, esi
029A0C19: 668983e0980000 mov word ptr [rbx + 0x98e0], ax
029A0C20: e8bba1ffff call 0x299ade0
029A0C25: bf409d39b2 mov edi, 0xb2399d40
029A0C2A: 31f6 xor esi, esi
029A0C2C: 668983e2980000 mov word ptr [rbx + 0x98e2], ax
029A0C33: e8a8a1ffff call 0x299ade0
029A0C38: bfa6616d14 mov edi, 0x146d61a6
029A0C3D: 31f6 xor esi, esi
029A0C3F: 668983e4980000 mov word ptr [rbx + 0x98e4], ax
029A0C46: e895a1ffff call 0x299ade0
029A0C4B: bf5b54c7cd mov edi, 0xcdc7545b
029A0C50: 31f6 xor esi, esi
029A0C52: 668983e6980000 mov word ptr [rbx + 0x98e6], ax
029A0C59: e882a1ffff call 0x299ade0
029A0C5E: bfef3811c0 mov edi, 0xc01138ef
029A0C63: 31f6 xor esi, esi
029A0C65: 668983e8980000 mov word ptr [rbx + 0x98e8], ax
029A0C6C: e86fa1ffff call 0x299ade0
029A0C71: bf4a2b3e79 mov edi, 0x793e2b4a
029A0C76: 31f6 xor esi, esi
029A0C78: 668983ea980000 mov word ptr [rbx + 0x98ea], ax
029A0C7F: e85ca1ffff call 0x299ade0
029A0C84: bfc55e58ed mov edi, 0xed585ec5
029A0C89: be01000000 mov esi, 1
029A0C8E: 668983ec980000 mov word ptr [rbx + 0x98ec], ax
029A0C95: e846a1ffff call 0x299ade0
029A0C9A: bfc3cab6f3 mov edi, 0xf3b6cac3
029A0C9F: 31f6 xor esi, esi
029A0CA1: 6689831e990000 mov word ptr [rbx + 0x991e], ax
029A0CA8: e833a1ffff call 0x299ade0
029A0CAD: bf85f49f5e mov edi, 0x5e9ff485
029A0CB2: 31f6 xor esi, esi
029A0CB4: 66898316990000 mov word ptr [rbx + 0x9916], ax
029A0CBB: e820a1ffff call 0x299ade0
029A0CC0: bf7ea977d9 mov edi, 0xd977a97e
029A0CC5: 31f6 xor esi, esi
029A0CC7: 66898318990000 mov word ptr [rbx + 0x9918], ax
029A0CCE: e80da1ffff call 0x299ade0
029A0CD3: bf052d830d mov edi, 0xd832d05
029A0CD8: be03000000 mov esi, 3
029A0CDD: 6689831a990000 mov word ptr [rbx + 0x991a], ax
029A0CE4: e8f7a0ffff call 0x299ade0
029A0CE9: bfb6f9e25b mov edi, 0x5be2f9b6
029A0CEE: be03000000 mov esi, 3
029A0CF3: 66898320990000 mov word ptr [rbx + 0x9920], ax
029A0CFA: e8e1a0ffff call 0x299ade0
029A0CFF: bfd2069a3f mov edi, 0x3f9a06d2
029A0D04: be03000000 mov esi, 3
029A0D09: 66898322990000 mov word ptr [rbx + 0x9922], ax
029A0D10: e8cba0ffff call 0x299ade0
029A0D15: bfcb4af4e5 mov edi, 0xe5f44acb
029A0D1A: be03000000 mov esi, 3
029A0D1F: 66898324990000 mov word ptr [rbx + 0x9924], ax
029A0D26: e8b5a0ffff call 0x299ade0
029A0D2B: 66898326990000 mov word ptr [rbx + 0x9926], ax
029A0D32: 498b06 mov rax, qword ptr [r14]
029A0D35: 483b45e8 cmp rax, qword ptr [rbp - 0x18]
029A0D39: 0f85a3000000 jne 0x29a0de2
029A0D3F: 4883c440 add rsp, 0x40
029A0D43: 5b pop rbx
029A0D44: 415e pop r14
029A0D46: 5d pop rbp
029A0D47: c3 ret
029A0D48: c683b8980000ff mov byte ptr [rbx + 0x98b8], 0xff
029A0D4F: c683b9980000ff mov byte ptr [rbx + 0x98b9], 0xff
029A0D56: c683ba980000ff mov byte ptr [rbx + 0x98ba], 0xff
029A0D5D: c683bb980000ff mov byte ptr [rbx + 0x98bb], 0xff
029A0D64: c683bc980000ff mov byte ptr [rbx + 0x98bc], 0xff
029A0D6B: c683bd980000ff mov byte ptr [rbx + 0x98bd], 0xff
029A0D72: c683be980000ff mov byte ptr [rbx + 0x98be], 0xff
029A0D79: c683bf980000ff mov byte ptr [rbx + 0x98bf], 0xff
029A0D80: c683c0980000ff mov byte ptr [rbx + 0x98c0], 0xff
029A0D87: c683c1980000ff mov byte ptr [rbx + 0x98c1], 0xff
029A0D8E: c683c2980000ff mov byte ptr [rbx + 0x98c2], 0xff
029A0D95: c683c3980000ff mov byte ptr [rbx + 0x98c3], 0xff
029A0D9C: c683c4980000ff mov byte ptr [rbx + 0x98c4], 0xff
029A0DA3: c683cb980000ff mov byte ptr [rbx + 0x98cb], 0xff
029A0DAA: c683cc980000ff mov byte ptr [rbx + 0x98cc], 0xff
029A0DB1: c683cd980000ff mov byte ptr [rbx + 0x98cd], 0xff
029A0DB8: c683c5980000ff mov byte ptr [rbx + 0x98c5], 0xff
029A0DBF: c683c6980000ff mov byte ptr [rbx + 0x98c6], 0xff
029A0DC6: c683c7980000ff mov byte ptr [rbx + 0x98c7], 0xff
029A0DCD: c683c8980000ff mov byte ptr [rbx + 0x98c8], 0xff
029A0DD4: c683c9980000ff mov byte ptr [rbx + 0x98c9], 0xff
029A0DDB: b2ff mov dl, 0xff
029A0DDD: e973fdffff jmp 0x29a0b55
029A0DE2: e8197c5c06 call 0x8f68a00
029A0DE7: 0f0b ud2
