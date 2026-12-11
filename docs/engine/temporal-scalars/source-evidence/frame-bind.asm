0318C870 55 push rbp
0318C871 4889e5 mov rbp, rsp
0318C874 4157 push r15
0318C876 4156 push r14
0318C878 4155 push r13
0318C87A 4154 push r12
0318C87C 53 push rbx
0318C87D 4881ecb8000000 sub rsp, 0xb8
0318C884 488b1d1dd72507 mov rbx, qword ptr [rip + 0x725d71d]
0318C88B 488b03 mov rax, qword ptr [rbx]
0318C88E 488945d0 mov qword ptr [rbp - 0x30], rax
0318C892 488b3d0fa8520b mov rdi, qword ptr [rip + 0xb52a80f]
0318C899 e8e2bd7ffe call 0x1988680
0318C89E 84c0 test al, al
0318C8A0 0f8440100000 je 0x318d8e6
0318C8A6 48833d12d4250700 cmp qword ptr [rip + 0x725d412], 0
0318C8AE 88854fffffff mov byte ptr [rbp - 0xb1], al
0318C8B4 7441 je 0x318c8f7
0318C8B6 e84537e7fc call 0
0318C8BB 64488b042500000000 mov rax, qword ptr fs:[0]
0318C8C4 813da68a260b15eea529 cmp dword ptr [rip + 0xb268aa6], 0x29a5ee15
0318C8CE 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
0318C8D5 7563 jne 0x318c93a
0318C8D7 8a8391210100 mov al, byte ptr [rbx + 0x12191]
0318C8DD 8a0d958a260b mov cl, byte ptr [rip + 0xb268a95]
0318C8E3 fec0 inc al
0318C8E5 888391210100 mov byte ptr [rbx + 0x12191], al
0318C8EB 0fb6c0 movzx eax, al
0318C8EE 888c038d210100 mov byte ptr [rbx + rax + 0x1218d], cl
0318C8F5 eb4a jmp 0x318c941
0318C8F7 64488b0c2500000000 mov rcx, qword ptr fs:[0]
0318C900 813d6a8a260b15eea529 cmp dword ptr [rip + 0xb268a6a], 0x29a5ee15
0318C90A 488b99d8ffffff mov rbx, qword ptr [rcx - 0x28]
0318C911 0f85f0000000 jne 0x318ca07
0318C917 8a8391210100 mov al, byte ptr [rbx + 0x12191]
0318C91D 8a0d558a260b mov cl, byte ptr [rip + 0xb268a55]
0318C923 fec0 inc al
0318C925 888391210100 mov byte ptr [rbx + 0x12191], al
0318C92B 0fb6c0 movzx eax, al
0318C92E 888c038d210100 mov byte ptr [rbx + rax + 0x1218d], cl
0318C935 e9d4000000 jmp 0x318ca0e
0318C93A 0fb68391210100 movzx eax, byte ptr [rbx + 0x12191]
0318C941 80bc038d21010000 cmp byte ptr [rbx + rax + 0x1218d], 0
0318C949 745a je 0x318c9a5
0318C94B 8b05bb24230b mov eax, dword ptr [rip + 0xb2324bb]
0318C951 448b8b38e80100 mov r9d, dword ptr [rbx + 0x1e838]
0318C958 488dbb10260100 lea rdi, [rbx + 0x12610]
0318C95F 41ba01000000 mov r10d, 1
0318C965 be28000000 mov esi, 0x28
0318C96A 31d2 xor edx, edx
0318C96C b901000000 mov ecx, 1
0318C971 41b803000000 mov r8d, 3
0318C977 01c0 add eax, eax
0318C979 49c1e105 shl r9, 5
0318C97D 8d04c0 lea eax, [rax + rax*8]
0318C980 48c1e005 shl rax, 5
0318C984 4803058d24230b add rax, qword ptr [rip + 0xb23248d]
0318C98B 4901c1 add r9, rax
0318C98E 31c0 xor eax, eax
0318C990 50 push rax
0318C991 50 push rax
0318C992 4152 push r10
0318C994 50 push rax
0318C995 6815eea529 push 0x29a5ee15
0318C99A 4152 push r10
0318C99C e89fc5dd05 call 0x8f68f40
0318C9A1 4883c430 add rsp, 0x30
0318C9A5 e85636e7fc call 0
0318C9AA 8a0d08c5f50a mov cl, byte ptr [rip + 0xaf5c508]
0318C9B0 b001 mov al, 1
0318C9B2 f6c101 test cl, 1
0318C9B5 7506 jne 0x318c9bd
0318C9B7 8a05fcc4f50a mov al, byte ptr [rip + 0xaf5c4fc]
0318C9BD 2401 and al, 1
0318C9BF 38052eab290b cmp byte ptr [rip + 0xb29ab2e], al
0318C9C5 7406 je 0x318c9cd
0318C9C7 880526ab290b mov byte ptr [rip + 0xb29ab26], al
0318C9CD 84c0 test al, al
0318C9CF 0f85ed0c0000 jne 0x318d6c2
0318C9D5 833d34ec620b03 cmp dword ptr [rip + 0xb62ec34], 3
0318C9DC 48899d28ffffff mov qword ptr [rbp - 0xd8], rbx
0318C9E3 740e je 0x318c9f3
0318C9E5 8b05c5eb620b mov eax, dword ptr [rip + 0xb62ebc5]
0318C9EB 85c0 test eax, eax
0318C9ED 0f850b0d0000 jne 0x318d6fe
0318C9F3 e878b2bc05 call 0x8d57c70
0318C9F8 e8b32d0c02 call 0x524f7b0
0318C9FD e8fe35e7fc call 0
0318CA02 e9be000000 jmp 0x318cac5
0318CA07 0fb68391210100 movzx eax, byte ptr [rbx + 0x12191]
0318CA0E 80bc038d21010000 cmp byte ptr [rbx + rax + 0x1218d], 0
0318CA16 745a je 0x318ca72
0318CA18 8b05ee23230b mov eax, dword ptr [rip + 0xb2323ee]
0318CA1E 448b8b38e80100 mov r9d, dword ptr [rbx + 0x1e838]
0318CA25 488dbb10260100 lea rdi, [rbx + 0x12610]
0318CA2C 41ba01000000 mov r10d, 1
0318CA32 be28000000 mov esi, 0x28
0318CA37 31d2 xor edx, edx
0318CA39 b901000000 mov ecx, 1
0318CA3E 41b803000000 mov r8d, 3
0318CA44 01c0 add eax, eax
0318CA46 49c1e105 shl r9, 5
0318CA4A 8d04c0 lea eax, [rax + rax*8]
0318CA4D 48c1e005 shl rax, 5
0318CA51 480305c023230b add rax, qword ptr [rip + 0xb2323c0]
0318CA58 4901c1 add r9, rax
0318CA5B 31c0 xor eax, eax
0318CA5D 50 push rax
0318CA5E 50 push rax
0318CA5F 4152 push r10
0318CA61 50 push rax
0318CA62 6815eea529 push 0x29a5ee15
0318CA67 4152 push r10
0318CA69 e8d2c4dd05 call 0x8f68f40
0318CA6E 4883c430 add rsp, 0x30
0318CA72 8a0d40c4f50a mov cl, byte ptr [rip + 0xaf5c440]
0318CA78 b001 mov al, 1
0318CA7A f6c101 test cl, 1
0318CA7D 7506 jne 0x318ca85
0318CA7F 8a0534c4f50a mov al, byte ptr [rip + 0xaf5c434]
0318CA85 2401 and al, 1
0318CA87 380566aa290b cmp byte ptr [rip + 0xb29aa66], al
0318CA8D 7406 je 0x318ca95
0318CA8F 88055eaa290b mov byte ptr [rip + 0xb29aa5e], al
0318CA95 84c0 test al, al
0318CA97 0f85750c0000 jne 0x318d712
0318CA9D 833d6ceb620b03 cmp dword ptr [rip + 0xb62eb6c], 3
0318CAA4 48899d28ffffff mov qword ptr [rbp - 0xd8], rbx
0318CAAB 740e je 0x318cabb
0318CAAD 8b05fdea620b mov eax, dword ptr [rip + 0xb62eafd]
0318CAB3 85c0 test eax, eax
0318CAB5 0f85930c0000 jne 0x318d74e
0318CABB e8b0b1bc05 call 0x8d57c70
0318CAC0 e8eb2c0c02 call 0x524f7b0
0318CAC5 64488b042500000000 mov rax, qword ptr fs:[0]
0318CACE 488b15ebd12507 mov rdx, qword ptr [rip + 0x725d1eb]
0318CAD5 488b358cd22507 mov rsi, qword ptr [rip + 0x725d28c]
0318CADC 4c8b2dedd12507 mov r13, qword ptr [rip + 0x725d1ed]
0318CAE3 488b3deed12507 mov rdi, qword ptr [rip + 0x725d1ee]
0318CAEA 49bf0000000000010000 movabs r15, 0x10000000000
0318CAF4 bb01000000 mov ebx, 1
0318CAF9 4531e4 xor r12d, r12d
0318CAFC 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0318CB03 48898530ffffff mov qword ptr [rbp - 0xd0], rax
0318CB0A 4885d2 test rdx, rdx
0318CB0D 0f85f1000000 jne 0x318cc04
0318CB13 64488b042500000000 mov rax, qword ptr fs:[0]
0318CB1C 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0318CB23 4885c0 test rax, rax
0318CB26 7404 je 0x318cb2c
0318CB28 4c097820 or qword ptr [rax + 0x20], r15
0318CB2C 4885f6 test rsi, rsi
0318CB2F 0f852a010000 jne 0x318cc5f
0318CB35 64488b042500000000 mov rax, qword ptr fs:[0]
0318CB3E 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0318CB45 4885c0 test rax, rax
0318CB48 7404 je 0x318cb4e
0318CB4A 4c097820 or qword ptr [rax + 0x20], r15
0318CB4E 4d85ed test r13, r13
0318CB51 0f8563010000 jne 0x318ccba
0318CB57 64488b042500000000 mov rax, qword ptr fs:[0]
0318CB60 c46219f7f3 shlx r14d, ebx, r12d
0318CB65 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318CB6C 4883f801 cmp rax, 1
0318CB70 754b jne 0x318cbbd
0318CB72 4885ff test rdi, rdi
0318CB75 0f855d010000 jne 0x318ccd8
0318CB7B 4d85ed test r13, r13
0318CB7E 0f850e020000 jne 0x318cd92
0318CB84 64488b0c2500000000 mov rcx, qword ptr fs:[0]
0318CB8D 4c8d056c9eea08 lea r8, [rip + 0x8ea9e6c]
0318CB94 0fb689bcfeffff movzx ecx, byte ptr [rcx - 0x144]
0318CB9B 01c8 add eax, ecx
0318CB9D 45093480 or dword ptr [r8 + rax*4], r14d
0318CBA1 4509748014 or dword ptr [r8 + rax*4 + 0x14], r14d
0318CBA6 4509748028 or dword ptr [r8 + rax*4 + 0x28], r14d
0318CBAB 41ffc4 inc r12d
0318CBAE 4183fc0d cmp r12d, 0xd
0318CBB2 0f8552ffffff jne 0x318cb0a
0318CBB8 e945030000 jmp 0x318cf02
0318CBBD c4c1796ec6 vmovd xmm0, r14d
0318CBC2 c4e27d58c0 vpbroadcastd ymm0, xmm0
0318CBC7 c5fdeb0d319eea08 vpor ymm1, ymm0, ymmword ptr [rip + 0x8ea9e31]
0318CBCF c5fe7f0d299eea08 vmovdqu ymmword ptr [rip + 0x8ea9e29], ymm1
0318CBD7 c5f9eb0d419eea08 vpor xmm1, xmm0, xmmword ptr [rip + 0x8ea9e41]
0318CBDF c5fa7f0d399eea08 vmovdqu xmmword ptr [rip + 0x8ea9e39], xmm1
0318CBE7 c5fa7e0d419eea08 vmovq xmm1, qword ptr [rip + 0x8ea9e41]
0318CBEF c5f1ebc0 vpor xmm0, xmm1, xmm0
0318CBF3 c5f9d605359eea08 vmovq qword ptr [rip + 0x8ea9e35], xmm0
0318CBFB 440935369eea08 or dword ptr [rip + 0x8ea9e36], r14d
0318CC02 eba7 jmp 0x318cbab
0318CC04 4989f6 mov r14, rsi
0318CC07 e8f433e7fc call 0
0318CC0C 64488b042500000000 mov rax, qword ptr fs:[0]
0318CC15 488b3dbcd02507 mov rdi, qword ptr [rip + 0x725d0bc]
0318CC1C 488b159dd02507 mov rdx, qword ptr [rip + 0x725d09d]
0318CC23 4c89f6 mov rsi, r14
0318CC26 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0318CC2E 0f84f8feffff je 0x318cb2c
0318CC34 e8c733e7fc call 0
0318CC39 64488b042500000000 mov rax, qword ptr fs:[0]
0318CC42 488b3d8fd02507 mov rdi, qword ptr [rip + 0x725d08f]
0318CC49 488b1570d02507 mov rdx, qword ptr [rip + 0x725d070]
0318CC50 4c89f6 mov rsi, r14
0318CC53 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0318CC5A e9c9feffff jmp 0x318cb28
0318CC5F 4989f6 mov r14, rsi
0318CC62 e89933e7fc call 0
0318CC67 64488b042500000000 mov rax, qword ptr fs:[0]
0318CC70 488b3d61d02507 mov rdi, qword ptr [rip + 0x725d061]
0318CC77 488b1542d02507 mov rdx, qword ptr [rip + 0x725d042]
0318CC7E 4c89f6 mov rsi, r14
0318CC81 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0318CC89 0f84bffeffff je 0x318cb4e
0318CC8F e86c33e7fc call 0
0318CC94 64488b042500000000 mov rax, qword ptr fs:[0]
0318CC9D 488b3d34d02507 mov rdi, qword ptr [rip + 0x725d034]
0318CCA4 488b1515d02507 mov rdx, qword ptr [rip + 0x725d015]
0318CCAB 4c89f6 mov rsi, r14
0318CCAE 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0318CCB5 e990feffff jmp 0x318cb4a
0318CCBA 4989f6 mov r14, rsi
0318CCBD e83e33e7fc call 0
0318CCC2 488b3d0fd02507 mov rdi, qword ptr [rip + 0x725d00f]
0318CCC9 488b15f0cf2507 mov rdx, qword ptr [rip + 0x725cff0]
0318CCD0 4c89f6 mov rsi, r14
0318CCD3 e97ffeffff jmp 0x318cb57
0318CCD8 e82333e7fc call 0
0318CCDD 64488b042500000000 mov rax, qword ptr fs:[0]
0318CCE6 0fb680bcfeffff movzx eax, byte ptr [rax - 0x144]
0318CCED 48898540ffffff mov qword ptr [rbp - 0xc0], rax
0318CCF4 4d85ed test r13, r13
0318CCF7 0f8554010000 jne 0x318ce51
0318CCFD 64488b042500000000 mov rax, qword ptr fs:[0]
0318CD06 488b8d40ffffff mov rcx, qword ptr [rbp - 0xc0]
0318CD0D 488d15ec9cea08 lea rdx, [rip + 0x8ea9cec]
0318CD14 48898538ffffff mov qword ptr [rbp - 0xc8], rax
0318CD1B 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318CD22 01c1 add ecx, eax
0318CD24 4409348a or dword ptr [rdx + rcx*4], r14d
0318CD28 e8d332e7fc call 0
0318CD2D 488b8d38ffffff mov rcx, qword ptr [rbp - 0xc8]
0318CD34 488d15c59cea08 lea rdx, [rip + 0x8ea9cc5]
0318CD3B 0fb681bcfeffff movzx eax, byte ptr [rcx - 0x144]
0318CD42 0fb68908fcffff movzx ecx, byte ptr [rcx - 0x3f8]
0318CD49 01c1 add ecx, eax
0318CD4B 4409748a14 or dword ptr [rdx + rcx*4 + 0x14], r14d
0318CD50 e8ab32e7fc call 0
0318CD55 488b8d38ffffff mov rcx, qword ptr [rbp - 0xc8]
0318CD5C 488d159d9cea08 lea rdx, [rip + 0x8ea9c9d]
0318CD63 0fb681bcfeffff movzx eax, byte ptr [rcx - 0x144]
0318CD6A 0fb68908fcffff movzx ecx, byte ptr [rcx - 0x3f8]
0318CD71 01c1 add ecx, eax
0318CD73 4409748a28 or dword ptr [rdx + rcx*4 + 0x28], r14d
0318CD78 488b1541cf2507 mov rdx, qword ptr [rip + 0x725cf41]
0318CD7F 488b35e2cf2507 mov rsi, qword ptr [rip + 0x725cfe2]
0318CD86 488b3d4bcf2507 mov rdi, qword ptr [rip + 0x725cf4b]
0318CD8D e919feffff jmp 0x318cbab
0318CD92 64488b042500000000 mov rax, qword ptr fs:[0]
0318CD9B 48898538ffffff mov qword ptr [rbp - 0xc8], rax
0318CDA2 0fb680bcfeffff movzx eax, byte ptr [rax - 0x144]
0318CDA9 898540ffffff mov dword ptr [rbp - 0xc0], eax
0318CDAF e84c32e7fc call 0
0318CDB4 488b9538ffffff mov rdx, qword ptr [rbp - 0xc8]
0318CDBB 488d0d3e9cea08 lea rcx, [rip + 0x8ea9c3e]
0318CDC2 0fb68208fcffff movzx eax, byte ptr [rdx - 0x3f8]
0318CDC9 038540ffffff add eax, dword ptr [rbp - 0xc0]
0318CDCF 44093481 or dword ptr [rcx + rax*4], r14d
0318CDD3 0fb682bcfeffff movzx eax, byte ptr [rdx - 0x144]
0318CDDA 898540ffffff mov dword ptr [rbp - 0xc0], eax
0318CDE0 e81b32e7fc call 0
0318CDE5 488b8d38ffffff mov rcx, qword ptr [rbp - 0xc8]
0318CDEC 488d150d9cea08 lea rdx, [rip + 0x8ea9c0d]
0318CDF3 0fb68108fcffff movzx eax, byte ptr [rcx - 0x3f8]
0318CDFA 038540ffffff add eax, dword ptr [rbp - 0xc0]
0318CE00 4409748214 or dword ptr [rdx + rax*4 + 0x14], r14d
0318CE05 0fb681bcfeffff movzx eax, byte ptr [rcx - 0x144]
0318CE0C 898540ffffff mov dword ptr [rbp - 0xc0], eax
0318CE12 e8e931e7fc call 0
0318CE17 488b8538ffffff mov rax, qword ptr [rbp - 0xc8]
0318CE1E 488d0ddb9bea08 lea rcx, [rip + 0x8ea9bdb]
0318CE25 488b3dacce2507 mov rdi, qword ptr [rip + 0x725ceac]
0318CE2C 488b3535cf2507 mov rsi, qword ptr [rip + 0x725cf35]
0318CE33 488b1586ce2507 mov rdx, qword ptr [rip + 0x725ce86]
0318CE3A 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318CE41 038540ffffff add eax, dword ptr [rbp - 0xc0]
0318CE47 4409748128 or dword ptr [rcx + rax*4 + 0x28], r14d
0318CE4C e95afdffff jmp 0x318cbab
0318CE51 e8aa31e7fc call 0
0318CE56 64488b042500000000 mov rax, qword ptr fs:[0]
0318CE5F 488b8d40ffffff mov rcx, qword ptr [rbp - 0xc0]
0318CE66 488d15939bea08 lea rdx, [rip + 0x8ea9b93]
0318CE6D 48898538ffffff mov qword ptr [rbp - 0xc8], rax
0318CE74 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318CE7B 01c1 add ecx, eax
0318CE7D 4409348a or dword ptr [rdx + rcx*4], r14d
0318CE81 e87a31e7fc call 0
0318CE86 488b8538ffffff mov rax, qword ptr [rbp - 0xc8]
0318CE8D 0fb680bcfeffff movzx eax, byte ptr [rax - 0x144]
0318CE94 898540ffffff mov dword ptr [rbp - 0xc0], eax
0318CE9A e86131e7fc call 0
0318CE9F 488b8538ffffff mov rax, qword ptr [rbp - 0xc8]
0318CEA6 488d0d539bea08 lea rcx, [rip + 0x8ea9b53]
0318CEAD 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318CEB4 038540ffffff add eax, dword ptr [rbp - 0xc0]
0318CEBA 4409748114 or dword ptr [rcx + rax*4 + 0x14], r14d
0318CEBF e83c31e7fc call 0
0318CEC4 488b8538ffffff mov rax, qword ptr [rbp - 0xc8]
0318CECB 0fb680bcfeffff movzx eax, byte ptr [rax - 0x144]
0318CED2 898540ffffff mov dword ptr [rbp - 0xc0], eax
0318CED8 e82331e7fc call 0
0318CEDD 488b8538ffffff mov rax, qword ptr [rbp - 0xc8]
0318CEE4 488d0d159bea08 lea rcx, [rip + 0x8ea9b15]
0318CEEB 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318CEF2 038540ffffff add eax, dword ptr [rbp - 0xc0]
0318CEF8 4409748128 or dword ptr [rcx + rax*4 + 0x28], r14d
0318CEFD e976feffff jmp 0x318cd78
0318CF02 48833dcecd250700 cmp qword ptr [rip + 0x725cdce], 0
0318CF0A 7405 je 0x318cf11
0318CF0C e8ef30e7fc call 0
0318CF11 64488b042500000000 mov rax, qword ptr fs:[0]
0318CF1A 48833daecd250700 cmp qword ptr [rip + 0x725cdae], 0
0318CF22 4c8bad30ffffff mov r13, qword ptr [rbp - 0xd0]
0318CF29 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0318CF30 7405 je 0x318cf37
0318CF32 e8c930e7fc call 0
0318CF37 64488b042500000000 mov rax, qword ptr fs:[0]
0318CF40 48833d90cd250700 cmp qword ptr [rip + 0x725cd90], 0
0318CF48 440fb6a008fcffff movzx r12d, byte ptr [rax - 0x3f8]
0318CF50 7405 je 0x318cf57
0318CF52 e8a930e7fc call 0
0318CF57 64488b042500000000 mov rax, qword ptr fs:[0]
0318CF60 48833d68cd250700 cmp qword ptr [rip + 0x725cd68], 0
0318CF68 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0318CF70 7405 je 0x318cf77
0318CF72 e88930e7fc call 0
0318CF77 64488b042500000000 mov rax, qword ptr fs:[0]
0318CF80 488d0d799aea08 lea rcx, [rip + 0x8ea9a79]
0318CF87 4101dc add r12d, ebx
0318CF8A 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318CF91 4101c6 add r14d, eax
0318CF94 42f604b101 test byte ptr [rcx + r14*4], 1
0318CF99 0f84a7000000 je 0x318d046
0318CF9F 0fb71df29aea08 movzx ebx, word ptr [rip + 0x8ea9af2]
0318CFA6 4885db test rbx, rbx
0318CFA9 0f94c0 sete al
0318CFAC 4d85ed test r13, r13
0318CFAF 0f94c1 sete cl
0318CFB2 08c1 or cl, al
0318CFB4 7545 jne 0x318cffb
0318CFB6 4189df mov r15d, ebx
0318CFB9 4489e0 mov eax, r12d
0318CFBC 4c8d35ed51ea08 lea r14, [rip + 0x8ea51ed]
0318CFC3 4c89ef mov rdi, r13
0318CFC6 31d2 xor edx, edx
0318CFC8 41c1ef02 shr r15d, 2
0318CFCC c1e007 shl eax, 7
0318CFCF 4c89fe mov rsi, r15
0318CFD2 4901c6 add r14, rax
0318CFD5 e8f6107afd call 0x92e0d0
0318CFDA 80e303 and bl, 3
0318CFDD b801000000 mov eax, 1
0318CFE2 4f8974fd40 mov qword ptr [r13 + r15*8 + 0x40], r14
0318CFE7 6643c7847d006200008000 mov word ptr [r13 + r15*2 + 0x6200], 0x80
0318CFF2 c4e2e1f7c0 shlx rax, rax, rbx
0318CFF7 49094520 or qword ptr [r13 + 0x20], rax
0318CFFB 48833dd5cc250700 cmp qword ptr [rip + 0x725ccd5], 0
0318D003 7405 je 0x318d00a
0318D005 e8f62fe7fc call 0
0318D00A 64488b042500000000 mov rax, qword ptr fs:[0]
0318D013 48833db5cc250700 cmp qword ptr [rip + 0x725ccb5], 0
0318D01B 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0318D022 7405 je 0x318d029
0318D024 e8d72fe7fc call 0
0318D029 64488b042500000000 mov rax, qword ptr fs:[0]
0318D032 488d0dc799ea08 lea rcx, [rip + 0x8ea99c7]
0318D039 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318D040 01c3 add ebx, eax
0318D042 802499fe and byte ptr [rcx + rbx*4], 0xfe
0318D046 48833d8acc250700 cmp qword ptr [rip + 0x725cc8a], 0
0318D04E 7405 je 0x318d055
0318D050 e8ab2fe7fc call 0
0318D055 64488b042500000000 mov rax, qword ptr fs:[0]
0318D05E 48833d6acc250700 cmp qword ptr [rip + 0x725cc6a], 0
0318D066 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0318D06D 7405 je 0x318d074
0318D06F e88c2fe7fc call 0
0318D074 64488b042500000000 mov rax, qword ptr fs:[0]
0318D07D 488d0d7c99ea08 lea rcx, [rip + 0x8ea997c]
0318D084 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318D08B 01c3 add ebx, eax
0318D08D f6049902 test byte ptr [rcx + rbx*4], 2
0318D091 0f84ae000000 je 0x318d145
0318D097 0fb71dfc99ea08 movzx ebx, word ptr [rip + 0x8ea99fc]
0318D09E 4885db test rbx, rbx
0318D0A1 0f94c0 sete al
0318D0A4 4d85ed test r13, r13
0318D0A7 0f94c1 sete cl
0318D0AA 08c1 or cl, al
0318D0AC 754c jne 0x318d0fa
0318D0AE 4489e1 mov ecx, r12d
0318D0B1 4189df mov r15d, ebx
0318D0B4 4489e0 mov eax, r12d
0318D0B7 4c8d357253ea08 lea r14, [rip + 0x8ea5372]
0318D0BE 4c89ef mov rdi, r13
0318D0C1 31d2 xor edx, edx
0318D0C3 c1e106 shl ecx, 6
0318D0C6 41c1ef02 shr r15d, 2
0318D0CA 488d0481 lea rax, [rcx + rax*4]
0318D0CE 4c89fe mov rsi, r15
0318D0D1 4901c6 add r14, rax
0318D0D4 e8f70f7afd call 0x92e0d0
0318D0D9 80e303 and bl, 3
0318D0DC b801000000 mov eax, 1
0318D0E1 4f8974fd40 mov qword ptr [r13 + r15*8 + 0x40], r14
0318D0E6 6643c7847d006200004400 mov word ptr [r13 + r15*2 + 0x6200], 0x44
0318D0F1 c4e2e1f7c0 shlx rax, rax, rbx
0318D0F6 49094520 or qword ptr [r13 + 0x20], rax
0318D0FA 48833dd6cb250700 cmp qword ptr [rip + 0x725cbd6], 0
0318D102 7405 je 0x318d109
0318D104 e8f72ee7fc call 0
0318D109 64488b042500000000 mov rax, qword ptr fs:[0]
0318D112 48833db6cb250700 cmp qword ptr [rip + 0x725cbb6], 0
0318D11A 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0318D121 7405 je 0x318d128
0318D123 e8d82ee7fc call 0
0318D128 64488b042500000000 mov rax, qword ptr fs:[0]
0318D131 488d0dc898ea08 lea rcx, [rip + 0x8ea98c8]
0318D138 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318D13F 01c3 add ebx, eax
0318D141 802499fd and byte ptr [rcx + rbx*4], 0xfd
0318D145 48833d8bcb250700 cmp qword ptr [rip + 0x725cb8b], 0
0318D14D 7405 je 0x318d154
0318D14F e8ac2ee7fc call 0
0318D154 64488b042500000000 mov rax, qword ptr fs:[0]
0318D15D 48833d6bcb250700 cmp qword ptr [rip + 0x725cb6b], 0
0318D165 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0318D16C 7405 je 0x318d173
0318D16E e88d2ee7fc call 0
0318D173 64488b042500000000 mov rax, qword ptr fs:[0]
0318D17C 488d0d7d98ea08 lea rcx, [rip + 0x8ea987d]
0318D183 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318D18A 01c3 add ebx, eax
0318D18C f6049904 test byte ptr [rcx + rbx*4], 4
0318D190 0f84ab000000 je 0x318d241
0318D196 0fb71dff98ea08 movzx ebx, word ptr [rip + 0x8ea98ff]
0318D19D 4885db test rbx, rbx
0318D1A0 0f94c0 sete al
0318D1A3 4d85ed test r13, r13
0318D1A6 0f94c1 sete cl
0318D1A9 08c1 or cl, al
0318D1AB 7549 jne 0x318d1f6
0318D1AD 4489e0 mov eax, r12d
0318D1B0 4189df mov r15d, ebx
0318D1B3 4c8d35d653ea08 lea r14, [rip + 0x8ea53d6]
0318D1BA 4c89ef mov rdi, r13
0318D1BD 31d2 xor edx, edx
0318D1BF 4869c054010000 imul rax, rax, 0x154
0318D1C6 41c1ef02 shr r15d, 2
0318D1CA 4c89fe mov rsi, r15
0318D1CD 4901c6 add r14, rax
0318D1D0 e8fb0e7afd call 0x92e0d0
0318D1D5 80e303 and bl, 3
0318D1D8 b801000000 mov eax, 1
0318D1DD 4f8974fd40 mov qword ptr [r13 + r15*8 + 0x40], r14
0318D1E2 6643c7847d006200005401 mov word ptr [r13 + r15*2 + 0x6200], 0x154
0318D1ED c4e2e1f7c0 shlx rax, rax, rbx
0318D1F2 49094520 or qword ptr [r13 + 0x20], rax
0318D1F6 48833ddaca250700 cmp qword ptr [rip + 0x725cada], 0
0318D1FE 7405 je 0x318d205
0318D200 e8fb2de7fc call 0
0318D205 64488b042500000000 mov rax, qword ptr fs:[0]
0318D20E 48833dbaca250700 cmp qword ptr [rip + 0x725caba], 0
0318D216 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0318D21D 7405 je 0x318d224
0318D21F e8dc2de7fc call 0
0318D224 64488b042500000000 mov rax, qword ptr fs:[0]
0318D22D 488d0dcc97ea08 lea rcx, [rip + 0x8ea97cc]
0318D234 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318D23B 01c3 add ebx, eax
0318D23D 802499fb and byte ptr [rcx + rbx*4], 0xfb
0318D241 48833d8fca250700 cmp qword ptr [rip + 0x725ca8f], 0
0318D249 7405 je 0x318d250
0318D24B e8b02de7fc call 0
0318D250 64488b042500000000 mov rax, qword ptr fs:[0]
0318D259 48833d6fca250700 cmp qword ptr [rip + 0x725ca6f], 0
0318D261 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0318D268 7405 je 0x318d26f
0318D26A e8912de7fc call 0
0318D26F 64488b042500000000 mov rax, qword ptr fs:[0]
0318D278 488d0d8197ea08 lea rcx, [rip + 0x8ea9781]
0318D27F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318D286 01c3 add ebx, eax
0318D288 f644990101 test byte ptr [rcx + rbx*4 + 1], 1
0318D28D 0f84b0000000 je 0x318d343
0318D293 0fb7058c98ea08 movzx eax, word ptr [rip + 0x8ea988c]
0318D29A 4d85ed test r13, r13
0318D29D 0f95c1 setne cl
0318D2A0 6685c0 test ax, ax
0318D2A3 0f95c2 setne dl
0318D2A6 20ca and dl, cl
0318D2A8 80fa01 cmp dl, 1
0318D2AB 754a jne 0x318d2f7
0318D2AD 0fb7d8 movzx ebx, ax
0318D2B0 4489e0 mov eax, r12d
0318D2B3 488d0d468eea08 lea rcx, [rip + 0x8ea8e46]
0318D2BA 4c89ef mov rdi, r13
0318D2BD 31d2 xor edx, edx
0318D2BF 4189df mov r15d, ebx
0318D2C2 488d0440 lea rax, [rax + rax*2]
0318D2C6 41c1ef02 shr r15d, 2
0318D2CA 4c89fe mov rsi, r15
0318D2CD 4c8d3481 lea r14, [rcx + rax*4]
0318D2D1 e8fa0d7afd call 0x92e0d0
0318D2D6 80e303 and bl, 3
0318D2D9 b801000000 mov eax, 1
0318D2DE 4f8974fd40 mov qword ptr [r13 + r15*8 + 0x40], r14
0318D2E3 6643c7847d006200000c00 mov word ptr [r13 + r15*2 + 0x6200], 0xc
0318D2EE c4e2e1f7c0 shlx rax, rax, rbx
0318D2F3 49094520 or qword ptr [r13 + 0x20], rax
0318D2F7 48833dd9c9250700 cmp qword ptr [rip + 0x725c9d9], 0
0318D2FF 7405 je 0x318d306
0318D301 e8fa2ce7fc call 0
0318D306 64488b042500000000 mov rax, qword ptr fs:[0]
0318D30F 48833db9c9250700 cmp qword ptr [rip + 0x725c9b9], 0
0318D317 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0318D31E 7405 je 0x318d325
0318D320 e8db2ce7fc call 0
0318D325 64488b042500000000 mov rax, qword ptr fs:[0]
0318D32E 488d0dcb96ea08 lea rcx, [rip + 0x8ea96cb]
0318D335 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318D33C 01c3 add ebx, eax
0318D33E 80649901fe and byte ptr [rcx + rbx*4 + 1], 0xfe
0318D343 48833d8dc9250700 cmp qword ptr [rip + 0x725c98d], 0
0318D34B 7405 je 0x318d352
0318D34D e8ae2ce7fc call 0
0318D352 64488b042500000000 mov rax, qword ptr fs:[0]
0318D35B 48833d6dc9250700 cmp qword ptr [rip + 0x725c96d], 0
0318D363 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0318D36A 7405 je 0x318d371
0318D36C e88f2ce7fc call 0
0318D371 64488b042500000000 mov rax, qword ptr fs:[0]
0318D37A 488d0d7f96ea08 lea rcx, [rip + 0x8ea967f]
0318D381 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318D388 01c3 add ebx, eax
0318D38A f644990108 test byte ptr [rcx + rbx*4 + 1], 8
0318D38F 0f84ac000000 je 0x318d441
0318D395 0fb71d0297ea08 movzx ebx, word ptr [rip + 0x8ea9702]
0318D39C 4885db test rbx, rbx
0318D39F 0f94c0 sete al
0318D3A2 4d85ed test r13, r13
0318D3A5 0f94c1 sete cl
0318D3A8 08c1 or cl, al
0318D3AA 7549 jne 0x318d3f5
0318D3AC 4489e0 mov eax, r12d
0318D3AF 4189df mov r15d, ebx
0318D3B2 4c8d35878dea08 lea r14, [rip + 0x8ea8d87]
0318D3B9 4c89ef mov rdi, r13
0318D3BC 31d2 xor edx, edx
0318D3BE 488d04c0 lea rax, [rax + rax*8]
0318D3C2 41c1ef02 shr r15d, 2
0318D3C6 4c89fe mov rsi, r15
0318D3C9 c1e005 shl eax, 5
0318D3CC 4901c6 add r14, rax
0318D3CF e8fc0c7afd call 0x92e0d0
0318D3D4 80e303 and bl, 3
0318D3D7 b801000000 mov eax, 1
0318D3DC 4f8974fd40 mov qword ptr [r13 + r15*8 + 0x40], r14
0318D3E1 6643c7847d006200002001 mov word ptr [r13 + r15*2 + 0x6200], 0x120
0318D3EC c4e2e1f7c0 shlx rax, rax, rbx
0318D3F1 49094520 or qword ptr [r13 + 0x20], rax
0318D3F5 48833ddbc8250700 cmp qword ptr [rip + 0x725c8db], 0
0318D3FD 7405 je 0x318d404
0318D3FF e8fc2be7fc call 0
0318D404 64488b042500000000 mov rax, qword ptr fs:[0]
0318D40D 48833dbbc8250700 cmp qword ptr [rip + 0x725c8bb], 0
0318D415 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0318D41C 7405 je 0x318d423
0318D41E e8dd2be7fc call 0
0318D423 64488b042500000000 mov rax, qword ptr fs:[0]
0318D42C 488d0dcd95ea08 lea rcx, [rip + 0x8ea95cd]
0318D433 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318D43A 01c3 add ebx, eax
0318D43C 80649901f7 and byte ptr [rcx + rbx*4 + 1], 0xf7
0318D441 48833d8fc8250700 cmp qword ptr [rip + 0x725c88f], 0
0318D449 7405 je 0x318d450
0318D44B e8b02be7fc call 0
0318D450 64488b042500000000 mov rax, qword ptr fs:[0]
0318D459 48833d6fc8250700 cmp qword ptr [rip + 0x725c86f], 0
0318D461 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0318D468 7405 je 0x318d46f
0318D46A e8912be7fc call 0
0318D46F 64488b042500000000 mov rax, qword ptr fs:[0]
0318D478 488d0d8195ea08 lea rcx, [rip + 0x8ea9581]
0318D47F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318D486 01c3 add ebx, eax
0318D488 f644990110 test byte ptr [rcx + rbx*4 + 1], 0x10
0318D48D 0f84b5000000 je 0x318d548
0318D493 0fb7059096ea08 movzx eax, word ptr [rip + 0x8ea9690]
0318D49A 4d85ed test r13, r13
0318D49D 0f95c1 setne cl
0318D4A0 6685c0 test ax, ax
0318D4A3 0f95c2 setne dl
0318D4A6 20ca and dl, cl
0318D4A8 80fa01 cmp dl, 1
0318D4AB 754f jne 0x318d4fc
0318D4AD 4489e1 mov ecx, r12d
0318D4B0 0fb7d8 movzx ebx, ax
0318D4B3 4489e0 mov eax, r12d
0318D4B6 4c8d352392ea08 lea r14, [rip + 0x8ea9223]
0318D4BD 4c89ef mov rdi, r13
0318D4C0 31d2 xor edx, edx
0318D4C2 4189df mov r15d, ebx
0318D4C5 c1e106 shl ecx, 6
0318D4C8 488d0481 lea rax, [rcx + rax*4]
0318D4CC 41c1ef02 shr r15d, 2
0318D4D0 4c89fe mov rsi, r15
0318D4D3 4901c6 add r14, rax
0318D4D6 e8f50b7afd call 0x92e0d0
0318D4DB 80e303 and bl, 3
0318D4DE b801000000 mov eax, 1
0318D4E3 4f8974fd40 mov qword ptr [r13 + r15*8 + 0x40], r14
0318D4E8 6643c7847d006200004400 mov word ptr [r13 + r15*2 + 0x6200], 0x44
0318D4F3 c4e2e1f7c0 shlx rax, rax, rbx
0318D4F8 49094520 or qword ptr [r13 + 0x20], rax
0318D4FC 48833dd4c7250700 cmp qword ptr [rip + 0x725c7d4], 0
0318D504 7405 je 0x318d50b
0318D506 e8f52ae7fc call 0
0318D50B 64488b042500000000 mov rax, qword ptr fs:[0]
0318D514 48833db4c7250700 cmp qword ptr [rip + 0x725c7b4], 0
0318D51C 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0318D523 7405 je 0x318d52a
0318D525 e8d62ae7fc call 0
0318D52A 64488b042500000000 mov rax, qword ptr fs:[0]
0318D533 488d0dc694ea08 lea rcx, [rip + 0x8ea94c6]
0318D53A 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318D541 01c3 add ebx, eax
0318D543 80649901ef and byte ptr [rcx + rbx*4 + 1], 0xef
0318D548 4c89ef mov rdi, r13
0318D54B 31f6 xor esi, esi
0318D54D 31d2 xor edx, edx
0318D54F e85ca507fe call 0x1207ab0
0318D554 4c89ef mov rdi, r13
0318D557 e8e4c107fe call 0x1209740
0318D55C 48833d74c7250700 cmp qword ptr [rip + 0x725c774], 0
0318D564 7405 je 0x318d56b
0318D566 e8952ae7fc call 0
0318D56B 64488b042500000000 mov rax, qword ptr fs:[0]
0318D574 48833d54c7250700 cmp qword ptr [rip + 0x725c754], 0
0318D57C 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0318D583 7405 je 0x318d58a
0318D585 e8762ae7fc call 0
0318D58A 64488b042500000000 mov rax, qword ptr fs:[0]
0318D593 488d0d6694ea08 lea rcx, [rip + 0x8ea9466]
0318D59A 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318D5A1 01c3 add ebx, eax
0318D5A3 f6049920 test byte ptr [rcx + rbx*4], 0x20
0318D5A7 0f84b4000000 je 0x318d661
0318D5AD 0fb7057095ea08 movzx eax, word ptr [rip + 0x8ea9570]
0318D5B4 4d85ed test r13, r13
0318D5B7 0f95c1 setne cl
0318D5BA 6685c0 test ax, ax
0318D5BD 0f95c2 setne dl
0318D5C0 20ca and dl, cl
0318D5C2 80fa01 cmp dl, 1
0318D5C5 754f jne 0x318d616
0318D5C7 0fb7d8 movzx ebx, ax
0318D5CA 4489e0 mov eax, r12d
0318D5CD 4c8d355c7eea08 lea r14, [rip + 0x8ea7e5c]
0318D5D4 4c89ef mov rdi, r13
0318D5D7 31d2 xor edx, edx
0318D5D9 4189df mov r15d, ebx
0318D5DC 4869c090020000 imul rax, rax, 0x290
0318D5E3 41c1ef02 shr r15d, 2
0318D5E7 4c89fe mov rsi, r15
0318D5EA 4901c6 add r14, rax
0318D5ED e8de327afd call 0x9308d0
0318D5F2 80e303 and bl, 3
0318D5F5 b800100000 mov eax, 0x1000
0318D5FA 4f89b4fd40550000 mov qword ptr [r13 + r15*8 + 0x5540], r14
0318D602 6643c7847d807000009002 mov word ptr [r13 + r15*2 + 0x7080], 0x290
0318D60D c4e2e1f7c0 shlx rax, rax, rbx
0318D612 49094520 or qword ptr [r13 + 0x20], rax
0318D616 48833dbac6250700 cmp qword ptr [rip + 0x725c6ba], 0
0318D61E 7405 je 0x318d625
0318D620 e8db29e7fc call 0
0318D625 64488b042500000000 mov rax, qword ptr fs:[0]
0318D62E 48833d9ac6250700 cmp qword ptr [rip + 0x725c69a], 0
0318D636 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0318D63D 7405 je 0x318d644
0318D63F e8bc29e7fc call 0
0318D644 64488b042500000000 mov rax, qword ptr fs:[0]
0318D64D 488d0dac93ea08 lea rcx, [rip + 0x8ea93ac]
0318D654 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0318D65B 01c3 add ebx, eax
0318D65D 802499df and byte ptr [rcx + rbx*4], 0xdf
0318D661 48833d57c6250700 cmp qword ptr [rip + 0x725c657], 0
0318D669 7550 jne 0x318d6bb
0318D66B 48631d7a99520b movsxd rbx, dword ptr [rip + 0xb52997a]
0318D672 488d15a7951e09 lea rdx, [rip + 0x91e95a7]
0318D679 4869c3481f0000 imul rax, rbx, 0x1f48
0318D680 4c8d641020 lea r12, [rax + rdx + 0x20]
0318D685 458b6c2404 mov r13d, dword ptr [r12 + 4]
0318D68A 4d85ed test r13, r13
0318D68D 0f8401020000 je 0x318d894
0318D693 64488b0c2500000000 mov rcx, qword ptr fs:[0]
0318D69C 488d44102c lea rax, [rax + rdx + 0x2c]
0318D6A1 49c1e503 shl r13, 3
0318D6A5 4531ff xor r15d, r15d
0318D6A8 48898530ffffff mov qword ptr [rbp - 0xd0], rax
0318D6AF 4c8bb1d8ffffff mov r14, qword ptr [rcx - 0x28]
0318D6B6 e9d3000000 jmp 0x318d78e
0318D6BB e84029e7fc call 0
0318D6C0 eba9 jmp 0x318d66b
0318D6C2 8b05f0de620b mov eax, dword ptr [rip + 0xb62def0]
0318D6C8 83f805 cmp eax, 5
0318D6CB 770e ja 0x318d6db
0318D6CD b926000000 mov ecx, 0x26
0318D6D2 0fa3c1 bt ecx, eax
0318D6D5 0f82faf2ffff jb 0x318c9d5
0318D6DB 833dcede620b04 cmp dword ptr [rip + 0xb62dece], 4
0318D6E2 0f85edf2ffff jne 0x318c9d5
0318D6E8 c705c6de620b01000000 mov dword ptr [rip + 0xb62dec6], 1
0318D6F2 c605e758610b01 mov byte ptr [rip + 0xb6158e7], 1
0318D6F9 e9d7f2ffff jmp 0x318c9d5
0318D6FE 83f803 cmp eax, 3
0318D701 7563 jne 0x318d766
0318D703 c705a3de620b04000000 mov dword ptr [rip + 0xb62dea3], 4
0318D70D e9e1f2ffff jmp 0x318c9f3
0318D712 8b05a0de620b mov eax, dword ptr [rip + 0xb62dea0]
0318D718 83f805 cmp eax, 5
0318D71B 770e ja 0x318d72b
0318D71D b926000000 mov ecx, 0x26
0318D722 0fa3c1 bt ecx, eax
0318D725 0f8272f3ffff jb 0x318ca9d
0318D72B 833d7ede620b04 cmp dword ptr [rip + 0xb62de7e], 4
0318D732 0f8565f3ffff jne 0x318ca9d
0318D738 c70576de620b01000000 mov dword ptr [rip + 0xb62de76], 1
0318D742 c6059758610b01 mov byte ptr [rip + 0xb615897], 1
0318D749 e94ff3ffff jmp 0x318ca9d
0318D74E 83f803 cmp eax, 3
0318D751 0f8546020000 jne 0x318d99d
0318D757 c7054fde620b04000000 mov dword ptr [rip + 0xb62de4f], 4
0318D761 e955f3ffff jmp 0x318cabb
0318D766 e84587bc05 call 0x8d55eb0
0318D76B 833d42de620b00 cmp dword ptr [rip + 0xb62de42], 0
0318D772 b803000000 mov eax, 3
0318D777 7506 jne 0x318d77f
0318D779 8b0591de620b mov eax, dword ptr [rip + 0xb62de91]
0318D77F 89058bde620b mov dword ptr [rip + 0xb62de8b], eax
0318D785 e969f2ffff jmp 0x318c9f3
0318D78A 31d2 xor edx, edx
0318D78C eb62 jmp 0x318d7f0
0318D78E 488b8530ffffff mov rax, qword ptr [rbp - 0xd0]
0318D795 488b1584941e09 mov rdx, qword ptr [rip + 0x91e9484]
0318D79C 428b4c38fc mov ecx, dword ptr [rax + r15 - 4]
0318D7A1 428b0438 mov eax, dword ptr [rax + r15]
0318D7A5 48898538ffffff mov qword ptr [rbp - 0xc8], rax
0318D7AC 48898d40ffffff mov qword ptr [rbp - 0xc0], rcx
0318D7B3 4885d2 test rdx, rdx
0318D7B6 74d2 je 0x318d78a
0318D7B8 0fb74212 movzx eax, word ptr [rdx + 0x12]
0318D7BC ffc8 dec eax
0318D7BE 663b058be4620b cmp ax, word ptr [rip + 0xb62e48b]
0318D7C5 7329 jae 0x318d7f0
0318D7C7 4c89f7 mov rdi, r14
0318D7CA 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
0318D7D4 41b899000000 mov r8d, 0x99
0318D7DA 31f6 xor esi, esi
0318D7DC 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
0318D7E4 e8a7200bfd call 0x23f890
0318D7E9 488b1530941e09 mov rdx, qword ptr [rip + 0x91e9430]
0318D7F0 488b8d40ffffff mov rcx, qword ptr [rbp - 0xc0]
0318D7F7 488d3522941e09 lea rsi, [rip + 0x91e9422]
0318D7FE c5f9efc0 vpxor xmm0, xmm0, xmm0
0318D802 4c89f7 mov rdi, r14
0318D805 89c8 mov eax, ecx
0318D807 488d0c49 lea rcx, [rcx + rcx*2]
0318D80B c1e004 shl eax, 4
0318D80E 48c1e104 shl rcx, 4
0318D812 48038cdeb03e0000 add rcx, qword ptr [rsi + rbx*8 + 0x3eb0]
0318D81A 488bb538ffffff mov rsi, qword ptr [rbp - 0xc8]
0318D821 8d0440 lea eax, [rax + rax*2]
0318D824 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
0318D82C c7459000000000 mov dword ptr [rbp - 0x70], 0
0318D833 48895598 mov qword ptr [rbp - 0x68], rdx
0318D837 488d55b0 lea rdx, [rbp - 0x50]
0318D83B c78550ffffff01000000 mov dword ptr [rbp - 0xb0], 1
0318D845 c5fa7f420c vmovdqu xmmword ptr [rdx + 0xc], xmm0
0318D84A c5fa7f02 vmovdqu xmmword ptr [rdx], xmm0
0318D84E 488d9550ffffff lea rdx, [rbp - 0xb0]
0318D855 488945a0 mov qword ptr [rbp - 0x60], rax
0318D859 48c1e604 shl rsi, 4
0318D85D 488d3476 lea rsi, [rsi + rsi*2]
0318D861 48898d58ffffff mov qword ptr [rbp - 0xa8], rcx
0318D868 4889b560ffffff mov qword ptr [rbp - 0xa0], rsi
0318D86F 488975a8 mov qword ptr [rbp - 0x58], rsi
0318D873 488d7590 lea rsi, [rbp - 0x70]
0318D877 48c78568ffffff00000000 mov qword ptr [rbp - 0x98], 0
0318D882 e879d00dfd call 0x26a900
0318D887 4983c708 add r15, 8
0318D88B 4d39fd cmp r13, r15
0318D88E 0f85fafeffff jne 0x318d78e
0318D894 8b05f256d708 mov eax, dword ptr [rip + 0x8d756f2]
0318D89A b901000000 mov ecx, 1
0318D89F 4c8d35da37d708 lea r14, [rip + 0x8d737da]
0318D8A6 41c744240400000000 mov dword ptr [r12 + 4], 0
0318D8AF 4829c1 sub rcx, rax
0318D8B2 4869c15c0f0000 imul rax, rcx, 0xf5c
0318D8B9 42803c3001 cmp byte ptr [rax + r14], 1
0318D8BE 7448 je 0x318d908
0318D8C0 813daa7a260b15eea529 cmp dword ptr [rip + 0xb267aaa], 0x29a5ee15
0318D8CA 488b1dd7c62507 mov rbx, qword ptr [rip + 0x725c6d7]
0318D8D1 8a854fffffff mov al, byte ptr [rbp - 0xb1]
0318D8D7 750d jne 0x318d8e6
0318D8D9 488b8d28ffffff mov rcx, qword ptr [rbp - 0xd8]
0318D8E0 fe8991210100 dec byte ptr [rcx + 0x12191]
0318D8E6 488b0b mov rcx, qword ptr [rbx]
0318D8E9 483b4dd0 cmp rcx, qword ptr [rbp - 0x30]
0318D8ED 7512 jne 0x318d901
0318D8EF 4881c4b8000000 add rsp, 0xb8
0318D8F6 5b pop rbx
0318D8F7 415c pop r12
0318D8F9 415d pop r13
0318D8FB 415e pop r14
0318D8FD 415f pop r15
0318D8FF 5d pop rbp
0318D900 c3 ret
0318D901 e8fab0dd05 call 0x8f68a00
0318D906 0f0b ud2
0318D908 4901c6 add r14, rax
0318D90B 48833dadc3250700 cmp qword ptr [rip + 0x725c3ad], 0
0318D913 4c8b3d3e56d708 mov r15, qword ptr [rip + 0x8d7563e]
0318D91A c5f9efc0 vpxor xmm0, xmm0, xmm0
0318D91E c5fa7f459c vmovdqu xmmword ptr [rbp - 0x64], xmm0
0318D923 c5fa7f4590 vmovdqu xmmword ptr [rbp - 0x70], xmm0
0318D928 c5fa7f45b0 vmovdqu xmmword ptr [rbp - 0x50], xmm0
0318D92D c5fa7f45bc vmovdqu xmmword ptr [rbp - 0x44], xmm0
0318D932 c645cc01 mov byte ptr [rbp - 0x34], 1
0318D936 743a je 0x318d972
0318D938 e8c326e7fc call 0
0318D93D 4c8d6d90 lea r13, [rbp - 0x70]
0318D941 4c89ff mov rdi, r15
0318D944 4c89ee mov rsi, r13
0318D947 e8b40c1bfe call 0x133e600
0318D94C 496396580f0000 movsxd rdx, dword ptr [r14 + 0xf58]
0318D953 498b7d00 mov rdi, qword ptr [r13]
0318D957 4983c608 add r14, 8
0318D95B 4c89f6 mov rsi, r14
0318D95E e8dd9edd05 call 0x8f67840
0318D963 e89826e7fc call 0
0318D968 e89326e7fc call 0
0318D96D e94effffff jmp 0x318d8c0
0318D972 4c8d6d90 lea r13, [rbp - 0x70]
0318D976 4c89ff mov rdi, r15
0318D979 4c89ee mov rsi, r13
0318D97C e87f0c1bfe call 0x133e600
0318D981 496396580f0000 movsxd rdx, dword ptr [r14 + 0xf58]
0318D988 498b7d00 mov rdi, qword ptr [r13]
0318D98C 4983c608 add r14, 8
0318D990 4c89f6 mov rsi, r14
0318D993 e8a89edd05 call 0x8f67840
0318D998 e923ffffff jmp 0x318d8c0
0318D99D e80e85bc05 call 0x8d55eb0
0318D9A2 833d0bdc620b00 cmp dword ptr [rip + 0xb62dc0b], 0
0318D9A9 b803000000 mov eax, 3
0318D9AE 7506 jne 0x318d9b6
0318D9B0 8b055adc620b mov eax, dword ptr [rip + 0xb62dc5a]
0318D9B6 890554dc620b mov dword ptr [rip + 0xb62dc54], eax
0318D9BC e9faf0ffff jmp 0x318cabb
