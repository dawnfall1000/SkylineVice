# ELF SHA256 8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a
0626AB70: 55                               push rbp
0626AB71: 4889e5                           mov rbp, rsp
0626AB74: 8b05d637ca05                     mov eax, dword ptr [rip + 0x5ca37d6]
0626AB7A: b901000000                       mov ecx, 1
0626AB7F: 8035ca5ec60501                   xor byte ptr [rip + 0x5c65eca], 1
0626AB86: 803593920a0601                   xor byte ptr [rip + 0x60a9293], 1
0626AB8D: 8035f428ca0501                   xor byte ptr [rip + 0x5ca28f4], 1
0626AB94: 8035218fc90501                   xor byte ptr [rip + 0x5c98f21], 1
0626AB9B: 8035aee64d0701                   xor byte ptr [rip + 0x74de6ae], 1
0626ABA2: 488b3d8f751605                   mov rdi, qword ptr [rip + 0x516758f]
0626ABA9: 29c1                             sub ecx, eax
0626ABAB: 890d9f37ca05                     mov dword ptr [rip + 0x5ca379f], ecx
0626ABB1: 89059d37ca05                     mov dword ptr [rip + 0x5ca379d], eax
0626ABB7: 8a058039ca05                     mov al, byte ptr [rip + 0x5ca3980]
0626ABBD: 88057b39ca05                     mov byte ptr [rip + 0x5ca397b], al
0626ABC3: 4885ff                           test rdi, rdi
0626ABC6: 7412                             je 0x626abda
0626ABC8: 803d7175160500                   cmp byte ptr [rip + 0x5167571], 0
0626ABCF: 7509                             jne 0x626abda
0626ABD1: 488b07                           mov rax, qword ptr [rdi]
0626ABD4: ff9088000000                     call qword ptr [rax + 0x88]
0626ABDA: 8a05e46c1605                     mov al, byte ptr [rip + 0x5166ce4]
0626ABE0: b101                             mov cl, 1
0626ABE2: 28c1                             sub cl, al
0626ABE4: 803d15eb520800                   cmp byte ptr [rip + 0x852eb15], 0
0626ABEB: 8805d46c1605                     mov byte ptr [rip + 0x5166cd4], al
0626ABF1: 880dcd6c1605                     mov byte ptr [rip + 0x5166ccd], cl
0626ABF7: 7527                             jne 0x626ac20
0626ABF9: 803db2da4e0800                   cmp byte ptr [rip + 0x84edab2], 0
0626AC00: 751e                             jne 0x626ac20
0626AC02: 803df8ea520800                   cmp byte ptr [rip + 0x852eaf8], 0
0626AC09: 7515                             jne 0x626ac20
0626AC0B: 488b05ee525307                   mov rax, qword ptr [rip + 0x75352ee]
0626AC12: 8b4808                           mov ecx, dword ptr [rax + 8]
0626AC15: 89480c                           mov dword ptr [rax + 0xc], ecx
0626AC18: f7d1                             not ecx
0626AC1A: 83e101                           and ecx, 1
0626AC1D: 894808                           mov dword ptr [rax + 8], ecx
0626AC20: b001                             mov al, 1
0626AC22: 5d                               pop rbp
0626AC23: c3                               ret
