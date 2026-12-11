014A2AA0 55                             push rbp
014A2AA1 4889e5                         mov rbp, rsp
014A2AA4 4157                           push r15
014A2AA6 4156                           push r14
014A2AA8 4155                           push r13
014A2AAA 4154                           push r12
014A2AAC 53                             push rbx
014A2AAD 4883ec38                       sub rsp, 0x38
014A2AB1 4c8b35f074f408                 mov r14, qword ptr [rip + 0x8f474f0]
014A2AB8 498b06                         mov rax, qword ptr [r14]
014A2ABB 488945d0                       mov qword ptr [rbp - 0x30], rax
014A2ABF 488b4708                       mov rax, qword ptr [rdi + 8]
014A2AC3 48833800                       cmp qword ptr [rax], 0
014A2AC7 741c                           je 0x14a2ae5
014A2AC9 498b06                         mov rax, qword ptr [r14]
014A2ACC 483b45d0                       cmp rax, qword ptr [rbp - 0x30]
014A2AD0 0f8535020000                   jne 0x14a2d0b
014A2AD6 4883c438                       add rsp, 0x38
014A2ADA 5b                             pop rbx
014A2ADB 415c                           pop r12
014A2ADD 415d                           pop r13
014A2ADF 415e                           pop r14
014A2AE1 415f                           pop r15
014A2AE3 5d                             pop rbp
014A2AE4 c3                             ret
014A2AE5 8bb704010000                   mov esi, dword ptr [rdi + 0x104]
014A2AEB 48897db8                       mov qword ptr [rbp - 0x48], rdi
014A2AEF 3bb798000000                   cmp esi, dword ptr [rdi + 0x98]
014A2AF5 7610                           jbe 0x14a2b07
014A2AF7 4881c798000000                 add rdi, 0x98
014A2AFE e86df8ffff                     call 0x14a2370
014A2B03 488b7db8                       mov rdi, qword ptr [rbp - 0x48]
014A2B07 80bfee00000001                 cmp byte ptr [rdi + 0xee], 1
014A2B0E 7521                           jne 0x14a2b31
014A2B10 81bfa8000000ff010000           cmp dword ptr [rdi + 0xa8], 0x1ff
014A2B1A 7715                           ja 0x14a2b31
014A2B1C 4881c7a8000000                 add rdi, 0xa8
014A2B23 be00020000                     mov esi, 0x200
014A2B28 e843f8ffff                     call 0x14a2370
014A2B2D 488b7db8                       mov rdi, qword ptr [rbp - 0x48]
014A2B31 8bb708010000                   mov esi, dword ptr [rdi + 0x108]
014A2B37 3bb7b8000000                   cmp esi, dword ptr [rdi + 0xb8]
014A2B3D 7610                           jbe 0x14a2b4f
014A2B3F 4881c7b8000000                 add rdi, 0xb8
014A2B46 e825f8ffff                     call 0x14a2370
014A2B4B 488b7db8                       mov rdi, qword ptr [rbp - 0x48]
014A2B4F 83bf0c01000000                 cmp dword ptr [rdi + 0x10c], 0
014A2B56 0f846dffffff                   je 0x14a2ac9
014A2B5C 488d872c010000                 lea rax, [rdi + 0x12c]
014A2B63 bb14000000                     mov ebx, 0x14
014A2B68 4531ff                         xor r15d, r15d
014A2B6B 4531ed                         xor r13d, r13d
014A2B6E 488d88b0020000                 lea rcx, [rax + 0x2b0]
014A2B75 480540010000                   add rax, 0x140
014A2B7B 48894da8                       mov qword ptr [rbp - 0x58], rcx
014A2B7F 488945a0                       mov qword ptr [rbp - 0x60], rax
014A2B83 bf58000000                     mov edi, 0x58
014A2B88 e8738bbcfe                     call 0x6b700
014A2B8D 4885c0                         test rax, rax
014A2B90 740d                           je 0x14a2b9f
014A2B92 c5f857c0                       vxorps xmm0, xmm0, xmm0
014A2B96 c5fc114020                     vmovups ymmword ptr [rax + 0x20], ymm0
014A2B9B c5fc1100                       vmovups ymmword ptr [rax], ymm0
014A2B9F 488b4db8                       mov rcx, qword ptr [rbp - 0x48]
014A2BA3 4889c7                         mov rdi, rax
014A2BA6 44896db4                       mov dword ptr [rbp - 0x4c], r13d
014A2BAA 488b5168                       mov rdx, qword ptr [rcx + 0x68]
014A2BAE 4a8904fa                       mov qword ptr [rdx + r15*8], rax
014A2BB2 ba60000000                     mov edx, 0x60
014A2BB7 488b8988000000                 mov rcx, qword ptr [rcx + 0x88]
014A2BBE 428b34b9                       mov esi, dword ptr [rcx + r15*4]
014A2BC2 e8390b1301                     call 0x25d3700
014A2BC7 bf40000000                     mov edi, 0x40
014A2BCC e82f8bbcfe                     call 0x6b700
014A2BD1 4885c0                         test rax, rax
014A2BD4 740d                           je 0x14a2be3
014A2BD6 c5f857c0                       vxorps xmm0, xmm0, xmm0
014A2BDA c5fc114020                     vmovups ymmword ptr [rax + 0x20], ymm0
014A2BDF c5fc1100                       vmovups ymmword ptr [rax], ymm0
014A2BE3 4c8b6db8                       mov r13, qword ptr [rbp - 0x48]
014A2BE7 4889c7                         mov rdi, rax
014A2BEA 31f6                           xor esi, esi
014A2BEC 498b4d78                       mov rcx, qword ptr [r13 + 0x78]
014A2BF0 4a8904f9                       mov qword ptr [rcx + r15*8], rax
014A2BF4 498b8d88000000                 mov rcx, qword ptr [r13 + 0x88]
014A2BFB 428b14b9                       mov edx, dword ptr [rcx + r15*4]
014A2BFF b939000000                     mov ecx, 0x39
014A2C04 e8d7483c02                     call 0x38674e0
014A2C09 498b8588000000                 mov rax, qword ptr [r13 + 0x88]
014A2C10 468b2cb8                       mov r13d, dword ptr [rax + r15*4]
014A2C14 b8ffffff03                     mov eax, 0x3ffffff
014A2C19 4121c5                         and r13d, eax
014A2C1C 48833d7470f40800               cmp qword ptr [rip + 0x8f47074], 0
014A2C24 0f85e8000000                   jne 0x14a2d12
014A2C2A 64488b042500000000             mov rax, qword ptr fs:[0]
014A2C33 8b8810ffffff                   mov ecx, dword ptr [rax - 0xf0]
014A2C39 488b45a0                       mov rax, qword ptr [rbp - 0x60]
014A2C3D f6c106                         test cl, 6
014A2C40 7404                           je 0x14a2c46
014A2C42 488b45a8                       mov rax, qword ptr [rbp - 0x58]
014A2C46 4181e4000000e0                 and r12d, 0xe0000000
014A2C4D 488d75c8                       lea rsi, [rbp - 0x38]
014A2C51 488d55c0                       lea rdx, [rbp - 0x40]
014A2C55 438d8c2500000010               lea ecx, [r13 + r12 + 0x10000000]
014A2C5D 460fb62438                     movzx r12d, byte ptr [rax + r15]
014A2C62 31c0                           xor eax, eax
014A2C64 488945c8                       mov qword ptr [rbp - 0x38], rax
014A2C68 488945c0                       mov qword ptr [rbp - 0x40], rax
014A2C6C 4183e403                       and r12d, 3
014A2C70 41c1e41a                       shl r12d, 0x1a
014A2C74 4109cc                         or r12d, ecx
014A2C77 4489e7                         mov edi, r12d
014A2C7A e8612eedff                     call 0x1375ae0
014A2C7F 488b7dc8                       mov rdi, qword ptr [rbp - 0x38]
014A2C83 e8f8fe7701                     call 0x2c22b80
014A2C88 4889c7                         mov rdi, rax
014A2C8B 4989c5                         mov r13, rax
014A2C8E e83d98feff                     call 0x148c4d0
014A2C93 488b7db8                       mov rdi, qword ptr [rbp - 0x48]
014A2C97 488b4f08                       mov rcx, qword ptr [rdi + 8]
014A2C9B 4a8904f9                       mov qword ptr [rcx + r15*8], rax
014A2C9F 31c9                           xor ecx, ecx
014A2CA1 488b4718                       mov rax, qword ptr [rdi + 0x18]
014A2CA5 48890c58                       mov qword ptr [rax + rbx*2], rcx
014A2CA9 4c896c58f0                     mov qword ptr [rax + rbx*2 - 0x10], r13
014A2CAE 448b6db4                       mov r13d, dword ptr [rbp - 0x4c]
014A2CB2 488b8788000000                 mov rax, qword ptr [rdi + 0x88]
014A2CB9 428b04b8                       mov eax, dword ptr [rax + r15*4]
014A2CBD 4139c5                         cmp r13d, eax
014A2CC0 440f46e8                       cmovbe r13d, eax
014A2CC4 8b870c010000                   mov eax, dword ptr [rdi + 0x10c]
014A2CCA 49ffc7                         inc r15
014A2CCD 4883c334                       add rbx, 0x34
014A2CD1 4939c7                         cmp r15, rax
014A2CD4 0f82a9feffff                   jb 0x14a2b83
014A2CDA 443b6f20                       cmp r13d, dword ptr [rdi + 0x20]
014A2CDE 7610                           jbe 0x14a2cf0
014A2CE0 4883c720                       add rdi, 0x20
014A2CE4 4489ee                         mov esi, r13d
014A2CE7 e8b494feff                     call 0x148c1a0
014A2CEC 488b7db8                       mov rdi, qword ptr [rbp - 0x48]
014A2CF0 443b6f40                       cmp r13d, dword ptr [rdi + 0x40]
014A2CF4 0f86cffdffff                   jbe 0x14a2ac9
014A2CFA 4883c740                       add rdi, 0x40
014A2CFE 4489ee                         mov esi, r13d
014A2D01 e8aa147f01                     call 0x2c941b0
014A2D06 e9befdffff                     jmp 0x14a2ac9
014A2D0B e8f05cac07                     call 0x8f68a00
014A2D10 0f0b                           ud2
014A2D12 e8e9d2b5fe                     call 0
014A2D17 e90effffff                     jmp 0x14a2c2a
