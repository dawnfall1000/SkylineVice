# ELF SHA256 8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a
042D7047: e8d4084cff                       call 0x3797920
042D704C: 488d051d3bf901                   lea rax, [rip + 0x1f93b1d]
042D7053: 488d1576a2d2fb                   lea rdx, [rip - 0x42d5d8a]
042D705A: 488d0d6fa2d2fb                   lea rcx, [rip - 0x42d5d91]
042D7061: 4c896d98                         mov qword ptr [rbp - 0x68], r13
042D7065: 498b9e78efffff                   mov rbx, qword ptr [r14 - 0x1088]
042D706C: be279b6bfd                       mov esi, 0xfd6b9b27
042D7071: 488945a0                         mov qword ptr [rbp - 0x60], rax
042D7075: 488955a8                         mov qword ptr [rbp - 0x58], rdx
042D7079: 48894db0                         mov qword ptr [rbp - 0x50], rcx
042D707D: c5fc104598                       vmovups ymm0, ymmword ptr [rbp - 0x68]
042D7082: 4889df                           mov rdi, rbx
042D7085: c5fc110424                       vmovups ymmword ptr [rsp], ymm0
042D708A: e8016b56fe                       call 0x283db90
