0026A900: 55 push rbp
0026A901: 4889e5 mov rbp, rsp
0026A904: 4157 push r15
0026A906: 4156 push r14
0026A908: 4155 push r13
0026A90A: 4154 push r12
0026A90C: 53 push rbx
0026A90D: 4881ecc8010000 sub rsp, 0x1c8
0026A914: 488b058df6170a mov rax, qword ptr [rip + 0xa17f68d]
0026A91B: 4c8dbf10260100 lea r15, [rdi + 0x12610]
0026A922: 488b00 mov rax, qword ptr [rax]
0026A925: 488945d0 mov qword ptr [rbp - 0x30], rax
0026A929: 4889bd18ffffff mov qword ptr [rbp - 0xe8], rdi
0026A930: 4c89bdb0feffff mov qword ptr [rbp - 0x150], r15
0026A937: 488995e8feffff mov qword ptr [rbp - 0x118], rdx
0026A93E: 4889b500ffffff mov qword ptr [rbp - 0x100], rsi
0026A945: 8b9f90e60100 mov ebx, dword ptr [rdi + 0x1e690]
0026A94B: 4885db test rbx, rbx
0026A94E: 0f84c8000000 je 0x26aa1c
0026A954: 488d045b lea rax, [rbx + rbx*2]
0026A958: 4c8daf90260100 lea r13, [rdi + 0x12690]
0026A95F: 4989fe mov r14, rdi
0026A962: 4889da mov rdx, rbx
0026A965: 488db4c790260100 lea rsi, [rdi + rax*8 + 0x12690]
0026A96D: 4c89ef mov rdi, r13
0026A970: e88b61feff call 0x250b00
0026A975: 4883fb01 cmp rbx, 1
0026A979: 7457 je 0x26a9d2
0026A97B: 418b8e90260100 mov ecx, dword ptr [r14 + 0x12690]
0026A982: 4981c6a8260100 add r14, 0x126a8
0026A989: 41bc01000000 mov r12d, 1
0026A98F: 31c0 xor eax, eax
0026A991: c1e91e shr ecx, 0x1e
0026A994: 458b3e mov r15d, dword ptr [r14]
0026A997: 41c1ef1e shr r15d, 0x1e
0026A99B: 4439f9 cmp ecx, r15d
0026A99E: 750e jne 0x26a9ae
0026A9A0: 49ffc4 inc r12
0026A9A3: 4983c618 add r14, 0x18
0026A9A7: 4c39e3 cmp rbx, r12
0026A9AA: 75e8 jne 0x26a994
0026A9AC: eb26 jmp 0x26a9d4
0026A9AE: 89c1 mov ecx, eax
0026A9B0: 488bbdb0feffff mov rdi, qword ptr [rbp - 0x150]
0026A9B7: 4489e2 mov edx, r12d
0026A9BA: 488d0c49 lea rcx, [rcx + rcx*2]
0026A9BE: 29c2 sub edx, eax
0026A9C0: 498d74cd00 lea rsi, [r13 + rcx*8]
0026A9C5: e8167edbff call 0x227e0
0026A9CA: 4489e0 mov eax, r12d
0026A9CD: 4489f9 mov ecx, r15d
0026A9D0: ebce jmp 0x26a9a0
0026A9D2: 31c0 xor eax, eax
0026A9D4: 89c1 mov ecx, eax
0026A9D6: 4c8bbdb0feffff mov r15, qword ptr [rbp - 0x150]
0026A9DD: 29c3 sub ebx, eax
0026A9DF: 488d0c49 lea rcx, [rcx + rcx*2]
0026A9E3: 89da mov edx, ebx
0026A9E5: 498d74cd00 lea rsi, [r13 + rcx*8]
0026A9EA: 4c89ff mov rdi, r15
0026A9ED: e8ee7ddbff call 0x227e0
0026A9F2: 488bbd18ffffff mov rdi, qword ptr [rbp - 0xe8]
0026A9F9: 488b95e8feffff mov rdx, qword ptr [rbp - 0x118]
0026AA00: 488bb500ffffff mov rsi, qword ptr [rbp - 0x100]
0026AA07: c78790e6010000000000 mov dword ptr [rdi + 0x1e690], 0
0026AA11: 48c78798e6010000000000 mov qword ptr [rdi + 0x1e698], 0
0026AA1C: 833a01 cmp dword ptr [rdx], 1
0026AA1F: 488b4e08 mov rcx, qword ptr [rsi + 8]
0026AA23: 48898d08ffffff mov qword ptr [rbp - 0xf8], rcx
0026AA2A: 0f855b030000 jne 0x26ad8b
0026AA30: 0fb74110 movzx eax, word ptr [rcx + 0x10]
0026AA34: 25801f0000 and eax, 0x1f80
0026AA39: 663d8009 cmp ax, 0x980
0026AA3D: 0f8533040000 jne 0x26ae76
0026AA43: 440fb7690c movzx r13d, word ptr [rcx + 0xc]
0026AA48: 8b5620 mov edx, dword ptr [rsi + 0x20]
0026AA4B: 8b5e2c mov ebx, dword ptr [rsi + 0x2c]
0026AA4E: 8b4624 mov eax, dword ptr [rsi + 0x24]
0026AA51: 8b7630 mov esi, dword ptr [rsi + 0x30]
0026AA54: 4c89ff mov rdi, r15
0026AA57: 41be1f000000 mov r14d, 0x1f
0026AA5D: 4989cc mov r12, rcx
0026AA60: 4189f7 mov r15d, esi
0026AA63: 4181e5ff0f0000 and r13d, 0xfff
0026AA6A: 898500ffffff mov dword ptr [rbp - 0x100], eax
0026AA70: 29d3 sub ebx, edx
0026AA72: 899520ffffff mov dword ptr [rbp - 0xe0], edx
0026AA78: 488d157133150e lea rdx, [rip + 0xe153371]
0026AA7F: 89b524ffffff mov dword ptr [rbp - 0xdc], esi
0026AA85: 4129c7 sub r15d, eax
0026AA88: c4c278f3dd blsi eax, r13d
0026AA8D: 410fafdd imul ebx, r13d
0026AA91: f30fbdc0 lzcnt eax, eax
0026AA95: 4129c6 sub r14d, eax
0026AA98: 4a8b04f2 mov rax, qword ptr [rdx + r14*8]
0026AA9C: 488b8000010000 mov rax, qword ptr [rax + 0x100]
0026AAA3: 488b7020 mov rsi, qword ptr [rax + 0x20]
0026AAA7: 0fb6505c movzx edx, byte ptr [rax + 0x5c]
0026AAAB: 488985d0feffff mov qword ptr [rbp - 0x130], rax
0026AAB2: e819e6cf08 call 0x8f690d0
0026AAB7: 498b4c243e mov rcx, qword ptr [r12 + 0x3e]
0026AABC: 498b442438 mov rax, qword ptr [r12 + 0x38]
0026AAC1: 488db530ffffff lea rsi, [rbp - 0xd0]
0026AAC8: 4183fe04 cmp r14d, 4
0026AACC: 41b802000000 mov r8d, 2
0026AAD2: 4489adb8feffff mov dword ptr [rbp - 0x148], r13d
0026AAD9: 48894e06 mov qword ptr [rsi + 6], rcx
0026AADD: b904000000 mov ecx, 4
0026AAE2: 488906 mov qword ptr [rsi], rax
0026AAE5: 488d05145ec109 lea rax, [rip + 0x9c15e14]
0026AAEC: 410f42ce cmovb ecx, r14d
0026AAF0: 4c8d7580 lea r14, [rbp - 0x80]
0026AAF4: 0fb61401 movzx edx, byte ptr [rcx + rax]
0026AAF8: 48898df0feffff mov qword ptr [rbp - 0x110], rcx
0026AAFF: 4c89f7 mov rdi, r14
0026AB02: 885607 mov byte ptr [rsi + 7], dl
0026AB05: 410fb7442438 movzx eax, word ptr [r12 + 0x38]
0026AB0B: 410fafc5 imul eax, r13d
0026AB0F: c4e273f7c0 shrx eax, eax, ecx
0026AB14: 668906 mov word ptr [rsi], ax
0026AB17: 410fb744243a movzx eax, word ptr [r12 + 0x3a]
0026AB1D: 66894602 mov word ptr [rsi + 2], ax
0026AB21: 410fb74c240e movzx ecx, word ptr [r12 + 0xe]
0026AB27: e844ecfaff call 0x219770
0026AB2C: 498b442418 mov rax, qword ptr [r12 + 0x18]
0026AB31: 488dbd48ffffff lea rdi, [rbp - 0xb8]
0026AB38: 4c89f6 mov rsi, r14
0026AB3B: 498906 mov qword ptr [r14], rax
0026AB3E: e88da6cb08 call 0x8f251d0
0026AB43: 488b8d18ffffff mov rcx, qword ptr [rbp - 0xe8]
0026AB4A: 899d10ffffff mov dword ptr [rbp - 0xf0], ebx
0026AB50: 410fafdf imul ebx, r15d
0026AB54: 4489bd28ffffff mov dword ptr [rbp - 0xd8], r15d
0026AB5B: 8b8140260100 mov eax, dword ptr [rcx + 0x12640]
0026AB61: 488bb128260100 mov rsi, qword ptr [rcx + 0x12628]
0026AB68: 48c1e002 shl rax, 2
0026AB6C: 48038120260100 add rax, qword ptr [rcx + 0x12620]
0026AB73: 4829de sub rsi, rbx
0026AB76: 4883e6f0 and rsi, 0xfffffffffffffff0
0026AB7A: 4839c6 cmp rsi, rax
0026AB7D: 7c0c jl 0x26ab8b
0026AB7F: 4889b128260100 mov qword ptr [rcx + 0x12628], rsi
0026AB86: 4885f6 test rsi, rsi
0026AB89: 7542 jne 0x26abcd
0026AB8B: 488b9518ffffff mov rdx, qword ptr [rbp - 0xe8]
0026AB92: e809eeecff call 0x1399a0
0026AB97: 488b8d18ffffff mov rcx, qword ptr [rbp - 0xe8]
0026AB9E: 8b8140260100 mov eax, dword ptr [rcx + 0x12640]
0026ABA4: 488bb128260100 mov rsi, qword ptr [rcx + 0x12628]
0026ABAB: 48c1e002 shl rax, 2
0026ABAF: 48038120260100 add rax, qword ptr [rcx + 0x12620]
0026ABB6: 4829de sub rsi, rbx
0026ABB9: 4883e6f0 and rsi, 0xfffffffffffffff0
0026ABBD: 4839c6 cmp rsi, rax
0026ABC0: 0f8c35160000 jl 0x26c1fb
0026ABC6: 4889b128260100 mov qword ptr [rcx + 0x12628], rsi
0026ABCD: 4889f0 mov rax, rsi
0026ABD0: 482b05b941150e sub rax, qword ptr [rip + 0xe1541b9]
0026ABD7: 8b0dc741150e mov ecx, dword ptr [rip + 0xe1541c7]
0026ABDD: 31d2 xor edx, edx
0026ABDF: 83c30f add ebx, 0xf
0026ABE2: c1eb04 shr ebx, 4
0026ABE5: 48c1e32c shl rbx, 0x2c
0026ABE9: 48f7f1 div rcx
0026ABEC: 488b0da541150e mov rcx, qword ptr [rip + 0xe1541a5]
0026ABF3: 4c8ba5e8feffff mov r12, qword ptr [rbp - 0x118]
0026ABFA: 4889b5d8feffff mov qword ptr [rbp - 0x128], rsi
0026AC01: 89c0 mov eax, eax
0026AC03: 488d0480 lea rax, [rax + rax*4]
0026AC07: 48c1e004 shl rax, 4
0026AC0B: ff440120 inc dword ptr [rcx + rax + 0x20]
0026AC0F: 4889f0 mov rax, rsi
0026AC12: 48c1e804 shr rax, 4
0026AC16: 4809c3 or rbx, rax
0026AC19: 8b8524ffffff mov eax, dword ptr [rbp - 0xdc]
0026AC1F: 48899d40ffffff mov qword ptr [rbp - 0xc0], rbx
0026AC26: 3b8500ffffff cmp eax, dword ptr [rbp - 0x100]
0026AC2C: 7438 je 0x26ac66
0026AC2E: 4d8b7c2408 mov r15, qword ptr [r12 + 8]
0026AC33: 448bad10ffffff mov r13d, dword ptr [rbp - 0xf0]
0026AC3A: 448bb528ffffff mov r14d, dword ptr [rbp - 0xd8]
0026AC41: 488b9dd8feffff mov rbx, qword ptr [rbp - 0x128]
0026AC48: 4889df mov rdi, rbx
0026AC4B: 4c89fe mov rsi, r15
0026AC4E: 4c89ea mov rdx, r13
0026AC51: e8eacbcf08 call 0x8f67840
0026AC56: 418b442418 mov eax, dword ptr [r12 + 0x18]
0026AC5B: 4c01eb add rbx, r13
0026AC5E: 4901c7 add r15, rax
0026AC61: 41ffce dec r14d
0026AC64: 75e2 jne 0x26ac48
0026AC66: 8b8520ffffff mov eax, dword ptr [rbp - 0xe0]
0026AC6C: 0faf85b8feffff imul eax, dword ptr [rbp - 0x148]
0026AC73: 488b8df0feffff mov rcx, qword ptr [rbp - 0x110]
0026AC7A: 488d9540ffffff lea rdx, [rbp - 0xc0]
0026AC81: 4c8bb5d0feffff mov r14, qword ptr [rbp - 0x130]
0026AC88: 488b9db0feffff mov rbx, qword ptr [rbp - 0x150]
0026AC8F: 4889df mov rdi, rbx
0026AC92: c4e273f7c0 shrx eax, eax, ecx
0026AC97: 894228 mov dword ptr [rdx + 0x28], eax
0026AC9A: 8b8500ffffff mov eax, dword ptr [rbp - 0x100]
0026ACA0: 89422c mov dword ptr [rdx + 0x2c], eax
0026ACA3: 8b8510ffffff mov eax, dword ptr [rbp - 0xf0]
0026ACA9: 894230 mov dword ptr [rdx + 0x30], eax
0026ACAC: 8b8528ffffff mov eax, dword ptr [rbp - 0xd8]
0026ACB2: 894234 mov dword ptr [rdx + 0x34], eax
0026ACB5: 498b4608 mov rax, qword ptr [r14 + 8]
0026ACB9: 498b4e28 mov rcx, qword ptr [r14 + 0x28]
0026ACBD: 488b00 mov rax, qword ptr [rax]
0026ACC0: 0fb74002 movzx eax, word ptr [rax + 2]
0026ACC4: 034114 add eax, dword ptr [rcx + 0x14]
0026ACC7: b90e000000 mov ecx, 0xe
0026ACCC: 0fb6f0 movzx esi, al
0026ACCF: 81c640020000 add esi, 0x240
0026ACD5: e886e2cf08 call 0x8f68f60
0026ACDA: 488b8518ffffff mov rax, qword ptr [rbp - 0xe8]
0026ACE1: c78028e7010000000000 mov dword ptr [rax + 0x1e728], 0
0026ACEB: 498b4628 mov rax, qword ptr [r14 + 0x28]
0026ACEF: 448b4010 mov r8d, dword ptr [rax + 0x10]
0026ACF3: 41f6c001 test r8b, 1
0026ACF7: 7417 je 0x26ad10
0026ACF9: 4889df mov rdi, rbx
0026ACFC: be01000000 mov esi, 1
0026AD01: ba01000000 mov edx, 1
0026AD06: b901000000 mov ecx, 1
0026AD0B: e820e2cf08 call 0x8f68f30
0026AD10: 488b85d8feffff mov rax, qword ptr [rbp - 0x128]
0026AD17: 482b057240150e sub rax, qword ptr [rip + 0xe154072]
0026AD1E: 8b0d8040150e mov ecx, dword ptr [rip + 0xe154080]
0026AD24: 31d2 xor edx, edx
0026AD26: 48f7f1 div rcx
0026AD29: 488b0d6840150e mov rcx, qword ptr [rip + 0xe154068]
0026AD30: 488b9518ffffff mov rdx, qword ptr [rbp - 0xe8]
0026AD37: 89c0 mov eax, eax
0026AD39: 488d0480 lea rax, [rax + rax*4]
0026AD3D: 48c1e004 shl rax, 4
0026AD41: ff4c0120 dec dword ptr [rcx + rax + 0x20]
0026AD45: 7526 jne 0x26ad6d
0026AD47: 4801c1 add rcx, rax
0026AD4A: 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0026AD52: 488b8280210100 mov rax, qword ptr [rdx + 0x12180]
0026AD59: 488908 mov qword ptr [rax], rcx
0026AD5C: 4883c138 add rcx, 0x38
0026AD60: 48898a80210100 mov qword ptr [rdx + 0x12180], rcx
0026AD67: ff8288210100 inc dword ptr [rdx + 0x12188]
0026AD6D: 48b8fff0020070000000 movabs rax, 0x700002f0ff
0026AD77: 480982b8230100 or qword ptr [rdx + 0x123b8], rax
0026AD7E: 48c7421800000000 mov qword ptr [rdx + 0x18], 0
0026AD86: e92a140000 jmp 0x26c1b5
0026AD8B: 488b4208 mov rax, qword ptr [rdx + 8]
0026AD8F: 0fb74910 movzx ecx, word ptr [rcx + 0x10]
0026AD93: 48898510ffffff mov qword ptr [rbp - 0xf0], rax
0026AD9A: 0fb74010 movzx eax, word ptr [rax + 0x10]
0026AD9E: 81e1801f0000 and ecx, 0x1f80
0026ADA4: 25801f0000 and eax, 0x1f80
0026ADA9: 6681f98009 cmp cx, 0x980
0026ADAE: 0f853a020000 jne 0x26afee
0026ADB4: 663d8009 cmp ax, 0x980
0026ADB8: 0f85f7130000 jne 0x26c1b5
0026ADBE: 488b8508ffffff mov rax, qword ptr [rbp - 0xf8]
0026ADC5: 4531ed xor r13d, r13d
0026ADC8: c78528ffffff00000000 mov dword ptr [rbp - 0xd8], 0
0026ADD2: 8a583f mov bl, byte ptr [rax + 0x3f]
0026ADD5: 8d4bba lea ecx, [rbx - 0x46]
0026ADD8: 89d8 mov eax, ebx
0026ADDA: 80f91d cmp cl, 0x1d
0026ADDD: 772d ja 0x26ae0c
0026ADDF: 0fb6c9 movzx ecx, cl
0026ADE2: b8ff7f003f mov eax, 0x3f007fff
0026ADE7: c78528ffffff00000000 mov dword ptr [rbp - 0xd8], 0
0026ADF1: 0fa3c8 bt eax, ecx
0026ADF4: 89d8 mov eax, ebx
0026ADF6: 7314 jae 0x26ae0c
0026ADF8: 488d051527c209 lea rax, [rip + 0x9c22715]
0026ADFF: c78528ffffff02000000 mov dword ptr [rbp - 0xd8], 2
0026AE09: 8a0401 mov al, byte ptr [rcx + rax]
0026AE0C: 488b8d10ffffff mov rcx, qword ptr [rbp - 0xf0]
0026AE13: 0fb6f8 movzx edi, al
0026AE16: be02000000 mov esi, 2
0026AE1B: 49bc0000000004000000 movabs r12, 0x400000000
0026AE25: 448a713f mov r14b, byte ptr [rcx + 0x3f]
0026AE29: e862810d01 call 0x1342f90
0026AE2E: 4c89e2 mov rdx, r12
0026AE31: 3db6000000 cmp eax, 0xb6
0026AE36: 771b ja 0x26ae53
0026AE38: 0fb6d0 movzx edx, al
0026AE3B: 488d0d5ea3c509 lea rcx, [rip + 0x9c5a35e]
0026AE42: 4c8b2cd1 mov r13, qword ptr [rcx + rdx*8]
0026AE46: 4c89ea mov rdx, r13
0026AE49: 4183fd3c cmp r13d, 0x3c
0026AE4D: 0f87d7020000 ja 0x26b12a
0026AE53: 83e23f and edx, 0x3f
0026AE56: 488d0d53aec509 lea rcx, [rip + 0x9c5ae53]
0026AE5D: 8b8c91d0030000 mov ecx, dword ptr [rcx + rdx*4 + 0x3d0]
0026AE64: 89c2 mov edx, eax
0026AE66: 85c9 test ecx, ecx
0026AE68: 0f45d1 cmovne edx, ecx
0026AE6B: 4585ed test r13d, r13d
0026AE6E: 0f44d1 cmove edx, ecx
0026AE71: e9b6020000 jmp 0x26b12c
0026AE76: 8b8740260100 mov eax, dword ptr [rdi + 0x12640]
0026AE7C: 4c8b7210 mov r14, qword ptr [rdx + 0x10]
0026AE80: 488b9f28260100 mov rbx, qword ptr [rdi + 0x12628]
0026AE87: 4989d4 mov r12, rdx
0026AE8A: 48c1e002 shl rax, 2
0026AE8E: 48038720260100 add rax, qword ptr [rdi + 0x12620]
0026AE95: 4589f5 mov r13d, r14d
0026AE98: 4c29eb sub rbx, r13
0026AE9B: 4883e3f0 and rbx, 0xfffffffffffffff0
0026AE9F: 4839c3 cmp rbx, rax
0026AEA2: 7c0c jl 0x26aeb0
0026AEA4: 48899f28260100 mov qword ptr [rdi + 0x12628], rbx
0026AEAB: 4885db test rbx, rbx
0026AEAE: 7542 jne 0x26aef2
0026AEB0: 488b9518ffffff mov rdx, qword ptr [rbp - 0xe8]
0026AEB7: e8e4eaecff call 0x1399a0
0026AEBC: 488b8d18ffffff mov rcx, qword ptr [rbp - 0xe8]
0026AEC3: 8b8140260100 mov eax, dword ptr [rcx + 0x12640]
0026AEC9: 488b9928260100 mov rbx, qword ptr [rcx + 0x12628]
0026AED0: 48c1e002 shl rax, 2
0026AED4: 48038120260100 add rax, qword ptr [rcx + 0x12620]
0026AEDB: 4c29eb sub rbx, r13
0026AEDE: 4883e3f0 and rbx, 0xfffffffffffffff0
0026AEE2: 4839c3 cmp rbx, rax
0026AEE5: 0f8c17130000 jl 0x26c202
0026AEEB: 48899928260100 mov qword ptr [rcx + 0x12628], rbx
0026AEF2: 4889d8 mov rax, rbx
0026AEF5: 482b05943e150e sub rax, qword ptr [rip + 0xe153e94]
0026AEFC: 8b0da23e150e mov ecx, dword ptr [rip + 0xe153ea2]
0026AF02: 31d2 xor edx, edx
0026AF04: 4889df mov rdi, rbx
0026AF07: 48f7f1 div rcx
0026AF0A: 488b0d873e150e mov rcx, qword ptr [rip + 0xe153e87]
0026AF11: 4c89ea mov rdx, r13
0026AF14: 89c0 mov eax, eax
0026AF16: 488d0480 lea rax, [rax + rax*4]
0026AF1A: 48c1e004 shl rax, 4
0026AF1E: ff440120 inc dword ptr [rcx + rax + 0x20]
0026AF22: 498b742408 mov rsi, qword ptr [r12 + 8]
0026AF27: e814c9cf08 call 0x8f67840
0026AF2C: 4c8ba500ffffff mov r12, qword ptr [rbp - 0x100]
0026AF33: 488d5580 lea rdx, [rbp - 0x80]
0026AF37: 498b7c2408 mov rdi, qword ptr [r12 + 8]
0026AF3C: 418b742438 mov esi, dword ptr [r12 + 0x38]
0026AF41: e82ab82c08 call 0x8536770
0026AF46: 488b8d08ffffff mov rcx, qword ptr [rbp - 0xf8]
0026AF4D: 31f6 xor esi, esi
0026AF4F: 41ba01000000 mov r10d, 1
0026AF55: 4c89ff mov rdi, r15
0026AF58: ba03000000 mov edx, 3
0026AF5D: 41b903000000 mov r9d, 3
0026AF63: 0fb7490e movzx ecx, word ptr [rcx + 0xe]
0026AF67: f6c112 test cl, 0x12
0026AF6A: 400f95c6 setne sil
0026AF6E: 4903442410 add rax, qword ptr [r12 + 0x10]
0026AF73: 31c9 xor ecx, ecx
0026AF75: 4989c0 mov r8, rax
0026AF78: 4152 push r10
0026AF7A: 6a00 push 0
0026AF7C: 4152 push r10
0026AF7E: 4156 push r14
0026AF80: 53 push rbx
0026AF81: 4152 push r10
0026AF83: e828e1cf08 call 0x8f690b0
0026AF88: 4883c430 add rsp, 0x30
0026AF8C: 482b1dfd3d150e sub rbx, qword ptr [rip + 0xe153dfd]
0026AF93: 8b0d0b3e150e mov ecx, dword ptr [rip + 0xe153e0b]
0026AF99: 31d2 xor edx, edx
0026AF9B: 4889d8 mov rax, rbx
0026AF9E: 48f7f1 div rcx
0026AFA1: 488b0df03d150e mov rcx, qword ptr [rip + 0xe153df0]
0026AFA8: 89c0 mov eax, eax
0026AFAA: 488d0480 lea rax, [rax + rax*4]
0026AFAE: 48c1e004 shl rax, 4
0026AFB2: ff4c0120 dec dword ptr [rcx + rax + 0x20]
0026AFB6: 0f85f9110000 jne 0x26c1b5
0026AFBC: 488b9518ffffff mov rdx, qword ptr [rbp - 0xe8]
0026AFC3: 4801c1 add rcx, rax
0026AFC6: 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0026AFCE: 488b8280210100 mov rax, qword ptr [rdx + 0x12180]
0026AFD5: 488908 mov qword ptr [rax], rcx
0026AFD8: 4883c138 add rcx, 0x38
0026AFDC: 48898a80210100 mov qword ptr [rdx + 0x12180], rcx
0026AFE3: ff8288210100 inc dword ptr [rdx + 0x12188]
0026AFE9: e9c7110000 jmp 0x26c1b5
0026AFEE: 663d8009 cmp ax, 0x980
0026AFF2: 0f84bd110000 je 0x26c1b5
0026AFF8: 8b7638 mov esi, dword ptr [rsi + 0x38]
0026AFFB: 488bbd08ffffff mov rdi, qword ptr [rbp - 0xf8]
0026B002: 488d9540ffffff lea rdx, [rbp - 0xc0]
0026B009: e862b72c08 call 0x8536770
0026B00E: 4c8ba5e8feffff mov r12, qword ptr [rbp - 0x118]
0026B015: 488bbd10ffffff mov rdi, qword ptr [rbp - 0xf0]
0026B01C: 488d9530ffffff lea rdx, [rbp - 0xd0]
0026B023: 4989c5 mov r13, rax
0026B026: 418b742438 mov esi, dword ptr [r12 + 0x38]
0026B02B: e840b72c08 call 0x8536770
0026B030: 498b5c2418 mov rbx, qword ptr [r12 + 0x18]
0026B035: 4883fbff cmp rbx, -1
0026B039: 7511 jne 0x26b04c
0026B03B: 8b8d40ffffff mov ecx, dword ptr [rbp - 0xc0]
0026B041: 8b9d30ffffff mov ebx, dword ptr [rbp - 0xd0]
0026B047: 39d9 cmp ecx, ebx
0026B049: 0f42d9 cmovb ebx, ecx
0026B04C: 488b0dc531150e mov rcx, qword ptr [rip + 0xe1531c5]
0026B053: 4903442410 add rax, qword ptr [r12 + 0x10]
0026B058: 488b9500ffffff mov rdx, qword ptr [rbp - 0x100]
0026B05F: 4c8d6580 lea r12, [rbp - 0x80]
0026B063: 4c89ff mov rdi, r15
0026B066: 4c8bb100010000 mov r14, qword ptr [rcx + 0x100]
0026B06D: 89d9 mov ecx, ebx
0026B06F: 81e1f0ffff00 and ecx, 0xfffff0
0026B075: 48c1e804 shr rax, 4
0026B079: 48c1e128 shl rcx, 0x28
0026B07D: 4809c8 or rax, rcx
0026B080: 49890424 mov qword ptr [r12], rax
0026B084: 4c036a10 add r13, qword ptr [rdx + 0x10]
0026B088: 49c1ed04 shr r13, 4
0026B08C: 4909cd or r13, rcx
0026B08F: 4d896c2408 mov qword ptr [r12 + 8], r13
0026B094: 498b7620 mov rsi, qword ptr [r14 + 0x20]
0026B098: 410fb6565c movzx edx, byte ptr [r14 + 0x5c]
0026B09D: e82ee0cf08 call 0x8f690d0
0026B0A2: 498b4608 mov rax, qword ptr [r14 + 8]
0026B0A6: 498b4e28 mov rcx, qword ptr [r14 + 0x28]
0026B0AA: 4c89ff mov rdi, r15
0026B0AD: 4c89e2 mov rdx, r12
0026B0B0: 488b00 mov rax, qword ptr [rax]
0026B0B3: 0fb74002 movzx eax, word ptr [rax + 2]
0026B0B7: 034114 add eax, dword ptr [rcx + 0x14]
0026B0BA: b904000000 mov ecx, 4
0026B0BF: 0fb6f0 movzx esi, al
0026B0C2: 81c640020000 add esi, 0x240
0026B0C8: e893decf08 call 0x8f68f60
0026B0CD: 498b4628 mov rax, qword ptr [r14 + 0x28]
0026B0D1: 448b4010 mov r8d, dword ptr [rax + 0x10]
0026B0D5: 41f6c001 test r8b, 1
0026B0D9: 7420 je 0x26b0fb
0026B0DB: 83c30f add ebx, 0xf
0026B0DE: 4c89ff mov rdi, r15
0026B0E1: ba01000000 mov edx, 1
0026B0E6: b901000000 mov ecx, 1
0026B0EB: c1eb04 shr ebx, 4
0026B0EE: 83c33f add ebx, 0x3f
0026B0F1: c1eb06 shr ebx, 6
0026B0F4: 89de mov esi, ebx
0026B0F6: e835decf08 call 0x8f68f30
0026B0FB: 488b8d18ffffff mov rcx, qword ptr [rbp - 0xe8]
0026B102: 48b8fff0020070000000 movabs rax, 0x700002f0ff
0026B10C: 480981b8230100 or qword ptr [rcx + 0x123b8], rax
0026B113: 48c7411800000000 mov qword ptr [rcx + 0x18], 0
0026B11B: c78128e7010000000000 mov dword ptr [rcx + 0x1e728], 0
0026B125: e98b100000 jmp 0x26c1b5
0026B12A: 89c2 mov edx, eax
0026B12C: 48898588feffff mov qword ptr [rbp - 0x178], rax
0026B133: 89d0 mov eax, edx
0026B135: 418d4eba lea ecx, [r14 - 0x46]
0026B139: 4531ed xor r13d, r13d
0026B13C: c785d8feffff00000000 mov dword ptr [rbp - 0x128], 0
0026B146: 488985d0feffff mov qword ptr [rbp - 0x130], rax
0026B14D: 4489f0 mov eax, r14d
0026B150: 80f91d cmp cl, 0x1d
0026B153: 772e ja 0x26b183
0026B155: 0fb6c9 movzx ecx, cl
0026B158: b8ff7f003f mov eax, 0x3f007fff
0026B15D: c785d8feffff00000000 mov dword ptr [rbp - 0x128], 0
0026B167: 0fa3c8 bt eax, ecx
0026B16A: 4489f0 mov eax, r14d
0026B16D: 7314 jae 0x26b183
0026B16F: 488d059e23c209 lea rax, [rip + 0x9c2239e]
0026B176: c785d8feffff02000000 mov dword ptr [rbp - 0x128], 2
0026B180: 8a0401 mov al, byte ptr [rcx + rax]
0026B183: 0fb6f8 movzx edi, al
0026B186: be02000000 mov esi, 2
0026B18B: e8007e0d01 call 0x1342f90
0026B190: 488985b8feffff mov qword ptr [rbp - 0x148], rax
0026B197: 3db6000000 cmp eax, 0xb6
0026B19C: 7717 ja 0x26b1b5
0026B19E: 0fb6d0 movzx edx, al
0026B1A1: 488d0df89fc509 lea rcx, [rip + 0x9c59ff8]
0026B1A8: 4c8b2cd1 mov r13, qword ptr [rcx + rdx*8]
0026B1AC: 4d89ec mov r12, r13
0026B1AF: 4183fd3c cmp r13d, 0x3c
0026B1B3: 7722 ja 0x26b1d7
0026B1B5: 4183e43f and r12d, 0x3f
0026B1B9: 488d0df0aac509 lea rcx, [rip + 0x9c5aaf0]
0026B1C0: 428b94a1d0030000 mov edx, dword ptr [rcx + r12*4 + 0x3d0]
0026B1C8: 89c1 mov ecx, eax
0026B1CA: 85d2 test edx, edx
0026B1CC: 0f45ca cmovne ecx, edx
0026B1CF: 4585ed test r13d, r13d
0026B1D2: 0f44ca cmove ecx, edx
0026B1D5: eb02 jmp 0x26b1d9
0026B1D7: 89c1 mov ecx, eax
0026B1D9: 488b8500ffffff mov rax, qword ptr [rbp - 0x100]
0026B1E0: 398dd0feffff cmp dword ptr [rbp - 0x130], ecx
0026B1E6: 0f85c90f0000 jne 0x26c1b5
0026B1EC: 488b9508ffffff mov rdx, qword ptr [rbp - 0xf8]
0026B1F3: 8b4038 mov eax, dword ptr [rax + 0x38]
0026B1F6: 0fb6f3 movzx esi, bl
0026B1F9: 408a7a3e mov dil, byte ptr [rdx + 0x3e]
0026B1FD: 440fb7423c movzx r8d, word ptr [rdx + 0x3c]
0026B202: ba01000000 mov edx, 1
0026B207: 4080ff03 cmp dil, 3
0026B20B: 4088bdf0feffff mov byte ptr [rbp - 0x110], dil
0026B212: 410f45d0 cmovne edx, r8d
0026B216: 8995acfeffff mov dword ptr [rbp - 0x154], edx
0026B21C: 83fe37 cmp esi, 0x37
0026B21F: 0f85b0040000 jne 0x26b6d5
0026B225: 31d2 xor edx, edx
0026B227: 80fb76 cmp bl, 0x76
0026B22A: 41b900002000 mov r9d, 0x200000
0026B230: 0f94c2 sete dl
0026B233: c1e214 shl edx, 0x14
0026B236: 81c200001000 add edx, 0x100000
0026B23C: 80fb14 cmp bl, 0x14
0026B23F: 440f45ca cmovne r9d, edx
0026B243: 488b9508ffffff mov rdx, qword ptr [rbp - 0xf8]
0026B24A: 410fb6fe movzx edi, r14b
0026B24E: 89b540feffff mov dword ptr [rbp - 0x1c0], esi
0026B254: 0fb65242 movzx edx, byte ptr [rdx + 0x42]
0026B258: 899534feffff mov dword ptr [rbp - 0x1cc], edx
0026B25E: 83f8ff cmp eax, -1
0026B261: 0f84700f0000 je 0x26c1d7
0026B267: 448b8dacfeffff mov r9d, dword ptr [rbp - 0x154]
0026B26E: 4189d2 mov r10d, edx
0026B271: 440fafca imul r9d, edx
0026B275: 31d2 xor edx, edx
0026B277: 41f7f1 div r9d
0026B27A: 4189c5 mov r13d, eax
0026B27D: 89d0 mov eax, edx
0026B27F: 31d2 xor edx, edx
0026B281: 41f7f2 div r10d
0026B284: 41c1e504 shl r13d, 4
0026B288: 41ba01000000 mov r10d, 1
0026B28E: 4183e510 and r13d, 0x10
0026B292: 83e20f and edx, 0xf
0026B295: c1e005 shl eax, 5
0026B298: 0fb7c0 movzx eax, ax
0026B29B: 4109c5 or r13d, eax
0026B29E: b801000000 mov eax, 1
0026B2A3: 4109d5 or r13d, edx
0026B2A6: ba00001000 mov edx, 0x100000
0026B2AB: 4c8bb510ffffff mov r14, qword ptr [rbp - 0xf0]
0026B2B2: 4c8b8de8feffff mov r9, qword ptr [rbp - 0x118]
0026B2B9: 83e00f and eax, 0xf
0026B2BC: 41c1e215 shl r10d, 0x15
0026B2C0: 81e200001000 and edx, 0x100000
0026B2C6: 41bb01000000 mov r11d, 1
0026B2CC: c1e010 shl eax, 0x10
0026B2CF: 4109c2 or r10d, eax
0026B2D2: 4509ea or r10d, r13d
0026B2D5: 458a663e mov r12b, byte ptr [r14 + 0x3e]
0026B2D9: 418b4138 mov eax, dword ptr [r9 + 0x38]
0026B2DD: 450fb74e3c movzx r9d, word ptr [r14 + 0x3c]
0026B2E2: 4180fc03 cmp r12b, 3
0026B2E6: 450f45d9 cmovne r11d, r9d
0026B2EA: 83ff37 cmp edi, 0x37
0026B2ED: 0f8508040000 jne 0x26b6fb
0026B2F3: 450fb67642 movzx r14d, byte ptr [r14 + 0x42]
0026B2F8: 4409d2 or edx, r10d
0026B2FB: 4488a524ffffff mov byte ptr [rbp - 0xdc], r12b
0026B302: 89bdc0feffff mov dword ptr [rbp - 0x140], edi
0026B308: 83f8ff cmp eax, -1
0026B30B: 0f84da0e0000 je 0x26c1eb
0026B311: 450fafde imul r11d, r14d
0026B315: 4189d4 mov r12d, edx
0026B318: 31d2 xor edx, edx
0026B31A: 41f7f3 div r11d
0026B31D: 41bb01000000 mov r11d, 1
0026B323: 89d0 mov eax, edx
0026B325: 31d2 xor edx, edx
0026B327: 41f7f6 div r14d
0026B32A: 41be01000000 mov r14d, 1
0026B330: 83e20f and edx, 0xf
0026B333: c1e005 shl eax, 5
0026B336: 0fb7c0 movzx eax, ax
0026B339: 09d0 or eax, edx
0026B33B: 4489e2 mov edx, r12d
0026B33E: 448aa524ffffff mov r12b, byte ptr [rbp - 0xdc]
0026B345: 48898590feffff mov qword ptr [rbp - 0x170], rax
0026B34C: b810040000 mov eax, 0x410
0026B351: 4181e3ff070000 and r11d, 0x7ff
0026B358: 899584feffff mov dword ptr [rbp - 0x17c], edx
0026B35E: c1ea15 shr edx, 0x15
0026B361: 4183e60f and r14d, 0xf
0026B365: c4c278f7c2 bextr eax, r10d, eax
0026B36A: 4489de mov esi, r11d
0026B36D: 4c8b9500ffffff mov r10, qword ptr [rbp - 0x100]
0026B374: 899574feffff mov dword ptr [rbp - 0x18c], edx
0026B37A: 8985e4feffff mov dword ptr [rbp - 0x11c], eax
0026B380: 0fafc2 imul eax, edx
0026B383: 410faff6 imul esi, r14d
0026B387: 39f0 cmp eax, esi
0026B389: 0f85260e0000 jne 0x26c1b5
0026B38F: 83f801 cmp eax, 1
0026B392: 0f94c0 sete al
0026B395: 4438a5f0feffff cmp byte ptr [rbp - 0x110], r12b
0026B39C: 0f94c2 sete dl
0026B39F: 44399d74feffff cmp dword ptr [rbp - 0x18c], r11d
0026B3A6: 0f85090e0000 jne 0x26c1b5
0026B3AC: 4439b5e4feffff cmp dword ptr [rbp - 0x11c], r14d
0026B3B3: 0f85fc0d0000 jne 0x26c1b5
0026B3B9: 08c2 or dl, al
0026B3BB: 0f84f40d0000 je 0x26c1b5
0026B3C1: 80bdf0feffff02 cmp byte ptr [rbp - 0x110], 2
0026B3C8: c6852effffff01 mov byte ptr [rbp - 0xd2], 1
0026B3CF: c6852fffffff01 mov byte ptr [rbp - 0xd1], 1
0026B3D6: 0f92c0 setb al
0026B3D9: 664183f802 cmp r8w, 2
0026B3DE: 0f93c2 setae dl
0026B3E1: 84d0 test al, dl
0026B3E3: 7530 jne 0x26b415
0026B3E5: 80bdf0feffff02 cmp byte ptr [rbp - 0x110], 2
0026B3EC: c6852fffffff01 mov byte ptr [rbp - 0xd1], 1
0026B3F3: 0f94c0 sete al
0026B3F6: 664183f807 cmp r8w, 7
0026B3FB: 0f93c2 setae dl
0026B3FE: 84d0 test al, dl
0026B400: 7513 jne 0x26b415
0026B402: 488b8508ffffff mov rax, qword ptr [rbp - 0xf8]
0026B409: 8a4045 mov al, byte ptr [rax + 0x45]
0026B40C: c0e807 shr al, 7
0026B40F: 88852fffffff mov byte ptr [rbp - 0xd1], al
0026B415: 4180fc02 cmp r12b, 2
0026B419: 0f92c0 setb al
0026B41C: 664183f902 cmp r9w, 2
0026B421: 0f93c2 setae dl
0026B424: 84d0 test al, dl
0026B426: 7409 je 0x26b431
0026B428: 4c8bb510ffffff mov r14, qword ptr [rbp - 0xf0]
0026B42F: eb27 jmp 0x26b458
0026B431: 4c8bb510ffffff mov r14, qword ptr [rbp - 0xf0]
0026B438: 4180fc02 cmp r12b, 2
0026B43C: 0f94c0 sete al
0026B43F: 664183f907 cmp r9w, 7
0026B444: 0f93c2 setae dl
0026B447: 84d0 test al, dl
0026B449: 750d jne 0x26b458
0026B44B: 418a4645 mov al, byte ptr [r14 + 0x45]
0026B44F: c0e807 shr al, 7
0026B452: 88852effffff mov byte ptr [rbp - 0xd2], al
0026B458: 4489e8 mov eax, r13d
0026B45B: 418b5220 mov edx, dword ptr [r10 + 0x20]
0026B45F: 4d89d1 mov r9, r10
0026B462: 418b7a24 mov edi, dword ptr [r10 + 0x24]
0026B466: 83e00f and eax, 0xf
0026B469: 418b7128 mov esi, dword ptr [r9 + 0x28]
0026B46D: 48898598feffff mov qword ptr [rbp - 0x168], rax
0026B474: 418b422c mov eax, dword ptr [r10 + 0x2c]
0026B478: 899520ffffff mov dword ptr [rbp - 0xe0], edx
0026B47E: 4189c2 mov r10d, eax
0026B481: 4131d2 xor r10d, edx
0026B484: 418b5130 mov edx, dword ptr [r9 + 0x30]
0026B488: 458b4934 mov r9d, dword ptr [r9 + 0x34]
0026B48C: 4189d3 mov r11d, edx
0026B48F: 4131fb xor r11d, edi
0026B492: 4509d3 or r11d, r10d
0026B495: 7567 jne 0x26b4fe
0026B497: 89fa mov edx, edi
0026B499: 4139f1 cmp r9d, esi
0026B49C: 7560 jne 0x26b4fe
0026B49E: 488b9508ffffff mov rdx, qword ptr [rbp - 0xf8]
0026B4A5: 4c8b9598feffff mov r10, qword ptr [rbp - 0x168]
0026B4AC: 41b901000000 mov r9d, 1
0026B4B2: c78500ffffff00000000 mov dword ptr [rbp - 0x100], 0
0026B4BC: 0fb74238 movzx eax, word ptr [rdx + 0x38]
0026B4C0: 0fb7523a movzx edx, word ptr [rdx + 0x3a]
0026B4C4: c4e22bf7c0 shrx eax, eax, r10d
0026B4C9: c4e22bf7d2 shrx edx, edx, r10d
0026B4CE: 83f801 cmp eax, 1
0026B4D1: 83d000 adc eax, 0
0026B4D4: 83fa01 cmp edx, 1
0026B4D7: 83d200 adc edx, 0
0026B4DA: 80bdf0feffff03 cmp byte ptr [rbp - 0x110], 3
0026B4E1: 750d jne 0x26b4f0
0026B4E3: c4422bf7c8 shrx r9d, r8d, r10d
0026B4E8: 4183f901 cmp r9d, 1
0026B4EC: 4183d100 adc r9d, 0
0026B4F0: 31ff xor edi, edi
0026B4F2: c78520ffffff00000000 mov dword ptr [rbp - 0xe0], 0
0026B4FC: eb11 jmp 0x26b50f
0026B4FE: 2b8520ffffff sub eax, dword ptr [rbp - 0xe0]
0026B504: 29fa sub edx, edi
0026B506: 89b500ffffff mov dword ptr [rbp - 0x100], esi
0026B50C: 4129f1 sub r9d, esi
0026B50F: 448b8528ffffff mov r8d, dword ptr [rbp - 0xd8]
0026B516: 4c8b95e8feffff mov r10, qword ptr [rbp - 0x118]
0026B51D: c4e23bf7c0 shrx eax, eax, r8d
0026B522: 458b5a20 mov r11d, dword ptr [r10 + 0x20]
0026B526: 418b7224 mov esi, dword ptr [r10 + 0x24]
0026B52A: 83f801 cmp eax, 1
0026B52D: 83d000 adc eax, 0
0026B530: 8985a8feffff mov dword ptr [rbp - 0x158], eax
0026B536: c4e23bf7c2 shrx eax, edx, r8d
0026B53B: 418b5230 mov edx, dword ptr [r10 + 0x30]
0026B53F: 83f801 cmp eax, 1
0026B542: 83d000 adc eax, 0
0026B545: 8985a4feffff mov dword ptr [rbp - 0x15c], eax
0026B54B: c4c23bf7c1 shrx eax, r9d, r8d
0026B550: 83f801 cmp eax, 1
0026B553: 4189d1 mov r9d, edx
0026B556: 83d000 adc eax, 0
0026B559: 4131f1 xor r9d, esi
0026B55C: 898580feffff mov dword ptr [rbp - 0x180], eax
0026B562: 488b8590feffff mov rax, qword ptr [rbp - 0x170]
0026B569: 83e00f and eax, 0xf
0026B56C: 48898558feffff mov qword ptr [rbp - 0x1a8], rax
0026B573: 418b422c mov eax, dword ptr [r10 + 0x2c]
0026B577: 4189c0 mov r8d, eax
0026B57A: 4531d8 xor r8d, r11d
0026B57D: 4509c1 or r9d, r8d
0026B580: 458b4228 mov r8d, dword ptr [r10 + 0x28]
0026B584: 7547 jne 0x26b5cd
0026B586: 89f2 mov edx, esi
0026B588: 453b4234 cmp r8d, dword ptr [r10 + 0x34]
0026B58C: 753f jne 0x26b5cd
0026B58E: 410fb74638 movzx eax, word ptr [r14 + 0x38]
0026B593: 4c8b8558feffff mov r8, qword ptr [rbp - 0x1a8]
0026B59A: 410fb7563a movzx edx, word ptr [r14 + 0x3a]
0026B59F: c785fcfeffff00000000 mov dword ptr [rbp - 0x104], 0
0026B5A9: c785e8feffff00000000 mov dword ptr [rbp - 0x118], 0
0026B5B3: c4e23bf7c0 shrx eax, eax, r8d
0026B5B8: c4e23bf7d2 shrx edx, edx, r8d
0026B5BD: 83f801 cmp eax, 1
0026B5C0: 83d000 adc eax, 0
0026B5C3: 83fa01 cmp edx, 1
0026B5C6: 83d200 adc edx, 0
0026B5C9: 31f6 xor esi, esi
0026B5CB: eb13 jmp 0x26b5e0
0026B5CD: 448985fcfeffff mov dword ptr [rbp - 0x104], r8d
0026B5D4: 44899de8feffff mov dword ptr [rbp - 0x118], r11d
0026B5DB: 4429d8 sub eax, r11d
0026B5DE: 29f2 sub edx, esi
0026B5E0: 4180fc02 cmp r12b, 2
0026B5E4: 448b95d8feffff mov r10d, dword ptr [rbp - 0x128]
0026B5EB: 410f94c1 sete r9b
0026B5EF: 80bdf0feffff02 cmp byte ptr [rbp - 0x110], 2
0026B5F6: c4e22bf7c0 shrx eax, eax, r10d
0026B5FB: c4e22bf7d2 shrx edx, edx, r10d
0026B600: 410f94c0 sete r8b
0026B604: 83f801 cmp eax, 1
0026B607: 83d000 adc eax, 0
0026B60A: 83fa01 cmp edx, 1
0026B60D: 83d200 adc edx, 0
0026B610: 83bd98feffff00 cmp dword ptr [rbp - 0x168], 0
0026B617: 410f95c2 setne r10b
0026B61B: 83bd58feffff00 cmp dword ptr [rbp - 0x1a8], 0
0026B622: 410f95c3 setne r11b
0026B626: 83bde4feffff01 cmp dword ptr [rbp - 0x11c], 1
0026B62D: 410f95c6 setne r14b
0026B631: 4584f0 test r8b, r14b
0026B634: 0f857b0b0000 jne 0x26c1b5
0026B63A: 4520d9 and r9b, r11b
0026B63D: 0f85720b0000 jne 0x26c1b5
0026B643: 4520d0 and r8b, r10b
0026B646: 0f85690b0000 jne 0x26c1b5
0026B64C: 3995a4feffff cmp dword ptr [rbp - 0x15c], edx
0026B652: 0f855d0b0000 jne 0x26c1b5
0026B658: 3985a8feffff cmp dword ptr [rbp - 0x158], eax
0026B65E: 0f85510b0000 jne 0x26c1b5
0026B664: 8b8540feffff mov eax, dword ptr [rbp - 0x1c0]
0026B66A: 4c89ad60feffff mov qword ptr [rbp - 0x1a0], r13
0026B671: 89bd38feffff mov dword ptr [rbp - 0x1c8], edi
0026B677: 89b5ccfeffff mov dword ptr [rbp - 0x134], esi
0026B67D: 83f876 cmp eax, 0x76
0026B680: 7405 je 0x26b687
0026B682: 83f814 cmp eax, 0x14
0026B685: 7527 jne 0x26b6ae
0026B687: 8b95c0feffff mov edx, dword ptr [rbp - 0x140]
0026B68D: b804000000 mov eax, 4
0026B692: 41bd80000000 mov r13d, 0x80
0026B698: 41b401 mov r12b, 1
0026B69B: 83fa14 cmp edx, 0x14
0026B69E: 742c je 0x26b6cc
0026B6A0: 4c8bb510ffffff mov r14, qword ptr [rbp - 0xf0]
0026B6A7: 83fa76 cmp edx, 0x76
0026B6AA: 750d jne 0x26b6b9
0026B6AC: eb75 jmp 0x26b723
0026B6AE: 4c8bb510ffffff mov r14, qword ptr [rbp - 0xf0]
0026B6B5: 84db test bl, bl
0026B6B7: 7e5c jle 0x26b715
0026B6B9: fecb dec bl
0026B6BB: 488d15321ac209 lea rdx, [rip + 0x9c21a32]
0026B6C2: 0fb6c3 movzx eax, bl
0026B6C5: 8b0482 mov eax, dword ptr [rdx + rax*4]
0026B6C8: ffc8 dec eax
0026B6CA: eb4e jmp 0x26b71a
0026B6CC: 4c8bb510ffffff mov r14, qword ptr [rbp - 0xf0]
0026B6D3: eb4e jmp 0x26b723
0026B6D5: 83fe14 cmp esi, 0x14
0026B6D8: 0f8447fbffff je 0x26b225
0026B6DE: 83fe28 cmp esi, 0x28
0026B6E1: 0f843efbffff je 0x26b225
0026B6E7: 41b900001000 mov r9d, 0x100000
0026B6ED: 83fe76 cmp esi, 0x76
0026B6F0: 0f842ffbffff je 0x26b225
0026B6F6: e948fbffff jmp 0x26b243
0026B6FB: 83ff14 cmp edi, 0x14
0026B6FE: 0f84effbffff je 0x26b2f3
0026B704: 83ff28 cmp edi, 0x28
0026B707: 0f84e6fbffff je 0x26b2f3
0026B70D: 83ff76 cmp edi, 0x76
0026B710: e9defbffff jmp 0x26b2f3
0026B715: b8ffffffff mov eax, 0xffffffff
0026B71A: 41bd40000000 mov r13d, 0x40
0026B720: 4531e4 xor r12d, r12d
0026B723: 408ab524ffffff mov sil, byte ptr [rbp - 0xdc]
0026B72A: 89c9 mov ecx, ecx
0026B72C: 448a85f0feffff mov r8b, byte ptr [rbp - 0x110]
0026B733: 48898dc0feffff mov qword ptr [rbp - 0x140], rcx
0026B73A: 31c9 xor ecx, ecx
0026B73C: 4080fe03 cmp sil, 3
0026B740: 0f95c1 setne cl
0026B743: 31d2 xor edx, edx
0026B745: 83c103 add ecx, 3
0026B748: 4080fe02 cmp sil, 2
0026B74C: be02000000 mov esi, 2
0026B751: 0f94c2 sete dl
0026B754: 0f44ce cmove ecx, esi
0026B757: 80bd2effffff00 cmp byte ptr [rbp - 0xd2], 0
0026B75E: 0f45ca cmovne ecx, edx
0026B761: 31d2 xor edx, edx
0026B763: 4180f803 cmp r8b, 3
0026B767: 0f95c2 setne dl
0026B76A: 31ff xor edi, edi
0026B76C: 8d0c89 lea ecx, [rcx + rcx*4]
0026B76F: 83c203 add edx, 3
0026B772: 4180f802 cmp r8b, 2
0026B776: 400f94c7 sete dil
0026B77A: 0f44d6 cmove edx, esi
0026B77D: 80bd2fffffff00 cmp byte ptr [rbp - 0xd1], 0
0026B784: 0f45d7 cmovne edx, edi
0026B787: 01c1 add ecx, eax
0026B789: 4c89ff mov rdi, r15
0026B78C: 8d1492 lea edx, [rdx + rdx*4]
0026B78F: 8d1492 lea edx, [rdx + rdx*4]
0026B792: 01d1 add ecx, edx
0026B794: 488d159526150e lea rdx, [rip + 0xe152695]
0026B79B: 4863c1 movsxd rax, ecx
0026B79E: 488b04c2 mov rax, qword ptr [rdx + rax*8]
0026B7A2: 48898510feffff mov qword ptr [rbp - 0x1f0], rax
0026B7A9: 488b8000010000 mov rax, qword ptr [rax + 0x100]
0026B7B0: 488b7020 mov rsi, qword ptr [rax + 0x20]
0026B7B4: 0fb6505c movzx edx, byte ptr [rax + 0x5c]
0026B7B8: 48898540feffff mov qword ptr [rbp - 0x1c0], rax
0026B7BF: e80cd9cf08 call 0x8f690d0
0026B7C4: 488b8d18ffffff mov rcx, qword ptr [rbp - 0xe8]
0026B7CB: 8b8140260100 mov eax, dword ptr [rcx + 0x12640]
0026B7D1: 4c8bb928260100 mov r15, qword ptr [rcx + 0x12628]
0026B7D8: 48c1e002 shl rax, 2
0026B7DC: 48038120260100 add rax, qword ptr [rcx + 0x12620]
0026B7E3: 4d29ef sub r15, r13
0026B7E6: 4983e7fc and r15, 0xfffffffffffffffc
0026B7EA: 4939c7 cmp r15, rax
0026B7ED: 7c0c jl 0x26b7fb
0026B7EF: 4c89b928260100 mov qword ptr [rcx + 0x12628], r15
0026B7F6: 4d85ff test r15, r15
0026B7F9: 7542 jne 0x26b83d
0026B7FB: 488b9518ffffff mov rdx, qword ptr [rbp - 0xe8]
0026B802: e899e1ecff call 0x1399a0
0026B807: 488b8d18ffffff mov rcx, qword ptr [rbp - 0xe8]
0026B80E: 8b8140260100 mov eax, dword ptr [rcx + 0x12640]
0026B814: 4c8bb928260100 mov r15, qword ptr [rcx + 0x12628]
0026B81B: 48c1e002 shl rax, 2
0026B81F: 48038120260100 add rax, qword ptr [rcx + 0x12620]
0026B826: 4d29ef sub r15, r13
0026B829: 4983e7fc and r15, 0xfffffffffffffffc
0026B82D: 4939c7 cmp r15, rax
0026B830: 0f8cd3090000 jl 0x26c209
0026B836: 4c89b928260100 mov qword ptr [rcx + 0x12628], r15
0026B83D: 488bb508ffffff mov rsi, qword ptr [rbp - 0xf8]
0026B844: 4d8d6e38 lea r13, [r14 + 0x38]
0026B848: 498d4f20 lea rcx, [r15 + 0x20]
0026B84C: 488d5638 lea rdx, [rsi + 0x38]
0026B850: 4584e4 test r12b, r12b
0026B853: 7434 je 0x26b889
0026B855: 488bbd88feffff mov rdi, qword ptr [rbp - 0x178]
0026B85C: 488b4628 mov rax, qword ptr [rsi + 0x28]
0026B860: 48898d48feffff mov qword ptr [rbp - 0x1b8], rcx
0026B867: 4c89ad50feffff mov qword ptr [rbp - 0x1b0], r13
0026B86E: 48c1ef20 shr rdi, 0x20
0026B872: 4885c0 test rax, rax
0026B875: 746d je 0x26b8e4
0026B877: 488b4018 mov rax, qword ptr [rax + 0x18]
0026B87B: c5fc1000 vmovups ymm0, ymmword ptr [rax]
0026B87F: c4c17c1107 vmovups ymmword ptr [r15], ymm0
0026B884: e991000000 jmp 0x26b91a
0026B889: 4989cc mov r12, rcx
0026B88C: 488b8d88feffff mov rcx, qword ptr [rbp - 0x178]
0026B893: 488b9db8feffff mov rbx, qword ptr [rbp - 0x148]
0026B89A: 48b800000000ffffffff movabs rax, 0xffffffff00000000
0026B8A4: 448b8528ffffff mov r8d, dword ptr [rbp - 0xd8]
0026B8AB: 4c89ff mov rdi, r15
0026B8AE: 4821c1 and rcx, rax
0026B8B1: 480b8dd0feffff or rcx, qword ptr [rbp - 0x130]
0026B8B8: 4821c3 and rbx, rax
0026B8BB: 480b9dc0feffff or rbx, qword ptr [rbp - 0x140]
0026B8C2: e819ad2c08 call 0x85365e0
0026B8C7: 448b85d8feffff mov r8d, dword ptr [rbp - 0x128]
0026B8CE: 4c89e7 mov rdi, r12
0026B8D1: 4c89f6 mov rsi, r14
0026B8D4: 4c89ea mov rdx, r13
0026B8D7: 4889d9 mov rcx, rbx
0026B8DA: e801ad2c08 call 0x85365e0
0026B8DF: e9e2020000 jmp 0x26bbc6
0026B8E4: 0fb6463f movzx eax, byte ptr [rsi + 0x3f]
0026B8E8: 0fb74e0e movzx ecx, word ptr [rsi + 0xe]
0026B8EC: 440fb7464c movzx r8d, word ptr [rsi + 0x4c]
0026B8F1: 4c8b6618 mov r12, qword ptr [rsi + 0x18]
0026B8F5: 488d5d80 lea rbx, [rbp - 0x80]
0026B8F9: 4989fe mov r14, rdi
0026B8FC: 4889d6 mov rsi, rdx
0026B8FF: 4889df mov rdi, rbx
0026B902: 89c2 mov edx, eax
0026B904: e867defaff call 0x219770
0026B909: 4c89ff mov rdi, r15
0026B90C: 4889de mov rsi, rbx
0026B90F: 4c8923 mov qword ptr [rbx], r12
0026B912: e8b998cb08 call 0x8f251d0
0026B917: 4c89f7 mov rdi, r14
0026B91A: 488b8dd0feffff mov rcx, qword ptr [rbp - 0x130]
0026B921: 498b5704 mov rdx, qword ptr [r15 + 4]
0026B925: 498b470c mov rax, qword ptr [r15 + 0xc]
0026B929: 49bdffff0f20003000f0 movabs r13, 0xf0003000200fffff
0026B933: 81e7ff0f0000 and edi, 0xfff
0026B939: 49bc0000000000c0ff0f movabs r12, 0xfffc00000000000
0026B943: 41b9000000a0 mov r9d, 0xa0000000
0026B949: c1e114 shl ecx, 0x14
0026B94C: 4889d6 mov rsi, rdx
0026B94F: 4989d0 mov r8, rdx
0026B952: 81e10000f01f and ecx, 0x1ff00000
0026B958: 4c21ee and rsi, r13
0026B95B: 49c1e81e shr r8, 0x1e
0026B95F: 4809ce or rsi, rcx
0026B962: 4889c1 mov rcx, rax
0026B965: 4181e0fc3f0000 and r8d, 0x3ffc
0026B96C: 4881e100f0ffff and rcx, 0xfffffffffffff000
0026B973: 4809f9 or rcx, rdi
0026B976: 89d7 mov edi, edx
0026B978: c1ef1e shr edi, 0x1e
0026B97B: 49894f0c mov qword ptr [r15 + 0xc], rcx
0026B97F: 428d7c0701 lea edi, [rdi + r8 + 1]
0026B984: 4531c0 xor r8d, r8d
0026B987: 83ef01 sub edi, 1
0026B98A: 410f42f8 cmovb edi, r8d
0026B98E: 4c21e2 and rdx, r12
0026B991: 4189f8 mov r8d, edi
0026B994: c1ef02 shr edi, 2
0026B997: 4801f2 add rdx, rsi
0026B99A: 89c6 mov esi, eax
0026B99C: 41c1e01e shl r8d, 0x1e
0026B9A0: 48c1e720 shl rdi, 0x20
0026B9A4: 81e6000000f0 and esi, 0xf0000000
0026B9AA: 4c09c7 or rdi, r8
0026B9AD: 4801fa add rdx, rdi
0026B9B0: 49895704 mov qword ptr [r15 + 4], rdx
0026B9B4: 4439ce cmp esi, r9d
0026B9B7: 7521 jne 0x26b9da
0026B9B9: 48ba00000000ff1f0000 movabs rdx, 0x1fff00000000
0026B9C3: 48beffffffaf00e0ffff movabs rsi, 0xffffe000afffffff
0026B9CD: 4821d0 and rax, rdx
0026B9D0: 4821f1 and rcx, rsi
0026B9D3: 4809c1 or rcx, rax
0026B9D6: 49894f0c mov qword ptr [r15 + 0xc], rcx
0026B9DA: c5f810057e528409 vmovups xmm0, xmmword ptr [rip + 0x984527e]
0026B9E2: 4c8bb508ffffff mov r14, qword ptr [rbp - 0xf8]
0026B9E9: 488d5d80 lea rbx, [rbp - 0x80]
0026B9ED: 488d9540ffffff lea rdx, [rbp - 0xc0]
0026B9F4: 48b80000000002000000 movabs rax, 0x200000000
0026B9FE: 4889df mov rdi, rbx
0026BA01: 4c89f6 mov rsi, r14
0026BA04: c5f81102 vmovups xmmword ptr [rdx], xmm0
0026BA08: c74210ff0f0000 mov dword ptr [rdx + 0x10], 0xfff
0026BA0F: 48894214 mov qword ptr [rdx + 0x14], rax
0026BA13: e898b22a08 call 0x8516cb0
0026BA18: b8f0ffff1f mov eax, 0x1ffffff0
0026BA1D: 41234657 and eax, dword ptr [r14 + 0x57]
0026BA21: b9ffffff0f mov ecx, 0xfffffff
0026BA26: 41234e54 and ecx, dword ptr [r14 + 0x54]
0026BA2A: 488bbd48feffff mov rdi, qword ptr [rbp - 0x1b8]
0026BA31: 4889de mov rsi, rbx
0026BA34: 85c0 test eax, eax
0026BA36: 0f44c8 cmove ecx, eax
0026BA39: 49034e18 add rcx, qword ptr [r14 + 0x18]
0026BA3D: 48890b mov qword ptr [rbx], rcx
0026BA40: e88b97cb08 call 0x8f251d0
0026BA45: 4c8bb510ffffff mov r14, qword ptr [rbp - 0xf0]
0026BA4C: 488bb5b8feffff mov rsi, qword ptr [rbp - 0x148]
0026BA53: 498d5f40 lea rbx, [r15 + 0x40]
0026BA57: 498b4628 mov rax, qword ptr [r14 + 0x28]
0026BA5B: 48c1ee20 shr rsi, 0x20
0026BA5F: 4885c0 test rax, rax
0026BA62: 740e je 0x26ba72
0026BA64: 488b4018 mov rax, qword ptr [rax + 0x18]
0026BA68: c5fc1000 vmovups ymm0, ymmword ptr [rax]
0026BA6C: c5fc1103 vmovups ymmword ptr [rbx], ymm0
0026BA70: eb4e jmp 0x26bac0
0026BA72: 498b4618 mov rax, qword ptr [r14 + 0x18]
0026BA76: 4889b5b8feffff mov qword ptr [rbp - 0x148], rsi
0026BA7D: 410fb74e0e movzx ecx, word ptr [r14 + 0xe]
0026BA82: 450fb7464c movzx r8d, word ptr [r14 + 0x4c]
0026BA87: 410fb6563f movzx edx, byte ptr [r14 + 0x3f]
0026BA8C: 488bb550feffff mov rsi, qword ptr [rbp - 0x1b0]
0026BA93: 488d7d80 lea rdi, [rbp - 0x80]
0026BA97: 488985d0feffff mov qword ptr [rbp - 0x130], rax
0026BA9E: e8cddcfaff call 0x219770
0026BAA3: 488b85d0feffff mov rax, qword ptr [rbp - 0x130]
0026BAAA: 488d7580 lea rsi, [rbp - 0x80]
0026BAAE: 4889df mov rdi, rbx
0026BAB1: 488906 mov qword ptr [rsi], rax
0026BAB4: e81797cb08 call 0x8f251d0
0026BAB9: 488bb5b8feffff mov rsi, qword ptr [rbp - 0x148]
0026BAC0: 488b8dc0feffff mov rcx, qword ptr [rbp - 0x140]
0026BAC7: 498b5744 mov rdx, qword ptr [r15 + 0x44]
0026BACB: 498b474c mov rax, qword ptr [r15 + 0x4c]
0026BACF: 81e6ff0f0000 and esi, 0xfff
0026BAD5: c1e114 shl ecx, 0x14
0026BAD8: 4921d5 and r13, rdx
0026BADB: 4889d7 mov rdi, rdx
0026BADE: 81e10000f01f and ecx, 0x1ff00000
0026BAE4: 48c1ef1e shr rdi, 0x1e
0026BAE8: 4909cd or r13, rcx
0026BAEB: 4889c1 mov rcx, rax
0026BAEE: 81e7fc3f0000 and edi, 0x3ffc
0026BAF4: 4881e100f0ffff and rcx, 0xfffffffffffff000
0026BAFB: 4809f1 or rcx, rsi
0026BAFE: 89d6 mov esi, edx
0026BB00: c1ee1e shr esi, 0x1e
0026BB03: 49894f4c mov qword ptr [r15 + 0x4c], rcx
0026BB07: 8d743e01 lea esi, [rsi + rdi + 1]
0026BB0B: 31ff xor edi, edi
0026BB0D: 83ee01 sub esi, 1
0026BB10: 0f42f7 cmovb esi, edi
0026BB13: 4921d4 and r12, rdx
0026BB16: 89c2 mov edx, eax
0026BB18: 89f7 mov edi, esi
0026BB1A: c1ee02 shr esi, 2
0026BB1D: 4d01ec add r12, r13
0026BB20: 81e2000000f0 and edx, 0xf0000000
0026BB26: c1e71e shl edi, 0x1e
0026BB29: 48c1e620 shl rsi, 0x20
0026BB2D: 4809fe or rsi, rdi
0026BB30: 4901f4 add r12, rsi
0026BB33: be000000a0 mov esi, 0xa0000000
0026BB38: 4d896744 mov qword ptr [r15 + 0x44], r12
0026BB3C: 39f2 cmp edx, esi
0026BB3E: 7521 jne 0x26bb61
0026BB40: 48ba00000000ff1f0000 movabs rdx, 0x1fff00000000
0026BB4A: 48beffffffaf00e0ffff movabs rsi, 0xffffe000afffffff
0026BB54: 4821d0 and rax, rdx
0026BB57: 4821f1 and rcx, rsi
0026BB5A: 4809c1 or rcx, rax
0026BB5D: 49894f4c mov qword ptr [r15 + 0x4c], rcx
0026BB61: c5f81005f7508409 vmovups xmm0, xmmword ptr [rip + 0x98450f7]
0026BB69: 4c8d6580 lea r12, [rbp - 0x80]
0026BB6D: 488d9540ffffff lea rdx, [rbp - 0xc0]
0026BB74: 48b80000000002000000 movabs rax, 0x200000000
0026BB7E: 4c89f6 mov rsi, r14
0026BB81: 498d5f60 lea rbx, [r15 + 0x60]
0026BB85: 4c89e7 mov rdi, r12
0026BB88: c5f81102 vmovups xmmword ptr [rdx], xmm0
0026BB8C: c74210ff0f0000 mov dword ptr [rdx + 0x10], 0xfff
0026BB93: 48894214 mov qword ptr [rdx + 0x14], rax
0026BB97: e814b12a08 call 0x8516cb0
0026BB9C: b8f0ffff1f mov eax, 0x1ffffff0
0026BBA1: 41234657 and eax, dword ptr [r14 + 0x57]
0026BBA5: b9ffffff0f mov ecx, 0xfffffff
0026BBAA: 41234e54 and ecx, dword ptr [r14 + 0x54]
0026BBAE: 4889df mov rdi, rbx
0026BBB1: 4c89e6 mov rsi, r12
0026BBB4: 85c0 test eax, eax
0026BBB6: 0f44c8 cmove ecx, eax
0026BBB9: 49034e18 add rcx, qword ptr [r14 + 0x18]
0026BBBD: 49890c24 mov qword ptr [r12], rcx
0026BBC1: e80a96cb08 call 0x8f251d0
0026BBC6: 81bd84feffff00002000 cmp dword ptr [rbp - 0x17c], 0x200000
0026BBD0: 488bbd60feffff mov rdi, qword ptr [rbp - 0x1a0]
0026BBD7: 448a8524ffffff mov r8b, byte ptr [rbp - 0xdc]
0026BBDE: 8b8d00ffffff mov ecx, dword ptr [rbp - 0x100]
0026BBE4: 8b95ccfeffff mov edx, dword ptr [rbp - 0x134]
0026BBEA: 8bb5e8feffff mov esi, dword ptr [rbp - 0x118]
0026BBF0: 4c897d80 mov qword ptr [rbp - 0x80], r15
0026BBF4: 0f8294040000 jb 0x26c08e
0026BBFA: 83bde4feffff00 cmp dword ptr [rbp - 0x11c], 0
0026BC01: 0f8487040000 je 0x26c08e
0026BC07: 488b8590feffff mov rax, qword ptr [rbp - 0x170]
0026BC0E: c1ef05 shr edi, 5
0026BC11: 448b9da4feffff mov r11d, dword ptr [rbp - 0x15c]
0026BC18: 4889bd60feffff mov qword ptr [rbp - 0x1a0], rdi
0026BC1F: c1e805 shr eax, 5
0026BC22: 4180f802 cmp r8b, 2
0026BC26: 48898590feffff mov qword ptr [rbp - 0x170], rax
0026BC2D: 8b8528ffffff mov eax, dword ptr [rbp - 0xd8]
0026BC33: c4627bf78d20ffffff shrx r9d, dword ptr [rbp - 0xe0], eax
0026BC3C: 44898d48feffff mov dword ptr [rbp - 0x1b8], r9d
0026BC43: c4627bf78d38feffff shrx r9d, dword ptr [rbp - 0x1c8], eax
0026BC4C: c4e27bf7c1 shrx eax, ecx, eax
0026BC51: 898578feffff mov dword ptr [rbp - 0x188], eax
0026BC57: 8b85d8feffff mov eax, dword ptr [rbp - 0x128]
0026BC5D: c4e27bf7ce shrx ecx, esi, eax
0026BC62: 44898d50feffff mov dword ptr [rbp - 0x1b0], r9d
0026BC69: 448b8da8feffff mov r9d, dword ptr [rbp - 0x158]
0026BC70: 898d6cfeffff mov dword ptr [rbp - 0x194], ecx
0026BC76: c4e27bf7ca shrx ecx, edx, eax
0026BC7B: c4e27bf785fcfeffff shrx eax, dword ptr [rbp - 0x104], eax
0026BC84: 0f94c2 sete dl
0026BC87: 80bdf0feffff02 cmp byte ptr [rbp - 0x110], 2
0026BC8E: 898d70feffff mov dword ptr [rbp - 0x190], ecx
0026BC94: 8b8d80feffff mov ecx, dword ptr [rbp - 0x180]
0026BC9A: 89857cfeffff mov dword ptr [rbp - 0x184], eax
0026BCA0: 89c8 mov eax, ecx
0026BCA2: 400f94c6 sete sil
0026BCA6: 400ab52fffffff or sil, byte ptr [rbp - 0xd1]
0026BCAD: 0a952effffff or dl, byte ptr [rbp - 0xd2]
0026BCB3: 4531d2 xor r10d, r10d
0026BCB6: d1e8 shr eax, 1
0026BCB8: 29c1 sub ecx, eax
0026BCBA: 4489d8 mov eax, r11d
0026BCBD: d1e8 shr eax, 1
0026BCBF: 898d1cfeffff mov dword ptr [rbp - 0x1e4], ecx
0026BCC5: 4129c3 sub r11d, eax
0026BCC8: 4489c8 mov eax, r9d
0026BCCB: d1e8 shr eax, 1
0026BCCD: 44899d20feffff mov dword ptr [rbp - 0x1e0], r11d
0026BCD4: 41bbabaaaaaa mov r11d, 0xaaaaaaab
0026BCDA: 4088b5ccfeffff mov byte ptr [rbp - 0x134], sil
0026BCE1: 889588feffff mov byte ptr [rbp - 0x178], dl
0026BCE7: 4129c1 sub r9d, eax
0026BCEA: b801000000 mov eax, 1
0026BCEF: 2b85e4feffff sub eax, dword ptr [rbp - 0x11c]
0026BCF5: 44898d24feffff mov dword ptr [rbp - 0x1dc], r9d
0026BCFC: 898528feffff mov dword ptr [rbp - 0x1d8], eax
0026BD02: 488b8558feffff mov rax, qword ptr [rbp - 0x1a8]
0026BD09: ffc0 inc eax
0026BD0B: 89852cfeffff mov dword ptr [rbp - 0x1d4], eax
0026BD11: 488b8598feffff mov rax, qword ptr [rbp - 0x168]
0026BD18: ffc0 inc eax
0026BD1A: 898530feffff mov dword ptr [rbp - 0x1d0], eax
0026BD20: 31c0 xor eax, eax
0026BD22: 8b8d48feffff mov ecx, dword ptr [rbp - 0x1b8]
0026BD28: 80bdf0feffff03 cmp byte ptr [rbp - 0x110], 3
0026BD2F: 894d88 mov dword ptr [rbp - 0x78], ecx
0026BD32: 8b8d50feffff mov ecx, dword ptr [rbp - 0x1b0]
0026BD38: 894d8c mov dword ptr [rbp - 0x74], ecx
0026BD3B: b904000000 mov ecx, 4
0026BD40: 750e jne 0x26bd50
0026BD42: 8b8d78feffff mov ecx, dword ptr [rbp - 0x188]
0026BD48: 894d90 mov dword ptr [rbp - 0x70], ecx
0026BD4B: b905000000 mov ecx, 5
0026BD50: 448b8d6cfeffff mov r9d, dword ptr [rbp - 0x194]
0026BD57: 8b9d70feffff mov ebx, dword ptr [rbp - 0x190]
0026BD5D: 89ca mov edx, ecx
0026BD5F: 89ce mov esi, ecx
0026BD61: 83ca02 or edx, 2
0026BD64: 44894cb580 mov dword ptr [rbp + rsi*4 - 0x80], r9d
0026BD69: 895cb584 mov dword ptr [rbp + rsi*4 - 0x7c], ebx
0026BD6D: 4180f803 cmp r8b, 3
0026BD71: 7511 jne 0x26bd84
0026BD73: 8bb57cfeffff mov esi, dword ptr [rbp - 0x184]
0026BD79: 89d2 mov edx, edx
0026BD7B: 83c103 add ecx, 3
0026BD7E: 89749580 mov dword ptr [rbp + rdx*4 - 0x80], esi
0026BD82: 89ca mov edx, ecx
0026BD84: 418d1c3a lea ebx, [r10 + rdi]
0026BD88: 4c8b8598feffff mov r8, qword ptr [rbp - 0x168]
0026BD8F: 89d6 mov esi, edx
0026BD91: 4c8bbdb0feffff mov r15, qword ptr [rbp - 0x150]
0026BD98: 4889d9 mov rcx, rbx
0026BD9B: 490fafcb imul rcx, r11
0026BD9F: 448944b580 mov dword ptr [rbp + rsi*4 - 0x80], r8d
0026BDA4: 4c8b8558feffff mov r8, qword ptr [rbp - 0x1a8]
0026BDAB: 48c1e922 shr rcx, 0x22
0026BDAF: 80bdccfeffff00 cmp byte ptr [rbp - 0x134], 0
0026BDB6: 448d0c4b lea r9d, [rbx + rcx*2]
0026BDBA: 8d4a02 lea ecx, [rdx + 2]
0026BDBD: 448944b584 mov dword ptr [rbp + rsi*4 - 0x7c], r8d
0026BDC2: 44898dc0feffff mov dword ptr [rbp - 0x140], r9d
0026BDC9: 7418 je 0x26bde3
0026BDCB: 80bd2fffffff00 cmp byte ptr [rbp - 0xd1], 0
0026BDD2: 4489ce mov esi, r9d
0026BDD5: 89c9 mov ecx, ecx
0026BDD7: 0f45f3 cmovne esi, ebx
0026BDDA: 83c203 add edx, 3
0026BDDD: 89748d80 mov dword ptr [rbp + rcx*4 - 0x80], esi
0026BDE1: 89d1 mov ecx, edx
0026BDE3: 488b9590feffff mov rdx, qword ptr [rbp - 0x170]
0026BDEA: 4c899538feffff mov qword ptr [rbp - 0x1c8], r10
0026BDF1: 458d3412 lea r14d, [r10 + rdx]
0026BDF5: 4c89f2 mov rdx, r14
0026BDF8: 490fafd3 imul rdx, r11
0026BDFC: 48c1ea22 shr rdx, 0x22
0026BE00: 80bd88feffff00 cmp byte ptr [rbp - 0x178], 0
0026BE07: 458d0456 lea r8d, [r14 + rdx*2]
0026BE0B: 7416 je 0x26be23
0026BE0D: 80bd2effffff00 cmp byte ptr [rbp - 0xd2], 0
0026BE14: 4489c2 mov edx, r8d
0026BE17: 89ce mov esi, ecx
0026BE19: 410f45d6 cmovne edx, r14d
0026BE1D: ffc1 inc ecx
0026BE1F: 8954b580 mov dword ptr [rbp + rsi*4 - 0x80], edx
0026BE23: 89c2 mov edx, eax
0026BE25: 89c6 mov esi, eax
0026BE27: 29c1 sub ecx, eax
0026BE29: 4c89ff mov rdi, r15
0026BE2C: 448985fcfeffff mov dword ptr [rbp - 0x104], r8d
0026BE33: 488d549580 lea rdx, [rbp + rdx*4 - 0x80]
0026BE38: 81ce40020000 or esi, 0x240
0026BE3E: e81dd1cf08 call 0x8f68f60
0026BE43: 488b8540feffff mov rax, qword ptr [rbp - 0x1c0]
0026BE4A: 488b4028 mov rax, qword ptr [rax + 0x28]
0026BE4E: 448b4010 mov r8d, dword ptr [rax + 0x10]
0026BE52: 41f6c001 test r8b, 1
0026BE56: 741a je 0x26be72
0026BE58: 8bb5a8feffff mov esi, dword ptr [rbp - 0x158]
0026BE5E: 8b95a4feffff mov edx, dword ptr [rbp - 0x15c]
0026BE64: 8b8d80feffff mov ecx, dword ptr [rbp - 0x180]
0026BE6A: 4c89ff mov rdi, r15
0026BE6D: e8bed0cf08 call 0x8f68f30
0026BE72: 83bde4feffff01 cmp dword ptr [rbp - 0x11c], 1
0026BE79: 0f84df010000 je 0x26c05e
0026BE7F: 80bd2fffffff00 cmp byte ptr [rbp - 0xd1], 0
0026BE86: 8b85c0feffff mov eax, dword ptr [rbp - 0x140]
0026BE8C: 8bb530feffff mov esi, dword ptr [rbp - 0x1d0]
0026BE92: 448bbd28feffff mov r15d, dword ptr [rbp - 0x1d8]
0026BE99: 8bbd7cfeffff mov edi, dword ptr [rbp - 0x184]
0026BE9F: 448b8570feffff mov r8d, dword ptr [rbp - 0x190]
0026BEA6: 448b8d6cfeffff mov r9d, dword ptr [rbp - 0x194]
0026BEAD: 8b8d50feffff mov ecx, dword ptr [rbp - 0x1b0]
0026BEB3: 8b9548feffff mov edx, dword ptr [rbp - 0x1b8]
0026BEB9: 448ba51cfeffff mov r12d, dword ptr [rbp - 0x1e4]
0026BEC0: 448bad20feffff mov r13d, dword ptr [rbp - 0x1e0]
0026BEC7: 0f45c3 cmovne eax, ebx
0026BECA: 80bd2effffff00 cmp byte ptr [rbp - 0xd2], 0
0026BED1: 8b9d24feffff mov ebx, dword ptr [rbp - 0x1dc]
0026BED7: 8985c0feffff mov dword ptr [rbp - 0x140], eax
0026BEDD: 8b85fcfeffff mov eax, dword ptr [rbp - 0x104]
0026BEE3: 410f45c6 cmovne eax, r14d
0026BEE7: 448bb52cfeffff mov r14d, dword ptr [rbp - 0x1d4]
0026BEEE: 8985fcfeffff mov dword ptr [rbp - 0x104], eax
0026BEF4: 8b8578feffff mov eax, dword ptr [rbp - 0x188]
0026BEFA: d1ea shr edx, 1
0026BEFC: d1e9 shr ecx, 1
0026BEFE: d1e8 shr eax, 1
0026BF00: 80bdf0feffff03 cmp byte ptr [rbp - 0x110], 3
0026BF07: 4489bd00ffffff mov dword ptr [rbp - 0x100], r15d
0026BF0E: 895588 mov dword ptr [rbp - 0x78], edx
0026BF11: 898db8feffff mov dword ptr [rbp - 0x148], ecx
0026BF17: 894d8c mov dword ptr [rbp - 0x74], ecx
0026BF1A: b904000000 mov ecx, 4
0026BF1F: 899520ffffff mov dword ptr [rbp - 0xe0], edx
0026BF25: 7508 jne 0x26bf2f
0026BF27: b905000000 mov ecx, 5
0026BF2C: 894590 mov dword ptr [rbp - 0x70], eax
0026BF2F: 8985d0feffff mov dword ptr [rbp - 0x130], eax
0026BF35: 89c8 mov eax, ecx
0026BF37: 41d1e9 shr r9d, 1
0026BF3A: 41d1e8 shr r8d, 1
0026BF3D: d1ef shr edi, 1
0026BF3F: 89ca mov edx, ecx
0026BF41: 83c802 or eax, 2
0026BF44: 80bd24ffffff03 cmp byte ptr [rbp - 0xdc], 3
0026BF4B: 44894c9580 mov dword ptr [rbp + rdx*4 - 0x80], r9d
0026BF50: 4489449584 mov dword ptr [rbp + rdx*4 - 0x7c], r8d
0026BF55: 750b jne 0x26bf62
0026BF57: 89c0 mov eax, eax
0026BF59: 83c103 add ecx, 3
0026BF5C: 897c8580 mov dword ptr [rbp + rax*4 - 0x80], edi
0026BF60: 89c8 mov eax, ecx
0026BF62: 80bdccfeffff00 cmp byte ptr [rbp - 0x134], 0
0026BF69: 89c2 mov edx, eax
0026BF6B: 8d4802 lea ecx, [rax + 2]
0026BF6E: 89749580 mov dword ptr [rbp + rdx*4 - 0x80], esi
0026BF72: 4489749584 mov dword ptr [rbp + rdx*4 - 0x7c], r14d
0026BF77: 7411 je 0x26bf8a
0026BF79: 8b95c0feffff mov edx, dword ptr [rbp - 0x140]
0026BF7F: 89c9 mov ecx, ecx
0026BF81: 83c003 add eax, 3
0026BF84: 89548d80 mov dword ptr [rbp + rcx*4 - 0x80], edx
0026BF88: 89c1 mov ecx, eax
0026BF8A: 80bd88feffff00 cmp byte ptr [rbp - 0x178], 0
0026BF91: 89b5e8feffff mov dword ptr [rbp - 0x118], esi
0026BF97: 89bd10ffffff mov dword ptr [rbp - 0xf0], edi
0026BF9D: 44898528ffffff mov dword ptr [rbp - 0xd8], r8d
0026BFA4: 44898dd8feffff mov dword ptr [rbp - 0x128], r9d
0026BFAB: 740e je 0x26bfbb
0026BFAD: 8b95fcfeffff mov edx, dword ptr [rbp - 0x104]
0026BFB3: 89c8 mov eax, ecx
0026BFB5: ffc1 inc ecx
0026BFB7: 89548580 mov dword ptr [rbp + rax*4 - 0x80], edx
0026BFBB: 488bbdb0feffff mov rdi, qword ptr [rbp - 0x150]
0026BFC2: 83c1fe add ecx, -2
0026BFC5: be42020000 mov esi, 0x242
0026BFCA: 488d5588 lea rdx, [rbp - 0x78]
0026BFCE: e88dcfcf08 call 0x8f68f60
0026BFD3: 488b8540feffff mov rax, qword ptr [rbp - 0x1c0]
0026BFDA: 448bbd00ffffff mov r15d, dword ptr [rbp - 0x100]
0026BFE1: 488b4028 mov rax, qword ptr [rax + 0x28]
0026BFE5: 448b4010 mov r8d, dword ptr [rax + 0x10]
0026BFE9: 41f6c001 test r8b, 1
0026BFED: 7414 je 0x26c003
0026BFEF: 488bbdb0feffff mov rdi, qword ptr [rbp - 0x150]
0026BFF6: 89de mov esi, ebx
0026BFF8: 4489ea mov edx, r13d
0026BFFB: 4489e1 mov ecx, r12d
0026BFFE: e82dcfcf08 call 0x8f68f30
0026C003: 89d8 mov eax, ebx
0026C005: 83e301 and ebx, 1
0026C008: 8bb5e8feffff mov esi, dword ptr [rbp - 0x118]
0026C00E: 8bbd10ffffff mov edi, dword ptr [rbp - 0xf0]
0026C014: 448b8528ffffff mov r8d, dword ptr [rbp - 0xd8]
0026C01B: 448b8dd8feffff mov r9d, dword ptr [rbp - 0x128]
0026C022: 8b8db8feffff mov ecx, dword ptr [rbp - 0x148]
0026C028: 8b9520ffffff mov edx, dword ptr [rbp - 0xe0]
0026C02E: 41ffc6 inc r14d
0026C031: d1e8 shr eax, 1
0026C033: 01c3 add ebx, eax
0026C035: 4489e8 mov eax, r13d
0026C038: 4183e501 and r13d, 1
0026C03C: d1e8 shr eax, 1
0026C03E: 4101c5 add r13d, eax
0026C041: 4489e0 mov eax, r12d
0026C044: 4183e401 and r12d, 1
0026C048: ffc6 inc esi
0026C04A: d1e8 shr eax, 1
0026C04C: 4101c4 add r12d, eax
0026C04F: 8b85d0feffff mov eax, dword ptr [rbp - 0x130]
0026C055: 41ffc7 inc r15d
0026C058: 0f859cfeffff jne 0x26befa
0026C05E: 4c8b9538feffff mov r10, qword ptr [rbp - 0x1c8]
0026C065: 488bbd60feffff mov rdi, qword ptr [rbp - 0x1a0]
0026C06C: 448a8524ffffff mov r8b, byte ptr [rbp - 0xdc]
0026C073: b802000000 mov eax, 2
0026C078: 41bbabaaaaaa mov r11d, 0xaaaaaaab
0026C07E: 41ffc2 inc r10d
0026C081: 443b9574feffff cmp r10d, dword ptr [rbp - 0x18c]
0026C088: 0f8594fcffff jne 0x26bd22
0026C08E: 488bbd18ffffff mov rdi, qword ptr [rbp - 0xe8]
0026C095: 488b8d10feffff mov rcx, qword ptr [rbp - 0x1f0]
0026C09C: 48b8fff0020070000000 movabs rax, 0x700002f0ff
0026C0A6: 480987b8230100 or qword ptr [rdi + 0x123b8], rax
0026C0AD: 48894f18 mov qword ptr [rdi + 0x18], rcx
0026C0B1: 488b8d08ffffff mov rcx, qword ptr [rbp - 0xf8]
0026C0B8: c78728e7010000000000 mov dword ptr [rdi + 0x1e728], 0
0026C0C2: f6410e40 test byte ptr [rcx + 0xe], 0x40
0026C0C6: 0f84e9000000 je 0x26c1b5
0026C0CC: f7415ae0ffff3f test dword ptr [rcx + 0x5a], 0x3fffffe0
0026C0D3: 0f84dc000000 je 0x26c1b5
0026C0D9: 488b9508ffffff mov rdx, qword ptr [rbp - 0xf8]
0026C0E0: b8ffffff0f mov eax, 0xfffffff
0026C0E5: 234154 and eax, dword ptr [rcx + 0x54]
0026C0E8: b904190000 mov ecx, 0x1904
0026C0ED: c4e270f74a57 bextr ecx, dword ptr [rdx + 0x57], ecx
0026C0F3: 488b9508ffffff mov rdx, qword ptr [rbp - 0xf8]
0026C0FA: 09c1 or ecx, eax
0026C0FC: 0f84b3000000 je 0x26c1b5
0026C102: 8b8d34feffff mov ecx, dword ptr [rbp - 0x1cc]
0026C108: 8b85acfeffff mov eax, dword ptr [rbp - 0x154]
0026C10E: 448b8584feffff mov r8d, dword ptr [rbp - 0x17c]
0026C115: be00001000 mov esi, 0x100000
0026C11A: c1e10c shl ecx, 0xc
0026C11D: 25ff0f0000 and eax, 0xfff
0026C122: 4131f0 xor r8d, esi
0026C125: 09c8 or eax, ecx
0026C127: 4489c3 mov ebx, r8d
0026C12A: 4589c7 mov r15d, r8d
0026C12D: 0fb7c0 movzx eax, ax
0026C130: 48c1e020 shl rax, 0x20
0026C134: 4809c3 or rbx, rax
0026C137: 0fb74212 movzx eax, word ptr [rdx + 0x12]
0026C13B: ffc8 dec eax
0026C13D: 663b050cfb540e cmp ax, word ptr [rip + 0xe54fb0c]
0026C144: 7325 jae 0x26c16b
0026C146: 4889d9 mov rcx, rbx
0026C149: 41b88f000000 mov r8d, 0x8f
0026C14F: 31f6 xor esi, esi
0026C151: c6872421010001 mov byte ptr [rdi + 0x12124], 1
0026C158: e83337fdff call 0x23f890
0026C15D: 488b9508ffffff mov rdx, qword ptr [rbp - 0xf8]
0026C164: 488bbd18ffffff mov rdi, qword ptr [rbp - 0xe8]
0026C16B: 4889d6 mov rsi, rdx
0026C16E: 4489fa mov edx, r15d
0026C171: 4989fe mov r14, rdi
0026C174: e8f78d2c08 call 0x8534f70
0026C179: 488b9508ffffff mov rdx, qword ptr [rbp - 0xf8]
0026C180: 0fb74212 movzx eax, word ptr [rdx + 0x12]
0026C184: ffc8 dec eax
0026C186: 663b05c3fa540e cmp ax, word ptr [rip + 0xe54fac3]
0026C18D: 731b jae 0x26c1aa
0026C18F: 4c89f7 mov rdi, r14
0026C192: 4889d9 mov rcx, rbx
0026C195: 41b899000000 mov r8d, 0x99
0026C19B: 31f6 xor esi, esi
0026C19D: 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
0026C1A5: e8e636fdff call 0x23f890
0026C1AA: 49c7862ce7010000000000 mov qword ptr [r14 + 0x1e72c], 0
0026C1B5: 488b05ecdd170a mov rax, qword ptr [rip + 0xa17ddec]
0026C1BC: 488b00 mov rax, qword ptr [rax]
0026C1BF: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
0026C1C3: 754c jne 0x26c211
0026C1C5: 4881c4c8010000 add rsp, 0x1c8
0026C1CC: 5b pop rbx
0026C1CD: 415c pop r12
0026C1CF: 415d pop r13
0026C1D1: 415e pop r14
0026C1D3: 415f pop r15
0026C1D5: 5d pop rbp
0026C1D6: c3 ret
0026C1D7: 448b95acfeffff mov r10d, dword ptr [rbp - 0x154]
0026C1DE: 89d0 mov eax, edx
0026C1E0: 4531ed xor r13d, r13d
0026C1E3: 4489ca mov edx, r9d
0026C1E6: e9c0f0ffff jmp 0x26b2ab
0026C1EB: 48c78590feffff00000000 mov qword ptr [rbp - 0x170], 0
0026C1F6: e951f1ffff jmp 0x26b34c
0026C1FB: 31f6 xor esi, esi
0026C1FD: e9cbe9ffff jmp 0x26abcd
0026C202: 31db xor ebx, ebx
0026C204: e9e9ecffff jmp 0x26aef2
0026C209: 4531ff xor r15d, r15d
0026C20C: e92cf6ffff jmp 0x26b83d
0026C211: e8eac7cf08 call 0x8f68a00
0026C216: 0f0b ud2
