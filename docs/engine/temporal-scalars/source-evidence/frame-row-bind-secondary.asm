0654ABE0 4885ff test rdi, rdi
0654ABE3 0f844d0f0000 je 0x654bb36
0654ABE9 55 push rbp
0654ABEA 4889e5 mov rbp, rsp
0654ABED 4157 push r15
0654ABEF 4156 push r14
0654ABF1 4155 push r13
0654ABF3 4154 push r12
0654ABF5 53 push rbx
0654ABF6 4883ec18 sub rsp, 0x18
0654ABFA 48833dd6f0e90300 cmp qword ptr [rip + 0x3e9f0d6], 0
0654AC02 4889fb mov rbx, rdi
0654AC05 0f8541170000 jne 0x654c34c
0654AC0B 64488b042500000000 mov rax, qword ptr fs:[0]
0654AC14 48833db4f0e90300 cmp qword ptr [rip + 0x3e9f0b4], 0
0654AC1C 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654AC24 0f852c170000 jne 0x654c356
0654AC2A 64488b042500000000 mov rax, qword ptr fs:[0]
0654AC33 4c8d3dc6bdae05 lea r15, [rip + 0x5aebdc6]
0654AC3A 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654AC41 4101c6 add r14d, eax
0654AC44 43833cb700 cmp dword ptr [r15 + r14*4], 0
0654AC49 0f84d90e0000 je 0x654bb28
0654AC4F 48833d81f0e90300 cmp qword ptr [rip + 0x3e9f081], 0
0654AC57 7405 je 0x654ac5e
0654AC59 e8a253abf9 call 0
0654AC5E 64488b042500000000 mov rax, qword ptr fs:[0]
0654AC67 48833d61f0e90300 cmp qword ptr [rip + 0x3e9f061], 0
0654AC6F 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654AC77 7405 je 0x654ac7e
0654AC79 e88253abf9 call 0
0654AC7E 64488b042500000000 mov rax, qword ptr fs:[0]
0654AC87 48833d49f0e90300 cmp qword ptr [rip + 0x3e9f049], 0
0654AC8F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654AC96 8945c8 mov dword ptr [rbp - 0x38], eax
0654AC99 7405 je 0x654aca0
0654AC9B e86053abf9 call 0
0654ACA0 64488b042500000000 mov rax, qword ptr fs:[0]
0654ACA9 48833d1ff0e90300 cmp qword ptr [rip + 0x3e9f01f], 0
0654ACB1 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0654ACB9 7405 je 0x654acc0
0654ACBB e84053abf9 call 0
0654ACC0 64488b042500000000 mov rax, qword ptr fs:[0]
0654ACC9 440175c8 add dword ptr [rbp - 0x38], r14d
0654ACCD 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654ACD4 4101c4 add r12d, eax
0654ACD7 43f604a701 test byte ptr [r15 + r12*4], 1
0654ACDC 0f84d3000000 je 0x654adb5
0654ACE2 440fb725aebdae05 movzx r12d, word ptr [rip + 0x5aebdae]
0654ACEA 4d85e4 test r12, r12
0654ACED 747f je 0x654ad6e
0654ACEF 4589e5 mov r13d, r12d
0654ACF2 8b45c8 mov eax, dword ptr [rbp - 0x38]
0654ACF5 c1e007 shl eax, 7
0654ACF8 4c8d35b174ae05 lea r14, [rip + 0x5ae74b1]
0654ACFF 41c1ed02 shr r13d, 2
0654AD03 4901c6 add r14, rax
0654AD06 4a8b84eb80e70000 mov rax, qword ptr [rbx + r13*8 + 0xe780]
0654AD0E 4885c0 test rax, rax
0654AD11 742d je 0x654ad40
0654AD13 482b057640e707 sub rax, qword ptr [rip + 0x7e74076]
0654AD1A 8b0d8440e707 mov ecx, dword ptr [rip + 0x7e74084]
0654AD20 31d2 xor edx, edx
0654AD22 48f7f1 div rcx
0654AD25 488b0d6c40e707 mov rcx, qword ptr [rip + 0x7e7406c]
0654AD2C 89c0 mov eax, eax
0654AD2E 488d0480 lea rax, [rax + rax*4]
0654AD32 48c1e004 shl rax, 4
0654AD36 ff4c0120 dec dword ptr [rcx + rax + 0x20]
0654AD3A 0f8473100000 je 0x654bdb3
0654AD40 4180e403 and r12b, 3
0654AD44 b801000000 mov eax, 1
0654AD49 4ac784eb80e7000000000000 mov qword ptr [rbx + r13*8 + 0xe780], 0
0654AD55 4e8974eb40 mov qword ptr [rbx + r13*8 + 0x40], r14
0654AD5A 6642c7846b006200008000 mov word ptr [rbx + r13*2 + 0x6200], 0x80
0654AD65 c4e299f7c0 shlx rax, rax, r12
0654AD6A 48094320 or qword ptr [rbx + 0x20], rax
0654AD6E 48833d62efe90300 cmp qword ptr [rip + 0x3e9ef62], 0
0654AD76 7405 je 0x654ad7d
0654AD78 e88352abf9 call 0
0654AD7D 64488b042500000000 mov rax, qword ptr fs:[0]
0654AD86 48833d42efe90300 cmp qword ptr [rip + 0x3e9ef42], 0
0654AD8E 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654AD96 7405 je 0x654ad9d
0654AD98 e86352abf9 call 0
0654AD9D 64488b042500000000 mov rax, qword ptr fs:[0]
0654ADA6 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654ADAD 4101c6 add r14d, eax
0654ADB0 438024b7fe and byte ptr [r15 + r14*4], 0xfe
0654ADB5 48833d1befe90300 cmp qword ptr [rip + 0x3e9ef1b], 0
0654ADBD 7405 je 0x654adc4
0654ADBF e83c52abf9 call 0
0654ADC4 64488b042500000000 mov rax, qword ptr fs:[0]
0654ADCD 48833dfbeee90300 cmp qword ptr [rip + 0x3e9eefb], 0
0654ADD5 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654ADDD 7405 je 0x654ade4
0654ADDF e81c52abf9 call 0
0654ADE4 64488b042500000000 mov rax, qword ptr fs:[0]
0654ADED 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654ADF4 4101c6 add r14d, eax
0654ADF7 43f604b702 test byte ptr [r15 + r14*4], 2
0654ADFC 0f84dd000000 je 0x654aedf
0654AE02 440fb72d90bcae05 movzx r13d, word ptr [rip + 0x5aebc90]
0654AE0A 4d85ed test r13, r13
0654AE0D 0f8485000000 je 0x654ae98
0654AE13 8b4dc8 mov ecx, dword ptr [rbp - 0x38]
0654AE16 4589ec mov r12d, r13d
0654AE19 4c8d351076ae05 lea r14, [rip + 0x5ae7610]
0654AE20 41c1ec02 shr r12d, 2
0654AE24 89c8 mov eax, ecx
0654AE26 c1e106 shl ecx, 6
0654AE29 488d0481 lea rax, [rcx + rax*4]
0654AE2D 4901c6 add r14, rax
0654AE30 4a8b84e380e70000 mov rax, qword ptr [rbx + r12*8 + 0xe780]
0654AE38 4885c0 test rax, rax
0654AE3B 742d je 0x654ae6a
0654AE3D 482b054c3fe707 sub rax, qword ptr [rip + 0x7e73f4c]
0654AE44 8b0d5a3fe707 mov ecx, dword ptr [rip + 0x7e73f5a]
0654AE4A 31d2 xor edx, edx
0654AE4C 48f7f1 div rcx
0654AE4F 488b0d423fe707 mov rcx, qword ptr [rip + 0x7e73f42]
0654AE56 89c0 mov eax, eax
0654AE58 488d0480 lea rax, [rax + rax*4]
0654AE5C 48c1e004 shl rax, 4
0654AE60 ff4c0120 dec dword ptr [rcx + rax + 0x20]
0654AE64 0f84e90f0000 je 0x654be53
0654AE6A 4180e503 and r13b, 3
0654AE6E b801000000 mov eax, 1
0654AE73 4ac784e380e7000000000000 mov qword ptr [rbx + r12*8 + 0xe780], 0
0654AE7F 4e8974e340 mov qword ptr [rbx + r12*8 + 0x40], r14
0654AE84 6642c78463006200004400 mov word ptr [rbx + r12*2 + 0x6200], 0x44
0654AE8F c4e291f7c0 shlx rax, rax, r13
0654AE94 48094320 or qword ptr [rbx + 0x20], rax
0654AE98 48833d38eee90300 cmp qword ptr [rip + 0x3e9ee38], 0
0654AEA0 7405 je 0x654aea7
0654AEA2 e85951abf9 call 0
0654AEA7 64488b042500000000 mov rax, qword ptr fs:[0]
0654AEB0 48833d18eee90300 cmp qword ptr [rip + 0x3e9ee18], 0
0654AEB8 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654AEC0 7405 je 0x654aec7
0654AEC2 e83951abf9 call 0
0654AEC7 64488b042500000000 mov rax, qword ptr fs:[0]
0654AED0 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654AED7 4101c6 add r14d, eax
0654AEDA 438024b7fd and byte ptr [r15 + r14*4], 0xfd
0654AEDF 48833df1ede90300 cmp qword ptr [rip + 0x3e9edf1], 0
0654AEE7 7405 je 0x654aeee
0654AEE9 e81251abf9 call 0
0654AEEE 64488b042500000000 mov rax, qword ptr fs:[0]
0654AEF7 48833dd1ede90300 cmp qword ptr [rip + 0x3e9edd1], 0
0654AEFF 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654AF07 7405 je 0x654af0e
0654AF09 e8f250abf9 call 0
0654AF0E 64488b042500000000 mov rax, qword ptr fs:[0]
0654AF17 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654AF1E 4101c6 add r14d, eax
0654AF21 43f604b704 test byte ptr [r15 + r14*4], 4
0654AF26 0f84db000000 je 0x654b007
0654AF2C 440fb72d68bbae05 movzx r13d, word ptr [rip + 0x5aebb68]
0654AF34 4d85ed test r13, r13
0654AF37 0f8483000000 je 0x654afc0
0654AF3D 8b45c8 mov eax, dword ptr [rbp - 0x38]
0654AF40 4589ec mov r12d, r13d
0654AF43 4c8d354676ae05 lea r14, [rip + 0x5ae7646]
0654AF4A 41c1ec02 shr r12d, 2
0654AF4E 4869c054010000 imul rax, rax, 0x154
0654AF55 4901c6 add r14, rax
0654AF58 4a8b84e380e70000 mov rax, qword ptr [rbx + r12*8 + 0xe780]
0654AF60 4885c0 test rax, rax
0654AF63 742d je 0x654af92
0654AF65 482b05243ee707 sub rax, qword ptr [rip + 0x7e73e24]
0654AF6C 8b0d323ee707 mov ecx, dword ptr [rip + 0x7e73e32]
0654AF72 31d2 xor edx, edx
0654AF74 48f7f1 div rcx
0654AF77 488b0d1a3ee707 mov rcx, qword ptr [rip + 0x7e73e1a]
0654AF7E 89c0 mov eax, eax
0654AF80 488d0480 lea rax, [rax + rax*4]
0654AF84 48c1e004 shl rax, 4
0654AF88 ff4c0120 dec dword ptr [rcx + rax + 0x20]
0654AF8C 0f84610f0000 je 0x654bef3
0654AF92 4180e503 and r13b, 3
0654AF96 b801000000 mov eax, 1
0654AF9B 4ac784e380e7000000000000 mov qword ptr [rbx + r12*8 + 0xe780], 0
0654AFA7 4e8974e340 mov qword ptr [rbx + r12*8 + 0x40], r14
0654AFAC 6642c78463006200005401 mov word ptr [rbx + r12*2 + 0x6200], 0x154
0654AFB7 c4e291f7c0 shlx rax, rax, r13
0654AFBC 48094320 or qword ptr [rbx + 0x20], rax
0654AFC0 48833d10ede90300 cmp qword ptr [rip + 0x3e9ed10], 0
0654AFC8 7405 je 0x654afcf
0654AFCA e83150abf9 call 0
0654AFCF 64488b042500000000 mov rax, qword ptr fs:[0]
0654AFD8 48833df0ece90300 cmp qword ptr [rip + 0x3e9ecf0], 0
0654AFE0 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654AFE8 7405 je 0x654afef
0654AFEA e81150abf9 call 0
0654AFEF 64488b042500000000 mov rax, qword ptr fs:[0]
0654AFF8 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654AFFF 4101c6 add r14d, eax
0654B002 438024b7fb and byte ptr [r15 + r14*4], 0xfb
0654B007 48833dc9ece90300 cmp qword ptr [rip + 0x3e9ecc9], 0
0654B00F 7405 je 0x654b016
0654B011 e8ea4fabf9 call 0
0654B016 64488b042500000000 mov rax, qword ptr fs:[0]
0654B01F 48833da9ece90300 cmp qword ptr [rip + 0x3e9eca9], 0
0654B027 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654B02F 7405 je 0x654b036
0654B031 e8ca4fabf9 call 0
0654B036 64488b042500000000 mov rax, qword ptr fs:[0]
0654B03F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654B046 4101c6 add r14d, eax
0654B049 43f644b70101 test byte ptr [r15 + r14*4 + 1], 1
0654B04F 0f84da000000 je 0x654b12f
0654B055 440fb72dc9baae05 movzx r13d, word ptr [rip + 0x5aebac9]
0654B05D 4d85ed test r13, r13
0654B060 0f8481000000 je 0x654b0e7
0654B066 8b45c8 mov eax, dword ptr [rbp - 0x38]
0654B069 4589ec mov r12d, r13d
0654B06C 488d0d8db0ae05 lea rcx, [rip + 0x5aeb08d]
0654B073 41c1ec02 shr r12d, 2
0654B077 488d0440 lea rax, [rax + rax*2]
0654B07B 4c8d3481 lea r14, [rcx + rax*4]
0654B07F 4a8b84e380e70000 mov rax, qword ptr [rbx + r12*8 + 0xe780]
0654B087 4885c0 test rax, rax
0654B08A 742d je 0x654b0b9
0654B08C 482b05fd3ce707 sub rax, qword ptr [rip + 0x7e73cfd]
0654B093 8b0d0b3de707 mov ecx, dword ptr [rip + 0x7e73d0b]
0654B099 31d2 xor edx, edx
0654B09B 48f7f1 div rcx
0654B09E 488b0df33ce707 mov rcx, qword ptr [rip + 0x7e73cf3]
0654B0A5 89c0 mov eax, eax
0654B0A7 488d0480 lea rax, [rax + rax*4]
0654B0AB 48c1e004 shl rax, 4
0654B0AF ff4c0120 dec dword ptr [rcx + rax + 0x20]
0654B0B3 0f84da0e0000 je 0x654bf93
0654B0B9 4180e503 and r13b, 3
0654B0BD b801000000 mov eax, 1
0654B0C2 4ac784e380e7000000000000 mov qword ptr [rbx + r12*8 + 0xe780], 0
0654B0CE 4e8974e340 mov qword ptr [rbx + r12*8 + 0x40], r14
0654B0D3 6642c78463006200000c00 mov word ptr [rbx + r12*2 + 0x6200], 0xc
0654B0DE c4e291f7c0 shlx rax, rax, r13
0654B0E3 48094320 or qword ptr [rbx + 0x20], rax
0654B0E7 48833de9ebe90300 cmp qword ptr [rip + 0x3e9ebe9], 0
0654B0EF 7405 je 0x654b0f6
0654B0F1 e80a4fabf9 call 0
0654B0F6 64488b042500000000 mov rax, qword ptr fs:[0]
0654B0FF 48833dc9ebe90300 cmp qword ptr [rip + 0x3e9ebc9], 0
0654B107 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654B10F 7405 je 0x654b116
0654B111 e8ea4eabf9 call 0
0654B116 64488b042500000000 mov rax, qword ptr fs:[0]
0654B11F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654B126 4101c6 add r14d, eax
0654B129 438064b701fe and byte ptr [r15 + r14*4 + 1], 0xfe
0654B12F 48833da1ebe90300 cmp qword ptr [rip + 0x3e9eba1], 0
0654B137 7405 je 0x654b13e
0654B139 e8c24eabf9 call 0
0654B13E 64488b042500000000 mov rax, qword ptr fs:[0]
0654B147 48833d81ebe90300 cmp qword ptr [rip + 0x3e9eb81], 0
0654B14F 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654B157 7405 je 0x654b15e
0654B159 e8a24eabf9 call 0
0654B15E 64488b042500000000 mov rax, qword ptr fs:[0]
0654B167 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654B16E 4101c6 add r14d, eax
0654B171 43f644b70108 test byte ptr [r15 + r14*4 + 1], 8
0654B177 0f84dc000000 je 0x654b259
0654B17D 440fb72d19b9ae05 movzx r13d, word ptr [rip + 0x5aeb919]
0654B185 4d85ed test r13, r13
0654B188 0f8483000000 je 0x654b211
0654B18E 8b45c8 mov eax, dword ptr [rbp - 0x38]
0654B191 4589ec mov r12d, r13d
0654B194 4c8d35a5afae05 lea r14, [rip + 0x5aeafa5]
0654B19B 41c1ec02 shr r12d, 2
0654B19F 488d04c0 lea rax, [rax + rax*8]
0654B1A3 c1e005 shl eax, 5
0654B1A6 4901c6 add r14, rax
0654B1A9 4a8b84e380e70000 mov rax, qword ptr [rbx + r12*8 + 0xe780]
0654B1B1 4885c0 test rax, rax
0654B1B4 742d je 0x654b1e3
0654B1B6 482b05d33be707 sub rax, qword ptr [rip + 0x7e73bd3]
0654B1BD 8b0de13be707 mov ecx, dword ptr [rip + 0x7e73be1]
0654B1C3 31d2 xor edx, edx
0654B1C5 48f7f1 div rcx
0654B1C8 488b0dc93be707 mov rcx, qword ptr [rip + 0x7e73bc9]
0654B1CF 89c0 mov eax, eax
0654B1D1 488d0480 lea rax, [rax + rax*4]
0654B1D5 48c1e004 shl rax, 4
0654B1D9 ff4c0120 dec dword ptr [rcx + rax + 0x20]
0654B1DD 0f84500e0000 je 0x654c033
0654B1E3 4180e503 and r13b, 3
0654B1E7 b801000000 mov eax, 1
0654B1EC 4ac784e380e7000000000000 mov qword ptr [rbx + r12*8 + 0xe780], 0
0654B1F8 4e8974e340 mov qword ptr [rbx + r12*8 + 0x40], r14
0654B1FD 6642c78463006200002001 mov word ptr [rbx + r12*2 + 0x6200], 0x120
0654B208 c4e291f7c0 shlx rax, rax, r13
0654B20D 48094320 or qword ptr [rbx + 0x20], rax
0654B211 48833dbfeae90300 cmp qword ptr [rip + 0x3e9eabf], 0
0654B219 7405 je 0x654b220
0654B21B e8e04dabf9 call 0
0654B220 64488b042500000000 mov rax, qword ptr fs:[0]
0654B229 48833d9feae90300 cmp qword ptr [rip + 0x3e9ea9f], 0
0654B231 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654B239 7405 je 0x654b240
0654B23B e8c04dabf9 call 0
0654B240 64488b042500000000 mov rax, qword ptr fs:[0]
0654B249 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654B250 4101c6 add r14d, eax
0654B253 438064b701f7 and byte ptr [r15 + r14*4 + 1], 0xf7
0654B259 48833d77eae90300 cmp qword ptr [rip + 0x3e9ea77], 0
0654B261 7405 je 0x654b268
0654B263 e8984dabf9 call 0
0654B268 64488b042500000000 mov rax, qword ptr fs:[0]
0654B271 48833d57eae90300 cmp qword ptr [rip + 0x3e9ea57], 0
0654B279 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654B281 7405 je 0x654b288
0654B283 e8784dabf9 call 0
0654B288 64488b042500000000 mov rax, qword ptr fs:[0]
0654B291 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654B298 4101c6 add r14d, eax
0654B29B 43f644b70110 test byte ptr [r15 + r14*4 + 1], 0x10
0654B2A1 0f84de000000 je 0x654b385
0654B2A7 440fb72d7bb8ae05 movzx r13d, word ptr [rip + 0x5aeb87b]
0654B2AF 4d85ed test r13, r13
0654B2B2 0f8485000000 je 0x654b33d
0654B2B8 8b4dc8 mov ecx, dword ptr [rbp - 0x38]
0654B2BB 4589ec mov r12d, r13d
0654B2BE 4c8d351bb4ae05 lea r14, [rip + 0x5aeb41b]
0654B2C5 41c1ec02 shr r12d, 2
0654B2C9 89c8 mov eax, ecx
0654B2CB c1e106 shl ecx, 6
0654B2CE 488d0481 lea rax, [rcx + rax*4]
0654B2D2 4901c6 add r14, rax
0654B2D5 4a8b84e380e70000 mov rax, qword ptr [rbx + r12*8 + 0xe780]
0654B2DD 4885c0 test rax, rax
0654B2E0 742d je 0x654b30f
0654B2E2 482b05a73ae707 sub rax, qword ptr [rip + 0x7e73aa7]
0654B2E9 8b0db53ae707 mov ecx, dword ptr [rip + 0x7e73ab5]
0654B2EF 31d2 xor edx, edx
0654B2F1 48f7f1 div rcx
0654B2F4 488b0d9d3ae707 mov rcx, qword ptr [rip + 0x7e73a9d]
0654B2FB 89c0 mov eax, eax
0654B2FD 488d0480 lea rax, [rax + rax*4]
0654B301 48c1e004 shl rax, 4
0654B305 ff4c0120 dec dword ptr [rcx + rax + 0x20]
0654B309 0f84c40d0000 je 0x654c0d3
0654B30F 4180e503 and r13b, 3
0654B313 b801000000 mov eax, 1
0654B318 4ac784e380e7000000000000 mov qword ptr [rbx + r12*8 + 0xe780], 0
0654B324 4e8974e340 mov qword ptr [rbx + r12*8 + 0x40], r14
0654B329 6642c78463006200004400 mov word ptr [rbx + r12*2 + 0x6200], 0x44
0654B334 c4e291f7c0 shlx rax, rax, r13
0654B339 48094320 or qword ptr [rbx + 0x20], rax
0654B33D 48833d93e9e90300 cmp qword ptr [rip + 0x3e9e993], 0
0654B345 7405 je 0x654b34c
0654B347 e8b44cabf9 call 0
0654B34C 64488b042500000000 mov rax, qword ptr fs:[0]
0654B355 48833d73e9e90300 cmp qword ptr [rip + 0x3e9e973], 0
0654B35D 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654B365 7405 je 0x654b36c
0654B367 e8944cabf9 call 0
0654B36C 64488b042500000000 mov rax, qword ptr fs:[0]
0654B375 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654B37C 4101c6 add r14d, eax
0654B37F 438064b701ef and byte ptr [r15 + r14*4 + 1], 0xef
0654B385 48833d4be9e90300 cmp qword ptr [rip + 0x3e9e94b], 0
0654B38D 7405 je 0x654b394
0654B38F e86c4cabf9 call 0
0654B394 64488b042500000000 mov rax, qword ptr fs:[0]
0654B39D 48833d2be9e90300 cmp qword ptr [rip + 0x3e9e92b], 0
0654B3A5 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654B3AD 7405 je 0x654b3b4
0654B3AF e84c4cabf9 call 0
0654B3B4 64488b042500000000 mov rax, qword ptr fs:[0]
0654B3BD 48833d13e9e90300 cmp qword ptr [rip + 0x3e9e913], 0
0654B3C5 440fb6a008fcffff movzx r12d, byte ptr [rax - 0x3f8]
0654B3CD 7405 je 0x654b3d4
0654B3CF e82c4cabf9 call 0
0654B3D4 64488b042500000000 mov rax, qword ptr fs:[0]
0654B3DD 48833debe8e90300 cmp qword ptr [rip + 0x3e9e8eb], 0
0654B3E5 440fb6a8bcfeffff movzx r13d, byte ptr [rax - 0x144]
0654B3ED 7405 je 0x654b3f4
0654B3EF e80c4cabf9 call 0
0654B3F4 64488b042500000000 mov rax, qword ptr fs:[0]
0654B3FD 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654B404 4101c5 add r13d, eax
0654B407 43f604af08 test byte ptr [r15 + r13*4], 8
0654B40C 0f84db000000 je 0x654b4ed
0654B412 440fb72d7cb6ae05 movzx r13d, word ptr [rip + 0x5aeb67c]
0654B41A 4d85ed test r13, r13
0654B41D 0f8483000000 je 0x654b4a6
0654B423 4d01f4 add r12, r14
0654B426 4c8d351378ae05 lea r14, [rip + 0x5ae7813]
0654B42D 4969c4fc070000 imul rax, r12, 0x7fc
0654B434 4589ec mov r12d, r13d
0654B437 41c1ec02 shr r12d, 2
0654B43B 4901c6 add r14, rax
0654B43E 4a8b84e380e70000 mov rax, qword ptr [rbx + r12*8 + 0xe780]
0654B446 4885c0 test rax, rax
0654B449 742d je 0x654b478
0654B44B 482b053e39e707 sub rax, qword ptr [rip + 0x7e7393e]
0654B452 8b0d4c39e707 mov ecx, dword ptr [rip + 0x7e7394c]
0654B458 31d2 xor edx, edx
0654B45A 48f7f1 div rcx
0654B45D 488b0d3439e707 mov rcx, qword ptr [rip + 0x7e73934]
0654B464 89c0 mov eax, eax
0654B466 488d0480 lea rax, [rax + rax*4]
0654B46A 48c1e004 shl rax, 4
0654B46E ff4c0120 dec dword ptr [rcx + rax + 0x20]
0654B472 0f84fb0c0000 je 0x654c173
0654B478 4180e503 and r13b, 3
0654B47C b801000000 mov eax, 1
0654B481 4ac784e380e7000000000000 mov qword ptr [rbx + r12*8 + 0xe780], 0
0654B48D 4e8974e340 mov qword ptr [rbx + r12*8 + 0x40], r14
0654B492 6642c7846300620000fc07 mov word ptr [rbx + r12*2 + 0x6200], 0x7fc
0654B49D c4e291f7c0 shlx rax, rax, r13
0654B4A2 48094320 or qword ptr [rbx + 0x20], rax
0654B4A6 48833d2ae8e90300 cmp qword ptr [rip + 0x3e9e82a], 0
0654B4AE 7405 je 0x654b4b5
0654B4B0 e84b4babf9 call 0
0654B4B5 64488b042500000000 mov rax, qword ptr fs:[0]
0654B4BE 48833d0ae8e90300 cmp qword ptr [rip + 0x3e9e80a], 0
0654B4C6 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654B4CE 7405 je 0x654b4d5
0654B4D0 e82b4babf9 call 0
0654B4D5 64488b042500000000 mov rax, qword ptr fs:[0]
0654B4DE 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654B4E5 4101c6 add r14d, eax
0654B4E8 438024b7f7 and byte ptr [r15 + r14*4], 0xf7
0654B4ED 48833de3e7e90300 cmp qword ptr [rip + 0x3e9e7e3], 0
0654B4F5 7405 je 0x654b4fc
0654B4F7 e8044babf9 call 0
0654B4FC 64488b042500000000 mov rax, qword ptr fs:[0]
0654B505 48833dc3e7e90300 cmp qword ptr [rip + 0x3e9e7c3], 0
0654B50D 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654B515 7405 je 0x654b51c
0654B517 e8e44aabf9 call 0
0654B51C 64488b042500000000 mov rax, qword ptr fs:[0]
0654B525 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654B52C 4101c6 add r14d, eax
0654B52F 43f604b710 test byte ptr [r15 + r14*4], 0x10
0654B534 0f8433010000 je 0x654b66d
0654B53A 4c8b353fb4ae05 mov r14, qword ptr [rip + 0x5aeb43f]
0654B541 48833d4fe7e90300 cmp qword ptr [rip + 0x3e9e74f], 0
0654B549 458b6618 mov r12d, dword ptr [r14 + 0x18]
0654B54D 0f850d0e0000 jne 0x654c360
0654B553 64488b042500000000 mov rax, qword ptr fs:[0]
0654B55C f68010ffffff06 test byte ptr [rax - 0xf0], 6
0654B563 7409 je 0x654b56e
0654B565 488b055c9e2708 mov rax, qword ptr [rip + 0x8279e5c]
0654B56C eb07 jmp 0x654b575
0654B56E 488d05479e2708 lea rax, [rip + 0x8279e47]
0654B575 8b00 mov eax, dword ptr [rax]
0654B577 41f6c401 test r12b, 1
0654B57B 0f85b6050000 jne 0x654bb37
0654B581 4183e402 and r12d, 2
0654B585 4489e1 mov ecx, r12d
0654B588 83f901 cmp ecx, 1
0654B58B be03000000 mov esi, 3
0654B590 83de00 sbb esi, 0
0654B593 31d2 xor edx, edx
0654B595 31c9 xor ecx, ecx
0654B597 f7f6 div esi
0654B599 498b14d6 mov rdx, qword ptr [r14 + rdx*8]
0654B59D 0fb705f0b4ae05 movzx eax, word ptr [rip + 0x5aeb4f0]
0654B5A4 4885d2 test rdx, rdx
0654B5A7 7404 je 0x654b5ad
0654B5A9 488b4a28 mov rcx, qword ptr [rdx + 0x28]
0654B5AD 4885c0 test rax, rax
0654B5B0 7474 je 0x654b626
0654B5B2 4189c5 mov r13d, eax
0654B5B5 41c1ed02 shr r13d, 2
0654B5B9 4a394ceb40 cmp qword ptr [rbx + r13*8 + 0x40], rcx
0654B5BE 7466 je 0x654b626
0654B5C0 4a894ceb40 mov qword ptr [rbx + r13*8 + 0x40], rcx
0654B5C5 2403 and al, 3
0654B5C7 b901000000 mov ecx, 1
0654B5CC c4e2f9f7c1 shlx rax, rcx, rax
0654B5D1 48094320 or qword ptr [rbx + 0x20], rax
0654B5D5 4a8b84eb80e70000 mov rax, qword ptr [rbx + r13*8 + 0xe780]
0654B5DD 4885c0 test rax, rax
0654B5E0 742d je 0x654b60f
0654B5E2 482b05a737e707 sub rax, qword ptr [rip + 0x7e737a7]
0654B5E9 8b0db537e707 mov ecx, dword ptr [rip + 0x7e737b5]
0654B5EF 31d2 xor edx, edx
0654B5F1 48f7f1 div rcx
0654B5F4 488b0d9d37e707 mov rcx, qword ptr [rip + 0x7e7379d]
0654B5FB 89c0 mov eax, eax
0654B5FD 488d0480 lea rax, [rax + rax*4]
0654B601 48c1e004 shl rax, 4
0654B605 ff4c0120 dec dword ptr [rcx + rax + 0x20]
0654B609 0f8472060000 je 0x654bc81
0654B60F 4ac784eb80e7000000000000 mov qword ptr [rbx + r13*8 + 0xe780], 0
0654B61B 6642c7846b006200000000 mov word ptr [rbx + r13*2 + 0x6200], 0
0654B626 48833daae6e90300 cmp qword ptr [rip + 0x3e9e6aa], 0
0654B62E 7405 je 0x654b635
0654B630 e8cb49abf9 call 0
0654B635 64488b042500000000 mov rax, qword ptr fs:[0]
0654B63E 48833d8ae6e90300 cmp qword ptr [rip + 0x3e9e68a], 0
0654B646 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654B64E 7405 je 0x654b655
0654B650 e8ab49abf9 call 0
0654B655 64488b042500000000 mov rax, qword ptr fs:[0]
0654B65E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654B665 4101c6 add r14d, eax
0654B668 438024b7ef and byte ptr [r15 + r14*4], 0xef
0654B66D 48833d63e6e90300 cmp qword ptr [rip + 0x3e9e663], 0
0654B675 7405 je 0x654b67c
0654B677 e88449abf9 call 0
0654B67C 64488b042500000000 mov rax, qword ptr fs:[0]
0654B685 48833d43e6e90300 cmp qword ptr [rip + 0x3e9e643], 0
0654B68D 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654B695 7405 je 0x654b69c
0654B697 e86449abf9 call 0
0654B69C 64488b042500000000 mov rax, qword ptr fs:[0]
0654B6A5 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654B6AC 4101c6 add r14d, eax
0654B6AF 43f644b70102 test byte ptr [r15 + r14*4 + 1], 2
0654B6B5 0f8441010000 je 0x654b7fc
0654B6BB 4c8b35ceb2ae05 mov r14, qword ptr [rip + 0x5aeb2ce]
0654B6C2 48833dcee5e90300 cmp qword ptr [rip + 0x3e9e5ce], 0
0654B6CA 458b6618 mov r12d, dword ptr [r14 + 0x18]
0654B6CE 0f85b00c0000 jne 0x654c384
0654B6D4 64488b042500000000 mov rax, qword ptr fs:[0]
0654B6DD f68010ffffff06 test byte ptr [rax - 0xf0], 6
0654B6E4 7409 je 0x654b6ef
0654B6E6 488b05db9c2708 mov rax, qword ptr [rip + 0x8279cdb]
0654B6ED eb07 jmp 0x654b6f6
0654B6EF 488d05c69c2708 lea rax, [rip + 0x8279cc6]
0654B6F6 8b00 mov eax, dword ptr [rax]
0654B6F8 41f6c401 test r12b, 1
0654B6FC 0f855f040000 jne 0x654bb61
0654B702 4183e402 and r12d, 2
0654B706 4489e1 mov ecx, r12d
0654B709 83f901 cmp ecx, 1
0654B70C be03000000 mov esi, 3
0654B711 83de00 sbb esi, 0
0654B714 31d2 xor edx, edx
0654B716 f7f6 div esi
0654B718 498b04d6 mov rax, qword ptr [r14 + rdx*8]
0654B71C 0fb70df975af05 movzx ecx, word ptr [rip + 0x5af75f9]
0654B723 6685c9 test cx, cx
0654B726 0f8460010000 je 0x654b88c
0654B72C 4885c0 test rax, rax
0654B72F 0f84bd040000 je 0x654bbf2
0654B735 488b4028 mov rax, qword ptr [rax + 0x28]
0654B739 6685c9 test cx, cx
0654B73C 7476 je 0x654b7b4
0654B73E 440fb7e9 movzx r13d, cx
0654B742 41c1ed02 shr r13d, 2
0654B746 4a3944eb40 cmp qword ptr [rbx + r13*8 + 0x40], rax
0654B74B 7467 je 0x654b7b4
0654B74D 4a8944eb40 mov qword ptr [rbx + r13*8 + 0x40], rax
0654B752 80e103 and cl, 3
0654B755 b801000000 mov eax, 1
0654B75A c4e2f1f7c0 shlx rax, rax, rcx
0654B75F 48094320 or qword ptr [rbx + 0x20], rax
0654B763 4a8b84eb80e70000 mov rax, qword ptr [rbx + r13*8 + 0xe780]
0654B76B 4885c0 test rax, rax
0654B76E 742d je 0x654b79d
0654B770 482b051936e707 sub rax, qword ptr [rip + 0x7e73619]
0654B777 8b0d2736e707 mov ecx, dword ptr [rip + 0x7e73627]
0654B77D 31d2 xor edx, edx
0654B77F 48f7f1 div rcx
0654B782 488b0d0f36e707 mov rcx, qword ptr [rip + 0x7e7360f]
0654B789 89c0 mov eax, eax
0654B78B 488d0480 lea rax, [rax + rax*4]
0654B78F 48c1e004 shl rax, 4
0654B793 ff4c0120 dec dword ptr [rcx + rax + 0x20]
0654B797 0f847d050000 je 0x654bd1a
0654B79D 4ac784eb80e7000000000000 mov qword ptr [rbx + r13*8 + 0xe780], 0
0654B7A9 6642c7846b006200000000 mov word ptr [rbx + r13*2 + 0x6200], 0
0654B7B4 48833d1ce5e90300 cmp qword ptr [rip + 0x3e9e51c], 0
0654B7BC 7405 je 0x654b7c3
0654B7BE e83d48abf9 call 0
0654B7C3 64488b042500000000 mov rax, qword ptr fs:[0]
0654B7CC 48833dfce4e90300 cmp qword ptr [rip + 0x3e9e4fc], 0
0654B7D4 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654B7DC 7405 je 0x654b7e3
0654B7DE e81d48abf9 call 0
0654B7E3 64488b042500000000 mov rax, qword ptr fs:[0]
0654B7EC 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654B7F3 4101c6 add r14d, eax
0654B7F6 438064b701fd and byte ptr [r15 + r14*4 + 1], 0xfd
0654B7FC 48833dd4e4e90300 cmp qword ptr [rip + 0x3e9e4d4], 0
0654B804 7405 je 0x654b80b
0654B806 e8f547abf9 call 0
0654B80B 64488b042500000000 mov rax, qword ptr fs:[0]
0654B814 48833db4e4e90300 cmp qword ptr [rip + 0x3e9e4b4], 0
0654B81C 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654B824 7405 je 0x654b82b
0654B826 e8d547abf9 call 0
0654B82B 64488b042500000000 mov rax, qword ptr fs:[0]
0654B834 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654B83B 4101c6 add r14d, eax
0654B83E 43f644b70104 test byte ptr [r15 + r14*4 + 1], 4
0654B844 0f84b5010000 je 0x654b9ff
0654B84A 66833dd6b2ae0500 cmp word ptr [rip + 0x5aeb2d6], 0
0654B852 0f845f010000 je 0x654b9b7
0654B858 4c8b3529b1ae05 mov r14, qword ptr [rip + 0x5aeb129]
0654B85F 48833d31e4e90300 cmp qword ptr [rip + 0x3e9e431], 0
0654B867 458b6618 mov r12d, dword ptr [r14 + 0x18]
0654B86B 0f85370b0000 jne 0x654c3a8
0654B871 64488b042500000000 mov rax, qword ptr fs:[0]
0654B87A f68010ffffff06 test byte ptr [rax - 0xf0], 6
0654B881 747c je 0x654b8ff
0654B883 488b053e9b2708 mov rax, qword ptr [rip + 0x8279b3e]
0654B88A eb7a jmp 0x654b906
0654B88C 8b1566b2e507 mov edx, dword ptr [rip + 0x7e5b266]
0654B892 85d2 test edx, edx
0654B894 742c je 0x654b8c2
0654B896 488b0d63b2e507 mov rcx, qword ptr [rip + 0x7e5b263]
0654B89D 8d7aff lea edi, [rdx - 1]
0654B8A0 89fe mov esi, edi
0654B8A2 81e60883de4b and esi, 0x4bde8308
0654B8A8 448b04f1 mov r8d, dword ptr [rcx + rsi*8]
0654B8AC 4181f8bfa98092 cmp r8d, 0x9280a9bf
0654B8B3 0f84fd020000 je 0x654bbb6
0654B8B9 4585c0 test r8d, r8d
0654B8BC 0f85c9020000 jne 0x654bb8b
0654B8C2 8b1570b2e507 mov edx, dword ptr [rip + 0x7e5b270]
0654B8C8 85d2 test edx, edx
0654B8CA 742c je 0x654b8f8
0654B8CC 488b0d6db2e507 mov rcx, qword ptr [rip + 0x7e5b26d]
0654B8D3 8d7aff lea edi, [rdx - 1]
0654B8D6 89fe mov esi, edi
0654B8D8 81e60883de4b and esi, 0x4bde8308
0654B8DE 448b04f1 mov r8d, dword ptr [rcx + rsi*8]
0654B8E2 4181f8bfa98092 cmp r8d, 0x9280a9bf
0654B8E9 0f845f030000 je 0x654bc4e
0654B8EF 4585c0 test r8d, r8d
0654B8F2 0f852b030000 jne 0x654bc23
0654B8F8 31c9 xor ecx, ecx
0654B8FA e9e3020000 jmp 0x654bbe2
0654B8FF 488d05b69a2708 lea rax, [rip + 0x8279ab6]
0654B906 8b00 mov eax, dword ptr [rax]
0654B908 41f6c401 test r12b, 1
0654B90C 0f85e7020000 jne 0x654bbf9
0654B912 4183e402 and r12d, 2
0654B916 4489e1 mov ecx, r12d
0654B919 83f901 cmp ecx, 1
0654B91C be03000000 mov esi, 3
0654B921 83de00 sbb esi, 0
0654B924 31d2 xor edx, edx
0654B926 31c9 xor ecx, ecx
0654B928 f7f6 div esi
0654B92A 498b14d6 mov rdx, qword ptr [r14 + rdx*8]
0654B92E 0fb705f3b1ae05 movzx eax, word ptr [rip + 0x5aeb1f3]
0654B935 4885d2 test rdx, rdx
0654B938 7404 je 0x654b93e
0654B93A 488b4a28 mov rcx, qword ptr [rdx + 0x28]
0654B93E 4885c0 test rax, rax
0654B941 7474 je 0x654b9b7
0654B943 4189c5 mov r13d, eax
0654B946 41c1ed02 shr r13d, 2
0654B94A 4a394ceb40 cmp qword ptr [rbx + r13*8 + 0x40], rcx
0654B94F 7466 je 0x654b9b7
0654B951 4a894ceb40 mov qword ptr [rbx + r13*8 + 0x40], rcx
0654B956 2403 and al, 3
0654B958 b901000000 mov ecx, 1
0654B95D c4e2f9f7c1 shlx rax, rcx, rax
0654B962 48094320 or qword ptr [rbx + 0x20], rax
0654B966 4a8b84eb80e70000 mov rax, qword ptr [rbx + r13*8 + 0xe780]
0654B96E 4885c0 test rax, rax
0654B971 742d je 0x654b9a0
0654B973 482b051634e707 sub rax, qword ptr [rip + 0x7e73416]
0654B97A 8b0d2434e707 mov ecx, dword ptr [rip + 0x7e73424]
0654B980 31d2 xor edx, edx
0654B982 48f7f1 div rcx
0654B985 488b0d0c34e707 mov rcx, qword ptr [rip + 0x7e7340c]
0654B98C 89c0 mov eax, eax
0654B98E 488d0480 lea rax, [rax + rax*4]
0654B992 48c1e004 shl rax, 4
0654B996 ff4c0120 dec dword ptr [rcx + rax + 0x20]
0654B99A 0f8413090000 je 0x654c2b3
0654B9A0 4ac784eb80e7000000000000 mov qword ptr [rbx + r13*8 + 0xe780], 0
0654B9AC 6642c7846b006200000000 mov word ptr [rbx + r13*2 + 0x6200], 0
0654B9B7 48833d19e3e90300 cmp qword ptr [rip + 0x3e9e319], 0
0654B9BF 7405 je 0x654b9c6
0654B9C1 e83a46abf9 call 0
0654B9C6 64488b042500000000 mov rax, qword ptr fs:[0]
0654B9CF 48833df9e2e90300 cmp qword ptr [rip + 0x3e9e2f9], 0
0654B9D7 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654B9DF 7405 je 0x654b9e6
0654B9E1 e81a46abf9 call 0
0654B9E6 64488b042500000000 mov rax, qword ptr fs:[0]
0654B9EF 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654B9F6 4101c6 add r14d, eax
0654B9F9 438064b701fb and byte ptr [r15 + r14*4 + 1], 0xfb
0654B9FF 48833dd1e2e90300 cmp qword ptr [rip + 0x3e9e2d1], 0
0654BA07 7405 je 0x654ba0e
0654BA09 e8f245abf9 call 0
0654BA0E 64488b042500000000 mov rax, qword ptr fs:[0]
0654BA17 48833db1e2e90300 cmp qword ptr [rip + 0x3e9e2b1], 0
0654BA1F 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654BA27 7405 je 0x654ba2e
0654BA29 e8d245abf9 call 0
0654BA2E 64488b042500000000 mov rax, qword ptr fs:[0]
0654BA37 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654BA3E 4101c6 add r14d, eax
0654BA41 43f604b720 test byte ptr [r15 + r14*4], 0x20
0654BA46 0f84dc000000 je 0x654bb28
0654BA4C 440fb735d0b0ae05 movzx r14d, word ptr [rip + 0x5aeb0d0]
0654BA54 4d85f6 test r14, r14
0654BA57 0f8486000000 je 0x654bae3
0654BA5D 8b45c8 mov eax, dword ptr [rbp - 0x38]
0654BA60 4589f5 mov r13d, r14d
0654BA63 4c8d25c699ae05 lea r12, [rip + 0x5ae99c6]
0654BA6A 41c1ed02 shr r13d, 2
0654BA6E 4869c090020000 imul rax, rax, 0x290
0654BA75 4901c4 add r12, rax
0654BA78 4a8b84ebc0da0000 mov rax, qword ptr [rbx + r13*8 + 0xdac0]
0654BA80 4885c0 test rax, rax
0654BA83 742d je 0x654bab2
0654BA85 482b050433e707 sub rax, qword ptr [rip + 0x7e73304]
0654BA8C 8b0d1233e707 mov ecx, dword ptr [rip + 0x7e73312]
0654BA92 31d2 xor edx, edx
0654BA94 48f7f1 div rcx
0654BA97 488b0dfa32e707 mov rcx, qword ptr [rip + 0x7e732fa]
0654BA9E 89c0 mov eax, eax
0654BAA0 488d0480 lea rax, [rax + rax*4]
0654BAA4 48c1e004 shl rax, 4
0654BAA8 ff4c0120 dec dword ptr [rcx + rax + 0x20]
0654BAAC 0f8461070000 je 0x654c213
0654BAB2 4180e603 and r14b, 3
0654BAB6 b800100000 mov eax, 0x1000
0654BABB 4ac784ebc0da000000000000 mov qword ptr [rbx + r13*8 + 0xdac0], 0
0654BAC7 4e89a4eb40550000 mov qword ptr [rbx + r13*8 + 0x5540], r12
0654BACF 6642c7846b807000009002 mov word ptr [rbx + r13*2 + 0x7080], 0x290
0654BADA c4e289f7c0 shlx rax, rax, r14
0654BADF 48094320 or qword ptr [rbx + 0x20], rax
0654BAE3 48833dede1e90300 cmp qword ptr [rip + 0x3e9e1ed], 0
0654BAEB 7405 je 0x654baf2
0654BAED e80e45abf9 call 0
0654BAF2 64488b042500000000 mov rax, qword ptr fs:[0]
0654BAFB 48833dcde1e90300 cmp qword ptr [rip + 0x3e9e1cd], 0
0654BB03 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0654BB0A 7405 je 0x654bb11
0654BB0C e8ef44abf9 call 0
0654BB11 64488b042500000000 mov rax, qword ptr fs:[0]
0654BB1A 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654BB21 01c3 add ebx, eax
0654BB23 4180249fdf and byte ptr [r15 + rbx*4], 0xdf
0654BB28 4883c418 add rsp, 0x18
0654BB2C 5b pop rbx
0654BB2D 415c pop r12
0654BB2F 415d pop r13
0654BB31 415e pop r14
0654BB33 415f pop r15
0654BB35 5d pop rbp
0654BB36 c3 ret
0654BB37 498b4e20 mov rcx, qword ptr [r14 + 0x20]
0654BB3B 31f6 xor esi, esi
0654BB3D 4889ca mov rdx, rcx
0654BB40 48c1ea20 shr rdx, 0x20
0654BB44 4183e402 and r12d, 2
0654BB48 400f95c6 setne sil
0654BB4C 31ff xor edi, edi
0654BB4E ffc6 inc esi
0654BB50 39c2 cmp edx, eax
0654BB52 0f47fe cmova edi, esi
0654BB55 01cf add edi, ecx
0654BB57 4489e1 mov ecx, r12d
0654BB5A 89f8 mov eax, edi
0654BB5C e927faffff jmp 0x654b588
0654BB61 498b4e20 mov rcx, qword ptr [r14 + 0x20]
0654BB65 31f6 xor esi, esi
0654BB67 4889ca mov rdx, rcx
0654BB6A 48c1ea20 shr rdx, 0x20
0654BB6E 4183e402 and r12d, 2
0654BB72 400f95c6 setne sil
0654BB76 31ff xor edi, edi
0654BB78 ffc6 inc esi
0654BB7A 39c2 cmp edx, eax
0654BB7C 0f47fe cmova edi, esi
0654BB7F 01cf add edi, ecx
0654BB81 4489e1 mov ecx, r12d
0654BB84 89f8 mov eax, edi
0654BB86 e97efbffff jmp 0x654b709
0654BB8B 89ff mov edi, edi
0654BB8D 4c8d4108 lea r8, [rcx + 8]
0654BB91 498d34f0 lea rsi, [r8 + rsi*8]
0654BB95 4829ce sub rsi, rcx
0654BB98 48c1ee03 shr rsi, 3
0654BB9C 21fe and esi, edi
0654BB9E 448b0cf1 mov r9d, dword ptr [rcx + rsi*8]
0654BBA2 4181f9bfa98092 cmp r9d, 0x9280a9bf
0654BBA9 740b je 0x654bbb6
0654BBAB 4585c9 test r9d, r9d
0654BBAE 0f840efdffff je 0x654b8c2
0654BBB4 ebdb jmp 0x654bb91
0654BBB6 488d34f1 lea rsi, [rcx + rsi*8]
0654BBBA 4829ce sub rsi, rcx
0654BBBD 48c1ee03 shr rsi, 3
0654BBC1 39f2 cmp edx, esi
0654BBC3 0f84f9fcffff je 0x654b8c2
0654BBC9 89f6 mov esi, esi
0654BBCB 833cf100 cmp dword ptr [rcx + rsi*8], 0
0654BBCF 0f84be080000 je 0x654c493
0654BBD5 39d6 cmp esi, edx
0654BBD7 0f84e5fcffff je 0x654b8c2
0654BBDD 0fb74cf104 movzx ecx, word ptr [rcx + rsi*8 + 4]
0654BBE2 66890d3371af05 mov word ptr [rip + 0x5af7133], cx
0654BBE9 4885c0 test rax, rax
0654BBEC 0f8543fbffff jne 0x654b735
0654BBF2 31c0 xor eax, eax
0654BBF4 e940fbffff jmp 0x654b739
0654BBF9 498b4e20 mov rcx, qword ptr [r14 + 0x20]
0654BBFD 31f6 xor esi, esi
0654BBFF 4889ca mov rdx, rcx
0654BC02 48c1ea20 shr rdx, 0x20
0654BC06 4183e402 and r12d, 2
0654BC0A 400f95c6 setne sil
0654BC0E 31ff xor edi, edi
0654BC10 ffc6 inc esi
0654BC12 39c2 cmp edx, eax
0654BC14 0f47fe cmova edi, esi
0654BC17 01cf add edi, ecx
0654BC19 4489e1 mov ecx, r12d
0654BC1C 89f8 mov eax, edi
0654BC1E e9f6fcffff jmp 0x654b919
0654BC23 89ff mov edi, edi
0654BC25 4c8d4108 lea r8, [rcx + 8]
0654BC29 498d34f0 lea rsi, [r8 + rsi*8]
0654BC2D 4829ce sub rsi, rcx
0654BC30 48c1ee03 shr rsi, 3
0654BC34 21fe and esi, edi
0654BC36 448b0cf1 mov r9d, dword ptr [rcx + rsi*8]
0654BC3A 4181f9bfa98092 cmp r9d, 0x9280a9bf
0654BC41 740b je 0x654bc4e
0654BC43 4585c9 test r9d, r9d
0654BC46 0f84acfcffff je 0x654b8f8
0654BC4C ebdb jmp 0x654bc29
0654BC4E 488d34f1 lea rsi, [rcx + rsi*8]
0654BC52 4829ce sub rsi, rcx
0654BC55 48c1ee03 shr rsi, 3
0654BC59 0f1f8000000000 nop dword ptr [rax]
0654BC60 39f2 cmp edx, esi
0654BC62 0f8490fcffff je 0x654b8f8
0654BC68 89f6 mov esi, esi
0654BC6A 833cf100 cmp dword ptr [rcx + rsi*8], 0
0654BC6E 7504 jne 0x654bc74
0654BC70 ffc6 inc esi
0654BC72 ebec jmp 0x654bc60
0654BC74 39d6 cmp esi, edx
0654BC76 0f847cfcffff je 0x654b8f8
0654BC7C e95cffffff jmp 0x654bbdd
0654BC81 4801c1 add rcx, rax
0654BC84 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654BC8C 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654BC93 488908 mov qword ptr [rax], rcx
0654BC96 4883c138 add rcx, 0x38
0654BC9A 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654BCA1 ff8388210100 inc dword ptr [rbx + 0x12188]
0654BCA7 4c8bb318210100 mov r14, qword ptr [rbx + 0x12118]
0654BCAE 418b06 mov eax, dword ptr [r14]
0654BCB1 a90000000c test eax, 0xc000000
0654BCB6 0f8553f9ffff jne 0x654b60f
0654BCBC 8b0566836504 mov eax, dword ptr [rip + 0x4658366]
0654BCC2 418b0e mov ecx, dword ptr [r14]
0654BCC5 0fb6cd movzx ecx, ch
0654BCC8 d1e8 shr eax, 1
0654BCCA 39c1 cmp ecx, eax
0654BCCC 7723 ja 0x654bcf1
0654BCCE 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654BCD4 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654BCDA 31d2 xor edx, edx
0654BCDC 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654BCE2 0f42d0 cmovb edx, eax
0654BCE5 d1e8 shr eax, 1
0654BCE7 01d1 add ecx, edx
0654BCE9 39c1 cmp ecx, eax
0654BCEB 0f861ef9ffff jbe 0x654b60f
0654BCF1 41bc0000000e mov r12d, 0xe000000
0654BCF7 418b06 mov eax, dword ptr [r14]
0654BCFA 4421e0 and eax, r12d
0654BCFD 3d00000002 cmp eax, 0x2000000
0654BD02 0f8592070000 jne 0x654c49a
0654BD08 4889df mov rdi, rbx
0654BD0B be01000000 mov esi, 1
0654BD10 e86bb4cafa call 0x11f7180
0654BD15 e9f5f8ffff jmp 0x654b60f
0654BD1A 4801c1 add rcx, rax
0654BD1D 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654BD25 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654BD2C 488908 mov qword ptr [rax], rcx
0654BD2F 4883c138 add rcx, 0x38
0654BD33 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654BD3A ff8388210100 inc dword ptr [rbx + 0x12188]
0654BD40 4c8bb318210100 mov r14, qword ptr [rbx + 0x12118]
0654BD47 418b06 mov eax, dword ptr [r14]
0654BD4A a90000000c test eax, 0xc000000
0654BD4F 0f8548faffff jne 0x654b79d
0654BD55 8b05cd826504 mov eax, dword ptr [rip + 0x46582cd]
0654BD5B 418b0e mov ecx, dword ptr [r14]
0654BD5E 0fb6cd movzx ecx, ch
0654BD61 d1e8 shr eax, 1
0654BD63 39c1 cmp ecx, eax
0654BD65 7723 ja 0x654bd8a
0654BD67 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654BD6D 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654BD73 31d2 xor edx, edx
0654BD75 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654BD7B 0f42d0 cmovb edx, eax
0654BD7E d1e8 shr eax, 1
0654BD80 01d1 add ecx, edx
0654BD82 39c1 cmp ecx, eax
0654BD84 0f8613faffff jbe 0x654b79d
0654BD8A 41bc0000000e mov r12d, 0xe000000
0654BD90 418b06 mov eax, dword ptr [r14]
0654BD93 4421e0 and eax, r12d
0654BD96 3d00000002 cmp eax, 0x2000000
0654BD9B 0f8506070000 jne 0x654c4a7
0654BDA1 4889df mov rdi, rbx
0654BDA4 be01000000 mov esi, 1
0654BDA9 e8d2b3cafa call 0x11f7180
0654BDAE e9eaf9ffff jmp 0x654b79d
0654BDB3 4801c1 add rcx, rax
0654BDB6 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654BDBE 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654BDC5 488908 mov qword ptr [rax], rcx
0654BDC8 4883c138 add rcx, 0x38
0654BDCC 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654BDD3 ff8388210100 inc dword ptr [rbx + 0x12188]
0654BDD9 488b8318210100 mov rax, qword ptr [rbx + 0x12118]
0654BDE0 488945d0 mov qword ptr [rbp - 0x30], rax
0654BDE4 8b00 mov eax, dword ptr [rax]
0654BDE6 a90000000c test eax, 0xc000000
0654BDEB 0f854fefffff jne 0x654ad40
0654BDF1 488b4dd0 mov rcx, qword ptr [rbp - 0x30]
0654BDF5 8b052d826504 mov eax, dword ptr [rip + 0x465822d]
0654BDFB 8b09 mov ecx, dword ptr [rcx]
0654BDFD d1e8 shr eax, 1
0654BDFF 0fb6cd movzx ecx, ch
0654BE02 39c1 cmp ecx, eax
0654BE04 7723 ja 0x654be29
0654BE06 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654BE0C 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654BE12 31d2 xor edx, edx
0654BE14 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654BE1A 0f42d0 cmovb edx, eax
0654BE1D d1e8 shr eax, 1
0654BE1F 01d1 add ecx, edx
0654BE21 39c1 cmp ecx, eax
0654BE23 0f8617efffff jbe 0x654ad40
0654BE29 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654BE2D b90000000e mov ecx, 0xe000000
0654BE32 8b00 mov eax, dword ptr [rax]
0654BE34 21c8 and eax, ecx
0654BE36 3d00000002 cmp eax, 0x2000000
0654BE3B 0f8573060000 jne 0x654c4b4
0654BE41 4889df mov rdi, rbx
0654BE44 be01000000 mov esi, 1
0654BE49 e832b3cafa call 0x11f7180
0654BE4E e9edeeffff jmp 0x654ad40
0654BE53 4801c1 add rcx, rax
0654BE56 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654BE5E 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654BE65 488908 mov qword ptr [rax], rcx
0654BE68 4883c138 add rcx, 0x38
0654BE6C 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654BE73 ff8388210100 inc dword ptr [rbx + 0x12188]
0654BE79 488b8318210100 mov rax, qword ptr [rbx + 0x12118]
0654BE80 488945d0 mov qword ptr [rbp - 0x30], rax
0654BE84 8b00 mov eax, dword ptr [rax]
0654BE86 a90000000c test eax, 0xc000000
0654BE8B 0f85d9efffff jne 0x654ae6a
0654BE91 488b4dd0 mov rcx, qword ptr [rbp - 0x30]
0654BE95 8b058d816504 mov eax, dword ptr [rip + 0x465818d]
0654BE9B 8b09 mov ecx, dword ptr [rcx]
0654BE9D d1e8 shr eax, 1
0654BE9F 0fb6cd movzx ecx, ch
0654BEA2 39c1 cmp ecx, eax
0654BEA4 7723 ja 0x654bec9
0654BEA6 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654BEAC 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654BEB2 31d2 xor edx, edx
0654BEB4 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654BEBA 0f42d0 cmovb edx, eax
0654BEBD d1e8 shr eax, 1
0654BEBF 01d1 add ecx, edx
0654BEC1 39c1 cmp ecx, eax
0654BEC3 0f86a1efffff jbe 0x654ae6a
0654BEC9 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654BECD b90000000e mov ecx, 0xe000000
0654BED2 8b00 mov eax, dword ptr [rax]
0654BED4 21c8 and eax, ecx
0654BED6 3d00000002 cmp eax, 0x2000000
0654BEDB 0f85ec050000 jne 0x654c4cd
0654BEE1 4889df mov rdi, rbx
0654BEE4 be01000000 mov esi, 1
0654BEE9 e892b2cafa call 0x11f7180
0654BEEE e977efffff jmp 0x654ae6a
0654BEF3 4801c1 add rcx, rax
0654BEF6 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654BEFE 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654BF05 488908 mov qword ptr [rax], rcx
0654BF08 4883c138 add rcx, 0x38
0654BF0C 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654BF13 ff8388210100 inc dword ptr [rbx + 0x12188]
0654BF19 488b8318210100 mov rax, qword ptr [rbx + 0x12118]
0654BF20 488945d0 mov qword ptr [rbp - 0x30], rax
0654BF24 8b00 mov eax, dword ptr [rax]
0654BF26 a90000000c test eax, 0xc000000
0654BF2B 0f8561f0ffff jne 0x654af92
0654BF31 488b4dd0 mov rcx, qword ptr [rbp - 0x30]
0654BF35 8b05ed806504 mov eax, dword ptr [rip + 0x46580ed]
0654BF3B 8b09 mov ecx, dword ptr [rcx]
0654BF3D d1e8 shr eax, 1
0654BF3F 0fb6cd movzx ecx, ch
0654BF42 39c1 cmp ecx, eax
0654BF44 7723 ja 0x654bf69
0654BF46 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654BF4C 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654BF52 31d2 xor edx, edx
0654BF54 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654BF5A 0f42d0 cmovb edx, eax
0654BF5D d1e8 shr eax, 1
0654BF5F 01d1 add ecx, edx
0654BF61 39c1 cmp ecx, eax
0654BF63 0f8629f0ffff jbe 0x654af92
0654BF69 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654BF6D b90000000e mov ecx, 0xe000000
0654BF72 8b00 mov eax, dword ptr [rax]
0654BF74 21c8 and eax, ecx
0654BF76 3d00000002 cmp eax, 0x2000000
0654BF7B 0f8565050000 jne 0x654c4e6
0654BF81 4889df mov rdi, rbx
0654BF84 be01000000 mov esi, 1
0654BF89 e8f2b1cafa call 0x11f7180
0654BF8E e9ffefffff jmp 0x654af92
0654BF93 4801c1 add rcx, rax
0654BF96 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654BF9E 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654BFA5 488908 mov qword ptr [rax], rcx
0654BFA8 4883c138 add rcx, 0x38
0654BFAC 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654BFB3 ff8388210100 inc dword ptr [rbx + 0x12188]
0654BFB9 488b8318210100 mov rax, qword ptr [rbx + 0x12118]
0654BFC0 488945d0 mov qword ptr [rbp - 0x30], rax
0654BFC4 8b00 mov eax, dword ptr [rax]
0654BFC6 a90000000c test eax, 0xc000000
0654BFCB 0f85e8f0ffff jne 0x654b0b9
0654BFD1 488b4dd0 mov rcx, qword ptr [rbp - 0x30]
0654BFD5 8b054d806504 mov eax, dword ptr [rip + 0x465804d]
0654BFDB 8b09 mov ecx, dword ptr [rcx]
0654BFDD d1e8 shr eax, 1
0654BFDF 0fb6cd movzx ecx, ch
0654BFE2 39c1 cmp ecx, eax
0654BFE4 7723 ja 0x654c009
0654BFE6 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654BFEC 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654BFF2 31d2 xor edx, edx
0654BFF4 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654BFFA 0f42d0 cmovb edx, eax
0654BFFD d1e8 shr eax, 1
0654BFFF 01d1 add ecx, edx
0654C001 39c1 cmp ecx, eax
0654C003 0f86b0f0ffff jbe 0x654b0b9
0654C009 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654C00D b90000000e mov ecx, 0xe000000
0654C012 8b00 mov eax, dword ptr [rax]
0654C014 21c8 and eax, ecx
0654C016 3d00000002 cmp eax, 0x2000000
0654C01B 0f85de040000 jne 0x654c4ff
0654C021 4889df mov rdi, rbx
0654C024 be01000000 mov esi, 1
0654C029 e852b1cafa call 0x11f7180
0654C02E e986f0ffff jmp 0x654b0b9
0654C033 4801c1 add rcx, rax
0654C036 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654C03E 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654C045 488908 mov qword ptr [rax], rcx
0654C048 4883c138 add rcx, 0x38
0654C04C 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654C053 ff8388210100 inc dword ptr [rbx + 0x12188]
0654C059 488b8318210100 mov rax, qword ptr [rbx + 0x12118]
0654C060 488945d0 mov qword ptr [rbp - 0x30], rax
0654C064 8b00 mov eax, dword ptr [rax]
0654C066 a90000000c test eax, 0xc000000
0654C06B 0f8572f1ffff jne 0x654b1e3
0654C071 488b4dd0 mov rcx, qword ptr [rbp - 0x30]
0654C075 8b05ad7f6504 mov eax, dword ptr [rip + 0x4657fad]
0654C07B 8b09 mov ecx, dword ptr [rcx]
0654C07D d1e8 shr eax, 1
0654C07F 0fb6cd movzx ecx, ch
0654C082 39c1 cmp ecx, eax
0654C084 7723 ja 0x654c0a9
0654C086 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654C08C 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654C092 31d2 xor edx, edx
0654C094 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654C09A 0f42d0 cmovb edx, eax
0654C09D d1e8 shr eax, 1
0654C09F 01d1 add ecx, edx
0654C0A1 39c1 cmp ecx, eax
0654C0A3 0f863af1ffff jbe 0x654b1e3
0654C0A9 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654C0AD b90000000e mov ecx, 0xe000000
0654C0B2 8b00 mov eax, dword ptr [rax]
0654C0B4 21c8 and eax, ecx
0654C0B6 3d00000002 cmp eax, 0x2000000
0654C0BB 0f8557040000 jne 0x654c518
0654C0C1 4889df mov rdi, rbx
0654C0C4 be01000000 mov esi, 1
0654C0C9 e8b2b0cafa call 0x11f7180
0654C0CE e910f1ffff jmp 0x654b1e3
0654C0D3 4801c1 add rcx, rax
0654C0D6 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654C0DE 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654C0E5 488908 mov qword ptr [rax], rcx
0654C0E8 4883c138 add rcx, 0x38
0654C0EC 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654C0F3 ff8388210100 inc dword ptr [rbx + 0x12188]
0654C0F9 488b8318210100 mov rax, qword ptr [rbx + 0x12118]
0654C100 488945d0 mov qword ptr [rbp - 0x30], rax
0654C104 8b00 mov eax, dword ptr [rax]
0654C106 a90000000c test eax, 0xc000000
0654C10B 0f85fef1ffff jne 0x654b30f
0654C111 488b4dd0 mov rcx, qword ptr [rbp - 0x30]
0654C115 8b050d7f6504 mov eax, dword ptr [rip + 0x4657f0d]
0654C11B 8b09 mov ecx, dword ptr [rcx]
0654C11D d1e8 shr eax, 1
0654C11F 0fb6cd movzx ecx, ch
0654C122 39c1 cmp ecx, eax
0654C124 7723 ja 0x654c149
0654C126 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654C12C 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654C132 31d2 xor edx, edx
0654C134 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654C13A 0f42d0 cmovb edx, eax
0654C13D d1e8 shr eax, 1
0654C13F 01d1 add ecx, edx
0654C141 39c1 cmp ecx, eax
0654C143 0f86c6f1ffff jbe 0x654b30f
0654C149 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654C14D b90000000e mov ecx, 0xe000000
0654C152 8b00 mov eax, dword ptr [rax]
0654C154 21c8 and eax, ecx
0654C156 3d00000002 cmp eax, 0x2000000
0654C15B 0f85d0030000 jne 0x654c531
0654C161 4889df mov rdi, rbx
0654C164 be01000000 mov esi, 1
0654C169 e812b0cafa call 0x11f7180
0654C16E e99cf1ffff jmp 0x654b30f
0654C173 4801c1 add rcx, rax
0654C176 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654C17E 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654C185 488908 mov qword ptr [rax], rcx
0654C188 4883c138 add rcx, 0x38
0654C18C 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654C193 ff8388210100 inc dword ptr [rbx + 0x12188]
0654C199 488b8318210100 mov rax, qword ptr [rbx + 0x12118]
0654C1A0 488945d0 mov qword ptr [rbp - 0x30], rax
0654C1A4 8b00 mov eax, dword ptr [rax]
0654C1A6 a90000000c test eax, 0xc000000
0654C1AB 0f85c7f2ffff jne 0x654b478
0654C1B1 488b4dd0 mov rcx, qword ptr [rbp - 0x30]
0654C1B5 8b056d7e6504 mov eax, dword ptr [rip + 0x4657e6d]
0654C1BB 8b09 mov ecx, dword ptr [rcx]
0654C1BD d1e8 shr eax, 1
0654C1BF 0fb6cd movzx ecx, ch
0654C1C2 39c1 cmp ecx, eax
0654C1C4 7723 ja 0x654c1e9
0654C1C6 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654C1CC 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654C1D2 31d2 xor edx, edx
0654C1D4 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654C1DA 0f42d0 cmovb edx, eax
0654C1DD d1e8 shr eax, 1
0654C1DF 01d1 add ecx, edx
0654C1E1 39c1 cmp ecx, eax
0654C1E3 0f868ff2ffff jbe 0x654b478
0654C1E9 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654C1ED b90000000e mov ecx, 0xe000000
0654C1F2 8b00 mov eax, dword ptr [rax]
0654C1F4 21c8 and eax, ecx
0654C1F6 3d00000002 cmp eax, 0x2000000
0654C1FB 0f8549030000 jne 0x654c54a
0654C201 4889df mov rdi, rbx
0654C204 be01000000 mov esi, 1
0654C209 e872afcafa call 0x11f7180
0654C20E e965f2ffff jmp 0x654b478
0654C213 4801c1 add rcx, rax
0654C216 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654C21E 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654C225 488908 mov qword ptr [rax], rcx
0654C228 4883c138 add rcx, 0x38
0654C22C 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654C233 ff8388210100 inc dword ptr [rbx + 0x12188]
0654C239 488b8318210100 mov rax, qword ptr [rbx + 0x12118]
0654C240 488945c8 mov qword ptr [rbp - 0x38], rax
0654C244 8b00 mov eax, dword ptr [rax]
0654C246 a90000000c test eax, 0xc000000
0654C24B 0f8561f8ffff jne 0x654bab2
0654C251 488b4dc8 mov rcx, qword ptr [rbp - 0x38]
0654C255 8b05cd7d6504 mov eax, dword ptr [rip + 0x4657dcd]
0654C25B 8b09 mov ecx, dword ptr [rcx]
0654C25D d1e8 shr eax, 1
0654C25F 0fb6cd movzx ecx, ch
0654C262 39c1 cmp ecx, eax
0654C264 7723 ja 0x654c289
0654C266 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654C26C 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654C272 31d2 xor edx, edx
0654C274 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654C27A 0f42d0 cmovb edx, eax
0654C27D d1e8 shr eax, 1
0654C27F 01d1 add ecx, edx
0654C281 39c1 cmp ecx, eax
0654C283 0f8629f8ffff jbe 0x654bab2
0654C289 488b45c8 mov rax, qword ptr [rbp - 0x38]
0654C28D b90000000e mov ecx, 0xe000000
0654C292 8b00 mov eax, dword ptr [rax]
0654C294 21c8 and eax, ecx
0654C296 3d00000002 cmp eax, 0x2000000
0654C29B 0f85c2020000 jne 0x654c563
0654C2A1 4889df mov rdi, rbx
0654C2A4 be01000000 mov esi, 1
0654C2A9 e8d2aecafa call 0x11f7180
0654C2AE e9fff7ffff jmp 0x654bab2
0654C2B3 4801c1 add rcx, rax
0654C2B6 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654C2BE 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654C2C5 488908 mov qword ptr [rax], rcx
0654C2C8 4883c138 add rcx, 0x38
0654C2CC 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654C2D3 ff8388210100 inc dword ptr [rbx + 0x12188]
0654C2D9 4c8bb318210100 mov r14, qword ptr [rbx + 0x12118]
0654C2E0 418b06 mov eax, dword ptr [r14]
0654C2E3 a90000000c test eax, 0xc000000
0654C2E8 0f85b2f6ffff jne 0x654b9a0
0654C2EE 8b05347d6504 mov eax, dword ptr [rip + 0x4657d34]
0654C2F4 418b0e mov ecx, dword ptr [r14]
0654C2F7 0fb6cd movzx ecx, ch
0654C2FA d1e8 shr eax, 1
0654C2FC 39c1 cmp ecx, eax
0654C2FE 7723 ja 0x654c323
0654C300 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654C306 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654C30C 31d2 xor edx, edx
0654C30E 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654C314 0f42d0 cmovb edx, eax
0654C317 d1e8 shr eax, 1
0654C319 01d1 add ecx, edx
0654C31B 39c1 cmp ecx, eax
0654C31D 0f867df6ffff jbe 0x654b9a0
0654C323 41bc0000000e mov r12d, 0xe000000
0654C329 418b06 mov eax, dword ptr [r14]
0654C32C 4421e0 and eax, r12d
0654C32F 3d00000002 cmp eax, 0x2000000
0654C334 0f8542020000 jne 0x654c57c
0654C33A 4889df mov rdi, rbx
0654C33D be01000000 mov esi, 1
0654C342 e839aecafa call 0x11f7180
0654C347 e954f6ffff jmp 0x654b9a0
0654C34C e8af3cabf9 call 0
0654C351 e9b5e8ffff jmp 0x654ac0b
0654C356 e8a53cabf9 call 0
0654C35B e9cae8ffff jmp 0x654ac2a
0654C360 e89b3cabf9 call 0
0654C365 64488b042500000000 mov rax, qword ptr fs:[0]
0654C36E 418b4e18 mov ecx, dword ptr [r14 + 0x18]
0654C372 f68010ffffff06 test byte ptr [rax - 0xf0], 6
0654C379 7458 je 0x654c3d3
0654C37B 488b0546902708 mov rax, qword ptr [rip + 0x8279046]
0654C382 eb56 jmp 0x654c3da
0654C384 e8773cabf9 call 0
0654C389 64488b042500000000 mov rax, qword ptr fs:[0]
0654C392 418b4e18 mov ecx, dword ptr [r14 + 0x18]
0654C396 f68010ffffff06 test byte ptr [rax - 0xf0], 6
0654C39D 7474 je 0x654c413
0654C39F 488b0522902708 mov rax, qword ptr [rip + 0x8279022]
0654C3A6 eb72 jmp 0x654c41a
0654C3A8 e8533cabf9 call 0
0654C3AD 64488b042500000000 mov rax, qword ptr fs:[0]
0654C3B6 418b4e18 mov ecx, dword ptr [r14 + 0x18]
0654C3BA f68010ffffff06 test byte ptr [rax - 0xf0], 6
0654C3C1 0f848c000000 je 0x654c453
0654C3C7 488b05fa8f2708 mov rax, qword ptr [rip + 0x8278ffa]
0654C3CE e987000000 jmp 0x654c45a
0654C3D3 488d05e28f2708 lea rax, [rip + 0x8278fe2]
0654C3DA 8b00 mov eax, dword ptr [rax]
0654C3DC 83e102 and ecx, 2
0654C3DF 41f6c401 test r12b, 1
0654C3E3 0f849ff1ffff je 0x654b588
0654C3E9 498b5620 mov rdx, qword ptr [r14 + 0x20]
0654C3ED bf02000000 mov edi, 2
0654C3F2 4889d6 mov rsi, rdx
0654C3F5 48c1ee20 shr rsi, 0x20
0654C3F9 83f901 cmp ecx, 1
0654C3FC 83df00 sbb edi, 0
0654C3FF 4531c0 xor r8d, r8d
0654C402 39c6 cmp esi, eax
0654C404 440f47c7 cmova r8d, edi
0654C408 4101d0 add r8d, edx
0654C40B 4489c0 mov eax, r8d
0654C40E e975f1ffff jmp 0x654b588
0654C413 488d05a28f2708 lea rax, [rip + 0x8278fa2]
0654C41A 8b00 mov eax, dword ptr [rax]
0654C41C 83e102 and ecx, 2
0654C41F 41f6c401 test r12b, 1
0654C423 0f84e0f2ffff je 0x654b709
0654C429 498b5620 mov rdx, qword ptr [r14 + 0x20]
0654C42D bf02000000 mov edi, 2
0654C432 4889d6 mov rsi, rdx
0654C435 48c1ee20 shr rsi, 0x20
0654C439 83f901 cmp ecx, 1
0654C43C 83df00 sbb edi, 0
0654C43F 4531c0 xor r8d, r8d
0654C442 39c6 cmp esi, eax
0654C444 440f47c7 cmova r8d, edi
0654C448 4101d0 add r8d, edx
0654C44B 4489c0 mov eax, r8d
0654C44E e9b6f2ffff jmp 0x654b709
0654C453 488d05628f2708 lea rax, [rip + 0x8278f62]
0654C45A 8b00 mov eax, dword ptr [rax]
0654C45C 83e102 and ecx, 2
0654C45F 41f6c401 test r12b, 1
0654C463 0f84b0f4ffff je 0x654b919
0654C469 498b5620 mov rdx, qword ptr [r14 + 0x20]
0654C46D bf02000000 mov edi, 2
0654C472 4889d6 mov rsi, rdx
0654C475 48c1ee20 shr rsi, 0x20
0654C479 83f901 cmp ecx, 1
0654C47C 83df00 sbb edi, 0
0654C47F 4531c0 xor r8d, r8d
0654C482 39c6 cmp esi, eax
0654C484 440f47c7 cmova r8d, edi
0654C488 4101d0 add r8d, edx
0654C48B 4489c0 mov eax, r8d
0654C48E e986f4ffff jmp 0x654b919
0654C493 ffc6 inc esi
0654C495 e927f7ffff jmp 0x654bbc1
0654C49A 4c89f7 mov rdi, r14
0654C49D e8ce93dcfa call 0x1315870
0654C4A2 e950f8ffff jmp 0x654bcf7
0654C4A7 4c89f7 mov rdi, r14
0654C4AA e8c193dcfa call 0x1315870
0654C4AF e9dcf8ffff jmp 0x654bd90
0654C4B4 488b7dd0 mov rdi, qword ptr [rbp - 0x30]
0654C4B8 e8b393dcfa call 0x1315870
0654C4BD 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654C4C1 b90000000e mov ecx, 0xe000000
0654C4C6 8b00 mov eax, dword ptr [rax]
0654C4C8 e967f9ffff jmp 0x654be34
0654C4CD 488b7dd0 mov rdi, qword ptr [rbp - 0x30]
0654C4D1 e89a93dcfa call 0x1315870
0654C4D6 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654C4DA b90000000e mov ecx, 0xe000000
0654C4DF 8b00 mov eax, dword ptr [rax]
0654C4E1 e9eef9ffff jmp 0x654bed4
0654C4E6 488b7dd0 mov rdi, qword ptr [rbp - 0x30]
0654C4EA e88193dcfa call 0x1315870
0654C4EF 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654C4F3 b90000000e mov ecx, 0xe000000
0654C4F8 8b00 mov eax, dword ptr [rax]
0654C4FA e975faffff jmp 0x654bf74
0654C4FF 488b7dd0 mov rdi, qword ptr [rbp - 0x30]
0654C503 e86893dcfa call 0x1315870
0654C508 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654C50C b90000000e mov ecx, 0xe000000
0654C511 8b00 mov eax, dword ptr [rax]
0654C513 e9fcfaffff jmp 0x654c014
0654C518 488b7dd0 mov rdi, qword ptr [rbp - 0x30]
0654C51C e84f93dcfa call 0x1315870
0654C521 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654C525 b90000000e mov ecx, 0xe000000
0654C52A 8b00 mov eax, dword ptr [rax]
0654C52C e983fbffff jmp 0x654c0b4
0654C531 488b7dd0 mov rdi, qword ptr [rbp - 0x30]
0654C535 e83693dcfa call 0x1315870
0654C53A 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654C53E b90000000e mov ecx, 0xe000000
0654C543 8b00 mov eax, dword ptr [rax]
0654C545 e90afcffff jmp 0x654c154
0654C54A 488b7dd0 mov rdi, qword ptr [rbp - 0x30]
0654C54E e81d93dcfa call 0x1315870
0654C553 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654C557 b90000000e mov ecx, 0xe000000
0654C55C 8b00 mov eax, dword ptr [rax]
0654C55E e991fcffff jmp 0x654c1f4
0654C563 488b7dc8 mov rdi, qword ptr [rbp - 0x38]
0654C567 e80493dcfa call 0x1315870
0654C56C 488b45c8 mov rax, qword ptr [rbp - 0x38]
0654C570 b90000000e mov ecx, 0xe000000
0654C575 8b00 mov eax, dword ptr [rax]
0654C577 e918fdffff jmp 0x654c294
0654C57C 4c89f7 mov rdi, r14
0654C57F e8ec92dcfa call 0x1315870
0654C584 e9a0fdffff jmp 0x654c329
