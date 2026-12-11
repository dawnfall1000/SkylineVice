03842125 4889b424b00d0000 mov qword ptr [rsp + 0xdb0], rsi
0384212D 488b35e4c56c08 mov rsi, qword ptr [rip + 0x86cc5e4]
03842134 488b15a58aeb09 mov rdx, qword ptr [rip + 0x9eb8aa5]
0384213B 4883c608 add rsi, 8
0384213F f68424a001000001 test byte ptr [rsp + 0x1a0], 1
03842147 48899424b80d0000 mov qword ptr [rsp + 0xdb8], rdx
0384214F 488d159a7df20a lea rdx, [rip + 0xaf27d9a]
03842156 480f45d6 cmovne rdx, rsi
0384215A 488b35c7bd7208 mov rsi, qword ptr [rip + 0x872bdc7]
03842161 488b0a mov rcx, qword ptr [rdx]
03842164 488b542430 mov rdx, qword ptr [rsp + 0x30]
03842169 48898c24c00d0000 mov qword ptr [rsp + 0xdc0], rcx
