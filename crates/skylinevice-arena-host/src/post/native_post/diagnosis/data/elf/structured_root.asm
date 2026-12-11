014C9990: 55 push rbp
014C9991: 4889e5 mov rbp, rsp
014C9994: 4157 push r15
014C9996: 4156 push r14
014C9998: 4155 push r13
014C999A: 4154 push r12
014C999C: 53 push rbx
014C999D: 4883ec28 sub rsp, 0x28
014C99A1: 488b050006f208 mov rax, qword ptr [rip + 0x8f20600]
014C99A8: 48894db0 mov qword ptr [rbp - 0x50], rcx
014C99AC: 8955bc mov dword ptr [rbp - 0x44], edx
014C99AF: 897dc0 mov dword ptr [rbp - 0x40], edi
014C99B2: 488b5d20 mov rbx, qword ptr [rbp + 0x20]
014C99B6: 4589cd mov r13d, r9d
014C99B9: 4589c6 mov r14d, r8d
014C99BC: 4189f4 mov r12d, esi
014C99BF: 488b00 mov rax, qword ptr [rax]
014C99C2: 488945d0 mov qword ptr [rbp - 0x30], rax
014C99C6: 4885db test rbx, rbx
014C99C9: 7455 je 0x14c9a20
014C99CB: f6431004 test byte ptr [rbx + 0x10], 4
014C99CF: 7523 jne 0x14c99f4
014C99D1: 488b4330 mov rax, qword ptr [rbx + 0x30]
014C99D5: 4885c0 test rax, rax
014C99D8: 741a je 0x14c99f4
014C99DA: 488b08 mov rcx, qword ptr [rax]
014C99DD: 89ca mov edx, ecx
014C99DF: 83e207 and edx, 7
014C99E2: 83fa02 cmp edx, 2
014C99E5: 0f8421030000 je 0x14c9d0c
014C99EB: 4883e1f8 and rcx, 0xfffffffffffffff8
014C99EF: 4889c8 mov rax, rcx
014C99F2: 75e6 jne 0x14c99da
014C99F4: 488b03 mov rax, qword ptr [rbx]
014C99F7: 488d0de271e2fe lea rcx, [rip - 0x11d8e1e]
014C99FE: 488b4008 mov rax, qword ptr [rax + 8]
014C9A02: 4839c8 cmp rax, rcx
014C9A05: 0f85c5020000 jne 0x14c9cd0
014C9A0B: 4889df mov rdi, rbx
014C9A0E: e87d2be401 call 0x330c590
014C9A13: be40000000 mov esi, 0x40
014C9A18: 4889df mov rdi, rbx
014C9A1B: e880b2edfe call 0x3a4ca0
014C9A20: 4489f7 mov edi, r14d
014C9A23: be08000000 mov esi, 8
014C9A28: 83e708 and edi, 8
014C9A2B: c1ef03 shr edi, 3
014C9A2E: c1e705 shl edi, 5
014C9A31: 4883cf40 or rdi, 0x40
014C9A35: e8c66610ff call 0x5d0100
014C9A3A: 4889c3 mov rbx, rax
014C9A3D: 4885c0 test rax, rax
014C9A40: 7418 je 0x14c9a5a
014C9A42: 488d05a718f108 lea rax, [rip + 0x8f118a7]
014C9A49: c5f857c0 vxorps xmm0, xmm0, xmm0
014C9A4D: c5fc114320 vmovups ymmword ptr [rbx + 0x20], ymm0
014C9A52: c5fc114308 vmovups ymmword ptr [rbx + 8], ymm0
014C9A57: 488903 mov qword ptr [rbx], rax
014C9A5A: 48c7432800000000 mov qword ptr [rbx + 0x28], 0
014C9A62: 41f6c608 test r14b, 8
014C9A66: 7433 je 0x14c9a9b
014C9A68: 4889d8 mov rax, rbx
014C9A6B: 488d0d6ef3ec08 lea rcx, [rip + 0x8ecf36e]
014C9A72: 4883c040 add rax, 0x40
014C9A76: 48894328 mov qword ptr [rbx + 0x28], rax
014C9A7A: 31c0 xor eax, eax
014C9A7C: 48894348 mov qword ptr [rbx + 0x48], rax
014C9A80: c74352ffffffff mov dword ptr [rbx + 0x52], 0xffffffff
014C9A87: 66c74356ffff mov word ptr [rbx + 0x56], 0xffff
014C9A8D: 48894358 mov qword ptr [rbx + 0x58], rax
014C9A91: 48894b40 mov qword ptr [rbx + 0x40], rcx
014C9A95: 66c743501400 mov word ptr [rbx + 0x50], 0x14
014C9A9B: 408a7518 mov sil, byte ptr [rbp + 0x18]
014C9A9F: 448a7d10 mov r15b, byte ptr [rbp + 0x10]
014C9AA3: 8b55c0 mov edx, dword ptr [rbp - 0x40]
014C9AA6: 41f6c6e0 test r14b, 0xe0
014C9AAA: 0f85de010000 jne 0x14c9c8e
014C9AB0: c4c278f3ce blsr eax, r14d
014C9AB5: b909010000 mov ecx, 0x109
014C9ABA: 0f94c0 sete al
014C9ABD: c4c270f7ce bextr ecx, r14d, ecx
014C9AC2: 08c1 or cl, al
014C9AC4: 0f84b0010000 je 0x14c9c7a
014C9ACA: 895308 mov dword ptr [rbx + 8], edx
014C9ACD: b800f0ffff mov eax, 0xfffff000
014C9AD2: 4181e4ff0f0000 and r12d, 0xfff
014C9AD9: 410fb6cf movzx ecx, r15b
014C9ADD: 23430c and eax, dword ptr [rbx + 0xc]
014C9AE0: 4409e0 or eax, r12d
014C9AE3: 4180ffff cmp r15b, 0xff
014C9AE7: 6689430c mov word ptr [rbx + 0xc], ax
014C9AEB: 400fb6c6 movzx eax, sil
014C9AEF: 8b75bc mov esi, dword ptr [rbp - 0x44]
014C9AF2: 0f44c8 cmove ecx, eax
014C9AF5: b84080ffff mov eax, 0xffff8040
014C9AFA: 234310 and eax, dword ptr [rbx + 0x10]
014C9AFD: 41c0e503 shl r13b, 3
014C9B01: 664489730e mov word ptr [rbx + 0xe], r14w
014C9B06: 83e13f and ecx, 0x3f
014C9B09: 4180e518 and r13b, 0x18
014C9B0D: c1e107 shl ecx, 7
014C9B10: 4080e603 and sil, 3
014C9B14: 4108f5 or r13b, sil
014C9B17: 09c1 or ecx, eax
014C9B19: 410fb6c5 movzx eax, r13b
014C9B1D: 09c8 or eax, ecx
014C9B1F: 488b4db0 mov rcx, qword ptr [rbp - 0x50]
014C9B23: 66894310 mov word ptr [rbx + 0x10], ax
014C9B27: c7431400000000 mov dword ptr [rbx + 0x14], 0
014C9B2E: 4885c9 test rcx, rcx
014C9B31: 0f84b0000000 je 0x14c9be7
014C9B37: 4c8b6910 mov r13, qword ptr [rcx + 0x10]
014C9B3B: 4d85ed test r13, r13
014C9B3E: 0f84a3000000 je 0x14c9be7
014C9B44: 4c896b18 mov qword ptr [rbx + 0x18], r13
014C9B48: 41f6c608 test r14b, 8
014C9B4C: 7473 je 0x14c9bc1
014C9B4E: 48b800000000ffffffff movabs rax, 0xffffffff00000000
014C9B58: 31f6 xor esi, esi
014C9B5A: 488945c4 mov qword ptr [rbp - 0x3c], rax
014C9B5E: c745cc00000000 mov dword ptr [rbp - 0x34], 0
014C9B65: 488b4328 mov rax, qword ptr [rbx + 0x28]
014C9B69: 48895808 mov qword ptr [rax + 8], rbx
014C9B6D: c6401014 mov byte ptr [rax + 0x10], 0x14
014C9B71: 66c74016ffff mov word ptr [rax + 0x16], 0xffff
014C9B77: c74012ffffffff mov dword ptr [rax + 0x12], 0xffffffff
014C9B7E: 0fb74b0c movzx ecx, word ptr [rbx + 0xc]
014C9B82: 8b4308 mov eax, dword ptr [rbx + 8]
014C9B85: 81e1ff0f0000 and ecx, 0xfff
014C9B8B: 0fafc1 imul eax, ecx
014C9B8E: 85c0 test eax, eax
014C9B90: 0f848d010000 je 0x14c9d23
014C9B96: 8d56ff lea edx, [rsi - 1]
014C9B99: 0fafd1 imul edx, ecx
014C9B9C: 39c2 cmp edx, eax
014C9B9E: 7609 jbe 0x14c9ba9
014C9BA0: 31d2 xor edx, edx
014C9BA2: f7f1 div ecx
014C9BA4: 29f0 sub eax, esi
014C9BA6: 8945c8 mov dword ptr [rbp - 0x38], eax
014C9BA9: 488b7b28 mov rdi, qword ptr [rbx + 0x28]
014C9BAD: 488d55c4 lea rdx, [rbp - 0x3c]
014C9BB1: 4889de mov rsi, rbx
014C9BB4: e8b7060000 call 0x14ca270
014C9BB9: 84c0 test al, al
014C9BBB: 0f8408010000 je 0x14c9cc9
014C9BC1: 488b05e003f208 mov rax, qword ptr [rip + 0x8f203e0]
014C9BC8: 488b00 mov rax, qword ptr [rax]
014C9BCB: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
014C9BCF: 0f8530010000 jne 0x14c9d05
014C9BD5: 4889d8 mov rax, rbx
014C9BD8: 4883c428 add rsp, 0x28
014C9BDC: 5b pop rbx
014C9BDD: 415c pop r12
014C9BDF: 415d pop r13
014C9BE1: 415e pop r14
014C9BE3: 415f pop r15
014C9BE5: 5d pop rbp
014C9BE6: c3 ret
014C9BE7: 440fafe2 imul r12d, edx
014C9BEB: 4585e4 test r12d, r12d
014C9BEE: 0f84c6000000 je 0x14c9cba
014C9BF4: 4489f2 mov edx, r14d
014C9BF7: 4489e1 mov ecx, r12d
014C9BFA: 41bd80000000 mov r13d, 0x80
014C9C00: 83e210 and edx, 0x10
014C9C03: 4c8d797f lea r15, [rcx + 0x7f]
014C9C07: 4883c210 add rdx, 0x10
014C9C0B: 4983e780 and r15, 0xffffffffffffff80
014C9C0F: a808 test al, 8
014C9C11: 4c0f44f9 cmove r15, rcx
014C9C15: 4c0f44ea cmove r13, rdx
014C9C19: 4d85ff test r15, r15
014C9C1C: 0f8498000000 je 0x14c9cba
014C9C22: f6d0 not al
014C9C24: 488d0d7d752c0d lea rcx, [rip + 0xd2c757d]
014C9C2B: 4c89fe mov rsi, r15
014C9C2E: 4c89ea mov rdx, r13
014C9C31: 2402 and al, 2
014C9C33: 0fb6c0 movzx eax, al
014C9C36: 4c8b64c108 mov r12, qword ptr [rcx + rax*8 + 8]
014C9C3B: 498b0424 mov rax, qword ptr [r12]
014C9C3F: 4c89e7 mov rdi, r12
014C9C42: ff10 call qword ptr [rax]
014C9C44: 4885c0 test rax, rax
014C9C47: 7469 je 0x14c9cb2
014C9C49: 804b1004 or byte ptr [rbx + 0x10], 4
014C9C4D: 4989c5 mov r13, rax
014C9C50: 488b45b0 mov rax, qword ptr [rbp - 0x50]
014C9C54: 4885c0 test rax, rax
014C9C57: 0f84e7feffff je 0x14c9b44
014C9C5D: 488b30 mov rsi, qword ptr [rax]
014C9C60: 4885f6 test rsi, rsi
014C9C63: 0f84dbfeffff je 0x14c9b44
014C9C69: 488b5008 mov rdx, qword ptr [rax + 8]
014C9C6D: 4c89ef mov rdi, r13
014C9C70: e8cbdba907 call 0x8f67840
014C9C75: e9cafeffff jmp 0x14c9b44
014C9C7A: 4489f0 mov eax, r14d
014C9C7D: 2517fdffff and eax, 0xfffffd17
014C9C82: 83c0fd add eax, -3
014C9C85: 83f8fd cmp eax, -3
014C9C88: 0f873cfeffff ja 0x14c9aca
014C9C8E: 4889df mov rdi, rbx
014C9C91: be01000000 mov esi, 1
014C9C96: ba01000000 mov edx, 1
014C9C9B: 4489f1 mov ecx, r14d
014C9C9E: 4531c0 xor r8d, r8d
014C9CA1: e8fa167000 call 0x1bcb3a0
014C9CA6: 408a7518 mov sil, byte ptr [rbp + 0x18]
014C9CAA: 8b55c0 mov edx, dword ptr [rbp - 0x40]
014C9CAD: e918feffff jmp 0x14c9aca
014C9CB2: 41807c241801 cmp byte ptr [r12 + 0x18], 1
014C9CB8: 7420 je 0x14c9cda
014C9CBA: 4889df mov rdi, rbx
014C9CBD: e8deafedfe call 0x3a4ca0
014C9CC2: 31db xor ebx, ebx
014C9CC4: e9f8feffff jmp 0x14c9bc1
014C9CC9: cd41 int 0x41
014C9CCB: e9f1feffff jmp 0x14c9bc1
014C9CD0: 4889df mov rdi, rbx
014C9CD3: ffd0 call rax
014C9CD5: e946fdffff jmp 0x14c9a20
014C9CDA: 4c8d350f3fc20c lea r14, [rip + 0xcc23f0f]
014C9CE1: 4c89f7 mov rdi, r14
014C9CE4: e86773b3fe call 0x1050
014C9CE9: 498b0424 mov rax, qword ptr [r12]
014C9CED: 4c89e7 mov rdi, r12
014C9CF0: 4c89fe mov rsi, r15
014C9CF3: 4c89ea mov rdx, r13
014C9CF6: ff5030 call qword ptr [rax + 0x30]
014C9CF9: cd41 int 0x41
014C9CFB: 4c89f7 mov rdi, r14
014C9CFE: e8fd72b3fe call 0x1000
014C9D03: ebb5 jmp 0x14c9cba
014C9D05: e8f6eca907 call 0x8f68a00
014C9D0A: 0f0b ud2
014C9D0C: 807811ff cmp byte ptr [rax + 0x11], 0xff
014C9D10: 0f84defcffff je 0x14c99f4
014C9D16: 4889df mov rdi, rbx
014C9D19: e802ce0407 call 0x8516b20
014C9D1E: e9fdfcffff jmp 0x14c9a20
014C9D23: beffffffff mov esi, 0xffffffff
014C9D28: c745c4ffffffff mov dword ptr [rbp - 0x3c], 0xffffffff
014C9D2F: e962feffff jmp 0x14c9b96
