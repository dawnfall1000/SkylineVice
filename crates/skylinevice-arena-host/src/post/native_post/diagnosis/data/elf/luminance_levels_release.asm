03865B70: 55 push rbp
03865B71: 4889e5 mov rbp, rsp
03865B74: 4157 push r15
03865B76: 4156 push r14
03865B78: 4155 push r13
03865B7A: 4154 push r12
03865B7C: 53 push rbx
03865B7D: 50 push rax
03865B7E: 833d23df690800 cmp dword ptr [rip + 0x869df23], 0
03865B85: 7f43 jg 0x3865bca
03865B87: 833d1edf690800 cmp dword ptr [rip + 0x869df1e], 0
03865B8E: 0f8fcf000000 jg 0x3865c63
03865B94: 833d15df690800 cmp dword ptr [rip + 0x869df15], 0
03865B9B: 0f8f5b010000 jg 0x3865cfc
03865BA1: 833d0cdf690800 cmp dword ptr [rip + 0x869df0c], 0
03865BA8: 0f8fe7010000 jg 0x3865d95
03865BAE: 4883c408 add rsp, 8
03865BB2: 4084ff test dil, dil
03865BB5: 0f8473020000 je 0x3865e2e
03865BBB: 5b pop rbx
03865BBC: 415c pop r12
03865BBE: 415d pop r13
03865BC0: 415e pop r14
03865BC2: 415f pop r15
03865BC4: 5d pop rbp
03865BC5: e976020000 jmp 0x3865e40
03865BCA: 4c8d3d57db6908 lea r15, [rip + 0x869db57]
03865BD1: 4531f6 xor r14d, r14d
03865BD4: 4531e4 xor r12d, r12d
03865BD7: 4189fd mov r13d, edi
03865BDA: 4b8b9ce7d0000000 mov rbx, qword ptr [r15 + r12*8 + 0xd0]
03865BE2: 4b8bbce770010000 mov rdi, qword ptr [r15 + r12*8 + 0x170]
03865BEA: 4885ff test rdi, rdi
03865BED: 7405 je 0x3865bf4
03865BEF: e80c4336fe call 0x1bc9f00
03865BF4: 4885db test rbx, rbx
03865BF7: 7408 je 0x3865c01
03865BF9: 4889df mov rdi, rbx
03865BFC: e84f911600 call 0x39ced50
03865C01: 4f89b4e770010000 mov qword ptr [r15 + r12*8 + 0x170], r14
03865C09: 4f89b4e7d0000000 mov qword ptr [r15 + r12*8 + 0xd0], r14
03865C11: 4b8b9ce710020000 mov rbx, qword ptr [r15 + r12*8 + 0x210]
03865C19: 4b8bbce7b0020000 mov rdi, qword ptr [r15 + r12*8 + 0x2b0]
03865C21: 4885ff test rdi, rdi
03865C24: 7405 je 0x3865c2b
03865C26: e8d54236fe call 0x1bc9f00
03865C2B: 4885db test rbx, rbx
03865C2E: 7408 je 0x3865c38
03865C30: 4889df mov rdi, rbx
03865C33: e818911600 call 0x39ced50
03865C38: 4f89b4e7b0020000 mov qword ptr [r15 + r12*8 + 0x2b0], r14
03865C40: 4f89b4e710020000 mov qword ptr [r15 + r12*8 + 0x210], r14
03865C48: 49ffc4 inc r12
03865C4B: 4489ef mov edi, r13d
03865C4E: 48630553de6908 movsxd rax, dword ptr [rip + 0x869de53]
03865C55: 4939c4 cmp r12, rax
03865C58: 0f8c79ffffff jl 0x3865bd7
03865C5E: e924ffffff jmp 0x3865b87
03865C63: 4c8d3dbeda6908 lea r15, [rip + 0x869dabe]
03865C6A: 4531f6 xor r14d, r14d
03865C6D: 4531e4 xor r12d, r12d
03865C70: 4189fd mov r13d, edi
03865C73: 4b8b9ce7f8000000 mov rbx, qword ptr [r15 + r12*8 + 0xf8]
03865C7B: 4b8bbce798010000 mov rdi, qword ptr [r15 + r12*8 + 0x198]
03865C83: 4885ff test rdi, rdi
03865C86: 7405 je 0x3865c8d
03865C88: e8734236fe call 0x1bc9f00
03865C8D: 4885db test rbx, rbx
03865C90: 7408 je 0x3865c9a
03865C92: 4889df mov rdi, rbx
03865C95: e8b6901600 call 0x39ced50
03865C9A: 4f89b4e798010000 mov qword ptr [r15 + r12*8 + 0x198], r14
03865CA2: 4f89b4e7f8000000 mov qword ptr [r15 + r12*8 + 0xf8], r14
03865CAA: 4b8b9ce738020000 mov rbx, qword ptr [r15 + r12*8 + 0x238]
03865CB2: 4b8bbce7d8020000 mov rdi, qword ptr [r15 + r12*8 + 0x2d8]
03865CBA: 4885ff test rdi, rdi
03865CBD: 7405 je 0x3865cc4
03865CBF: e83c4236fe call 0x1bc9f00
03865CC4: 4885db test rbx, rbx
03865CC7: 7408 je 0x3865cd1
03865CC9: 4889df mov rdi, rbx
03865CCC: e87f901600 call 0x39ced50
03865CD1: 4f89b4e7d8020000 mov qword ptr [r15 + r12*8 + 0x2d8], r14
03865CD9: 4f89b4e738020000 mov qword ptr [r15 + r12*8 + 0x238], r14
03865CE1: 49ffc4 inc r12
03865CE4: 4489ef mov edi, r13d
03865CE7: 486305bedd6908 movsxd rax, dword ptr [rip + 0x869ddbe]
03865CEE: 4939c4 cmp r12, rax
03865CF1: 0f8c79ffffff jl 0x3865c70
03865CF7: e998feffff jmp 0x3865b94
03865CFC: 4c8d3d25da6908 lea r15, [rip + 0x869da25]
03865D03: 4531f6 xor r14d, r14d
03865D06: 4531e4 xor r12d, r12d
03865D09: 4189fd mov r13d, edi
03865D0C: 4b8b9ce720010000 mov rbx, qword ptr [r15 + r12*8 + 0x120]
03865D14: 4b8bbce7c0010000 mov rdi, qword ptr [r15 + r12*8 + 0x1c0]
03865D1C: 4885ff test rdi, rdi
03865D1F: 7405 je 0x3865d26
03865D21: e8da4136fe call 0x1bc9f00
03865D26: 4885db test rbx, rbx
03865D29: 7408 je 0x3865d33
03865D2B: 4889df mov rdi, rbx
03865D2E: e81d901600 call 0x39ced50
03865D33: 4f89b4e7c0010000 mov qword ptr [r15 + r12*8 + 0x1c0], r14
03865D3B: 4f89b4e720010000 mov qword ptr [r15 + r12*8 + 0x120], r14
03865D43: 4b8b9ce760020000 mov rbx, qword ptr [r15 + r12*8 + 0x260]
03865D4B: 4b8bbce700030000 mov rdi, qword ptr [r15 + r12*8 + 0x300]
03865D53: 4885ff test rdi, rdi
03865D56: 7405 je 0x3865d5d
03865D58: e8a34136fe call 0x1bc9f00
03865D5D: 4885db test rbx, rbx
03865D60: 7408 je 0x3865d6a
03865D62: 4889df mov rdi, rbx
03865D65: e8e68f1600 call 0x39ced50
03865D6A: 4f89b4e700030000 mov qword ptr [r15 + r12*8 + 0x300], r14
03865D72: 4f89b4e760020000 mov qword ptr [r15 + r12*8 + 0x260], r14
03865D7A: 49ffc4 inc r12
03865D7D: 4489ef mov edi, r13d
03865D80: 48630529dd6908 movsxd rax, dword ptr [rip + 0x869dd29]
03865D87: 4939c4 cmp r12, rax
03865D8A: 0f8c79ffffff jl 0x3865d09
03865D90: e90cfeffff jmp 0x3865ba1
03865D95: 4c8d3d8cd96908 lea r15, [rip + 0x869d98c]
03865D9C: 4531f6 xor r14d, r14d
03865D9F: 4531e4 xor r12d, r12d
03865DA2: 4189fd mov r13d, edi
03865DA5: 4b8b9ce748010000 mov rbx, qword ptr [r15 + r12*8 + 0x148]
03865DAD: 4b8bbce7e8010000 mov rdi, qword ptr [r15 + r12*8 + 0x1e8]
03865DB5: 4885ff test rdi, rdi
03865DB8: 7405 je 0x3865dbf
03865DBA: e8414136fe call 0x1bc9f00
03865DBF: 4885db test rbx, rbx
03865DC2: 7408 je 0x3865dcc
03865DC4: 4889df mov rdi, rbx
03865DC7: e8848f1600 call 0x39ced50
03865DCC: 4f89b4e7e8010000 mov qword ptr [r15 + r12*8 + 0x1e8], r14
03865DD4: 4f89b4e748010000 mov qword ptr [r15 + r12*8 + 0x148], r14
03865DDC: 4b8b9ce788020000 mov rbx, qword ptr [r15 + r12*8 + 0x288]
03865DE4: 4b8bbce728030000 mov rdi, qword ptr [r15 + r12*8 + 0x328]
03865DEC: 4885ff test rdi, rdi
03865DEF: 7405 je 0x3865df6
03865DF1: e80a4136fe call 0x1bc9f00
03865DF6: 4885db test rbx, rbx
03865DF9: 7408 je 0x3865e03
03865DFB: 4889df mov rdi, rbx
03865DFE: e84d8f1600 call 0x39ced50
03865E03: 4f89b4e728030000 mov qword ptr [r15 + r12*8 + 0x328], r14
03865E0B: 4f89b4e788020000 mov qword ptr [r15 + r12*8 + 0x288], r14
03865E13: 49ffc4 inc r12
03865E16: 4489ef mov edi, r13d
03865E19: 48630594dc6908 movsxd rax, dword ptr [rip + 0x869dc94]
03865E20: 4939c4 cmp r12, rax
03865E23: 0f8c79ffffff jl 0x3865da2
03865E29: e980fdffff jmp 0x3865bae
03865E2E: 5b pop rbx
03865E2F: 415c pop r12
03865E31: 415d pop r13
03865E33: 415e pop r14
03865E35: 415f pop r15
03865E37: 5d pop rbp
03865E38: c3 ret
