062B3070: 55 push rbp
062B3071: 4889e5 mov rbp, rsp
062B3074: 4157 push r15
062B3076: 4156 push r14
062B3078: 4155 push r13
062B307A: 4154 push r12
062B307C: 53 push rbx
062B307D: 4883ec18 sub rsp, 0x18
062B3081: 4c894dc8 mov qword ptr [rbp - 0x38], r9
062B3085: 4c8945d0 mov qword ptr [rbp - 0x30], r8
062B3089: 4885ff test rdi, rdi
062B308C: 0f847e010000 je 0x62b3210
062B3092: 4c8b6d10 mov r13, qword ptr [rbp + 0x10]
062B3096: 4989fe mov r14, rdi
062B3099: 4989d7 mov r15, rdx
062B309C: 4889f3 mov rbx, rsi
062B309F: 4889f7 mov rdi, rsi
062B30A2: ba10010000 mov edx, 0x110
062B30A7: 4989cc mov r12, rcx
062B30AA: 4c89f6 mov rsi, r14
062B30AD: e88e47cb02 call 0x8f67840
062B30B2: 8b83a4000000 mov eax, dword ptr [rbx + 0xa4]
062B30B8: 8d48ff lea ecx, [rax - 1]
062B30BB: 83f904 cmp ecx, 4
062B30BE: 0f865b010000 jbe 0x62b321f
062B30C4: 31c9 xor ecx, ecx
062B30C6: 48c783a800000000000000 mov qword ptr [rbx + 0xa8], 0
062B30D1: 4885c9 test rcx, rcx
062B30D4: 0f95c1 setne cl
062B30D7: 85c0 test eax, eax
062B30D9: 0f94c0 sete al
062B30DC: 08c8 or al, cl
062B30DE: 0f845a010000 je 0x62b323e
062B30E4: 498db610010000 lea rsi, [r14 + 0x110]
062B30EB: 488dbb10010000 lea rdi, [rbx + 0x110]
062B30F2: ba10010000 mov edx, 0x110
062B30F7: e84447cb02 call 0x8f67840
062B30FC: 8b83b4010000 mov eax, dword ptr [rbx + 0x1b4]
062B3102: 8d48ff lea ecx, [rax - 1]
062B3105: 83f904 cmp ecx, 4
062B3108: 0f863c010000 jbe 0x62b324a
062B310E: 31c9 xor ecx, ecx
062B3110: 48c783b801000000000000 mov qword ptr [rbx + 0x1b8], 0
062B311B: 4885c9 test rcx, rcx
062B311E: 0f95c1 setne cl
062B3121: 85c0 test eax, eax
062B3123: 0f94c0 sete al
062B3126: 08c8 or al, cl
062B3128: 0f843b010000 je 0x62b3269
062B312E: 498db620020000 lea rsi, [r14 + 0x220]
062B3135: 488dbb20020000 lea rdi, [rbx + 0x220]
062B313C: ba10010000 mov edx, 0x110
062B3141: e8fa46cb02 call 0x8f67840
062B3146: 8b83c4020000 mov eax, dword ptr [rbx + 0x2c4]
062B314C: 8d48ff lea ecx, [rax - 1]
062B314F: 83f904 cmp ecx, 4
062B3152: 0f8620010000 jbe 0x62b3278
062B3158: 31c9 xor ecx, ecx
062B315A: 48c783c802000000000000 mov qword ptr [rbx + 0x2c8], 0
062B3165: 4885c9 test rcx, rcx
062B3168: 0f95c1 setne cl
062B316B: 85c0 test eax, eax
062B316D: 0f94c0 sete al
062B3170: 08c8 or al, cl
062B3172: 0f841f010000 je 0x62b3297
062B3178: 498db630030000 lea rsi, [r14 + 0x330]
062B317F: 488dbb30030000 lea rdi, [rbx + 0x330]
062B3186: ba10010000 mov edx, 0x110
062B318B: e8b046cb02 call 0x8f67840
062B3190: 8b83d4030000 mov eax, dword ptr [rbx + 0x3d4]
062B3196: 8d48ff lea ecx, [rax - 1]
062B3199: 83f904 cmp ecx, 4
062B319C: 0f8604010000 jbe 0x62b32a6
062B31A2: 31c9 xor ecx, ecx
062B31A4: 48c783d803000000000000 mov qword ptr [rbx + 0x3d8], 0
062B31AF: 4885c9 test rcx, rcx
062B31B2: 0f95c1 setne cl
062B31B5: 85c0 test eax, eax
062B31B7: 0f94c0 sete al
062B31BA: 08c8 or al, cl
062B31BC: 0f8403010000 je 0x62b32c5
062B31C2: 4981c640040000 add r14, 0x440
062B31C9: 488dbb40040000 lea rdi, [rbx + 0x440]
062B31D0: ba10010000 mov edx, 0x110
062B31D5: 4c89f6 mov rsi, r14
062B31D8: e86346cb02 call 0x8f67840
062B31DD: 8b83e4040000 mov eax, dword ptr [rbx + 0x4e4]
062B31E3: 8d48ff lea ecx, [rax - 1]
062B31E6: 83f904 cmp ecx, 4
062B31E9: 0f86e5000000 jbe 0x62b32d4
062B31EF: 4531ed xor r13d, r13d
062B31F2: 48c783e804000000000000 mov qword ptr [rbx + 0x4e8], 0
062B31FD: 4d85ed test r13, r13
062B3200: 0f95c1 setne cl
062B3203: 85c0 test eax, eax
062B3205: 0f94c0 sete al
062B3208: 08c8 or al, cl
062B320A: 0f84e3000000 je 0x62b32f3
062B3210: 4883c418 add rsp, 0x18
062B3214: 5b pop rbx
062B3215: 415c pop r12
062B3217: 415d pop r13
062B3219: 415e pop r14
062B321B: 415f pop r15
062B321D: 5d pop rbp
062B321E: c3 ret
062B321F: 488d158abda703 lea rdx, [rip + 0x3a7bd8a]
062B3226: 48630c8a movsxd rcx, dword ptr [rdx + rcx*4]
062B322A: 4801d1 add rcx, rdx
062B322D: ffe1 jmp rcx
062B322F: 4c89bba8000000 mov qword ptr [rbx + 0xa8], r15
062B3236: 4c89f9 mov rcx, r15
062B3239: e993feffff jmp 0x62b30d1
062B323E: c7430400000000 mov dword ptr [rbx + 4], 0
062B3245: e99afeffff jmp 0x62b30e4
062B324A: 488d1573bda703 lea rdx, [rip + 0x3a7bd73]
062B3251: 48630c8a movsxd rcx, dword ptr [rdx + rcx*4]
062B3255: 4801d1 add rcx, rdx
062B3258: ffe1 jmp rcx
062B325A: 4c89bbb8010000 mov qword ptr [rbx + 0x1b8], r15
062B3261: 4c89f9 mov rcx, r15
062B3264: e9b2feffff jmp 0x62b311b
062B3269: c7831401000000000000 mov dword ptr [rbx + 0x114], 0
062B3273: e9b6feffff jmp 0x62b312e
062B3278: 488d1559bda703 lea rdx, [rip + 0x3a7bd59]
062B327F: 48630c8a movsxd rcx, dword ptr [rdx + rcx*4]
062B3283: 4801d1 add rcx, rdx
062B3286: ffe1 jmp rcx
062B3288: 4c89bbc8020000 mov qword ptr [rbx + 0x2c8], r15
062B328F: 4c89f9 mov rcx, r15
062B3292: e9cefeffff jmp 0x62b3165
062B3297: c7832402000000000000 mov dword ptr [rbx + 0x224], 0
062B32A1: e9d2feffff jmp 0x62b3178
062B32A6: 488d153fbda703 lea rdx, [rip + 0x3a7bd3f]
062B32AD: 48630c8a movsxd rcx, dword ptr [rdx + rcx*4]
062B32B1: 4801d1 add rcx, rdx
062B32B4: ffe1 jmp rcx
062B32B6: 4c89bbd8030000 mov qword ptr [rbx + 0x3d8], r15
062B32BD: 4c89f9 mov rcx, r15
062B32C0: e9eafeffff jmp 0x62b31af
062B32C5: c7833403000000000000 mov dword ptr [rbx + 0x334], 0
062B32CF: e9eefeffff jmp 0x62b31c2
062B32D4: 488d1525bda703 lea rdx, [rip + 0x3a7bd25]
062B32DB: 48630c8a movsxd rcx, dword ptr [rdx + rcx*4]
062B32DF: 4801d1 add rcx, rdx
062B32E2: ffe1 jmp rcx
062B32E4: 4c89bbe8040000 mov qword ptr [rbx + 0x4e8], r15
062B32EB: 4d89fd mov r13, r15
062B32EE: e90affffff jmp 0x62b31fd
062B32F3: c7834404000000000000 mov dword ptr [rbx + 0x444], 0
062B32FD: e90effffff jmp 0x62b3210
062B3302: 4c89e1 mov rcx, r12
062B3305: 4c89a3a8000000 mov qword ptr [rbx + 0xa8], r12
062B330C: e9c0fdffff jmp 0x62b30d1
062B3311: 488b4dd0 mov rcx, qword ptr [rbp - 0x30]
062B3315: 488b55c8 mov rdx, qword ptr [rbp - 0x38]
062B3319: 48898ba8000000 mov qword ptr [rbx + 0xa8], rcx
062B3320: 488993b0000000 mov qword ptr [rbx + 0xb0], rdx
062B3327: e9a5fdffff jmp 0x62b30d1
062B332C: 4c89aba8000000 mov qword ptr [rbx + 0xa8], r13
062B3333: 4c89e9 mov rcx, r13
062B3336: e996fdffff jmp 0x62b30d1
062B333B: 4c89e1 mov rcx, r12
062B333E: 4c89a3b8010000 mov qword ptr [rbx + 0x1b8], r12
062B3345: e9d1fdffff jmp 0x62b311b
062B334A: 488b4dd0 mov rcx, qword ptr [rbp - 0x30]
062B334E: 488b55c8 mov rdx, qword ptr [rbp - 0x38]
062B3352: 48898bb8010000 mov qword ptr [rbx + 0x1b8], rcx
062B3359: 488993c0010000 mov qword ptr [rbx + 0x1c0], rdx
062B3360: e9b6fdffff jmp 0x62b311b
062B3365: 4c89abb8010000 mov qword ptr [rbx + 0x1b8], r13
062B336C: 4c89e9 mov rcx, r13
062B336F: e9a7fdffff jmp 0x62b311b
062B3374: 4c89e1 mov rcx, r12
062B3377: 4c89a3c8020000 mov qword ptr [rbx + 0x2c8], r12
062B337E: e9e2fdffff jmp 0x62b3165
062B3383: 488b4dd0 mov rcx, qword ptr [rbp - 0x30]
062B3387: 488b55c8 mov rdx, qword ptr [rbp - 0x38]
062B338B: 48898bc8020000 mov qword ptr [rbx + 0x2c8], rcx
062B3392: 488993d0020000 mov qword ptr [rbx + 0x2d0], rdx
062B3399: e9c7fdffff jmp 0x62b3165
062B339E: 4c89abc8020000 mov qword ptr [rbx + 0x2c8], r13
062B33A5: 4c89e9 mov rcx, r13
062B33A8: e9b8fdffff jmp 0x62b3165
062B33AD: 4c89e1 mov rcx, r12
062B33B0: 4c89a3d8030000 mov qword ptr [rbx + 0x3d8], r12
062B33B7: e9f3fdffff jmp 0x62b31af
062B33BC: 488b4dd0 mov rcx, qword ptr [rbp - 0x30]
062B33C0: 488b55c8 mov rdx, qword ptr [rbp - 0x38]
062B33C4: 48898bd8030000 mov qword ptr [rbx + 0x3d8], rcx
062B33CB: 488993e0030000 mov qword ptr [rbx + 0x3e0], rdx
062B33D2: e9d8fdffff jmp 0x62b31af
062B33D7: 4c89abd8030000 mov qword ptr [rbx + 0x3d8], r13
062B33DE: 4c89e9 mov rcx, r13
062B33E1: e9c9fdffff jmp 0x62b31af
062B33E6: 4c89a3e8040000 mov qword ptr [rbx + 0x4e8], r12
062B33ED: 4d89e5 mov r13, r12
062B33F0: e908feffff jmp 0x62b31fd
062B33F5: 4c8b6dd0 mov r13, qword ptr [rbp - 0x30]
062B33F9: 488b4dc8 mov rcx, qword ptr [rbp - 0x38]
062B33FD: 4c89abe8040000 mov qword ptr [rbx + 0x4e8], r13
062B3404: 48898bf0040000 mov qword ptr [rbx + 0x4f0], rcx
062B340B: e9edfdffff jmp 0x62b31fd
062B3410: 4c89abe8040000 mov qword ptr [rbx + 0x4e8], r13
062B3417: e9e1fdffff jmp 0x62b31fd
