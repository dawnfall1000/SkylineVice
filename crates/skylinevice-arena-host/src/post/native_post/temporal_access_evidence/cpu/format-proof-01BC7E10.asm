01BC80DB: 440fb64510 movzx r8d, byte ptr [rbp + 0x10]
01BC80E0: 448b4da4 mov r9d, dword ptr [rbp - 0x5c]
01BC80E4: 4889df mov rdi, rbx
01BC80E7: c70100000000 mov dword ptr [rcx], 0
01BC80ED: 4885c0 test rax, rax
01BC80F0: 480f44c1 cmove rax, rcx
01BC80F4: 4489e1 mov ecx, r12d
01BC80F7: 8b00 mov eax, dword ptr [rax]
01BC80F9: 894348 mov dword ptr [rbx + 0x48], eax
01BC80FC: 48893424 mov qword ptr [rsp], rsi
01BC8100: 4c89f6 mov rsi, r14
01BC8103: e868420000 call 0x1bcc370
01BC8108: 4c8b2d991e8208 mov r13, qword ptr [rip + 0x8821e99]
01BC810F: eb78 jmp 0x1bc8189
01BC8111: 488b3d9890bc0c mov rdi, qword ptr [rip + 0xcbc9098]
01BC8118: 488b07 mov rax, qword ptr [rdi]
