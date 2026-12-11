03949ED0: 55 push rbp
03949ED1: 4889e5 mov rbp, rsp
03949ED4: 4157 push r15
03949ED6: 4156 push r14
03949ED8: 4155 push r13
03949EDA: 4154 push r12
03949EDC: 53 push rbx
03949EDD: 4883ec48 sub rsp, 0x48
03949EE1: 4c8b3dc000aa06 mov r15, qword ptr [rip + 0x6aa00c0]
03949EE8: 4c8d3512d63006 lea r14, [rip + 0x630d612]
03949EEF: 488d5d90 lea rbx, [rbp - 0x70]
03949EF3: 488d1546d51a07 lea rdx, [rip + 0x71ad546]
03949EFA: b97e2a0000 mov ecx, 0x2a7e
03949EFF: be40000000 mov esi, 0x40
03949F04: 4889df mov rdi, rbx
03949F07: 4d89f0 mov r8, r14
03949F0A: 498b07 mov rax, qword ptr [r15]
03949F0D: 488945d0 mov qword ptr [rbp - 0x30], rax
03949F11: e88a040000 call 0x394a3a0
03949F16: 4889df mov rdi, rbx
03949F19: be01000000 mov esi, 1
03949F1E: e89df0ffff call 0x3948fc0
03949F23: 488b90680c0000 mov rdx, qword ptr [rax + 0xc68]
03949F2A: 41bc0f090000 mov r12d, 0x90f
03949F30: 488b88700c0000 mov rcx, qword ptr [rax + 0xc70]
03949F37: 488bb0380c0000 mov rsi, qword ptr [rax + 0xc38]
03949F3E: c4e218f73a bextr edi, dword ptr [rdx], r12d
03949F43: 488d3c7f lea rdi, [rdi + rdi*2]
03949F47: 440fb604f9 movzx r8d, byte ptr [rcx + rdi*8]
03949F4C: 4a8b34c6 mov rsi, qword ptr [rsi + r8*8]
03949F50: 4d89f0 mov r8, r14
03949F53: 48893576f2e10a mov qword ptr [rip + 0xae1f276], rsi
03949F5A: 0fb674f901 movzx esi, byte ptr [rcx + rdi*8 + 1]
03949F5F: 488b80400c0000 mov rax, qword ptr [rax + 0xc40]
03949F66: 4889df mov rdi, rbx
03949F69: 488b34f0 mov rsi, qword ptr [rax + rsi*8]
03949F6D: 488935d4b2a60a mov qword ptr [rip + 0xaa6b2d4], rsi
03949F74: c4e218f77204 bextr esi, dword ptr [rdx + 4], r12d
03949F7A: 488d3476 lea rsi, [rsi + rsi*2]
03949F7E: 0fb674f101 movzx esi, byte ptr [rcx + rsi*8 + 1]
03949F83: 488b34f0 mov rsi, qword ptr [rax + rsi*8]
03949F87: 488935cab2a60a mov qword ptr [rip + 0xaa6b2ca], rsi
03949F8E: c4e218f77208 bextr esi, dword ptr [rdx + 8], r12d
03949F94: 488d3476 lea rsi, [rsi + rsi*2]
03949F98: 0fb674f101 movzx esi, byte ptr [rcx + rsi*8 + 1]
03949F9D: 488b34f0 mov rsi, qword ptr [rax + rsi*8]
03949FA1: 488935c0b2a60a mov qword ptr [rip + 0xaa6b2c0], rsi
03949FA8: c4e218f7720c bextr esi, dword ptr [rdx + 0xc], r12d
03949FAE: 488d3476 lea rsi, [rsi + rsi*2]
03949FB2: 0fb674f101 movzx esi, byte ptr [rcx + rsi*8 + 1]
03949FB7: 488b34f0 mov rsi, qword ptr [rax + rsi*8]
03949FBB: 488935b6b2a60a mov qword ptr [rip + 0xaa6b2b6], rsi
03949FC2: c4e218f77210 bextr esi, dword ptr [rdx + 0x10], r12d
03949FC8: 488d3476 lea rsi, [rsi + rsi*2]
03949FCC: 0fb674f101 movzx esi, byte ptr [rcx + rsi*8 + 1]
03949FD1: 488b34f0 mov rsi, qword ptr [rax + rsi*8]
03949FD5: 488935acb2a60a mov qword ptr [rip + 0xaa6b2ac], rsi
03949FDC: c4e218f77214 bextr esi, dword ptr [rdx + 0x14], r12d
03949FE2: 488d3476 lea rsi, [rsi + rsi*2]
03949FE6: 0fb674f101 movzx esi, byte ptr [rcx + rsi*8 + 1]
03949FEB: 488b34f0 mov rsi, qword ptr [rax + rsi*8]
03949FEF: 488935e2f1e10a mov qword ptr [rip + 0xae1f1e2], rsi
03949FF6: c4e218f77218 bextr esi, dword ptr [rdx + 0x18], r12d
03949FFC: 488d3476 lea rsi, [rsi + rsi*2]
0394A000: 0fb674f101 movzx esi, byte ptr [rcx + rsi*8 + 1]
0394A005: 488b34f0 mov rsi, qword ptr [rax + rsi*8]
0394A009: 488935d8f3e10a mov qword ptr [rip + 0xae1f3d8], rsi
0394A010: c4e218f7721c bextr esi, dword ptr [rdx + 0x1c], r12d
0394A016: 488d3476 lea rsi, [rsi + rsi*2]
0394A01A: 0fb674f101 movzx esi, byte ptr [rcx + rsi*8 + 1]
0394A01F: 488b34f0 mov rsi, qword ptr [rax + rsi*8]
0394A023: 488935deb1a60a mov qword ptr [rip + 0xaa6b1de], rsi
0394A02A: c4e218f77220 bextr esi, dword ptr [rdx + 0x20], r12d
0394A030: 488d3476 lea rsi, [rsi + rsi*2]
0394A034: 0fb674f101 movzx esi, byte ptr [rcx + rsi*8 + 1]
0394A039: 488b34f0 mov rsi, qword ptr [rax + rsi*8]
0394A03D: 488935d4b1a60a mov qword ptr [rip + 0xaa6b1d4], rsi
0394A044: c4e218f77224 bextr esi, dword ptr [rdx + 0x24], r12d
0394A04A: 488d3476 lea rsi, [rsi + rsi*2]
0394A04E: 0fb674f101 movzx esi, byte ptr [rcx + rsi*8 + 1]
0394A053: 488b34f0 mov rsi, qword ptr [rax + rsi*8]
0394A057: 488935cab1a60a mov qword ptr [rip + 0xaa6b1ca], rsi
0394A05E: be40000000 mov esi, 0x40
0394A063: c4e218f75228 bextr edx, dword ptr [rdx + 0x28], r12d
0394A069: 488d1452 lea rdx, [rdx + rdx*2]
0394A06D: 0fb64cd101 movzx ecx, byte ptr [rcx + rdx*8 + 1]
0394A072: 488d1547fe1a07 lea rdx, [rip + 0x71afe47]
0394A079: 488b04c8 mov rax, qword ptr [rax + rcx*8]
0394A07D: b91c220000 mov ecx, 0x221c
0394A082: 488905afb1a60a mov qword ptr [rip + 0xaa6b1af], rax
0394A089: e812030000 call 0x394a3a0
0394A08E: 4889df mov rdi, rbx
0394A091: be01000000 mov esi, 1
0394A096: e825efffff call 0x3948fc0
0394A09B: 4889c3 mov rbx, rax
0394A09E: bfe8030000 mov edi, 0x3e8
0394A0A3: e838d06105 call 0x8f670e0
0394A0A8: 488b93680c0000 mov rdx, qword ptr [rbx + 0xc68]
0394A0AF: 488b83700c0000 mov rax, qword ptr [rbx + 0xc70]
0394A0B6: 488b8b600c0000 mov rcx, qword ptr [rbx + 0xc60]
0394A0BD: c4e218f712 bextr edx, dword ptr [rdx], r12d
0394A0C2: 488d1452 lea rdx, [rdx + rdx*2]
0394A0C6: 0fb644d005 movzx eax, byte ptr [rax + rdx*8 + 5]
0394A0CB: 488b04c1 mov rax, qword ptr [rcx + rax*8]
0394A0CF: 4885c0 test rax, rax
0394A0D2: 74ca je 0x394a09e
0394A0D4: 41be0f090000 mov r14d, 0x90f
0394A0DA: 4889050f3da70a mov qword ptr [rip + 0xaa73d0f], rax
0394A0E1: bfe8030000 mov edi, 0x3e8
0394A0E6: e8f5cf6105 call 0x8f670e0
0394A0EB: 488b93680c0000 mov rdx, qword ptr [rbx + 0xc68]
0394A0F2: 488b83700c0000 mov rax, qword ptr [rbx + 0xc70]
0394A0F9: 488b8b600c0000 mov rcx, qword ptr [rbx + 0xc60]
0394A100: c4e208f75204 bextr edx, dword ptr [rdx + 4], r14d
0394A106: 488d1452 lea rdx, [rdx + rdx*2]
0394A10A: 0fb644d005 movzx eax, byte ptr [rax + rdx*8 + 5]
0394A10F: 488b04c1 mov rax, qword ptr [rcx + rax*8]
0394A113: 4885c0 test rax, rax
0394A116: 74c9 je 0x394a0e1
0394A118: 41be0f090000 mov r14d, 0x90f
0394A11E: 488905d33ca70a mov qword ptr [rip + 0xaa73cd3], rax
0394A125: bfe8030000 mov edi, 0x3e8
0394A12A: e8b1cf6105 call 0x8f670e0
0394A12F: 488b93680c0000 mov rdx, qword ptr [rbx + 0xc68]
0394A136: 488b83700c0000 mov rax, qword ptr [rbx + 0xc70]
0394A13D: 488b8b600c0000 mov rcx, qword ptr [rbx + 0xc60]
0394A144: c4e208f75208 bextr edx, dword ptr [rdx + 8], r14d
0394A14A: 488d1452 lea rdx, [rdx + rdx*2]
0394A14E: 0fb644d005 movzx eax, byte ptr [rax + rdx*8 + 5]
0394A153: 488b04c1 mov rax, qword ptr [rcx + rax*8]
0394A157: 4885c0 test rax, rax
0394A15A: 74c9 je 0x394a125
0394A15C: 41be0f090000 mov r14d, 0x90f
0394A162: 488905973ca70a mov qword ptr [rip + 0xaa73c97], rax
0394A169: bfe8030000 mov edi, 0x3e8
0394A16E: e86dcf6105 call 0x8f670e0
0394A173: 488b93680c0000 mov rdx, qword ptr [rbx + 0xc68]
0394A17A: 488b83700c0000 mov rax, qword ptr [rbx + 0xc70]
0394A181: 488b8b600c0000 mov rcx, qword ptr [rbx + 0xc60]
0394A188: c4e208f7520c bextr edx, dword ptr [rdx + 0xc], r14d
0394A18E: 488d1452 lea rdx, [rdx + rdx*2]
0394A192: 0fb644d005 movzx eax, byte ptr [rax + rdx*8 + 5]
0394A197: 488b04c1 mov rax, qword ptr [rcx + rax*8]
0394A19B: 4885c0 test rax, rax
0394A19E: 74c9 je 0x394a169
0394A1A0: 41be0f090000 mov r14d, 0x90f
0394A1A6: 4889055b3ca70a mov qword ptr [rip + 0xaa73c5b], rax
0394A1AD: bfe8030000 mov edi, 0x3e8
0394A1B2: e829cf6105 call 0x8f670e0
0394A1B7: 488b93680c0000 mov rdx, qword ptr [rbx + 0xc68]
0394A1BE: 488b83700c0000 mov rax, qword ptr [rbx + 0xc70]
0394A1C5: 488b8b600c0000 mov rcx, qword ptr [rbx + 0xc60]
0394A1CC: c4e208f75210 bextr edx, dword ptr [rdx + 0x10], r14d
0394A1D2: 488d1452 lea rdx, [rdx + rdx*2]
0394A1D6: 0fb644d005 movzx eax, byte ptr [rax + rdx*8 + 5]
0394A1DB: 488b04c1 mov rax, qword ptr [rcx + rax*8]
0394A1DF: 4885c0 test rax, rax
0394A1E2: 74c9 je 0x394a1ad
0394A1E4: 41be0f090000 mov r14d, 0x90f
0394A1EA: 4889051f3ca70a mov qword ptr [rip + 0xaa73c1f], rax
0394A1F1: bfe8030000 mov edi, 0x3e8
0394A1F6: e8e5ce6105 call 0x8f670e0
0394A1FB: 488b93680c0000 mov rdx, qword ptr [rbx + 0xc68]
0394A202: 488b83700c0000 mov rax, qword ptr [rbx + 0xc70]
0394A209: 488b8b600c0000 mov rcx, qword ptr [rbx + 0xc60]
0394A210: c4e208f75214 bextr edx, dword ptr [rdx + 0x14], r14d
0394A216: 488d1452 lea rdx, [rdx + rdx*2]
0394A21A: 0fb644d005 movzx eax, byte ptr [rax + rdx*8 + 5]
0394A21F: 488b04c1 mov rax, qword ptr [rcx + rax*8]
0394A223: 4885c0 test rax, rax
0394A226: 74c9 je 0x394a1f1
0394A228: 41be0f090000 mov r14d, 0x90f
0394A22E: 488905e33ba70a mov qword ptr [rip + 0xaa73be3], rax
0394A235: bfe8030000 mov edi, 0x3e8
0394A23A: e8a1ce6105 call 0x8f670e0
0394A23F: 488b93680c0000 mov rdx, qword ptr [rbx + 0xc68]
0394A246: 488b83700c0000 mov rax, qword ptr [rbx + 0xc70]
0394A24D: 488b8b600c0000 mov rcx, qword ptr [rbx + 0xc60]
0394A254: c4e208f75218 bextr edx, dword ptr [rdx + 0x18], r14d
0394A25A: 488d1452 lea rdx, [rdx + rdx*2]
0394A25E: 0fb644d005 movzx eax, byte ptr [rax + rdx*8 + 5]
0394A263: 488b04c1 mov rax, qword ptr [rcx + rax*8]
0394A267: 4885c0 test rax, rax
0394A26A: 74c9 je 0x394a235
0394A26C: 488d5d90 lea rbx, [rbp - 0x70]
0394A270: 488d15691e1b07 lea rdx, [rip + 0x71b1e69]
0394A277: 4c8d0583d23006 lea r8, [rip + 0x630d283]
0394A27E: b985340200 mov ecx, 0x23485
0394A283: be40000000 mov esi, 0x40
0394A288: 488905913ba70a mov qword ptr [rip + 0xaa73b91], rax
0394A28F: 4889df mov rdi, rbx
0394A292: e809010000 call 0x394a3a0
0394A297: 4889df mov rdi, rbx
0394A29A: be01000000 mov esi, 1
0394A29F: e81cedffff call 0x3948fc0
0394A2A4: 4889c3 mov rbx, rax
0394A2A7: 41bc0f090000 mov r12d, 0x90f
0394A2AD: 4c8d2d7c3ba70a lea r13, [rip + 0xaa73b7c]
0394A2B4: 4531f6 xor r14d, r14d
0394A2B7: bfe8030000 mov edi, 0x3e8
0394A2BC: e81fce6105 call 0x8f670e0
0394A2C1: 488b93680c0000 mov rdx, qword ptr [rbx + 0xc68]
0394A2C8: 488b83700c0000 mov rax, qword ptr [rbx + 0xc70]
0394A2CF: 488b8b600c0000 mov rcx, qword ptr [rbx + 0xc60]
0394A2D6: c4a218f714b2 bextr edx, dword ptr [rdx + r14*4], r12d
0394A2DC: 488d1452 lea rdx, [rdx + rdx*2]
0394A2E0: 0fb644d005 movzx eax, byte ptr [rax + rdx*8 + 5]
0394A2E5: 488b04c1 mov rax, qword ptr [rcx + rax*8]
0394A2E9: 4885c0 test rax, rax
0394A2EC: 74c9 je 0x394a2b7
0394A2EE: 4b8944f500 mov qword ptr [r13 + r14*8], rax
0394A2F3: 49ffc6 inc r14
0394A2F6: 4983fe7d cmp r14, 0x7d
0394A2FA: 75bb jne 0x394a2b7
0394A2FC: 488d5d90 lea rbx, [rbp - 0x70]
0394A300: 488d1569521d07 lea rdx, [rip + 0x71d5269]
0394A307: 4c8d05f3d13006 lea r8, [rip + 0x630d1f3]
0394A30E: b98c040000 mov ecx, 0x48c
0394A313: be40000000 mov esi, 0x40
0394A318: 4889df mov rdi, rbx
0394A31B: e880000000 call 0x394a3a0
0394A320: 4889df mov rdi, rbx
0394A323: be01000000 mov esi, 1
0394A328: e893ecffff call 0x3948fc0
0394A32D: 4889c3 mov rbx, rax
0394A330: 41be0f090000 mov r14d, 0x90f
0394A336: bfe8030000 mov edi, 0x3e8
0394A33B: e8a0cd6105 call 0x8f670e0
0394A340: 488b93680c0000 mov rdx, qword ptr [rbx + 0xc68]
0394A347: 488b83700c0000 mov rax, qword ptr [rbx + 0xc70]
0394A34E: 488b8b600c0000 mov rcx, qword ptr [rbx + 0xc60]
0394A355: c4e208f712 bextr edx, dword ptr [rdx], r14d
0394A35A: 488d1452 lea rdx, [rdx + rdx*2]
0394A35E: 0fb644d005 movzx eax, byte ptr [rax + rdx*8 + 5]
0394A363: 488b04c1 mov rax, qword ptr [rcx + rax*8]
0394A367: 4885c0 test rax, rax
0394A36A: 74ca je 0x394a336
0394A36C: 488905a53ea70a mov qword ptr [rip + 0xaa73ea5], rax
0394A373: 498b07 mov rax, qword ptr [r15]
0394A376: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
0394A37A: 750f jne 0x394a38b
0394A37C: 4883c448 add rsp, 0x48
0394A380: 5b pop rbx
0394A381: 415c pop r12
0394A383: 415d pop r13
0394A385: 415e pop r14
0394A387: 415f pop r15
0394A389: 5d pop rbp
0394A38A: c3 ret
0394A38B: e870e66105 call 0x8f68a00
0394A390: 0f0b ud2
