# ELF SHA256 8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a
03856A39: 0fb735e8cc6a08                   movzx esi, word ptr [rip + 0x86acce8]
03856A40: 4885f6                           test rsi, rsi
03856A43: 7445                             je 0x3856a8a
03856A45: 64488b042500000000               mov rax, qword ptr fs:[0]
03856A4E: 4189f6                           mov r14d, esi
03856A51: 488d9424c0140000                 lea rdx, [rsp + 0x14c0]
03856A59: b9f0000000                       mov ecx, 0xf0
03856A5E: 41c1ee02                         shr r14d, 2
03856A62: 488b98d8ffffff                   mov rbx, qword ptr [rax - 0x28]
03856A69: 4889df                           mov rdi, rbx
03856A6C: e8af9a83fc                       call 0x90520
03856A71: 4889df                           mov rdi, rbx
03856A74: 4c89f6                           mov rsi, r14
03856A77: 4889c2                           mov rdx, rax
03856A7A: e8519e0dfd                       call 0x9308d0
03856A7F: 6642c78473807000000000           mov word ptr [rbx + r14*2 + 0x7080], 0
03856A8A: 48833d2e32b90600                 cmp qword ptr [rip + 0x6b9322e], 0
03856A92: 7405                             je 0x3856a99
03856A94: e867957afc                       call 0
03856A99: 0fb7052ccd6a08                   movzx eax, word ptr [rip + 0x86acd2c]
03856AA0: 488b0da9cc6a08                   mov rcx, qword ptr [rip + 0x86acca9]
03856AA7: 4885c9                           test rcx, rcx
03856AAA: 740a                             je 0x3856ab6
03856AAC: 488b4908                         mov rcx, qword ptr [rcx + 8]
03856AB0: 488b4928                         mov rcx, qword ptr [rcx + 0x28]
03856AB4: eb02                             jmp 0x3856ab8
03856AB6: 31c9                             xor ecx, ecx
03856AB8: 4885c0                           test rax, rax
03856ABB: 744b                             je 0x3856b08
03856ABD: 64488b142500000000               mov rdx, qword ptr fs:[0]
03856AC6: 4189c6                           mov r14d, eax
03856AC9: 41c1ee02                         shr r14d, 2
03856ACD: 488b9ad8ffffff                   mov rbx, qword ptr [rdx - 0x28]
03856AD4: 4a394cf340                       cmp qword ptr [rbx + r14*8 + 0x40], rcx
03856AD9: 742d                             je 0x3856b08
03856ADB: 4a894cf340                       mov qword ptr [rbx + r14*8 + 0x40], rcx
03856AE0: 2403                             and al, 3
03856AE2: b901000000                       mov ecx, 1
03856AE7: 4889df                           mov rdi, rbx
03856AEA: 4c89f6                           mov rsi, r14
03856AED: 31d2                             xor edx, edx
03856AEF: c4e2f9f7c1                       shlx rax, rcx, rax
03856AF4: 48094320                         or qword ptr [rbx + 0x20], rax
03856AF8: e8d3750dfd                       call 0x92e0d0
03856AFD: 6642c78473006200000000           mov word ptr [rbx + r14*2 + 0x6200], 0
03856B08: 803d3272b60a00                   cmp byte ptr [rip + 0xab67232], 0
03856B0F: 0f8596160000                     jne 0x38581ab
03856B15: 803d0cb6b70700                   cmp byte ptr [rip + 0x7b7b60c], 0
03856B1C: 0f8489160000                     je 0x38581ab
03856B22: 833d07b6b70702                   cmp dword ptr [rip + 0x7b7b607], 2
03856B29: 41bd0f000000                     mov r13d, 0xf
03856B2F: 722f                             jb 0x3856b60
03856B31: 803d0972b60a00                   cmp byte ptr [rip + 0xab67209], 0
03856B38: 0f8567180000                     jne 0x38583a5
03856B3E: 803de3b5b70700                   cmp byte ptr [rip + 0x7b7b5e3], 0
03856B45: 0f845a180000                     je 0x38583a5
03856B4B: 833ddeb5b70706                   cmp dword ptr [rip + 0x7b7b5de], 6
03856B52: 41bd10000000                     mov r13d, 0x10
03856B58: 7506                             jne 0x3856b60
03856B5A: 41bd0f000000                     mov r13d, 0xf
03856B60: 803dda71b60a00                   cmp byte ptr [rip + 0xab671da], 0
03856B67: 0f85a6160000                     jne 0x3858213
03856B6D: 803db4b5b70700                   cmp byte ptr [rip + 0x7b7b5b4], 0
03856B74: 0f8499160000                     je 0x3858213
03856B7A: 833dafb5b70705                   cmp dword ptr [rip + 0x7b7b5af], 5
03856B81: 0f8540010000                     jne 0x3856cc7
03856B87: 48833d3131b90600                 cmp qword ptr [rip + 0x6b93131], 0
03856B8F: 7405                             je 0x3856b96
03856B91: e86a947afc                       call 0
03856B96: 0fb70531cc6a08                   movzx eax, word ptr [rip + 0x86acc31]
03856B9D: 488b0dd4ce6a08                   mov rcx, qword ptr [rip + 0x86aced4]
03856BA4: 4885c9                           test rcx, rcx
03856BA7: 740a                             je 0x3856bb3
03856BA9: 488b4908                         mov rcx, qword ptr [rcx + 8]
03856BAD: 488b4928                         mov rcx, qword ptr [rcx + 0x28]
03856BB1: eb02                             jmp 0x3856bb5
03856BB3: 31c9                             xor ecx, ecx
03856BB5: 4885c0                           test rax, rax
03856BB8: 744b                             je 0x3856c05
03856BBA: 64488b142500000000               mov rdx, qword ptr fs:[0]
03856BC3: 4189c6                           mov r14d, eax
03856BC6: 41c1ee02                         shr r14d, 2
03856BCA: 488b9ad8ffffff                   mov rbx, qword ptr [rdx - 0x28]
03856BD1: 4a394cf340                       cmp qword ptr [rbx + r14*8 + 0x40], rcx
03856BD6: 742d                             je 0x3856c05
03856BD8: 4a894cf340                       mov qword ptr [rbx + r14*8 + 0x40], rcx
03856BDD: 2403                             and al, 3
03856BDF: b901000000                       mov ecx, 1
03856BE4: 4889df                           mov rdi, rbx
03856BE7: 4c89f6                           mov rsi, r14
03856BEA: 31d2                             xor edx, edx
03856BEC: c4e2f9f7c1                       shlx rax, rcx, rax
03856BF1: 48094320                         or qword ptr [rbx + 0x20], rax
03856BF5: e8d6740dfd                       call 0x92e0d0
03856BFA: 6642c78473006200000000           mov word ptr [rbx + r14*2 + 0x6200], 0
03856C05: 48833db330b90600                 cmp qword ptr [rip + 0x6b930b3], 0
03856C0D: 7405                             je 0x3856c14
03856C0F: e8ec937afc                       call 0
03856C14: 488b0575ce6a08                   mov rax, qword ptr [rip + 0x86ace75]
03856C1B: 488b5008                         mov rdx, qword ptr [rax + 8]
03856C1F: 4885d2                           test rdx, rdx
03856C22: 7444                             je 0x3856c68
03856C24: 0fb74a12                         movzx ecx, word ptr [rdx + 0x12]
03856C28: ffc9                             dec ecx
03856C2A: 663b0d1f50f60a                   cmp cx, word ptr [rip + 0xaf6501f]
03856C31: 7335                             jae 0x3856c68
03856C33: 64488b0c2500000000               mov rcx, qword ptr fs:[0]
03856C3C: 8b7012                           mov esi, dword ptr [rax + 0x12]
03856C3F: 41b885000000                     mov r8d, 0x85
03856C45: 488bb9d8ffffff                   mov rdi, qword ptr [rcx - 0x28]
03856C4C: 0fb74816                         movzx ecx, word ptr [rax + 0x16]
03856C50: 48c1e120                         shl rcx, 0x20
03856C54: c6872421010001                   mov byte ptr [rdi + 0x12124], 1
03856C5B: 4809f1                           or rcx, rsi
03856C5E: be01000000                       mov esi, 1
03856C63: e8288c9efc                       call 0x23f890
03856C68: 48833d5030b90600                 cmp qword ptr [rip + 0x6b93050], 0
03856C70: 7405                             je 0x3856c77
03856C72: e889937afc                       call 0
03856C77: 0fb70568cb6a08                   movzx eax, word ptr [rip + 0x86acb68]
03856C7E: 41bd11000000                     mov r13d, 0x11
03856C84: 4885c0                           test rax, rax
03856C87: 743e                             je 0x3856cc7
03856C89: 64488b0c2500000000               mov rcx, qword ptr fs:[0]
03856C92: 488b15f7cd6a08                   mov rdx, qword ptr [rip + 0x86acdf7]
03856C99: 89c6                             mov esi, eax
03856C9B: c1ee02                           shr esi, 2
03856C9E: 488b89d8ffffff                   mov rcx, qword ptr [rcx - 0x28]
03856CA5: 483994f1c0390000                 cmp qword ptr [rcx + rsi*8 + 0x39c0], rdx
03856CAD: 7418                             je 0x3856cc7
03856CAF: 488994f1c0390000                 mov qword ptr [rcx + rsi*8 + 0x39c0], rdx
03856CB7: 2403                             and al, 3
03856CB9: ba10000000                       mov edx, 0x10
03856CBE: c4e2f9f7c2                       shlx rax, rdx, rax
03856CC3: 48094120                         or qword ptr [rcx + 0x20], rax
03856CC7: 486305eecd6a08                   movsxd rax, dword ptr [rip + 0x86acdee]
03856CCE: 41bf01000000                     mov r15d, 1
03856CD4: 4929c7                           sub r15, rax
03856CD7: 48833de12fb90600                 cmp qword ptr [rip + 0x6b92fe1], 0
03856CDF: 7405                             je 0x3856ce6
03856CE1: e81a937afc                       call 0
03856CE6: 4c8d253bca6a08                   lea r12, [rip + 0x86aca3b]
03856CED: 4b8b44fc48                       mov rax, qword ptr [r12 + r15*8 + 0x48]
03856CF2: 488b5008                         mov rdx, qword ptr [rax + 8]
03856CF6: 4885d2                           test rdx, rdx
03856CF9: 7444                             je 0x3856d3f
03856CFB: 0fb74a12                         movzx ecx, word ptr [rdx + 0x12]
03856CFF: ffc9                             dec ecx
03856D01: 663b0d484ff60a                   cmp cx, word ptr [rip + 0xaf64f48]
03856D08: 7335                             jae 0x3856d3f
03856D0A: 64488b0c2500000000               mov rcx, qword ptr fs:[0]
03856D13: 8b7012                           mov esi, dword ptr [rax + 0x12]
03856D16: 41b885000000                     mov r8d, 0x85
03856D1C: 488bb9d8ffffff                   mov rdi, qword ptr [rcx - 0x28]
03856D23: 0fb74816                         movzx ecx, word ptr [rax + 0x16]
03856D27: 48c1e120                         shl rcx, 0x20
03856D2B: c6872421010001                   mov byte ptr [rdi + 0x12124], 1
03856D32: 4809f1                           or rcx, rsi
03856D35: be01000000                       mov esi, 1
03856D3A: e8518b9efc                       call 0x23f890
03856D3F: 48833d792fb90600                 cmp qword ptr [rip + 0x6b92f79], 0
03856D47: 7405                             je 0x3856d4e
03856D49: e8b2927afc                       call 0
03856D4E: 64488b042500000000               mov rax, qword ptr fs:[0]
03856D57: 488bb8d8ffffff                   mov rdi, qword ptr [rax - 0x28]
03856D5E: 0fb7056fca6a08                   movzx eax, word ptr [rip + 0x86aca6f]
03856D65: 4885c0                           test rax, rax
03856D68: 742c                             je 0x3856d96
03856D6A: 4b8b4cfc48                       mov rcx, qword ptr [r12 + r15*8 + 0x48]
03856D6F: 89c2                             mov edx, eax
03856D71: c1ea02                           shr edx, 2
03856D74: 48398cd7c0390000                 cmp qword ptr [rdi + rdx*8 + 0x39c0], rcx
03856D7C: 7418                             je 0x3856d96
03856D7E: 48898cd7c0390000                 mov qword ptr [rdi + rdx*8 + 0x39c0], rcx
03856D86: 2403                             and al, 3
03856D88: b910000000                       mov ecx, 0x10
03856D8D: c4e2f9f7c1                       shlx rax, rcx, rax
03856D92: 48094720                         or qword ptr [rdi + 0x20], rax
03856D96: 48833d222fb90600                 cmp qword ptr [rip + 0x6b92f22], 0
03856D9E: 7415                             je 0x3856db5
03856DA0: e85b927afc                       call 0
03856DA5: 64488b042500000000               mov rax, qword ptr fs:[0]
03856DAE: 488bb8d8ffffff                   mov rdi, qword ptr [rax - 0x28]
03856DB5: 48630500cd6a08                   movsxd rax, dword ptr [rip + 0x86acd00]
03856DBC: 498b54c438                       mov rdx, qword ptr [r12 + rax*8 + 0x38]
03856DC1: 4885d2                           test rdx, rdx
03856DC4: 742d                             je 0x3856df3
03856DC6: 0fb74212                         movzx eax, word ptr [rdx + 0x12]
03856DCA: ffc8                             dec eax
03856DCC: 663b057d4ef60a                   cmp ax, word ptr [rip + 0xaf64e7d]
03856DD3: 731e                             jae 0x3856df3
03856DD5: 48b9ffffffffffff0000             movabs rcx, 0xffffffffffff
03856DDF: 41b883000000                     mov r8d, 0x83
03856DE5: 31f6                             xor esi, esi
03856DE7: c6872421010001                   mov byte ptr [rdi + 0x12124], 1
03856DEE: e89d8a9efc                       call 0x23f890
03856DF3: 48833dc52eb90600                 cmp qword ptr [rip + 0x6b92ec5], 0
03856DFB: 7405                             je 0x3856e02
03856DFD: e8fe917afc                       call 0
03856E02: 0fb705e7c96a08                   movzx eax, word ptr [rip + 0x86ac9e7]
03856E09: 4885c0                           test rax, rax
03856E0C: 745b                             je 0x3856e69
03856E0E: 64488b0c2500000000               mov rcx, qword ptr fs:[0]
03856E17: 4189c6                           mov r14d, eax
03856E1A: 41c1ee02                         shr r14d, 2
03856E1E: 488b99d8ffffff                   mov rbx, qword ptr [rcx - 0x28]
03856E25: 48630d90cc6a08                   movsxd rcx, dword ptr [rip + 0x86acc90]
03856E2C: 498b4ccc38                       mov rcx, qword ptr [r12 + rcx*8 + 0x38]
03856E31: 488b4928                         mov rcx, qword ptr [rcx + 0x28]
03856E35: 4a394cf340                       cmp qword ptr [rbx + r14*8 + 0x40], rcx
03856E3A: 742d                             je 0x3856e69
03856E3C: 4a894cf340                       mov qword ptr [rbx + r14*8 + 0x40], rcx
03856E41: 2403                             and al, 3
03856E43: b901000000                       mov ecx, 1
03856E48: 4889df                           mov rdi, rbx
03856E4B: 4c89f6                           mov rsi, r14
03856E4E: 31d2                             xor edx, edx
03856E50: c4e2f9f7c1                       shlx rax, rcx, rax
03856E55: 48094320                         or qword ptr [rbx + 0x20], rax
03856E59: e872720dfd                       call 0x92e0d0
03856E5E: 6642c78473006200000000           mov word ptr [rbx + r14*2 + 0x6200], 0
03856E69: 48833d4f2eb90600                 cmp qword ptr [rip + 0x6b92e4f], 0
03856E71: 4c8b3540c96a08                   mov r14, qword ptr [rip + 0x86ac940]
03856E78: 7405                             je 0x3856e7f
03856E7A: e881917afc                       call 0
03856E7F: 64488b042500000000               mov rax, qword ptr fs:[0]
03856E88: 498b96680c0000                   mov rdx, qword ptr [r14 + 0xc68]
03856E8F: b90f090000                       mov ecx, 0x90f
03856E94: 498bb6700c0000                   mov rsi, qword ptr [r14 + 0xc70]
03856E9B: 488b98d8ffffff                   mov rbx, qword ptr [rax - 0x28]
03856EA2: 0fb60517c96a08                   movzx eax, byte ptr [rip + 0x86ac917]
03856EA9: c4e270f70482                     bextr eax, dword ptr [rdx + rax*4], ecx
03856EAF: 4401e8                           add eax, r13d
03856EB2: 488d0440                         lea rax, [rax + rax*2]
03856EB6: 488d04c6                         lea rax, [rsi + rax*8]
03856EBA: 48898398210100                   mov qword ptr [rbx + 0x12198], rax
03856EC1: 498b8e600c0000                   mov rcx, qword ptr [r14 + 0xc60]
03856EC8: 0fb64005                         movzx eax, byte ptr [rax + 5]
03856ECC: 488b04c1                         mov rax, qword ptr [rcx + rax*8]
03856ED0: 488b4b10                         mov rcx, qword ptr [rbx + 0x10]
03856ED4: 4839c1                           cmp rcx, rax
03856ED7: 0f8401010000                     je 0x3856fde
03856EDD: 4885c0                           test rax, rax
03856EE0: 0f84f70d0000                     je 0x3857cdd
03856EE6: 48bffff0020070000000             movabs rdi, 0x700002f0ff
03856EF0: 4885c9                           test rcx, rcx
03856EF3: 0f84dd000000                     je 0x3856fd6
03856EF9: 488b91d0000000                   mov rdx, qword ptr [rcx + 0xd0]
03856F00: 4885d2                           test rdx, rdx
03856F03: 7426                             je 0x3856f2b
03856F05: 488bb0d0000000                   mov rsi, qword ptr [rax + 0xd0]
03856F0C: 4885f6                           test rsi, rsi
03856F0F: 741a                             je 0x3856f2b
03856F11: 488b12                           mov rdx, qword ptr [rdx]
03856F14: 483b16                           cmp rdx, qword ptr [rsi]
03856F17: 7512                             jne 0x3856f2b
03856F19: 8a90f0000000                     mov dl, byte ptr [rax + 0xf0]
03856F1F: 3a91f0000000                     cmp dl, byte ptr [rcx + 0xf0]
03856F25: 7504                             jne 0x3856f2b
03856F27: 31ff                             xor edi, edi
03856F29: eb05                             jmp 0x3856f30
03856F2B: bf11100000                       mov edi, 0x1011
03856F30: 488b91d8000000                   mov rdx, qword ptr [rcx + 0xd8]
03856F37: 4885d2                           test rdx, rdx
03856F3A: 7422                             je 0x3856f5e
03856F3C: 488bb0d8000000                   mov rsi, qword ptr [rax + 0xd8]
03856F43: 4885f6                           test rsi, rsi
03856F46: 7416                             je 0x3856f5e
03856F48: 488b12                           mov rdx, qword ptr [rdx]
03856F4B: 483b16                           cmp rdx, qword ptr [rsi]
03856F4E: 750e                             jne 0x3856f5e
03856F50: 8a90f1000000                     mov dl, byte ptr [rax + 0xf1]
03856F56: 3a91f1000000                     cmp dl, byte ptr [rcx + 0xf1]
03856F5C: 7407                             je 0x3856f65
03856F5E: 4881cf22200000                   or rdi, 0x2022
03856F65: 488b91e0000000                   mov rdx, qword ptr [rcx + 0xe0]
03856F6C: 4885d2                           test rdx, rdx
03856F6F: 7422                             je 0x3856f93
03856F71: 488bb0e0000000                   mov rsi, qword ptr [rax + 0xe0]
03856F78: 4885f6                           test rsi, rsi
03856F7B: 7416                             je 0x3856f93
03856F7D: 488b12                           mov rdx, qword ptr [rdx]
03856F80: 483b16                           cmp rdx, qword ptr [rsi]
03856F83: 750e                             jne 0x3856f93
03856F85: 8a90f2000000                     mov dl, byte ptr [rax + 0xf2]
03856F8B: 3a91f2000000                     cmp dl, byte ptr [rcx + 0xf2]
03856F91: 7407                             je 0x3856f9a
03856F93: 4881cf44400000                   or rdi, 0x4044
03856F9A: 488b91e8000000                   mov rdx, qword ptr [rcx + 0xe8]
03856FA1: 4885d2                           test rdx, rdx
03856FA4: 7422                             je 0x3856fc8
03856FA6: 488bb0e8000000                   mov rsi, qword ptr [rax + 0xe8]
03856FAD: 4885f6                           test rsi, rsi
03856FB0: 7416                             je 0x3856fc8
03856FB2: 488b12                           mov rdx, qword ptr [rdx]
03856FB5: 483b16                           cmp rdx, qword ptr [rsi]
03856FB8: 750e                             jne 0x3856fc8
03856FBA: 8a90f3000000                     mov dl, byte ptr [rax + 0xf3]
03856FC0: 3a91f3000000                     cmp dl, byte ptr [rcx + 0xf3]
03856FC6: 7407                             je 0x3856fcf
03856FC8: 4881cf88800000                   or rdi, 0x8088
03856FCF: 4881cf00000200                   or rdi, 0x20000
03856FD6: 48894310                         mov qword ptr [rbx + 0x10], rax
03856FDA: 48097b20                         or qword ptr [rbx + 0x20], rdi
03856FDE: 48833dda2cb90600                 cmp qword ptr [rip + 0x6b92cda], 0
03856FE6: 7415                             je 0x3856ffd
03856FE8: e813907afc                       call 0
03856FED: 64488b042500000000               mov rax, qword ptr fs:[0]
03856FF6: 488b98d8ffffff                   mov rbx, qword ptr [rax - 0x28]
03856FFD: 4889df                           mov rdi, rbx
03857000: be01000000                       mov esi, 1
03857005: ba01000000                       mov edx, 1
0385700A: b901000000                       mov ecx, 1
0385700F: c6832421010001                   mov byte ptr [rbx + 0x12124], 1
03857016: e8659b0cfd                       call 0x920b80
0385701B: 4c8bb318210100                   mov r14, qword ptr [rbx + 0x12118]
03857022: 418b06                           mov eax, dword ptr [r14]
03857025: a90000000c                       test eax, 0xc000000
0385702A: 7539                             jne 0x3857065
