# ELF SHA256 8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a
038587E8: 0fb73539af6a08                   movzx esi, word ptr [rip + 0x86aaf39]
038587EF: 4885f6                           test rsi, rsi
038587F2: 7445                             je 0x3858839
038587F4: 64488b042500000000               mov rax, qword ptr fs:[0]
038587FD: 4189f6                           mov r14d, esi
03858800: 488d9424c0140000                 lea rdx, [rsp + 0x14c0]
03858808: b9f0000000                       mov ecx, 0xf0
0385880D: 41c1ee02                         shr r14d, 2
03858811: 488b98d8ffffff                   mov rbx, qword ptr [rax - 0x28]
03858818: 4889df                           mov rdi, rbx
0385881B: e8007d83fc                       call 0x90520
03858820: 4889df                           mov rdi, rbx
03858823: 4c89f6                           mov rsi, r14
03858826: 4889c2                           mov rdx, rax
03858829: e8a2800dfd                       call 0x9308d0
0385882E: 6642c78473807000000000           mov word ptr [rbx + r14*2 + 0x7080], 0
03858839: 4863057cb26a08                   movsxd rax, dword ptr [rip + 0x86ab27c]
03858840: 41bf01000000                     mov r15d, 1
03858846: 4929c7                           sub r15, rax
03858849: 48833d6f14b90600                 cmp qword ptr [rip + 0x6b9146f], 0
03858851: 7405                             je 0x3858858
03858853: e8a8777afc                       call 0
03858858: 4c8d25c9ae6a08                   lea r12, [rip + 0x86aaec9]
0385885F: 4b8b44fc48                       mov rax, qword ptr [r12 + r15*8 + 0x48]
03858864: 488b5008                         mov rdx, qword ptr [rax + 8]
03858868: 4885d2                           test rdx, rdx
0385886B: 7444                             je 0x38588b1
0385886D: 0fb74a12                         movzx ecx, word ptr [rdx + 0x12]
03858871: ffc9                             dec ecx
03858873: 663b0dd633f60a                   cmp cx, word ptr [rip + 0xaf633d6]
0385887A: 7335                             jae 0x38588b1
0385887C: 64488b0c2500000000               mov rcx, qword ptr fs:[0]
03858885: 8b7012                           mov esi, dword ptr [rax + 0x12]
03858888: 41b885000000                     mov r8d, 0x85
0385888E: 488bb9d8ffffff                   mov rdi, qword ptr [rcx - 0x28]
03858895: 0fb74816                         movzx ecx, word ptr [rax + 0x16]
03858899: 48c1e120                         shl rcx, 0x20
0385889D: c6872421010001                   mov byte ptr [rdi + 0x12124], 1
038588A4: 4809f1                           or rcx, rsi
038588A7: be01000000                       mov esi, 1
038588AC: e8df6f9efc                       call 0x23f890
038588B1: 48833d0714b90600                 cmp qword ptr [rip + 0x6b91407], 0
038588B9: 7405                             je 0x38588c0
038588BB: e840777afc                       call 0
038588C0: 64488b042500000000               mov rax, qword ptr fs:[0]
038588C9: 488b98d8ffffff                   mov rbx, qword ptr [rax - 0x28]
038588D0: 0fb705fdae6a08                   movzx eax, word ptr [rip + 0x86aaefd]
038588D7: 4885c0                           test rax, rax
038588DA: 742c                             je 0x3858908
038588DC: 4b8b4cfc48                       mov rcx, qword ptr [r12 + r15*8 + 0x48]
038588E1: 89c2                             mov edx, eax
038588E3: c1ea02                           shr edx, 2
038588E6: 48398cd3c0390000                 cmp qword ptr [rbx + rdx*8 + 0x39c0], rcx
038588EE: 7418                             je 0x3858908
038588F0: 48898cd3c0390000                 mov qword ptr [rbx + rdx*8 + 0x39c0], rcx
038588F8: 2403                             and al, 3
038588FA: b910000000                       mov ecx, 0x10
038588FF: c4e2f9f7c1                       shlx rax, rcx, rax
03858904: 48094320                         or qword ptr [rbx + 0x20], rax
03858908: 48833db013b90600                 cmp qword ptr [rip + 0x6b913b0], 0
03858910: 4c8b35a1ae6a08                   mov r14, qword ptr [rip + 0x86aaea1]
