03944BD0: 55 push rbp
03944BD1: 4889e5 mov rbp, rsp
03944BD4: 4157 push r15
03944BD6: 4156 push r14
03944BD8: 4155 push r13
03944BDA: 4154 push r12
03944BDC: 53 push rbx
03944BDD: 4883e4e0 and rsp, 0xffffffffffffffe0
03944BE1: 4883ec60 sub rsp, 0x60
03944BE5: 4889e3 mov rbx, rsp
03944BE8: 4c8b25b953aa06 mov r12, qword ptr [rip + 0x6aa53b9]
03944BEF: 4989fe mov r14, rdi
03944BF2: 498b0424 mov rax, qword ptr [r12]
03944BF6: 48894340 mov qword ptr [rbx + 0x40], rax
03944BFA: e8618035fe call 0x1c9cc60
03944BFF: c5f81005f6875106 vmovups xmm0, xmmword ptr [rip + 0x65187f6]
03944C07: 488d7326 lea rsi, [rbx + 0x26]
03944C0B: 48b9d9dbe9eba8f0ad7c movabs rcx, 0x7cadf0a8ebe9dbd9
03944C15: 31d2 xor edx, edx
03944C17: c5f81146ea vmovups xmmword ptr [rsi - 0x16], xmm0
03944C1C: 48894ef7 mov qword ptr [rsi - 9], rcx
03944C20: b198 mov cl, 0x98
03944C22: c646ff01 mov byte ptr [rsi - 1], 1
03944C26: 408a7c1310 mov dil, byte ptr [rbx + rdx + 0x10]
03944C2B: 4000cf add dil, cl
03944C2E: fec9 dec cl
03944C30: 40887c1326 mov byte ptr [rbx + rdx + 0x26], dil
03944C35: 48ffc2 inc rdx
03944C38: 4883fa15 cmp rdx, 0x15
03944C3C: 75e8 jne 0x3944c26
03944C3E: 4889c7 mov rdi, rax
03944C41: e86a4b0dfe call 0x1a197b0
03944C46: b816000000 mov eax, 0x16
03944C4B: c644031000 mov byte ptr [rbx + rax + 0x10], 0
03944C50: 48ffc0 inc rax
03944C53: 4883f82b cmp rax, 0x2b
03944C57: 75f2 jne 0x3944c4b
03944C59: 488d3d446c3206 lea rdi, [rip + 0x6326c44]
03944C60: 31f6 xor esi, esi
03944C62: e859430000 call 0x3948fc0
03944C67: 498906 mov qword ptr [r14], rax
03944C6A: e8f17f35fe call 0x1c9cc60
03944C6F: ff88000c0000 dec dword ptr [rax + 0xc00]
03944C75: 4d8b3e mov r15, qword ptr [r14]
03944C78: 4d85ff test r15, r15
03944C7B: 0f84140c0000 je 0x3945895
03944C81: bfac6091ca mov edi, 0xca9160ac
03944C86: 31f6 xor esi, esi
03944C88: e8536105ff call 0x299ade0
03944C8D: bfbb38370e mov edi, 0xe3738bb
03944C92: 31f6 xor esi, esi
03944C94: 66418986a6010000 mov word ptr [r14 + 0x1a6], ax
03944C9C: e83f6105ff call 0x299ade0
03944CA1: bf8f831fb9 mov edi, 0xb91f838f
03944CA6: 31f6 xor esi, esi
03944CA8: 66418986a8010000 mov word ptr [r14 + 0x1a8], ax
03944CB0: e82b6105ff call 0x299ade0
03944CB5: bf6d72e3ac mov edi, 0xace3726d
03944CBA: 31f6 xor esi, esi
03944CBC: 66418986aa010000 mov word ptr [r14 + 0x1aa], ax
03944CC4: e8176105ff call 0x299ade0
03944CC9: bfda569986 mov edi, 0x869956da
03944CCE: be01000000 mov esi, 1
03944CD3: 66418986ac010000 mov word ptr [r14 + 0x1ac], ax
03944CDB: e8006105ff call 0x299ade0
03944CE0: bfd47f2cea mov edi, 0xea2c7fd4
03944CE5: 31f6 xor esi, esi
03944CE7: 66418986ae010000 mov word ptr [r14 + 0x1ae], ax
03944CEF: e8ec6005ff call 0x299ade0
03944CF4: bfdb9d5397 mov edi, 0x97539ddb
03944CF9: 31f6 xor esi, esi
03944CFB: 66418986a4010000 mov word ptr [r14 + 0x1a4], ax
03944D03: e8d86005ff call 0x299ade0
03944D08: bfddb4220c mov edi, 0xc22b4dd
03944D0D: be03000000 mov esi, 3
03944D12: 66418986b0010000 mov word ptr [r14 + 0x1b0], ax
03944D1A: e8c16005ff call 0x299ade0
03944D1F: bf3b32c139 mov edi, 0x39c1323b
03944D24: be03000000 mov esi, 3
03944D29: 66418986b2010000 mov word ptr [r14 + 0x1b2], ax
03944D31: e8aa6005ff call 0x299ade0
03944D36: bfebe811b2 mov edi, 0xb211e8eb
03944D3B: 31f6 xor esi, esi
03944D3D: 66418986b4010000 mov word ptr [r14 + 0x1b4], ax
03944D45: e8966005ff call 0x299ade0
03944D4A: bfa3c501e2 mov edi, 0xe201c5a3
03944D4F: 31f6 xor esi, esi
03944D51: 66418986b6010000 mov word ptr [r14 + 0x1b6], ax
03944D59: e8826005ff call 0x299ade0
03944D5E: 66418986b8010000 mov word ptr [r14 + 0x1b8], ax
03944D66: 41c74618dbf7efc5 mov dword ptr [r14 + 0x18], 0xc5eff7db
03944D6E: 410fb787f80c0000 movzx eax, word ptr [r15 + 0xcf8]
03944D76: 4885c0 test rax, rax
03944D79: 0f84330b0000 je 0x39458b2
03944D7F: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03944D86: 31c9 xor ecx, ecx
03944D88: 813c8adbf7efc5 cmp dword ptr [rdx + rcx*4], 0xc5eff7db
03944D8F: 740a je 0x3944d9b
03944D91: 48ffc1 inc rcx
03944D94: 4839c8 cmp rax, rcx
03944D97: 75ef jne 0x3944d88
03944D99: b1ff mov cl, 0xff
03944D9B: 41884e14 mov byte ptr [r14 + 0x14], cl
03944D9F: 41c746489833e29a mov dword ptr [r14 + 0x48], 0x9ae23398
03944DA7: 4885c0 test rax, rax
03944DAA: 0f840f0b0000 je 0x39458bf
03944DB0: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03944DB7: 31c9 xor ecx, ecx
03944DB9: 813c8a9833e29a cmp dword ptr [rdx + rcx*4], 0x9ae23398
03944DC0: 740a je 0x3944dcc
03944DC2: 48ffc1 inc rcx
03944DC5: 4839c8 cmp rax, rcx
03944DC8: 75ef jne 0x3944db9
03944DCA: b1ff mov cl, 0xff
03944DCC: 41884e44 mov byte ptr [r14 + 0x44], cl
03944DD0: 41c7465049bfc212 mov dword ptr [r14 + 0x50], 0x12c2bf49
03944DD8: 4885c0 test rax, rax
03944DDB: 0f84eb0a0000 je 0x39458cc
03944DE1: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03944DE8: 31c9 xor ecx, ecx
03944DEA: 813c8a49bfc212 cmp dword ptr [rdx + rcx*4], 0x12c2bf49
03944DF1: 740a je 0x3944dfd
03944DF3: 48ffc1 inc rcx
03944DF6: 4839c8 cmp rax, rcx
03944DF9: 75ef jne 0x3944dea
03944DFB: b1ff mov cl, 0xff
03944DFD: 41884e4c mov byte ptr [r14 + 0x4c], cl
03944E01: 41c74658ce4be011 mov dword ptr [r14 + 0x58], 0x11e04bce
03944E09: 4885c0 test rax, rax
03944E0C: 0f84c70a0000 je 0x39458d9
03944E12: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03944E19: 31c9 xor ecx, ecx
03944E1B: 813c8ace4be011 cmp dword ptr [rdx + rcx*4], 0x11e04bce
03944E22: 740a je 0x3944e2e
03944E24: 48ffc1 inc rcx
03944E27: 4839c8 cmp rax, rcx
03944E2A: 75ef jne 0x3944e1b
03944E2C: b1ff mov cl, 0xff
03944E2E: 41884e54 mov byte ptr [r14 + 0x54], cl
03944E32: 41c74660c41d5466 mov dword ptr [r14 + 0x60], 0x66541dc4
03944E3A: 4885c0 test rax, rax
03944E3D: 0f84a30a0000 je 0x39458e6
03944E43: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03944E4A: 31c9 xor ecx, ecx
03944E4C: 813c8ac41d5466 cmp dword ptr [rdx + rcx*4], 0x66541dc4
03944E53: 740a je 0x3944e5f
03944E55: 48ffc1 inc rcx
03944E58: 4839c8 cmp rax, rcx
03944E5B: 75ef jne 0x3944e4c
03944E5D: b1ff mov cl, 0xff
03944E5F: 41884e5c mov byte ptr [r14 + 0x5c], cl
03944E63: 41c74620353bf625 mov dword ptr [r14 + 0x20], 0x25f63b35
03944E6B: 4885c0 test rax, rax
03944E6E: 0f847f0a0000 je 0x39458f3
03944E74: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03944E7B: 31c9 xor ecx, ecx
03944E7D: 813c8a353bf625 cmp dword ptr [rdx + rcx*4], 0x25f63b35
03944E84: 740a je 0x3944e90
03944E86: 48ffc1 inc rcx
03944E89: 4839c8 cmp rax, rcx
03944E8C: 75ef jne 0x3944e7d
03944E8E: b1ff mov cl, 0xff
03944E90: 41884e1c mov byte ptr [r14 + 0x1c], cl
03944E94: b1ff mov cl, 0xff
03944E96: 41c74668dae51bda mov dword ptr [r14 + 0x68], 0xda1be5da
03944E9E: 4885c0 test rax, rax
03944EA1: 741e je 0x3944ec1
03944EA3: 498bb7800c0000 mov rsi, qword ptr [r15 + 0xc80]
03944EAA: 31d2 xor edx, edx
03944EAC: 813c96dae51bda cmp dword ptr [rsi + rdx*4], 0xda1be5da
03944EB3: 740a je 0x3944ebf
03944EB5: 48ffc2 inc rdx
03944EB8: 4839d0 cmp rax, rdx
03944EBB: 75ef jne 0x3944eac
03944EBD: eb02 jmp 0x3944ec1
03944EBF: 89d1 mov ecx, edx
03944EC1: 41884e64 mov byte ptr [r14 + 0x64], cl
03944EC5: 41c7461000000000 mov dword ptr [r14 + 0x10], 0
03944ECD: 41c6460cff mov byte ptr [r14 + 0xc], 0xff
03944ED2: 41c74638978aa863 mov dword ptr [r14 + 0x38], 0x63a88a97
03944EDA: 410fb787f80c0000 movzx eax, word ptr [r15 + 0xcf8]
03944EE2: 4885c0 test rax, rax
03944EE5: 0f841c0a0000 je 0x3945907
03944EEB: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03944EF2: 31c9 xor ecx, ecx
03944EF4: 813c8a978aa863 cmp dword ptr [rdx + rcx*4], 0x63a88a97
03944EFB: 740a je 0x3944f07
03944EFD: 48ffc1 inc rcx
03944F00: 4839c8 cmp rax, rcx
03944F03: 75ef jne 0x3944ef4
03944F05: b1ff mov cl, 0xff
03944F07: 41884e34 mov byte ptr [r14 + 0x34], cl
03944F0B: 41c74640b8911a74 mov dword ptr [r14 + 0x40], 0x741a91b8
03944F13: 4885c0 test rax, rax
03944F16: 0f84f8090000 je 0x3945914
03944F1C: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03944F23: 31c9 xor ecx, ecx
03944F25: 813c8ab8911a74 cmp dword ptr [rdx + rcx*4], 0x741a91b8
03944F2C: 740a je 0x3944f38
03944F2E: 48ffc1 inc rcx
03944F31: 4839c8 cmp rax, rcx
03944F34: 75ef jne 0x3944f25
03944F36: b1ff mov cl, 0xff
03944F38: 41884e3c mov byte ptr [r14 + 0x3c], cl
03944F3C: 41c7467003c9ea2c mov dword ptr [r14 + 0x70], 0x2ceac903
03944F44: 4885c0 test rax, rax
03944F47: 0f84d4090000 je 0x3945921
03944F4D: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03944F54: 31c9 xor ecx, ecx
03944F56: 813c8a03c9ea2c cmp dword ptr [rdx + rcx*4], 0x2ceac903
03944F5D: 740a je 0x3944f69
03944F5F: 48ffc1 inc rcx
03944F62: 4839c8 cmp rax, rcx
03944F65: 75ef jne 0x3944f56
03944F67: b1ff mov cl, 0xff
03944F69: 41884e6c mov byte ptr [r14 + 0x6c], cl
03944F6D: 41c74678fa2b7c1d mov dword ptr [r14 + 0x78], 0x1d7c2bfa
03944F75: 4885c0 test rax, rax
03944F78: 0f84b0090000 je 0x394592e
03944F7E: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03944F85: 31c9 xor ecx, ecx
03944F87: 813c8afa2b7c1d cmp dword ptr [rdx + rcx*4], 0x1d7c2bfa
03944F8E: 740a je 0x3944f9a
03944F90: 48ffc1 inc rcx
03944F93: 4839c8 cmp rax, rcx
03944F96: 75ef jne 0x3944f87
03944F98: b1ff mov cl, 0xff
03944F9A: 41884e74 mov byte ptr [r14 + 0x74], cl
03944F9E: 41c78680000000f715ac7c mov dword ptr [r14 + 0x80], 0x7cac15f7
03944FA9: 4885c0 test rax, rax
03944FAC: 0f848c090000 je 0x394593e
03944FB2: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03944FB9: 31c9 xor ecx, ecx
03944FBB: 813c8af715ac7c cmp dword ptr [rdx + rcx*4], 0x7cac15f7
03944FC2: 740a je 0x3944fce
03944FC4: 48ffc1 inc rcx
03944FC7: 4839c8 cmp rax, rcx
03944FCA: 75ef jne 0x3944fbb
03944FCC: b1ff mov cl, 0xff
03944FCE: 41884e7c mov byte ptr [r14 + 0x7c], cl
03944FD2: 41c78688000000ed0d0882 mov dword ptr [r14 + 0x88], 0x82080ded
03944FDD: 4885c0 test rax, rax
03944FE0: 0f8468090000 je 0x394594e
03944FE6: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03944FED: 31c9 xor ecx, ecx
03944FEF: 813c8aed0d0882 cmp dword ptr [rdx + rcx*4], 0x82080ded
03944FF6: 740a je 0x3945002
03944FF8: 48ffc1 inc rcx
03944FFB: 4839c8 cmp rax, rcx
03944FFE: 75ef jne 0x3944fef
03945000: b1ff mov cl, 0xff
03945002: 41888e84000000 mov byte ptr [r14 + 0x84], cl
03945009: 41c7869000000075180df8 mov dword ptr [r14 + 0x90], 0xf80d1875
03945014: 4885c0 test rax, rax
03945017: 0f8444090000 je 0x3945961
0394501D: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03945024: 31c9 xor ecx, ecx
03945026: 813c8a75180df8 cmp dword ptr [rdx + rcx*4], 0xf80d1875
0394502D: 740a je 0x3945039
0394502F: 48ffc1 inc rcx
03945032: 4839c8 cmp rax, rcx
03945035: 75ef jne 0x3945026
03945037: b1ff mov cl, 0xff
03945039: 41888e8c000000 mov byte ptr [r14 + 0x8c], cl
03945040: 41c78698000000671f7581 mov dword ptr [r14 + 0x98], 0x81751f67
0394504B: 4885c0 test rax, rax
0394504E: 0f8420090000 je 0x3945974
03945054: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
0394505B: 31c9 xor ecx, ecx
0394505D: 813c8a671f7581 cmp dword ptr [rdx + rcx*4], 0x81751f67
03945064: 740a je 0x3945070
03945066: 48ffc1 inc rcx
03945069: 4839c8 cmp rax, rcx
0394506C: 75ef jne 0x394505d
0394506E: b1ff mov cl, 0xff
03945070: 41888e94000000 mov byte ptr [r14 + 0x94], cl
03945077: 41c786a0000000623cb2ee mov dword ptr [r14 + 0xa0], 0xeeb23c62
03945082: 4885c0 test rax, rax
03945085: 0f84fc080000 je 0x3945987
0394508B: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03945092: 31c9 xor ecx, ecx
03945094: 813c8a623cb2ee cmp dword ptr [rdx + rcx*4], 0xeeb23c62
0394509B: 740a je 0x39450a7
0394509D: 48ffc1 inc rcx
039450A0: 4839c8 cmp rax, rcx
039450A3: 75ef jne 0x3945094
039450A5: b1ff mov cl, 0xff
039450A7: 41888e9c000000 mov byte ptr [r14 + 0x9c], cl
039450AE: 41c786a8000000c3931b41 mov dword ptr [r14 + 0xa8], 0x411b93c3
039450B9: 4885c0 test rax, rax
039450BC: 0f84d8080000 je 0x394599a
039450C2: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
039450C9: 31c9 xor ecx, ecx
039450CB: 813c8ac3931b41 cmp dword ptr [rdx + rcx*4], 0x411b93c3
039450D2: 740a je 0x39450de
039450D4: 48ffc1 inc rcx
039450D7: 4839c8 cmp rax, rcx
039450DA: 75ef jne 0x39450cb
039450DC: b1ff mov cl, 0xff
039450DE: 41888ea4000000 mov byte ptr [r14 + 0xa4], cl
039450E5: 41c786b00000001d22d2c4 mov dword ptr [r14 + 0xb0], 0xc4d2221d
039450F0: 4885c0 test rax, rax
039450F3: 0f84b4080000 je 0x39459ad
039450F9: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03945100: 31c9 xor ecx, ecx
03945102: 813c8a1d22d2c4 cmp dword ptr [rdx + rcx*4], 0xc4d2221d
03945109: 740a je 0x3945115
0394510B: 48ffc1 inc rcx
0394510E: 4839c8 cmp rax, rcx
03945111: 75ef jne 0x3945102
03945113: b1ff mov cl, 0xff
03945115: 41888eac000000 mov byte ptr [r14 + 0xac], cl
0394511C: 41c786b8000000341a0809 mov dword ptr [r14 + 0xb8], 0x9081a34
03945127: 4885c0 test rax, rax
0394512A: 0f8490080000 je 0x39459c0
03945130: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03945137: 31c9 xor ecx, ecx
03945139: 813c8a341a0809 cmp dword ptr [rdx + rcx*4], 0x9081a34
03945140: 740a je 0x394514c
03945142: 48ffc1 inc rcx
03945145: 4839c8 cmp rax, rcx
03945148: 75ef jne 0x3945139
0394514A: b1ff mov cl, 0xff
0394514C: 41888eb4000000 mov byte ptr [r14 + 0xb4], cl
03945153: 41c786c0000000b49e220c mov dword ptr [r14 + 0xc0], 0xc229eb4
0394515E: 4885c0 test rax, rax
03945161: 0f846c080000 je 0x39459d3
03945167: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
0394516E: 31c9 xor ecx, ecx
03945170: 813c8ab49e220c cmp dword ptr [rdx + rcx*4], 0xc229eb4
03945177: 740a je 0x3945183
03945179: 48ffc1 inc rcx
0394517C: 4839c8 cmp rax, rcx
0394517F: 75ef jne 0x3945170
03945181: b1ff mov cl, 0xff
03945183: 41888ebc000000 mov byte ptr [r14 + 0xbc], cl
0394518A: 41c786c8000000c46874d4 mov dword ptr [r14 + 0xc8], 0xd47468c4
03945195: 4885c0 test rax, rax
03945198: 0f8448080000 je 0x39459e6
0394519E: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
039451A5: 31c9 xor ecx, ecx
039451A7: 813c8ac46874d4 cmp dword ptr [rdx + rcx*4], 0xd47468c4
039451AE: 740a je 0x39451ba
039451B0: 48ffc1 inc rcx
039451B3: 4839c8 cmp rax, rcx
039451B6: 75ef jne 0x39451a7
039451B8: b1ff mov cl, 0xff
039451BA: 41888ec4000000 mov byte ptr [r14 + 0xc4], cl
039451C1: 41c786d00000001c63e39d mov dword ptr [r14 + 0xd0], 0x9de3631c
039451CC: 4885c0 test rax, rax
039451CF: 0f8424080000 je 0x39459f9
039451D5: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
039451DC: 31c9 xor ecx, ecx
039451DE: 813c8a1c63e39d cmp dword ptr [rdx + rcx*4], 0x9de3631c
039451E5: 740a je 0x39451f1
039451E7: 48ffc1 inc rcx
039451EA: 4839c8 cmp rax, rcx
039451ED: 75ef jne 0x39451de
039451EF: b1ff mov cl, 0xff
039451F1: 41888ecc000000 mov byte ptr [r14 + 0xcc], cl
039451F8: 41c786d80000004282b26b mov dword ptr [r14 + 0xd8], 0x6bb28242
03945203: 4885c0 test rax, rax
03945206: 0f8400080000 je 0x3945a0c
0394520C: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03945213: 31c9 xor ecx, ecx
03945215: 813c8a4282b26b cmp dword ptr [rdx + rcx*4], 0x6bb28242
0394521C: 740a je 0x3945228
0394521E: 48ffc1 inc rcx
03945221: 4839c8 cmp rax, rcx
03945224: 75ef jne 0x3945215
03945226: b1ff mov cl, 0xff
03945228: 41888ed4000000 mov byte ptr [r14 + 0xd4], cl
0394522F: 41c786e0000000a0a88d19 mov dword ptr [r14 + 0xe0], 0x198da8a0
0394523A: 4885c0 test rax, rax
0394523D: 0f84dc070000 je 0x3945a1f
03945243: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
0394524A: 31c9 xor ecx, ecx
0394524C: 813c8aa0a88d19 cmp dword ptr [rdx + rcx*4], 0x198da8a0
03945253: 740a je 0x394525f
03945255: 48ffc1 inc rcx
03945258: 4839c8 cmp rax, rcx
0394525B: 75ef jne 0x394524c
0394525D: b1ff mov cl, 0xff
0394525F: 41888edc000000 mov byte ptr [r14 + 0xdc], cl
03945266: 41c786e800000006bef9c5 mov dword ptr [r14 + 0xe8], 0xc5f9be06
03945271: 4885c0 test rax, rax
03945274: 0f84b8070000 je 0x3945a32
0394527A: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03945281: 31c9 xor ecx, ecx
03945283: 813c8a06bef9c5 cmp dword ptr [rdx + rcx*4], 0xc5f9be06
0394528A: 740a je 0x3945296
0394528C: 48ffc1 inc rcx
0394528F: 4839c8 cmp rax, rcx
03945292: 75ef jne 0x3945283
03945294: b1ff mov cl, 0xff
03945296: 41888ee4000000 mov byte ptr [r14 + 0xe4], cl
0394529D: 41c786f00000008791aac2 mov dword ptr [r14 + 0xf0], 0xc2aa9187
039452A8: 4885c0 test rax, rax
039452AB: 0f8494070000 je 0x3945a45
039452B1: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
039452B8: 31c9 xor ecx, ecx
039452BA: 813c8a8791aac2 cmp dword ptr [rdx + rcx*4], 0xc2aa9187
039452C1: 740a je 0x39452cd
039452C3: 48ffc1 inc rcx
039452C6: 4839c8 cmp rax, rcx
039452C9: 75ef jne 0x39452ba
039452CB: b1ff mov cl, 0xff
039452CD: 41888eec000000 mov byte ptr [r14 + 0xec], cl
039452D4: 41c786f8000000c6efcaad mov dword ptr [r14 + 0xf8], 0xadcaefc6
039452DF: 4885c0 test rax, rax
039452E2: 0f8470070000 je 0x3945a58
039452E8: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
039452EF: 31c9 xor ecx, ecx
039452F1: 813c8ac6efcaad cmp dword ptr [rdx + rcx*4], 0xadcaefc6
039452F8: 740a je 0x3945304
039452FA: 48ffc1 inc rcx
039452FD: 4839c8 cmp rax, rcx
03945300: 75ef jne 0x39452f1
03945302: b1ff mov cl, 0xff
03945304: 41888ef4000000 mov byte ptr [r14 + 0xf4], cl
0394530B: 41c78600010000a6ab21a9 mov dword ptr [r14 + 0x100], 0xa921aba6
03945316: 4885c0 test rax, rax
03945319: 0f844c070000 je 0x3945a6b
0394531F: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03945326: 31c9 xor ecx, ecx
03945328: 813c8aa6ab21a9 cmp dword ptr [rdx + rcx*4], 0xa921aba6
0394532F: 740a je 0x394533b
03945331: 48ffc1 inc rcx
03945334: 4839c8 cmp rax, rcx
03945337: 75ef jne 0x3945328
03945339: b1ff mov cl, 0xff
0394533B: 41888efc000000 mov byte ptr [r14 + 0xfc], cl
03945342: 41c78608010000008bb426 mov dword ptr [r14 + 0x108], 0x26b48b00
0394534D: 4885c0 test rax, rax
03945350: 0f8428070000 je 0x3945a7e
03945356: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
0394535D: 31c9 xor ecx, ecx
0394535F: 813c8a008bb426 cmp dword ptr [rdx + rcx*4], 0x26b48b00
03945366: 740a je 0x3945372
03945368: 48ffc1 inc rcx
0394536B: 4839c8 cmp rax, rcx
0394536E: 75ef jne 0x394535f
03945370: b1ff mov cl, 0xff
03945372: 41888e04010000 mov byte ptr [r14 + 0x104], cl
03945379: 41c786100100006fd0d305 mov dword ptr [r14 + 0x110], 0x5d3d06f
03945384: 4885c0 test rax, rax
03945387: 0f8404070000 je 0x3945a91
0394538D: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03945394: 31c9 xor ecx, ecx
03945396: 813c8a6fd0d305 cmp dword ptr [rdx + rcx*4], 0x5d3d06f
0394539D: 740a je 0x39453a9
0394539F: 48ffc1 inc rcx
039453A2: 4839c8 cmp rax, rcx
039453A5: 75ef jne 0x3945396
039453A7: b1ff mov cl, 0xff
039453A9: 41888e0c010000 mov byte ptr [r14 + 0x10c], cl
039453B0: 41c78618010000a71e6805 mov dword ptr [r14 + 0x118], 0x5681ea7
039453BB: 4885c0 test rax, rax
039453BE: 0f84e0060000 je 0x3945aa4
039453C4: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
039453CB: 31c9 xor ecx, ecx
039453CD: 813c8aa71e6805 cmp dword ptr [rdx + rcx*4], 0x5681ea7
039453D4: 740a je 0x39453e0
039453D6: 48ffc1 inc rcx
039453D9: 4839c8 cmp rax, rcx
039453DC: 75ef jne 0x39453cd
039453DE: b1ff mov cl, 0xff
039453E0: 41888e14010000 mov byte ptr [r14 + 0x114], cl
039453E7: 41c7862001000049c57de8 mov dword ptr [r14 + 0x120], 0xe87dc549
039453F2: 4885c0 test rax, rax
039453F5: 0f84bc060000 je 0x3945ab7
039453FB: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03945402: 31c9 xor ecx, ecx
03945404: 813c8a49c57de8 cmp dword ptr [rdx + rcx*4], 0xe87dc549
0394540B: 740a je 0x3945417
0394540D: 48ffc1 inc rcx
03945410: 4839c8 cmp rax, rcx
03945413: 75ef jne 0x3945404
03945415: b1ff mov cl, 0xff
03945417: 41888e1c010000 mov byte ptr [r14 + 0x11c], cl
0394541E: 41c78660010000645deaf6 mov dword ptr [r14 + 0x160], 0xf6ea5d64
03945429: 4885c0 test rax, rax
0394542C: 0f8498060000 je 0x3945aca
03945432: 498b97800c0000 mov rdx, qword ptr [r15 + 0xc80]
03945439: 31c9 xor ecx, ecx
0394543B: 813c8a645deaf6 cmp dword ptr [rdx + rcx*4], 0xf6ea5d64
03945442: 740a je 0x394544e
03945444: 48ffc1 inc rcx
03945447: 4839c8 cmp rax, rcx
0394544A: 75ef jne 0x394543b
0394544C: b1ff mov cl, 0xff
0394544E: 41888e5c010000 mov byte ptr [r14 + 0x15c], cl
03945455: b1ff mov cl, 0xff
03945457: 41c7862801000083c93bb3 mov dword ptr [r14 + 0x128], 0xb33bc983
03945462: 4885c0 test rax, rax
03945465: 741e je 0x3945485
03945467: 498bb7800c0000 mov rsi, qword ptr [r15 + 0xc80]
0394546E: 31d2 xor edx, edx
03945470: 813c9683c93bb3 cmp dword ptr [rsi + rdx*4], 0xb33bc983
03945477: 740a je 0x3945483
03945479: 48ffc2 inc rdx
0394547C: 4839d0 cmp rax, rdx
0394547F: 75ef jne 0x3945470
03945481: eb02 jmp 0x3945485
03945483: 89d1 mov ecx, edx
03945485: 41888e24010000 mov byte ptr [r14 + 0x124], cl
0394548C: 41c78668010000144ff6e7 mov dword ptr [r14 + 0x168], 0xe7f64f14
03945497: 498b06 mov rax, qword ptr [r14]
0394549A: 0fb788f80c0000 movzx ecx, word ptr [rax + 0xcf8]
039454A1: 4885c9 test rcx, rcx
039454A4: 0f843a060000 je 0x3945ae4
039454AA: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
039454B1: 31d2 xor edx, edx
039454B3: 813c96144ff6e7 cmp dword ptr [rsi + rdx*4], 0xe7f64f14
039454BA: 740a je 0x39454c6
039454BC: 48ffc2 inc rdx
039454BF: 4839d1 cmp rcx, rdx
039454C2: 75ef jne 0x39454b3
039454C4: b2ff mov dl, 0xff
039454C6: 41889664010000 mov byte ptr [r14 + 0x164], dl
039454CD: 41c786300100003ddade83 mov dword ptr [r14 + 0x130], 0x83deda3d
039454D8: 4885c9 test rcx, rcx
039454DB: 0f8416060000 je 0x3945af7
039454E1: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
039454E8: 31d2 xor edx, edx
039454EA: 813c963ddade83 cmp dword ptr [rsi + rdx*4], 0x83deda3d
039454F1: 740a je 0x39454fd
039454F3: 48ffc2 inc rdx
039454F6: 4839d1 cmp rcx, rdx
039454F9: 75ef jne 0x39454ea
039454FB: b2ff mov dl, 0xff
039454FD: 4188962c010000 mov byte ptr [r14 + 0x12c], dl
03945504: 41c7867001000044d74011 mov dword ptr [r14 + 0x170], 0x1140d744
0394550F: 4885c9 test rcx, rcx
03945512: 0f84f2050000 je 0x3945b0a
03945518: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
0394551F: 31d2 xor edx, edx
03945521: 813c9644d74011 cmp dword ptr [rsi + rdx*4], 0x1140d744
03945528: 740a je 0x3945534
0394552A: 48ffc2 inc rdx
0394552D: 4839d1 cmp rcx, rdx
03945530: 75ef jne 0x3945521
03945532: b2ff mov dl, 0xff
03945534: 4188966c010000 mov byte ptr [r14 + 0x16c], dl
0394553B: 41c78638010000218287c5 mov dword ptr [r14 + 0x138], 0xc5878221
03945546: 4885c9 test rcx, rcx
03945549: 0f84ce050000 je 0x3945b1d
0394554F: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
03945556: 31d2 xor edx, edx
03945558: 813c96218287c5 cmp dword ptr [rsi + rdx*4], 0xc5878221
0394555F: 740a je 0x394556b
03945561: 48ffc2 inc rdx
03945564: 4839d1 cmp rcx, rdx
03945567: 75ef jne 0x3945558
03945569: b2ff mov dl, 0xff
0394556B: 41889634010000 mov byte ptr [r14 + 0x134], dl
03945572: 41c78678010000bf77f0ea mov dword ptr [r14 + 0x178], 0xeaf077bf
0394557D: 4885c9 test rcx, rcx
03945580: 0f84aa050000 je 0x3945b30
03945586: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
0394558D: 31d2 xor edx, edx
0394558F: 813c96bf77f0ea cmp dword ptr [rsi + rdx*4], 0xeaf077bf
03945596: 740a je 0x39455a2
03945598: 48ffc2 inc rdx
0394559B: 4839d1 cmp rcx, rdx
0394559E: 75ef jne 0x394558f
039455A0: b2ff mov dl, 0xff
039455A2: 41889674010000 mov byte ptr [r14 + 0x174], dl
039455A9: 41c7864001000008920a2d mov dword ptr [r14 + 0x140], 0x2d0a9208
039455B4: 4885c9 test rcx, rcx
039455B7: 0f8486050000 je 0x3945b43
039455BD: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
039455C4: 31d2 xor edx, edx
039455C6: 813c9608920a2d cmp dword ptr [rsi + rdx*4], 0x2d0a9208
039455CD: 740a je 0x39455d9
039455CF: 48ffc2 inc rdx
039455D2: 4839d1 cmp rcx, rdx
039455D5: 75ef jne 0x39455c6
039455D7: b2ff mov dl, 0xff
039455D9: 4188963c010000 mov byte ptr [r14 + 0x13c], dl
039455E0: 41c786480100005ba4f93f mov dword ptr [r14 + 0x148], 0x3ff9a45b
039455EB: 4885c9 test rcx, rcx
039455EE: 0f8462050000 je 0x3945b56
039455F4: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
039455FB: 31d2 xor edx, edx
039455FD: 813c965ba4f93f cmp dword ptr [rsi + rdx*4], 0x3ff9a45b
03945604: 740a je 0x3945610
03945606: 48ffc2 inc rdx
03945609: 4839d1 cmp rcx, rdx
0394560C: 75ef jne 0x39455fd
0394560E: b2ff mov dl, 0xff
03945610: 41889644010000 mov byte ptr [r14 + 0x144], dl
03945617: 41c786500100006a7ea33c mov dword ptr [r14 + 0x150], 0x3ca37e6a
03945622: 4885c9 test rcx, rcx
03945625: 0f843e050000 je 0x3945b69
0394562B: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
03945632: 31d2 xor edx, edx
03945634: 813c966a7ea33c cmp dword ptr [rsi + rdx*4], 0x3ca37e6a
0394563B: 740a je 0x3945647
0394563D: 48ffc2 inc rdx
03945640: 4839d1 cmp rcx, rdx
03945643: 75ef jne 0x3945634
03945645: b2ff mov dl, 0xff
03945647: 4188964c010000 mov byte ptr [r14 + 0x14c], dl
0394564E: 41c786580100002da54fc3 mov dword ptr [r14 + 0x158], 0xc34fa52d
03945659: 4885c9 test rcx, rcx
0394565C: 0f841a050000 je 0x3945b7c
03945662: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
03945669: 31d2 xor edx, edx
0394566B: 813c962da54fc3 cmp dword ptr [rsi + rdx*4], 0xc34fa52d
03945672: 740a je 0x394567e
03945674: 48ffc2 inc rdx
03945677: 4839d1 cmp rcx, rdx
0394567A: 75ef jne 0x394566b
0394567C: b2ff mov dl, 0xff
0394567E: 41889654010000 mov byte ptr [r14 + 0x154], dl
03945685: 41c74628a11fd49d mov dword ptr [r14 + 0x28], 0x9dd41fa1
0394568D: 4885c9 test rcx, rcx
03945690: 0f84f6040000 je 0x3945b8c
03945696: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
0394569D: 31d2 xor edx, edx
0394569F: 813c96a11fd49d cmp dword ptr [rsi + rdx*4], 0x9dd41fa1
039456A6: 740a je 0x39456b2
039456A8: 48ffc2 inc rdx
039456AB: 4839d1 cmp rcx, rdx
039456AE: 75ef jne 0x394569f
039456B0: b2ff mov dl, 0xff
039456B2: 41885624 mov byte ptr [r14 + 0x24], dl
039456B6: b2ff mov dl, 0xff
039456B8: 41c7868001000052d6ad07 mov dword ptr [r14 + 0x180], 0x7add652
039456C3: 4885c9 test rcx, rcx
039456C6: 741e je 0x39456e6
039456C8: 488bb8800c0000 mov rdi, qword ptr [rax + 0xc80]
039456CF: 31f6 xor esi, esi
039456D1: 813cb752d6ad07 cmp dword ptr [rdi + rsi*4], 0x7add652
039456D8: 740a je 0x39456e4
039456DA: 48ffc6 inc rsi
039456DD: 4839f1 cmp rcx, rsi
039456E0: 75ef jne 0x39456d1
039456E2: eb02 jmp 0x39456e6
039456E4: 89f2 mov edx, esi
039456E6: 4188967c010000 mov byte ptr [r14 + 0x17c], dl
039456ED: 41c7463000000000 mov dword ptr [r14 + 0x30], 0
039456F5: 41c6462cff mov byte ptr [r14 + 0x2c], 0xff
039456FA: 41c786880100006d444f0c mov dword ptr [r14 + 0x188], 0xc4f446d
03945705: 0fb788f80c0000 movzx ecx, word ptr [rax + 0xcf8]
0394570C: 4885c9 test rcx, rcx
0394570F: 0f848e040000 je 0x3945ba3
03945715: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
0394571C: 31d2 xor edx, edx
0394571E: 813c966d444f0c cmp dword ptr [rsi + rdx*4], 0xc4f446d
03945725: 740a je 0x3945731
03945727: 48ffc2 inc rdx
0394572A: 4839d1 cmp rcx, rdx
0394572D: 75ef jne 0x394571e
0394572F: b2ff mov dl, 0xff
03945731: 41889684010000 mov byte ptr [r14 + 0x184], dl
03945738: 41c786900100004fa5cace mov dword ptr [r14 + 0x190], 0xcecaa54f
03945743: 4885c9 test rcx, rcx
03945746: 0f846a040000 je 0x3945bb6
0394574C: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
03945753: 31d2 xor edx, edx
03945755: 813c964fa5cace cmp dword ptr [rsi + rdx*4], 0xcecaa54f
0394575C: 740a je 0x3945768
0394575E: 48ffc2 inc rdx
03945761: 4839d1 cmp rcx, rdx
03945764: 75ef jne 0x3945755
03945766: b2ff mov dl, 0xff
03945768: 4188968c010000 mov byte ptr [r14 + 0x18c], dl
0394576F: 41c78698010000a7e11e90 mov dword ptr [r14 + 0x198], 0x901ee1a7
0394577A: 4885c9 test rcx, rcx
0394577D: 0f8446040000 je 0x3945bc9
03945783: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
0394578A: 31d2 xor edx, edx
0394578C: 813c96a7e11e90 cmp dword ptr [rsi + rdx*4], 0x901ee1a7
03945793: 740a je 0x394579f
03945795: 48ffc2 inc rdx
03945798: 4839d1 cmp rcx, rdx
0394579B: 75ef jne 0x394578c
0394579D: b2ff mov dl, 0xff
0394579F: 41889694010000 mov byte ptr [r14 + 0x194], dl
039457A6: b2ff mov dl, 0xff
039457A8: 41c786a00100004cc4da17 mov dword ptr [r14 + 0x1a0], 0x17dac44c
039457B3: 4885c9 test rcx, rcx
039457B6: 741e je 0x39457d6
039457B8: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
039457BF: 31c0 xor eax, eax
039457C1: 813c864cc4da17 cmp dword ptr [rsi + rax*4], 0x17dac44c
039457C8: 740a je 0x39457d4
039457CA: 48ffc0 inc rax
039457CD: 4839c1 cmp rcx, rax
039457D0: 75ef jne 0x39457c1
039457D2: eb02 jmp 0x39457d6
039457D4: 89c2 mov edx, eax
039457D6: 4188969c010000 mov byte ptr [r14 + 0x19c], dl
039457DD: 498b86d0010000 mov rax, qword ptr [r14 + 0x1d0]
039457E4: 4885c0 test rax, rax
039457E7: 0f84fd030000 je 0x3945bea
039457ED: 4c8d7b10 lea r15, [rbx + 0x10]
039457F1: c5f857c0 vxorps xmm0, xmm0, xmm0
039457F5: 4531ed xor r13d, r13d
039457F8: c4c178114710 vmovups xmmword ptr [r15 + 0x10], xmm0
039457FE: 4d896f1d mov qword ptr [r15 + 0x1d], r13
03945802: 4963be9c020000 movsxd rdi, dword ptr [r14 + 0x29c]
03945809: 4889f9 mov rcx, rdi
0394580C: 48c1e103 shl rcx, 3
03945810: 49894f08 mov qword ptr [r15 + 8], rcx
03945814: 498907 mov qword ptr [r15], rax
03945817: 4883ec08 sub rsp, 8
0394581B: 41bc2d000000 mov r12d, 0x2d
03945821: be08000000 mov esi, 8
03945826: 31d2 xor edx, edx
03945828: 4c89f9 mov rcx, r15
0394582B: 41b808000000 mov r8d, 8
03945831: 4531c9 xor r9d, r9d
03945834: 4155 push r13
03945836: 4155 push r13
03945838: 4154 push r12
0394583A: e85141b8fd call 0x14c9990
0394583F: 4883c420 add rsp, 0x20
03945843: 498d8ed8010000 lea rcx, [r14 + 0x1d8]
0394584A: 498986c0010000 mov qword ptr [r14 + 0x1c0], rax
03945851: 49c74708c4000000 mov qword ptr [r15 + 8], 0xc4
03945859: 49890f mov qword ptr [r15], rcx
0394585C: 4883ec08 sub rsp, 8
03945860: bf31000000 mov edi, 0x31
03945865: be04000000 mov esi, 4
0394586A: 31d2 xor edx, edx
0394586C: 4c89f9 mov rcx, r15
0394586F: 41b808000000 mov r8d, 8
03945875: 4531c9 xor r9d, r9d
03945878: 4155 push r13
0394587A: 4155 push r13
0394587C: 4154 push r12
0394587E: e80d41b8fd call 0x14c9990
03945883: 4883c420 add rsp, 0x20
03945887: 4c8b251a47aa06 mov r12, qword ptr [rip + 0x6aa471a]
0394588E: 498986c8010000 mov qword ptr [r14 + 0x1c8], rax
03945895: 498b0424 mov rax, qword ptr [r12]
03945899: 483b4340 cmp rax, qword ptr [rbx + 0x40]
0394589D: 0f8540030000 jne 0x3945be3
039458A3: 488d65d8 lea rsp, [rbp - 0x28]
039458A7: 5b pop rbx
039458A8: 415c pop r12
039458AA: 415d pop r13
039458AC: 415e pop r14
039458AE: 415f pop r15
039458B0: 5d pop rbp
039458B1: c3 ret
039458B2: 41c64614ff mov byte ptr [r14 + 0x14], 0xff
039458B7: 41c746489833e29a mov dword ptr [r14 + 0x48], 0x9ae23398
039458BF: 41c64644ff mov byte ptr [r14 + 0x44], 0xff
039458C4: 41c7465049bfc212 mov dword ptr [r14 + 0x50], 0x12c2bf49
039458CC: 41c6464cff mov byte ptr [r14 + 0x4c], 0xff
039458D1: 41c74658ce4be011 mov dword ptr [r14 + 0x58], 0x11e04bce
039458D9: 41c64654ff mov byte ptr [r14 + 0x54], 0xff
039458DE: 41c74660c41d5466 mov dword ptr [r14 + 0x60], 0x66541dc4
039458E6: 41c6465cff mov byte ptr [r14 + 0x5c], 0xff
039458EB: 41c74620353bf625 mov dword ptr [r14 + 0x20], 0x25f63b35
039458F3: 41c6461cff mov byte ptr [r14 + 0x1c], 0xff
039458F8: 41c74668dae51bda mov dword ptr [r14 + 0x68], 0xda1be5da
03945900: b1ff mov cl, 0xff
03945902: e9baf5ffff jmp 0x3944ec1
03945907: 41c64634ff mov byte ptr [r14 + 0x34], 0xff
0394590C: 41c74640b8911a74 mov dword ptr [r14 + 0x40], 0x741a91b8
03945914: 41c6463cff mov byte ptr [r14 + 0x3c], 0xff
03945919: 41c7467003c9ea2c mov dword ptr [r14 + 0x70], 0x2ceac903
03945921: 41c6466cff mov byte ptr [r14 + 0x6c], 0xff
03945926: 41c74678fa2b7c1d mov dword ptr [r14 + 0x78], 0x1d7c2bfa
0394592E: 41c64674ff mov byte ptr [r14 + 0x74], 0xff
03945933: 41c78680000000f715ac7c mov dword ptr [r14 + 0x80], 0x7cac15f7
0394593E: 41c6467cff mov byte ptr [r14 + 0x7c], 0xff
03945943: 41c78688000000ed0d0882 mov dword ptr [r14 + 0x88], 0x82080ded
0394594E: 41c68684000000ff mov byte ptr [r14 + 0x84], 0xff
03945956: 41c7869000000075180df8 mov dword ptr [r14 + 0x90], 0xf80d1875
03945961: 41c6868c000000ff mov byte ptr [r14 + 0x8c], 0xff
03945969: 41c78698000000671f7581 mov dword ptr [r14 + 0x98], 0x81751f67
03945974: 41c68694000000ff mov byte ptr [r14 + 0x94], 0xff
0394597C: 41c786a0000000623cb2ee mov dword ptr [r14 + 0xa0], 0xeeb23c62
03945987: 41c6869c000000ff mov byte ptr [r14 + 0x9c], 0xff
0394598F: 41c786a8000000c3931b41 mov dword ptr [r14 + 0xa8], 0x411b93c3
0394599A: 41c686a4000000ff mov byte ptr [r14 + 0xa4], 0xff
039459A2: 41c786b00000001d22d2c4 mov dword ptr [r14 + 0xb0], 0xc4d2221d
039459AD: 41c686ac000000ff mov byte ptr [r14 + 0xac], 0xff
039459B5: 41c786b8000000341a0809 mov dword ptr [r14 + 0xb8], 0x9081a34
039459C0: 41c686b4000000ff mov byte ptr [r14 + 0xb4], 0xff
039459C8: 41c786c0000000b49e220c mov dword ptr [r14 + 0xc0], 0xc229eb4
039459D3: 41c686bc000000ff mov byte ptr [r14 + 0xbc], 0xff
039459DB: 41c786c8000000c46874d4 mov dword ptr [r14 + 0xc8], 0xd47468c4
039459E6: 41c686c4000000ff mov byte ptr [r14 + 0xc4], 0xff
039459EE: 41c786d00000001c63e39d mov dword ptr [r14 + 0xd0], 0x9de3631c
039459F9: 41c686cc000000ff mov byte ptr [r14 + 0xcc], 0xff
03945A01: 41c786d80000004282b26b mov dword ptr [r14 + 0xd8], 0x6bb28242
03945A0C: 41c686d4000000ff mov byte ptr [r14 + 0xd4], 0xff
03945A14: 41c786e0000000a0a88d19 mov dword ptr [r14 + 0xe0], 0x198da8a0
03945A1F: 41c686dc000000ff mov byte ptr [r14 + 0xdc], 0xff
03945A27: 41c786e800000006bef9c5 mov dword ptr [r14 + 0xe8], 0xc5f9be06
03945A32: 41c686e4000000ff mov byte ptr [r14 + 0xe4], 0xff
03945A3A: 41c786f00000008791aac2 mov dword ptr [r14 + 0xf0], 0xc2aa9187
03945A45: 41c686ec000000ff mov byte ptr [r14 + 0xec], 0xff
03945A4D: 41c786f8000000c6efcaad mov dword ptr [r14 + 0xf8], 0xadcaefc6
03945A58: 41c686f4000000ff mov byte ptr [r14 + 0xf4], 0xff
03945A60: 41c78600010000a6ab21a9 mov dword ptr [r14 + 0x100], 0xa921aba6
03945A6B: 41c686fc000000ff mov byte ptr [r14 + 0xfc], 0xff
03945A73: 41c78608010000008bb426 mov dword ptr [r14 + 0x108], 0x26b48b00
03945A7E: 41c68604010000ff mov byte ptr [r14 + 0x104], 0xff
03945A86: 41c786100100006fd0d305 mov dword ptr [r14 + 0x110], 0x5d3d06f
03945A91: 41c6860c010000ff mov byte ptr [r14 + 0x10c], 0xff
03945A99: 41c78618010000a71e6805 mov dword ptr [r14 + 0x118], 0x5681ea7
03945AA4: 41c68614010000ff mov byte ptr [r14 + 0x114], 0xff
03945AAC: 41c7862001000049c57de8 mov dword ptr [r14 + 0x120], 0xe87dc549
03945AB7: 41c6861c010000ff mov byte ptr [r14 + 0x11c], 0xff
03945ABF: 41c78660010000645deaf6 mov dword ptr [r14 + 0x160], 0xf6ea5d64
03945ACA: 41c6865c010000ff mov byte ptr [r14 + 0x15c], 0xff
03945AD2: 41c7862801000083c93bb3 mov dword ptr [r14 + 0x128], 0xb33bc983
03945ADD: b1ff mov cl, 0xff
03945ADF: e9a1f9ffff jmp 0x3945485
03945AE4: 41c68664010000ff mov byte ptr [r14 + 0x164], 0xff
03945AEC: 41c786300100003ddade83 mov dword ptr [r14 + 0x130], 0x83deda3d
03945AF7: 41c6862c010000ff mov byte ptr [r14 + 0x12c], 0xff
03945AFF: 41c7867001000044d74011 mov dword ptr [r14 + 0x170], 0x1140d744
03945B0A: 41c6866c010000ff mov byte ptr [r14 + 0x16c], 0xff
03945B12: 41c78638010000218287c5 mov dword ptr [r14 + 0x138], 0xc5878221
03945B1D: 41c68634010000ff mov byte ptr [r14 + 0x134], 0xff
03945B25: 41c78678010000bf77f0ea mov dword ptr [r14 + 0x178], 0xeaf077bf
03945B30: 41c68674010000ff mov byte ptr [r14 + 0x174], 0xff
03945B38: 41c7864001000008920a2d mov dword ptr [r14 + 0x140], 0x2d0a9208
03945B43: 41c6863c010000ff mov byte ptr [r14 + 0x13c], 0xff
03945B4B: 41c786480100005ba4f93f mov dword ptr [r14 + 0x148], 0x3ff9a45b
03945B56: 41c68644010000ff mov byte ptr [r14 + 0x144], 0xff
03945B5E: 41c786500100006a7ea33c mov dword ptr [r14 + 0x150], 0x3ca37e6a
03945B69: 41c6864c010000ff mov byte ptr [r14 + 0x14c], 0xff
03945B71: 41c786580100002da54fc3 mov dword ptr [r14 + 0x158], 0xc34fa52d
03945B7C: 41c68654010000ff mov byte ptr [r14 + 0x154], 0xff
03945B84: 41c74628a11fd49d mov dword ptr [r14 + 0x28], 0x9dd41fa1
03945B8C: 41c64624ff mov byte ptr [r14 + 0x24], 0xff
03945B91: 41c7868001000052d6ad07 mov dword ptr [r14 + 0x180], 0x7add652
03945B9C: b2ff mov dl, 0xff
03945B9E: e943fbffff jmp 0x39456e6
03945BA3: 41c68684010000ff mov byte ptr [r14 + 0x184], 0xff
03945BAB: 41c786900100004fa5cace mov dword ptr [r14 + 0x190], 0xcecaa54f
03945BB6: 41c6868c010000ff mov byte ptr [r14 + 0x18c], 0xff
03945BBE: 41c78698010000a7e11e90 mov dword ptr [r14 + 0x198], 0x901ee1a7
03945BC9: 41c68694010000ff mov byte ptr [r14 + 0x194], 0xff
03945BD1: 41c786a00100004cc4da17 mov dword ptr [r14 + 0x1a0], 0x17dac44c
03945BDC: b2ff mov dl, 0xff
03945BDE: e9f3fbffff jmp 0x39457d6
03945BE3: e8182e6205 call 0x8f68a00
03945BE8: 0f0b ud2
03945BEA: 4889e0 mov rax, rsp
03945BED: 4883c0e0 add rax, -0x20
03945BF1: 4883e0e0 and rax, 0xffffffffffffffe0
03945BF5: 4889c4 mov rsp, rax
03945BF8: 4c8d7b10 lea r15, [rbx + 0x10]
03945BFC: 4531ed xor r13d, r13d
03945BFF: c5f857c0 vxorps xmm0, xmm0, xmm0
03945C03: 4d896f1d mov qword ptr [r15 + 0x1d], r13
03945C07: c4c178114710 vmovups xmmword ptr [r15 + 0x10], xmm0
03945C0D: 498907 mov qword ptr [r15], rax
03945C10: 49c7470820000000 mov qword ptr [r15 + 8], 0x20
03945C18: 4883ec08 sub rsp, 8
03945C1C: 41bc2d000000 mov r12d, 0x2d
03945C22: bf01000000 mov edi, 1
03945C27: be20000000 mov esi, 0x20
03945C2C: ba01000000 mov edx, 1
03945C31: 4c89f9 mov rcx, r15
03945C34: 41b808000000 mov r8d, 8
03945C3A: 4531c9 xor r9d, r9d
03945C3D: 4155 push r13
03945C3F: 4155 push r13
03945C41: 4154 push r12
03945C43: e8483db8fd call 0x14c9990
03945C48: 4883c420 add rsp, 0x20
03945C4C: 498986c0010000 mov qword ptr [r14 + 0x1c0], rax
03945C53: 4883ec08 sub rsp, 8
03945C57: bf01000000 mov edi, 1
03945C5C: be20000000 mov esi, 0x20
03945C61: ba01000000 mov edx, 1
03945C66: e901fcffff jmp 0x394586c
