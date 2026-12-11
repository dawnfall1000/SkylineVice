029A17C0: 55 push rbp
029A17C1: 4889e5 mov rbp, rsp
029A17C4: 4157 push r15
029A17C6: 4156 push r14
029A17C8: 4155 push r13
029A17CA: 4154 push r12
029A17CC: 53 push rbx
029A17CD: 4881ec98000000 sub rsp, 0x98
029A17D4: 4c8b3dcd87a407 mov r15, qword ptr [rip + 0x7a487cd]
029A17DB: 4889fb mov rbx, rdi
029A17DE: 498b07 mov rax, qword ptr [r15]
029A17E1: 488945d0 mov qword ptr [rbp - 0x30], rax
029A17E5: 488b0f mov rcx, qword ptr [rdi]
029A17E8: 4885c9 test rcx, rcx
029A17EB: 757e jne 0x29a186b
029A17ED: e86eb42fff call 0x1c9cc60
029A17F2: c5f81005a8bd4b07 vmovups xmm0, xmmword ptr [rip + 0x74bbda8]
029A17FA: 488d75b6 lea rsi, [rbp - 0x4a]
029A17FE: 48b9b7b9c7c986ce8b5a movabs rcx, 0x5a8bce86c9c7b9b7
029A1808: 31d2 xor edx, edx
029A180A: c5f81146ea vmovups xmmword ptr [rsi - 0x16], xmm0
029A180F: 48894ef7 mov qword ptr [rsi - 9], rcx
029A1813: b1ba mov cl, 0xba
029A1815: c646ff01 mov byte ptr [rsi - 1], 1
029A1819: 408a7c15a0 mov dil, byte ptr [rbp + rdx - 0x60]
029A181E: 4000cf add dil, cl
029A1821: fec9 dec cl
029A1823: 40887c15b6 mov byte ptr [rbp + rdx - 0x4a], dil
029A1828: 48ffc2 inc rdx
029A182B: 4883fa15 cmp rdx, 0x15
029A182F: 75e8 jne 0x29a1819
029A1831: 4889c7 mov rdi, rax
029A1834: e8777f07ff call 0x1a197b0
029A1839: b816000000 mov eax, 0x16
029A183E: c64405a000 mov byte ptr [rbp + rax - 0x60], 0
029A1843: 48ffc0 inc rax
029A1846: 4883f82b cmp rax, 0x2b
029A184A: 75f2 jne 0x29a183e
029A184C: 488d3d5c7e2b07 lea rdi, [rip + 0x72b7e5c]
029A1853: 31f6 xor esi, esi
029A1855: e86677fa00 call 0x3948fc0
029A185A: 488903 mov qword ptr [rbx], rax
029A185D: e8feb32fff call 0x1c9cc60
029A1862: ff88000c0000 dec dword ptr [rax + 0xc00]
029A1868: 488b0b mov rcx, qword ptr [rbx]
029A186B: 0fb781f80c0000 movzx eax, word ptr [rcx + 0xcf8]
029A1872: 488d3587b14707 lea rsi, [rip + 0x747b187]
029A1879: 31d2 xor edx, edx
029A187B: 40b7ff mov dil, 0xff
029A187E: 4885c0 test rax, rax
029A1881: 7421 je 0x29a18a4
029A1883: 448b0496 mov r8d, dword ptr [rsi + rdx*4]
029A1887: 4c8b91800c0000 mov r10, qword ptr [rcx + 0xc80]
029A188E: 4531c9 xor r9d, r9d
029A1891: 4739048a cmp dword ptr [r10 + r9*4], r8d
029A1895: 740a je 0x29a18a1
029A1897: 49ffc1 inc r9
029A189A: 4c39c8 cmp rax, r9
029A189D: 75f2 jne 0x29a1891
029A189F: eb03 jmp 0x29a18a4
029A18A1: 4489cf mov edi, r9d
029A18A4: 40887c1308 mov byte ptr [rbx + rdx + 8], dil
029A18A9: 83fa1c cmp edx, 0x1c
029A18AC: 7410 je 0x29a18be
029A18AE: 83fa1b cmp edx, 0x1b
029A18B1: 7411 je 0x29a18c4
029A18B3: 48ffc2 inc rdx
029A18B6: 4883fa1d cmp rdx, 0x1d
029A18BA: 740e je 0x29a18ca
029A18BC: ebbd jmp 0x29a187b
029A18BE: 40887b26 mov byte ptr [rbx + 0x26], dil
029A18C2: ebef jmp 0x29a18b3
029A18C4: 40887b25 mov byte ptr [rbx + 0x25], dil
029A18C8: ebe9 jmp 0x29a18b3
029A18CA: 4885c0 test rax, rax
029A18CD: 0f84ec060000 je 0x29a1fbf
029A18D3: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A18DA: 31d2 xor edx, edx
029A18DC: 813c960255484f cmp dword ptr [rsi + rdx*4], 0x4f485502
029A18E3: 740a je 0x29a18ef
029A18E5: 48ffc2 inc rdx
029A18E8: 4839d0 cmp rax, rdx
029A18EB: 75ef jne 0x29a18dc
029A18ED: b2ff mov dl, 0xff
029A18EF: 885308 mov byte ptr [rbx + 8], dl
029A18F2: 4885c0 test rax, rax
029A18F5: 0f84c8060000 je 0x29a1fc3
029A18FB: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1902: 31d2 xor edx, edx
029A1904: 813c9695aa17cf cmp dword ptr [rsi + rdx*4], 0xcf17aa95
029A190B: 740a je 0x29a1917
029A190D: 48ffc2 inc rdx
029A1910: 4839d0 cmp rax, rdx
029A1913: 75ef jne 0x29a1904
029A1915: b2ff mov dl, 0xff
029A1917: 885309 mov byte ptr [rbx + 9], dl
029A191A: 4885c0 test rax, rax
029A191D: 0f84a4060000 je 0x29a1fc7
029A1923: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A192A: 31d2 xor edx, edx
029A192C: 813c967fb1d23d cmp dword ptr [rsi + rdx*4], 0x3dd2b17f
029A1933: 740a je 0x29a193f
029A1935: 48ffc2 inc rdx
029A1938: 4839d0 cmp rax, rdx
029A193B: 75ef jne 0x29a192c
029A193D: b2ff mov dl, 0xff
029A193F: 88530a mov byte ptr [rbx + 0xa], dl
029A1942: 4885c0 test rax, rax
029A1945: 0f8480060000 je 0x29a1fcb
029A194B: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1952: 31d2 xor edx, edx
029A1954: 813c96c4ba1091 cmp dword ptr [rsi + rdx*4], 0x9110bac4
029A195B: 740a je 0x29a1967
029A195D: 48ffc2 inc rdx
029A1960: 4839d0 cmp rax, rdx
029A1963: 75ef jne 0x29a1954
029A1965: b2ff mov dl, 0xff
029A1967: 88530b mov byte ptr [rbx + 0xb], dl
029A196A: 4885c0 test rax, rax
029A196D: 0f845c060000 je 0x29a1fcf
029A1973: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A197A: 31d2 xor edx, edx
029A197C: 813c96e5002a82 cmp dword ptr [rsi + rdx*4], 0x822a00e5
029A1983: 740a je 0x29a198f
029A1985: 48ffc2 inc rdx
029A1988: 4839d0 cmp rax, rdx
029A198B: 75ef jne 0x29a197c
029A198D: b2ff mov dl, 0xff
029A198F: 88530c mov byte ptr [rbx + 0xc], dl
029A1992: 4885c0 test rax, rax
029A1995: 0f8438060000 je 0x29a1fd3
029A199B: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A19A2: 31d2 xor edx, edx
029A19A4: 813c960248fdf6 cmp dword ptr [rsi + rdx*4], 0xf6fd4802
029A19AB: 740a je 0x29a19b7
029A19AD: 48ffc2 inc rdx
029A19B0: 4839d0 cmp rax, rdx
029A19B3: 75ef jne 0x29a19a4
029A19B5: b2ff mov dl, 0xff
029A19B7: 88530d mov byte ptr [rbx + 0xd], dl
029A19BA: 4885c0 test rax, rax
029A19BD: 0f8414060000 je 0x29a1fd7
029A19C3: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A19CA: 31d2 xor edx, edx
029A19CC: 813c96335e0310 cmp dword ptr [rsi + rdx*4], 0x10035e33
029A19D3: 740a je 0x29a19df
029A19D5: 48ffc2 inc rdx
029A19D8: 4839d0 cmp rax, rdx
029A19DB: 75ef jne 0x29a19cc
029A19DD: b2ff mov dl, 0xff
029A19DF: 88530e mov byte ptr [rbx + 0xe], dl
029A19E2: 4885c0 test rax, rax
029A19E5: 0f84f0050000 je 0x29a1fdb
029A19EB: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A19F2: 31d2 xor edx, edx
029A19F4: 813c96de26e885 cmp dword ptr [rsi + rdx*4], 0x85e826de
029A19FB: 740a je 0x29a1a07
029A19FD: 48ffc2 inc rdx
029A1A00: 4839d0 cmp rax, rdx
029A1A03: 75ef jne 0x29a19f4
029A1A05: b2ff mov dl, 0xff
029A1A07: 88530f mov byte ptr [rbx + 0xf], dl
029A1A0A: 4885c0 test rax, rax
029A1A0D: 0f84cc050000 je 0x29a1fdf
029A1A13: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1A1A: 31d2 xor edx, edx
029A1A1C: 813c96bb087a20 cmp dword ptr [rsi + rdx*4], 0x207a08bb
029A1A23: 740a je 0x29a1a2f
029A1A25: 48ffc2 inc rdx
029A1A28: 4839d0 cmp rax, rdx
029A1A2B: 75ef jne 0x29a1a1c
029A1A2D: b2ff mov dl, 0xff
029A1A2F: 885310 mov byte ptr [rbx + 0x10], dl
029A1A32: 4885c0 test rax, rax
029A1A35: 0f84a8050000 je 0x29a1fe3
029A1A3B: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1A42: 31d2 xor edx, edx
029A1A44: 813c96aeedeb86 cmp dword ptr [rsi + rdx*4], 0x86ebedae
029A1A4B: 740a je 0x29a1a57
029A1A4D: 48ffc2 inc rdx
029A1A50: 4839d0 cmp rax, rdx
029A1A53: 75ef jne 0x29a1a44
029A1A55: b2ff mov dl, 0xff
029A1A57: 885311 mov byte ptr [rbx + 0x11], dl
029A1A5A: 4885c0 test rax, rax
029A1A5D: 0f8484050000 je 0x29a1fe7
029A1A63: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1A6A: 31d2 xor edx, edx
029A1A6C: 813c964f4de03c cmp dword ptr [rsi + rdx*4], 0x3ce04d4f
029A1A73: 740a je 0x29a1a7f
029A1A75: 48ffc2 inc rdx
029A1A78: 4839d0 cmp rax, rdx
029A1A7B: 75ef jne 0x29a1a6c
029A1A7D: b2ff mov dl, 0xff
029A1A7F: 885312 mov byte ptr [rbx + 0x12], dl
029A1A82: 4885c0 test rax, rax
029A1A85: 0f8460050000 je 0x29a1feb
029A1A8B: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1A92: 31d2 xor edx, edx
029A1A94: 813c961ed7e525 cmp dword ptr [rsi + rdx*4], 0x25e5d71e
029A1A9B: 740a je 0x29a1aa7
029A1A9D: 48ffc2 inc rdx
029A1AA0: 4839d0 cmp rax, rdx
029A1AA3: 75ef jne 0x29a1a94
029A1AA5: b2ff mov dl, 0xff
029A1AA7: 885313 mov byte ptr [rbx + 0x13], dl
029A1AAA: 4885c0 test rax, rax
029A1AAD: 0f843c050000 je 0x29a1fef
029A1AB3: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1ABA: 31d2 xor edx, edx
029A1ABC: 813c965eea3b38 cmp dword ptr [rsi + rdx*4], 0x383bea5e
029A1AC3: 740a je 0x29a1acf
029A1AC5: 48ffc2 inc rdx
029A1AC8: 4839d0 cmp rax, rdx
029A1ACB: 75ef jne 0x29a1abc
029A1ACD: b2ff mov dl, 0xff
029A1ACF: 885314 mov byte ptr [rbx + 0x14], dl
029A1AD2: 4885c0 test rax, rax
029A1AD5: 0f8418050000 je 0x29a1ff3
029A1ADB: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1AE2: 31d2 xor edx, edx
029A1AE4: 813c96fb6faccf cmp dword ptr [rsi + rdx*4], 0xcfac6ffb
029A1AEB: 740a je 0x29a1af7
029A1AED: 48ffc2 inc rdx
029A1AF0: 4839d0 cmp rax, rdx
029A1AF3: 75ef jne 0x29a1ae4
029A1AF5: b2ff mov dl, 0xff
029A1AF7: 885315 mov byte ptr [rbx + 0x15], dl
029A1AFA: 4885c0 test rax, rax
029A1AFD: 0f84f4040000 je 0x29a1ff7
029A1B03: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1B0A: 31d2 xor edx, edx
029A1B0C: 813c96488934f6 cmp dword ptr [rsi + rdx*4], 0xf6348948
029A1B13: 740a je 0x29a1b1f
029A1B15: 48ffc2 inc rdx
029A1B18: 4839d0 cmp rax, rdx
029A1B1B: 75ef jne 0x29a1b0c
029A1B1D: b2ff mov dl, 0xff
029A1B1F: 885316 mov byte ptr [rbx + 0x16], dl
029A1B22: 4885c0 test rax, rax
029A1B25: 0f84d0040000 je 0x29a1ffb
029A1B2B: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1B32: 31d2 xor edx, edx
029A1B34: 813c962c51b1ad cmp dword ptr [rsi + rdx*4], 0xadb1512c
029A1B3B: 740a je 0x29a1b47
029A1B3D: 48ffc2 inc rdx
029A1B40: 4839d0 cmp rax, rdx
029A1B43: 75ef jne 0x29a1b34
029A1B45: b2ff mov dl, 0xff
029A1B47: 885317 mov byte ptr [rbx + 0x17], dl
029A1B4A: 4885c0 test rax, rax
029A1B4D: 0f84ac040000 je 0x29a1fff
029A1B53: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1B5A: 31d2 xor edx, edx
029A1B5C: 813c9674c6c5a5 cmp dword ptr [rsi + rdx*4], 0xa5c5c674
029A1B63: 740a je 0x29a1b6f
029A1B65: 48ffc2 inc rdx
029A1B68: 4839d0 cmp rax, rdx
029A1B6B: 75ef jne 0x29a1b5c
029A1B6D: b2ff mov dl, 0xff
029A1B6F: 885318 mov byte ptr [rbx + 0x18], dl
029A1B72: 4885c0 test rax, rax
029A1B75: 0f8488040000 je 0x29a2003
029A1B7B: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1B82: 31d2 xor edx, edx
029A1B84: 813c9688e27baf cmp dword ptr [rsi + rdx*4], 0xaf7be288
029A1B8B: 740a je 0x29a1b97
029A1B8D: 48ffc2 inc rdx
029A1B90: 4839d0 cmp rax, rdx
029A1B93: 75ef jne 0x29a1b84
029A1B95: b2ff mov dl, 0xff
029A1B97: 885319 mov byte ptr [rbx + 0x19], dl
029A1B9A: 4885c0 test rax, rax
029A1B9D: 0f8464040000 je 0x29a2007
029A1BA3: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1BAA: 31d2 xor edx, edx
029A1BAC: 813c96b005d9e7 cmp dword ptr [rsi + rdx*4], 0xe7d905b0
029A1BB3: 740a je 0x29a1bbf
029A1BB5: 48ffc2 inc rdx
029A1BB8: 4839d0 cmp rax, rdx
029A1BBB: 75ef jne 0x29a1bac
029A1BBD: b2ff mov dl, 0xff
029A1BBF: 88531a mov byte ptr [rbx + 0x1a], dl
029A1BC2: 4885c0 test rax, rax
029A1BC5: 0f8440040000 je 0x29a200b
029A1BCB: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1BD2: 31d2 xor edx, edx
029A1BD4: 813c9695a60111 cmp dword ptr [rsi + rdx*4], 0x1101a695
029A1BDB: 740a je 0x29a1be7
029A1BDD: 48ffc2 inc rdx
029A1BE0: 4839d0 cmp rax, rdx
029A1BE3: 75ef jne 0x29a1bd4
029A1BE5: b2ff mov dl, 0xff
029A1BE7: 88531b mov byte ptr [rbx + 0x1b], dl
029A1BEA: 4885c0 test rax, rax
029A1BED: 0f841c040000 je 0x29a200f
029A1BF3: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1BFA: 31d2 xor edx, edx
029A1BFC: 813c9668fc078c cmp dword ptr [rsi + rdx*4], 0x8c07fc68
029A1C03: 740a je 0x29a1c0f
029A1C05: 48ffc2 inc rdx
029A1C08: 4839d0 cmp rax, rdx
029A1C0B: 75ef jne 0x29a1bfc
029A1C0D: b2ff mov dl, 0xff
029A1C0F: 88531c mov byte ptr [rbx + 0x1c], dl
029A1C12: 4885c0 test rax, rax
029A1C15: 0f84f8030000 je 0x29a2013
029A1C1B: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1C22: 31d2 xor edx, edx
029A1C24: 813c96bb2e304e cmp dword ptr [rsi + rdx*4], 0x4e302ebb
029A1C2B: 740a je 0x29a1c37
029A1C2D: 48ffc2 inc rdx
029A1C30: 4839d0 cmp rax, rdx
029A1C33: 75ef jne 0x29a1c24
029A1C35: b2ff mov dl, 0xff
029A1C37: 88531d mov byte ptr [rbx + 0x1d], dl
029A1C3A: 4885c0 test rax, rax
029A1C3D: 0f84d4030000 je 0x29a2017
029A1C43: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1C4A: 31d2 xor edx, edx
029A1C4C: 813c9624fdd0b1 cmp dword ptr [rsi + rdx*4], 0xb1d0fd24
029A1C53: 740a je 0x29a1c5f
029A1C55: 48ffc2 inc rdx
029A1C58: 4839d0 cmp rax, rdx
029A1C5B: 75ef jne 0x29a1c4c
029A1C5D: b2ff mov dl, 0xff
029A1C5F: 88531e mov byte ptr [rbx + 0x1e], dl
029A1C62: 4885c0 test rax, rax
029A1C65: 0f84b0030000 je 0x29a201b
029A1C6B: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1C72: 31d2 xor edx, edx
029A1C74: 813c96f14996e4 cmp dword ptr [rsi + rdx*4], 0xe49649f1
029A1C7B: 740a je 0x29a1c87
029A1C7D: 48ffc2 inc rdx
029A1C80: 4839d0 cmp rax, rdx
029A1C83: 75ef jne 0x29a1c74
029A1C85: b2ff mov dl, 0xff
029A1C87: 88531f mov byte ptr [rbx + 0x1f], dl
029A1C8A: 4885c0 test rax, rax
029A1C8D: 0f848c030000 je 0x29a201f
029A1C93: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1C9A: 31d2 xor edx, edx
029A1C9C: 813c960112ce19 cmp dword ptr [rsi + rdx*4], 0x19ce1201
029A1CA3: 740a je 0x29a1caf
029A1CA5: 48ffc2 inc rdx
029A1CA8: 4839d0 cmp rax, rdx
029A1CAB: 75ef jne 0x29a1c9c
029A1CAD: b2ff mov dl, 0xff
029A1CAF: 885320 mov byte ptr [rbx + 0x20], dl
029A1CB2: 4885c0 test rax, rax
029A1CB5: 0f8468030000 je 0x29a2023
029A1CBB: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1CC2: 31d2 xor edx, edx
029A1CC4: 813c9629fd53e9 cmp dword ptr [rsi + rdx*4], 0xe953fd29
029A1CCB: 740a je 0x29a1cd7
029A1CCD: 48ffc2 inc rdx
029A1CD0: 4839d0 cmp rax, rdx
029A1CD3: 75ef jne 0x29a1cc4
029A1CD5: b2ff mov dl, 0xff
029A1CD7: 885321 mov byte ptr [rbx + 0x21], dl
029A1CDA: 4885c0 test rax, rax
029A1CDD: 0f8444030000 je 0x29a2027
029A1CE3: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1CEA: 31d2 xor edx, edx
029A1CEC: 813c96327915b4 cmp dword ptr [rsi + rdx*4], 0xb4157932
029A1CF3: 740a je 0x29a1cff
029A1CF5: 48ffc2 inc rdx
029A1CF8: 4839d0 cmp rax, rdx
029A1CFB: 75ef jne 0x29a1cec
029A1CFD: b2ff mov dl, 0xff
029A1CFF: 885322 mov byte ptr [rbx + 0x22], dl
029A1D02: 4885c0 test rax, rax
029A1D05: 0f8420030000 je 0x29a202b
029A1D0B: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1D12: 31d2 xor edx, edx
029A1D14: 813c96c191d3f4 cmp dword ptr [rsi + rdx*4], 0xf4d391c1
029A1D1B: 740a je 0x29a1d27
029A1D1D: 48ffc2 inc rdx
029A1D20: 4839d0 cmp rax, rdx
029A1D23: 75ef jne 0x29a1d14
029A1D25: b2ff mov dl, 0xff
029A1D27: 885323 mov byte ptr [rbx + 0x23], dl
029A1D2A: b2ff mov dl, 0xff
029A1D2C: 4885c0 test rax, rax
029A1D2F: 741e je 0x29a1d4f
029A1D31: 488bb1800c0000 mov rsi, qword ptr [rcx + 0xc80]
029A1D38: 31c9 xor ecx, ecx
029A1D3A: 813c8e1ac83145 cmp dword ptr [rsi + rcx*4], 0x4531c81a
029A1D41: 740a je 0x29a1d4d
029A1D43: 48ffc1 inc rcx
029A1D46: 4839c8 cmp rax, rcx
029A1D49: 75ef jne 0x29a1d3a
029A1D4B: eb02 jmp 0x29a1d4f
029A1D4D: 89ca mov edx, ecx
029A1D4F: bf53d72193 mov edi, 0x9321d753
029A1D54: be03000000 mov esi, 3
029A1D59: 885324 mov byte ptr [rbx + 0x24], dl
029A1D5C: e87f90ffff call 0x299ade0
029A1D61: bfcb88a426 mov edi, 0x26a488cb
029A1D66: 31f6 xor esi, esi
029A1D68: 66894328 mov word ptr [rbx + 0x28], ax
029A1D6C: e86f90ffff call 0x299ade0
029A1D71: bf0945e2c4 mov edi, 0xc4e24509
029A1D76: 31f6 xor esi, esi
029A1D78: 6689432a mov word ptr [rbx + 0x2a], ax
029A1D7C: e85f90ffff call 0x299ade0
029A1D81: bf48024e36 mov edi, 0x364e0248
029A1D86: 31f6 xor esi, esi
029A1D88: 6689432c mov word ptr [rbx + 0x2c], ax
029A1D8C: e84f90ffff call 0x299ade0
029A1D91: bf89fb0193 mov edi, 0x9301fb89
029A1D96: 31f6 xor esi, esi
029A1D98: 6689432e mov word ptr [rbx + 0x2e], ax
029A1D9C: e83f90ffff call 0x299ade0
029A1DA1: bf27e5ea40 mov edi, 0x40eae527
029A1DA6: 31f6 xor esi, esi
029A1DA8: 66894330 mov word ptr [rbx + 0x30], ax
029A1DAC: e82f90ffff call 0x299ade0
029A1DB1: bf68459536 mov edi, 0x36954568
029A1DB6: 31f6 xor esi, esi
029A1DB8: 66894332 mov word ptr [rbx + 0x32], ax
029A1DBC: e81f90ffff call 0x299ade0
029A1DC1: bf385cfe5e mov edi, 0x5efe5c38
029A1DC6: 31f6 xor esi, esi
029A1DC8: 66894334 mov word ptr [rbx + 0x34], ax
029A1DCC: e80f90ffff call 0x299ade0
029A1DD1: bf5ffc85c1 mov edi, 0xc185fc5f
029A1DD6: 31f6 xor esi, esi
029A1DD8: 66894336 mov word ptr [rbx + 0x36], ax
029A1DDC: e8ff8fffff call 0x299ade0
029A1DE1: bffc981aa6 mov edi, 0xa61a98fc
029A1DE6: 31f6 xor esi, esi
029A1DE8: 66894338 mov word ptr [rbx + 0x38], ax
029A1DEC: e8ef8fffff call 0x299ade0
029A1DF1: bfbb38370e mov edi, 0xe3738bb
029A1DF6: 31f6 xor esi, esi
029A1DF8: 6689433a mov word ptr [rbx + 0x3a], ax
029A1DFC: e8df8fffff call 0x299ade0
029A1E01: bf042ec66a mov edi, 0x6ac62e04
029A1E06: 31f6 xor esi, esi
029A1E08: 6689433c mov word ptr [rbx + 0x3c], ax
029A1E0C: e8cf8fffff call 0x299ade0
029A1E11: 4c8db568ffffff lea r14, [rbp - 0x98]
029A1E18: 6689433e mov word ptr [rbx + 0x3e], ax
029A1E1C: 48b800010200ffff0101 movabs rax, 0x101ffff00020100
029A1E26: 4c89f7 mov rdi, r14
029A1E29: 41c7460801080101 mov dword ptr [r14 + 8], 0x1010801
029A1E31: 6641c7460c0108 mov word ptr [r14 + 0xc], 0x801
029A1E38: 49c7460e00000000 mov qword ptr [r14 + 0xe], 0
029A1E40: 6641c746160101 mov word ptr [r14 + 0x16], 0x101
029A1E47: 498906 mov qword ptr [r14], rax
029A1E4A: e8e1255900 call 0x2f34430
029A1E4F: 4c89f7 mov rdi, r14
029A1E52: 66894344 mov word ptr [rbx + 0x44], ax
029A1E56: 41c70601000700 mov dword ptr [r14], 0x70001
029A1E5D: e8ce255900 call 0x2f34430
029A1E62: 4c8db544ffffff lea r14, [rbp - 0xbc]
029A1E69: 66894346 mov word ptr [rbx + 0x46], ax
029A1E6D: 48b80000000000004041 movabs rax, 0x4140000000000000
029A1E77: c5f857c0 vxorps xmm0, xmm0, xmm0
029A1E7B: 4c89f7 mov rdi, r14
029A1E7E: 49c70600010101 mov qword ptr [r14], 0x1010100
029A1E85: 41c7460801011500 mov dword ptr [r14 + 8], 0x150101
029A1E8D: c4c17811460c vmovups xmmword ptr [r14 + 0xc], xmm0
029A1E93: 4989461c mov qword ptr [r14 + 0x1c], rax
029A1E97: e804b1fa00 call 0x394cfa0
029A1E9C: 4c89f7 mov rdi, r14
029A1E9F: 894348 mov dword ptr [rbx + 0x48], eax
029A1EA2: 41c6460302 mov byte ptr [r14 + 3], 2
029A1EA7: 6641c746010202 mov word ptr [r14 + 1], 0x202
029A1EAE: e8edb0fa00 call 0x394cfa0
029A1EB3: 4c89f7 mov rdi, r14
029A1EB6: 89434c mov dword ptr [rbx + 0x4c], eax
029A1EB9: 41c6460303 mov byte ptr [r14 + 3], 3
029A1EBE: 6641c746010303 mov word ptr [r14 + 1], 0x303
029A1EC5: e8d6b0fa00 call 0x394cfa0
029A1ECA: c5f810054e041107 vmovups xmm0, xmmword ptr [rip + 0x711044e]
029A1ED2: 4c89f7 mov rdi, r14
029A1ED5: 41b404 mov r12b, 4
029A1ED8: 6641bd0404 mov r13w, 0x404
029A1EDD: 894350 mov dword ptr [rbx + 0x50], eax
029A1EE0: 45886603 mov byte ptr [r14 + 3], r12b
029A1EE4: 6645896e01 mov word ptr [r14 + 1], r13w
029A1EE9: c4c17811460c vmovups xmmword ptr [r14 + 0xc], xmm0
029A1EEF: e8acb0fa00 call 0x394cfa0
029A1EF4: c4e2791805df832d07 vbroadcastss xmm0, dword ptr [rip + 0x72d83df]
029A1EFD: 4c89f7 mov rdi, r14
029A1F00: 894354 mov dword ptr [rbx + 0x54], eax
029A1F03: 45886603 mov byte ptr [r14 + 3], r12b
029A1F07: 6645896e01 mov word ptr [r14 + 1], r13w
029A1F0C: c4c17811460c vmovups xmmword ptr [r14 + 0xc], xmm0
029A1F12: e889b0fa00 call 0x394cfa0
029A1F17: 894358 mov dword ptr [rbx + 0x58], eax
029A1F1A: 48837b6000 cmp qword ptr [rbx + 0x60], 0
029A1F1F: 757f jne 0x29a1fa0
029A1F21: 488d4590 lea rax, [rbp - 0x70]
029A1F25: 488d4da0 lea rcx, [rbp - 0x60]
029A1F29: c5f857c0 vxorps xmm0, xmm0, xmm0
029A1F2D: 488901 mov qword ptr [rcx], rax
029A1F30: c5f81100 vmovups xmmword ptr [rax], xmm0
029A1F34: 48c7410810000000 mov qword ptr [rcx + 8], 0x10
029A1F3C: c5f8114110 vmovups xmmword ptr [rcx + 0x10], xmm0
029A1F41: 31c0 xor eax, eax
029A1F43: 4889411d mov qword ptr [rcx + 0x1d], rax
029A1F47: 4883ec08 sub rsp, 8
029A1F4B: bf04000000 mov edi, 4
029A1F50: be04000000 mov esi, 4
029A1F55: ba01000000 mov edx, 1
029A1F5A: 41b888000000 mov r8d, 0x88
029A1F60: 4531c9 xor r9d, r9d
029A1F63: 50 push rax
029A1F64: 6a2a push 0x2a
029A1F66: 68ff000000 push 0xff
029A1F6B: e86039c3ff call 0x25d58d0
029A1F70: 4883c420 add rsp, 0x20
029A1F74: 48894360 mov qword ptr [rbx + 0x60], rax
029A1F78: 48b900000000ffffffff movabs rcx, 0xffffffff00000000
029A1F82: 488d7584 lea rsi, [rbp - 0x7c]
029A1F86: 4889c7 mov rdi, rax
029A1F89: 488b5368 mov rdx, qword ptr [rbx + 0x68]
029A1F8D: 48890e mov qword ptr [rsi], rcx
029A1F90: c7460800000000 mov dword ptr [rsi + 8], 0
029A1F97: e8a4bb9bfe call 0x135db40
029A1F9C: 48894368 mov qword ptr [rbx + 0x68], rax
029A1FA0: 498b07 mov rax, qword ptr [r15]
029A1FA3: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
029A1FA7: 0f8589000000 jne 0x29a2036
029A1FAD: 4881c498000000 add rsp, 0x98
029A1FB4: 5b pop rbx
029A1FB5: 415c pop r12
029A1FB7: 415d pop r13
029A1FB9: 415e pop r14
029A1FBB: 415f pop r15
029A1FBD: 5d pop rbp
029A1FBE: c3 ret
029A1FBF: c64308ff mov byte ptr [rbx + 8], 0xff
029A1FC3: c64309ff mov byte ptr [rbx + 9], 0xff
029A1FC7: c6430aff mov byte ptr [rbx + 0xa], 0xff
029A1FCB: c6430bff mov byte ptr [rbx + 0xb], 0xff
029A1FCF: c6430cff mov byte ptr [rbx + 0xc], 0xff
029A1FD3: c6430dff mov byte ptr [rbx + 0xd], 0xff
029A1FD7: c6430eff mov byte ptr [rbx + 0xe], 0xff
029A1FDB: c6430fff mov byte ptr [rbx + 0xf], 0xff
029A1FDF: c64310ff mov byte ptr [rbx + 0x10], 0xff
029A1FE3: c64311ff mov byte ptr [rbx + 0x11], 0xff
029A1FE7: c64312ff mov byte ptr [rbx + 0x12], 0xff
029A1FEB: c64313ff mov byte ptr [rbx + 0x13], 0xff
029A1FEF: c64314ff mov byte ptr [rbx + 0x14], 0xff
029A1FF3: c64315ff mov byte ptr [rbx + 0x15], 0xff
029A1FF7: c64316ff mov byte ptr [rbx + 0x16], 0xff
029A1FFB: c64317ff mov byte ptr [rbx + 0x17], 0xff
029A1FFF: c64318ff mov byte ptr [rbx + 0x18], 0xff
029A2003: c64319ff mov byte ptr [rbx + 0x19], 0xff
029A2007: c6431aff mov byte ptr [rbx + 0x1a], 0xff
029A200B: c6431bff mov byte ptr [rbx + 0x1b], 0xff
029A200F: c6431cff mov byte ptr [rbx + 0x1c], 0xff
029A2013: c6431dff mov byte ptr [rbx + 0x1d], 0xff
029A2017: c6431eff mov byte ptr [rbx + 0x1e], 0xff
029A201B: c6431fff mov byte ptr [rbx + 0x1f], 0xff
029A201F: c64320ff mov byte ptr [rbx + 0x20], 0xff
029A2023: c64321ff mov byte ptr [rbx + 0x21], 0xff
029A2027: c64322ff mov byte ptr [rbx + 0x22], 0xff
029A202B: c64323ff mov byte ptr [rbx + 0x23], 0xff
029A202F: b2ff mov dl, 0xff
029A2031: e919fdffff jmp 0x29a1d4f
029A2036: e8c5695c06 call 0x8f68a00
029A203B: 0f0b ud2
