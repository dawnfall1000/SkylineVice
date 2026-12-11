01BCC370: 55 push rbp
01BCC371: 4889e5 mov rbp, rsp
01BCC374: 4157 push r15
01BCC376: 4156 push r14
01BCC378: 4155 push r13
01BCC37A: 4154 push r12
01BCC37C: 53 push rbx
01BCC37D: 4883ec18 sub rsp, 0x18
01BCC381: 488b0520dc8108 mov rax, qword ptr [rip + 0x881dc20]
01BCC388: 44894dc4 mov dword ptr [rbp - 0x3c], r9d
01BCC38C: 4189ce mov r14d, ecx
01BCC38F: 4189d4 mov r12d, edx
01BCC392: 4889fb mov rbx, rdi
01BCC395: 4989f5 mov r13, rsi
01BCC398: 4889f7 mov rdi, rsi
01BCC39B: 488d55cc lea rdx, [rbp - 0x34]
01BCC39F: 488d4dc8 lea rcx, [rbp - 0x38]
01BCC3A3: 4589c7 mov r15d, r8d
01BCC3A6: 4489f6 mov esi, r14d
01BCC3A9: 488b00 mov rax, qword ptr [rax]
01BCC3AC: 488945d0 mov qword ptr [rbp - 0x30], rax
01BCC3B0: e88bcfc401 call 0x3819340
01BCC3B5: 89c1 mov ecx, eax
01BCC3B7: 418a4507 mov al, byte ptr [r13 + 7]
01BCC3BB: 8d50ba lea edx, [rax - 0x46]
01BCC3BE: 80fa0f cmp dl, 0xf
01BCC3C1: 721d jb 0x1bcc3e0
01BCC3C3: 0fb6d0 movzx edx, al
01BCC3C6: 83c2a2 add edx, -0x5e
01BCC3C9: 83fa1e cmp edx, 0x1e
01BCC3CC: 0f87eb000000 ja 0x1bcc4bd
01BCC3D2: be3f000078 mov esi, 0x7800003f
01BCC3D7: 0fa3d6 bt esi, edx
01BCC3DA: 0f83dd000000 jae 0x1bcc4bd
01BCC3E0: fec8 dec al
01BCC3E2: 488d1557182c08 lea rdx, [rip + 0x82c1857]
01BCC3E9: 0fb6c0 movzx eax, al
01BCC3EC: 8b3482 mov esi, dword ptr [rdx + rax*4]
01BCC3EF: 01f6 add esi, esi
01BCC3F1: 8b45cc mov eax, dword ptr [rbp - 0x34]
01BCC3F4: 31d2 xor edx, edx
01BCC3F6: 4180e403 and r12b, 3
01BCC3FA: f7f6 div esi
01BCC3FC: 428d14fd00000000 lea edx, [r15*8]
01BCC404: 41d0ef shr r15b, 1
01BCC407: 4180e701 and r15b, 1
01BCC40B: 80e218 and dl, 0x18
01BCC40E: 4408e2 or dl, r12b
01BCC411: 0fb6d2 movzx edx, dl
01BCC414: 894308 mov dword ptr [rbx + 8], eax
01BCC417: b800f0ffff mov eax, 0xfffff000
01BCC41C: 23430c and eax, dword ptr [rbx + 0xc]
01BCC41F: 09f0 or eax, esi
01BCC421: 6689430c mov word ptr [rbx + 0xc], ax
01BCC425: 664489730e mov word ptr [rbx + 0xe], r14w
01BCC42A: b84080ffff mov eax, 0xffff8040
01BCC42F: 234310 and eax, dword ptr [rbx + 0x10]
01BCC432: 8d841080090000 lea eax, [rax + rdx + 0x980]
01BCC439: 66894310 mov word ptr [rbx + 0x10], ax
01BCC43D: 8b45c4 mov eax, dword ptr [rbp - 0x3c]
01BCC440: c7431400000000 mov dword ptr [rbx + 0x14], 0
01BCC447: 6689434c mov word ptr [rbx + 0x4c], ax
01BCC44B: 498b4500 mov rax, qword ptr [r13]
01BCC44F: 498b5506 mov rdx, qword ptr [r13 + 6]
01BCC453: 4889533e mov qword ptr [rbx + 0x3e], rdx
01BCC457: 48894338 mov qword ptr [rbx + 0x38], rax
01BCC45B: 884b40 mov byte ptr [rbx + 0x40], cl
01BCC45E: 66c743460100 mov word ptr [rbx + 0x46], 1
01BCC464: 8a434f mov al, byte ptr [rbx + 0x4f]
01BCC467: 24f0 and al, 0xf0
01BCC469: 4408f8 or al, r15b
01BCC46C: 88434f mov byte ptr [rbx + 0x4f], al
01BCC46F: 41f6c660 test r14b, 0x60
01BCC473: 7429 je 0x1bcc49e
01BCC475: 488b0ddcf7be0c mov rcx, qword ptr [rip + 0xcbef7dc]
01BCC47C: 0fb75312 movzx edx, word ptr [rbx + 0x12]
01BCC480: 488b4510 mov rax, qword ptr [rbp + 0x10]
01BCC484: 488b4cd1f8 mov rcx, qword ptr [rcx + rdx*8 - 8]
01BCC489: c5f81000 vmovups xmm0, xmmword ptr [rax]
01BCC48D: 0fb75168 movzx edx, word ptr [rcx + 0x68]
01BCC491: 488d1492 lea rdx, [rdx + rdx*4]
01BCC495: c1e204 shl edx, 4
01BCC498: c5f81144116c vmovups xmmword ptr [rcx + rdx + 0x6c], xmm0
01BCC49E: 488b0503db8108 mov rax, qword ptr [rip + 0x881db03]
01BCC4A5: 488b00 mov rax, qword ptr [rax]
01BCC4A8: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
01BCC4AC: 7526 jne 0x1bcc4d4
01BCC4AE: 4883c418 add rsp, 0x18
01BCC4B2: 5b pop rbx
01BCC4B3: 415c pop r12
01BCC4B5: 415d pop r13
01BCC4B7: 415e pop r14
01BCC4B9: 415f pop r15
01BCC4BB: 5d pop rbp
01BCC4BC: c3 ret
01BCC4BD: fec8 dec al
01BCC4BF: 488d157a172c08 lea rdx, [rip + 0x82c177a]
01BCC4C6: 0fb6c0 movzx eax, al
01BCC4C9: 8b3482 mov esi, dword ptr [rdx + rax*4]
01BCC4CC: c1ee03 shr esi, 3
01BCC4CF: e91dffffff jmp 0x1bcc3f1
01BCC4D4: e827c53907 call 0x8f68a00
01BCC4D9: 0f0b ud2
