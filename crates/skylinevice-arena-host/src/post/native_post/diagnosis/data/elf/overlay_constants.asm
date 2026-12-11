062BB670: 55 push rbp
062BB671: 4889e5 mov rbp, rsp
062BB674: 4157 push r15
062BB676: 4156 push r14
062BB678: 4154 push r12
062BB67A: 53 push rbx
062BB67B: 4883ec40 sub rsp, 0x40
062BB67F: c5fa104a10 vmovss xmm1, dword ptr [rdx + 0x10]
062BB684: c5fa105214 vmovss xmm2, dword ptr [rdx + 0x14]
062BB689: c5fa101d6b299c03 vmovss xmm3, dword ptr [rip + 0x39c296b]
062BB691: c5fa10421c vmovss xmm0, dword ptr [rdx + 0x1c]
062BB696: c5fa5905f62b9c03 vmulss xmm0, xmm0, dword ptr [rip + 0x39c2bf6]
062BB69E: 4c8d65c4 lea r12, [rbp - 0x3c]
062BB6A2: 4989f6 mov r14, rsi
062BB6A5: 4889fb mov rbx, rdi
062BB6A8: 488d75c8 lea rsi, [rbp - 0x38]
062BB6AC: 4989d7 mov r15, rdx
062BB6AF: 4c89e7 mov rdi, r12
062BB6B2: c5f25dca vminss xmm1, xmm1, xmm2
062BB6B6: c5f25fcb vmaxss xmm1, xmm1, xmm3
062BB6BA: c5f259c9 vmulss xmm1, xmm1, xmm1
062BB6BE: c4e269abd1 vfmsub213ss xmm2, xmm2, xmm1
062BB6C3: c5fa114dcc vmovss dword ptr [rbp - 0x34], xmm1
062BB6C8: c5ea5fcb vmaxss xmm1, xmm2, xmm3
062BB6CC: c5fa114ddc vmovss dword ptr [rbp - 0x24], xmm1
062BB6D1: e8aad2ca02 call 0x8f68980
062BB6D6: c4c17a102424 vmovss xmm4, dword ptr [r12]
062BB6DC: c4e27918053b079c03 vbroadcastss xmm0, dword ptr [rip + 0x39c073b]
062BB6E5: 488b0504ba5607 mov rax, qword ptr [rip + 0x756ba04]
062BB6EC: 49634f18 movsxd rcx, dword ptr [r15 + 0x18]
062BB6F0: 488b84c808020000 mov rax, qword ptr [rax + rcx*8 + 0x208]
062BB6F8: c5d857e8 vxorps xmm5, xmm4, xmm0
062BB6FC: c5fa1005d8eb9b03 vmovss xmm0, dword ptr [rip + 0x39bebd8]
062BB704: 4885c0 test rax, rax
062BB707: 0f84fb010000 je 0x62bb908
062BB70D: c4c178104f20 vmovups xmm1, xmmword ptr [r15 + 0x20]
062BB713: c4e2791815e0289c03 vbroadcastss xmm2, dword ptr [rip + 0x39c28e0]
062BB71C: c4e279181db7eb9b03 vbroadcastss xmm3, dword ptr [rip + 0x39bebb7]
062BB725: c57a1045dc vmovss xmm8, dword ptr [rbp - 0x24]
062BB72A: c5fa107dc8 vmovss xmm7, dword ptr [rbp - 0x38]
062BB72F: 4c8b6028 mov r12, qword ptr [rax + 0x28]
062BB733: c5f05fca vmaxps xmm1, xmm1, xmm2
062BB737: c4c17a5ef0 vdivss xmm6, xmm0, xmm8
062BB73C: c4c1781007 vmovups xmm0, xmmword ptr [r15]
062BB741: c5f853d1 vrcpps xmm2, xmm1
062BB745: c4e269bad9 vfmsub231ps xmm3, xmm2, xmm1
062BB74A: c4e2699cda vfnmadd132ps xmm3, xmm2, xmm2
062BB74F: c4e279181570149c03 vbroadcastss xmm2, dword ptr [rip + 0x39c1470]
062BB758: c5e058cb vaddps xmm1, xmm3, xmm3
062BB75C: c4c17a105f30 vmovss xmm3, dword ptr [r15 + 0x30]
062BB762: c5f816c1 vmovlhps xmm0, xmm0, xmm1
062BB766: c4c279314f34 vpmovzxbd xmm1, dword ptr [r15 + 0x34]
062BB76C: c4c1781106 vmovups xmmword ptr [r14], xmm0
062BB771: c5f857c0 vxorps xmm0, xmm0, xmm0
062BB775: c5f85bc9 vcvtdq2ps xmm1, xmm1
062BB779: c5f059ca vmulps xmm1, xmm1, xmm2
062BB77D: c57829c2 vmovaps xmm2, xmm8
062BB781: c4c178134e10 vmovlps qword ptr [r14 + 0x10], xmm1
062BB787: c4c379174e1802 vextractps dword ptr [r14 + 0x18], xmm1, 2
062BB78E: 807b0201 cmp byte ptr [rbx + 2], 1
062BB792: 752f jne 0x62bb7c3
062BB794: 803d1904500801 cmp byte ptr [rip + 0x8500419], 1
062BB79B: 7526 jne 0x62bb7c3
062BB79D: 8a05ad731105 mov al, byte ptr [rip + 0x51173ad]
062BB7A3: 84c0 test al, al
062BB7A5: 0f84d6000000 je 0x62bb881
062BB7AB: c5fa100595731105 vmovss xmm0, dword ptr [rip + 0x5117395]
062BB7B3: c5fa59050d1b9c03 vmulss xmm0, xmm0, dword ptr [rip + 0x39c1b0d]
062BB7BB: c5fa5e054da9a606 vdivss xmm0, xmm0, dword ptr [rip + 0x6a6a94d]
062BB7C3: c5fa104dcc vmovss xmm1, dword ptr [rbp - 0x34]
062BB7C8: c4c17a115e1c vmovss dword ptr [r14 + 0x1c], xmm3
062BB7CE: c4c17a117e20 vmovss dword ptr [r14 + 0x20], xmm7
062BB7D4: c4c17a116e24 vmovss dword ptr [r14 + 0x24], xmm5
062BB7DA: c4c17a116628 vmovss dword ptr [r14 + 0x28], xmm4
062BB7E0: c4c17a117e2c vmovss dword ptr [r14 + 0x2c], xmm7
062BB7E6: c4c17a114e30 vmovss dword ptr [r14 + 0x30], xmm1
062BB7EC: c4c17a115634 vmovss dword ptr [r14 + 0x34], xmm2
062BB7F2: c4c17a114638 vmovss dword ptr [r14 + 0x38], xmm0
062BB7F8: c4c17a11763c vmovss dword ptr [r14 + 0x3c], xmm6
062BB7FE: 0fb703 movzx eax, word ptr [rbx]
062BB801: 6685c0 test ax, ax
062BB804: 0f94c1 sete cl
062BB807: 4d85e4 test r12, r12
062BB80A: 0f94c2 sete dl
062BB80D: 08ca or dl, cl
062BB80F: 7563 jne 0x62bb874
062BB811: 48833da7e4120400 cmp qword ptr [rip + 0x412e4a7], 0
062BB819: 740d je 0x62bb828
062BB81B: e8e047d4f9 call 0
062BB820: 0fb703 movzx eax, word ptr [rbx]
062BB823: 6685c0 test ax, ax
062BB826: 744c je 0x62bb874
062BB828: 64488b0c2500000000 mov rcx, qword ptr fs:[0]
062BB831: 440fb7f0 movzx r14d, ax
062BB835: 41c1ee02 shr r14d, 2
062BB839: 488b99d8ffffff mov rbx, qword ptr [rcx - 0x28]
062BB840: 4e3964f340 cmp qword ptr [rbx + r14*8 + 0x40], r12
062BB845: 742d je 0x62bb874
062BB847: 2403 and al, 3
062BB849: b901000000 mov ecx, 1
062BB84E: 4e8964f340 mov qword ptr [rbx + r14*8 + 0x40], r12
062BB853: 4889df mov rdi, rbx
062BB856: 4c89f6 mov rsi, r14
062BB859: 31d2 xor edx, edx
062BB85B: c4e2f9f7c1 shlx rax, rcx, rax
062BB860: 48094320 or qword ptr [rbx + 0x20], rax
062BB864: e8672867fa call 0x92e0d0
062BB869: 6642c78473006200000000 mov word ptr [rbx + r14*2 + 0x6200], 0
062BB874: 4883c440 add rsp, 0x40
062BB878: 5b pop rbx
062BB879: 415c pop r12
062BB87B: 415e pop r14
062BB87D: 415f pop r15
062BB87F: 5d pop rbp
062BB880: c3 ret
062BB881: 488d3dc8721105 lea rdi, [rip + 0x51172c8]
062BB888: c5f82965a0 vmovaps xmmword ptr [rbp - 0x60], xmm4
062BB88D: c5f8296db0 vmovaps xmmword ptr [rbp - 0x50], xmm5
062BB892: c5fa1175d0 vmovss dword ptr [rbp - 0x30], xmm6
062BB897: c5fa117dd4 vmovss dword ptr [rbp - 0x2c], xmm7
062BB89C: c5fa115dd8 vmovss dword ptr [rbp - 0x28], xmm3
062BB8A1: e88aacca02 call 0x8f66530
062BB8A6: c5fa105dd8 vmovss xmm3, dword ptr [rbp - 0x28]
062BB8AB: c5fa107dd4 vmovss xmm7, dword ptr [rbp - 0x2c]
062BB8B0: c5fa1075d0 vmovss xmm6, dword ptr [rbp - 0x30]
062BB8B5: c5f8286db0 vmovaps xmm5, xmmword ptr [rbp - 0x50]
062BB8BA: c5f82865a0 vmovaps xmm4, xmmword ptr [rbp - 0x60]
062BB8BF: c5fa1055dc vmovss xmm2, dword ptr [rbp - 0x24]
062BB8C4: 85c0 test eax, eax
062BB8C6: 0f84dffeffff je 0x62bb7ab
062BB8CC: e84f000000 call 0x62bb920
062BB8D1: 488d3d78721105 lea rdi, [rip + 0x5117278]
062BB8D8: c5fa110568721105 vmovss dword ptr [rip + 0x5117268], xmm0
062BB8E0: e85bacca02 call 0x8f66540
062BB8E5: c5fa105dd8 vmovss xmm3, dword ptr [rbp - 0x28]
062BB8EA: c5fa107dd4 vmovss xmm7, dword ptr [rbp - 0x2c]
062BB8EF: c5fa1075d0 vmovss xmm6, dword ptr [rbp - 0x30]
062BB8F4: c5f8286db0 vmovaps xmm5, xmmword ptr [rbp - 0x50]
062BB8F9: c5f82865a0 vmovaps xmm4, xmmword ptr [rbp - 0x60]
062BB8FE: c5fa1055dc vmovss xmm2, dword ptr [rbp - 0x24]
062BB903: e9a3feffff jmp 0x62bb7ab
062BB908: 488b05d9e54a08 mov rax, qword ptr [rip + 0x84ae5d9]
062BB90F: e9f9fdffff jmp 0x62bb70d
