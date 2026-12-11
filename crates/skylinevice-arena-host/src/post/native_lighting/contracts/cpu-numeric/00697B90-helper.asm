00697B90 55                             push rbp
00697B91 4889e5                         mov rbp, rsp
00697B94 4156                           push r14
00697B96 53                             push rbx
00697B97 81e7ffffff1f                   and edi, 0x1fffffff
00697B9D 0f8412010000                   je 0x697cb5
00697BA3 488b05c6f3eb0d                 mov rax, qword ptr [rip + 0xdebf3c6]
00697BAA 4885c0                         test rax, rax
00697BAD 0f8402010000                   je 0x697cb5
00697BB3 ffcf                           dec edi
00697BB5 48c1e704                       shl rdi, 4
00697BB9 488d5c3808                     lea rbx, [rax + rdi + 8]
00697BBE 8b03                           mov eax, dword ptr [rbx]
00697BC0 4825ffff0300                   and rax, 0x3ffff
00697BC6 0f84e2000000                   je 0x697cae
00697BCC 488b0dadf3eb0d                 mov rcx, qword ptr [rip + 0xdebf3ad]
00697BD3 488d0440                       lea rax, [rax + rax*2]
00697BD7 c1e004                         shl eax, 4
00697BDA 488d5401d0                     lea rdx, [rcx + rax - 0x30]
00697BDF 4883c1d0                       add rcx, -0x30
00697BE3 31c0                           xor eax, eax
00697BE5 483b32                         cmp rsi, qword ptr [rdx]
00697BE8 7310                           jae 0x697bfa
00697BEA 0fb77a20                       movzx edi, word ptr [rdx + 0x20]
00697BEE 0fb65224                       movzx edx, byte ptr [rdx + 0x24]
00697BF2 83e203                         and edx, 3
00697BF5 c1e210                         shl edx, 0x10
00697BF8 eb17                           jmp 0x697c11
00697BFA 0fb67a25                       movzx edi, byte ptr [rdx + 0x25]
00697BFE 483b34fa                       cmp rsi, qword ptr [rdx + rdi*8]
00697C02 7624                           jbe 0x697c28
00697C04 0fb77a22                       movzx edi, word ptr [rdx + 0x22]
00697C08 8b5224                         mov edx, dword ptr [rdx + 0x24]
00697C0B 83e20c                         and edx, 0xc
00697C0E c1e20e                         shl edx, 0xe
00697C11 09fa                           or edx, edi
00697C13 0f8497000000                   je 0x697cb0
00697C19 89d2                           mov edx, edx
00697C1B 488d1452                       lea rdx, [rdx + rdx*2]
00697C1F 48c1e204                       shl rdx, 4
00697C23 4801ca                         add rdx, rcx
00697C26 ebbd                           jmp 0x697be5
00697C28 48ffc7                         inc rdi
00697C2B 31c0                           xor eax, eax
00697C2D 31c9                           xor ecx, ecx
00697C2F 483934ca                       cmp qword ptr [rdx + rcx*8], rsi
00697C33 740a                           je 0x697c3f
00697C35 48ffc1                         inc rcx
00697C38 4839cf                         cmp rdi, rcx
00697C3B 7473                           je 0x697cb0
00697C3D ebf0                           jmp 0x697c2f
00697C3F 0fb7544a26                     movzx edx, word ptr [rdx + rcx*2 + 0x26]
00697C44 31c0                           xor eax, eax
00697C46 6685d2                         test dx, dx
00697C49 7465                           je 0x697cb0
00697C4B 488b0d26f3eb0d                 mov rcx, qword ptr [rip + 0xdebf326]
00697C52 4885c9                         test rcx, rcx
00697C55 7459                           je 0x697cb0
00697C57 0fb7c2                         movzx eax, dx
00697C5A 488d158f8bec0d                 lea rdx, [rip + 0xdec8b8f]
00697C61 ffc8                           dec eax
00697C63 48c1e004                       shl rax, 4
00697C67 8b4c0104                       mov ecx, dword ptr [rcx + rax + 4]
00697C6B b80f080000                     mov eax, 0x80f
00697C70 c4e278f7c1                     bextr eax, ecx, eax
00697C75 488b14c2                       mov rdx, qword ptr [rdx + rax*8]
00697C79 4885d2                         test rdx, rdx
00697C7C 7430                           je 0x697cae
00697C7E 81e1ff7f0000                   and ecx, 0x7fff
00697C84 488b05a5750d0e                 mov rax, qword ptr [rip + 0xe0d75a5]
00697C8B 0fb74cca06                     movzx ecx, word ptr [rdx + rcx*8 + 6]
00697C90 c1e104                         shl ecx, 4
00697C93 8b54080c                       mov edx, dword ptr [rax + rcx + 0xc]
00697C97 0fb674080e                     movzx esi, byte ptr [rax + rcx + 0xe]
00697C9C 4038d6                         cmp sil, dl
00697C9F 0f42d6                         cmovb edx, esi
00697CA2 84d2                           test dl, dl
00697CA4 7408                           je 0x697cae
00697CA6 4801c8                         add rax, rcx
00697CA9 488b00                         mov rax, qword ptr [rax]
00697CAC eb02                           jmp 0x697cb0
00697CAE 31c0                           xor eax, eax
00697CB0 5b                             pop rbx
00697CB1 415e                           pop r14
00697CB3 5d                             pop rbp
00697CB4 c3                             ret
00697CB5 8a05e5f1eb0d                   mov al, byte ptr [rip + 0xdebf1e5]
00697CBB 4989f6                         mov r14, rsi
00697CBE 488d1dd3f1eb0d                 lea rbx, [rip + 0xdebf1d3]
00697CC5 84c0                           test al, al
00697CC7 7408                           je 0x697cd1
00697CC9 4c89f6                         mov rsi, r14
00697CCC e9edfeffff                     jmp 0x697bbe
00697CD1 488d3dc8f1eb0d                 lea rdi, [rip + 0xdebf1c8]
00697CD8 e853e88c08                     call 0x8f66530
00697CDD 85c0                           test eax, eax
00697CDF 74e8                           je 0x697cc9
00697CE1 488d3db8f1eb0d                 lea rdi, [rip + 0xdebf1b8]
00697CE8 c705a6f1eb0d00000000           mov dword ptr [rip + 0xdebf1a6], 0
00697CF2 e849e88c08                     call 0x8f66540
00697CF7 ebd0                           jmp 0x697cc9
