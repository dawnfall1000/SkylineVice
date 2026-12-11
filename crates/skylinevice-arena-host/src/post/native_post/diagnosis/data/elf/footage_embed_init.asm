03E8D5D0: 55 push rbp
03E8D5D1: 4889e5 mov rbp, rsp
03E8D5D4: 4157 push r15
03E8D5D6: 4156 push r14
03E8D5D8: 4155 push r13
03E8D5DA: 4154 push r12
03E8D5DC: 53 push rbx
03E8D5DD: 50 push rax
03E8D5DE: 4889fb mov rbx, rdi
03E8D5E1: e83a141e00 call 0x406ea20
03E8D5E6: 448b7348 mov r14d, dword ptr [rbx + 0x48]
03E8D5EA: 448b7b50 mov r15d, dword ptr [rbx + 0x50]
03E8D5EE: 4d85f6 test r14, r14
03E8D5F1: 0f95c0 setne al
03E8D5F4: 4585ff test r15d, r15d
03E8D5F7: 0f95c1 setne cl
03E8D5FA: 20c1 and cl, al
03E8D5FC: 80f901 cmp cl, 1
03E8D5FF: 7542 jne 0x3e8d643
03E8D601: 488b4340 mov rax, qword ptr [rbx + 0x40]
03E8D605: 4531e4 xor r12d, r12d
03E8D608: 4a8b3ce0 mov rdi, qword ptr [rax + r12*8]
03E8D60C: 4885ff test rdi, rdi
03E8D60F: 741d je 0x3e8d62e
03E8D611: 4c8b6f20 mov r13, qword ptr [rdi + 0x20]
03E8D615: be28000000 mov esi, 0x28
03E8D61A: e8817651fc call 0x3a4ca0
03E8D61F: 41ffcf dec r15d
03E8D622: 4c89ef mov rdi, r13
03E8D625: 4d85ed test r13, r13
03E8D628: 75e7 jne 0x3e8d611
03E8D62A: 488b4340 mov rax, qword ptr [rbx + 0x40]
03E8D62E: 4ac704e000000000 mov qword ptr [rax + r12*8], 0
03E8D636: 49ffc4 inc r12
03E8D639: 4d39f4 cmp r12, r14
03E8D63C: 7305 jae 0x3e8d643
03E8D63E: 4585ff test r15d, r15d
03E8D641: 75c5 jne 0x3e8d608
03E8D643: 48bf0cb3f9a8a4dd7acc movabs rdi, 0xcc7adda4a8f9b30c
03E8D64D: 4531f6 xor r14d, r14d
03E8D650: 44897350 mov dword ptr [rbx + 0x50], r14d
03E8D654: e8c7e58bfe call 0x274bc20
03E8D659: 488b3df8060e08 mov rdi, qword ptr [rip + 0x80e06f8]
03E8D660: 89c6 mov esi, eax
03E8D662: e86906f8ff call 0x3e0dcd0
03E8D667: 4489b360120000 mov dword ptr [rbx + 0x1260], r14d
03E8D66E: 4881c370120000 add rbx, 0x1270
03E8D675: 4889df mov rdi, rbx
03E8D678: 4883c408 add rsp, 8
03E8D67C: 5b pop rbx
03E8D67D: 415c pop r12
03E8D67F: 415d pop r13
03E8D681: 415e pop r14
03E8D683: 415f pop r15
03E8D685: 5d pop rbp
03E8D686: e93541b1fe jmp 0x29a17c0
