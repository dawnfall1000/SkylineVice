0384B542 498b9c2418210100 mov rbx, qword ptr [r12 + 0x12118]
0384B54A 8b03 mov eax, dword ptr [rbx]
0384B54C 4c8b6c2418 mov r13, qword ptr [rsp + 0x18]
0384B551 a90000000c test eax, 0xc000000
0384B556 753e jne 0x384b596
0384B558 8b05ca8a3507 mov eax, dword ptr [rip + 0x7358aca]
0384B55E 8b0b mov ecx, dword ptr [rbx]
0384B560 0fb6cd movzx ecx, ch
0384B563 d1e8 shr eax, 1
0384B565 39c1 cmp ecx, eax
0384B567 0f872d040000 ja 0x384b99a
0384B56D 418b842438210100 mov eax, dword ptr [r12 + 0x12138]
0384B575 418b8c2440210100 mov ecx, dword ptr [r12 + 0x12140]
0384B57D 31d2 xor edx, edx
0384B57F 412b8c243c210100 sub ecx, dword ptr [r12 + 0x1213c]
0384B587 0f42d0 cmovb edx, eax
0384B58A d1e8 shr eax, 1
0384B58C 01d1 add ecx, edx
0384B58E 39c1 cmp ecx, eax
0384B590 0f8704040000 ja 0x384b99a
0384B596 48833d22e7b90600 cmp qword ptr [rip + 0x6b9e722], 0
0384B59E 7405 je 0x384b5a5
0384B5A0 e85b4a7bfc call 0
0384B5A5 488b05843b6c08 mov rax, qword ptr [rip + 0x86c3b84]
0384B5AC 4c8b7c2440 mov r15, qword ptr [rsp + 0x40]
0384B5B1 4c8ba424a0000000 mov r12, qword ptr [rsp + 0xa0]
0384B5B9 488b5008 mov rdx, qword ptr [rax + 8]
0384B5BD 4885d2 test rdx, rdx
0384B5C0 7440 je 0x384b602
0384B5C2 0fb74a12 movzx ecx, word ptr [rdx + 0x12]
0384B5C6 ffc9 dec ecx
0384B5C8 663b0d8106f70a cmp cx, word ptr [rip + 0xaf70681]
0384B5CF 7331 jae 0x384b602
0384B5D1 64488b0c2500000000 mov rcx, qword ptr fs:[0]
0384B5DA 8b7018 mov esi, dword ptr [rax + 0x18]
0384B5DD 488bb9d8ffffff mov rdi, qword ptr [rcx - 0x28]
0384B5E4 8b481c mov ecx, dword ptr [rax + 0x1c]
0384B5E7 48c1e120 shl rcx, 0x20
0384B5EB c6872421010001 mov byte ptr [rdi + 0x12124], 1
0384B5F2 4809f1 or rcx, rsi
0384B5F5 31f6 xor esi, esi
0384B5F7 41b88f000000 mov r8d, 0x8f
0384B5FD e88e429ffc call 0x23f890
