00256670: 55 push rbp
00256671: 4889e5 mov rbp, rsp
00256674: 4157 push r15
00256676: 4156 push r14
00256678: 4155 push r13
0025667A: 4154 push r12
0025667C: 53 push rbx
0025667D: 4881ec38040000 sub rsp, 0x438
00256684: 488b051d39190a mov rax, qword ptr [rip + 0xa19391d]
0025668B: c5f857c0 vxorps xmm0, xmm0, xmm0
0025668F: 4989fc mov r12, rdi
00256692: 488b00 mov rax, qword ptr [rax]
00256695: 488945d0 mov qword ptr [rbp - 0x30], rax
00256699: b801000000 mov eax, 1
0025669E: c5fc114720 vmovups ymmword ptr [rdi + 0x20], ymm0
002566A3: c5fc114738 vmovups ymmword ptr [rdi + 0x38], ymm0
002566A8: c5fc1107 vmovups ymmword ptr [rdi], ymm0
002566AC: 894734 mov dword ptr [rdi + 0x34], eax
002566AF: c7473803000000 mov dword ptr [rdi + 0x38], 3
002566B6: c5f96e06 vmovd xmm0, dword ptr [rsi]
002566BA: c4e27933c0 vpmovzxwd xmm0, xmm0
002566BF: c5f9d64728 vmovq qword ptr [rdi + 0x28], xmm0
002566C4: 0fb67e0a movzx edi, byte ptr [rsi + 0xa]
002566C8: 41897c2430 mov dword ptr [r12 + 0x30], edi
002566CD: 807e0603 cmp byte ptr [rsi + 6], 3
002566D1: 0fb77e04 movzx edi, word ptr [rsi + 4]
002566D5: 0f44f8 cmove edi, eax
002566D8: 41897c2434 mov dword ptr [r12 + 0x34], edi
002566DD: 31ff xor edi, edi
002566DF: 440fb67607 movzx r14d, byte ptr [rsi + 7]
002566E4: 4183fe76 cmp r14d, 0x76
002566E8: 400f95c7 setne dil
002566EC: 01ff add edi, edi
002566EE: 83cf01 or edi, 1
002566F1: 4183fe37 cmp r14d, 0x37
002566F5: 0f44f8 cmove edi, eax
002566F8: 31c0 xor eax, eax
002566FA: 41897c2438 mov dword ptr [r12 + 0x38], edi
002566FF: 408a7e09 mov dil, byte ptr [rsi + 9]
00256703: 40fecf dec dil
00256706: 4080ff10 cmp dil, 0x10
0025670A: 770f ja 0x25671b
0025670C: 400fb6c7 movzx eax, dil
00256710: 4c8d15bd6ec309 lea r10, [rip + 0x9c36ebd]
00256717: 418b0482 mov eax, dword ptr [r10 + rax*4]
0025671B: 4183fe76 cmp r14d, 0x76
0025671F: 4189442440 mov dword ptr [r12 + 0x40], eax
00256724: 41b501 mov r13b, 1
00256727: 4c898da8fbffff mov qword ptr [rbp - 0x458], r9
0025672E: 4c8985b0fbffff mov qword ptr [rbp - 0x450], r8
00256735: 48898db8fbffff mov qword ptr [rbp - 0x448], rcx
0025673C: 400f94c7 sete dil
00256740: 4183fe14 cmp r14d, 0x14
00256744: 0f94c0 sete al
00256747: 4008f8 or al, dil
0025674A: 0fb6c0 movzx eax, al
0025674D: 418944243c mov dword ptr [r12 + 0x3c], eax
00256752: 4183fe37 cmp r14d, 0x37
00256756: 7713 ja 0x25676b
00256758: 4489f0 mov eax, r14d
0025675B: 48bf0000100000018000 movabs rdi, 0x80010000100000
00256765: 480fa3c7 bt rdi, rax
00256769: 7206 jb 0x256771
0025676B: 4183fe76 cmp r14d, 0x76
0025676F: 7506 jne 0x256777
00256771: f6460b01 test byte ptr [rsi + 0xb], 1
00256775: 7504 jne 0x25677b
00256777: 31c0 xor eax, eax
00256779: eb1a jmp 0x256795
0025677B: f6c288 test dl, 0x88
0025677E: 7406 je 0x256786
00256780: f6460d02 test byte ptr [rsi + 0xd], 2
00256784: 7507 jne 0x25678d
00256786: b800000001 mov eax, 0x1000000
0025678B: eb05 jmp 0x256792
0025678D: b800000004 mov eax, 0x4000000
00256792: 4531ed xor r13d, r13d
00256795: 488dbd80fcffff lea rdi, [rbp - 0x380]
0025679C: 4c89e6 mov rsi, r12
0025679F: 31d2 xor edx, edx
002567A1: 4989442448 mov qword ptr [r12 + 0x48], rax
002567A6: 4531ff xor r15d, r15d
002567A9: e8c2c20e01 call 0x1342a70
002567AE: 85c0 test eax, eax
002567B0: 7510 jne 0x2567c2
002567B2: 488b9df8fcffff mov rbx, qword ptr [rbp - 0x308]
002567B9: 488bbdc8fcffff mov rdi, qword ptr [rbp - 0x338]
002567C0: eb04 jmp 0x2567c6
002567C2: 31db xor ebx, ebx
002567C4: 31ff xor edi, edi
002567C6: 4183fe76 cmp r14d, 0x76
002567CA: 7406 je 0x2567d2
002567CC: 4183fe14 cmp r14d, 0x14
002567D0: 7572 jne 0x256844
002567D2: 4c8db580fcffff lea r14, [rbp - 0x380]
002567D9: 4589ef mov r15d, r13d
002567DC: 4989fd mov r13, rdi
002567DF: 4c89e6 mov rsi, r12
002567E2: ba01000000 mov edx, 1
002567E7: 4c89f7 mov rdi, r14
002567EA: e881c20e01 call 0x1342a70
002567EF: 85c0 test eax, eax
002567F1: 498b4678 mov rax, qword ptr [r14 + 0x78]
002567F5: 0f95c1 setne cl
002567F8: 4885c0 test rax, rax
002567FB: 0f94c2 sete dl
002567FE: 08ca or dl, cl
00256800: 740d je 0x25680f
00256802: 4c89ef mov rdi, r13
00256805: 4589fd mov r13d, r15d
00256808: 31f6 xor esi, esi
0025680A: 4531ff xor r15d, r15d
0025680D: eb37 jmp 0x256846
0025680F: 488b8dc8fcffff mov rcx, qword ptr [rbp - 0x338]
00256816: 4c89ef mov rdi, r13
00256819: be01000000 mov esi, 1
0025681E: 488d540bff lea rdx, [rbx + rcx - 1]
00256823: 4889cb mov rbx, rcx
00256826: 48f7db neg rbx
00256829: 4821d3 and rbx, rdx
0025682C: 899dc4fbffff mov dword ptr [rbp - 0x43c], ebx
00256832: 4801c3 add rbx, rax
00256835: 4939cd cmp r13, rcx
00256838: 4589fd mov r13d, r15d
0025683B: 41b701 mov r15b, 1
0025683E: 480f46f9 cmovbe rdi, rcx
00256842: eb02 jmp 0x256846
00256844: 31f6 xor esi, esi
00256846: 4584ed test r13b, r13b
00256849: 7404 je 0x25684f
0025684B: 31c0 xor eax, eax
0025684D: eb78 jmp 0x2568c7
0025684F: 4189f5 mov r13d, esi
00256852: 4989fe mov r14, rdi
00256855: 488dbd80fcffff lea rdi, [rbp - 0x380]
0025685C: 4c89e6 mov rsi, r12
0025685F: 31d2 xor edx, edx
00256861: e80ac20e01 call 0x1342a70
00256866: 85c0 test eax, eax
00256868: 740a je 0x256874
0025686A: 31c0 xor eax, eax
0025686C: 4c89f7 mov rdi, r14
0025686F: 4489ee mov esi, r13d
00256872: eb53 jmp 0x2568c7
00256874: 4c8da5d0fbffff lea r12, [rbp - 0x430]
0025687B: 488db580fcffff lea rsi, [rbp - 0x380]
00256882: 4c89e7 mov rdi, r12
00256885: e8c6940e01 call 0x133fd50
0025688A: 418b442424 mov eax, dword ptr [r12 + 0x24]
0025688F: 4885c0 test rax, rax
00256892: 74d6 je 0x25686a
00256894: 488b8de8fbffff mov rcx, qword ptr [rbp - 0x418]
0025689B: 4489ee mov esi, r13d
0025689E: 4c89f7 mov rdi, r14
002568A1: ffc6 inc esi
002568A3: 488d540bff lea rdx, [rbx + rcx - 1]
002568A8: 4889cb mov rbx, rcx
002568AB: 48f7db neg rbx
002568AE: 4821d3 and rbx, rdx
002568B1: 4489ea mov edx, r13d
002568B4: 899c95c4fbffff mov dword ptr [rbp + rdx*4 - 0x43c], ebx
002568BB: 4801c3 add rbx, rax
002568BE: 4939ce cmp r14, rcx
002568C1: b001 mov al, 1
002568C3: 480f46f9 cmovbe rdi, rcx
002568C7: 89f1 mov ecx, esi
002568C9: 488b95b8fbffff mov rdx, qword ptr [rbp - 0x448]
002568D0: 488bb5b0fbffff mov rsi, qword ptr [rbp - 0x450]
002568D7: 899c8dc4fbffff mov dword ptr [rbp + rcx*4 - 0x43c], ebx
002568DE: 8b8dc4fbffff mov ecx, dword ptr [rbp - 0x43c]
002568E4: 48890a mov qword ptr [rdx], rcx
002568E7: 8b95c8fbffff mov edx, dword ptr [rbp - 0x438]
002568ED: 29ca sub edx, ecx
002568EF: 31c9 xor ecx, ecx
002568F1: 4584ff test r15b, r15b
002568F4: 480f44d1 cmove rdx, rcx
002568F8: 488916 mov qword ptr [rsi], rdx
002568FB: 84c0 test al, al
002568FD: 7412 je 0x256911
002568FF: 410fb6c7 movzx eax, r15b
00256903: 8b8c85c8fbffff mov ecx, dword ptr [rbp + rax*4 - 0x438]
0025690A: 2b8c85c4fbffff sub ecx, dword ptr [rbp + rax*4 - 0x43c]
00256911: 488b85a8fbffff mov rax, qword ptr [rbp - 0x458]
00256918: 488908 mov qword ptr [rax], rcx
0025691B: 488b0d8636190a mov rcx, qword ptr [rip + 0xa193686]
00256922: 488b01 mov rax, qword ptr [rcx]
00256925: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
00256929: 7518 jne 0x256943
0025692B: 4889d8 mov rax, rbx
0025692E: 4889fa mov rdx, rdi
00256931: 4881c438040000 add rsp, 0x438
00256938: 5b pop rbx
00256939: 415c pop r12
0025693B: 415d pop r13
0025693D: 415e pop r14
0025693F: 415f pop r15
00256941: 5d pop rbp
00256942: c3 ret
00256943: e8b820d108 call 0x8f68a00
00256948: 0f0b ud2
