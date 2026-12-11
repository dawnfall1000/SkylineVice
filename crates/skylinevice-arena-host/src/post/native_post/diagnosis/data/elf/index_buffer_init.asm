02992DC0: 55 push rbp
02992DC1: 4889e5 mov rbp, rsp
02992DC4: 488d3d98032c07 lea rdi, [rip + 0x72c0398]
02992DCB: 31f6 xor esi, esi
02992DCD: e8ee61fb00 call 0x3948fc0
02992DD2: 488905c7915709 mov qword ptr [rip + 0x95791c7], rax
02992DD9: b1ff mov cl, 0xff
02992DDB: 0fb790f80c0000 movzx edx, word ptr [rax + 0xcf8]
02992DE2: 4885d2 test rdx, rdx
02992DE5: 741e je 0x2992e05
02992DE7: 488bb0800c0000 mov rsi, qword ptr [rax + 0xc80]
02992DEE: 31c0 xor eax, eax
02992DF0: 813c86c62ffdaf cmp dword ptr [rsi + rax*4], 0xaffd2fc6
02992DF7: 740a je 0x2992e03
02992DF9: 48ffc0 inc rax
02992DFC: 4839c2 cmp rdx, rax
02992DFF: 75ef jne 0x2992df0
02992E01: eb02 jmp 0x2992e05
02992E03: 89c1 mov ecx, eax
02992E05: bfa4692421 mov edi, 0x212469a4
02992E0A: 31f6 xor esi, esi
02992E0C: 880d0893f807 mov byte ptr [rip + 0x7f89308], cl
02992E12: e8c97f0000 call 0x299ade0
02992E17: bfb6e96f7e mov edi, 0x7e6fe9b6
02992E1C: be03000000 mov esi, 3
02992E21: 66890580915709 mov word ptr [rip + 0x9579180], ax
02992E28: e8b37f0000 call 0x299ade0
02992E2D: 66890576915709 mov word ptr [rip + 0x9579176], ax
02992E34: 4883ec08 sub rsp, 8
02992E38: bf01000000 mov edi, 1
02992E3D: be04000000 mov esi, 4
02992E42: ba01000000 mov edx, 1
02992E47: 31c9 xor ecx, ecx
02992E49: 41b808010000 mov r8d, 0x108
02992E4F: 4531c9 xor r9d, r9d
02992E52: 6a00 push 0
02992E54: 6a00 push 0
02992E56: 6a2d push 0x2d
02992E58: e8336bb3fe call 0x14c9990
02992E5D: 4883c420 add rsp, 0x20
02992E61: 48890548915709 mov qword ptr [rip + 0x9579148], rax
02992E68: 488b4028 mov rax, qword ptr [rax + 0x28]
02992E6C: 488b4018 mov rax, qword ptr [rax + 0x18]
02992E70: 482b0529e3df0b sub rax, qword ptr [rip + 0xbdfe329]
02992E77: 48c1e804 shr rax, 4
02992E7B: 89051785dd0b mov dword ptr [rip + 0xbdd8517], eax
02992E81: 5d pop rbp
02992E82: c3 ret
