062ED320: 55 push rbp
062ED321: 4889e5 mov rbp, rsp
062ED324: 4157 push r15
062ED326: 4156 push r14
062ED328: 4154 push r12
062ED32A: 53 push rbx
062ED32B: 4881ec90000000 sub rsp, 0x90
062ED332: 4c8b256fcc0f04 mov r12, qword ptr [rip + 0x40fcc6f]
062ED339: 498b0424 mov rax, qword ptr [r12]
062ED33D: 488945d8 mov qword ptr [rbp - 0x28], rax
062ED341: 83bf9c00000000 cmp dword ptr [rdi + 0x9c], 0
062ED348: 7446 je 0x62ed390
062ED34A: 488bb788000000 mov rsi, qword ptr [rdi + 0x88]
062ED351: 4885f6 test rsi, rsi
062ED354: 7504 jne 0x62ed35a
062ED356: 488b7758 mov rsi, qword ptr [rdi + 0x58]
062ED35A: 0fb687d1010000 movzx eax, byte ptr [rdi + 0x1d1]
062ED361: 488b94c798020000 mov rdx, qword ptr [rdi + rax*8 + 0x298]
062ED369: 498b0424 mov rax, qword ptr [r12]
062ED36D: 483b45d8 cmp rax, qword ptr [rbp - 0x28]
062ED371: 0f8554010000 jne 0x62ed4cb
062ED377: b907000000 mov ecx, 7
062ED37C: 4881c490000000 add rsp, 0x90
062ED383: 5b pop rbx
062ED384: 415c pop r12
062ED386: 415e pop r14
062ED388: 415f pop r15
062ED38A: 5d pop rbp
062ED38B: e920d2ffff jmp 0x62ea5b0
062ED390: 48833d28c90f0400 cmp qword ptr [rip + 0x40fc928], 0
062ED398: 740b je 0x62ed3a5
062ED39A: 4889fb mov rbx, rdi
062ED39D: e85e2cd1f9 call 0
062ED3A2: 4889df mov rdi, rbx
062ED3A5: 64488b042500000000 mov rax, qword ptr fs:[0]
062ED3AE: 488b8f88000000 mov rcx, qword ptr [rdi + 0x88]
062ED3B5: 4885c9 test rcx, rcx
062ED3B8: 7504 jne 0x62ed3be
062ED3BA: 488b4f58 mov rcx, qword ptr [rdi + 0x58]
062ED3BE: 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
062ED3C5: 0fb687d1010000 movzx eax, byte ptr [rdi + 0x1d1]
062ED3CC: 4c8b7908 mov r15, qword ptr [rcx + 8]
062ED3D0: 488b84c778020000 mov rax, qword ptr [rdi + rax*8 + 0x278]
062ED3D8: 4c8b7008 mov r14, qword ptr [rax + 8]
062ED3DC: 4d85f6 test r14, r14
062ED3DF: 7434 je 0x62ed415
062ED3E1: 410fb74612 movzx eax, word ptr [r14 + 0x12]
062ED3E6: ffc8 dec eax
062ED3E8: 663b0561e84c08 cmp ax, word ptr [rip + 0x84ce861]
062ED3EF: 7324 jae 0x62ed415
062ED3F1: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062ED3FB: 4889df mov rdi, rbx
062ED3FE: 4c89f2 mov rdx, r14
062ED401: 41b898000000 mov r8d, 0x98
062ED407: 31f6 xor esi, esi
062ED409: c6832421010001 mov byte ptr [rbx + 0x12124], 1
062ED410: e87b24f5f9 call 0x23f890
062ED415: 4d85ff test r15, r15
062ED418: 7437 je 0x62ed451
062ED41A: 410fb74712 movzx eax, word ptr [r15 + 0x12]
062ED41F: ffc8 dec eax
062ED421: 663b0528e84c08 cmp ax, word ptr [rip + 0x84ce828]
062ED428: 7327 jae 0x62ed451
062ED42A: 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
062ED434: 4889df mov rdi, rbx
062ED437: be01000000 mov esi, 1
062ED43C: 4c89fa mov rdx, r15
062ED43F: 41b899000000 mov r8d, 0x99
062ED445: c6832421010001 mov byte ptr [rbx + 0x12124], 1
062ED44C: e83f24f5f9 call 0x23f890
062ED451: 488d7598 lea rsi, [rbp - 0x68]
062ED455: b9ffffffff mov ecx, 0xffffffff
062ED45A: 48c7c7ffffffff mov rdi, 0xffffffffffffffff
062ED461: 488d9558ffffff lea rdx, [rbp - 0xa8]
062ED468: c6832421010001 mov byte ptr [rbx + 0x12124], 1
062ED46F: 31c0 xor eax, eax
062ED471: c5f857c0 vxorps xmm0, xmm0, xmm0
062ED475: 8906 mov dword ptr [rsi], eax
062ED477: 4c897e08 mov qword ptr [rsi + 8], r15
062ED47B: 894e38 mov dword ptr [rsi + 0x38], ecx
062ED47E: 48894610 mov qword ptr [rsi + 0x10], rax
062ED482: 8902 mov dword ptr [rdx], eax
062ED484: 4c897208 mov qword ptr [rdx + 8], r14
062ED488: 894a38 mov dword ptr [rdx + 0x38], ecx
062ED48B: 48894210 mov qword ptr [rdx + 0x10], rax
062ED48F: c5f8114620 vmovups xmmword ptr [rsi + 0x20], xmm0
062ED494: 48894630 mov qword ptr [rsi + 0x30], rax
062ED498: 48897e18 mov qword ptr [rsi + 0x18], rdi
062ED49C: c5f8114220 vmovups xmmword ptr [rdx + 0x20], xmm0
062ED4A1: 48894230 mov qword ptr [rdx + 0x30], rax
062ED4A5: 48897a18 mov qword ptr [rdx + 0x18], rdi
062ED4A9: 4889df mov rdi, rbx
062ED4AC: e84fd4f7f9 call 0x26a900
062ED4B1: 498b0424 mov rax, qword ptr [r12]
062ED4B5: 483b45d8 cmp rax, qword ptr [rbp - 0x28]
062ED4B9: 7510 jne 0x62ed4cb
062ED4BB: 4881c490000000 add rsp, 0x90
062ED4C2: 5b pop rbx
062ED4C3: 415c pop r12
062ED4C5: 415e pop r14
062ED4C7: 415f pop r15
062ED4C9: 5d pop rbp
062ED4CA: c3 ret
062ED4CB: e830b5c702 call 0x8f68a00
062ED4D0: 0f0b ud2
062ED4D2: cc int3
062ED4D3: cc int3
062ED4D4: cc int3
062ED4D5: cc int3
