0652AB20 55 push rbp
0652AB21 4889e5 mov rbp, rsp
0652AB24 4157 push r15
0652AB26 4156 push r14
0652AB28 4154 push r12
0652AB2A 53 push rbx
0652AB2B e8e0120000 call 0x652be10
0652AB30 c4e27918058f277503 vbroadcastss xmm0, dword ptr [rip + 0x375278f]
0652AB39 48bb00000000e8030000 movabs rbx, 0x3e800000000
0652AB43 31c0 xor eax, eax
0652AB45 8805f470a405 mov byte ptr [rip + 0x5a470f4], al
0652AB4B 8905e770a405 mov dword ptr [rip + 0x5a470e7], eax
0652AB51 b97f000000 mov ecx, 0x7f
0652AB56 ba7f000000 mov edx, 0x7f
0652AB5B 4c8d353e71a405 lea r14, [rip + 0x5a4713e]
0652AB62 c5f81305a670a405 vmovlps qword ptr [rip + 0x5a470a6], xmm0
0652AB6A c5f857c0 vxorps xmm0, xmm0, xmm0
0652AB6E c5f81105b270a405 vmovups xmmword ptr [rip + 0x5a470b2], xmm0
0652AB76 48890dd370a405 mov qword ptr [rip + 0x5a470d3], rcx
0652AB7D 488905bc70a405 mov qword ptr [rip + 0x5a470bc], rax
0652AB84 48c7c1ffffffff mov rcx, 0xffffffffffffffff
0652AB8B 48890db670a405 mov qword ptr [rip + 0x5a470b6], rcx
0652AB92 8805df70a405 mov byte ptr [rip + 0x5a470df], al
0652AB98 48891db970a405 mov qword ptr [rip + 0x5a470b9], rbx
0652AB9F c5f81105b970a405 vmovups xmmword ptr [rip + 0x5a470b9], xmm0
0652ABA7 8905c370a405 mov dword ptr [rip + 0x5a470c3], eax
0652ABAD 488915dc70a405 mov qword ptr [rip + 0x5a470dc], rdx
0652ABB4 488905c570a405 mov qword ptr [rip + 0x5a470c5], rax
0652ABBB b820000000 mov eax, 0x20
0652ABC0 48890dc170a405 mov qword ptr [rip + 0x5a470c1], rcx
0652ABC7 48891dca70a405 mov qword ptr [rip + 0x5a470ca], rbx
0652ABCE 4ac7043000000000 mov qword ptr [rax + r14], 0
0652ABD6 c4a178114430e0 vmovups xmmword ptr [rax + r14 - 0x20], xmm0
0652ABDD 42c74430f000000000 mov dword ptr [rax + r14 - 0x10], 0
0652ABE6 4883c03c add rax, 0x3c
0652ABEA 483d002f0000 cmp rax, 0x2f00
0652ABF0 75dc jne 0x652abce
0652ABF2 48833d46f0eb0300 cmp qword ptr [rip + 0x3ebf046], 0
0652ABFA c7057c9fa40500000000 mov dword ptr [rip + 0x5a49f7c], 0
0652AC04 7542 jne 0x652ac48
0652AC06 64488b042500000000 mov rax, qword ptr fs:[0]
0652AC0F 4883b8c0ffffff00 cmp qword ptr [rax - 0x40], 0
0652AC17 0f8585000000 jne 0x652aca2
0652AC1D 48c7c040edffff mov rax, 0xffffffffffffed40
0652AC24 c5f857c0 vxorps xmm0, xmm0, xmm0
0652AC28 c4a178118430a8410000 vmovups xmmword ptr [rax + r14 + 0x41a8], xmm0
0652AC32 42c68430b841000000 mov byte ptr [rax + r14 + 0x41b8], 0
0652AC3B 4883c018 add rax, 0x18
0652AC3F 75e7 jne 0x652ac28
0652AC41 b001 mov al, 1
0652AC43 e98b000000 jmp 0x652acd3
0652AC48 4531ff xor r15d, r15d
0652AC4B 4bc78437e82e000000000000 mov qword ptr [r15 + r14 + 0x2ee8], 0
0652AC57 43c78437f02e000000000000 mov dword ptr [r15 + r14 + 0x2ef0], 0
0652AC63 e89853adf9 call 0
0652AC68 64488b042500000000 mov rax, qword ptr fs:[0]
0652AC71 4883b8c0ffffff00 cmp qword ptr [rax - 0x40], 0
0652AC79 0f94c0 sete al
0652AC7C 750c jne 0x652ac8a
0652AC7E 43c78437f42e000000000000 mov dword ptr [r15 + r14 + 0x2ef4], 0
0652AC8A 43c68437f82e000000 mov byte ptr [r15 + r14 + 0x2ef8], 0
0652AC93 4983c718 add r15, 0x18
0652AC97 4981ffc0120000 cmp r15, 0x12c0
0652AC9E 75ab jne 0x652ac4b
0652ACA0 eb31 jmp 0x652acd3
0652ACA2 31c0 xor eax, eax
0652ACA4 4ac78430e82e000000000000 mov qword ptr [rax + r14 + 0x2ee8], 0
0652ACB0 42c78430f02e000000000000 mov dword ptr [rax + r14 + 0x2ef0], 0
0652ACBC 42c68430f82e000000 mov byte ptr [rax + r14 + 0x2ef8], 0
0652ACC5 4883c018 add rax, 0x18
0652ACC9 483dc0120000 cmp rax, 0x12c0
0652ACCF 75d3 jne 0x652aca4
0652ACD1 31c0 xor eax, eax
0652ACD3 c7056bb1a40500000000 mov dword ptr [rip + 0x5a4b16b], 0
0652ACDD 31c9 xor ecx, ecx
0652ACDF c5f857c0 vxorps xmm0, xmm0, xmm0
0652ACE3 488d513c lea rdx, [rcx + 0x3c]
0652ACE7 4ac78431d041000000000000 mov qword ptr [rcx + r14 + 0x41d0], 0
0652ACF3 c4a178118431b0410000 vmovups xmmword ptr [rcx + r14 + 0x41b0], xmm0
0652ACFD 42c78431c041000000000000 mov dword ptr [rcx + r14 + 0x41c0], 0
0652AD09 4889d1 mov rcx, rdx
0652AD0C 4881fae02e0000 cmp rdx, 0x2ee0
0652AD13 75ce jne 0x652ace3
0652AD15 48833d23efeb0300 cmp qword ptr [rip + 0x3ebef23], 0
0652AD1D c70509e0a40500000000 mov dword ptr [rip + 0x5a4e009], 0
0652AD27 7533 jne 0x652ad5c
0652AD29 84c0 test al, al
0652AD2B 0f8485000000 je 0x652adb6
0652AD31 48c7c040edffff mov rax, 0xffffffffffffed40
0652AD38 c5f857c0 vxorps xmm0, xmm0, xmm0
0652AD3C c4a17811843058830000 vmovups xmmword ptr [rax + r14 + 0x8358], xmm0
0652AD46 42c684306883000000 mov byte ptr [rax + r14 + 0x8368], 0
0652AD4F 4883c018 add rax, 0x18
0652AD53 75e7 jne 0x652ad3c
0652AD55 b001 mov al, 1
0652AD57 e98b000000 jmp 0x652ade7
0652AD5C 4531ff xor r15d, r15d
0652AD5F 4bc784379870000000000000 mov qword ptr [r15 + r14 + 0x7098], 0
0652AD6B 43c78437a070000000000000 mov dword ptr [r15 + r14 + 0x70a0], 0
0652AD77 e88452adf9 call 0
0652AD7C 64488b042500000000 mov rax, qword ptr fs:[0]
0652AD85 4883b8c0ffffff00 cmp qword ptr [rax - 0x40], 0
0652AD8D 0f94c0 sete al
0652AD90 750c jne 0x652ad9e
0652AD92 43c78437a470000000000000 mov dword ptr [r15 + r14 + 0x70a4], 0
0652AD9E 43c68437a870000000 mov byte ptr [r15 + r14 + 0x70a8], 0
0652ADA7 4983c718 add r15, 0x18
0652ADAB 4981ffc0120000 cmp r15, 0x12c0
0652ADB2 75ab jne 0x652ad5f
0652ADB4 eb31 jmp 0x652ade7
0652ADB6 31c0 xor eax, eax
0652ADB8 4ac784309870000000000000 mov qword ptr [rax + r14 + 0x7098], 0
0652ADC4 42c78430a070000000000000 mov dword ptr [rax + r14 + 0x70a0], 0
0652ADD0 42c68430a870000000 mov byte ptr [rax + r14 + 0x70a8], 0
0652ADD9 4883c018 add rax, 0x18
0652ADDD 483dc0120000 cmp rax, 0x12c0
0652ADE3 75d3 jne 0x652adb8
0652ADE5 31c0 xor eax, eax
0652ADE7 b920000000 mov ecx, 0x20
0652ADEC 4c8d350df2a405 lea r14, [rip + 0x5a4f20d]
0652ADF3 c5f857c0 vxorps xmm0, xmm0, xmm0
0652ADF7 c705f7f1a40500000000 mov dword ptr [rip + 0x5a4f1f7], 0
0652AE01 4ac7043100000000 mov qword ptr [rcx + r14], 0
0652AE09 c4a178114431e0 vmovups xmmword ptr [rcx + r14 - 0x20], xmm0
0652AE10 42c74431f000000000 mov dword ptr [rcx + r14 - 0x10], 0
0652AE19 4883c13c add rcx, 0x3c
0652AE1D 4881f9002f0000 cmp rcx, 0x2f00
0652AE24 75db jne 0x652ae01
0652AE26 48833d12eeeb0300 cmp qword ptr [rip + 0x3ebee12], 0
0652AE2E c705a820a50500000000 mov dword ptr [rip + 0x5a520a8], 0
0652AE38 7533 jne 0x652ae6d
0652AE3A 84c0 test al, al
0652AE3C 0f8485000000 je 0x652aec7
0652AE42 48c7c040edffff mov rax, 0xffffffffffffed40
0652AE49 c5f857c0 vxorps xmm0, xmm0, xmm0
0652AE4D c4a178118430a8410000 vmovups xmmword ptr [rax + r14 + 0x41a8], xmm0
0652AE57 42c68430b841000000 mov byte ptr [rax + r14 + 0x41b8], 0
0652AE60 4883c018 add rax, 0x18
0652AE64 75e7 jne 0x652ae4d
0652AE66 b001 mov al, 1
0652AE68 e98b000000 jmp 0x652aef8
0652AE6D 4531ff xor r15d, r15d
0652AE70 4bc78437e82e000000000000 mov qword ptr [r15 + r14 + 0x2ee8], 0
0652AE7C 43c78437f02e000000000000 mov dword ptr [r15 + r14 + 0x2ef0], 0
0652AE88 e87351adf9 call 0
0652AE8D 64488b042500000000 mov rax, qword ptr fs:[0]
0652AE96 4883b8c0ffffff00 cmp qword ptr [rax - 0x40], 0
0652AE9E 0f94c0 sete al
0652AEA1 750c jne 0x652aeaf
0652AEA3 43c78437f42e000000000000 mov dword ptr [r15 + r14 + 0x2ef4], 0
0652AEAF 43c68437f82e000000 mov byte ptr [r15 + r14 + 0x2ef8], 0
0652AEB8 4983c718 add r15, 0x18
0652AEBC 4981ffc0120000 cmp r15, 0x12c0
0652AEC3 75ab jne 0x652ae70
0652AEC5 eb31 jmp 0x652aef8
0652AEC7 31c0 xor eax, eax
0652AEC9 4ac78430e82e000000000000 mov qword ptr [rax + r14 + 0x2ee8], 0
0652AED5 42c78430f02e000000000000 mov dword ptr [rax + r14 + 0x2ef0], 0
0652AEE1 42c68430f82e000000 mov byte ptr [rax + r14 + 0x2ef8], 0
0652AEEA 4883c018 add rax, 0x18
0652AEEE 483dc0120000 cmp rax, 0x12c0
0652AEF4 75d3 jne 0x652aec9
0652AEF6 31c0 xor eax, eax
0652AEF8 c705a632a50500000000 mov dword ptr [rip + 0x5a532a6], 0
0652AF02 31c9 xor ecx, ecx
0652AF04 c5f857c0 vxorps xmm0, xmm0, xmm0
0652AF08 488d513c lea rdx, [rcx + 0x3c]
0652AF0C 4ac78431d041000000000000 mov qword ptr [rcx + r14 + 0x41d0], 0
0652AF18 c4a178118431b0410000 vmovups xmmword ptr [rcx + r14 + 0x41b0], xmm0
0652AF22 42c78431c041000000000000 mov dword ptr [rcx + r14 + 0x41c0], 0
0652AF2E 4889d1 mov rcx, rdx
0652AF31 4881fae02e0000 cmp rdx, 0x2ee0
0652AF38 75ce jne 0x652af08
0652AF3A 48833dfeeceb0300 cmp qword ptr [rip + 0x3ebecfe], 0
0652AF42 c7054461a50500000000 mov dword ptr [rip + 0x5a56144], 0
0652AF4C 7533 jne 0x652af81
0652AF4E 84c0 test al, al
0652AF50 0f8485000000 je 0x652afdb
0652AF56 48c7c040edffff mov rax, 0xffffffffffffed40
0652AF5D c5f857c0 vxorps xmm0, xmm0, xmm0
0652AF61 c4a17811843058830000 vmovups xmmword ptr [rax + r14 + 0x8358], xmm0
0652AF6B 42c684306883000000 mov byte ptr [rax + r14 + 0x8368], 0
0652AF74 4883c018 add rax, 0x18
0652AF78 75e7 jne 0x652af61
0652AF7A b001 mov al, 1
0652AF7C e98b000000 jmp 0x652b00c
0652AF81 4531ff xor r15d, r15d
0652AF84 4bc784379870000000000000 mov qword ptr [r15 + r14 + 0x7098], 0
0652AF90 43c78437a070000000000000 mov dword ptr [r15 + r14 + 0x70a0], 0
0652AF9C e85f50adf9 call 0
0652AFA1 64488b042500000000 mov rax, qword ptr fs:[0]
0652AFAA 4883b8c0ffffff00 cmp qword ptr [rax - 0x40], 0
0652AFB2 0f94c0 sete al
0652AFB5 750c jne 0x652afc3
0652AFB7 43c78437a470000000000000 mov dword ptr [r15 + r14 + 0x70a4], 0
0652AFC3 43c68437a870000000 mov byte ptr [r15 + r14 + 0x70a8], 0
0652AFCC 4983c718 add r15, 0x18
0652AFD0 4981ffc0120000 cmp r15, 0x12c0
0652AFD7 75ab jne 0x652af84
0652AFD9 eb31 jmp 0x652b00c
0652AFDB 31c0 xor eax, eax
0652AFDD 4ac784309870000000000000 mov qword ptr [rax + r14 + 0x7098], 0
0652AFE9 42c78430a070000000000000 mov dword ptr [rax + r14 + 0x70a0], 0
0652AFF5 42c68430a870000000 mov byte ptr [rax + r14 + 0x70a8], 0
0652AFFE 4883c018 add rax, 0x18
0652B002 483dc0120000 cmp rax, 0x12c0
0652B008 75d3 jne 0x652afdd
0652B00A 31c0 xor eax, eax
0652B00C b908000000 mov ecx, 8
0652B011 4c8d354873a505 lea r14, [rip + 0x5a57348]
0652B018 c7053673a50500000000 mov dword ptr [rip + 0x5a57336], 0
0652B022 4ac74431f800000000 mov qword ptr [rcx + r14 - 8], 0
0652B02B 42c7043100000000 mov dword ptr [rcx + r14], 0
0652B033 4883c110 add rcx, 0x10
0652B037 4881f9d8070000 cmp rcx, 0x7d8
0652B03E 75e2 jne 0x652b022
0652B040 48833df8ebeb0300 cmp qword ptr [rip + 0x3ebebf8], 0
0652B048 c705de7aa50500000000 mov dword ptr [rip + 0x5a57ade], 0
0652B052 7533 jne 0x652b087
0652B054 84c0 test al, al
0652B056 0f8485000000 je 0x652b0e1
0652B05C 48c7c048f4ffff mov rax, 0xfffffffffffff448
0652B063 c5f857c0 vxorps xmm0, xmm0, xmm0
0652B067 c4a17811843090130000 vmovups xmmword ptr [rax + r14 + 0x1390], xmm0
0652B071 42c68430a013000000 mov byte ptr [rax + r14 + 0x13a0], 0
0652B07A 4883c018 add rax, 0x18
0652B07E 75e7 jne 0x652b067
0652B080 b001 mov al, 1
0652B082 e98b000000 jmp 0x652b112
0652B087 4531ff xor r15d, r15d
0652B08A 4bc78437d807000000000000 mov qword ptr [r15 + r14 + 0x7d8], 0
0652B096 43c78437e007000000000000 mov dword ptr [r15 + r14 + 0x7e0], 0
0652B0A2 e8594fadf9 call 0
0652B0A7 64488b042500000000 mov rax, qword ptr fs:[0]
0652B0B0 4883b8c0ffffff00 cmp qword ptr [rax - 0x40], 0
0652B0B8 0f94c0 sete al
0652B0BB 750c jne 0x652b0c9
0652B0BD 43c78437e407000000000000 mov dword ptr [r15 + r14 + 0x7e4], 0
0652B0C9 43c68437e807000000 mov byte ptr [r15 + r14 + 0x7e8], 0
0652B0D2 4983c718 add r15, 0x18
0652B0D6 4981ffb80b0000 cmp r15, 0xbb8
0652B0DD 75ab jne 0x652b08a
0652B0DF eb31 jmp 0x652b112
0652B0E1 31c0 xor eax, eax
0652B0E3 4ac78430d807000000000000 mov qword ptr [rax + r14 + 0x7d8], 0
0652B0EF 42c78430e007000000000000 mov dword ptr [rax + r14 + 0x7e0], 0
0652B0FB 42c68430e807000000 mov byte ptr [rax + r14 + 0x7e8], 0
0652B104 4883c018 add rax, 0x18
0652B108 483db80b0000 cmp rax, 0xbb8
0652B10E 75d3 jne 0x652b0e3
0652B110 31c0 xor eax, eax
0652B112 31c9 xor ecx, ecx
0652B114 c705d285a50500000000 mov dword ptr [rip + 0x5a585d2], 0
0652B11E 4ac784319813000000000000 mov qword ptr [rcx + r14 + 0x1398], 0
0652B12A 42c78431a013000000000000 mov dword ptr [rcx + r14 + 0x13a0], 0
0652B136 4883c110 add rcx, 0x10
0652B13A 4881f9d0070000 cmp rcx, 0x7d0
0652B141 75db jne 0x652b11e
0652B143 48833df5eaeb0300 cmp qword ptr [rip + 0x3ebeaf5], 0
0652B14B c705738da50500000000 mov dword ptr [rip + 0x5a58d73], 0
0652B155 7533 jne 0x652b18a
0652B157 84c0 test al, al
0652B159 0f8485000000 je 0x652b1e4
0652B15F 48c7c048f4ffff mov rax, 0xfffffffffffff448
0652B166 c5f857c0 vxorps xmm0, xmm0, xmm0
0652B16A c4a17811843028270000 vmovups xmmword ptr [rax + r14 + 0x2728], xmm0
0652B174 42c684303827000000 mov byte ptr [rax + r14 + 0x2738], 0
0652B17D 4883c018 add rax, 0x18
0652B181 75e7 jne 0x652b16a
0652B183 b001 mov al, 1
0652B185 e98b000000 jmp 0x652b215
0652B18A 4531ff xor r15d, r15d
0652B18D 4bc78437701b000000000000 mov qword ptr [r15 + r14 + 0x1b70], 0
0652B199 43c78437781b000000000000 mov dword ptr [r15 + r14 + 0x1b78], 0
0652B1A5 e8564eadf9 call 0
0652B1AA 64488b042500000000 mov rax, qword ptr fs:[0]
0652B1B3 4883b8c0ffffff00 cmp qword ptr [rax - 0x40], 0
0652B1BB 0f94c0 sete al
0652B1BE 750c jne 0x652b1cc
0652B1C0 43c784377c1b000000000000 mov dword ptr [r15 + r14 + 0x1b7c], 0
0652B1CC 43c68437801b000000 mov byte ptr [r15 + r14 + 0x1b80], 0
0652B1D5 4983c718 add r15, 0x18
0652B1D9 4981ffb80b0000 cmp r15, 0xbb8
0652B1E0 75ab jne 0x652b18d
0652B1E2 eb31 jmp 0x652b215
0652B1E4 31c0 xor eax, eax
0652B1E6 4ac78430701b000000000000 mov qword ptr [rax + r14 + 0x1b70], 0
0652B1F2 42c78430781b000000000000 mov dword ptr [rax + r14 + 0x1b78], 0
0652B1FE 42c68430801b000000 mov byte ptr [rax + r14 + 0x1b80], 0
0652B207 4883c018 add rax, 0x18
0652B20B 483db80b0000 cmp rax, 0xbb8
0652B211 75d3 jne 0x652b1e6
0652B213 31c0 xor eax, eax
0652B215 b904000000 mov ecx, 4
0652B21A 4c8d356f98a505 lea r14, [rip + 0x5a5986f]
0652B221 c5f857c0 vxorps xmm0, xmm0, xmm0
0652B225 c7055998a50500000000 mov dword ptr [rip + 0x5a59859], 0
0652B22F 42c74431fcffffffff mov dword ptr [rcx + r14 - 4], 0xffffffff
0652B238 c4a17c11443120 vmovups ymmword ptr [rcx + r14 + 0x20], ymm0
0652B23F c4a17c110431 vmovups ymmword ptr [rcx + r14], ymm0
0652B245 c4a17c11443130 vmovups ymmword ptr [rcx + r14 + 0x30], ymm0
0652B24C 4883c154 add rcx, 0x54
0652B250 4881f9a4410000 cmp rcx, 0x41a4
0652B257 75d6 jne 0x652b22f
0652B259 48833ddfe9eb0300 cmp qword ptr [rip + 0x3ebe9df], 0
0652B261 c705c5d9a50500000000 mov dword ptr [rip + 0x5a5d9c5], 0
0652B26B 7533 jne 0x652b2a0
0652B26D 84c0 test al, al
0652B26F 0f8485000000 je 0x652b2fa
0652B275 48c7c040edffff mov rax, 0xffffffffffffed40
0652B27C c5f857c0 vxorps xmm0, xmm0, xmm0
0652B280 c4a17811843068540000 vmovups xmmword ptr [rax + r14 + 0x5468], xmm0
0652B28A 42c684307854000000 mov byte ptr [rax + r14 + 0x5478], 0
0652B293 4883c018 add rax, 0x18
0652B297 75e7 jne 0x652b280
0652B299 b001 mov al, 1
0652B29B e98b000000 jmp 0x652b32b
0652B2A0 4531ff xor r15d, r15d
0652B2A3 4bc78437a841000000000000 mov qword ptr [r15 + r14 + 0x41a8], 0
0652B2AF 43c78437b041000000000000 mov dword ptr [r15 + r14 + 0x41b0], 0
0652B2BB e8404dadf9 call 0
0652B2C0 64488b042500000000 mov rax, qword ptr fs:[0]
0652B2C9 4883b8c0ffffff00 cmp qword ptr [rax - 0x40], 0
0652B2D1 0f94c0 sete al
0652B2D4 750c jne 0x652b2e2
0652B2D6 43c78437b441000000000000 mov dword ptr [r15 + r14 + 0x41b4], 0
0652B2E2 43c68437b841000000 mov byte ptr [r15 + r14 + 0x41b8], 0
0652B2EB 4983c718 add r15, 0x18
0652B2EF 4981ffc0120000 cmp r15, 0x12c0
0652B2F6 75ab jne 0x652b2a3
0652B2F8 eb31 jmp 0x652b32b
0652B2FA 31c0 xor eax, eax
0652B2FC 4ac78430a841000000000000 mov qword ptr [rax + r14 + 0x41a8], 0
0652B308 42c78430b041000000000000 mov dword ptr [rax + r14 + 0x41b0], 0
0652B314 42c68430b841000000 mov byte ptr [rax + r14 + 0x41b8], 0
0652B31D 4883c018 add rax, 0x18
0652B321 483dc0120000 cmp rax, 0x12c0
0652B327 75d3 jne 0x652b2fc
0652B329 31c0 xor eax, eax
0652B32B c705c3eba50500000000 mov dword ptr [rip + 0x5a5ebc3], 0
0652B335 31c9 xor ecx, ecx
0652B337 c5f857c0 vxorps xmm0, xmm0, xmm0
0652B33B 488d5154 lea rdx, [rcx + 0x54]
0652B33F 42c7843170540000ffffffff mov dword ptr [rcx + r14 + 0x5470], 0xffffffff
0652B34B c4a17c11843194540000 vmovups ymmword ptr [rcx + r14 + 0x5494], ymm0
0652B355 c4a17c11843174540000 vmovups ymmword ptr [rcx + r14 + 0x5474], ymm0
0652B35F c4a17c118431a4540000 vmovups ymmword ptr [rcx + r14 + 0x54a4], ymm0
0652B369 4889d1 mov rcx, rdx
0652B36C 4881faa0410000 cmp rdx, 0x41a0
0652B373 75c6 jne 0x652b33b
0652B375 48833dc3e8eb0300 cmp qword ptr [rip + 0x3ebe8c3], 0
0652B37D c705192da60500000000 mov dword ptr [rip + 0x5a62d19], 0
0652B387 7531 jne 0x652b3ba
0652B389 84c0 test al, al
0652B38B 0f8480000000 je 0x652b411
0652B391 48c7c040edffff mov rax, 0xffffffffffffed40
0652B398 c5f857c0 vxorps xmm0, xmm0, xmm0
0652B39C c4a178118430d8a80000 vmovups xmmword ptr [rax + r14 + 0xa8d8], xmm0
0652B3A6 42c68430e8a8000000 mov byte ptr [rax + r14 + 0xa8e8], 0
0652B3AF 4883c018 add rax, 0x18
0652B3B3 75e7 jne 0x652b39c
0652B3B5 e986000000 jmp 0x652b440
0652B3BA 4531ff xor r15d, r15d
0652B3BD 4bc784371896000000000000 mov qword ptr [r15 + r14 + 0x9618], 0
0652B3C9 43c784372096000000000000 mov dword ptr [r15 + r14 + 0x9620], 0
0652B3D5 e8264cadf9 call 0
0652B3DA 64488b042500000000 mov rax, qword ptr fs:[0]
0652B3E3 4883b8c0ffffff00 cmp qword ptr [rax - 0x40], 0
0652B3EB 750c jne 0x652b3f9
0652B3ED 43c784372496000000000000 mov dword ptr [r15 + r14 + 0x9624], 0
0652B3F9 43c684372896000000 mov byte ptr [r15 + r14 + 0x9628], 0
0652B402 4983c718 add r15, 0x18
0652B406 4981ffc0120000 cmp r15, 0x12c0
0652B40D 75ae jne 0x652b3bd
0652B40F eb2f jmp 0x652b440
0652B411 31c0 xor eax, eax
0652B413 4ac784301896000000000000 mov qword ptr [rax + r14 + 0x9618], 0
0652B41F 42c784302096000000000000 mov dword ptr [rax + r14 + 0x9620], 0
0652B42B 42c684302896000000 mov byte ptr [rax + r14 + 0x9628], 0
0652B434 4883c018 add rax, 0x18
0652B438 483dc0120000 cmp rax, 0x12c0
0652B43E 75d3 jne 0x652b413
0652B440 b818000000 mov eax, 0x18
0652B445 488d3d445e8cfd lea rdi, [rip - 0x273a1bc]
0652B44C 488d350d5f8cfd lea rsi, [rip - 0x273a0f3]
0652B453 4531f6 xor r14d, r14d
0652B456 4489350b3fa605 mov dword ptr [rip + 0x5a63f0b], r14d
0652B45D 49c7c4ffffffff mov r12, 0xffffffffffffffff
0652B464 c5f857c0 vxorps xmm0, xmm0, xmm0
0652B468 ba409c0000 mov edx, 0x9c40
0652B46D b902000000 mov ecx, 2
0652B472 488905ff3fa605 mov qword ptr [rip + 0x5a63fff], rax
0652B479 488905c040a605 mov qword ptr [rip + 0x5a640c0], rax
0652B480 4889058141a605 mov qword ptr [rip + 0x5a64181], rax
0652B487 b87f000000 mov eax, 0x7f
0652B48C 488905cd41a605 mov qword ptr [rip + 0x5a641cd], rax
0652B493 4c8935b641a605 mov qword ptr [rip + 0x5a641b6], r14
0652B49A 4c8925b741a605 mov qword ptr [rip + 0x5a641b7], r12
0652B4A1 c5fc1105c741a605 vmovups ymmword ptr [rip + 0x5a641c7], ymm0
0652B4A9 c5fc1105df41a605 vmovups ymmword ptr [rip + 0x5a641df], ymm0
0652B4B1 c5fc1105f741a605 vmovups ymmword ptr [rip + 0x5a641f7], ymm0
0652B4B9 c5fc11052f42a605 vmovups ymmword ptr [rip + 0x5a6422f], ymm0
0652B4C1 c5fc11050742a605 vmovups ymmword ptr [rip + 0x5a64207], ymm0
0652B4C9 c5fc11053f42a605 vmovups ymmword ptr [rip + 0x5a6423f], ymm0
0652B4D1 48893db041a605 mov qword ptr [rip + 0x5a641b0], rdi
0652B4D8 488935c141a605 mov qword ptr [rip + 0x5a641c1], rsi
0652B4DF 488d3d0a5b8cfd lea rdi, [rip - 0x273a4f6]
0652B4E6 488d3583c03afd lea rsi, [rip - 0x2c53f7d]
0652B4ED c5fc11053b42a605 vmovups ymmword ptr [rip + 0x5a6423b], ymm0
0652B4F5 c5fc11055342a605 vmovups ymmword ptr [rip + 0x5a64253], ymm0
0652B4FD c5fc11056b42a605 vmovups ymmword ptr [rip + 0x5a6426b], ymm0
0652B505 c5fc1105a342a605 vmovups ymmword ptr [rip + 0x5a642a3], ymm0
0652B50D c5fc11057b42a605 vmovups ymmword ptr [rip + 0x5a6427b], ymm0
0652B515 c5fc1105b342a605 vmovups ymmword ptr [rip + 0x5a642b3], ymm0
0652B51D c5fc11056b43a605 vmovups ymmword ptr [rip + 0x5a6436b], ymm0
0652B525 c5fc11054343a605 vmovups ymmword ptr [rip + 0x5a64343], ymm0
0652B52D c5fc11051b43a605 vmovups ymmword ptr [rip + 0x5a6431b], ymm0
0652B535 c5fc1105f342a605 vmovups ymmword ptr [rip + 0x5a642f3], ymm0
0652B53D c5fc1105cb42a605 vmovups ymmword ptr [rip + 0x5a642cb], ymm0
0652B545 c5fc1105a342a605 vmovups ymmword ptr [rip + 0x5a642a3], ymm0
0652B54D c5fc1105fb43a605 vmovups ymmword ptr [rip + 0x5a643fb], ymm0
0652B555 c5fc1105d343a605 vmovups ymmword ptr [rip + 0x5a643d3], ymm0
0652B55D c5fc1105ab43a605 vmovups ymmword ptr [rip + 0x5a643ab], ymm0
0652B565 c5fc11058343a605 vmovups ymmword ptr [rip + 0x5a64383], ymm0
0652B56D c5fc11055b43a605 vmovups ymmword ptr [rip + 0x5a6435b], ymm0
0652B575 c5fc11053343a605 vmovups ymmword ptr [rip + 0x5a64333], ymm0
0652B57D c5fc11058b44a605 vmovups ymmword ptr [rip + 0x5a6448b], ymm0
0652B585 c5fc11056344a605 vmovups ymmword ptr [rip + 0x5a64463], ymm0
0652B58D c5fc11053b44a605 vmovups ymmword ptr [rip + 0x5a6443b], ymm0
0652B595 c5fc11051344a605 vmovups ymmword ptr [rip + 0x5a64413], ymm0
0652B59D c5fc1105eb43a605 vmovups ymmword ptr [rip + 0x5a643eb], ymm0
0652B5A5 c5fc1105c343a605 vmovups ymmword ptr [rip + 0x5a643c3], ymm0
0652B5AD c5fc11051b45a605 vmovups ymmword ptr [rip + 0x5a6451b], ymm0
0652B5B5 c5fc1105f344a605 vmovups ymmword ptr [rip + 0x5a644f3], ymm0
0652B5BD c5fc1105cb44a605 vmovups ymmword ptr [rip + 0x5a644cb], ymm0
0652B5C5 c5fc1105a344a605 vmovups ymmword ptr [rip + 0x5a644a3], ymm0
0652B5CD c5fc11057b44a605 vmovups ymmword ptr [rip + 0x5a6447b], ymm0
0652B5D5 c5fc11055344a605 vmovups ymmword ptr [rip + 0x5a64453], ymm0
0652B5DD c5fc1105ab45a605 vmovups ymmword ptr [rip + 0x5a645ab], ymm0
0652B5E5 c5fc11058345a605 vmovups ymmword ptr [rip + 0x5a64583], ymm0
0652B5ED c5fc11055b45a605 vmovups ymmword ptr [rip + 0x5a6455b], ymm0
0652B5F5 c5fc11053345a605 vmovups ymmword ptr [rip + 0x5a64533], ymm0
0652B5FD c5fc11050b45a605 vmovups ymmword ptr [rip + 0x5a6450b], ymm0
0652B605 c5fc1105e344a605 vmovups ymmword ptr [rip + 0x5a644e3], ymm0
0652B60D c5f81005ab3f5803 vmovups xmm0, xmmword ptr [rip + 0x3583fab]
0652B615 4489359845a605 mov dword ptr [rip + 0x5a64598], r14d
0652B61C 89158e45a605 mov dword ptr [rip + 0x5a6458e], edx
0652B622 44893593b6a805 mov dword ptr [rip + 0x5a8b693], r14d
0652B629 4489359427ab05 mov dword ptr [rip + 0x5ab2794], r14d
0652B630 4489359d27ab05 mov dword ptr [rip + 0x5ab279d], r14d
0652B637 89159327ab05 mov dword ptr [rip + 0x5ab2793], edx
0652B63D 4489359898ad05 mov dword ptr [rip + 0x5ad9898], r14d
0652B644 4489359909b005 mov dword ptr [rip + 0x5b00999], r14d
0652B64B 48891d1640a605 mov qword ptr [rip + 0x5a64016], rbx
0652B652 891560b6a805 mov dword ptr [rip + 0x5a8b660], edx
0652B658 890d6227ab05 mov dword ptr [rip + 0x5ab2762], ecx
0652B65E 89157498ad05 mov dword ptr [rip + 0x5ad9874], edx
0652B664 890d7609b005 mov dword ptr [rip + 0x5b00976], ecx
0652B66A 48893d4f40a605 mov qword ptr [rip + 0x5a6404f], rdi
0652B671 4889358840a605 mov qword ptr [rip + 0x5a64088], rsi
0652B678 488d3da1db29fd lea rdi, [rip - 0x2d6245f]
0652B67F 488d35fa070000 lea rsi, [rip + 0x7fa]
0652B686 48893dbb40a605 mov qword ptr [rip + 0x5a640bb], rdi
0652B68D 488935cc40a605 mov qword ptr [rip + 0x5a640cc], rsi
0652B694 488d3dd5dd29fd lea rdi, [rip - 0x2d6222b]
0652B69B 488d35dee029fd lea rsi, [rip - 0x2d61f22]
0652B6A2 48893dd740a605 mov qword ptr [rip + 0x5a640d7], rdi
0652B6A9 4889351041a605 mov qword ptr [rip + 0x5a64110], rsi
0652B6B0 488d3d39080000 lea rdi, [rip + 0x839]
0652B6B7 488d35125cadf9 lea rsi, [rip - 0x652a3ee]
0652B6BE 48893d4341a605 mov qword ptr [rip + 0x5a64143], rdi
0652B6C5 4889355441a605 mov qword ptr [rip + 0x5a64154], rsi
0652B6CC 488d3d4d080000 lea rdi, [rip + 0x84d]
0652B6D3 488d3576080000 lea rsi, [rip + 0x876]
0652B6DA 48893d5f41a605 mov qword ptr [rip + 0x5a6415f], rdi
0652B6E1 4889359841a605 mov qword ptr [rip + 0x5a64198], rsi
0652B6E8 488d3d615b8cfd lea rdi, [rip - 0x273a49f]
0652B6EF 488d357a5b8cfd lea rsi, [rip - 0x273a486]
0652B6F6 48893dcb41a605 mov qword ptr [rip + 0x5a641cb], rdi
0652B6FD 488935dc41a605 mov qword ptr [rip + 0x5a641dc], rsi
0652B704 488d3d555b8cfd lea rdi, [rip - 0x273a4ab]
0652B70B 488d356e080000 lea rsi, [rip + 0x86e]
0652B712 48893de741a605 mov qword ptr [rip + 0x5a641e7], rdi
0652B719 4889352042a605 mov qword ptr [rip + 0x5a64220], rsi
0652B720 488d3df9a1d7f9 lea rdi, [rip - 0x6285e07]
0652B727 488d3552a1d7f9 lea rsi, [rip - 0x6285eae]
0652B72E c5f81105fa08b005 vmovups xmmword ptr [rip + 0x5b008fa], xmm0
0652B736 48893d4b42a605 mov qword ptr [rip + 0x5a6424b], rdi
0652B73D 4889355c42a605 mov qword ptr [rip + 0x5a6425c], rsi
0652B744 488d3d159cd7f9 lea rdi, [rip - 0x62863eb]
0652B74B 488d35eefd53fa lea rsi, [rip - 0x5ac0212]
0652B752 48893d6742a605 mov qword ptr [rip + 0x5a64267], rdi
0652B759 488935a042a605 mov qword ptr [rip + 0x5a642a0], rsi
0652B760 488d3d69f4b8f9 lea rdi, [rip - 0x6470b97]
0652B767 488d3582f7b8f9 lea rsi, [rip - 0x647087e]
0652B76E 48893dd342a605 mov qword ptr [rip + 0x5a642d3], rdi
0652B775 488935e442a605 mov qword ptr [rip + 0x5a642e4], rsi
0652B77C 488d3d0d080000 lea rdi, [rip + 0x80d]
0652B783 488d35c6f5b8f9 lea rsi, [rip - 0x6470a3a]
0652B78A 48893def42a605 mov qword ptr [rip + 0x5a642ef], rdi
0652B791 4889352843a605 mov qword ptr [rip + 0x5a64328], rsi
0652B798 488d3db19a3ffa lea rdi, [rip - 0x5c0654f]
0652B79F 488d354a9b3ffa lea rsi, [rip - 0x5c064b6]
0652B7A6 48893d5b43a605 mov qword ptr [rip + 0x5a6435b], rdi
0652B7AD 4889356c43a605 mov qword ptr [rip + 0x5a6436c], rsi
0652B7B4 488d3dc59a3ffa lea rdi, [rip - 0x5c0653b]
0652B7BB 488d353e9c3ffa lea rsi, [rip - 0x5c063c2]
0652B7C2 48893d7743a605 mov qword ptr [rip + 0x5a64377], rdi
0652B7C9 488935b043a605 mov qword ptr [rip + 0x5a643b0], rsi
0652B7D0 e84b090000 call 0x652c120
0652B7D5 488d050417c903 lea rax, [rip + 0x3c91704]
0652B7DC 41bf00000080 mov r15d, 0x80000000
0652B7E2 c5f057c9 vxorps xmm1, xmm1, xmm1
0652B7E6 c5f857c0 vxorps xmm0, xmm0, xmm0
0652B7EA 488905cf37b005 mov qword ptr [rip + 0x5b037cf], rax
0652B7F1 b87f000000 mov eax, 0x7f
0652B7F6 488905e337b005 mov qword ptr [rip + 0x5b037e3], rax
0652B7FD 4c8935cc37b005 mov qword ptr [rip + 0x5b037cc], r14
0652B804 4c8925cd37b005 mov qword ptr [rip + 0x5b037cd], r12
0652B80B 48891dd637b005 mov qword ptr [rip + 0x5b037d6], rbx
0652B812 c5fc110dd637b005 vmovups ymmword ptr [rip + 0x5b037d6], ymm1
0652B81A 4c8935ef37b005 mov qword ptr [rip + 0x5b037ef], r14
0652B821 4889051838b005 mov qword ptr [rip + 0x5b03818], rax
0652B828 4c89350138b005 mov qword ptr [rip + 0x5b03801], r14
0652B82F 4c89250238b005 mov qword ptr [rip + 0x5b03802], r12
0652B836 48891d0b38b005 mov qword ptr [rip + 0x5b0380b], rbx
0652B83D c5f811050b38b005 vmovups xmmword ptr [rip + 0x5b0380b], xmm0
0652B845 c5f811051338b005 vmovups xmmword ptr [rip + 0x5b03813], xmm0
0652B84D 4889052c38b005 mov qword ptr [rip + 0x5b0382c], rax
0652B854 4c89351538b005 mov qword ptr [rip + 0x5b03815], r14
0652B85B 4c89251638b005 mov qword ptr [rip + 0x5b03816], r12
0652B862 48891d1f38b005 mov qword ptr [rip + 0x5b0381f], rbx
0652B869 4889053038b005 mov qword ptr [rip + 0x5b03830], rax
0652B870 4c89351938b005 mov qword ptr [rip + 0x5b03819], r14
0652B877 4c89251a38b005 mov qword ptr [rip + 0x5b0381a], r12
0652B87E c5fc110d2a38b005 vmovups ymmword ptr [rip + 0x5b0382a], ymm1
0652B886 c5fc110d3238b005 vmovups ymmword ptr [rip + 0x5b03832], ymm1
0652B88E 48891d1338b005 mov qword ptr [rip + 0x5b03813], rbx
0652B895 44893d4438b005 mov dword ptr [rip + 0x5b03844], r15d
0652B89C e86fcca3fd call 0x3f68510
0652B8A1 c5f857c0 vxorps xmm0, xmm0, xmm0
0652B8A5 c5fc11056b38b005 vmovups ymmword ptr [rip + 0x5b0386b], ymm0
0652B8AD c5fc11054338b005 vmovups ymmword ptr [rip + 0x5b03843], ymm0
0652B8B5 c5f857c0 vxorps xmm0, xmm0, xmm0
0652B8B9 c5f057c9 vxorps xmm1, xmm1, xmm1
0652B8BD c5f811058b38b005 vmovups xmmword ptr [rip + 0x5b0388b], xmm0
0652B8C5 c5f811059338b005 vmovups xmmword ptr [rip + 0x5b03893], xmm0
0652B8CD c5f811059b38b005 vmovups xmmword ptr [rip + 0x5b0389b], xmm0
0652B8D5 b87f000000 mov eax, 0x7f
0652B8DA 488905af38b005 mov qword ptr [rip + 0x5b038af], rax
0652B8E1 4c89359838b005 mov qword ptr [rip + 0x5b03898], r14
0652B8E8 4c89259938b005 mov qword ptr [rip + 0x5b03899], r12
0652B8EF 48891da238b005 mov qword ptr [rip + 0x5b038a2], rbx
0652B8F6 488905b338b005 mov qword ptr [rip + 0x5b038b3], rax
0652B8FD 4c89359c38b005 mov qword ptr [rip + 0x5b0389c], r14
0652B904 4c89259d38b005 mov qword ptr [rip + 0x5b0389d], r12
0652B90B 48891da638b005 mov qword ptr [rip + 0x5b038a6], rbx
0652B912 488905b738b005 mov qword ptr [rip + 0x5b038b7], rax
0652B919 4c8935a038b005 mov qword ptr [rip + 0x5b038a0], r14
0652B920 4c8925a138b005 mov qword ptr [rip + 0x5b038a1], r12
0652B927 48891daa38b005 mov qword ptr [rip + 0x5b038aa], rbx
0652B92E 4c89351b061307 mov qword ptr [rip + 0x713061b], r14
0652B935 488905b438b005 mov qword ptr [rip + 0x5b038b4], rax
0652B93C 4c89359d38b005 mov qword ptr [rip + 0x5b0389d], r14
0652B943 4c89259e38b005 mov qword ptr [rip + 0x5b0389e], r12
0652B94A c5fc110dae001006 vmovups ymmword ptr [rip + 0x61000ae], ymm1
0652B952 48891d9f38b005 mov qword ptr [rip + 0x5b0389f], rbx
0652B959 c5f811059f38b005 vmovups xmmword ptr [rip + 0x5b0389f], xmm0
0652B961 c5f8110557440706 vmovups xmmword ptr [rip + 0x6074457], xmm0
0652B969 c5fc110d9f001006 vmovups ymmword ptr [rip + 0x610009f], ymm1
0652B971 488905a838b005 mov qword ptr [rip + 0x5b038a8], rax
0652B978 4c89359138b005 mov qword ptr [rip + 0x5b03891], r14
0652B97F 4c89259238b005 mov qword ptr [rip + 0x5b03892], r12
0652B986 48891d9b38b005 mov qword ptr [rip + 0x5b0389b], rbx
0652B98D c5f811059b38b005 vmovups xmmword ptr [rip + 0x5b0389b], xmm0
0652B995 e8f6070000 call 0x652c190
0652B99A 488d3def6bb005 lea rdi, [rip + 0x5b06bef]
0652B9A1 baa4060000 mov edx, 0x6a4
0652B9A6 4c89357768b005 mov qword ptr [rip + 0x5b06877], r14
0652B9AD 4c8935f068b005 mov qword ptr [rip + 0x5b068f0], r14
0652B9B4 4c89356969b005 mov qword ptr [rip + 0x5b06969], r14
0652B9BB 4c8935e269b005 mov qword ptr [rip + 0x5b069e2], r14
0652B9C2 31f6 xor esi, esi
0652B9C4 4c8935596ab005 mov qword ptr [rip + 0x5b06a59], r14
0652B9CB c5f857c0 vxorps xmm0, xmm0, xmm0
0652B9CF c5fc1105d967b005 vmovups ymmword ptr [rip + 0x5b067d9], ymm0
0652B9D7 c5fc1105f167b005 vmovups ymmword ptr [rip + 0x5b067f1], ymm0
0652B9DF c5fc11054968b005 vmovups ymmword ptr [rip + 0x5b06849], ymm0
0652B9E7 c5fc11056168b005 vmovups ymmword ptr [rip + 0x5b06861], ymm0
0652B9EF c5fc1105b968b005 vmovups ymmword ptr [rip + 0x5b068b9], ymm0
0652B9F7 c5fc1105d168b005 vmovups ymmword ptr [rip + 0x5b068d1], ymm0
0652B9FF c5fc11052969b005 vmovups ymmword ptr [rip + 0x5b06929], ymm0
0652BA07 c5fc11054169b005 vmovups ymmword ptr [rip + 0x5b06941], ymm0
0652BA0F c5fc1105b969b005 vmovups ymmword ptr [rip + 0x5b069b9], ymm0
0652BA17 c5fc11059169b005 vmovups ymmword ptr [rip + 0x5b06991], ymm0
0652BA1F e80cbea302 call 0x8f67830
0652BA24 488d3d1572b005 lea rdi, [rip + 0x5b07215]
0652BA2B e8d0070000 call 0x652c200
0652BA30 488d3d057ab005 lea rdi, [rip + 0x5b07a05]
0652BA37 e8c4070000 call 0x652c200
0652BA3C 488d3df581b005 lea rdi, [rip + 0x5b081f5]
0652BA43 e8b8070000 call 0x652c200
0652BA48 488d3de589b005 lea rdi, [rip + 0x5b089e5]
0652BA4F e8ac070000 call 0x652c200
0652BA54 488d3dd591b005 lea rdi, [rip + 0x5b091d5]
0652BA5B e8a0070000 call 0x652c200
0652BA60 488d3dc999b005 lea rdi, [rip + 0x5b099c9]
0652BA67 bac0010000 mov edx, 0x1c0
0652BA6C 31f6 xor esi, esi
0652BA6E e8bdbda302 call 0x8f67830
0652BA73 488d3d869bb005 lea rdi, [rip + 0x5b09b86]
0652BA7A ba80020000 mov edx, 0x280
0652BA7F c5f857c0 vxorps xmm0, xmm0, xmm0
0652BA83 31f6 xor esi, esi
0652BA85 c5fc1105b3a5b005 vmovups ymmword ptr [rip + 0x5b0a5b3], ymm0
0652BA8D c5fc1105cba5b005 vmovups ymmword ptr [rip + 0x5b0a5cb], ymm0
0652BA95 c5fc1105e3a5b005 vmovups ymmword ptr [rip + 0x5b0a5e3], ymm0
0652BA9D c5fc1105fba5b005 vmovups ymmword ptr [rip + 0x5b0a5fb], ymm0
0652BAA5 c5fc110513a6b005 vmovups ymmword ptr [rip + 0x5b0a613], ymm0
0652BAAD c5fc11052ba6b005 vmovups ymmword ptr [rip + 0x5b0a62b], ymm0
0652BAB5 e876bda302 call 0x8f67830
0652BABA 488d3dcf9db005 lea rdi, [rip + 0x5b09dcf]
0652BAC1 ba80020000 mov edx, 0x280
0652BAC6 31f6 xor esi, esi
0652BAC8 e863bda302 call 0x8f67830
0652BACD 488d3d4ca0b005 lea rdi, [rip + 0x5b0a04c]
0652BAD4 ba80020000 mov edx, 0x280
0652BAD9 31f6 xor esi, esi
0652BADB e850bda302 call 0x8f67830
0652BAE0 488d3dc9a2b005 lea rdi, [rip + 0x5b0a2c9]
0652BAE7 ba80020000 mov edx, 0x280
0652BAEC 31f6 xor esi, esi
0652BAEE e83dbda302 call 0x8f67830
0652BAF3 bf08000000 mov edi, 8
0652BAF8 be08000000 mov esi, 8
0652BAFD c5f857c0 vxorps xmm0, xmm0, xmm0
0652BB01 c5fc1105e7abb005 vmovups ymmword ptr [rip + 0x5b0abe7], ymm0
0652BB09 c5fc1105cfabb005 vmovups ymmword ptr [rip + 0x5b0abcf], ymm0
0652BB11 c5fc11051bacb005 vmovups ymmword ptr [rip + 0x5b0ac1b], ymm0
0652BB19 c5fc110503acb005 vmovups ymmword ptr [rip + 0x5b0ac03], ymm0
0652BB21 c5fc11054facb005 vmovups ymmword ptr [rip + 0x5b0ac4f], ymm0
0652BB29 c5fc110537acb005 vmovups ymmword ptr [rip + 0x5b0ac37], ymm0
0652BB31 c5fc110583acb005 vmovups ymmword ptr [rip + 0x5b0ac83], ymm0
0652BB39 c5fc11056bacb005 vmovups ymmword ptr [rip + 0x5b0ac6b], ymm0
0652BB41 c5fc1105b7acb005 vmovups ymmword ptr [rip + 0x5b0acb7], ymm0
0652BB49 c5fc1105efa5b005 vmovups ymmword ptr [rip + 0x5b0a5ef], ymm0
0652BB51 c5fc110507a6b005 vmovups ymmword ptr [rip + 0x5b0a607], ymm0
0652BB59 c5fc11051fa6b005 vmovups ymmword ptr [rip + 0x5b0a61f], ymm0
0652BB61 c5fc11059ba6b005 vmovups ymmword ptr [rip + 0x5b0a69b], ymm0
0652BB69 c5fc110533a6b005 vmovups ymmword ptr [rip + 0x5b0a633], ymm0
0652BB71 c5fc11054ba6b005 vmovups ymmword ptr [rip + 0x5b0a64b], ymm0
0652BB79 c5fc110563a6b005 vmovups ymmword ptr [rip + 0x5b0a663], ymm0
0652BB81 c5fc110587a6b005 vmovups ymmword ptr [rip + 0x5b0a687], ymm0
0652BB89 c5fc1105cfa6b005 vmovups ymmword ptr [rip + 0x5b0a6cf], ymm0
0652BB91 c5fc1105e7a6b005 vmovups ymmword ptr [rip + 0x5b0a6e7], ymm0
0652BB99 c5fc1105ffa6b005 vmovups ymmword ptr [rip + 0x5b0a6ff], ymm0
0652BBA1 c5fc11057ba7b005 vmovups ymmword ptr [rip + 0x5b0a77b], ymm0
0652BBA9 c5fc110513a7b005 vmovups ymmword ptr [rip + 0x5b0a713], ymm0
0652BBB1 c5fc11052ba7b005 vmovups ymmword ptr [rip + 0x5b0a72b], ymm0
0652BBB9 c5fc110543a7b005 vmovups ymmword ptr [rip + 0x5b0a743], ymm0
0652BBC1 c5fc110567a7b005 vmovups ymmword ptr [rip + 0x5b0a767], ymm0
0652BBC9 c5fc1105efa7b005 vmovups ymmword ptr [rip + 0x5b0a7ef], ymm0
0652BBD1 c5fc1105c7a7b005 vmovups ymmword ptr [rip + 0x5b0a7c7], ymm0
0652BBD9 c5fc11059fa7b005 vmovups ymmword ptr [rip + 0x5b0a79f], ymm0
0652BBE1 c5fc110567a8b005 vmovups ymmword ptr [rip + 0x5b0a867], ymm0
0652BBE9 c5fc110553a8b005 vmovups ymmword ptr [rip + 0x5b0a853], ymm0
0652BBF1 c5fc11052ba8b005 vmovups ymmword ptr [rip + 0x5b0a82b], ymm0
0652BBF9 c5fc110503a8b005 vmovups ymmword ptr [rip + 0x5b0a803], ymm0
0652BC01 c5fc1105dba7b005 vmovups ymmword ptr [rip + 0x5b0a7db], ymm0
0652BC09 c5fc11058fa8b005 vmovups ymmword ptr [rip + 0x5b0a88f], ymm0
0652BC11 c5fc1105a7a8b005 vmovups ymmword ptr [rip + 0x5b0a8a7], ymm0
0652BC19 c5fc1105bfa8b005 vmovups ymmword ptr [rip + 0x5b0a8bf], ymm0
0652BC21 c5fc11053ba9b005 vmovups ymmword ptr [rip + 0x5b0a93b], ymm0
0652BC29 c5fc1105d3a8b005 vmovups ymmword ptr [rip + 0x5b0a8d3], ymm0
0652BC31 c5fc1105eba8b005 vmovups ymmword ptr [rip + 0x5b0a8eb], ymm0
0652BC39 c5fc110503a9b005 vmovups ymmword ptr [rip + 0x5b0a903], ymm0
0652BC41 c5fc110527a9b005 vmovups ymmword ptr [rip + 0x5b0a927], ymm0
0652BC49 c5fc11056fa9b005 vmovups ymmword ptr [rip + 0x5b0a96f], ymm0
0652BC51 c5fc110587a9b005 vmovups ymmword ptr [rip + 0x5b0a987], ymm0
0652BC59 c5fc11059fa9b005 vmovups ymmword ptr [rip + 0x5b0a99f], ymm0
0652BC61 c5fc11051baab005 vmovups ymmword ptr [rip + 0x5b0aa1b], ymm0
0652BC69 c5fc1105b3a9b005 vmovups ymmword ptr [rip + 0x5b0a9b3], ymm0
0652BC71 c5fc1105cba9b005 vmovups ymmword ptr [rip + 0x5b0a9cb], ymm0
0652BC79 c5fc1105e3a9b005 vmovups ymmword ptr [rip + 0x5b0a9e3], ymm0
0652BC81 c5fc110507aab005 vmovups ymmword ptr [rip + 0x5b0aa07], ymm0
0652BC89 c5fc11055fabb005 vmovups ymmword ptr [rip + 0x5b0ab5f], ymm0
0652BC91 c5f857c0 vxorps xmm0, xmm0, xmm0
0652BC95 44893dfcacb005 mov dword ptr [rip + 0x5b0acfc], r15d
0652BC9C 44893df9acb005 mov dword ptr [rip + 0x5b0acf9], r15d
0652BCA3 c5f81105f5acb005 vmovups xmmword ptr [rip + 0x5b0acf5], xmm0
0652BCAB e850440afa call 0x5d0100
0652BCB0 488905f1acb005 mov qword ptr [rip + 0x5b0acf1], rax
0652BCB7 4885c0 test rax, rax
0652BCBA 0f8429010000 je 0x652bde9
0652BCC0 b901000000 mov ecx, 1
0652BCC5 48bafad04460aa392268 movabs rdx, 0x682239aa6044d0fa
0652BCCF bf38000000 mov edi, 0x38
0652BCD4 be08000000 mov esi, 8
0652BCD9 c5f857c0 vxorps xmm0, xmm0, xmm0
0652BCDD 890dbdacb005 mov dword ptr [rip + 0x5b0acbd], ecx
0652BCE3 488910 mov qword ptr [rax], rdx
0652BCE6 890db8acb005 mov dword ptr [rip + 0x5b0acb8], ecx
0652BCEC c5f81105bcacb005 vmovups xmmword ptr [rip + 0x5b0acbc], xmm0
0652BCF4 e807440afa call 0x5d0100
0652BCF9 488905b8acb005 mov qword ptr [rip + 0x5b0acb8], rax
0652BD00 4885c0 test rax, rax
0652BD03 0f84ee000000 je 0x652bdf7
0652BD09 c5fc1005df358f03 vmovups ymm0, ymmword ptr [rip + 0x38f35df]
0652BD11 b907000000 mov ecx, 7
0652BD16 c5fc102502c17503 vmovups ymm4, ymmword ptr [rip + 0x375c102]
0652BD1E c5fc101d5af27503 vmovups ymm3, ymmword ptr [rip + 0x375f25a]
0652BD26 c5fb101512535903 vmovsd xmm2, qword ptr [rip + 0x3595312]
0652BD2E c5f8100dda1e5803 vmovups xmm1, xmmword ptr [rip + 0x3581eda]
0652BD36 488d3db3afb005 lea rdi, [rip + 0x5b0afb3]
0652BD3D ba00c00000 mov edx, 0xc000
0652BD42 31f6 xor esi, esi
0652BD44 890d66acb005 mov dword ptr [rip + 0x5b0ac66], ecx
0652BD4A c5fc114018 vmovups ymmword ptr [rax + 0x18], ymm0
0652BD4F c5fc100581358f03 vmovups ymm0, ymmword ptr [rip + 0x38f3581]
0652BD57 c5fc1100 vmovups ymmword ptr [rax], ymm0
0652BD5B c5f810057da05803 vmovups xmm0, xmmword ptr [rip + 0x358a07d]
0652BD63 48b8cdcc4c3e02000000 movabs rax, 0x23e4ccccd
0652BD6D 890d41acb005 mov dword ptr [rip + 0x5b0ac41], ecx
0652BD73 c705c3acb005ffffff0f mov dword ptr [rip + 0x5b0acc3], 0xfffffff
0652BD7D 488905ccaeb005 mov qword ptr [rip + 0x5b0aecc], rax
0652BD84 c705caaeb00514000000 mov dword ptr [rip + 0x5b0aeca], 0x14
0652BD8E c5f81105c6aeb005 vmovups xmmword ptr [rip + 0x5b0aec6], xmm0
0652BD96 c5fb1005e28d5803 vmovsd xmm0, qword ptr [rip + 0x3588de2]
0652BD9E c5fb1105c6aeb005 vmovsd qword ptr [rip + 0x5b0aec6], xmm0
0652BDA6 c5f857c0 vxorps xmm0, xmm0, xmm0
0652BDAA c5f81105c2aeb005 vmovups xmmword ptr [rip + 0x5b0aec2], xmm0
0652BDB2 c705c8aeb00500000000 mov dword ptr [rip + 0x5b0aec8], 0
0652BDBC c5fc1125dcaeb005 vmovups ymmword ptr [rip + 0x5b0aedc], ymm4
0652BDC4 c5fc111df4aeb005 vmovups ymmword ptr [rip + 0x5b0aef4], ymm3
0652BDCC c5fb11150cafb005 vmovsd qword ptr [rip + 0x5b0af0c], xmm2
0652BDD4 c5f8110db4aeb005 vmovups xmmword ptr [rip + 0x5b0aeb4], xmm1
0652BDDC 5b pop rbx
0652BDDD 415c pop r12
0652BDDF 415e pop r14
0652BDE1 415f pop r15
0652BDE3 5d pop rbp
0652BDE4 e947baa302 jmp 0x8f67830
0652BDE9 cd41 int 0x41
0652BDEB 488b05b6abb005 mov rax, qword ptr [rip + 0x5b0abb6]
0652BDF2 e9c9feffff jmp 0x652bcc0
0652BDF7 cd41 int 0x41
0652BDF9 488b05b8abb005 mov rax, qword ptr [rip + 0x5b0abb8]
0652BE00 e904ffffff jmp 0x652bd09
