042385EF 41b948010000 mov r9d, 0x148
042385F5 53 push rbx
042385F6 6a00 push 0
042385F8 488d4590 lea rax, [rbp - 0x70]
042385FC 50 push rax
042385FD 6a00 push 0
042385FF e80cf898fd call 0x1bc7e10
04238604 4883c420 add rsp, 0x20
04238608 4885c0 test rax, rax
0423860B 0f841a1a0000 je 0x423a02b
04238611 488d75a0 lea rsi, [rbp - 0x60]
04238615 4889c7 mov rdi, rax
04238618 4c89fa mov rdx, r15
0423861B 4989c6 mov r14, rax
0423861E 48c70600000000 mov qword ptr [rsi], 0
04238625 c74608ff0f0000 mov dword ptr [rsi + 8], 0xfff
0423862C 66c7460c0000 mov word ptr [rsi + 0xc], 0
04238632 c6460e00 mov byte ptr [rsi + 0xe], 0
04238636 e8151c99fd call 0x1bca250
0423863B 4989c7 mov r15, rax
0423863E 4939de cmp r14, rbx
04238641 7408 je 0x423864b
04238643 4c89f7 mov rdi, r14
04238646 e845f3a4fc call 0xc87990
0423864B 8b9d64feffff mov ebx, dword ptr [rbp - 0x19c]
04238651 488b15b0a6e007 mov rdx, qword ptr [rip + 0x7e0a6b0]
04238658 488d8d0cffffff lea rcx, [rbp - 0xf4]
0423865F 4c8d8550ffffff lea r8, [rbp - 0xb0]
04238666 c5f857c0 vxorps xmm0, xmm0, xmm0
0423866A 4c893db71dce07 mov qword ptr [rip + 0x7ce1db7], r15
