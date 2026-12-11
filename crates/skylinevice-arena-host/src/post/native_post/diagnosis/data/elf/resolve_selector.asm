062EA570: 80bf9900000001 cmp byte ptr [rdi + 0x99], 1
062EA577: b905000000 mov ecx, 5
062EA57C: 7523 jne 0x62ea5a1
062EA57E: 803d2f164d0800 cmp byte ptr [rip + 0x84d162f], 0
062EA585: 751a jne 0x62ea5a1
062EA587: 807a3f18 cmp byte ptr [rdx + 0x3f], 0x18
062EA58B: 7514 jne 0x62ea5a1
062EA58D: 488b4608 mov rax, qword ptr [rsi + 8]
062EA591: 31c9 xor ecx, ecx
062EA593: 80783f1c cmp byte ptr [rax + 0x3f], 0x1c
062EA597: 0f94c1 sete cl
062EA59A: 8d0c8d05000000 lea ecx, [rcx*4 + 5]
062EA5A1: 488b5228 mov rdx, qword ptr [rdx + 0x28]
062EA5A5: e906000000 jmp 0x62ea5b0
