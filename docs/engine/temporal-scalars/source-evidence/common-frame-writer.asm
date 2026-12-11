0131FD30 55 push rbp
0131FD31 4889e5 mov rbp, rsp
0131FD34 4157 push r15
0131FD36 4156 push r14
0131FD38 4155 push r13
0131FD3A 4154 push r12
0131FD3C 53 push rbx
0131FD3D 4883e4e0 and rsp, 0xffffffffffffffe0
0131FD41 4881ec00060000 sub rsp, 0x600
0131FD48 488b0559a20c09 mov rax, qword ptr [rip + 0x90ca259]
0131FD4F 48833d699f0c0900 cmp qword ptr [rip + 0x90c9f69], 0
0131FD57 c5f857c0 vxorps xmm0, xmm0, xmm0
0131FD5B 488b00 mov rax, qword ptr [rax]
0131FD5E 48898424e0050000 mov qword ptr [rsp + 0x5e0], rax
0131FD66 c5f81184246c050000 vmovups xmmword ptr [rsp + 0x56c], xmm0
0131FD6F c5f811842460050000 vmovups xmmword ptr [rsp + 0x560], xmm0
0131FD78 c5f811842480050000 vmovups xmmword ptr [rsp + 0x580], xmm0
0131FD81 c5f81184248c050000 vmovups xmmword ptr [rsp + 0x58c], xmm0
0131FD8A c684249c05000001 mov byte ptr [rsp + 0x59c], 1
0131FD92 488b1de76bd10a mov rbx, qword ptr [rip + 0xad16be7]
0131FD99 0f851b6e0000 jne 0x1326bba
0131FD9F 488db42460050000 lea rsi, [rsp + 0x560]
0131FDA7 4889df mov rdi, rbx
0131FDAA e851e80100 call 0x133e600
0131FDAF 84c0 test al, al
0131FDB1 741f je 0x131fdd2
0131FDB3 488b03 mov rax, qword ptr [rbx]
0131FDB6 0fb7480c movzx ecx, word ptr [rax + 0xc]
0131FDBA 81e1ff0f0000 and ecx, 0xfff
0131FDC0 0faf4808 imul ecx, dword ptr [rax + 8]
0131FDC4 898c246c050000 mov dword ptr [rsp + 0x56c], ecx
0131FDCB 898c2468050000 mov dword ptr [rsp + 0x568], ecx
0131FDD2 48833dbe9e0c0900 cmp qword ptr [rip + 0x90c9ebe], 0
0131FDDA 488b842460050000 mov rax, qword ptr [rsp + 0x560]
0131FDE2 c605d76bd10a01 mov byte ptr [rip + 0xad16bd7], 1
0131FDE9 488905886bd10a mov qword ptr [rip + 0xad16b88], rax
0131FDF0 0f85ce6d0000 jne 0x1326bc4
0131FDF6 64488b042500000000 mov rax, qword ptr fs:[0]
0131FDFF 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
0131FE05 a806 test al, 6
0131FE07 7509 jne 0x131fe12
0131FE09 b958000000 mov ecx, 0x58
0131FE0E a820 test al, 0x20
0131FE10 7405 je 0x131fe17
0131FE12 b95c000000 mov ecx, 0x5c
0131FE17 4c8d3d7271390d lea r15, [rip + 0xd397172]
0131FE1E 488d1d7b590d0a lea rbx, [rip + 0xa0d597b]
0131FE25 48ba0000000000010000 movabs rdx, 0x10000000000
0131FE2F 4a630439 movsxd rax, dword ptr [rcx + r15]
0131FE33 48b91000000010000000 movabs rcx, 0x1000000010
0131FE3D 486bc064 imul rax, rax, 0x64
0131FE41 4801c3 add rbx, rax
0131FE44 803d756bd10a01 cmp byte ptr [rip + 0xad16b75], 1
0131FE4B 0f85b7000000 jne 0x131ff08
0131FE51 48833d1f6bd10a00 cmp qword ptr [rip + 0xad16b1f], 0
0131FE59 0f84a9000000 je 0x131ff08
0131FE5F 48833d599e0c0900 cmp qword ptr [rip + 0x90c9e59], 0
0131FE67 0f858b6d0000 jne 0x1326bf8
0131FE6D 64488b042500000000 mov rax, qword ptr fs:[0]
0131FE76 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0131FE7D 4885c0 test rax, rax
0131FE80 7404 je 0x131fe86
0131FE82 48095020 or qword ptr [rax + 0x20], rdx
0131FE86 48833dda9e0c0900 cmp qword ptr [rip + 0x90c9eda], 0
0131FE8E 0f85c26d0000 jne 0x1326c56
0131FE94 64488b042500000000 mov rax, qword ptr fs:[0]
0131FE9D 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0131FEA4 4885c0 test rax, rax
0131FEA7 0f85f86d0000 jne 0x1326ca5
0131FEAD 48833d1b9e0c0900 cmp qword ptr [rip + 0x90c9e1b], 0
0131FEB5 0f85f36d0000 jne 0x1326cae
0131FEBB 64488b042500000000 mov rax, qword ptr fs:[0]
0131FEC4 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0131FECB 0f84f16d0000 je 0x1326cc2
0131FED1 c4e27d1805a2bd9508 vbroadcastss ymm0, dword ptr [rip + 0x895bda2]
0131FEDA c5fc560d1e6bd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad16b1e]
0131FEE2 c5fc110d166bd10a vmovups ymmword ptr [rip + 0xad16b16], ymm1
0131FEEA c5f856052e6bd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad16b2e]
0131FEF2 c5f81105266bd10a vmovups xmmword ptr [rip + 0xad16b26], xmm0
0131FEFA 48090d2f6bd10a or qword ptr [rip + 0xad16b2f], rcx
0131FF01 800d306bd10a10 or byte ptr [rip + 0xad16b30], 0x10
0131FF08 488b05696ad10a mov rax, qword ptr [rip + 0xad16a69]
0131FF0F 8b4b60 mov ecx, dword ptr [rbx + 0x60]
0131FF12 89882c010000 mov dword ptr [rax + 0x12c], ecx
0131FF18 488d0d91b7a000 lea rcx, [rip + 0xa0b791]
0131FF1F c5fc1003 vmovups ymm0, ymmword ptr [rbx]
0131FF23 c5fc104b20 vmovups ymm1, ymmword ptr [rbx + 0x20]
0131FF28 c5fc105340 vmovups ymm2, ymmword ptr [rbx + 0x40]
0131FF2D c5fc11900c010000 vmovups ymmword ptr [rax + 0x10c], ymm2
0131FF35 c5fc1188ec000000 vmovups ymmword ptr [rax + 0xec], ymm1
0131FF3D c5fc1180cc000000 vmovups ymmword ptr [rax + 0xcc], ymm0
0131FF45 488b05c4f5440d mov rax, qword ptr [rip + 0xd44f5c4]
0131FF4C 4c8b7008 mov r14, qword ptr [rax + 8]
0131FF50 498b06 mov rax, qword ptr [r14]
0131FF53 488b4050 mov rax, qword ptr [rax + 0x50]
0131FF57 4839c8 cmp rax, rcx
0131FF5A 0f85456e0000 jne 0x1326da5
0131FF60 458ba6800c0000 mov r12d, dword ptr [r14 + 0xc80]
0131FF67 4981c608080000 add r14, 0x808
0131FF6E 418bb650050000 mov esi, dword ptr [r14 + 0x550]
0131FF75 458b8608060000 mov r8d, dword ptr [r14 + 0x608]
0131FF7C 458b8e0c060000 mov r9d, dword ptr [r14 + 0x60c]
0131FF83 b901000000 mov ecx, 1
0131FF88 4c8d2d8928b808 lea r13, [rip + 0x8b82889]
0131FF8F bf01000000 mov edi, 1
0131FF94 ffce dec esi
0131FF96 83fe0e cmp esi, 0xe
0131FF99 7711 ja 0x131ffac
0131FF9B 89f0 mov eax, esi
0131FF9D 488d15b028b808 lea rdx, [rip + 0x8b828b0]
0131FFA4 418b4c8500 mov ecx, dword ptr [r13 + rax*4]
0131FFA9 8b3c82 mov edi, dword ptr [rdx + rax*4]
0131FFAC 89c8 mov eax, ecx
0131FFAE 410fafc9 imul ecx, r9d
0131FFB2 410fafc0 imul eax, r8d
0131FFB6 99 cdq
0131FFB7 f7ff idiv edi
0131FFB9 89c3 mov ebx, eax
0131FFBB 89842458050000 mov dword ptr [rsp + 0x558], eax
0131FFC2 89c8 mov eax, ecx
0131FFC4 99 cdq
0131FFC5 f7ff idiv edi
0131FFC7 48833da96f390d00 cmp qword ptr [rip + 0xd396fa9], 0
0131FFCF 89842454050000 mov dword ptr [rsp + 0x554], eax
0131FFD6 7442 je 0x132001a
0131FFD8 488d9c2458050000 lea rbx, [rsp + 0x558]
0131FFE0 488db42454050000 lea rsi, [rsp + 0x554]
0131FFE8 488d9424a0050000 lea rdx, [rsp + 0x5a0]
0131FFF0 488d8c245c050000 lea rcx, [rsp + 0x55c]
0131FFF8 4889df mov rdi, rbx
0131FFFB ff154f210b0a call qword ptr [rip + 0xa0b214f]
01320001 418bb650050000 mov esi, dword ptr [r14 + 0x550]
01320008 8b1b mov ebx, dword ptr [rbx]
0132000A 458b8608060000 mov r8d, dword ptr [r14 + 0x608]
01320011 458b8e0c060000 mov r9d, dword ptr [r14 + 0x60c]
01320018 ffce dec esi
0132001A b901000000 mov ecx, 1
0132001F bf01000000 mov edi, 1
01320024 83fe0e cmp esi, 0xe
01320027 7711 ja 0x132003a
01320029 89f0 mov eax, esi
0132002B 488d152228b808 lea rdx, [rip + 0x8b82822]
01320032 418b4c8500 mov ecx, dword ptr [r13 + rax*4]
01320037 8b3c82 mov edi, dword ptr [rdx + rax*4]
0132003A 89c8 mov eax, ecx
0132003C 410fafc9 imul ecx, r9d
01320040 410fafc0 imul eax, r8d
01320044 99 cdq
01320045 f7ff idiv edi
01320047 89842458050000 mov dword ptr [rsp + 0x558], eax
0132004E 89c8 mov eax, ecx
01320050 99 cdq
01320051 f7ff idiv edi
01320053 48833d1d6f390d00 cmp qword ptr [rip + 0xd396f1d], 0
0132005B 89842454050000 mov dword ptr [rsp + 0x554], eax
01320062 742c je 0x1320090
01320064 4c8db42454050000 lea r14, [rsp + 0x554]
0132006C 488dbc2458050000 lea rdi, [rsp + 0x558]
01320074 488d9424a0050000 lea rdx, [rsp + 0x5a0]
0132007C 488d8c245c050000 lea rcx, [rsp + 0x55c]
01320084 4c89f6 mov rsi, r14
01320087 ff15c3200b0a call qword ptr [rip + 0xa0b20c3]
0132008D 418b06 mov eax, dword ptr [r14]
01320090 4183fc03 cmp r12d, 3
01320094 b903000000 mov ecx, 3
01320099 4c8d3510efaf08 lea r14, [rip + 0x8afef10]
013200A0 c46379210de6ad470c1d vinsertps xmm9, xmm0, dword ptr [rip + 0xc47ade6], 0x1d
013200AA c57a100572c05f09 vmovss xmm8, dword ptr [rip + 0x95fc072]
013200B2 c5fa103d4ebfbe0a vmovss xmm7, dword ptr [rip + 0xabebf4e]
013200BA c5fa10254abfbe0a vmovss xmm4, dword ptr [rip + 0xabebf4a]
013200C2 49b90000000000010000 movabs r9, 0x10000000000
013200CC 49ba1000000010000000 movabs r10, 0x1000000010
013200D6 410f4ccc cmovl ecx, r12d
013200DA 89ca mov edx, ecx
013200DC c1fa1f sar edx, 0x1f
013200DF c4e268f2c9 andn ecx, edx, ecx
013200E4 488d14c9 lea rdx, [rcx + rcx*8]
013200E8 488d1452 lea rdx, [rdx + rdx*2]
013200EC c578290c24 vmovaps xmmword ptr [rsp], xmm9
013200F1 4801ca add rdx, rcx
013200F4 c4c279183416 vbroadcastss xmm6, dword ptr [r14 + rdx]
013200FA 488b150ff4440d mov rdx, qword ptr [rip + 0xd44f40f]
01320101 488b7a08 mov rdi, qword ptr [rdx + 8]
01320105 488b0f mov rcx, qword ptr [rdi]
01320108 488b5150 mov rdx, qword ptr [rcx + 0x50]
0132010C 488d0d9db5a000 lea rcx, [rip + 0xa0b59d]
01320113 4839ca cmp rdx, rcx
01320116 0f85c46c0000 jne 0x1326de0
0132011C 488d8f08080000 lea rcx, [rdi + 0x808]
01320123 8b8978040000 mov ecx, dword ptr [rcx + 0x478]
01320129 be03000000 mov esi, 3
0132012E 83f903 cmp ecx, 3
01320131 0f4cf1 cmovl esi, ecx
01320134 89f1 mov ecx, esi
01320136 c1f91f sar ecx, 0x1f
01320139 c4e270f2ce andn ecx, ecx, esi
0132013E 488d34c9 lea rsi, [rcx + rcx*8]
01320142 488d3476 lea rsi, [rsi + rsi*2]
01320146 4801ce add rsi, rcx
01320149 488d0d60b5a000 lea rcx, [rip + 0xa0b560]
01320150 458b643610 mov r12d, dword ptr [r14 + rsi + 0x10]
01320155 4839ca cmp rdx, rcx
01320158 0f85fa6c0000 jne 0x1326e58
0132015E 4881c708080000 add rdi, 0x808
01320165 8b8f78040000 mov ecx, dword ptr [rdi + 0x478]
0132016B ba03000000 mov edx, 3
01320170 83f903 cmp ecx, 3
01320173 0f4cd1 cmovl edx, ecx
01320176 89d1 mov ecx, edx
01320178 c1f91f sar ecx, 0x1f
0132017B c4e270f2ca andn ecx, ecx, edx
01320180 488d14c9 lea rdx, [rcx + rcx*8]
01320184 488d1452 lea rdx, [rdx + rdx*2]
01320188 4801ca add rdx, rcx
0132018B 48833d059b0c0900 cmp qword ptr [rip + 0x90c9b05], 0
01320193 458b6c1614 mov r13d, dword ptr [r14 + rdx + 0x14]
01320198 0f85206d0000 jne 0x1326ebe
0132019E 64488b0c2500000000 mov rcx, qword ptr fs:[0]
013201A7 8b8910ffffff mov ecx, dword ptr [rcx - 0xf0]
013201AD f6c106 test cl, 6
013201B0 750a jne 0x13201bc
013201B2 ba58000000 mov edx, 0x58
013201B7 f6c120 test cl, 0x20
013201BA 7405 je 0x13201c1
013201BC ba5c000000 mov edx, 0x5c
013201C1 4a630c3a movsxd rcx, dword ptr [rdx + r15]
013201C5 4c8d3514c1be0a lea r14, [rip + 0xabec114]
013201CC 488d0c49 lea rcx, [rcx + rcx*2]
013201D0 48c1e107 shl rcx, 7
013201D4 48833dbc9a0c0900 cmp qword ptr [rip + 0x90c9abc], 0
013201DC c42178101c31 vmovups xmm11, xmmword ptr [rcx + r14]
013201E2 c4217a10543108 vmovss xmm10, dword ptr [rcx + r14 + 8]
013201E9 c57a11542420 vmovss dword ptr [rsp + 0x20], xmm10
013201EF c578295c2460 vmovaps xmmword ptr [rsp + 0x60], xmm11
013201F5 0f858b6d0000 jne 0x1326f86
013201FB 64488b0c2500000000 mov rcx, qword ptr fs:[0]
01320204 8b8910ffffff mov ecx, dword ptr [rcx - 0xf0]
0132020A f6c106 test cl, 6
0132020D 750a jne 0x1320219
0132020F ba58000000 mov edx, 0x58
01320214 f6c120 test cl, 0x20
01320217 7405 je 0x132021e
01320219 ba5c000000 mov edx, 0x5c
0132021E 4a630c3a movsxd rcx, dword ptr [rdx + r15]
01320222 c578102526c4be0a vmovups xmm12, xmmword ptr [rip + 0xabec426]
0132022A 488d0c49 lea rcx, [rcx + rcx*2]
0132022E 48c1e107 shl rcx, 7
01320232 48833d5e9a0c0900 cmp qword ptr [rip + 0x90c9a5e], 0
0132023A c4a17810443110 vmovups xmm0, xmmword ptr [rcx + r14 + 0x10]
01320241 c4e37d1805f5c3be0a01 vinsertf128 ymm0, ymm0, xmmword ptr [rip + 0xabec3f5], 1
0132024B c57829642450 vmovaps xmmword ptr [rsp + 0x50], xmm12
01320251 c5fc298424c0000000 vmovaps ymmword ptr [rsp + 0xc0], ymm0
0132025A 0f85fa6d0000 jne 0x132705a
01320260 64488b0c2500000000 mov rcx, qword ptr fs:[0]
01320269 8b8910ffffff mov ecx, dword ptr [rcx - 0xf0]
0132026F f6c106 test cl, 6
01320272 750a jne 0x132027e
01320274 ba58000000 mov edx, 0x58
01320279 f6c120 test cl, 0x20
0132027C 7405 je 0x1320283
0132027E ba5c000000 mov edx, 0x5c
01320283 4a630c3a movsxd rcx, dword ptr [rdx + r15]
01320287 c5f96ec3 vmovd xmm0, ebx
0132028B 488d0c49 lea rcx, [rcx + rcx*2]
0132028F 48c1e107 shl rcx, 7
01320293 48833dfd990c0900 cmp qword ptr [rip + 0x90c99fd], 0
0132029B c4a179105c3140 vmovupd xmm3, xmmword ptr [rcx + r14 + 0x40]
013202A2 c4a17910543150 vmovupd xmm2, xmmword ptr [rcx + r14 + 0x50]
013202A9 c4a179104c3160 vmovupd xmm1, xmmword ptr [rcx + r14 + 0x60]
013202B0 c5f9298c24a0000000 vmovapd xmmword ptr [rsp + 0xa0], xmm1
013202B9 c5f929942400010000 vmovapd xmmword ptr [rsp + 0x100], xmm2
013202C2 c5f9299c2490000000 vmovapd xmmword ptr [rsp + 0x90], xmm3
013202CB 0f855d6e0000 jne 0x132712e
013202D1 64488b0c2500000000 mov rcx, qword ptr fs:[0]
013202DA 8b8910ffffff mov ecx, dword ptr [rcx - 0xf0]
013202E0 f6c106 test cl, 6
013202E3 750a jne 0x13202ef
013202E5 ba58000000 mov edx, 0x58
013202EA f6c120 test cl, 0x20
013202ED 7405 je 0x13202f4
013202EF ba5c000000 mov edx, 0x5c
013202F4 c4637922f001 vpinsrd xmm14, xmm0, eax, 1
013202FA 4a63043a movsxd rax, dword ptr [rdx + r15]
013202FE 488d0d1bbdbe0a lea rcx, [rip + 0xabebd1b]
01320305 488d1514bebe0a lea rdx, [rip + 0xabebe14]
0132030C 488d356dbdbe0a lea rsi, [rip + 0xabebd6d]
01320313 488d3d66bebe0a lea rdi, [rip + 0xabebe66]
0132031A 4c8d056fbebe0a lea r8, [rip + 0xabebe6f]
01320321 4881c180000000 add rcx, 0x80
01320328 4881c280000000 add rdx, 0x80
0132032F 488d0440 lea rax, [rax + rax*2]
01320333 48c1e007 shl rax, 7
01320337 833de2bd5f0901 cmp dword ptr [rip + 0x95fbde2], 1
0132033E c4a17810443070 vmovups xmm0, xmmword ptr [rax + r14 + 0x70]
01320345 480f44fe cmove rdi, rsi
01320349 480f44d1 cmove rdx, rcx
0132034D 488d353cbdbe0a lea rsi, [rip + 0xabebd3c]
01320354 c4e37d182f01 vinsertf128 ymm5, ymm0, xmmword ptr [rdi], 1
0132035A c5fa104208 vmovss xmm0, dword ptr [rdx + 8]
0132035F 4c0f44c6 cmove r8, rsi
01320363 48833d2d990c0900 cmp qword ptr [rip + 0x90c992d], 0
0132036B c441781028 vmovups xmm13, xmmword ptr [r8]
01320370 c5fa11842440010000 vmovss dword ptr [rsp + 0x140], xmm0
01320379 c590c60249 vshufps xmm0, xmm13, xmmword ptr [rdx], 0x49
0132037E c5f829842420010000 vmovaps xmmword ptr [rsp + 0x120], xmm0
01320387 0f85b76e0000 jne 0x1327244
0132038D 64488b042500000000 mov rax, qword ptr fs:[0]
01320396 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
0132039C a806 test al, 6
0132039E 7509 jne 0x13203a9
013203A0 b958000000 mov ecx, 0x58
013203A5 a820 test al, 0x20
013203A7 7405 je 0x13203ae
013203A9 b95c000000 mov ecx, 0x5c
013203AE 4a630439 movsxd rax, dword ptr [rcx + r15]
013203B2 c441785bf6 vcvtdq2ps xmm14, xmm14
013203B7 488d0440 lea rax, [rax + rax*2]
013203BB 48c1e007 shl rax, 7
013203BF 48833dd1980c0900 cmp qword ptr [rip + 0x90c98d1], 0
013203C7 c4a17810843050010000 vmovups xmm0, xmmword ptr [rax + r14 + 0x150]
013203D1 c5f8298424a0030000 vmovaps xmmword ptr [rsp + 0x3a0], xmm0
013203DA 0f85aa6f0000 jne 0x132738a
013203E0 64488b042500000000 mov rax, qword ptr fs:[0]
013203E9 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
013203EF a806 test al, 6
013203F1 7509 jne 0x13203fc
013203F3 b958000000 mov ecx, 0x58
013203F8 a820 test al, 0x20
013203FA 7405 je 0x1320401
013203FC b95c000000 mov ecx, 0x5c
01320401 4a630439 movsxd rax, dword ptr [rcx + r15]
01320405 c58859c6 vmulps xmm0, xmm14, xmm6
01320409 488d0440 lea rax, [rax + rax*2]
0132040D 48c1e007 shl rax, 7
01320411 48833d7f980c0900 cmp qword ptr [rip + 0x90c987f], 0
01320419 c4a17910b43060010000 vmovupd xmm6, xmmword ptr [rax + r14 + 0x160]
01320423 0f85a7700000 jne 0x13274d0
01320429 64488b042500000000 mov rax, qword ptr fs:[0]
01320432 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
01320438 a806 test al, 6
0132043A 7509 jne 0x1320445
0132043C b958000000 mov ecx, 0x58
01320441 a820 test al, 0x20
01320443 7405 je 0x132044a
01320445 b95c000000 mov ecx, 0x5c
0132044A 4a630439 movsxd rax, dword ptr [rcx + r15]
0132044E c57a5bf0 vcvttps2dq xmm14, xmm0
01320452 c46279583dfdc09508 vpbroadcastd xmm15, dword ptr [rip + 0x895c0fd]
0132045B 488d0440 lea rax, [rax + rax*2]
0132045F 48c1e007 shl rax, 7
01320463 48833d2d980c0900 cmp qword ptr [rip + 0x90c982d], 0
0132046B c4a17a1084307c010000 vmovss xmm0, dword ptr [rax + r14 + 0x17c]
01320475 c5fa11842430010000 vmovss dword ptr [rsp + 0x130], xmm0
0132047E 0f8592710000 jne 0x1327616
01320484 64488b042500000000 mov rax, qword ptr fs:[0]
0132048D 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
01320493 a806 test al, 6
01320495 7509 jne 0x13204a0
01320497 b958000000 mov ecx, 0x58
0132049C a820 test al, 0x20
0132049E 7405 je 0x13204a5
013204A0 b95c000000 mov ecx, 0x5c
013204A5 4a630439 movsxd rax, dword ptr [rcx + r15]
013204A9 c44109fef7 vpaddd xmm14, xmm14, xmm15
013204AE c46279583d49c19508 vpbroadcastd xmm15, dword ptr [rip + 0x895c149]
013204B7 488d0440 lea rax, [rax + rax*2]
013204BB 48c1e007 shl rax, 7
013204BF 48833dd1970c0900 cmp qword ptr [rip + 0x90c97d1], 0
013204C7 c4a17c108430c0000000 vmovups ymm0, ymmword ptr [rax + r14 + 0xc0]
013204D1 c4217c108c30e0000000 vmovups ymm9, ymmword ptr [rax + r14 + 0xe0]
013204DB c5fc29842400020000 vmovaps ymmword ptr [rsp + 0x200], ymm0
013204E4 c57c298c2480030000 vmovaps ymmword ptr [rsp + 0x380], ymm9
013204ED 0f8584720000 jne 0x1327777
013204F3 64488b042500000000 mov rax, qword ptr fs:[0]
013204FC 8b8810ffffff mov ecx, dword ptr [rax - 0xf0]
01320502 f6c106 test cl, 6
01320505 750a jne 0x1320511
01320507 b858000000 mov eax, 0x58
0132050C f6c120 test cl, 0x20
0132050F 7405 je 0x1320516
01320511 b85c000000 mov eax, 0x5c
01320516 4a630438 movsxd rax, dword ptr [rax + r15]
0132051A c4c1a22ac4 vcvtsi2ss xmm0, xmm11, r12
0132051F c44109dbf7 vpand xmm14, xmm14, xmm15
01320524 c46279583dffc49508 vpbroadcastd xmm15, dword ptr [rip + 0x895c4ff]
0132052D c5f829442410 vmovaps xmmword ptr [rsp + 0x10], xmm0
01320533 488d0440 lea rax, [rax + rax*2]
01320537 48c1e007 shl rax, 7
0132053B 48833d55970c0900 cmp qword ptr [rip + 0x90c9755], 0
01320543 c4a17c10843080000000 vmovups ymm0, ymmword ptr [rax + r14 + 0x80]
0132054D c4217c108c30a0000000 vmovups ymm9, ymmword ptr [rax + r14 + 0xa0]
01320557 c5fc29842420030000 vmovaps ymmword ptr [rsp + 0x320], ymm0
01320560 c57c298c2460030000 vmovaps ymmword ptr [rsp + 0x360], ymm9
01320569 0f8569730000 jne 0x13278d8
0132056F 64488b042500000000 mov rax, qword ptr fs:[0]
01320578 8b8810ffffff mov ecx, dword ptr [rax - 0xf0]
0132057E f6c106 test cl, 6
01320581 750a jne 0x132058d
01320583 b858000000 mov eax, 0x58
01320588 f6c120 test cl, 0x20
0132058B 7405 je 0x1320592
0132058D b85c000000 mov eax, 0x5c
01320592 4a630438 movsxd rax, dword ptr [rax + r15]
01320596 c442093dff vpmaxsd xmm15, xmm14, xmm15
0132059B c441aa2af5 vcvtsi2ss xmm14, xmm10, r13
013205A0 c5e1c6c301 vshufpd xmm0, xmm3, xmm3, 1
013205A5 c4e3592164241010 vinsertps xmm4, xmm4, dword ptr [rsp + 0x10], 0x10
013205AD c5f929842470040000 vmovapd xmmword ptr [rsp + 0x470], xmm0
013205B6 c5e9c6c201 vshufpd xmm0, xmm2, xmm2, 1
013205BB c5f9298424e0010000 vmovapd xmmword ptr [rsp + 0x1e0], xmm0
013205C4 c5f1c6c101 vshufpd xmm0, xmm1, xmm1, 1
013205C9 c5f9298424f0010000 vmovapd xmmword ptr [rsp + 0x1f0], xmm0
013205D2 488d0440 lea rax, [rax + rax*2]
013205D6 48c1e007 shl rax, 7
013205DA 48833db6960c0900 cmp qword ptr [rip + 0x90c96b6], 0
013205E2 c4a17810843000010000 vmovups xmm0, xmmword ptr [rax + r14 + 0x100]
013205EC c5f829842480010000 vmovaps xmmword ptr [rsp + 0x180], xmm0
013205F5 0f8547740000 jne 0x1327a42
013205FB 64488b042500000000 mov rax, qword ptr fs:[0]
01320604 8b8810ffffff mov ecx, dword ptr [rax - 0xf0]
0132060A f6c106 test cl, 6
0132060D 750a jne 0x1320619
0132060F b858000000 mov eax, 0x58
01320614 f6c120 test cl, 0x20
01320617 7405 je 0x132061e
01320619 b85c000000 mov eax, 0x5c
0132061E c4e2791805b59c9508 vbroadcastss xmm0, dword ptr [rip + 0x8959cb5]
01320627 4a630438 movsxd rax, dword ptr [rax + r15]
0132062B c4c27d18d5 vbroadcastss ymm2, xmm13
01320630 c4c1785bcf vcvtdq2ps xmm1, xmm15
01320635 c5c9c6de01 vshufpd xmm3, xmm6, xmm6, 1
0132063A c5f8298c2440020000 vmovaps xmmword ptr [rsp + 0x240], xmm1
01320643 488d0440 lea rax, [rax + rax*2]
01320647 48c1e007 shl rax, 7
0132064B 48833d45960c0900 cmp qword ptr [rip + 0x90c9645], 0
01320653 c5f829442410 vmovaps xmmword ptr [rsp + 0x10], xmm0
01320659 c4c35921c620 vinsertps xmm0, xmm4, xmm14, 0x20
0132065F c5f829842480040000 vmovaps xmmword ptr [rsp + 0x480], xmm0
01320668 c4a17b10843010010000 vmovsd xmm0, qword ptr [rax + r14 + 0x110]
01320672 c5f8298424a0020000 vmovaps xmmword ptr [rsp + 0x2a0], xmm0
0132067B c5f81005ddbfbe0a vmovups xmm0, xmmword ptr [rip + 0xabebfdd]
01320683 c4e37d1805e3bfbe0a01 vinsertf128 ymm0, ymm0, xmmword ptr [rip + 0xabebfe3], 1
0132068D c5fc29842400030000 vmovaps ymmword ptr [rsp + 0x300], ymm0
01320696 0f85d1740000 jne 0x1327b6d
0132069C 64488b042500000000 mov rax, qword ptr fs:[0]
013206A5 c4417828e0 vmovaps xmm12, xmm8
013206AA c57828d7 vmovaps xmm10, xmm7
013206AE 8b8810ffffff mov ecx, dword ptr [rax - 0xf0]
013206B4 f6c106 test cl, 6
013206B7 750a jne 0x13206c3
013206B9 b858000000 mov eax, 0x58
013206BE f6c120 test cl, 0x20
013206C1 7405 je 0x13206c8
013206C3 b85c000000 mov eax, 0x5c
013206C8 c4e3550cc280 vblendps ymm0, ymm5, ymm2, 0x80
013206CE c5f8100d2abfbe0a vmovups xmm1, xmmword ptr [rip + 0xabebf2a]
013206D6 c4412057db vxorps xmm11, xmm11, xmm11
013206DB c46279180d20b59508 vbroadcastss xmm9, dword ptr [rip + 0x895b520]
013206E4 4a630438 movsxd rax, dword ptr [rax + r15]
013206E8 c5fc29842420020000 vmovaps ymmword ptr [rsp + 0x220], ymm0
013206F1 c4e361218424ac0300000c vinsertps xmm0, xmm3, dword ptr [rsp + 0x3ac], 0xc
013206FC 488d0440 lea rax, [rax + rax*2]
01320700 48c1e007 shl rax, 7
01320704 803db562d10a01 cmp byte ptr [rip + 0xad162b5], 1
0132070B c5f8298424a0030000 vmovaps xmmword ptr [rsp + 0x3a0], xmm0
01320714 c5f81005f4bebe0a vmovups xmm0, xmmword ptr [rip + 0xabebef4]
0132071C c5f85cd9 vsubps xmm3, xmm0, xmm1
01320720 c5e059d3 vmulps xmm2, xmm3, xmm3
01320724 c4c3690cd308 vblendps xmm2, xmm2, xmm11, 8
0132072A c5eb7cd2 vhaddps xmm2, xmm2, xmm2
0132072E c5eb7cd2 vhaddps xmm2, xmm2, xmm2
01320732 c5f852e2 vrsqrtps xmm4, xmm2
01320736 c5d859ec vmulps xmm5, xmm4, xmm4
0132073A c5d059ea vmulps xmm5, xmm5, xmm2
0132073E c5f81015dabebe0a vmovups xmm2, xmmword ptr [rip + 0xabebeda]
01320746 c4c231aae9 vfmsub213ps xmm5, xmm9, xmm9
0132074B c5e85cf0 vsubps xmm6, xmm2, xmm0
0132074F c4e25998ec vfmadd132ps xmm5, xmm4, xmm4
01320754 c5c859fe vmulps xmm7, xmm6, xmm6
01320758 c4c3410cfb08 vblendps xmm7, xmm7, xmm11, 8
0132075E c55059fb vmulps xmm15, xmm5, xmm3
01320762 c5c37cff vhaddps xmm7, xmm7, xmm7
01320766 c5c37cff vhaddps xmm7, xmm7, xmm7
0132076A c5f852df vrsqrtps xmm3, xmm7
0132076E c5e059e3 vmulps xmm4, xmm3, xmm3
01320772 c5d859e7 vmulps xmm4, xmm4, xmm7
01320776 c4c231aae1 vfmsub213ps xmm4, xmm9, xmm9
0132077B c4e26198e3 vfmadd132ps xmm4, xmm3, xmm3
01320780 c5f8101da8bebe0a vmovups xmm3, xmmword ptr [rip + 0xabebea8]
01320788 c55859f6 vmulps xmm14, xmm4, xmm6
0132078C c5e05cea vsubps xmm5, xmm3, xmm2
01320790 c58859c0 vmulps xmm0, xmm14, xmm0
01320794 c5d059fd vmulps xmm7, xmm5, xmm5
01320798 c4c3790cc308 vblendps xmm0, xmm0, xmm11, 8
0132079E c5fb7cc0 vhaddps xmm0, xmm0, xmm0
013207A2 c4c3410cfb08 vblendps xmm7, xmm7, xmm11, 8
013207A8 c5c37cff vhaddps xmm7, xmm7, xmm7
013207AC c5fb7cc0 vhaddps xmm0, xmm0, xmm0
013207B0 c5c37cff vhaddps xmm7, xmm7, xmm7
013207B4 c5f852e7 vrsqrtps xmm4, xmm7
013207B8 c5d859f4 vmulps xmm6, xmm4, xmm4
013207BC c5c859f7 vmulps xmm6, xmm6, xmm7
013207C0 c5f05cfb vsubps xmm7, xmm1, xmm3
013207C4 c58059c9 vmulps xmm1, xmm15, xmm1
013207C8 c54059c7 vmulps xmm8, xmm7, xmm7
013207CC c4c231aaf1 vfmsub213ps xmm6, xmm9, xmm9
013207D1 c4c3710ccb08 vblendps xmm1, xmm1, xmm11, 8
013207D7 c5f37cc9 vhaddps xmm1, xmm1, xmm1
013207DB c443390cc308 vblendps xmm8, xmm8, xmm11, 8
013207E1 c4413b7cc0 vhaddps xmm8, xmm8, xmm8
013207E6 c4e25998f4 vfmadd132ps xmm6, xmm4, xmm4
013207EB c5f37cc9 vhaddps xmm1, xmm1, xmm1
013207EF c54859ed vmulps xmm13, xmm6, xmm5
013207F3 c4e2791835e09a9508 vbroadcastss xmm6, dword ptr [rip + 0x8959ae0]
013207FC c4413b7cc0 vhaddps xmm8, xmm8, xmm8
01320801 c4c17852e0 vrsqrtps xmm4, xmm8
01320806 c5d859ec vmulps xmm5, xmm4, xmm4
0132080A c5b859ed vmulps xmm5, xmm8, xmm5
0132080E c57828842440020000 vmovaps xmm8, xmmword ptr [rsp + 0x240]
01320817 c4c231aae9 vfmsub213ps xmm5, xmm9, xmm9
0132081C c4c1485ef0 vdivps xmm6, xmm6, xmm8
01320821 c4e25998ec vfmadd132ps xmm5, xmm4, xmm4
01320826 c4e2791825f1b59508 vbroadcastss xmm4, dword ptr [rip + 0x895b5f1]
0132082F c55059cf vmulps xmm9, xmm5, xmm7
01320833 c5d057ed vxorps xmm5, xmm5, xmm5
01320837 c57829f7 vmovaps xmm7, xmm14
0132083B c5f857c4 vxorps xmm0, xmm0, xmm4
0132083F c5f8298424a0040000 vmovaps xmmword ptr [rsp + 0x4a0], xmm0
01320848 c5f829b424c0040000 vmovaps xmmword ptr [rsp + 0x4c0], xmm6
01320851 c57829c6 vmovaps xmm6, xmm8
01320855 c4417828c5 vmovaps xmm8, xmm13
0132085A c57828ac2480040000 vmovaps xmm13, xmmword ptr [rsp + 0x480]
01320863 c46311212d43a8950830 vinsertps xmm13, xmm13, dword ptr [rip + 0x895a843], 0x30
0132086D c5b859d2 vmulps xmm2, xmm8, xmm2
01320871 c4c3690cd308 vblendps xmm2, xmm2, xmm11, 8
01320877 c42178109c3040010000 vmovups xmm11, xmmword ptr [rax + r14 + 0x140]
01320881 c5eb7cd2 vhaddps xmm2, xmm2, xmm2
01320885 c57829ac24e0040000 vmovaps xmmword ptr [rsp + 0x4e0], xmm13
0132088E c57057ec vxorps xmm13, xmm1, xmm4
01320892 c5b059cb vmulps xmm1, xmm9, xmm3
01320896 c5f8289c2490000000 vmovaps xmm3, xmmword ptr [rsp + 0x90]
0132089F c4e3710ccd08 vblendps xmm1, xmm1, xmm5, 8
013208A5 c5f37cc9 vhaddps xmm1, xmm1, xmm1
013208A9 c5eb7cd2 vhaddps xmm2, xmm2, xmm2
013208AD c5f37cc9 vhaddps xmm1, xmm1, xmm1
013208B1 c56857f4 vxorps xmm14, xmm2, xmm4
013208B5 c5c1c6d701 vshufpd xmm2, xmm7, xmm7, 1
013208BA c5f929942460040000 vmovapd xmmword ptr [rsp + 0x460], xmm2
013208C3 c5f828942400010000 vmovaps xmm2, xmmword ptr [rsp + 0x100]
013208CC c5f057c4 vxorps xmm0, xmm1, xmm4
013208D0 c4c101c6cf01 vshufpd xmm1, xmm15, xmm15, 1
013208D6 c57829fc vmovaps xmm4, xmm15
013208DA c44131c6f901 vshufpd xmm15, xmm9, xmm9, 1
013208E0 c5f9298c2450040000 vmovapd xmmword ptr [rsp + 0x450], xmm1
013208E9 c4c139c6c801 vshufpd xmm1, xmm8, xmm8, 1
013208EF c5f829842480040000 vmovaps xmmword ptr [rsp + 0x480], xmm0
013208F8 c5f9298c2450030000 vmovapd xmmword ptr [rsp + 0x350], xmm1
01320901 0f85b7000000 jne 0x13209be
01320907 48833d6960d10a00 cmp qword ptr [rip + 0xad16069], 0
0132090F 0f84a9000000 je 0x13209be
01320915 48833da3930c0900 cmp qword ptr [rip + 0x90c93a3], 0
0132091D 0f852d730000 jne 0x1327c50
01320923 64488b042500000000 mov rax, qword ptr fs:[0]
0132092C 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01320933 4885c0 test rax, rax
01320936 7404 je 0x132093c
01320938 4c094820 or qword ptr [rax + 0x20], r9
0132093C 48833d24940c0900 cmp qword ptr [rip + 0x90c9424], 0
01320944 0f85b0740000 jne 0x1327dfa
0132094A 64488b042500000000 mov rax, qword ptr fs:[0]
01320953 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132095A 4885c0 test rax, rax
0132095D 0f8532760000 jne 0x1327f95
01320963 48833d65930c0900 cmp qword ptr [rip + 0x90c9365], 0
0132096B 0f852d760000 jne 0x1327f9e
01320971 64488b042500000000 mov rax, qword ptr fs:[0]
0132097A 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01320981 0f84fe760000 je 0x1328085
01320987 c4e27d1805ecb29508 vbroadcastss ymm0, dword ptr [rip + 0x895b2ec]
01320990 c5fc560d6860d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad16068]
01320998 c5fc110d6060d10a vmovups ymmword ptr [rip + 0xad16060], ymm1
013209A0 c5f856057860d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad16078]
013209A8 c5f811057060d10a vmovups xmmword ptr [rip + 0xad16070], xmm0
013209B0 4c09157960d10a or qword ptr [rip + 0xad16079], r10
013209B7 800d7a60d10a10 or byte ptr [rip + 0xad1607a], 0x10
013209BE c5c9148424c0040000 vunpcklpd xmm0, xmm6, xmmword ptr [rsp + 0x4c0]
013209C7 488b05aa5fd10a mov rax, qword ptr [rip + 0xad15faa]
013209CE 31c9 xor ecx, ecx
013209D0 48833de8920c0900 cmp qword ptr [rip + 0x90c92e8], 0
013209D8 c5f8118048010000 vmovups xmmword ptr [rax + 0x148], xmm0
013209E0 c5f8280424 vmovaps xmm0, xmmword ptr [rsp]
013209E5 c5f8138058010000 vmovlps qword ptr [rax + 0x158], xmm0
013209ED c5f8288424e0040000 vmovaps xmm0, xmmword ptr [rsp + 0x4e0]
013209F6 c57a11a060010000 vmovss dword ptr [rax + 0x160], xmm12
013209FE c57a119064010000 vmovss dword ptr [rax + 0x164], xmm10
01320A06 c5f8118068010000 vmovups xmmword ptr [rax + 0x168], xmm0
01320A0E c5f828442460 vmovaps xmm0, xmmword ptr [rsp + 0x60]
01320A14 c5f8138078010000 vmovlps qword ptr [rax + 0x178], xmm0
01320A1C c5fa10442420 vmovss xmm0, dword ptr [rsp + 0x20]
01320A22 c5fa118080010000 vmovss dword ptr [rax + 0x180], xmm0
01320A2A c5fc288424c0000000 vmovaps ymm0, ymmword ptr [rsp + 0xc0]
01320A33 c5fc118084010000 vmovups ymmword ptr [rax + 0x184], ymm0
01320A3B c5f828442450 vmovaps xmm0, xmmword ptr [rsp + 0x50]
01320A41 c5f81180a4010000 vmovups xmmword ptr [rax + 0x1a4], xmm0
01320A49 c5f828842470040000 vmovaps xmm0, xmmword ptr [rsp + 0x470]
01320A52 c5f81398b4010000 vmovlps qword ptr [rax + 0x1b4], xmm3
01320A5A c5fa1180bc010000 vmovss dword ptr [rax + 0x1bc], xmm0
01320A62 c5f8288424e0010000 vmovaps xmm0, xmmword ptr [rsp + 0x1e0]
01320A6B 8988c0010000 mov dword ptr [rax + 0x1c0], ecx
01320A71 c5f81390c4010000 vmovlps qword ptr [rax + 0x1c4], xmm2
01320A79 c5fa1180cc010000 vmovss dword ptr [rax + 0x1cc], xmm0
01320A81 c5f8288424a0000000 vmovaps xmm0, xmmword ptr [rsp + 0xa0]
01320A8A 8988d0010000 mov dword ptr [rax + 0x1d0], ecx
01320A90 c5f81380d4010000 vmovlps qword ptr [rax + 0x1d4], xmm0
01320A98 c5f8288424f0010000 vmovaps xmm0, xmmword ptr [rsp + 0x1f0]
01320AA1 c5fa1180dc010000 vmovss dword ptr [rax + 0x1dc], xmm0
01320AA9 c5fc28842420020000 vmovaps ymm0, ymmword ptr [rsp + 0x220]
01320AB2 8988e0010000 mov dword ptr [rax + 0x1e0], ecx
01320AB8 48b93333b33ecdcccc3d movabs rcx, 0x3dcccccd3eb33333
01320AC2 c5fc1180e4010000 vmovups ymmword ptr [rax + 0x1e4], ymm0
01320ACA c5f828842420010000 vmovaps xmm0, xmmword ptr [rsp + 0x120]
01320AD3 c5f8118004020000 vmovups xmmword ptr [rax + 0x204], xmm0
01320ADB c5fa10842440010000 vmovss xmm0, dword ptr [rsp + 0x140]
01320AE4 c5fa118014020000 vmovss dword ptr [rax + 0x214], xmm0
01320AEC c5f8288424a0030000 vmovaps xmm0, xmmword ptr [rsp + 0x3a0]
01320AF5 c5f8138018020000 vmovlps qword ptr [rax + 0x218], xmm0
01320AFD c5fa10842430010000 vmovss xmm0, dword ptr [rsp + 0x130]
01320B06 c5fa118020020000 vmovss dword ptr [rax + 0x220], xmm0
01320B0E c5fc28842400020000 vmovaps ymm0, ymmword ptr [rsp + 0x200]
01320B17 48898824020000 mov qword ptr [rax + 0x224], rcx
01320B1E c5fc11802c020000 vmovups ymmword ptr [rax + 0x22c], ymm0
01320B26 c5fc28842480030000 vmovaps ymm0, ymmword ptr [rsp + 0x380]
01320B2F c5fc11804c020000 vmovups ymmword ptr [rax + 0x24c], ymm0
01320B37 c5fc28842420030000 vmovaps ymm0, ymmword ptr [rsp + 0x320]
01320B40 c5fc11806c020000 vmovups ymmword ptr [rax + 0x26c], ymm0
01320B48 c5fc28842460030000 vmovaps ymm0, ymmword ptr [rsp + 0x360]
01320B51 c5fc11808c020000 vmovups ymmword ptr [rax + 0x28c], ymm0
01320B59 c5f828842480010000 vmovaps xmm0, xmmword ptr [rsp + 0x180]
01320B62 c5f81180ac020000 vmovups xmmword ptr [rax + 0x2ac], xmm0
01320B6A c5f8288424a0020000 vmovaps xmm0, xmmword ptr [rsp + 0x2a0]
01320B73 c5f81380bc020000 vmovlps qword ptr [rax + 0x2bc], xmm0
01320B7B c5fc28842400030000 vmovaps ymm0, ymmword ptr [rsp + 0x300]
01320B84 c5fc1180c4020000 vmovups ymmword ptr [rax + 0x2c4], ymm0
01320B8C c5f828842450040000 vmovaps xmm0, xmmword ptr [rsp + 0x450]
01320B95 c5781198e4020000 vmovups xmmword ptr [rax + 0x2e4], xmm11
01320B9D c5f813a0f4020000 vmovlps qword ptr [rax + 0x2f4], xmm4
01320BA5 c5fa1180fc020000 vmovss dword ptr [rax + 0x2fc], xmm0
01320BAD c5f828842460040000 vmovaps xmm0, xmmword ptr [rsp + 0x460]
01320BB6 c57a11a800030000 vmovss dword ptr [rax + 0x300], xmm13
01320BBE c5f913b804030000 vmovlpd qword ptr [rax + 0x304], xmm7
01320BC6 c5fa11800c030000 vmovss dword ptr [rax + 0x30c], xmm0
01320BCE c5f8288424a0040000 vmovaps xmm0, xmmword ptr [rsp + 0x4a0]
01320BD7 c5fa118010030000 vmovss dword ptr [rax + 0x310], xmm0
01320BDF c5f828842450030000 vmovaps xmm0, xmmword ptr [rsp + 0x350]
01320BE8 c579138014030000 vmovlpd qword ptr [rax + 0x314], xmm8
01320BF0 c5fa11801c030000 vmovss dword ptr [rax + 0x31c], xmm0
01320BF8 c5f828842480040000 vmovaps xmm0, xmmword ptr [rsp + 0x480]
01320C01 c57a11b020030000 vmovss dword ptr [rax + 0x320], xmm14
01320C09 c579138824030000 vmovlpd qword ptr [rax + 0x324], xmm9
01320C11 c57a11b82c030000 vmovss dword ptr [rax + 0x32c], xmm15
01320C19 c5fa118030030000 vmovss dword ptr [rax + 0x330], xmm0
01320C21 c5f811ac24ac050000 vmovups xmmword ptr [rsp + 0x5ac], xmm5
01320C2A c5f811ac24a0050000 vmovups xmmword ptr [rsp + 0x5a0], xmm5
01320C33 c5f811ac24c0050000 vmovups xmmword ptr [rsp + 0x5c0], xmm5
01320C3C c5f811ac24cc050000 vmovups xmmword ptr [rsp + 0x5cc], xmm5
01320C45 c68424dc05000001 mov byte ptr [rsp + 0x5dc], 1
01320C4D 488b1dcc0fc50a mov rbx, qword ptr [rip + 0xac50fcc]
01320C54 0f85e1750000 jne 0x132823b
01320C5A 488db424a0050000 lea rsi, [rsp + 0x5a0]
01320C62 4889df mov rdi, rbx
01320C65 e896d90100 call 0x133e600
01320C6A 84c0 test al, al
01320C6C 741f je 0x1320c8d
01320C6E 488b03 mov rax, qword ptr [rbx]
01320C71 0fb7480c movzx ecx, word ptr [rax + 0xc]
01320C75 81e1ff0f0000 and ecx, 0xfff
01320C7B 0faf4808 imul ecx, dword ptr [rax + 8]
01320C7F 898c24ac050000 mov dword ptr [rsp + 0x5ac], ecx
01320C86 898c24a8050000 mov dword ptr [rsp + 0x5a8], ecx
01320C8D 488b9c24a0050000 mov rbx, qword ptr [rsp + 0x5a0]
01320C95 0fb605941f6209 movzx eax, byte ptr [rip + 0x9621f94]
01320C9C c5fb10054ce97808 vmovsd xmm0, qword ptr [rip + 0x878e94c]
01320CA4 8903 mov dword ptr [rbx], eax
01320CA6 c4e3792105841f620930 vinsertps xmm0, xmm0, dword ptr [rip + 0x9621f84], 0x30
01320CB0 c5f8114304 vmovups xmmword ptr [rbx + 4], xmm0
01320CB5 c5fa10057b1f6209 vmovss xmm0, dword ptr [rip + 0x9621f7b]
01320CBD c5fa114314 vmovss dword ptr [rbx + 0x14], xmm0
01320CC2 c5fa1005e2a39508 vmovss xmm0, dword ptr [rip + 0x895a3e2]
01320CCA 488b053f96a00b mov rax, qword ptr [rip + 0xba0963f]
01320CD1 4885c0 test rax, rax
01320CD4 747f je 0x1320d55
01320CD6 488b0d0b57340c mov rcx, qword ptr [rip + 0xc34570b]
01320CDD c5fa1089e8030000 vmovss xmm1, dword ptr [rcx + 0x3e8]
01320CE5 0fb79138020000 movzx edx, word ptr [rcx + 0x238]
01320CEC 4885d2 test rdx, rdx
01320CEF 744a je 0x1320d3b
01320CF1 c5fa101563c69508 vmovss xmm2, dword ptr [rip + 0x895c663]
01320CF9 488bb130020000 mov rsi, qword ptr [rcx + 0x230]
01320D00 c1e206 shl edx, 6
01320D03 31ff xor edi, edi
01320D05 c5f828da vmovaps xmm3, xmm2
01320D09 837c3e3400 cmp dword ptr [rsi + rdi + 0x34], 0
01320D0E 740b je 0x1320d1b
01320D10 4883c740 add rdi, 0x40
01320D14 4839fa cmp rdx, rdi
01320D17 75f0 jne 0x1320d09
01320D19 eb2c jmp 0x1320d47
01320D1B 448b443e38 mov r8d, dword ptr [rsi + rdi + 0x38]
01320D20 4183f801 cmp r8d, 1
01320D24 7508 jne 0x1320d2e
01320D26 c5fa10543e20 vmovss xmm2, dword ptr [rsi + rdi + 0x20]
01320D2C ebe2 jmp 0x1320d10
01320D2E 4585c0 test r8d, r8d
01320D31 75dd jne 0x1320d10
01320D33 c5fa105c3e20 vmovss xmm3, dword ptr [rsi + rdi + 0x20]
01320D39 ebd5 jmp 0x1320d10
01320D3B c5fa101d19c69508 vmovss xmm3, dword ptr [rip + 0x895c619]
01320D43 c5f828d3 vmovaps xmm2, xmm3
01320D47 c5e25fd2 vmaxss xmm2, xmm3, xmm2
01320D4B c5f82ed1 vucomiss xmm2, xmm1
01320D4F 0f87f0740000 ja 0x1328245
01320D55 c5fa114318 vmovss dword ptr [rbx + 0x18], xmm0
01320D5A 48833d368f0c0900 cmp qword ptr [rip + 0x90c8f36], 0
01320D62 c5fa1005d21e6209 vmovss xmm0, dword ptr [rip + 0x9621ed2]
01320D6A c5fa100d8ab4470c vmovss xmm1, dword ptr [rip + 0xc47b48a]
01320D72 0f85e6740000 jne 0x132825e
01320D78 64488b042500000000 mov rax, qword ptr fs:[0]
01320D81 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
01320D87 a806 test al, 6
01320D89 0f85081b0100 jne 0x1332897
01320D8F 83e020 and eax, 0x20
01320D92 c1e805 shr eax, 5
01320D95 c1e007 shl eax, 7
01320D98 4883e880 sub rax, -0x80
01320D9C c5fc101d5c0b9608 vmovups ymm3, ymmword ptr [rip + 0x8960b5c]
01320DA4 4c8d35dd59470c lea r14, [rip + 0xc4759dd]
01320DAB c4a172591430 vmulss xmm2, xmm1, dword ptr [rax + r14]
01320DB1 c5fa590d47b4470c vmulss xmm1, xmm0, dword ptr [rip + 0xc47b447]
01320DB9 c5fa100543b4470c vmovss xmm0, dword ptr [rip + 0xc47b443]
01320DC1 c5fc115b30 vmovups ymmword ptr [rbx + 0x30], ymm3
01320DC6 c5f8101df2a77808 vmovups xmm3, xmmword ptr [rip + 0x878a7f2]
01320DCE c5f8115b50 vmovups xmmword ptr [rbx + 0x50], xmm3
01320DD3 c5e057db vxorps xmm3, xmm3, xmm3
01320DD7 c5f82ed3 vucomiss xmm2, xmm3
01320DDB 48c7436000000000 mov qword ptr [rbx + 0x60], 0
01320DE3 48c743680000803f mov qword ptr [rbx + 0x68], 0x3f800000
01320DEB c7437000002041 mov dword ptr [rbx + 0x70], 0x41200000
01320DF2 0f83b0740000 jae 0x13282a8
01320DF8 c5f82ecb vucomiss xmm1, xmm3
01320DFC 720c jb 0x1320e0a
01320DFE c5fa114b38 vmovss dword ptr [rbx + 0x38], xmm1
01320E03 c7433c000080bf mov dword ptr [rbx + 0x3c], 0xbf800000
01320E0A c5f057c9 vxorps xmm1, xmm1, xmm1
01320E0E c5f82ec1 vucomiss xmm0, xmm1
01320E12 0f839a740000 jae 0x13282b2
01320E18 c5fa1005140e6009 vmovss xmm0, dword ptr [rip + 0x9600e14]
01320E20 c5fa100d100e6009 vmovss xmm1, dword ptr [rip + 0x9600e10]
01320E28 48833d688e0c0900 cmp qword ptr [rip + 0x90c8e68], 0
01320E30 c5fa5cc1 vsubss xmm0, xmm0, xmm1
01320E34 c5fa11431c vmovss dword ptr [rbx + 0x1c], xmm0
01320E39 c5fa114b20 vmovss dword ptr [rbx + 0x20], xmm1
01320E3E c5f81005aa1ed20a vmovups xmm0, xmmword ptr [rip + 0xad21eaa]
01320E46 c5f8134324 vmovlps qword ptr [rbx + 0x24], xmm0
01320E4B c4e37917432c02 vextractps dword ptr [rbx + 0x2c], xmm0, 2
01320E52 c5fa101d92f25f09 vmovss xmm3, dword ptr [rip + 0x95ff292]
01320E5A 0f8561740000 jne 0x13282c1
01320E60 64488b042500000000 mov rax, qword ptr fs:[0]
01320E69 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
01320E6F a806 test al, 6
01320E71 0f852f1a0100 jne 0x13328a6
01320E77 83e020 and eax, 0x20
01320E7A c1e805 shr eax, 5
01320E7D c1e007 shl eax, 7
01320E80 4883e880 sub rax, -0x80
01320E84 c4a17a100430 vmovss xmm0, dword ptr [rax + r14]
01320E8A c5fa100d4a949508 vmovss xmm1, dword ptr [rip + 0x895944a]
01320E92 c4e27918152dc49508 vbroadcastss xmm2, dword ptr [rip + 0x895c42d]
01320E9B 48833df58d0c0900 cmp qword ptr [rip + 0x90c8df5], 0
01320EA3 c5f25dc8 vminss xmm1, xmm1, xmm0
01320EA7 c5fac20518c4950801 vcmpltss xmm0, xmm0, dword ptr [rip + 0x895c418]
01320EB0 c4e3714ac200 vblendvps xmm0, xmm1, xmm2, xmm0
01320EB6 c5fa59c3 vmulss xmm0, xmm0, xmm3
01320EBA c5fa114350 vmovss dword ptr [rbx + 0x50], xmm0
01320EBF c5fa1005750d6009 vmovss xmm0, dword ptr [rip + 0x9600d75]
01320EC7 c5fa114354 vmovss dword ptr [rbx + 0x54], xmm0
01320ECC c5fa10056c0d6009 vmovss xmm0, dword ptr [rip + 0x9600d6c]
01320ED4 c5fa114358 vmovss dword ptr [rbx + 0x58], xmm0
01320ED9 c5fa1005630d6009 vmovss xmm0, dword ptr [rip + 0x9600d63]
01320EE1 c5fa11435c vmovss dword ptr [rbx + 0x5c], xmm0
01320EE6 0f8513740000 jne 0x13282ff
01320EEC 64488b042500000000 mov rax, qword ptr fs:[0]
01320EF5 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
01320EFB a806 test al, 6
01320EFD 7509 jne 0x1320f08
01320EFF b958000000 mov ecx, 0x58
01320F04 a820 test al, 0x20
01320F06 7405 je 0x1320f0d
01320F08 b95c000000 mov ecx, 0x5c
01320F0D 4a630439 movsxd rax, dword ptr [rcx + r15]
01320F11 488d0d38749a0c lea rcx, [rip + 0xc9a7438]
01320F18 c4e2791805ffe53d0c vbroadcastss xmm0, dword ptr [rip + 0xc3de5ff]
01320F21 c4e279180dfae53d0c vbroadcastss xmm1, dword ptr [rip + 0xc3de5fa]
01320F2A c4e2791815f5e53d0c vbroadcastss xmm2, dword ptr [rip + 0xc3de5f5]
01320F33 c4e279182da0939508 vbroadcastss xmm5, dword ptr [rip + 0x89593a0]
01320F3C 4869c030070000 imul rax, rax, 0x730
01320F43 c5f859440840 vmulps xmm0, xmm0, xmmword ptr [rax + rcx + 0x40]
01320F49 c4e271b8440850 vfmadd231ps xmm0, xmm1, xmmword ptr [rax + rcx + 0x50]
01320F50 c5fa100d68e4c60a vmovss xmm1, dword ptr [rip + 0xac6e468]
01320F58 c4e269b8440860 vfmadd231ps xmm0, xmm2, xmmword ptr [rax + rcx + 0x60]
01320F5F c4e2791815e00c6009 vbroadcastss xmm2, dword ptr [rip + 0x9600ce0]
01320F68 c4e269a90d13a89508 vfmadd213ss xmm1, xmm2, dword ptr [rip + 0x895a813]
01320F71 c5e8591537cb7808 vmulps xmm2, xmm2, xmmword ptr [rip + 0x878cb37]
01320F79 c5e859c0 vmulps xmm0, xmm2, xmm0
01320F7D c5f8134360 vmovlps qword ptr [rbx + 0x60], xmm0
01320F82 c5fa114b68 vmovss dword ptr [rbx + 0x68], xmm1
01320F87 c5fb100d51df7908 vmovsd xmm1, qword ptr [rip + 0x879df51]
01320F8F c5fa1005b50c6009 vmovss xmm0, dword ptr [rip + 0x9600cb5]
01320F97 c4e3792105af0c600910 vinsertps xmm0, xmm0, dword ptr [rip + 0x9600caf], 0x10
01320FA1 c5f858c0 vaddps xmm0, xmm0, xmm0
01320FA5 c5f813436c vmovlps qword ptr [rbx + 0x6c], xmm0
01320FAA 8b056086470d mov eax, dword ptr [rip + 0xd478660]
01320FB0 c5fb114b74 vmovsd qword ptr [rbx + 0x74], xmm1
01320FB5 c4e1db2ac0 vcvtsi2sd xmm0, xmm4, rax
01320FBA c5fb590546319708 vmulsd xmm0, xmm0, qword ptr [rip + 0x8973146]
01320FC2 c5fb5ac0 vcvtsd2ss xmm0, xmm0, xmm0
01320FC6 c5fa11437c vmovss dword ptr [rbx + 0x7c], xmm0
01320FCB c5f810151dfc0d0a vmovups xmm2, xmmword ptr [rip + 0xa0dfc1d]
01320FD3 c5f8100565c2d10b vmovups xmm0, xmmword ptr [rip + 0xbd1c265]
01320FDB c5f8100dcdc2d10b vmovups xmm1, xmmword ptr [rip + 0xbd1c2cd]
01320FE3 c5f853da vrcpps xmm3, xmm2
01320FE7 c5f05cc8 vsubps xmm1, xmm1, xmm0
01320FEB c5f828e3 vmovaps xmm4, xmm3
01320FEF c4e269aae5 vfmsub213ps xmm4, xmm2, xmm5
01320FF4 c4e2619ae3 vfmsub132ps xmm4, xmm3, xmm3
01320FF9 c5d859c9 vmulps xmm1, xmm4, xmm1
01320FFD c5f816c1 vmovlhps xmm0, xmm0, xmm1
01321001 c5fb100db7c87908 vmovsd xmm1, qword ptr [rip + 0x879c8b7]
01321009 c5f8118384000000 vmovups xmmword ptr [rbx + 0x84], xmm0
01321011 c5fa119380000000 vmovss dword ptr [rbx + 0x80], xmm2
01321019 c5fc1005a35aac0b vmovups ymm0, ymmword ptr [rip + 0xbac5aa3]
01321021 c5fc1183ac000000 vmovups ymmword ptr [rbx + 0xac], ymm0
01321029 c5fb10055f61420c vmovsd xmm0, qword ptr [rip + 0xc42615f]
01321031 c5fb118394000000 vmovsd qword ptr [rbx + 0x94], xmm0
01321039 c5f8118b9c000000 vmovups xmmword ptr [rbx + 0x9c], xmm1
01321041 803de80b600901 cmp byte ptr [rip + 0x9600be8], 1
01321048 0f84e5720000 je 0x1328333
0132104E c5fa7e157aad470c vmovq xmm2, qword ptr [rip + 0xc47ad7a]
01321056 c5fa10056ead470c vmovss xmm0, dword ptr [rip + 0xc47ad6e]
0132105E c5fa100d72ad470c vmovss xmm1, dword ptr [rip + 0xc47ad72]
01321066 c5fa110546e3c60a vmovss dword ptr [rip + 0xac6e346], xmm0
0132106E c5f97e1536e3c60a vmovd dword ptr [rip + 0xac6e336], xmm2
01321076 c4e379161530e3c60a01 vpextrd dword ptr [rip + 0xac6e330], xmm2, 1
01321080 c5fa110d34e3c60a vmovss dword ptr [rip + 0xac6e334], xmm1
01321088 c5f9d693cc000000 vmovq qword ptr [rbx + 0xcc], xmm2
01321090 c5fa118bd4000000 vmovss dword ptr [rbx + 0xd4], xmm1
01321098 c5f81015d0247908 vmovups xmm2, xmmword ptr [rip + 0x87924d0]
013210A0 c5fb100d68917808 vmovsd xmm1, qword ptr [rip + 0x8789168]
013210A8 c5fa1183d8000000 vmovss dword ptr [rbx + 0xd8], xmm0
013210B0 c5f81193dc000000 vmovups xmmword ptr [rbx + 0xdc], xmm2
013210B8 c5fb118bec000000 vmovsd qword ptr [rbx + 0xec], xmm1
013210C0 c783f4000000cdcccc3e mov dword ptr [rbx + 0xf4], 0x3ecccccd
013210CA 0fb605e7e2c60a movzx eax, byte ptr [rip + 0xac6e2e7]
013210D1 c1e003 shl eax, 3
013210D4 0b03 or eax, dword ptr [rbx]
013210D6 83c804 or eax, 4
013210D9 48833ddf8b0c0900 cmp qword ptr [rip + 0x90c8bdf], 0
013210E1 8903 mov dword ptr [rbx], eax
013210E3 0f8571720000 jne 0x132835a
013210E9 64488b042500000000 mov rax, qword ptr fs:[0]
013210F2 4c8b35270bc50a mov r14, qword ptr [rip + 0xac50b27]
013210F9 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
01321100 4c89f7 mov rdi, r14
01321103 e8f8daeffe call 0x21ec00
01321108 89c0 mov eax, eax
0132110A 498b14c6 mov rdx, qword ptr [r14 + rax*8]
0132110E 4885d2 test rdx, rdx
01321111 7413 je 0x1321126
01321113 0fb74212 movzx eax, word ptr [rdx + 0x12]
01321117 ffc8 dec eax
01321119 663b0530ab490d cmp ax, word ptr [rip + 0xd49ab30]
01321120 0f8248720000 jb 0x132836e
01321126 64488b042500000000 mov rax, qword ptr fs:[0]
0132112F 8b35f30a0b0d mov esi, dword ptr [rip + 0xd0b0af3]
01321135 49b90000000000010000 movabs r9, 0x10000000000
0132113F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01321146 4885c0 test rax, rax
01321149 0f84d1590000 je 0x1326b20
0132114F 85f6 test esi, esi
01321151 7e36 jle 0x1321189
01321153 64488b0c2500000000 mov rcx, qword ptr fs:[0]
0132115C 0fb689bcfeffff movzx ecx, byte ptr [rcx - 0x144]
01321163 01c8 add eax, ecx
01321165 488d0d740a0b0d lea rcx, [rip + 0xd0b0a74]
0132116C 488d0481 lea rax, [rcx + rax*4]
01321170 31c9 xor ecx, ecx
01321172 80480201 or byte ptr [rax + 2], 1
01321176 48ffc1 inc rcx
01321179 4883c018 add rax, 0x18
0132117D 486315a40a0b0d movsxd rdx, dword ptr [rip + 0xd0b0aa4]
01321184 4839d1 cmp rcx, rdx
01321187 7ce9 jl 0x1321172
01321189 64488b042500000000 mov rax, qword ptr fs:[0]
01321192 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01321199 4885c0 test rax, rax
0132119C 7404 je 0x13211a2
0132119E 4c094820 or qword ptr [rax + 0x20], r9
013211A2 64488b042500000000 mov rax, qword ptr fs:[0]
013211AB 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013211B2 4885c0 test rax, rax
013211B5 7404 je 0x13211bb
013211B7 4c094820 or qword ptr [rax + 0x20], r9
013211BB 48833dfd8a0c0900 cmp qword ptr [rip + 0x90c8afd], 0
013211C3 c5f957c0 vxorpd xmm0, xmm0, xmm0
013211C7 c5f9118424ac050000 vmovupd xmmword ptr [rsp + 0x5ac], xmm0
013211D0 c5f9118424a0050000 vmovupd xmmword ptr [rsp + 0x5a0], xmm0
013211D9 c5f9118424c0050000 vmovupd xmmword ptr [rsp + 0x5c0], xmm0
013211E2 c5f9118424cc050000 vmovupd xmmword ptr [rsp + 0x5cc], xmm0
013211EB c68424dc05000001 mov byte ptr [rsp + 0x5dc], 1
013211F3 0f859b710000 jne 0x1328394
013211F9 488d1df8ded00a lea rbx, [rip + 0xad0def8]
01321200 488db424a0050000 lea rsi, [rsp + 0x5a0]
01321208 4889df mov rdi, rbx
0132120B e8f0d30100 call 0x133e600
01321210 84c0 test al, al
01321212 0f84b1000000 je 0x13212c9
01321218 488b05d9ded00a mov rax, qword ptr [rip + 0xad0ded9]
0132121F c5fb100589f27808 vmovsd xmm0, qword ptr [rip + 0x878f289]
01321227 c5f9100d81be7908 vmovupd xmm1, xmmword ptr [rip + 0x879be81]
0132122F 0fb7480c movzx ecx, word ptr [rax + 0xc]
01321233 81e1ff0f0000 and ecx, 0xfff
01321239 0faf4808 imul ecx, dword ptr [rax + 8]
0132123D 48833d7b8a0c0900 cmp qword ptr [rip + 0x90c8a7b], 0
01321245 898c24ac050000 mov dword ptr [rsp + 0x5ac], ecx
0132124C 898c24a8050000 mov dword ptr [rsp + 0x5a8], ecx
01321253 48b99a99993e02000000 movabs rcx, 0x23e99999a
0132125D 488b8424a0050000 mov rax, qword ptr [rsp + 0x5a0]
01321265 c5fb1100 vmovsd qword ptr [rax], xmm0
01321269 c5fa10058f1ad20a vmovss xmm0, dword ptr [rip + 0xad21a8f]
01321271 c5fa114008 vmovss dword ptr [rax + 8], xmm0
01321276 c7402807000000 mov dword ptr [rax + 0x28], 7
0132127D c7400c00004040 mov dword ptr [rax + 0xc], 0x40400000
01321284 c5f9114810 vmovupd xmmword ptr [rax + 0x10], xmm1
01321289 48894820 mov qword ptr [rax + 0x20], rcx
0132128D 0f850b710000 jne 0x132839e
01321293 64488b042500000000 mov rax, qword ptr fs:[0]
0132129C 4889df mov rdi, rbx
0132129F 4c8bb0d8ffffff mov r14, qword ptr [rax - 0x28]
013212A6 e855d9effe call 0x21ec00
013212AB 89c0 mov eax, eax
013212AD 488b14c3 mov rdx, qword ptr [rbx + rax*8]
013212B1 4885d2 test rdx, rdx
013212B4 7413 je 0x13212c9
013212B6 0fb74212 movzx eax, word ptr [rdx + 0x12]
013212BA ffc8 dec eax
013212BC 663b058da9490d cmp ax, word ptr [rip + 0xd49a98d]
013212C3 0f82e9700000 jb 0x13283b2
013212C9 c5fa10150b909508 vmovss xmm2, dword ptr [rip + 0x895900b]
013212D1 803de856d10a01 cmp byte ptr [rip + 0xad156e8], 1
013212D8 8a1d26d6c40a mov bl, byte ptr [rip + 0xac4d626]
013212DE 48be0000000000010000 movabs rsi, 0x10000000000
013212E8 48bf1000000010000000 movabs rdi, 0x1000000010
013212F2 0f85b7000000 jne 0x13213af
013212F8 48833d7856d10a00 cmp qword ptr [rip + 0xad15678], 0
01321300 0f84a9000000 je 0x13213af
01321306 48833db2890c0900 cmp qword ptr [rip + 0x90c89b2], 0
0132130E 0f85c5700000 jne 0x13283d9
01321314 64488b042500000000 mov rax, qword ptr fs:[0]
0132131D 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01321324 4885c0 test rax, rax
01321327 7404 je 0x132132d
01321329 48097020 or qword ptr [rax + 0x20], rsi
0132132D 48833d338a0c0900 cmp qword ptr [rip + 0x90c8a33], 0
01321335 0f850c710000 jne 0x1328447
0132133B 64488b042500000000 mov rax, qword ptr fs:[0]
01321344 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132134B 4885c0 test rax, rax
0132134E 0f855c710000 jne 0x13284b0
01321354 48833d74890c0900 cmp qword ptr [rip + 0x90c8974], 0
0132135C 0f8557710000 jne 0x13284b9
01321362 64488b042500000000 mov rax, qword ptr fs:[0]
0132136B 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01321372 0f8467710000 je 0x13284df
01321378 c4e27d1805fba89508 vbroadcastss ymm0, dword ptr [rip + 0x895a8fb]
01321381 c5fd560d7756d10a vorpd ymm1, ymm0, ymmword ptr [rip + 0xad15677]
01321389 c5fd110d6f56d10a vmovupd ymmword ptr [rip + 0xad1566f], ymm1
01321391 c5f956058756d10a vorpd xmm0, xmm0, xmmword ptr [rip + 0xad15687]
01321399 c5f911057f56d10a vmovupd xmmword ptr [rip + 0xad1567f], xmm0
013213A1 48093d8856d10a or qword ptr [rip + 0xad15688], rdi
013213A8 800d8956d10a10 or byte ptr [rip + 0xad15689], 0x10
013213AF 84db test bl, bl
013213B1 7504 jne 0x13213b7
013213B3 c5e857d2 vxorps xmm2, xmm2, xmm2
013213B7 488b05ba55d10a mov rax, qword ptr [rip + 0xad155ba]
013213BE c5fa11901c050000 vmovss dword ptr [rax + 0x51c], xmm2
013213C6 8b0d4482470d mov ecx, dword ptr [rip + 0xd478244]
013213CC c5fa101d7c56d10a vmovss xmm3, dword ptr [rip + 0xad1567c]
013213D4 803de555d10a01 cmp byte ptr [rip + 0xad155e5], 1
013213DB c4e1cb2ac1 vcvtsi2sd xmm0, xmm6, rcx
013213E0 c5fb5915202d9708 vmulsd xmm2, xmm0, qword ptr [rip + 0x8972d20]
013213E8 0f85b2000000 jne 0x13214a0
013213EE 4885c0 test rax, rax
013213F1 0f84a9000000 je 0x13214a0
013213F7 48833dc1880c0900 cmp qword ptr [rip + 0x90c88c1], 0
013213FF 0f85d9710000 jne 0x13285de
01321405 64488b042500000000 mov rax, qword ptr fs:[0]
0132140E 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01321415 4885c0 test rax, rax
01321418 7404 je 0x132141e
0132141A 48097020 or qword ptr [rax + 0x20], rsi
0132141E 48833d42890c0900 cmp qword ptr [rip + 0x90c8942], 0
01321426 0f8531720000 jne 0x132865d
0132142C 64488b042500000000 mov rax, qword ptr fs:[0]
01321435 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132143C 4885c0 test rax, rax
0132143F 0f8592720000 jne 0x13286d7
01321445 48833d83880c0900 cmp qword ptr [rip + 0x90c8883], 0
0132144D 0f858d720000 jne 0x13286e0
01321453 64488b042500000000 mov rax, qword ptr fs:[0]
0132145C 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01321463 0f84ab720000 je 0x1328714
01321469 c4e27d18050aa89508 vbroadcastss ymm0, dword ptr [rip + 0x895a80a]
01321472 c5fd560d8655d10a vorpd ymm1, ymm0, ymmword ptr [rip + 0xad15586]
0132147A c5fd110d7e55d10a vmovupd ymmword ptr [rip + 0xad1557e], ymm1
01321482 c5f956059655d10a vorpd xmm0, xmm0, xmmword ptr [rip + 0xad15596]
0132148A c5f911058e55d10a vmovupd xmmword ptr [rip + 0xad1558e], xmm0
01321492 48093d9755d10a or qword ptr [rip + 0xad15597], rdi
01321499 800d9855d10a10 or byte ptr [rip + 0xad15598], 0x10
013214A0 488b05d154d10a mov rax, qword ptr [rip + 0xad154d1]
013214A7 c5eb5ad2 vcvtsd2ss xmm2, xmm2, xmm2
013214AB c5fa11980c060000 vmovss dword ptr [rax + 0x60c], xmm3
013214B3 4885c0 test rax, rax
013214B6 0f84b6000000 je 0x1321572
013214BC f605fd54d10a01 test byte ptr [rip + 0xad154fd], 1
013214C3 0f84a9000000 je 0x1321572
013214C9 48833def870c0900 cmp qword ptr [rip + 0x90c87ef], 0
013214D1 0f854a730000 jne 0x1328821
013214D7 64488b042500000000 mov rax, qword ptr fs:[0]
013214E0 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013214E7 4885c0 test rax, rax
013214EA 7404 je 0x13214f0
013214EC 48097020 or qword ptr [rax + 0x20], rsi
013214F0 48833d70880c0900 cmp qword ptr [rip + 0x90c8870], 0
013214F8 0f8590730000 jne 0x132888e
013214FE 64488b042500000000 mov rax, qword ptr fs:[0]
01321507 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132150E 4885c0 test rax, rax
01321511 0f85df730000 jne 0x13288f6
01321517 48833db1870c0900 cmp qword ptr [rip + 0x90c87b1], 0
0132151F 0f85da730000 jne 0x13288ff
01321525 64488b042500000000 mov rax, qword ptr fs:[0]
0132152E 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01321535 0f84ec730000 je 0x1328927
0132153B c4e27d180538a79508 vbroadcastss ymm0, dword ptr [rip + 0x895a738]
01321544 c5fc560db454d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad154b4]
0132154C c5fc110dac54d10a vmovups ymmword ptr [rip + 0xad154ac], ymm1
01321554 c5f85605c454d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad154c4]
0132155C c5f81105bc54d10a vmovups xmmword ptr [rip + 0xad154bc], xmm0
01321564 48093dc554d10a or qword ptr [rip + 0xad154c5], rdi
0132156B 800dc654d10a10 or byte ptr [rip + 0xad154c6], 0x10
01321572 488b05ff53d10a mov rax, qword ptr [rip + 0xad153ff]
01321579 c5fa119008060000 vmovss dword ptr [rax + 0x608], xmm2
01321581 c5fa1115c754d10a vmovss dword ptr [rip + 0xad154c7], xmm2
01321589 4885c0 test rax, rax
0132158C 0f84b6000000 je 0x1321648
01321592 f6052754d10a01 test byte ptr [rip + 0xad15427], 1
01321599 0f84a9000000 je 0x1321648
0132159F 48833d19870c0900 cmp qword ptr [rip + 0x90c8719], 0
013215A7 0f857b740000 jne 0x1328a28
013215AD 64488b042500000000 mov rax, qword ptr fs:[0]
013215B6 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013215BD 4885c0 test rax, rax
013215C0 7404 je 0x13215c6
013215C2 48097020 or qword ptr [rax + 0x20], rsi
013215C6 48833d9a870c0900 cmp qword ptr [rip + 0x90c879a], 0
013215CE 0f85b2740000 jne 0x1328a86
013215D4 64488b042500000000 mov rax, qword ptr fs:[0]
013215DD 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013215E4 4885c0 test rax, rax
013215E7 0f85f2740000 jne 0x1328adf
013215ED 48833ddb860c0900 cmp qword ptr [rip + 0x90c86db], 0
013215F5 0f85ed740000 jne 0x1328ae8
013215FB 64488b042500000000 mov rax, qword ptr fs:[0]
01321604 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0132160B 0f84f5740000 je 0x1328b06
01321611 c4e27d180562a69508 vbroadcastss ymm0, dword ptr [rip + 0x895a662]
0132161A c5fc560dde53d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad153de]
01321622 c5fc110dd653d10a vmovups ymmword ptr [rip + 0xad153d6], ymm1
0132162A c5f85605ee53d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad153ee]
01321632 c5f81105e653d10a vmovups xmmword ptr [rip + 0xad153e6], xmm0
0132163A 48093def53d10a or qword ptr [rip + 0xad153ef], rdi
01321641 800df053d10a10 or byte ptr [rip + 0xad153f0], 0x10
01321648 8b053296440d mov eax, dword ptr [rip + 0xd449632]
0132164E c5e857d2 vxorps xmm2, xmm2, xmm2
01321652 c4e1d22ac0 vcvtsi2ss xmm0, xmm5, rax
01321657 c5fa590521cc9508 vmulss xmm0, xmm0, dword ptr [rip + 0x895cc21]
0132165F 488b051253d10a mov rax, qword ptr [rip + 0xad15312]
01321666 c5fa118010060000 vmovss dword ptr [rax + 0x610], xmm0
0132166E c5f857c0 vxorps xmm0, xmm0, xmm0
01321672 f6058880470d01 test byte ptr [rip + 0xd478088], 1
01321679 8a0d3370430d mov cl, byte ptr [rip + 0xd437033]
0132167F 7508 jne 0x1321689
01321681 c5fa1005937f470d vmovss xmm0, dword ptr [rip + 0xd477f93]
01321689 c5f157c9 vxorpd xmm1, xmm1, xmm1
0132168D 84c9 test cl, cl
0132168F 7504 jne 0x1321695
01321691 c5f828c8 vmovaps xmm1, xmm0
01321695 803d6480470d00 cmp byte ptr [rip + 0xd478064], 0
0132169C 7504 jne 0x13216a2
0132169E c5f928d1 vmovapd xmm2, xmm1
013216A2 803d1753d10a01 cmp byte ptr [rip + 0xad15317], 1
013216A9 0f85b2000000 jne 0x1321761
013216AF 4885c0 test rax, rax
013216B2 0f84a9000000 je 0x1321761
013216B8 48833d00860c0900 cmp qword ptr [rip + 0x90c8600], 0
013216C0 0f8537750000 jne 0x1328bfd
013216C6 64488b042500000000 mov rax, qword ptr fs:[0]
013216CF 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013216D6 4885c0 test rax, rax
013216D9 7404 je 0x13216df
013216DB 48097020 or qword ptr [rax + 0x20], rsi
013216DF 48833d81860c0900 cmp qword ptr [rip + 0x90c8681], 0
013216E7 0f857d750000 jne 0x1328c6a
013216ED 64488b042500000000 mov rax, qword ptr fs:[0]
013216F6 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013216FD 4885c0 test rax, rax
01321700 0f85cc750000 jne 0x1328cd2
01321706 48833dc2850c0900 cmp qword ptr [rip + 0x90c85c2], 0
0132170E 0f85c7750000 jne 0x1328cdb
01321714 64488b042500000000 mov rax, qword ptr fs:[0]
0132171D 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01321724 0f84d9750000 je 0x1328d03
0132172A c4e27d180549a59508 vbroadcastss ymm0, dword ptr [rip + 0x895a549]
01321733 c5fc560dc552d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad152c5]
0132173B c5fc110dbd52d10a vmovups ymmword ptr [rip + 0xad152bd], ymm1
01321743 c5f85605d552d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad152d5]
0132174B c5f81105cd52d10a vmovups xmmword ptr [rip + 0xad152cd], xmm0
01321753 48093dd652d10a or qword ptr [rip + 0xad152d6], rdi
0132175A 800dd752d10a10 or byte ptr [rip + 0xad152d7], 0x10
01321761 488b051052d10a mov rax, qword ptr [rip + 0xad15210]
01321768 c5fa119014060000 vmovss dword ptr [rax + 0x614], xmm2
01321770 803d4952d10a01 cmp byte ptr [rip + 0xad15249], 1
01321777 0f85b2000000 jne 0x132182f
0132177D 4885c0 test rax, rax
01321780 0f84a9000000 je 0x132182f
01321786 48833d32850c0900 cmp qword ptr [rip + 0x90c8532], 0
0132178E 0f8570760000 jne 0x1328e04
01321794 64488b042500000000 mov rax, qword ptr fs:[0]
0132179D 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013217A4 4885c0 test rax, rax
013217A7 7404 je 0x13217ad
013217A9 48097020 or qword ptr [rax + 0x20], rsi
013217AD 48833db3850c0900 cmp qword ptr [rip + 0x90c85b3], 0
013217B5 0f85a7760000 jne 0x1328e62
013217BB 64488b042500000000 mov rax, qword ptr fs:[0]
013217C4 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013217CB 4885c0 test rax, rax
013217CE 0f85e7760000 jne 0x1328ebb
013217D4 48833df4840c0900 cmp qword ptr [rip + 0x90c84f4], 0
013217DC 0f85e2760000 jne 0x1328ec4
013217E2 64488b042500000000 mov rax, qword ptr fs:[0]
013217EB 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
013217F2 0f84ea760000 je 0x1328ee2
013217F8 c4e27d18057ba49508 vbroadcastss ymm0, dword ptr [rip + 0x895a47b]
01321801 c5fc560df751d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad151f7]
01321809 c5fc110def51d10a vmovups ymmword ptr [rip + 0xad151ef], ymm1
01321811 c5f856050752d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad15207]
01321819 c5f81105ff51d10a vmovups xmmword ptr [rip + 0xad151ff], xmm0
01321821 48093d0852d10a or qword ptr [rip + 0xad15208], rdi
01321828 800d0952d10a10 or byte ptr [rip + 0xad15209], 0x10
0132182F 488b0d7aa49b0c mov rcx, qword ptr [rip + 0xc9ba47a]
01321836 4885c9 test rcx, rcx
01321839 0f849a770000 je 0x1328fd9
0132183F c5fa6f4170 vmovdqu xmm0, xmmword ptr [rcx + 0x70]
01321844 488b052d51d10a mov rax, qword ptr [rip + 0xad1512d]
0132184B c5fb100d2da37808 vmovsd xmm1, qword ptr [rip + 0x878a32d]
01321853 c5e973d80a vpsrldq xmm2, xmm0, 0xa
01321858 c5e972e210 vpsrad xmm2, xmm2, 0x10
0132185D c5f85bd2 vcvtdq2ps xmm2, xmm2
01321861 c4e27999159ac79508 vfmadd132ss xmm2, xmm0, dword ptr [rip + 0x895c79a]
0132186A c5fa1110 vmovss dword ptr [rax], xmm2
0132186E c4e279591531419708 vpbroadcastq xmm2, qword ptr [rip + 0x8974131]
01321877 c5fa6f4170 vmovdqu xmm0, xmmword ptr [rcx + 0x70]
0132187C c4e27900da vpshufb xmm3, xmm0, xmm2
01321881 c5e172e310 vpsrad xmm3, xmm3, 0x10
01321886 c5f85bdb vcvtdq2ps xmm3, xmm3
0132188A c4e271a8d8 vfmadd213ps xmm3, xmm1, xmm0
0132188F c4e37917580401 vextractps dword ptr [rax + 4], xmm3, 1
01321896 c5fa6f5970 vmovdqu xmm3, xmmword ptr [rcx + 0x70]
0132189B c4e26100c2 vpshufb xmm0, xmm3, xmm2
013218A0 c5f972e010 vpsrad xmm0, xmm0, 0x10
013218A5 c5f85bc0 vcvtdq2ps xmm0, xmm0
013218A9 c4e271a8c3 vfmadd213ps xmm0, xmm1, xmm3
013218AE c4e37917400802 vextractps dword ptr [rax + 8], xmm0, 2
013218B5 c5fa101503aa470c vmovss xmm2, dword ptr [rip + 0xc47aa03]
013218BD 803dfc50d10a01 cmp byte ptr [rip + 0xad150fc], 1
013218C4 0f85a9000000 jne 0x1321973
013218CA 48833dee830c0900 cmp qword ptr [rip + 0x90c83ee], 0
013218D2 0f8518770000 jne 0x1328ff0
013218D8 64488b042500000000 mov rax, qword ptr fs:[0]
013218E1 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013218E8 4885c0 test rax, rax
013218EB 7404 je 0x13218f1
013218ED 48097020 or qword ptr [rax + 0x20], rsi
013218F1 48833d6f840c0900 cmp qword ptr [rip + 0x90c846f], 0
013218F9 0f855e770000 jne 0x132905d
013218FF 64488b042500000000 mov rax, qword ptr fs:[0]
01321908 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132190F 4885c0 test rax, rax
01321912 0f85ad770000 jne 0x13290c5
01321918 48833db0830c0900 cmp qword ptr [rip + 0x90c83b0], 0
01321920 0f85a8770000 jne 0x13290ce
01321926 64488b042500000000 mov rax, qword ptr fs:[0]
0132192F 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01321936 0f84ba770000 je 0x13290f6
0132193C c4e27d180537a39508 vbroadcastss ymm0, dword ptr [rip + 0x895a337]
01321945 c5fc560db350d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad150b3]
0132194D c5fc110dab50d10a vmovups ymmword ptr [rip + 0xad150ab], ymm1
01321955 c5f85605c350d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad150c3]
0132195D c5f81105bb50d10a vmovups xmmword ptr [rip + 0xad150bb], xmm0
01321965 48093dc450d10a or qword ptr [rip + 0xad150c4], rdi
0132196C 800dc550d10a10 or byte ptr [rip + 0xad150c5], 0x10
01321973 488b05fe4fd10a mov rax, qword ptr [rip + 0xad14ffe]
0132197A c5fa119018060000 vmovss dword ptr [rax + 0x618], xmm2
01321982 4885c0 test rax, rax
01321985 0f84b6000000 je 0x1321a41
0132198B f6052e50d10a01 test byte ptr [rip + 0xad1502e], 1
01321992 0f84a9000000 je 0x1321a41
01321998 48833d20830c0900 cmp qword ptr [rip + 0x90c8320], 0
013219A0 0f8551780000 jne 0x13291f7
013219A6 64488b042500000000 mov rax, qword ptr fs:[0]
013219AF 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013219B6 4885c0 test rax, rax
013219B9 7404 je 0x13219bf
013219BB 48097020 or qword ptr [rax + 0x20], rsi
013219BF 48833da1830c0900 cmp qword ptr [rip + 0x90c83a1], 0
013219C7 0f8588780000 jne 0x1329255
013219CD 64488b042500000000 mov rax, qword ptr fs:[0]
013219D6 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013219DD 4885c0 test rax, rax
013219E0 0f85c8780000 jne 0x13292ae
013219E6 48833de2820c0900 cmp qword ptr [rip + 0x90c82e2], 0
013219EE 0f85c3780000 jne 0x13292b7
013219F4 64488b042500000000 mov rax, qword ptr fs:[0]
013219FD 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01321A04 0f84cb780000 je 0x13292d5
01321A0A c4e27d180569a29508 vbroadcastss ymm0, dword ptr [rip + 0x895a269]
01321A13 c5fc560de54fd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad14fe5]
01321A1B c5fc110ddd4fd10a vmovups ymmword ptr [rip + 0xad14fdd], ymm1
01321A23 c5f85605f54fd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad14ff5]
01321A2B c5f81105ed4fd10a vmovups xmmword ptr [rip + 0xad14fed], xmm0
01321A33 48093df64fd10a or qword ptr [rip + 0xad14ff6], rdi
01321A3A 800df74fd10a10 or byte ptr [rip + 0xad14ff7], 0x10
01321A41 c5fa100563026009 vmovss xmm0, dword ptr [rip + 0x9600263]
01321A49 488b05284fd10a mov rax, qword ptr [rip + 0xad14f28]
01321A50 c5fa118020060000 vmovss dword ptr [rax + 0x620], xmm0
01321A58 c5fa10155096470c vmovss xmm2, dword ptr [rip + 0xc479650]
01321A60 4885c0 test rax, rax
01321A63 0f84b6000000 je 0x1321b1f
01321A69 f605504fd10a01 test byte ptr [rip + 0xad14f50], 1
01321A70 0f84a9000000 je 0x1321b1f
01321A76 48833d42820c0900 cmp qword ptr [rip + 0x90c8242], 0
01321A7E 0f8548790000 jne 0x13293cc
01321A84 64488b042500000000 mov rax, qword ptr fs:[0]
01321A8D 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01321A94 4885c0 test rax, rax
01321A97 7404 je 0x1321a9d
01321A99 48097020 or qword ptr [rax + 0x20], rsi
01321A9D 48833dc3820c0900 cmp qword ptr [rip + 0x90c82c3], 0
01321AA5 0f858e790000 jne 0x1329439
01321AAB 64488b042500000000 mov rax, qword ptr fs:[0]
01321AB4 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01321ABB 4885c0 test rax, rax
01321ABE 0f85dd790000 jne 0x13294a1
01321AC4 48833d04820c0900 cmp qword ptr [rip + 0x90c8204], 0
01321ACC 0f85d8790000 jne 0x13294aa
01321AD2 64488b042500000000 mov rax, qword ptr fs:[0]
01321ADB 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01321AE2 0f84ea790000 je 0x13294d2
01321AE8 c4e27d18058ba19508 vbroadcastss ymm0, dword ptr [rip + 0x895a18b]
01321AF1 c5fc560d074fd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad14f07]
01321AF9 c5fc110dff4ed10a vmovups ymmword ptr [rip + 0xad14eff], ymm1
01321B01 c5f85605174fd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad14f17]
01321B09 c5f811050f4fd10a vmovups xmmword ptr [rip + 0xad14f0f], xmm0
01321B11 48093d184fd10a or qword ptr [rip + 0xad14f18], rdi
01321B18 800d194fd10a10 or byte ptr [rip + 0xad14f19], 0x10
01321B1F 488b05524ed10a mov rax, qword ptr [rip + 0xad14e52]
01321B26 c5fa119024060000 vmovss dword ptr [rax + 0x624], xmm2
01321B2E c5fa10157e95470c vmovss xmm2, dword ptr [rip + 0xc47957e]
01321B36 4885c0 test rax, rax
01321B39 0f84b6000000 je 0x1321bf5
01321B3F f6057a4ed10a01 test byte ptr [rip + 0xad14e7a], 1
01321B46 0f84a9000000 je 0x1321bf5
01321B4C 48833d6c810c0900 cmp qword ptr [rip + 0x90c816c], 0
01321B54 0f85797a0000 jne 0x13295d3
01321B5A 64488b042500000000 mov rax, qword ptr fs:[0]
01321B63 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01321B6A 4885c0 test rax, rax
01321B6D 7404 je 0x1321b73
01321B6F 48097020 or qword ptr [rax + 0x20], rsi
01321B73 48833ded810c0900 cmp qword ptr [rip + 0x90c81ed], 0
01321B7B 0f85bf7a0000 jne 0x1329640
01321B81 64488b042500000000 mov rax, qword ptr fs:[0]
01321B8A 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01321B91 4885c0 test rax, rax
01321B94 0f850e7b0000 jne 0x13296a8
01321B9A 48833d2e810c0900 cmp qword ptr [rip + 0x90c812e], 0
01321BA2 0f85097b0000 jne 0x13296b1
01321BA8 64488b042500000000 mov rax, qword ptr fs:[0]
01321BB1 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01321BB8 0f841b7b0000 je 0x13296d9
01321BBE c4e27d1805b5a09508 vbroadcastss ymm0, dword ptr [rip + 0x895a0b5]
01321BC7 c5fc560d314ed10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad14e31]
01321BCF c5fc110d294ed10a vmovups ymmword ptr [rip + 0xad14e29], ymm1
01321BD7 c5f85605414ed10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad14e41]
01321BDF c5f81105394ed10a vmovups xmmword ptr [rip + 0xad14e39], xmm0
01321BE7 48093d424ed10a or qword ptr [rip + 0xad14e42], rdi
01321BEE 800d434ed10a10 or byte ptr [rip + 0xad14e43], 0x10
01321BF5 488b057c4dd10a mov rax, qword ptr [rip + 0xad14d7c]
01321BFC c5fa119028060000 vmovss dword ptr [rax + 0x628], xmm2
01321C04 4885c0 test rax, rax
01321C07 0f84b6000000 je 0x1321cc3
01321C0D f605ac4dd10a01 test byte ptr [rip + 0xad14dac], 1
01321C14 0f84a9000000 je 0x1321cc3
01321C1A 48833d9e800c0900 cmp qword ptr [rip + 0x90c809e], 0
01321C22 0f85b27b0000 jne 0x13297da
01321C28 64488b042500000000 mov rax, qword ptr fs:[0]
01321C31 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01321C38 4885c0 test rax, rax
01321C3B 7404 je 0x1321c41
01321C3D 48097020 or qword ptr [rax + 0x20], rsi
01321C41 48833d1f810c0900 cmp qword ptr [rip + 0x90c811f], 0
01321C49 0f85e97b0000 jne 0x1329838
01321C4F 64488b042500000000 mov rax, qword ptr fs:[0]
01321C58 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01321C5F 4885c0 test rax, rax
01321C62 0f85297c0000 jne 0x1329891
01321C68 48833d60800c0900 cmp qword ptr [rip + 0x90c8060], 0
01321C70 0f85247c0000 jne 0x132989a
01321C76 64488b042500000000 mov rax, qword ptr fs:[0]
01321C7F 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01321C86 0f842c7c0000 je 0x13298b8
01321C8C c4e27d1805e79f9508 vbroadcastss ymm0, dword ptr [rip + 0x8959fe7]
01321C95 c5fc560d634dd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad14d63]
01321C9D c5fc110d5b4dd10a vmovups ymmword ptr [rip + 0xad14d5b], ymm1
01321CA5 c5f85605734dd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad14d73]
01321CAD c5f811056b4dd10a vmovups xmmword ptr [rip + 0xad14d6b], xmm0
01321CB5 48093d744dd10a or qword ptr [rip + 0xad14d74], rdi
01321CBC 800d754dd10a10 or byte ptr [rip + 0xad14d75], 0x10
01321CC3 c5fa1005c54ed10a vmovss xmm0, dword ptr [rip + 0xad14ec5]
01321CCB 488b05a64cd10a mov rax, qword ptr [rip + 0xad14ca6]
01321CD2 c5fa11802c060000 vmovss dword ptr [rax + 0x62c], xmm0
01321CDA 4885c0 test rax, rax
01321CDD 0f84b6000000 je 0x1321d99
01321CE3 f605d64cd10a01 test byte ptr [rip + 0xad14cd6], 1
01321CEA 0f84a9000000 je 0x1321d99
01321CF0 48833dc87f0c0900 cmp qword ptr [rip + 0x90c7fc8], 0
01321CF8 0f85b17c0000 jne 0x13299af
01321CFE 64488b042500000000 mov rax, qword ptr fs:[0]
01321D07 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01321D0E 4885c0 test rax, rax
01321D11 7404 je 0x1321d17
01321D13 48097020 or qword ptr [rax + 0x20], rsi
01321D17 48833d49800c0900 cmp qword ptr [rip + 0x90c8049], 0
01321D1F 0f85e87c0000 jne 0x1329a0d
01321D25 64488b042500000000 mov rax, qword ptr fs:[0]
01321D2E 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01321D35 4885c0 test rax, rax
01321D38 0f85287d0000 jne 0x1329a66
01321D3E 48833d8a7f0c0900 cmp qword ptr [rip + 0x90c7f8a], 0
01321D46 0f85237d0000 jne 0x1329a6f
01321D4C 64488b042500000000 mov rax, qword ptr fs:[0]
01321D55 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01321D5C 0f842b7d0000 je 0x1329a8d
01321D62 c4e27d1805119f9508 vbroadcastss ymm0, dword ptr [rip + 0x8959f11]
01321D6B c5fc560d8d4cd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad14c8d]
01321D73 c5fc110d854cd10a vmovups ymmword ptr [rip + 0xad14c85], ymm1
01321D7B c5f856059d4cd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad14c9d]
01321D83 c5f81105954cd10a vmovups xmmword ptr [rip + 0xad14c95], xmm0
01321D8B 48093d9e4cd10a or qword ptr [rip + 0xad14c9e], rdi
01321D92 800d9f4cd10a10 or byte ptr [rip + 0xad14c9f], 0x10
01321D99 c5fa10050fff5f09 vmovss xmm0, dword ptr [rip + 0x95fff0f]
01321DA1 488b05d04bd10a mov rax, qword ptr [rip + 0xad14bd0]
01321DA8 c5fa118030060000 vmovss dword ptr [rax + 0x630], xmm0
01321DB0 c5fa1005c490470c vmovss xmm0, dword ptr [rip + 0xc4790c4]
01321DB8 c5fa101dc090470c vmovss xmm3, dword ptr [rip + 0xc4790c0]
01321DC0 c5fa1015bc90470c vmovss xmm2, dword ptr [rip + 0xc4790bc]
01321DC8 c5fa59e0 vmulss xmm4, xmm0, xmm0
01321DCC 4885c0 test rax, rax
01321DCF 0f84b6000000 je 0x1321e8b
01321DD5 f605e44bd10a01 test byte ptr [rip + 0xad14be4], 1
01321DDC 0f84a9000000 je 0x1321e8b
01321DE2 48833dd67e0c0900 cmp qword ptr [rip + 0x90c7ed6], 0
01321DEA 0f85947d0000 jne 0x1329b84
01321DF0 64488b042500000000 mov rax, qword ptr fs:[0]
01321DF9 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01321E00 4885c0 test rax, rax
01321E03 7404 je 0x1321e09
01321E05 48097020 or qword ptr [rax + 0x20], rsi
01321E09 48833d577f0c0900 cmp qword ptr [rip + 0x90c7f57], 0
01321E11 0f85fe7d0000 jne 0x1329c15
01321E17 64488b042500000000 mov rax, qword ptr fs:[0]
01321E20 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01321E27 4885c0 test rax, rax
01321E2A 0f85717e0000 jne 0x1329ca1
01321E30 48833d987e0c0900 cmp qword ptr [rip + 0x90c7e98], 0
01321E38 0f856c7e0000 jne 0x1329caa
01321E3E 64488b042500000000 mov rax, qword ptr fs:[0]
01321E47 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01321E4E 0f84967e0000 je 0x1329cea
01321E54 c4e27d18051f9e9508 vbroadcastss ymm0, dword ptr [rip + 0x8959e1f]
01321E5D c5fc560d9b4bd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad14b9b]
01321E65 c5fc110d934bd10a vmovups ymmword ptr [rip + 0xad14b93], ymm1
01321E6D c5f85605ab4bd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad14bab]
01321E75 c5f81105a34bd10a vmovups xmmword ptr [rip + 0xad14ba3], xmm0
01321E7D 48093dac4bd10a or qword ptr [rip + 0xad14bac], rdi
01321E84 800dad4bd10a10 or byte ptr [rip + 0xad14bad], 0x10
01321E8B 488b05e64ad10a mov rax, qword ptr [rip + 0xad14ae6]
01321E92 c5e259db vmulss xmm3, xmm3, xmm3
01321E96 c5fa11a034060000 vmovss dword ptr [rax + 0x634], xmm4
01321E9E 4885c0 test rax, rax
01321EA1 0f84b6000000 je 0x1321f5d
01321EA7 f605124bd10a01 test byte ptr [rip + 0xad14b12], 1
01321EAE 0f84a9000000 je 0x1321f5d
01321EB4 48833d047e0c0900 cmp qword ptr [rip + 0x90c7e04], 0
01321EBC 0f85417f0000 jne 0x1329e03
01321EC2 64488b042500000000 mov rax, qword ptr fs:[0]
01321ECB 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01321ED2 4885c0 test rax, rax
01321ED5 7404 je 0x1321edb
01321ED7 48097020 or qword ptr [rax + 0x20], rsi
01321EDB 48833d857e0c0900 cmp qword ptr [rip + 0x90c7e85], 0
01321EE3 0f85997f0000 jne 0x1329e82
01321EE9 64488b042500000000 mov rax, qword ptr fs:[0]
01321EF2 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01321EF9 4885c0 test rax, rax
01321EFC 0f85fa7f0000 jne 0x1329efc
01321F02 48833dc67d0c0900 cmp qword ptr [rip + 0x90c7dc6], 0
01321F0A 0f85f57f0000 jne 0x1329f05
01321F10 64488b042500000000 mov rax, qword ptr fs:[0]
01321F19 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01321F20 0f8413800000 je 0x1329f39
01321F26 c4e27d18054d9d9508 vbroadcastss ymm0, dword ptr [rip + 0x8959d4d]
01321F2F c5fc560dc94ad10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad14ac9]
01321F37 c5fc110dc14ad10a vmovups ymmword ptr [rip + 0xad14ac1], ymm1
01321F3F c5f85605d94ad10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad14ad9]
01321F47 c5f81105d14ad10a vmovups xmmword ptr [rip + 0xad14ad1], xmm0
01321F4F 48093dda4ad10a or qword ptr [rip + 0xad14ada], rdi
01321F56 800ddb4ad10a10 or byte ptr [rip + 0xad14adb], 0x10
01321F5D 488b05144ad10a mov rax, qword ptr [rip + 0xad14a14]
01321F64 c5fa119838060000 vmovss dword ptr [rax + 0x638], xmm3
01321F6C 4885c0 test rax, rax
01321F6F 0f84b6000000 je 0x132202b
01321F75 f605444ad10a01 test byte ptr [rip + 0xad14a44], 1
01321F7C 0f84a9000000 je 0x132202b
01321F82 48833d367d0c0900 cmp qword ptr [rip + 0x90c7d36], 0
01321F8A 0f85b6800000 jne 0x132a046
01321F90 64488b042500000000 mov rax, qword ptr fs:[0]
01321F99 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01321FA0 4885c0 test rax, rax
01321FA3 7404 je 0x1321fa9
01321FA5 48097020 or qword ptr [rax + 0x20], rsi
01321FA9 48833db77d0c0900 cmp qword ptr [rip + 0x90c7db7], 0
01321FB1 0f85fc800000 jne 0x132a0b3
01321FB7 64488b042500000000 mov rax, qword ptr fs:[0]
01321FC0 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01321FC7 4885c0 test rax, rax
01321FCA 0f854b810000 jne 0x132a11b
01321FD0 48833df87c0c0900 cmp qword ptr [rip + 0x90c7cf8], 0
01321FD8 0f8546810000 jne 0x132a124
01321FDE 64488b042500000000 mov rax, qword ptr fs:[0]
01321FE7 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01321FEE 0f8458810000 je 0x132a14c
01321FF4 c4e27d18057f9c9508 vbroadcastss ymm0, dword ptr [rip + 0x8959c7f]
01321FFD c5fc560dfb49d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad149fb]
01322005 c5fc110df349d10a vmovups ymmword ptr [rip + 0xad149f3], ymm1
0132200D c5f856050b4ad10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad14a0b]
01322015 c5f81105034ad10a vmovups xmmword ptr [rip + 0xad14a03], xmm0
0132201D 48093d0c4ad10a or qword ptr [rip + 0xad14a0c], rdi
01322024 800d0d4ad10a10 or byte ptr [rip + 0xad14a0d], 0x10
0132202B 488b054649d10a mov rax, qword ptr [rip + 0xad14946]
01322032 c5fa11903c060000 vmovss dword ptr [rax + 0x63c], xmm2
0132203A c5fa101d524bd10a vmovss xmm3, dword ptr [rip + 0xad14b52]
01322042 c5fa10154e4bd10a vmovss xmm2, dword ptr [rip + 0xad14b4e]
0132204A 4885c0 test rax, rax
0132204D 0f84b6000000 je 0x1322109
01322053 f6056649d10a01 test byte ptr [rip + 0xad14966], 1
0132205A 0f84a9000000 je 0x1322109
01322060 48833d587c0c0900 cmp qword ptr [rip + 0x90c7c58], 0
01322068 0f85df810000 jne 0x132a24d
0132206E 64488b042500000000 mov rax, qword ptr fs:[0]
01322077 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132207E 4885c0 test rax, rax
01322081 7404 je 0x1322087
01322083 48097020 or qword ptr [rax + 0x20], rsi
01322087 48833dd97c0c0900 cmp qword ptr [rip + 0x90c7cd9], 0
0132208F 0f8537820000 jne 0x132a2cc
01322095 64488b042500000000 mov rax, qword ptr fs:[0]
0132209E 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013220A5 4885c0 test rax, rax
013220A8 0f8598820000 jne 0x132a346
013220AE 48833d1a7c0c0900 cmp qword ptr [rip + 0x90c7c1a], 0
013220B6 0f8593820000 jne 0x132a34f
013220BC 64488b042500000000 mov rax, qword ptr fs:[0]
013220C5 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
013220CC 0f84b1820000 je 0x132a383
013220D2 c4e27d1805a19b9508 vbroadcastss ymm0, dword ptr [rip + 0x8959ba1]
013220DB c5fc560d1d49d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad1491d]
013220E3 c5fc110d1549d10a vmovups ymmword ptr [rip + 0xad14915], ymm1
013220EB c5f856052d49d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad1492d]
013220F3 c5f811052549d10a vmovups xmmword ptr [rip + 0xad14925], xmm0
013220FB 48093d2e49d10a or qword ptr [rip + 0xad1492e], rdi
01322102 800d2f49d10a10 or byte ptr [rip + 0xad1492f], 0x10
01322109 488b056848d10a mov rax, qword ptr [rip + 0xad14868]
01322110 c5fa119840060000 vmovss dword ptr [rax + 0x640], xmm3
01322118 4885c0 test rax, rax
0132211B 0f84b6000000 je 0x13221d7
01322121 f6059848d10a01 test byte ptr [rip + 0xad14898], 1
01322128 0f84a9000000 je 0x13221d7
0132212E 48833d8a7b0c0900 cmp qword ptr [rip + 0x90c7b8a], 0
01322136 0f8554830000 jne 0x132a490
0132213C 64488b042500000000 mov rax, qword ptr fs:[0]
01322145 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132214C 4885c0 test rax, rax
0132214F 7404 je 0x1322155
01322151 48097020 or qword ptr [rax + 0x20], rsi
01322155 48833d0b7c0c0900 cmp qword ptr [rip + 0x90c7c0b], 0
0132215D 0f859a830000 jne 0x132a4fd
01322163 64488b042500000000 mov rax, qword ptr fs:[0]
0132216C 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01322173 4885c0 test rax, rax
01322176 0f85e9830000 jne 0x132a565
0132217C 48833d4c7b0c0900 cmp qword ptr [rip + 0x90c7b4c], 0
01322184 0f85e4830000 jne 0x132a56e
0132218A 64488b042500000000 mov rax, qword ptr fs:[0]
01322193 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0132219A 0f84f6830000 je 0x132a596
013221A0 c4e27d1805d39a9508 vbroadcastss ymm0, dword ptr [rip + 0x8959ad3]
013221A9 c5fc560d4f48d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad1484f]
013221B1 c5fc110d4748d10a vmovups ymmword ptr [rip + 0xad14847], ymm1
013221B9 c5f856055f48d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad1485f]
013221C1 c5f811055748d10a vmovups xmmword ptr [rip + 0xad14857], xmm0
013221C9 48093d6048d10a or qword ptr [rip + 0xad14860], rdi
013221D0 800d6148d10a10 or byte ptr [rip + 0xad14861], 0x10
013221D7 488b059a47d10a mov rax, qword ptr [rip + 0xad1479a]
013221DE c5fa119044060000 vmovss dword ptr [rax + 0x644], xmm2
013221E6 c5fa101d9a8c470c vmovss xmm3, dword ptr [rip + 0xc478c9a]
013221EE c5fa1015968c470c vmovss xmm2, dword ptr [rip + 0xc478c96]
013221F6 4885c0 test rax, rax
013221F9 0f84b6000000 je 0x13222b5
013221FF f605ba47d10a01 test byte ptr [rip + 0xad147ba], 1
01322206 0f84a9000000 je 0x13222b5
0132220C 48833dac7a0c0900 cmp qword ptr [rip + 0x90c7aac], 0
01322214 0f857d840000 jne 0x132a697
0132221A 64488b042500000000 mov rax, qword ptr fs:[0]
01322223 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132222A 4885c0 test rax, rax
0132222D 7404 je 0x1322233
0132222F 48097020 or qword ptr [rax + 0x20], rsi
01322233 48833d2d7b0c0900 cmp qword ptr [rip + 0x90c7b2d], 0
0132223B 0f85d5840000 jne 0x132a716
01322241 64488b042500000000 mov rax, qword ptr fs:[0]
0132224A 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01322251 4885c0 test rax, rax
01322254 0f8536850000 jne 0x132a790
0132225A 48833d6e7a0c0900 cmp qword ptr [rip + 0x90c7a6e], 0
01322262 0f8531850000 jne 0x132a799
01322268 64488b042500000000 mov rax, qword ptr fs:[0]
01322271 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01322278 0f844f850000 je 0x132a7cd
0132227E c4e27d1805f5999508 vbroadcastss ymm0, dword ptr [rip + 0x89599f5]
01322287 c5fc560d7147d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad14771]
0132228F c5fc110d6947d10a vmovups ymmword ptr [rip + 0xad14769], ymm1
01322297 c5f856058147d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad14781]
0132229F c5f811057947d10a vmovups xmmword ptr [rip + 0xad14779], xmm0
013222A7 48093d8247d10a or qword ptr [rip + 0xad14782], rdi
013222AE 800d8347d10a10 or byte ptr [rip + 0xad14783], 0x10
013222B5 488b05bc46d10a mov rax, qword ptr [rip + 0xad146bc]
013222BC c5fa119848060000 vmovss dword ptr [rax + 0x648], xmm3
013222C4 4885c0 test rax, rax
013222C7 0f84b6000000 je 0x1322383
013222CD f605ec46d10a01 test byte ptr [rip + 0xad146ec], 1
013222D4 0f84a9000000 je 0x1322383
013222DA 48833dde790c0900 cmp qword ptr [rip + 0x90c79de], 0
013222E2 0f85f2850000 jne 0x132a8da
013222E8 64488b042500000000 mov rax, qword ptr fs:[0]
013222F1 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013222F8 4885c0 test rax, rax
013222FB 7404 je 0x1322301
013222FD 48097020 or qword ptr [rax + 0x20], rsi
01322301 48833d5f7a0c0900 cmp qword ptr [rip + 0x90c7a5f], 0
01322309 0f8538860000 jne 0x132a947
0132230F 64488b042500000000 mov rax, qword ptr fs:[0]
01322318 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132231F 4885c0 test rax, rax
01322322 0f8587860000 jne 0x132a9af
01322328 48833da0790c0900 cmp qword ptr [rip + 0x90c79a0], 0
01322330 0f8582860000 jne 0x132a9b8
01322336 64488b042500000000 mov rax, qword ptr fs:[0]
0132233F 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01322346 0f8494860000 je 0x132a9e0
0132234C c4e27d180527999508 vbroadcastss ymm0, dword ptr [rip + 0x8959927]
01322355 c5fc560da346d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad146a3]
0132235D c5fc110d9b46d10a vmovups ymmword ptr [rip + 0xad1469b], ymm1
01322365 c5f85605b346d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad146b3]
0132236D c5f81105ab46d10a vmovups xmmword ptr [rip + 0xad146ab], xmm0
01322375 48093db446d10a or qword ptr [rip + 0xad146b4], rdi
0132237C 800db546d10a10 or byte ptr [rip + 0xad146b5], 0x10
01322383 488b05ee45d10a mov rax, qword ptr [rip + 0xad145ee]
0132238A c5fa11904c060000 vmovss dword ptr [rax + 0x64c], xmm2
01322392 c5fa101d1af95f09 vmovss xmm3, dword ptr [rip + 0x95ff91a]
0132239A c5fa101516f95f09 vmovss xmm2, dword ptr [rip + 0x95ff916]
013223A2 4885c0 test rax, rax
013223A5 0f84b6000000 je 0x1322461
013223AB f6050e46d10a01 test byte ptr [rip + 0xad1460e], 1
013223B2 0f84a9000000 je 0x1322461
013223B8 48833d00790c0900 cmp qword ptr [rip + 0x90c7900], 0
013223C0 0f851b870000 jne 0x132aae1
013223C6 64488b042500000000 mov rax, qword ptr fs:[0]
013223CF 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013223D6 4885c0 test rax, rax
013223D9 7404 je 0x13223df
013223DB 48097020 or qword ptr [rax + 0x20], rsi
013223DF 48833d81790c0900 cmp qword ptr [rip + 0x90c7981], 0
013223E7 0f8573870000 jne 0x132ab60
013223ED 64488b042500000000 mov rax, qword ptr fs:[0]
013223F6 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013223FD 4885c0 test rax, rax
01322400 0f85d4870000 jne 0x132abda
01322406 48833dc2780c0900 cmp qword ptr [rip + 0x90c78c2], 0
0132240E 0f85cf870000 jne 0x132abe3
01322414 64488b042500000000 mov rax, qword ptr fs:[0]
0132241D 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01322424 0f84ed870000 je 0x132ac17
0132242A c4e27d180549989508 vbroadcastss ymm0, dword ptr [rip + 0x8959849]
01322433 c5fc560dc545d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad145c5]
0132243B c5fc110dbd45d10a vmovups ymmword ptr [rip + 0xad145bd], ymm1
01322443 c5f85605d545d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad145d5]
0132244B c5f81105cd45d10a vmovups xmmword ptr [rip + 0xad145cd], xmm0
01322453 48093dd645d10a or qword ptr [rip + 0xad145d6], rdi
0132245A 800dd745d10a10 or byte ptr [rip + 0xad145d7], 0x10
01322461 488b051045d10a mov rax, qword ptr [rip + 0xad14510]
01322468 c5fa119850060000 vmovss dword ptr [rax + 0x650], xmm3
01322470 4885c0 test rax, rax
01322473 0f84b6000000 je 0x132252f
01322479 f6054045d10a01 test byte ptr [rip + 0xad14540], 1
01322480 0f84a9000000 je 0x132252f
01322486 48833d32780c0900 cmp qword ptr [rip + 0x90c7832], 0
0132248E 0f8590880000 jne 0x132ad24
01322494 64488b042500000000 mov rax, qword ptr fs:[0]
0132249D 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013224A4 4885c0 test rax, rax
013224A7 7404 je 0x13224ad
013224A9 48097020 or qword ptr [rax + 0x20], rsi
013224AD 48833db3780c0900 cmp qword ptr [rip + 0x90c78b3], 0
013224B5 0f85d6880000 jne 0x132ad91
013224BB 64488b042500000000 mov rax, qword ptr fs:[0]
013224C4 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013224CB 4885c0 test rax, rax
013224CE 0f8525890000 jne 0x132adf9
013224D4 48833df4770c0900 cmp qword ptr [rip + 0x90c77f4], 0
013224DC 0f8520890000 jne 0x132ae02
013224E2 64488b042500000000 mov rax, qword ptr fs:[0]
013224EB 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
013224F2 0f8432890000 je 0x132ae2a
013224F8 c4e27d18057b979508 vbroadcastss ymm0, dword ptr [rip + 0x895977b]
01322501 c5fc560df744d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad144f7]
01322509 c5fc110def44d10a vmovups ymmword ptr [rip + 0xad144ef], ymm1
01322511 c5f856050745d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad14507]
01322519 c5f81105ff44d10a vmovups xmmword ptr [rip + 0xad144ff], xmm0
01322521 48093d0845d10a or qword ptr [rip + 0xad14508], rdi
01322528 800d0945d10a10 or byte ptr [rip + 0xad14509], 0x10
0132252F 488b0d4244d10a mov rcx, qword ptr [rip + 0xad14442]
01322536 4c8d057391a000 lea r8, [rip + 0xa09173]
0132253D c5fa119154060000 vmovss dword ptr [rcx + 0x654], xmm2
01322545 c5fa10056ff75f09 vmovss xmm0, dword ptr [rip + 0x95ff76f]
0132254D c5fa100d3f8b470c vmovss xmm1, dword ptr [rip + 0xc478b3f]
01322555 488b05b4cf440d mov rax, qword ptr [rip + 0xd44cfb4]
0132255C c5fa10252c8b470c vmovss xmm4, dword ptr [rip + 0xc478b2c]
01322564 488b4008 mov rax, qword ptr [rax + 8]
01322568 c5f25cf0 vsubss xmm6, xmm1, xmm0
0132256C c4e2799935238b470c vfmadd132ss xmm6, xmm0, dword ptr [rip + 0xc478b23]
01322575 c5fa100543f75f09 vmovss xmm0, dword ptr [rip + 0x95ff743]
0132257D c5fa100d178b470c vmovss xmm1, dword ptr [rip + 0xc478b17]
01322585 488b10 mov rdx, qword ptr [rax]
01322588 488b5250 mov rdx, qword ptr [rdx + 0x50]
0132258C c5f25cc8 vsubss xmm1, xmm1, xmm0
01322590 c4e279990d078b470c vfmadd132ss xmm1, xmm0, dword ptr [rip + 0xc478b07]
01322599 c5fa1005fb45d10a vmovss xmm0, dword ptr [rip + 0xad145fb]
013225A1 4c39c2 cmp rdx, r8
013225A4 0f8581890000 jne 0x132af2b
013225AA 480508080000 add rax, 0x808
013225B0 83b87004000000 cmp dword ptr [rax + 0x470], 0
013225B7 c5e857d2 vxorps xmm2, xmm2, xmm2
013225BB c5e057db vxorps xmm3, xmm3, xmm3
013225BF c5d057ed vxorps xmm5, xmm5, xmm5
013225C3 740c je 0x13225d1
013225C5 c5f828d0 vmovaps xmm2, xmm0
013225C9 c5f828d9 vmovaps xmm3, xmm1
013225CD c5f828ee vmovaps xmm5, xmm6
013225D1 803de843d10a01 cmp byte ptr [rip + 0xad143e8], 1
013225D8 0f85b2000000 jne 0x1322690
013225DE 4885c9 test rcx, rcx
013225E1 0f84a9000000 je 0x1322690
013225E7 48833dd1760c0900 cmp qword ptr [rip + 0x90c76d1], 0
013225EF 0f8589890000 jne 0x132af7e
013225F5 64488b042500000000 mov rax, qword ptr fs:[0]
013225FE 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01322605 4885c0 test rax, rax
01322608 7404 je 0x132260e
0132260A 48097020 or qword ptr [rax + 0x20], rsi
0132260E 48833d52770c0900 cmp qword ptr [rip + 0x90c7752], 0
01322616 0f85058a0000 jne 0x132b021
0132261C 64488b042500000000 mov rax, qword ptr fs:[0]
01322625 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132262C 4885c0 test rax, rax
0132262F 0f858a8a0000 jne 0x132b0bf
01322635 48833d93760c0900 cmp qword ptr [rip + 0x90c7693], 0
0132263D 0f85858a0000 jne 0x132b0c8
01322643 64488b042500000000 mov rax, qword ptr fs:[0]
0132264C 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01322653 0f84bb8a0000 je 0x132b114
01322659 c4e27d18051a969508 vbroadcastss ymm0, dword ptr [rip + 0x895961a]
01322662 c5fc560d9643d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad14396]
0132266A c5fc110d8e43d10a vmovups ymmword ptr [rip + 0xad1438e], ymm1
01322672 c5f85605a643d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad143a6]
0132267A c5f811059e43d10a vmovups xmmword ptr [rip + 0xad1439e], xmm0
01322682 48093da743d10a or qword ptr [rip + 0xad143a7], rdi
01322689 800da843d10a10 or byte ptr [rip + 0xad143a8], 0x10
01322690 488b05e142d10a mov rax, qword ptr [rip + 0xad142e1]
01322697 c5fa11a058060000 vmovss dword ptr [rax + 0x658], xmm4
0132269F c5d259e5 vmulss xmm4, xmm5, xmm5
013226A3 4885c0 test rax, rax
013226A6 0f84b6000000 je 0x1322762
013226AC f6050d43d10a01 test byte ptr [rip + 0xad1430d], 1
013226B3 0f84a9000000 je 0x1322762
013226B9 48833dff750c0900 cmp qword ptr [rip + 0x90c75ff], 0
013226C1 0f85728b0000 jne 0x132b239
013226C7 64488b042500000000 mov rax, qword ptr fs:[0]
013226D0 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013226D7 4885c0 test rax, rax
013226DA 7404 je 0x13226e0
013226DC 48097020 or qword ptr [rax + 0x20], rsi
013226E0 48833d80760c0900 cmp qword ptr [rip + 0x90c7680], 0
013226E8 0f85dc8b0000 jne 0x132b2ca
013226EE 64488b042500000000 mov rax, qword ptr fs:[0]
013226F7 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013226FE 4885c0 test rax, rax
01322701 0f854f8c0000 jne 0x132b356
01322707 48833dc1750c0900 cmp qword ptr [rip + 0x90c75c1], 0
0132270F 0f854a8c0000 jne 0x132b35f
01322715 64488b042500000000 mov rax, qword ptr fs:[0]
0132271E 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01322725 0f84748c0000 je 0x132b39f
0132272B c4e27d180548959508 vbroadcastss ymm0, dword ptr [rip + 0x8959548]
01322734 c5fc560dc442d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad142c4]
0132273C c5fc110dbc42d10a vmovups ymmword ptr [rip + 0xad142bc], ymm1
01322744 c5f85605d442d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad142d4]
0132274C c5f81105cc42d10a vmovups xmmword ptr [rip + 0xad142cc], xmm0
01322754 48093dd542d10a or qword ptr [rip + 0xad142d5], rdi
0132275B 800dd642d10a10 or byte ptr [rip + 0xad142d6], 0x10
01322762 488b050f42d10a mov rax, qword ptr [rip + 0xad1420f]
01322769 c5e259db vmulss xmm3, xmm3, xmm3
0132276D c5fa11a05c060000 vmovss dword ptr [rax + 0x65c], xmm4
01322775 4885c0 test rax, rax
01322778 0f84b6000000 je 0x1322834
0132277E f6053b42d10a01 test byte ptr [rip + 0xad1423b], 1
01322785 0f84a9000000 je 0x1322834
0132278B 48833d2d750c0900 cmp qword ptr [rip + 0x90c752d], 0
01322793 0f851f8d0000 jne 0x132b4b8
01322799 64488b042500000000 mov rax, qword ptr fs:[0]
013227A2 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013227A9 4885c0 test rax, rax
013227AC 7404 je 0x13227b2
013227AE 48097020 or qword ptr [rax + 0x20], rsi
013227B2 48833dae750c0900 cmp qword ptr [rip + 0x90c75ae], 0
013227BA 0f85778d0000 jne 0x132b537
013227C0 64488b042500000000 mov rax, qword ptr fs:[0]
013227C9 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013227D0 4885c0 test rax, rax
013227D3 0f85d88d0000 jne 0x132b5b1
013227D9 48833def740c0900 cmp qword ptr [rip + 0x90c74ef], 0
013227E1 0f85d38d0000 jne 0x132b5ba
013227E7 64488b042500000000 mov rax, qword ptr fs:[0]
013227F0 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
013227F7 0f84f18d0000 je 0x132b5ee
013227FD c4e27d180576949508 vbroadcastss ymm0, dword ptr [rip + 0x8959476]
01322806 c5fc560df241d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad141f2]
0132280E c5fc110dea41d10a vmovups ymmword ptr [rip + 0xad141ea], ymm1
01322816 c5f856050242d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad14202]
0132281E c5f81105fa41d10a vmovups xmmword ptr [rip + 0xad141fa], xmm0
01322826 48093d0342d10a or qword ptr [rip + 0xad14203], rdi
0132282D 800d0442d10a10 or byte ptr [rip + 0xad14204], 0x10
01322834 488b053d41d10a mov rax, qword ptr [rip + 0xad1413d]
0132283B c5ea59d2 vmulss xmm2, xmm2, xmm2
0132283F c5fa119860060000 vmovss dword ptr [rax + 0x660], xmm3
01322847 4885c0 test rax, rax
0132284A 0f84b6000000 je 0x1322906
01322850 f6056941d10a01 test byte ptr [rip + 0xad14169], 1
01322857 0f84a9000000 je 0x1322906
0132285D 48833d5b740c0900 cmp qword ptr [rip + 0x90c745b], 0
01322865 0f85908e0000 jne 0x132b6fb
0132286B 64488b042500000000 mov rax, qword ptr fs:[0]
01322874 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132287B 4885c0 test rax, rax
0132287E 7404 je 0x1322884
01322880 48097020 or qword ptr [rax + 0x20], rsi
01322884 48833ddc740c0900 cmp qword ptr [rip + 0x90c74dc], 0
0132288C 0f85d68e0000 jne 0x132b768
01322892 64488b042500000000 mov rax, qword ptr fs:[0]
0132289B 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013228A2 4885c0 test rax, rax
013228A5 0f85258f0000 jne 0x132b7d0
013228AB 48833d1d740c0900 cmp qword ptr [rip + 0x90c741d], 0
013228B3 0f85208f0000 jne 0x132b7d9
013228B9 64488b042500000000 mov rax, qword ptr fs:[0]
013228C2 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
013228C9 0f84328f0000 je 0x132b801
013228CF c4e27d1805a4939508 vbroadcastss ymm0, dword ptr [rip + 0x89593a4]
013228D8 c5fc560d2041d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad14120]
013228E0 c5fc110d1841d10a vmovups ymmword ptr [rip + 0xad14118], ymm1
013228E8 c5f856053041d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad14130]
013228F0 c5f811052841d10a vmovups xmmword ptr [rip + 0xad14128], xmm0
013228F8 48093d3141d10a or qword ptr [rip + 0xad14131], rdi
013228FF 800d3241d10a10 or byte ptr [rip + 0xad14132], 0x10
01322906 488b056b40d10a mov rax, qword ptr [rip + 0xad1406b]
0132290D c5fa119064060000 vmovss dword ptr [rax + 0x664], xmm2
01322915 4885c0 test rax, rax
01322918 0f84b6000000 je 0x13229d4
0132291E f6059b40d10a01 test byte ptr [rip + 0xad1409b], 1
01322925 0f84a9000000 je 0x13229d4
0132292B 48833d8d730c0900 cmp qword ptr [rip + 0x90c738d], 0
01322933 0f85c98f0000 jne 0x132b902
01322939 64488b042500000000 mov rax, qword ptr fs:[0]
01322942 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01322949 4885c0 test rax, rax
0132294C 7404 je 0x1322952
0132294E 48097020 or qword ptr [rax + 0x20], rsi
01322952 48833d0e740c0900 cmp qword ptr [rip + 0x90c740e], 0
0132295A 0f8500900000 jne 0x132b960
01322960 64488b042500000000 mov rax, qword ptr fs:[0]
01322969 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01322970 4885c0 test rax, rax
01322973 0f8540900000 jne 0x132b9b9
01322979 48833d4f730c0900 cmp qword ptr [rip + 0x90c734f], 0
01322981 0f853b900000 jne 0x132b9c2
01322987 64488b042500000000 mov rax, qword ptr fs:[0]
01322990 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01322997 0f8443900000 je 0x132b9e0
0132299D c4e27d1805d6929508 vbroadcastss ymm0, dword ptr [rip + 0x89592d6]
013229A6 c5fc560d5240d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad14052]
013229AE c5fc110d4a40d10a vmovups ymmword ptr [rip + 0xad1404a], ymm1
013229B6 c5f856056240d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad14062]
013229BE c5f811055a40d10a vmovups xmmword ptr [rip + 0xad1405a], xmm0
013229C6 48093d6340d10a or qword ptr [rip + 0xad14063], rdi
013229CD 800d6440d10a10 or byte ptr [rip + 0xad14064], 0x10
013229D4 c5fa1005c441d10a vmovss xmm0, dword ptr [rip + 0xad141c4]
013229DC c5fa59059cb89508 vmulss xmm0, xmm0, dword ptr [rip + 0x895b89c]
013229E4 488b058d3fd10a mov rax, qword ptr [rip + 0xad13f8d]
013229EB c5fa118068060000 vmovss dword ptr [rax + 0x668], xmm0
013229F3 4885c0 test rax, rax
013229F6 0f84b6000000 je 0x1322ab2
013229FC f605bd3fd10a01 test byte ptr [rip + 0xad13fbd], 1
01322A03 0f84a9000000 je 0x1322ab2
01322A09 48833daf720c0900 cmp qword ptr [rip + 0x90c72af], 0
01322A11 0f85c0900000 jne 0x132bad7
01322A17 64488b042500000000 mov rax, qword ptr fs:[0]
01322A20 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01322A27 4885c0 test rax, rax
01322A2A 7404 je 0x1322a30
01322A2C 48097020 or qword ptr [rax + 0x20], rsi
01322A30 48833d30730c0900 cmp qword ptr [rip + 0x90c7330], 0
01322A38 0f85f7900000 jne 0x132bb35
01322A3E 64488b042500000000 mov rax, qword ptr fs:[0]
01322A47 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01322A4E 4885c0 test rax, rax
01322A51 0f8537910000 jne 0x132bb8e
01322A57 48833d71720c0900 cmp qword ptr [rip + 0x90c7271], 0
01322A5F 0f8532910000 jne 0x132bb97
01322A65 64488b042500000000 mov rax, qword ptr fs:[0]
01322A6E 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01322A75 0f843a910000 je 0x132bbb5
01322A7B c4e27d1805f8919508 vbroadcastss ymm0, dword ptr [rip + 0x89591f8]
01322A84 c5fc560d743fd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad13f74]
01322A8C c5fc110d6c3fd10a vmovups ymmword ptr [rip + 0xad13f6c], ymm1
01322A94 c5f85605843fd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad13f84]
01322A9C c5f811057c3fd10a vmovups xmmword ptr [rip + 0xad13f7c], xmm0
01322AA4 48093d853fd10a or qword ptr [rip + 0xad13f85], rdi
01322AAB 800d863fd10a10 or byte ptr [rip + 0xad13f86], 0x10
01322AB2 c5fa1005ea40d10a vmovss xmm0, dword ptr [rip + 0xad140ea]
01322ABA c5fa5905beb79508 vmulss xmm0, xmm0, dword ptr [rip + 0x895b7be]
01322AC2 488b05af3ed10a mov rax, qword ptr [rip + 0xad13eaf]
01322AC9 c5fa11806c060000 vmovss dword ptr [rax + 0x66c], xmm0
01322AD1 4885c0 test rax, rax
01322AD4 0f84b6000000 je 0x1322b90
01322ADA f605df3ed10a01 test byte ptr [rip + 0xad13edf], 1
01322AE1 0f84a9000000 je 0x1322b90
01322AE7 48833dd1710c0900 cmp qword ptr [rip + 0x90c71d1], 0
01322AEF 0f85b7910000 jne 0x132bcac
01322AF5 64488b042500000000 mov rax, qword ptr fs:[0]
01322AFE 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01322B05 4885c0 test rax, rax
01322B08 7404 je 0x1322b0e
01322B0A 48097020 or qword ptr [rax + 0x20], rsi
01322B0E 48833d52720c0900 cmp qword ptr [rip + 0x90c7252], 0
01322B16 0f85ee910000 jne 0x132bd0a
01322B1C 64488b042500000000 mov rax, qword ptr fs:[0]
01322B25 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01322B2C 4885c0 test rax, rax
01322B2F 0f852e920000 jne 0x132bd63
01322B35 48833d93710c0900 cmp qword ptr [rip + 0x90c7193], 0
01322B3D 0f8529920000 jne 0x132bd6c
01322B43 64488b042500000000 mov rax, qword ptr fs:[0]
01322B4C 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01322B53 0f8431920000 je 0x132bd8a
01322B59 c4e27d18051a919508 vbroadcastss ymm0, dword ptr [rip + 0x895911a]
01322B62 c5fc560d963ed10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad13e96]
01322B6A c5fc110d8e3ed10a vmovups ymmword ptr [rip + 0xad13e8e], ymm1
01322B72 c5f85605a63ed10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad13ea6]
01322B7A c5f811059e3ed10a vmovups xmmword ptr [rip + 0xad13e9e], xmm0
01322B82 48093da73ed10a or qword ptr [rip + 0xad13ea7], rdi
01322B89 800da83ed10a10 or byte ptr [rip + 0xad13ea8], 0x10
01322B90 c5fa10052cf15f09 vmovss xmm0, dword ptr [rip + 0x95ff12c]
01322B98 c5fa5905e0b69508 vmulss xmm0, xmm0, dword ptr [rip + 0x895b6e0]
01322BA0 488b05d13dd10a mov rax, qword ptr [rip + 0xad13dd1]
01322BA7 c5fa118070060000 vmovss dword ptr [rax + 0x670], xmm0
01322BAF 4885c0 test rax, rax
01322BB2 0f84b6000000 je 0x1322c6e
01322BB8 f605013ed10a01 test byte ptr [rip + 0xad13e01], 1
01322BBF 0f84a9000000 je 0x1322c6e
01322BC5 48833df3700c0900 cmp qword ptr [rip + 0x90c70f3], 0
01322BCD 0f85ae920000 jne 0x132be81
01322BD3 64488b042500000000 mov rax, qword ptr fs:[0]
01322BDC 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01322BE3 4885c0 test rax, rax
01322BE6 7404 je 0x1322bec
01322BE8 48097020 or qword ptr [rax + 0x20], rsi
01322BEC 48833d74710c0900 cmp qword ptr [rip + 0x90c7174], 0
01322BF4 0f85e5920000 jne 0x132bedf
01322BFA 64488b042500000000 mov rax, qword ptr fs:[0]
01322C03 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01322C0A 4885c0 test rax, rax
01322C0D 0f8525930000 jne 0x132bf38
01322C13 48833db5700c0900 cmp qword ptr [rip + 0x90c70b5], 0
01322C1B 0f8520930000 jne 0x132bf41
01322C21 64488b042500000000 mov rax, qword ptr fs:[0]
01322C2A 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01322C31 0f8428930000 je 0x132bf5f
01322C37 c4e27d18053c909508 vbroadcastss ymm0, dword ptr [rip + 0x895903c]
01322C40 c5fc560db83dd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad13db8]
01322C48 c5fc110db03dd10a vmovups ymmword ptr [rip + 0xad13db0], ymm1
01322C50 c5f85605c83dd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad13dc8]
01322C58 c5f81105c03dd10a vmovups xmmword ptr [rip + 0xad13dc0], xmm0
01322C60 48093dc93dd10a or qword ptr [rip + 0xad13dc9], rdi
01322C67 800dca3dd10a10 or byte ptr [rip + 0xad13dca], 0x10
01322C6E c5fa1005323fd10a vmovss xmm0, dword ptr [rip + 0xad13f32]
01322C76 c5fa590502b69508 vmulss xmm0, xmm0, dword ptr [rip + 0x895b602]
01322C7E 488b05f33cd10a mov rax, qword ptr [rip + 0xad13cf3]
01322C85 c5fa10154f769508 vmovss xmm2, dword ptr [rip + 0x895764f]
01322C8D c5fa118074060000 vmovss dword ptr [rax + 0x674], xmm0
01322C95 c5ea5e1d33f05f09 vdivss xmm3, xmm2, dword ptr [rip + 0x95ff033]
01322C9D c5fa102d23f05f09 vmovss xmm5, dword ptr [rip + 0x95ff023]
01322CA5 c5fa10251ff05f09 vmovss xmm4, dword ptr [rip + 0x95ff01f]
01322CAD 4885c0 test rax, rax
01322CB0 0f84b6000000 je 0x1322d6c
01322CB6 f605033dd10a01 test byte ptr [rip + 0xad13d03], 1
01322CBD 0f84a9000000 je 0x1322d6c
01322CC3 48833df56f0c0900 cmp qword ptr [rip + 0x90c6ff5], 0
01322CCB 0f8585930000 jne 0x132c056
01322CD1 64488b042500000000 mov rax, qword ptr fs:[0]
01322CDA 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01322CE1 4885c0 test rax, rax
01322CE4 7404 je 0x1322cea
01322CE6 48097020 or qword ptr [rax + 0x20], rsi
01322CEA 48833d76700c0900 cmp qword ptr [rip + 0x90c7076], 0
01322CF2 0f85ff930000 jne 0x132c0f7
01322CF8 64488b042500000000 mov rax, qword ptr fs:[0]
01322D01 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01322D08 4885c0 test rax, rax
01322D0B 0f8582940000 jne 0x132c193
01322D11 48833db76f0c0900 cmp qword ptr [rip + 0x90c6fb7], 0
01322D19 0f857d940000 jne 0x132c19c
01322D1F 64488b042500000000 mov rax, qword ptr fs:[0]
01322D28 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01322D2F 0f84af940000 je 0x132c1e4
01322D35 c4e27d18053e8f9508 vbroadcastss ymm0, dword ptr [rip + 0x8958f3e]
01322D3E c5fc560dba3cd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad13cba]
01322D46 c5fc110db23cd10a vmovups ymmword ptr [rip + 0xad13cb2], ymm1
01322D4E c5f85605ca3cd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad13cca]
01322D56 c5f81105c23cd10a vmovups xmmword ptr [rip + 0xad13cc2], xmm0
01322D5E 48093dcb3cd10a or qword ptr [rip + 0xad13ccb], rdi
01322D65 800dcc3cd10a10 or byte ptr [rip + 0xad13ccc], 0x10
01322D6C 488b05053cd10a mov rax, qword ptr [rip + 0xad13c05]
01322D73 c5fa11a878060000 vmovss dword ptr [rax + 0x678], xmm5
01322D7B 4885c0 test rax, rax
01322D7E 0f84b6000000 je 0x1322e3a
01322D84 f605353cd10a01 test byte ptr [rip + 0xad13c35], 1
01322D8B 0f84a9000000 je 0x1322e3a
01322D91 48833d276f0c0900 cmp qword ptr [rip + 0x90c6f27], 0
01322D99 0f8566950000 jne 0x132c305
01322D9F 64488b042500000000 mov rax, qword ptr fs:[0]
01322DA8 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01322DAF 4885c0 test rax, rax
01322DB2 7404 je 0x1322db8
01322DB4 48097020 or qword ptr [rax + 0x20], rsi
01322DB8 48833da86f0c0900 cmp qword ptr [rip + 0x90c6fa8], 0
01322DC0 0f85ce950000 jne 0x132c394
01322DC6 64488b042500000000 mov rax, qword ptr fs:[0]
01322DCF 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01322DD6 4885c0 test rax, rax
01322DD9 0f853f960000 jne 0x132c41e
01322DDF 48833de96e0c0900 cmp qword ptr [rip + 0x90c6ee9], 0
01322DE7 0f853a960000 jne 0x132c427
01322DED 64488b042500000000 mov rax, qword ptr fs:[0]
01322DF6 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01322DFD 0f8460960000 je 0x132c463
01322E03 c4e27d1805708e9508 vbroadcastss ymm0, dword ptr [rip + 0x8958e70]
01322E0C c5fc560dec3bd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad13bec]
01322E14 c5fc110de43bd10a vmovups ymmword ptr [rip + 0xad13be4], ymm1
01322E1C c5f85605fc3bd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad13bfc]
01322E24 c5f81105f43bd10a vmovups xmmword ptr [rip + 0xad13bf4], xmm0
01322E2C 48093dfd3bd10a or qword ptr [rip + 0xad13bfd], rdi
01322E33 800dfe3bd10a10 or byte ptr [rip + 0xad13bfe], 0x10
01322E3A 488b05373bd10a mov rax, qword ptr [rip + 0xad13b37]
01322E41 c5fa11a07c060000 vmovss dword ptr [rax + 0x67c], xmm4
01322E49 4885c0 test rax, rax
01322E4C 0f84b6000000 je 0x1322f08
01322E52 f605673bd10a01 test byte ptr [rip + 0xad13b67], 1
01322E59 0f84a9000000 je 0x1322f08
01322E5F 48833d596e0c0900 cmp qword ptr [rip + 0x90c6e59], 0
01322E67 0f850b970000 jne 0x132c578
01322E6D 64488b042500000000 mov rax, qword ptr fs:[0]
01322E76 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01322E7D 4885c0 test rax, rax
01322E80 7404 je 0x1322e86
01322E82 48097020 or qword ptr [rax + 0x20], rsi
01322E86 48833dda6e0c0900 cmp qword ptr [rip + 0x90c6eda], 0
01322E8E 0f8561970000 jne 0x132c5f5
01322E94 64488b042500000000 mov rax, qword ptr fs:[0]
01322E9D 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01322EA4 4885c0 test rax, rax
01322EA7 0f85c0970000 jne 0x132c66d
01322EAD 48833d1b6e0c0900 cmp qword ptr [rip + 0x90c6e1b], 0
01322EB5 0f85bb970000 jne 0x132c676
01322EBB 64488b042500000000 mov rax, qword ptr fs:[0]
01322EC4 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01322ECB 0f84d5970000 je 0x132c6a6
01322ED1 c4e27d1805a28d9508 vbroadcastss ymm0, dword ptr [rip + 0x8958da2]
01322EDA c5fc560d1e3bd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad13b1e]
01322EE2 c5fc110d163bd10a vmovups ymmword ptr [rip + 0xad13b16], ymm1
01322EEA c5f856052e3bd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad13b2e]
01322EF2 c5f81105263bd10a vmovups xmmword ptr [rip + 0xad13b26], xmm0
01322EFA 48093d2f3bd10a or qword ptr [rip + 0xad13b2f], rdi
01322F01 800d303bd10a10 or byte ptr [rip + 0xad13b30], 0x10
01322F08 488b05693ad10a mov rax, qword ptr [rip + 0xad13a69]
01322F0F c5fa119880060000 vmovss dword ptr [rax + 0x680], xmm3
01322F17 4885c0 test rax, rax
01322F1A 0f84b6000000 je 0x1322fd6
01322F20 f605993ad10a01 test byte ptr [rip + 0xad13a99], 1
01322F27 0f84a9000000 je 0x1322fd6
01322F2D 48833d8b6d0c0900 cmp qword ptr [rip + 0x90c6d8b], 0
01322F35 0f8574980000 jne 0x132c7af
01322F3B 64488b042500000000 mov rax, qword ptr fs:[0]
01322F44 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01322F4B 4885c0 test rax, rax
01322F4E 7404 je 0x1322f54
01322F50 48097020 or qword ptr [rax + 0x20], rsi
01322F54 48833d0c6e0c0900 cmp qword ptr [rip + 0x90c6e0c], 0
01322F5C 0f85bb980000 jne 0x132c81d
01322F62 64488b042500000000 mov rax, qword ptr fs:[0]
01322F6B 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01322F72 4885c0 test rax, rax
01322F75 0f850b990000 jne 0x132c886
01322F7B 48833d4d6d0c0900 cmp qword ptr [rip + 0x90c6d4d], 0
01322F83 0f8506990000 jne 0x132c88f
01322F89 64488b042500000000 mov rax, qword ptr fs:[0]
01322F92 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01322F99 0f8416990000 je 0x132c8b5
01322F9F c4e27d1805d48c9508 vbroadcastss ymm0, dword ptr [rip + 0x8958cd4]
01322FA8 c5fc560d503ad10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad13a50]
01322FB0 c5fc110d483ad10a vmovups ymmword ptr [rip + 0xad13a48], ymm1
01322FB8 c5f85605603ad10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad13a60]
01322FC0 c5f81105583ad10a vmovups xmmword ptr [rip + 0xad13a58], xmm0
01322FC8 48093d613ad10a or qword ptr [rip + 0xad13a61], rdi
01322FCF 800d623ad10a10 or byte ptr [rip + 0xad13a62], 0x10
01322FD6 c5fa1005ce3bd10a vmovss xmm0, dword ptr [rip + 0xad13bce]
01322FDE 488b059339d10a mov rax, qword ptr [rip + 0xad13993]
01322FE5 c5fa118084060000 vmovss dword ptr [rax + 0x684], xmm0
01322FED 4885c0 test rax, rax
01322FF0 0f84b6000000 je 0x13230ac
01322FF6 f605c339d10a01 test byte ptr [rip + 0xad139c3], 1
01322FFD 0f84a9000000 je 0x13230ac
01323003 48833db56c0c0900 cmp qword ptr [rip + 0x90c6cb5], 0
0132300B 0f85a3990000 jne 0x132c9b4
01323011 64488b042500000000 mov rax, qword ptr fs:[0]
0132301A 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01323021 4885c0 test rax, rax
01323024 7404 je 0x132302a
01323026 48097020 or qword ptr [rax + 0x20], rsi
0132302A 48833d366d0c0900 cmp qword ptr [rip + 0x90c6d36], 0
01323032 0f85ea990000 jne 0x132ca22
01323038 64488b042500000000 mov rax, qword ptr fs:[0]
01323041 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01323048 4885c0 test rax, rax
0132304B 0f853a9a0000 jne 0x132ca8b
01323051 48833d776c0c0900 cmp qword ptr [rip + 0x90c6c77], 0
01323059 0f85359a0000 jne 0x132ca94
0132305F 64488b042500000000 mov rax, qword ptr fs:[0]
01323068 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0132306F 0f84459a0000 je 0x132caba
01323075 c4e27d1805fe8b9508 vbroadcastss ymm0, dword ptr [rip + 0x8958bfe]
0132307E c5fc560d7a39d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad1397a]
01323086 c5fc110d7239d10a vmovups ymmword ptr [rip + 0xad13972], ymm1
0132308E c5f856058a39d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad1398a]
01323096 c5f811058239d10a vmovups xmmword ptr [rip + 0xad13982], xmm0
0132309E 48093d8b39d10a or qword ptr [rip + 0xad1398b], rdi
013230A5 800d8c39d10a10 or byte ptr [rip + 0xad1398c], 0x10
013230AC c5fa1005fc3ad10a vmovss xmm0, dword ptr [rip + 0xad13afc]
013230B4 488b05bd38d10a mov rax, qword ptr [rip + 0xad138bd]
013230BB c5fa118088060000 vmovss dword ptr [rax + 0x688], xmm0
013230C3 8b1d0bec5f09 mov ebx, dword ptr [rip + 0x95fec0b]
013230C9 4885c0 test rax, rax
013230CC 0f84b6000000 je 0x1323188
013230D2 f605e738d10a01 test byte ptr [rip + 0xad138e7], 1
013230D9 0f84a9000000 je 0x1323188
013230DF 48833dd96b0c0900 cmp qword ptr [rip + 0x90c6bd9], 0
013230E7 0f85cc9a0000 jne 0x132cbb9
013230ED 64488b042500000000 mov rax, qword ptr fs:[0]
013230F6 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013230FD 4885c0 test rax, rax
01323100 7404 je 0x1323106
01323102 48097020 or qword ptr [rax + 0x20], rsi
01323106 48833d5a6c0c0900 cmp qword ptr [rip + 0x90c6c5a], 0
0132310E 0f85139b0000 jne 0x132cc27
01323114 64488b042500000000 mov rax, qword ptr fs:[0]
0132311D 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01323124 4885c0 test rax, rax
01323127 0f85639b0000 jne 0x132cc90
0132312D 48833d9b6b0c0900 cmp qword ptr [rip + 0x90c6b9b], 0
01323135 0f855e9b0000 jne 0x132cc99
0132313B 64488b042500000000 mov rax, qword ptr fs:[0]
01323144 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0132314B 0f846e9b0000 je 0x132ccbf
01323151 c4e27d1805228b9508 vbroadcastss ymm0, dword ptr [rip + 0x8958b22]
0132315A c5fc560d9e38d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad1389e]
01323162 c5fc110d9638d10a vmovups ymmword ptr [rip + 0xad13896], ymm1
0132316A c5f85605ae38d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad138ae]
01323172 c5f81105a638d10a vmovups xmmword ptr [rip + 0xad138a6], xmm0
0132317A 48093daf38d10a or qword ptr [rip + 0xad138af], rdi
01323181 800db038d10a10 or byte ptr [rip + 0xad138b0], 0x10
01323188 488b05e937d10a mov rax, qword ptr [rip + 0xad137e9]
0132318F 899890060000 mov dword ptr [rax + 0x690], ebx
01323195 c5fa10053beb5f09 vmovss xmm0, dword ptr [rip + 0x95feb3b]
0132319D c5fa100d37eb5f09 vmovss xmm1, dword ptr [rip + 0x95feb37]
013231A5 c5fa5cc1 vsubss xmm0, xmm0, xmm1
013231A9 c5ea5ec0 vdivss xmm0, xmm2, xmm0
013231AD c4e27918156a8c9508 vbroadcastss xmm2, dword ptr [rip + 0x8958c6a]
013231B6 c5f057ca vxorps xmm1, xmm1, xmm2
013231BA c5f8291424 vmovaps xmmword ptr [rsp], xmm2
013231BF c5fa59c9 vmulss xmm1, xmm0, xmm1
013231C3 c4e3791dc003 vcvtps2ph xmm0, xmm0, 3
013231C9 c4e3791dc903 vcvtps2ph xmm1, xmm1, 3
013231CF c5f97ec3 vmovd ebx, xmm0
013231D3 c5f9c5c900 vpextrw ecx, xmm1, 0
013231D8 c1e310 shl ebx, 0x10
013231DB 09cb or ebx, ecx
013231DD 4885c0 test rax, rax
013231E0 0f84b6000000 je 0x132329c
013231E6 f605d337d10a01 test byte ptr [rip + 0xad137d3], 1
013231ED 0f84a9000000 je 0x132329c
013231F3 48833dc56a0c0900 cmp qword ptr [rip + 0x90c6ac5], 0
013231FB 0f85bd9b0000 jne 0x132cdbe
01323201 64488b042500000000 mov rax, qword ptr fs:[0]
0132320A 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01323211 4885c0 test rax, rax
01323214 7404 je 0x132321a
01323216 48097020 or qword ptr [rax + 0x20], rsi
0132321A 48833d466b0c0900 cmp qword ptr [rip + 0x90c6b46], 0
01323222 0f85f49b0000 jne 0x132ce1c
01323228 64488b042500000000 mov rax, qword ptr fs:[0]
01323231 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01323238 4885c0 test rax, rax
0132323B 0f852a9c0000 jne 0x132ce6b
01323241 48833d876a0c0900 cmp qword ptr [rip + 0x90c6a87], 0
01323249 0f85259c0000 jne 0x132ce74
0132324F 64488b042500000000 mov rax, qword ptr fs:[0]
01323258 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0132325F 0f84239c0000 je 0x132ce88
01323265 c4e27d58050e8a9508 vpbroadcastd ymm0, dword ptr [rip + 0x8958a0e]
0132326E c5fdeb0d8a37d10a vpor ymm1, ymm0, ymmword ptr [rip + 0xad1378a]
01323276 c5fe7f0d8237d10a vmovdqu ymmword ptr [rip + 0xad13782], ymm1
0132327E c5f9eb059a37d10a vpor xmm0, xmm0, xmmword ptr [rip + 0xad1379a]
01323286 c5fa7f059237d10a vmovdqu xmmword ptr [rip + 0xad13792], xmm0
0132328E 48093d9b37d10a or qword ptr [rip + 0xad1379b], rdi
01323295 800d9c37d10a10 or byte ptr [rip + 0xad1379c], 0x10
0132329C 4c8b35d536d10a mov r14, qword ptr [rip + 0xad136d5]
013232A3 41899efc070000 mov dword ptr [r14 + 0x7fc], ebx
013232AA c5fa10050239d10a vmovss xmm0, dword ptr [rip + 0xad13902]
013232B2 c5fa5905daaf9508 vmulss xmm0, xmm0, dword ptr [rip + 0x895afda]
013232BA e8a156c407 call 0x8f68960
013232BF c5fa100d15709508 vmovss xmm1, dword ptr [rip + 0x8957015]
013232C7 c5fa101d11ea5f09 vmovss xmm3, dword ptr [rip + 0x95fea11]
013232CF c5fa1025298c470c vmovss xmm4, dword ptr [rip + 0xc478c29]
013232D7 c5fa102d05ea5f09 vmovss xmm5, dword ptr [rip + 0x95fea05]
013232DF c5fa103501ea5f09 vmovss xmm6, dword ptr [rip + 0x95fea01]
013232E7 c5fa103dc938d10a vmovss xmm7, dword ptr [rip + 0xad138c9]
013232EF c57a1005f5e95f09 vmovss xmm8, dword ptr [rip + 0x95fe9f5]
013232F7 c57a100dbd38d10a vmovss xmm9, dword ptr [rip + 0xad138bd]
013232FF c57a1015b938d10a vmovss xmm10, dword ptr [rip + 0xad138b9]
01323307 c57a101db538d10a vmovss xmm11, dword ptr [rip + 0xad138b5]
0132330F c57a1025b138d10a vmovss xmm12, dword ptr [rip + 0xad138b1]
01323317 c5e857d2 vxorps xmm2, xmm2, xmm2
0132331B 48ba1000000010000000 movabs rdx, 0x1000000010
01323325 48b90000000000010000 movabs rcx, 0x10000000000
0132332F c5f25dc8 vminss xmm1, xmm1, xmm0
01323333 c5fac2c201 vcmpltss xmm0, xmm0, xmm2
01323338 c5f855d1 vandnps xmm2, xmm0, xmm1
0132333C 4d85f6 test r14, r14
0132333F 0f84b6000000 je 0x13233fb
01323345 f6057436d10a01 test byte ptr [rip + 0xad13674], 1
0132334C 0f84a9000000 je 0x13233fb
01323352 48833d66690c0900 cmp qword ptr [rip + 0x90c6966], 0
0132335A 0f850b9c0000 jne 0x132cf6b
01323360 64488b042500000000 mov rax, qword ptr fs:[0]
01323369 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01323370 4885c0 test rax, rax
01323373 7404 je 0x1323379
01323375 48094820 or qword ptr [rax + 0x20], rcx
01323379 48833de7690c0900 cmp qword ptr [rip + 0x90c69e7], 0
01323381 0f85509d0000 jne 0x132d0d7
01323387 64488b042500000000 mov rax, qword ptr fs:[0]
01323390 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01323397 4885c0 test rax, rax
0132339A 0f859e9e0000 jne 0x132d23e
013233A0 48833d28690c0900 cmp qword ptr [rip + 0x90c6928], 0
013233A8 0f85999e0000 jne 0x132d247
013233AE 64488b042500000000 mov rax, qword ptr fs:[0]
013233B7 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
013233BE 0f84559f0000 je 0x132d319
013233C4 c4e27d1805af889508 vbroadcastss ymm0, dword ptr [rip + 0x89588af]
013233CD c5fc560d2b36d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad1362b]
013233D5 c5fc110d2336d10a vmovups ymmword ptr [rip + 0xad13623], ymm1
013233DD c5f856053b36d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad1363b]
013233E5 c5f811053336d10a vmovups xmmword ptr [rip + 0xad13633], xmm0
013233ED 4809153c36d10a or qword ptr [rip + 0xad1363c], rdx
013233F4 800d3d36d10a10 or byte ptr [rip + 0xad1363d], 0x10
013233FB 488b057635d10a mov rax, qword ptr [rip + 0xad13576]
01323402 c5fa119094060000 vmovss dword ptr [rax + 0x694], xmm2
0132340A c5fa119898060000 vmovss dword ptr [rax + 0x698], xmm3
01323412 c5fa11a09c060000 vmovss dword ptr [rax + 0x69c], xmm4
0132341A c5fa11a8a0060000 vmovss dword ptr [rax + 0x6a0], xmm5
01323422 c5fa11b0a4060000 vmovss dword ptr [rax + 0x6a4], xmm6
0132342A c5fa11b8a8060000 vmovss dword ptr [rax + 0x6a8], xmm7
01323432 c57a1180ac060000 vmovss dword ptr [rax + 0x6ac], xmm8
0132343A c57a1188b0060000 vmovss dword ptr [rax + 0x6b0], xmm9
01323442 c57a1190b4060000 vmovss dword ptr [rax + 0x6b4], xmm10
0132344A c57a1198b8060000 vmovss dword ptr [rax + 0x6b8], xmm11
01323452 c57a11a0bc060000 vmovss dword ptr [rax + 0x6bc], xmm12
0132345A 803d5f35d10a01 cmp byte ptr [rip + 0xad1355f], 1
01323461 0f85a9000000 jne 0x1323510
01323467 48833d51680c0900 cmp qword ptr [rip + 0x90c6851], 0
0132346F 0f854fa00000 jne 0x132d4c4
01323475 64488b042500000000 mov rax, qword ptr fs:[0]
0132347E 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01323485 4885c0 test rax, rax
01323488 7404 je 0x132348e
0132348A 48094820 or qword ptr [rax + 0x20], rcx
0132348E 48833dd2680c0900 cmp qword ptr [rip + 0x90c68d2], 0
01323496 0f8586a00000 jne 0x132d522
0132349C 64488b042500000000 mov rax, qword ptr fs:[0]
013234A5 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013234AC 4885c0 test rax, rax
013234AF 0f85c6a00000 jne 0x132d57b
013234B5 48833d13680c0900 cmp qword ptr [rip + 0x90c6813], 0
013234BD 0f85c1a00000 jne 0x132d584
013234C3 64488b042500000000 mov rax, qword ptr fs:[0]
013234CC 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
013234D3 0f84c9a00000 je 0x132d5a2
013234D9 c4e27d18059a879508 vbroadcastss ymm0, dword ptr [rip + 0x895879a]
013234E2 c5fc560d1635d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad13516]
013234EA c5fc110d0e35d10a vmovups ymmword ptr [rip + 0xad1350e], ymm1
013234F2 c5f856052635d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad13526]
013234FA c5f811051e35d10a vmovups xmmword ptr [rip + 0xad1351e], xmm0
01323502 4809152735d10a or qword ptr [rip + 0xad13527], rdx
01323509 800d2835d10a10 or byte ptr [rip + 0xad13528], 0x10
01323510 c5fa100dd8e75f09 vmovss xmm1, dword ptr [rip + 0x95fe7d8]
01323518 c5f25915a8969508 vmulss xmm2, xmm1, dword ptr [rip + 0x89596a8]
01323520 c5e057db vxorps xmm3, xmm3, xmm3
01323524 c5f857c0 vxorps xmm0, xmm0, xmm0
01323528 c5f82eda vucomiss xmm3, xmm2
0132352C 731a jae 0x1323548
0132352E c5fa10055a999508 vmovss xmm0, dword ptr [rip + 0x895995a]
01323536 c5f82ec2 vucomiss xmm0, xmm2
0132353A 0f8259a10000 jb 0x132d699
01323540 c5f2590548709508 vmulss xmm0, xmm1, dword ptr [rip + 0x8957048]
01323548 c5fa100da4e75f09 vmovss xmm1, dword ptr [rip + 0x95fe7a4]
01323550 c5f2591570969508 vmulss xmm2, xmm1, dword ptr [rip + 0x8959670]
01323558 488b1d1934d10a mov rbx, qword ptr [rip + 0xad13419]
0132355F c5fa1183c0060000 vmovss dword ptr [rbx + 0x6c0], xmm0
01323567 c5f82eda vucomiss xmm3, xmm2
0132356B 7356 jae 0x13235c3
0132356D c5fa10051b999508 vmovss xmm0, dword ptr [rip + 0x895991b]
01323575 c5f82ec2 vucomiss xmm0, xmm2
01323579 0f8367a10000 jae 0x132d6e6
0132357F c5fa101d556d9508 vmovss xmm3, dword ptr [rip + 0x8956d55]
01323587 c5f82eda vucomiss xmm3, xmm2
0132358B 7236 jb 0x13235c3
0132358D c5fa1005278b9508 vmovss xmm0, dword ptr [rip + 0x8958b27]
01323595 c4e271a90582a49508 vfmadd213ss xmm0, xmm1, dword ptr [rip + 0x895a482]
0132359E c5fa100dae6d9508 vmovss xmm1, dword ptr [rip + 0x8956dae]
013235A6 e89553c407 call 0x8f68940
013235AB 48ba1000000010000000 movabs rdx, 0x1000000010
013235B5 48b90000000000010000 movabs rcx, 0x10000000000
013235BF c5f828d8 vmovaps xmm3, xmm0
013235C3 c5fa119bc4060000 vmovss dword ptr [rbx + 0x6c4], xmm3
013235CB c5fc1025c178470c vmovups ymm4, ymmword ptr [rip + 0xc4778c1]
013235D3 c5fc1035d978470c vmovups ymm6, ymmword ptr [rip + 0xc4778d9]
013235DB c5f8103df178470c vmovups xmm7, xmmword ptr [rip + 0xc4778f1]
013235E3 c5f8102df978470c vmovups xmm5, xmmword ptr [rip + 0xc4778f9]
013235EB c5fb10150179470c vmovsd xmm2, qword ptr [rip + 0xc477901]
013235F3 c5fa101d0179470c vmovss xmm3, dword ptr [rip + 0xc477901]
013235FB 803dbe33d10a01 cmp byte ptr [rip + 0xad133be], 1
01323602 0f85a9000000 jne 0x13236b1
01323608 48833db0660c0900 cmp qword ptr [rip + 0x90c66b0], 0
01323610 0f85dda00000 jne 0x132d6f3
01323616 64488b042500000000 mov rax, qword ptr fs:[0]
0132361F 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01323626 4885c0 test rax, rax
01323629 7404 je 0x132362f
0132362B 48094820 or qword ptr [rax + 0x20], rcx
0132362F 48833d31670c0900 cmp qword ptr [rip + 0x90c6731], 0
01323637 0f859ba10000 jne 0x132d7d8
0132363D 64488b042500000000 mov rax, qword ptr fs:[0]
01323646 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132364D 4885c0 test rax, rax
01323650 0f8562a20000 jne 0x132d8b8
01323656 48833d72660c0900 cmp qword ptr [rip + 0x90c6672], 0
0132365E 0f855da20000 jne 0x132d8c1
01323664 64488b042500000000 mov rax, qword ptr fs:[0]
0132366D 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01323674 0f84bfa20000 je 0x132d939
0132367A c4e27d1805f9859508 vbroadcastss ymm0, dword ptr [rip + 0x89585f9]
01323683 c5fc560d7533d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad13375]
0132368B c5fc110d6d33d10a vmovups ymmword ptr [rip + 0xad1336d], ymm1
01323693 c5f856058533d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad13385]
0132369B c5f811057d33d10a vmovups xmmword ptr [rip + 0xad1337d], xmm0
013236A3 4809158633d10a or qword ptr [rip + 0xad13386], rdx
013236AA 800d8733d10a10 or byte ptr [rip + 0xad13387], 0x10
013236B1 488b05c032d10a mov rax, qword ptr [rip + 0xad132c0]
013236B8 c5fc11a038040000 vmovups ymmword ptr [rax + 0x438], ymm4
013236C0 c5fc11b058040000 vmovups ymmword ptr [rax + 0x458], ymm6
013236C8 c5f811b878040000 vmovups xmmword ptr [rax + 0x478], xmm7
013236D0 c5d857e4 vxorps xmm4, xmm4, xmm4
013236D4 c5f811a088040000 vmovups xmmword ptr [rax + 0x488], xmm4
013236DC c5f811a898040000 vmovups xmmword ptr [rax + 0x498], xmm5
013236E4 c5f811a0a8040000 vmovups xmmword ptr [rax + 0x4a8], xmm4
013236EC c5f81390b8040000 vmovlps qword ptr [rax + 0x4b8], xmm2
013236F4 c5fa1198c0040000 vmovss dword ptr [rax + 0x4c0], xmm3
013236FC c5f810051cb2c40a vmovups xmm0, xmmword ptr [rip + 0xac4b21c]
01323704 c5f8100df4b4c40a vmovups xmm1, xmmword ptr [rip + 0xac4b4f4]
0132370C c5f8101dfcb1c40a vmovups xmm3, xmmword ptr [rip + 0xac4b1fc]
01323714 c5f8101534b2c40a vmovups xmm2, xmmword ptr [rip + 0xac4b234]
0132371C c578100d6cb2c40a vmovups xmm9, xmmword ptr [rip + 0xac4b26c]
01323724 c578101d74b2c40a vmovups xmm11, xmmword ptr [rip + 0xac4b274]
0132372C c57810157cb2c40a vmovups xmm10, xmmword ptr [rip + 0xac4b27c]
01323734 c578102584b2c40a vmovups xmm12, xmmword ptr [rip + 0xac4b284]
0132373C c578102dccb3c40a vmovups xmm13, xmmword ptr [rip + 0xac4b3cc]
01323744 c5781035d4b3c40a vmovups xmm14, xmmword ptr [rip + 0xac4b3d4]
0132374C c5f8102d3cb4c40a vmovups xmm5, xmmword ptr [rip + 0xac4b43c]
01323754 c5f8103d44b4c40a vmovups xmm7, xmmword ptr [rip + 0xac4b444]
0132375C c5f810354cb4c40a vmovups xmm6, xmmword ptr [rip + 0xac4b44c]
01323764 c578100554b4c40a vmovups xmm8, xmmword ptr [rip + 0xac4b454]
0132376C c578103d5cb4c40a vmovups xmm15, xmmword ptr [rip + 0xac4b45c]
01323774 803d4532d10a01 cmp byte ptr [rip + 0xad13245], 1
0132377B c5f829842420010000 vmovaps xmmword ptr [rsp + 0x120], xmm0
01323784 c5f81005a4b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1a4]
0132378C c5f8298c2490000000 vmovaps xmmword ptr [rsp + 0x90], xmm1
01323795 c5fc29842440010000 vmovaps ymmword ptr [rsp + 0x140], ymm0
0132379E c5f810059ab1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b19a]
013237A6 c5f829842430010000 vmovaps xmmword ptr [rsp + 0x130], xmm0
013237AF c5f81005a9b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1a9]
013237B7 c5f829842470040000 vmovaps xmmword ptr [rsp + 0x470], xmm0
013237C0 c5f81005a8b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1a8]
013237C8 c5fc29842420020000 vmovaps ymmword ptr [rsp + 0x220], ymm0
013237D1 c5f81005a7b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1a7]
013237D9 c5f8298424a0040000 vmovaps xmmword ptr [rsp + 0x4a0], xmm0
013237E2 c5f81005e6b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1e6]
013237EA c5fc298424c0000000 vmovaps ymmword ptr [rsp + 0xc0], ymm0
013237F3 c5f81005e5b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1e5]
013237FB c5f8298424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm0
01323804 c5f81005e4b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1e4]
0132380C c5fc29842400020000 vmovaps ymmword ptr [rsp + 0x200], ymm0
01323815 c5f81005e3b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1e3]
0132381D c5f829842480020000 vmovaps xmmword ptr [rsp + 0x280], xmm0
01323826 c5f81005e2b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1e2]
0132382E c5f829842440020000 vmovaps xmmword ptr [rsp + 0x240], xmm0
01323837 c5f81005e1b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1e1]
0132383F c5f8298424a0030000 vmovaps xmmword ptr [rsp + 0x3a0], xmm0
01323848 c5f81005e0b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1e0]
01323850 c5fc298424e0040000 vmovaps ymmword ptr [rsp + 0x4e0], ymm0
01323859 c5f81005dfb1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1df]
01323861 c5f829842460040000 vmovaps xmmword ptr [rsp + 0x460], xmm0
0132386A c5f81005deb1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1de]
01323872 c5fc29842460010000 vmovaps ymmword ptr [rsp + 0x160], ymm0
0132387B c5f81005ddb1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1dd]
01323883 c5f8298424f0000000 vmovaps xmmword ptr [rsp + 0xf0], xmm0
0132388C c5f81005dcb1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1dc]
01323894 c5fc298424e0030000 vmovaps ymmword ptr [rsp + 0x3e0], ymm0
0132389D c5f81005dbb1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1db]
013238A5 c5f829842490020000 vmovaps xmmword ptr [rsp + 0x290], xmm0
013238AE c5f81005dab1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1da]
013238B6 c5f829842420030000 vmovaps xmmword ptr [rsp + 0x320], xmm0
013238BF c5f81005d9b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1d9]
013238C7 c5f8298424f0010000 vmovaps xmmword ptr [rsp + 0x1f0], xmm0
013238D0 c5f81005d8b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1d8]
013238D8 c5fc29842480010000 vmovaps ymmword ptr [rsp + 0x180], ymm0
013238E1 c5f81005d7b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1d7]
013238E9 c5f8298424e0010000 vmovaps xmmword ptr [rsp + 0x1e0], xmm0
013238F2 c5f81005d6b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1d6]
013238FA c5fc29842480040000 vmovaps ymmword ptr [rsp + 0x480], ymm0
01323903 c5f81005d5b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1d5]
0132390B c5f829842450030000 vmovaps xmmword ptr [rsp + 0x350], xmm0
01323914 c5f81005d4b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1d4]
0132391C c5fc298424c0040000 vmovaps ymmword ptr [rsp + 0x4c0], ymm0
01323925 c5f81005d3b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1d3]
0132392D c5f829842450040000 vmovaps xmmword ptr [rsp + 0x450], xmm0
01323936 c5f81005f2b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1f2]
0132393E c5fc29442460 vmovaps ymmword ptr [rsp + 0x60], ymm0
01323944 c5f81005f4b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1f4]
0132394C c5f829442450 vmovaps xmmword ptr [rsp + 0x50], xmm0
01323952 c5f81005f6b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1f6]
0132395A c5fc29842480030000 vmovaps ymmword ptr [rsp + 0x380], ymm0
01323963 c5f81005f5b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1f5]
0132396B c5f829842460030000 vmovaps xmmword ptr [rsp + 0x360], xmm0
01323974 c5f81005f4b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1f4]
0132397C c5fc298424a0020000 vmovaps ymmword ptr [rsp + 0x2a0], ymm0
01323985 c5f81005f3b1c40a vmovups xmm0, xmmword ptr [rip + 0xac4b1f3]
0132398D c5f829842400030000 vmovaps xmmword ptr [rsp + 0x300], xmm0
01323996 c5f8100542b2c40a vmovups xmm0, xmmword ptr [rip + 0xac4b242]
0132399E c5f829442420 vmovaps xmmword ptr [rsp + 0x20], xmm0
013239A4 c5f8100544b2c40a vmovups xmm0, xmmword ptr [rip + 0xac4b244]
013239AC c5fc29842400010000 vmovaps ymmword ptr [rsp + 0x100], ymm0
013239B5 0f85b2000000 jne 0x1323a6d
013239BB 4885c0 test rax, rax
013239BE 0f84a9000000 je 0x1323a6d
013239C4 48833df4620c0900 cmp qword ptr [rip + 0x90c62f4], 0
013239CC 0f85b8a00000 jne 0x132da8a
013239D2 64488b042500000000 mov rax, qword ptr fs:[0]
013239DB 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013239E2 4885c0 test rax, rax
013239E5 7404 je 0x13239eb
013239E7 48094820 or qword ptr [rax + 0x20], rcx
013239EB 48833d75630c0900 cmp qword ptr [rip + 0x90c6375], 0
013239F3 0f8556a20000 jne 0x132dc4f
013239F9 64488b042500000000 mov rax, qword ptr fs:[0]
01323A02 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01323A09 4885c0 test rax, rax
01323A0C 0f85fda30000 jne 0x132de0f
01323A12 48833db6620c0900 cmp qword ptr [rip + 0x90c62b6], 0
01323A1A 0f85f8a30000 jne 0x132de18
01323A20 64488b042500000000 mov rax, qword ptr fs:[0]
01323A29 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01323A30 0f84eea40000 je 0x132df24
01323A36 c4e27d18053d829508 vbroadcastss ymm0, dword ptr [rip + 0x895823d]
01323A3F c5fc560db92fd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad12fb9]
01323A47 c5fc110db12fd10a vmovups ymmword ptr [rip + 0xad12fb1], ymm1
01323A4F c5f85605c92fd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad12fc9]
01323A57 c5f81105c12fd10a vmovups xmmword ptr [rip + 0xad12fc1], xmm0
01323A5F 480915ca2fd10a or qword ptr [rip + 0xad12fca], rdx
01323A66 800dcb2fd10a10 or byte ptr [rip + 0xad12fcb], 0x10
01323A6D c5fc28842420020000 vmovaps ymm0, ymmword ptr [rsp + 0x220]
01323A76 c4e37d188c24a004000001 vinsertf128 ymm1, ymm0, xmmword ptr [rsp + 0x4a0], 1
01323A81 c4e36d1894247004000001 vinsertf128 ymm2, ymm2, xmmword ptr [rsp + 0x470], 1
01323A8C c4e27d19052b089708 vbroadcastsd ymm0, qword ptr [rip + 0x897082b]
01323A95 488b05dc2ed10a mov rax, qword ptr [rip + 0xad12edc]
01323A9C c4e27d16c9 vpermps ymm1, ymm0, ymm1
01323AA1 c4e27d16d2 vpermps ymm2, ymm0, ymm2
01323AA6 c4e36d0cc9c0 vblendps ymm1, ymm2, ymm1, 0xc0
01323AAC c5e014942420010000 vunpcklps xmm2, xmm3, xmmword ptr [rsp + 0x120]
01323AB5 c5fc289c2440010000 vmovaps ymm3, ymmword ptr [rsp + 0x140]
01323ABE c4e365189c243001000001 vinsertf128 ymm3, ymm3, xmmword ptr [rsp + 0x130], 1
01323AC9 c4e27d16db vpermps ymm3, ymm0, ymm3
01323ACE c4e3610cd203 vblendps xmm2, xmm3, xmm2, 3
01323AD4 c4c32d18dc01 vinsertf128 ymm3, ymm10, xmm12, 1
01323ADA c4e36d0cc9f0 vblendps ymm1, ymm2, ymm1, 0xf0
01323AE0 c5fc289424c0000000 vmovaps ymm2, ymmword ptr [rsp + 0xc0]
01323AE9 c4e36d189424a000000001 vinsertf128 ymm2, ymm2, xmmword ptr [rsp + 0xa0], 1
01323AF4 c4e27d16db vpermps ymm3, ymm0, ymm3
01323AF9 c5fc11480c vmovups ymmword ptr [rax + 0xc], ymm1
01323AFE c5fc288c2400020000 vmovaps ymm1, ymmword ptr [rsp + 0x200]
01323B07 c4e375188c248002000001 vinsertf128 ymm1, ymm1, xmmword ptr [rsp + 0x280], 1
01323B12 c4e27d16d2 vpermps ymm2, ymm0, ymm2
01323B17 c4e27d16c9 vpermps ymm1, ymm0, ymm1
01323B1C c4e36d0cc9c0 vblendps ymm1, ymm2, ymm1, 0xc0
01323B22 c4c13014d3 vunpcklps xmm2, xmm9, xmm11
01323B27 c4e3610cd203 vblendps xmm2, xmm3, xmm2, 3
01323B2D c5f8289c2440020000 vmovaps xmm3, xmmword ptr [rsp + 0x240]
01323B36 c5e0149c24a0030000 vunpcklps xmm3, xmm3, xmmword ptr [rsp + 0x3a0]
01323B3F c4e36d0cc9f0 vblendps ymm1, ymm2, ymm1, 0xf0
01323B45 c5fc28942460010000 vmovaps ymm2, ymmword ptr [rsp + 0x160]
01323B4E c4e36d189424f000000001 vinsertf128 ymm2, ymm2, xmmword ptr [rsp + 0xf0], 1
01323B59 c5fc11482c vmovups ymmword ptr [rax + 0x2c], ymm1
01323B5E c5fc288c24e0030000 vmovaps ymm1, ymmword ptr [rsp + 0x3e0]
01323B67 c4e375188c249002000001 vinsertf128 ymm1, ymm1, xmmword ptr [rsp + 0x290], 1
01323B72 c4e27d16d2 vpermps ymm2, ymm0, ymm2
01323B77 c4e27d16c9 vpermps ymm1, ymm0, ymm1
01323B7C c4e36d0cc9c0 vblendps ymm1, ymm2, ymm1, 0xc0
01323B82 c5fc289424e0040000 vmovaps ymm2, ymmword ptr [rsp + 0x4e0]
01323B8B c4e36d1894246004000001 vinsertf128 ymm2, ymm2, xmmword ptr [rsp + 0x460], 1
01323B96 c4e27d16d2 vpermps ymm2, ymm0, ymm2
01323B9B c4e3690cd303 vblendps xmm2, xmm2, xmm3, 3
01323BA1 c5fc289c2480010000 vmovaps ymm3, ymmword ptr [rsp + 0x180]
01323BAA c4e365189c24e001000001 vinsertf128 ymm3, ymm3, xmmword ptr [rsp + 0x1e0], 1
01323BB5 c4e36d0cc9f0 vblendps ymm1, ymm2, ymm1, 0xf0
01323BBB c5fc28942480040000 vmovaps ymm2, ymmword ptr [rsp + 0x480]
01323BC4 c4e36d1894245003000001 vinsertf128 ymm2, ymm2, xmmword ptr [rsp + 0x350], 1
01323BCF c5fc11484c vmovups ymmword ptr [rax + 0x4c], ymm1
01323BD4 c5fc288c24c0040000 vmovaps ymm1, ymmword ptr [rsp + 0x4c0]
01323BDD c4e375188c245004000001 vinsertf128 ymm1, ymm1, xmmword ptr [rsp + 0x450], 1
01323BE8 c4e27d16db vpermps ymm3, ymm0, ymm3
01323BED c4e27d16d2 vpermps ymm2, ymm0, ymm2
01323BF2 c4e27d16c9 vpermps ymm1, ymm0, ymm1
01323BF7 c4e36d0cc9c0 vblendps ymm1, ymm2, ymm1, 0xc0
01323BFD c5f828942420030000 vmovaps xmm2, xmmword ptr [rsp + 0x320]
01323C06 c5e8149424f0010000 vunpcklps xmm2, xmm2, xmmword ptr [rsp + 0x1f0]
01323C0F c4e3610cd203 vblendps xmm2, xmm3, xmm2, 3
01323C15 c4c11014de vunpcklps xmm3, xmm13, xmm14
01323C1A c4e36d0cc9f0 vblendps ymm1, ymm2, ymm1, 0xf0
01323C20 c5fc28942480030000 vmovaps ymm2, ymmword ptr [rsp + 0x380]
01323C29 c4e36d1894246003000001 vinsertf128 ymm2, ymm2, xmmword ptr [rsp + 0x360], 1
01323C34 c5fc11486c vmovups ymmword ptr [rax + 0x6c], ymm1
01323C39 c5fc288c24a0020000 vmovaps ymm1, ymmword ptr [rsp + 0x2a0]
01323C42 c4e375188c240003000001 vinsertf128 ymm1, ymm1, xmmword ptr [rsp + 0x300], 1
01323C4D c4e27d16d2 vpermps ymm2, ymm0, ymm2
01323C52 c4e27d16c9 vpermps ymm1, ymm0, ymm1
01323C57 c4e36d0cc9c0 vblendps ymm1, ymm2, ymm1, 0xc0
01323C5D c5fc28542460 vmovaps ymm2, ymmword ptr [rsp + 0x60]
01323C63 c4e36d1854245001 vinsertf128 ymm2, ymm2, xmmword ptr [rsp + 0x50], 1
01323C6B c4e27d16d2 vpermps ymm2, ymm0, ymm2
01323C70 c4e3690cd303 vblendps xmm2, xmm2, xmm3, 3
01323C76 c4c34d18d801 vinsertf128 ymm3, ymm6, xmm8, 1
01323C7C c4e27918359b819508 vbroadcastss xmm6, dword ptr [rip + 0x895819b]
01323C85 c4e36d0cc9f0 vblendps ymm1, ymm2, ymm1, 0xf0
01323C8B c4e3051854242001 vinsertf128 ymm2, ymm15, xmmword ptr [rsp + 0x20], 1
01323C93 c5fc11888c000000 vmovups ymmword ptr [rax + 0x8c], ymm1
01323C9B c5fc288c2400010000 vmovaps ymm1, ymmword ptr [rsp + 0x100]
01323CA4 c4e375188c249000000001 vinsertf128 ymm1, ymm1, xmmword ptr [rsp + 0x90], 1
01323CAF c4e27d16d2 vpermps ymm2, ymm0, ymm2
01323CB4 c4e27d16c9 vpermps ymm1, ymm0, ymm1
01323CB9 c4e27d16c3 vpermps ymm0, ymm0, ymm3
01323CBE c4e36d0cc9c0 vblendps ymm1, ymm2, ymm1, 0xc0
01323CC4 c5d014d7 vunpcklps xmm2, xmm5, xmm7
01323CC8 c4e3790cc203 vblendps xmm0, xmm0, xmm2, 3
01323CCE c4e37d0cc1f0 vblendps ymm0, ymm0, ymm1, 0xf0
01323CD4 c5fb120dbc189708 vmovddup xmm1, qword ptr [rip + 0x89718bc]
01323CDC c5fc1180ac000000 vmovups ymmword ptr [rax + 0xac], ymm0
01323CE4 c5fa100534df5f09 vmovss xmm0, dword ptr [rip + 0x95fdf34]
01323CEC c4e379210532df5f0910 vinsertps xmm0, xmm0, dword ptr [rip + 0x95fdf32], 0x10
01323CF6 c5fa101526df5f09 vmovss xmm2, dword ptr [rip + 0x95fdf26]
01323CFE c4e369211524df5f0910 vinsertps xmm2, xmm2, dword ptr [rip + 0x95fdf24], 0x10
01323D08 c5fa101d0cdf5f09 vmovss xmm3, dword ptr [rip + 0x95fdf0c]
01323D10 c57a10056081470c vmovss xmm8, dword ptr [rip + 0xc478160]
01323D18 c57a100de4de5f09 vmovss xmm9, dword ptr [rip + 0x95fdee4]
01323D20 c57a1015e0de5f09 vmovss xmm10, dword ptr [rip + 0x95fdee0]
01323D28 803d912cd10a01 cmp byte ptr [rip + 0xad12c91], 1
01323D2F c5f85dc1 vminps xmm0, xmm0, xmm1
01323D33 c5e85dc9 vminps xmm1, xmm2, xmm1
01323D37 c5f85fc4 vmaxps xmm0, xmm0, xmm4
01323D3B c5f859055d7a7908 vmulps xmm0, xmm0, xmmword ptr [rip + 0x8797a5d]
01323D43 c5f05fcc vmaxps xmm1, xmm1, xmm4
01323D47 c5f0590dd1df7908 vmulps xmm1, xmm1, xmmword ptr [rip + 0x879dfd1]
01323D4F c5fa1025a1abc40a vmovss xmm4, dword ptr [rip + 0xac4aba1]
01323D57 c5d857ee vxorps xmm5, xmm4, xmm6
01323D5B c5e259ed vmulss xmm5, xmm3, xmm5
01323D5F c5fa5bc0 vcvttps2dq xmm0, xmm0
01323D63 c5fa5bc9 vcvttps2dq xmm1, xmm1
01323D67 c5f972f010 vpslld xmm0, xmm0, 0x10
01323D6C c5f9ebf9 vpor xmm7, xmm0, xmm1
01323D70 c5fa100d7cabc40a vmovss xmm1, dword ptr [rip + 0xac4ab7c]
01323D78 c5fa100598de5f09 vmovss xmm0, dword ptr [rip + 0x95fde98]
01323D80 c5f057d6 vxorps xmm2, xmm1, xmm6
01323D84 c5f0c6cc00 vshufps xmm1, xmm1, xmm4, 0
01323D89 c4e27918254a659508 vbroadcastss xmm4, dword ptr [rip + 0x895654a]
01323D92 c5fa59d2 vmulss xmm2, xmm0, xmm2
01323D96 c4e37921c210 vinsertps xmm0, xmm0, xmm2, 0x10
01323D9C c4e279181537659508 vbroadcastss xmm2, dword ptr [rip + 0x8956537]
01323DA5 c4e37921c320 vinsertps xmm0, xmm0, xmm3, 0x20
01323DAB c5fa101d29659508 vmovss xmm3, dword ptr [rip + 0x8956529]
01323DB3 c4e37921c530 vinsertps xmm0, xmm0, xmm5, 0x30
01323DB9 c5d85cc9 vsubps xmm1, xmm4, xmm1
01323DBD c5fa102537abc40a vmovss xmm4, dword ptr [rip + 0xac4ab37]
01323DC5 c5f85ee9 vdivps xmm5, xmm0, xmm1
01323DC9 c5fa100543de5f09 vmovss xmm0, dword ptr [rip + 0x95fde43]
01323DD1 c5fa100d37de5f09 vmovss xmm1, dword ptr [rip + 0x95fde37]
01323DD9 c5fa5cc1 vsubss xmm0, xmm0, xmm1
01323DDD c5f057ce vxorps xmm1, xmm1, xmm6
01323DE1 c5fa103507abc40a vmovss xmm6, dword ptr [rip + 0xac4ab07]
01323DE9 c5e814c9 vunpcklps xmm1, xmm2, xmm1
01323DED c5fa101517de5f09 vmovss xmm2, dword ptr [rip + 0x95fde17]
01323DF5 c5e25ec0 vdivss xmm0, xmm3, xmm0
01323DF9 c5ea5cd6 vsubss xmm2, xmm2, xmm6
01323DFD c4e27918c0 vbroadcastss xmm0, xmm0
01323E02 c5f059d8 vmulps xmm3, xmm1, xmm0
01323E06 0f85b7000000 jne 0x1323ec3
01323E0C 48833d642bd10a00 cmp qword ptr [rip + 0xad12b64], 0
01323E14 0f84a9000000 je 0x1323ec3
01323E1A 48833d9e5e0c0900 cmp qword ptr [rip + 0x90c5e9e], 0
01323E22 0f85e1a20000 jne 0x132e109
01323E28 64488b042500000000 mov rax, qword ptr fs:[0]
01323E31 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01323E38 4885c0 test rax, rax
01323E3B 7404 je 0x1323e41
01323E3D 48094820 or qword ptr [rax + 0x20], rcx
01323E41 48833d1f5f0c0900 cmp qword ptr [rip + 0x90c5f1f], 0
01323E49 0f85f0a30000 jne 0x132e23f
01323E4F 64488b042500000000 mov rax, qword ptr fs:[0]
01323E58 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01323E5F 4885c0 test rax, rax
01323E62 0f8508a50000 jne 0x132e370
01323E68 48833d605e0c0900 cmp qword ptr [rip + 0x90c5e60], 0
01323E70 0f8503a50000 jne 0x132e379
01323E76 64488b042500000000 mov rax, qword ptr fs:[0]
01323E7F 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01323E86 0f849ba50000 je 0x132e427
01323E8C c4e27d1805e77d9508 vbroadcastss ymm0, dword ptr [rip + 0x8957de7]
01323E95 c5fc560d632bd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad12b63]
01323E9D c5fc110d5b2bd10a vmovups ymmword ptr [rip + 0xad12b5b], ymm1
01323EA5 c5f85605732bd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad12b73]
01323EAD c5f811056b2bd10a vmovups xmmword ptr [rip + 0xad12b6b], xmm0
01323EB5 480915742bd10a or qword ptr [rip + 0xad12b74], rdx
01323EBC 800d752bd10a10 or byte ptr [rip + 0xad12b75], 0x10
01323EC3 488b05ae2ad10a mov rax, qword ptr [rip + 0xad12aae]
01323ECA c5f811a8a4050000 vmovups xmmword ptr [rax + 0x5a4], xmm5
01323ED2 c57a1188b4050000 vmovss dword ptr [rax + 0x5b4], xmm9
01323EDA c57a1190b8050000 vmovss dword ptr [rax + 0x5b8], xmm10
01323EE2 c5fa1190bc050000 vmovss dword ptr [rax + 0x5bc], xmm2
01323EEA c5fa11b0c0050000 vmovss dword ptr [rax + 0x5c0], xmm6
01323EF2 c5f81398c4050000 vmovlps qword ptr [rax + 0x5c4], xmm3
01323EFA c5fa11a0cc050000 vmovss dword ptr [rax + 0x5cc], xmm4
01323F02 c57a1180d0050000 vmovss dword ptr [rax + 0x5d0], xmm8
01323F0A c5f9d6b8d4050000 vmovq qword ptr [rax + 0x5d4], xmm7
01323F12 c5fa10055e6f470c vmovss xmm0, dword ptr [rip + 0xc476f5e]
01323F1A c5f82e050eaade09 vucomiss xmm0, dword ptr [rip + 0x9deaa0e]
01323F22 0f8586a60000 jne 0x132e5ae
01323F28 0f8a80a60000 jp 0x132e5ae
01323F2E 803d8b2ad10a01 cmp byte ptr [rip + 0xad12a8b], 1
01323F35 0f85b2000000 jne 0x1323fed
01323F3B 4885c0 test rax, rax
01323F3E 0f84a9000000 je 0x1323fed
01323F44 48833d745d0c0900 cmp qword ptr [rip + 0x90c5d74], 0
01323F4C 0f8570a60000 jne 0x132e5c2
01323F52 64488b042500000000 mov rax, qword ptr fs:[0]
01323F5B 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01323F62 4885c0 test rax, rax
01323F65 7404 je 0x1323f6b
01323F67 48094820 or qword ptr [rax + 0x20], rcx
01323F6B 48833df55d0c0900 cmp qword ptr [rip + 0x90c5df5], 0
01323F73 0f85a7a60000 jne 0x132e620
01323F79 64488b042500000000 mov rax, qword ptr fs:[0]
01323F82 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01323F89 4885c0 test rax, rax
01323F8C 0f85dda60000 jne 0x132e66f
01323F92 48833d365d0c0900 cmp qword ptr [rip + 0x90c5d36], 0
01323F9A 0f85d8a60000 jne 0x132e678
01323FA0 64488b042500000000 mov rax, qword ptr fs:[0]
01323FA9 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01323FB0 0f84d6a60000 je 0x132e68c
01323FB6 c4e27d1805bd7c9508 vbroadcastss ymm0, dword ptr [rip + 0x8957cbd]
01323FBF c5fc560d392ad10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad12a39]
01323FC7 c5fc110d312ad10a vmovups ymmword ptr [rip + 0xad12a31], ymm1
01323FCF c5f85605492ad10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad12a49]
01323FD7 c5f81105412ad10a vmovups xmmword ptr [rip + 0xad12a41], xmm0
01323FDF 4809154a2ad10a or qword ptr [rip + 0xad12a4a], rdx
01323FE6 800d4b2ad10a10 or byte ptr [rip + 0xad12a4b], 0x10
01323FED c5fb1005cb317908 vmovsd xmm0, qword ptr [rip + 0x87931cb]
01323FF5 c5fa100de3929508 vmovss xmm1, dword ptr [rip + 0x89592e3]
01323FFD 488b057429d10a mov rax, qword ptr [rip + 0xad12974]
01324004 c5fb118018070000 vmovsd qword ptr [rax + 0x718], xmm0
0132400C c5f8118824070000 vmovups xmmword ptr [rax + 0x724], xmm1
01324014 e83776ffff call 0x131b650
01324019 486305cc2f390d movsxd rax, dword ptr [rip + 0xd392fcc]
01324020 488d1529439a0c lea rdx, [rip + 0xc9a4329]
01324027 8b1de355470d mov ebx, dword ptr [rip + 0xd4755e3]
0132402D 4869c830070000 imul rcx, rax, 0x730
01324034 803d8529d10a01 cmp byte ptr [rip + 0xad12985], 1
0132403B c5fa109411d0060000 vmovss xmm2, dword ptr [rcx + rdx + 0x6d0]
01324044 c5fa10a411d4060000 vmovss xmm4, dword ptr [rcx + rdx + 0x6d4]
0132404D 488d15ccfcc30a lea rdx, [rip + 0xac3fccc]
01324054 c5fa101c82 vmovss xmm3, dword ptr [rdx + rax*4]
01324059 0f85cb000000 jne 0x132412a
0132405F 48833d1129d10a00 cmp qword ptr [rip + 0xad12911], 0
01324067 0f84bd000000 je 0x132412a
0132406D 48833d4b5c0c0900 cmp qword ptr [rip + 0x90c5c4b], 0
01324075 48b90000000000010000 movabs rcx, 0x10000000000
0132407F 48ba1000000010000000 movabs rdx, 0x1000000010
01324089 0f85e0a60000 jne 0x132e76f
0132408F 64488b042500000000 mov rax, qword ptr fs:[0]
01324098 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132409F 4885c0 test rax, rax
013240A2 7404 je 0x13240a8
013240A4 48094820 or qword ptr [rax + 0x20], rcx
013240A8 48833db85c0c0900 cmp qword ptr [rip + 0x90c5cb8], 0
013240B0 0f854da70000 jne 0x132e803
013240B6 64488b042500000000 mov rax, qword ptr fs:[0]
013240BF 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013240C6 4885c0 test rax, rax
013240C9 0f85b9a70000 jne 0x132e888
013240CF 48833df95b0c0900 cmp qword ptr [rip + 0x90c5bf9], 0
013240D7 0f85b4a70000 jne 0x132e891
013240DD 64488b042500000000 mov rax, qword ptr fs:[0]
013240E6 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
013240ED 0f84d6a70000 je 0x132e8c9
013240F3 c4e27d1805807b9508 vbroadcastss ymm0, dword ptr [rip + 0x8957b80]
013240FC c5fc560dfc28d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad128fc]
01324104 c5fc110df428d10a vmovups ymmword ptr [rip + 0xad128f4], ymm1
0132410C c5f856050c29d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad1290c]
01324114 c5f811050429d10a vmovups xmmword ptr [rip + 0xad12904], xmm0
0132411C 4809150d29d10a or qword ptr [rip + 0xad1290d], rdx
01324123 800d0e29d10a10 or byte ptr [rip + 0xad1290e], 0x10
0132412A c5da5cc2 vsubss xmm0, xmm4, xmm2
0132412E c5e8570c24 vxorps xmm1, xmm2, xmmword ptr [rsp]
01324133 89d8 mov eax, ebx
01324135 c5da5ec0 vdivss xmm0, xmm4, xmm0
01324139 c4e1a22ad0 vcvtsi2ss xmm2, xmm11, rax
0132413E c5ea59158a9a9508 vmulss xmm2, xmm2, dword ptr [rip + 0x8959a8a]
01324146 488b052b28d10a mov rax, qword ptr [rip + 0xad1282b]
0132414D c5fa59c9 vmulss xmm1, xmm0, xmm1
01324151 c5fa11909c030000 vmovss dword ptr [rax + 0x39c], xmm2
01324159 c5fa1198a0030000 vmovss dword ptr [rax + 0x3a0], xmm3
01324161 c5fa1188a4030000 vmovss dword ptr [rax + 0x3a4], xmm1
01324169 c5fa1180a8030000 vmovss dword ptr [rax + 0x3a8], xmm0
01324171 c5fa1005f371470c vmovss xmm0, dword ptr [rip + 0xc4771f3]
01324179 c5fa100d0b72470c vmovss xmm1, dword ptr [rip + 0xc47720b]
01324181 c5fa101d6f71470c vmovss xmm3, dword ptr [rip + 0xc47716f]
01324189 c5fa10251f81470c vmovss xmm4, dword ptr [rip + 0xc47811f]
01324191 c5fa11442450 vmovss dword ptr [rsp + 0x50], xmm0
01324197 c5fa1105d1781f0c vmovss dword ptr [rip + 0xc1f78d1], xmm0
0132419F c5f81005e971470c vmovups xmm0, xmmword ptr [rip + 0xc4771e9]
013241A7 c5f8299c2420010000 vmovaps xmmword ptr [rsp + 0x120], xmm3
013241B0 c5fa11a42400010000 vmovss dword ptr [rsp + 0x100], xmm4
013241B9 c5f016d0 vmovlhps xmm2, xmm1, xmm0
013241BD c5e8c6d0d8 vshufps xmm2, xmm2, xmm0, 0xd8
013241C2 c4e36921c930 vinsertps xmm1, xmm2, xmm1, 0x30
013241C8 c5f8110d80791f0c vmovups xmmword ptr [rip + 0xc1f7980], xmm1
013241D0 c4e379170586791f0c02 vextractps dword ptr [rip + 0xc1f7986], xmm0, 2
013241DA c4e379170564791f0c03 vextractps dword ptr [rip + 0xc1f7964], xmm0, 3
013241E4 c5fa10050071470c vmovss xmm0, dword ptr [rip + 0xc477100]
013241EC c5fa100d1071470c vmovss xmm1, dword ptr [rip + 0xc477110]
013241F4 c5fa11442460 vmovss dword ptr [rsp + 0x60], xmm0
013241FA c5fa11058e781f0c vmovss dword ptr [rip + 0xc1f788e], xmm0
01324202 c5f81005fe70470c vmovups xmm0, xmmword ptr [rip + 0xc4770fe]
0132420A c5f016d0 vmovlhps xmm2, xmm1, xmm0
0132420E c5e8c6d0d8 vshufps xmm2, xmm2, xmm0, 0xd8
01324213 c4e36921c930 vinsertps xmm1, xmm2, xmm1, 0x30
01324219 c5fb1015cf70470c vmovsd xmm2, qword ptr [rip + 0xc4770cf]
01324221 c5f8294c2420 vmovaps xmmword ptr [rsp + 0x20], xmm1
01324227 c5f8110d91781f0c vmovups xmmword ptr [rip + 0xc1f7891], xmm1
0132422F c5f8100ddd70470c vmovups xmm1, xmmword ptr [rip + 0xc4770dd]
01324237 c5f8299424c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm2
01324240 c4e36921d320 vinsertps xmm2, xmm2, xmm3, 0x20
01324246 c4e3790cc103 vblendps xmm0, xmm0, xmm1, 3
0132424C c5f8c6c092 vshufps xmm0, xmm0, xmm0, 0x92
01324251 c5f8110577781f0c vmovups xmmword ptr [rip + 0xc1f7877], xmm0
01324259 c4e3710c05bd70470c03 vblendps xmm0, xmm1, xmmword ptr [rip + 0xc4770bd], 3
01324263 c5f8c6c892 vshufps xmm1, xmm0, xmm0, 0x92
01324268 c5fa1005d070470c vmovss xmm0, dword ptr [rip + 0xc4770d0]
01324270 c5f8298c2440010000 vmovaps xmmword ptr [rsp + 0x140], xmm1
01324279 c5f8110d5f781f0c vmovups xmmword ptr [rip + 0xc1f785f], xmm1
01324281 c5fa100d6b70470c vmovss xmm1, dword ptr [rip + 0xc47706b]
01324289 c5fa118c2430010000 vmovss dword ptr [rsp + 0x130], xmm1
01324292 c5fa100dde70470c vmovss xmm1, dword ptr [rip + 0xc4770de]
0132429A c5fa118c24a0000000 vmovss dword ptr [rsp + 0xa0], xmm1
013242A3 c5fb100dc970470c vmovsd xmm1, qword ptr [rip + 0xc4770c9]
013242AB c4e37d18c901 vinsertf128 ymm1, ymm0, xmm1, 1
013242B1 c4e36921c030 vinsertps xmm0, xmm2, xmm0, 0x30
013242B7 c5fa10158970470c vmovss xmm2, dword ptr [rip + 0xc477089]
013242BF c4e3750cc00f vblendps ymm0, ymm1, ymm0, 0xf
013242C5 c4e37d180db570470c01 vinsertf128 ymm1, ymm0, xmmword ptr [rip + 0xc4770b5], 1
013242CF c5fdc6c102 vshufpd ymm0, ymm0, ymm1, 2
013242D4 c5fa100d00609508 vmovss xmm1, dword ptr [rip + 0x8956000]
013242DC c5fd1105b0771f0c vmovupd ymmword ptr [rip + 0xc1f77b0], ymm0
013242E4 c5da59057c70470c vmulss xmm0, xmm4, dword ptr [rip + 0xc47707c]
013242EC c4e2791825e75f9508 vbroadcastss xmm4, dword ptr [rip + 0x8955fe7]
013242F5 c5f25fc0 vmaxss xmm0, xmm1, xmm0
013242F9 c5f8100d4b70470c vmovups xmm1, xmmword ptr [rip + 0xc47704b]
01324301 c4e27918c0 vbroadcastss xmm0, xmm0
01324306 c5e816d9 vmovlhps xmm3, xmm2, xmm1
0132430A c5e0c6c9d8 vshufps xmm1, xmm3, xmm1, 0xd8
0132430F c4e37121ca30 vinsertps xmm1, xmm1, xmm2, 0x30
01324315 c4e27918153670470c vbroadcastss xmm2, dword ptr [rip + 0xc477036]
0132431E c5f059ca vmulps xmm1, xmm1, xmm2
01324322 c4e2791815615d9508 vbroadcastss xmm2, dword ptr [rip + 0x8955d61]
0132432B c5f853da vrcpps xmm3, xmm2
0132432F c4e261acd4 vfnmadd213ps xmm2, xmm3, xmm4
01324334 c4e26198d3 vfmadd132ps xmm2, xmm3, xmm3
01324339 c5e859c0 vmulps xmm0, xmm2, xmm0
0132433D c4e27918151e70470c vbroadcastss xmm2, dword ptr [rip + 0xc47701e]
01324346 c5f859c9 vmulps xmm1, xmm0, xmm1
0132434A c5f8110dce771f0c vmovups xmmword ptr [rip + 0xc1f77ce], xmm1
01324352 c4e379040df86f470c79 vpermilps xmm1, xmmword ptr [rip + 0xc476ff8], 0x79
0132435C c5f059ca vmulps xmm1, xmm1, xmm2
01324360 c5f859c1 vmulps xmm0, xmm0, xmm1
01324364 c5fa100de071470c vmovss xmm1, dword ptr [rip + 0xc4771e0]
0132436C c5f811050c771f0c vmovups xmmword ptr [rip + 0xc1f770c], xmm0
01324374 c5f81005d471470c vmovups xmm0, xmmword ptr [rip + 0xc4771d4]
0132437C c5f016d0 vmovlhps xmm2, xmm1, xmm0
01324380 c5e8c6d0d8 vshufps xmm2, xmm2, xmm0, 0xd8
01324385 c5f81205cf68470c vmovlps xmm0, xmm0, qword ptr [rip + 0xc4768cf]
0132438D c4e36921c930 vinsertps xmm1, xmm2, xmm1, 0x30
01324393 c5f8110d55771f0c vmovups xmmword ptr [rip + 0xc1f7755], xmm1
0132439B c5f8c6c0d2 vshufps xmm0, xmm0, xmm0, 0xd2
013243A0 c4e3792105c671470c30 vinsertps xmm0, xmm0, dword ptr [rip + 0xc4771c6], 0x30
013243AA c5f829842490000000 vmovaps xmmword ptr [rsp + 0x90], xmm0
013243B3 c5fa10058d9c9508 vmovss xmm0, dword ptr [rip + 0x8959c8d]
013243BB e84044c407 call 0x8f68800
013243C0 c5f8288c2490000000 vmovaps xmm1, xmmword ptr [rsp + 0x90]
013243C9 c5fa59442450 vmulss xmm0, xmm0, dword ptr [rsp + 0x50]
013243CF c5fa10b42400010000 vmovss xmm6, dword ptr [rsp + 0x100]
013243D8 c5fa5905906f470c vmulss xmm0, xmm0, dword ptr [rip + 0xc476f90]
013243E0 c5f8110d18771f0c vmovups xmmword ptr [rip + 0xc1f7718], xmm1
013243E8 c5fb100d8471470c vmovsd xmm1, qword ptr [rip + 0xc477184]
013243F0 c5fa11054cd17b09 vmovss dword ptr [rip + 0x97bd14c], xmm0
013243F8 c5fa108424a0000000 vmovss xmm0, dword ptr [rsp + 0xa0]
01324401 c5fa59058b9e9508 vmulss xmm0, xmm0, dword ptr [rip + 0x8959e8b]
01324409 c5fb110dff761f0c vmovsd qword ptr [rip + 0xc1f76ff], xmm1
01324411 c5fa100d6371470c vmovss xmm1, dword ptr [rip + 0xc477163]
01324419 c5fa110df7761f0c vmovss dword ptr [rip + 0xc1f76f7], xmm1
01324421 c5f8100d277e470c vmovups xmm1, xmmword ptr [rip + 0xc477e27]
01324429 c5fa110517d17b09 vmovss dword ptr [rip + 0x97bd117], xmm0
01324431 c5fa10056f7e470c vmovss xmm0, dword ptr [rip + 0xc477e6f]
01324439 c5f8110d1f761f0c vmovups xmmword ptr [rip + 0xc1f761f], xmm1
01324441 c5f8100d177e470c vmovups xmm1, xmmword ptr [rip + 0xc477e17]
01324449 c5f82ec6 vucomiss xmm0, xmm6
0132444D c5f8110d2b771f0c vmovups xmmword ptr [rip + 0xc1f772b], xmm1
01324455 c5fa100d4f7e470c vmovss xmm1, dword ptr [rip + 0xc477e4f]
0132445D 0f8622270000 jbe 0x1326b85
01324463 c5f82ec1 vucomiss xmm0, xmm1
01324467 0f8618270000 jbe 0x1326b85
0132446D c5f81015eb751f0c vmovups xmm2, xmmword ptr [rip + 0xc1f75eb]
01324475 c5f8111523771f0c vmovups xmmword ptr [rip + 0xc1f7723], xmm2
0132447D c5f8289424c0000000 vmovaps xmm2, xmmword ptr [rsp + 0xc0]
01324486 c5ea59542460 vmulss xmm2, xmm2, dword ptr [rsp + 0x60]
0132448C c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01324492 c5f82ec1 vucomiss xmm0, xmm1
01324496 48b90000000000010000 movabs rcx, 0x10000000000
013244A0 48ba1000000010000000 movabs rdx, 0x1000000010
013244AA c5fa1115fe761f0c vmovss dword ptr [rip + 0xc1f76fe], xmm2
013244B2 0f8618a50000 jbe 0x132e9d0
013244B8 c5f8100dc0761f0c vmovups xmm1, xmmword ptr [rip + 0xc1f76c0]
013244C0 c4e279181563789508 vbroadcastss xmm2, dword ptr [rip + 0x8957863]
013244C9 c4e2791805ee979508 vbroadcastss xmm0, dword ptr [rip + 0x89597ee]
013244D2 c5e057db vxorps xmm3, xmm3, xmm3
013244D6 c5f81125e2761f0c vmovups xmmword ptr [rip + 0xc1f76e2], xmm4
013244DE c57a103d9e729508 vmovss xmm15, dword ptr [rip + 0x895729e]
013244E6 803dd324d10a01 cmp byte ptr [rip + 0xad124d3], 1
013244ED c5f059d2 vmulps xmm2, xmm1, xmm2
013244F1 c4e279b81566751f0c vfmadd231ps xmm2, xmm0, xmmword ptr [rip + 0xc1f7566]
013244FA c5f0570c24 vxorps xmm1, xmm1, xmmword ptr [rsp]
013244FF c5e859c2 vmulps xmm0, xmm2, xmm2
01324503 c4e3790cc308 vblendps xmm0, xmm0, xmm3, 8
01324509 c5fb7cc0 vhaddps xmm0, xmm0, xmm0
0132450D c5fb7cc0 vhaddps xmm0, xmm0, xmm0
01324511 c5f852e0 vrsqrtps xmm4, xmm0
01324515 c5d859ec vmulps xmm5, xmm4, xmm4
01324519 c5d059c0 vmulps xmm0, xmm5, xmm0
0132451D c4e279182dde769508 vbroadcastss xmm5, dword ptr [rip + 0x89576de]
01324526 c4e251aac5 vfmsub213ps xmm0, xmm5, xmm5
0132452B c5fa102de1445f09 vmovss xmm5, dword ptr [rip + 0x95f44e1]
01324533 c4e25998c4 vfmadd132ps xmm0, xmm4, xmm4
01324538 c5fa10259c5d9508 vmovss xmm4, dword ptr [rip + 0x8955d9c]
01324540 c5f859c2 vmulps xmm0, xmm0, xmm2
01324544 c5fa1015b8d07b09 vmovss xmm2, dword ptr [rip + 0x97bd0b8]
0132454C c5f811051c761f0c vmovups xmmword ptr [rip + 0xc1f761c], xmm0
01324554 c5f859c1 vmulps xmm0, xmm0, xmm1
01324558 c5fa100da0d07b09 vmovss xmm1, dword ptr [rip + 0x97bd0a0]
01324560 c4e3790cc308 vblendps xmm0, xmm0, xmm3, 8
01324566 c5fb7cc0 vhaddps xmm0, xmm0, xmm0
0132456A c5ea5cd1 vsubss xmm2, xmm2, xmm1
0132456E c4e249a9d1 vfmadd213ss xmm2, xmm6, xmm1
01324573 c5fa100da5d07b09 vmovss xmm1, dword ptr [rip + 0x97bd0a5]
0132457B c5fb7cc0 vhaddps xmm0, xmm0, xmm0
0132457F c4c201a9c7 vfmadd213ss xmm0, xmm15, xmm15
01324584 c5fa110504761f0c vmovss dword ptr [rip + 0xc1f7604], xmm0
0132458C c5fa10050c6e470c vmovss xmm0, dword ptr [rip + 0xc476e0c]
01324594 c578100524751f0c vmovups xmm8, xmmword ptr [rip + 0xc1f7524]
0132459C c5fa1105c4cf7b09 vmovss dword ptr [rip + 0x97bcfc4], xmm0
013245A4 c5ca5905206e470c vmulss xmm0, xmm6, dword ptr [rip + 0xc476e20]
013245AC c5da5fc0 vmaxss xmm0, xmm4, xmm0
013245B0 c5fa5905f46d470c vmulss xmm0, xmm0, dword ptr [rip + 0xc476df4]
013245B8 c5ea59c0 vmulss xmm0, xmm2, xmm0
013245BC c5fa101560d07b09 vmovss xmm2, dword ptr [rip + 0x97bd060]
013245C4 c4e27918c0 vbroadcastss xmm0, xmm0
013245C9 c5f859051fd07b09 vmulps xmm0, xmm0, xmmword ptr [rip + 0x97bd01f]
013245D1 c5ea5cd1 vsubss xmm2, xmm2, xmm1
013245D5 c4e249a9d1 vfmadd213ss xmm2, xmm6, xmm1
013245DA c5fa100d5ed07b09 vmovss xmm1, dword ptr [rip + 0x97bd05e]
013245E2 c5f8110586cf7b09 vmovups xmmword ptr [rip + 0x97bcf86], xmm0
013245EA c5ca5905de6d470c vmulss xmm0, xmm6, dword ptr [rip + 0xc476dde]
013245F2 c5da5fc0 vmaxss xmm0, xmm4, xmm0
013245F6 c5fa5905b26d470c vmulss xmm0, xmm0, dword ptr [rip + 0xc476db2]
013245FE c5ea59c0 vmulss xmm0, xmm2, xmm0
01324602 c5fa10153ad07b09 vmovss xmm2, dword ptr [rip + 0x97bd03a]
0132460A c4e27918c0 vbroadcastss xmm0, xmm0
0132460F c5f85905f9cf7b09 vmulps xmm0, xmm0, xmmword ptr [rip + 0x97bcff9]
01324617 c5ea5cd1 vsubss xmm2, xmm2, xmm1
0132461B c4e249a9d1 vfmadd213ss xmm2, xmm6, xmm1
01324620 c5ca590da06d470c vmulss xmm1, xmm6, dword ptr [rip + 0xc476da0]
01324628 c5f8110560cf7b09 vmovups xmmword ptr [rip + 0x97bcf60], xmm0
01324630 c5ca59059c6d470c vmulss xmm0, xmm6, dword ptr [rip + 0xc476d9c]
01324638 c5da5fc9 vmaxss xmm1, xmm4, xmm1
0132463C c5f2590d646d470c vmulss xmm1, xmm1, dword ptr [rip + 0xc476d64]
01324644 c5da5fc0 vmaxss xmm0, xmm4, xmm0
01324648 c5fa5905646d470c vmulss xmm0, xmm0, dword ptr [rip + 0xc476d64]
01324650 c5fa110df0cf7b09 vmovss dword ptr [rip + 0x97bcff0], xmm1
01324658 c5ea59c0 vmulss xmm0, xmm2, xmm0
0132465C c5f810156c741f0c vmovups xmm2, xmmword ptr [rip + 0xc1f746c]
01324664 c4e27918c0 vbroadcastss xmm0, xmm0
01324669 c5f85905bfcf7b09 vmulps xmm0, xmm0, xmmword ptr [rip + 0x97bcfbf]
01324671 c5f8110537cf7b09 vmovups xmmword ptr [rip + 0x97bcf37], xmm0
01324679 c5fa100547887809 vmovss xmm0, dword ptr [rip + 0x9788847]
01324681 c5fa11054fcf7b09 vmovss dword ptr [rip + 0x97bcf4f], xmm0
01324689 c5ca5905336d470c vmulss xmm0, xmm6, dword ptr [rip + 0xc476d33]
01324691 c5fb10350f7c470c vmovsd xmm6, qword ptr [rip + 0xc477c0f]
01324699 c5da5fc0 vmaxss xmm0, xmm4, xmm0
0132469D c5fa5905ff6c470c vmulss xmm0, xmm0, dword ptr [rip + 0xc476cff]
013246A5 c5fa11059fcf7b09 vmovss dword ptr [rip + 0x97bcf9f], xmm0
013246AD c5fa1005036d470c vmovss xmm0, dword ptr [rip + 0xc476d03]
013246B5 c5fa110593cf7b09 vmovss dword ptr [rip + 0x97bcf93], xmm0
013246BD c5fa1005f76c470c vmovss xmm0, dword ptr [rip + 0xc476cf7]
013246C5 c5fa590587cf7b09 vmulss xmm0, xmm0, dword ptr [rip + 0x97bcf87]
013246CD c5da5ec0 vdivss xmm0, xmm4, xmm0
013246D1 c5fa1105f7ce7b09 vmovss dword ptr [rip + 0x97bcef7], xmm0
013246D9 c5fa1005df6c470c vmovss xmm0, dword ptr [rip + 0xc476cdf]
013246E1 c5fa59056fcf7b09 vmulss xmm0, xmm0, dword ptr [rip + 0x97bcf6f]
013246E9 c5da5ec0 vdivss xmm0, xmm4, xmm0
013246ED c5fa1105dfce7b09 vmovss dword ptr [rip + 0x97bcedf], xmm0
013246F5 c5fa100597731f0c vmovss xmm0, dword ptr [rip + 0xc1f7397]
013246FD c5fa591d8b731f0c vmulss xmm3, xmm0, dword ptr [rip + 0xc1f738b]
01324705 c5fa10058f731f0c vmovss xmm0, dword ptr [rip + 0xc1f738f]
0132470D c5fa593d83731f0c vmulss xmm7, xmm0, dword ptr [rip + 0xc1f7383]
01324715 0f85b7000000 jne 0x13247d2
0132471B 48833d5522d10a00 cmp qword ptr [rip + 0xad12255], 0
01324723 0f84a9000000 je 0x13247d2
01324729 48833d8f550c0900 cmp qword ptr [rip + 0x90c558f], 0
01324731 0f85a7a20000 jne 0x132e9de
01324737 64488b042500000000 mov rax, qword ptr fs:[0]
01324740 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01324747 4885c0 test rax, rax
0132474A 7404 je 0x1324750
0132474C 48094820 or qword ptr [rax + 0x20], rcx
01324750 48833d10560c0900 cmp qword ptr [rip + 0x90c5610], 0
01324758 0f8585a30000 jne 0x132eae3
0132475E 64488b042500000000 mov rax, qword ptr fs:[0]
01324767 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132476E 4885c0 test rax, rax
01324771 0f8562a40000 jne 0x132ebd9
01324777 48833d51550c0900 cmp qword ptr [rip + 0x90c5551], 0
0132477F 0f855da40000 jne 0x132ebe2
01324785 64488b042500000000 mov rax, qword ptr fs:[0]
0132478E 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01324795 0f84c5a40000 je 0x132ec60
0132479B c4e27d1805d8749508 vbroadcastss ymm0, dword ptr [rip + 0x89574d8]
013247A4 c5fc560d5422d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad12254]
013247AC c5fc110d4c22d10a vmovups ymmword ptr [rip + 0xad1224c], ymm1
013247B4 c5f856056422d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad12264]
013247BC c5f811055c22d10a vmovups xmmword ptr [rip + 0xad1225c], xmm0
013247C4 4809156522d10a or qword ptr [rip + 0xad12265], rdx
013247CB 800d6622d10a10 or byte ptr [rip + 0xad12266], 0x10
013247D2 c5da5ee5 vdivss xmm4, xmm4, xmm5
013247D6 c4e27918c7 vbroadcastss xmm0, xmm7
013247DB c4e27918cb vbroadcastss xmm1, xmm3
013247E0 488b059121d10a mov rax, qword ptr [rip + 0xad12191]
013247E7 c5c258db vaddss xmm3, xmm7, xmm3
013247EB c5f859c2 vmulps xmm0, xmm0, xmm2
013247EF c5f059d2 vmulps xmm2, xmm1, xmm2
013247F3 c5b859c9 vmulps xmm1, xmm8, xmm1
013247F7 c4e37121ca30 vinsertps xmm1, xmm1, xmm2, 0x30
013247FD c5fa11a0c4040000 vmovss dword ptr [rax + 0x4c4], xmm4
01324805 c5fa1198c8040000 vmovss dword ptr [rax + 0x4c8], xmm3
0132480D c5f81188cc040000 vmovups xmmword ptr [rax + 0x4cc], xmm1
01324815 c5e8c6ce49 vshufps xmm1, xmm2, xmm6, 0x49
0132481A c5f81188dc040000 vmovups xmmword ptr [rax + 0x4dc], xmm1
01324822 c780ec04000000000000 mov dword ptr [rax + 0x4ec], 0
0132482C c5f81380f0040000 vmovlps qword ptr [rax + 0x4f0], xmm0
01324834 c4e3791780f804000002 vextractps dword ptr [rax + 0x4f8], xmm0, 2
0132483E c5fa100d627a470c vmovss xmm1, dword ptr [rip + 0xc477a62]
01324846 c5f82e0d5e7a470c vucomiss xmm1, dword ptr [rip + 0xc477a5e]
0132484E c5fb1005ca66470c vmovsd xmm0, qword ptr [rip + 0xc4766ca]
01324856 c5f8c6c0e1 vshufps xmm0, xmm0, xmm0, 0xe1
0132485B c5f813054df6fe0a vmovlps qword ptr [rip + 0xafef64d], xmm0
01324863 0f8644a50000 jbe 0x132edad
01324869 488d05f0711f0c lea rax, [rip + 0xc1f71f0]
01324870 c4e2791805339c9508 vbroadcastss xmm0, dword ptr [rip + 0x8959c33]
01324879 c5f85908 vmulps xmm1, xmm0, xmmword ptr [rax]
0132487D c4e279183d7e739508 vbroadcastss xmm7, dword ptr [rip + 0x895737e]
01324886 c5f857c0 vxorps xmm0, xmm0, xmm0
0132488A c5f059d1 vmulps xmm2, xmm1, xmm1
0132488E c4e3690cd008 vblendps xmm2, xmm2, xmm0, 8
01324894 c5eb7cd2 vhaddps xmm2, xmm2, xmm2
01324898 c5eb7cd2 vhaddps xmm2, xmm2, xmm2
0132489C c5f852da vrsqrtps xmm3, xmm2
013248A0 c5e059e3 vmulps xmm4, xmm3, xmm3
013248A4 c5d859d2 vmulps xmm2, xmm4, xmm2
013248A8 c4e241aad7 vfmsub213ps xmm2, xmm7, xmm7
013248AD c4e2619ed3 vfnmsub132ps xmm2, xmm3, xmm3
013248B2 c5e859c9 vmulps xmm1, xmm2, xmm1
013248B6 c5f0591d32767808 vmulps xmm3, xmm1, xmmword ptr [rip + 0x8787632]
013248BE c4e37121d134 vinsertps xmm2, xmm1, xmm1, 0x34
013248C4 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
013248CA c5e059e3 vmulps xmm4, xmm3, xmm3
013248CE c5db7ce4 vhaddps xmm4, xmm4, xmm4
013248D2 c4e27918e4 vbroadcastss xmm4, xmm4
013248D7 c5f852ec vrsqrtps xmm5, xmm4
013248DB c5d059f5 vmulps xmm6, xmm5, xmm5
013248DF c5c859e4 vmulps xmm4, xmm6, xmm4
013248E3 c4e241aae7 vfmsub213ps xmm4, xmm7, xmm7
013248E8 c4e25198e5 vfmadd132ps xmm4, xmm5, xmm5
013248ED c5e859ea vmulps xmm5, xmm2, xmm2
013248F1 c5fa10150b739508 vmovss xmm2, dword ptr [rip + 0x895730b]
013248F9 c4e3510cf008 vblendps xmm6, xmm5, xmm0, 8
013248FF c5d859db vmulps xmm3, xmm4, xmm3
01324903 c5fa11942400020000 vmovss dword ptr [rsp + 0x200], xmm2
0132490C c5e059e3 vmulps xmm4, xmm3, xmm3
01324910 c5db7ce4 vhaddps xmm4, xmm4, xmm4
01324914 c5da52ec vrsqrtss xmm5, xmm4, xmm4
01324918 c5d259fd vmulss xmm7, xmm5, xmm5
0132491C c5c259fc vmulss xmm7, xmm7, xmm4
01324920 c4c269a9ff vfmadd213ss xmm7, xmm2, xmm15
01324925 c4e25199fd vfmadd132ss xmm7, xmm5, xmm5
0132492A c5fa102d9a949508 vmovss xmm5, dword ptr [rip + 0x895949a]
01324932 c5c259fc vmulss xmm7, xmm7, xmm4
01324936 c5d2c2e402 vcmpless xmm4, xmm5, xmm4
0132493B c5d854ff vandps xmm7, xmm4, xmm7
0132493F c5fa102561909508 vmovss xmm4, dword ptr [rip + 0x8959061]
01324947 c5f82ee7 vucomiss xmm4, xmm7
0132494B c5f828fb vmovaps xmm7, xmm3
0132494F 7208 jb 0x1324959
01324951 c5f8103d17827908 vmovups xmm7, xmmword ptr [rip + 0x8798217]
01324959 c54059cf vmulps xmm9, xmm7, xmm7
0132495D c5cb7cf6 vhaddps xmm6, xmm6, xmm6
01324961 c57a100573599508 vmovss xmm8, dword ptr [rip + 0x8955973]
01324969 c441337cc9 vhaddps xmm9, xmm9, xmm9
0132496E c4413252d1 vrsqrtss xmm10, xmm9, xmm9
01324973 c4412a59da vmulss xmm11, xmm10, xmm10
01324978 c4412259d9 vmulss xmm11, xmm11, xmm9
0132497D c46201991d7e729508 vfmadd132ss xmm11, xmm15, dword ptr [rip + 0x895727e]
01324986 c4422999da vfmadd132ss xmm11, xmm10, xmm10
0132498B c4412259d1 vmulss xmm10, xmm11, xmm9
01324990 c44152c2c902 vcmpless xmm9, xmm5, xmm9
01324996 c4413054ca vandps xmm9, xmm9, xmm10
0132499B 7208 jb 0x13249a5
0132499D c5f8101ddb797908 vmovups xmm3, xmmword ptr [rip + 0x87979db]
013249A5 c54b7cd6 vhaddps xmm10, xmm6, xmm6
013249A9 c4e2791835ba629508 vbroadcastss xmm6, dword ptr [rip + 0x89562ba]
013249B2 c53859c7 vmulps xmm8, xmm8, xmm7
013249B6 c4c1782ee1 vucomiss xmm4, xmm9
013249BB 7204 jb 0x13249c1
013249BD c5f828fe vmovaps xmm7, xmm6
013249C1 c57b12cf vmovddup xmm9, xmm7
013249C5 c4e27918f6 vbroadcastss xmm6, xmm6
013249CA c4413b7cc0 vhaddps xmm8, xmm8, xmm8
013249CF c5b059f6 vmulps xmm6, xmm9, xmm6
013249D3 c54b7cce vhaddps xmm9, xmm6, xmm6
013249D7 c5c059f7 vmulps xmm6, xmm7, xmm7
013249DB c54b7cde vhaddps xmm11, xmm6, xmm6
013249DF c4c17852f2 vrsqrtps xmm6, xmm10
013249E4 c4412252e3 vrsqrtss xmm12, xmm11, xmm11
013249E9 c4411a59ec vmulss xmm13, xmm12, xmm12
013249EE c4411259eb vmulss xmm13, xmm13, xmm11
013249F3 c46201992d08729508 vfmadd132ss xmm13, xmm15, dword ptr [rip + 0x8957208]
013249FC c4421999ec vfmadd132ss xmm13, xmm12, xmm12
01324A01 c4411259e3 vmulss xmm12, xmm13, xmm11
01324A06 c44152c2db02 vcmpless xmm11, xmm5, xmm11
01324A0C c4412054dc vandps xmm11, xmm11, xmm12
01324A11 c4c1782ee3 vucomiss xmm4, xmm11
01324A16 7208 jb 0x1324a20
01324A18 c5f8103dc0ab7808 vmovups xmm7, xmmword ptr [rip + 0x878abc0]
01324A20 c57b12e7 vmovddup xmm12, xmm7
01324A24 c5c059ff vmulps xmm7, xmm7, xmm7
01324A28 c57b121df8179708 vmovddup xmm11, qword ptr [rip + 0x89717f8]
01324A30 c54859ee vmulps xmm13, xmm6, xmm6
01324A34 c5437cf7 vhaddps xmm14, xmm7, xmm7
01324A38 c4c33921f91c vinsertps xmm7, xmm8, xmm9, 0x1c
01324A3E c4411859db vmulps xmm11, xmm12, xmm11
01324A43 c4410a52c6 vrsqrtss xmm8, xmm14, xmm14
01324A48 c441237cdb vhaddps xmm11, xmm11, xmm11
01324A4D c4413a59c8 vmulss xmm9, xmm8, xmm8
01324A52 c4413259ce vmulss xmm9, xmm9, xmm14
01324A57 c46201990da4719508 vfmadd132ss xmm9, xmm15, dword ptr [rip + 0x89571a4]
01324A60 c4423999c8 vfmadd132ss xmm9, xmm8, xmm8
01324A65 c4413259c6 vmulss xmm8, xmm9, xmm14
01324A6A c44152c2ce02 vcmpless xmm9, xmm5, xmm14
01324A70 c4413054c0 vandps xmm8, xmm9, xmm8
01324A75 c4c1782ee0 vucomiss xmm4, xmm8
01324A7A 720b jb 0x1324a87
01324A7C c462791805af669508 vbroadcastss xmm8, dword ptr [rip + 0x89566af]
01324A85 eb0d jmp 0x1324a94
01324A87 c57b1205010e9708 vmovddup xmm8, qword ptr [rip + 0x8970e01]
01324A8F c4411859c0 vmulps xmm8, xmm12, xmm8
01324A94 c4411059d2 vmulps xmm10, xmm13, xmm10
01324A99 c56059eb vmulps xmm13, xmm3, xmm3
01324A9D c4413b7cf0 vhaddps xmm14, xmm8, xmm8
01324AA2 c5fa1015da6c9508 vmovss xmm2, dword ptr [rip + 0x8956cda]
01324AAA c57b12056e0f9708 vmovddup xmm8, qword ptr [rip + 0x8970f6e]
01324AB2 c5405fc8 vmaxps xmm9, xmm7, xmm0
01324AB6 c5fb12fb vmovddup xmm7, xmm3
01324ABA c441137ced vhaddps xmm13, xmm13, xmm13
01324ABF c4432121de1c vinsertps xmm11, xmm11, xmm14, 0x1c
01324AC5 c5b859ff vmulps xmm7, xmm8, xmm7
01324AC9 c462791805e2869508 vbroadcastss xmm8, dword ptr [rip + 0x89586e2]
01324AD2 c5205fd8 vmaxps xmm11, xmm11, xmm0
01324AD6 c4411252f5 vrsqrtss xmm14, xmm13, xmm13
01324ADB c5437ce7 vhaddps xmm12, xmm7, xmm7
01324ADF c4e279183d587b9508 vbroadcastss xmm7, dword ptr [rip + 0x8957b58]
01324AE8 c4410a59fe vmulss xmm15, xmm14, xmm14
01324AED c4410259fd vmulss xmm15, xmm15, xmm13
01324AF2 c46269993d09719508 vfmadd132ss xmm15, xmm2, dword ptr [rip + 0x8957109]
01324AFB c4420999fe vfmadd132ss xmm15, xmm14, xmm14
01324B00 c4410259f5 vmulss xmm14, xmm15, xmm13
01324B05 c44152c2ed02 vcmpless xmm13, xmm5, xmm13
01324B0B c4411054ee vandps xmm13, xmm13, xmm14
01324B10 c4c1782ee5 vucomiss xmm4, xmm13
01324B15 7208 jb 0x1324b1f
01324B17 c5f8101d01b97908 vmovups xmm3, xmmword ptr [rip + 0x879b901]
01324B1F c57b1235710d9708 vmovddup xmm14, qword ptr [rip + 0x8970d71]
01324B27 c57b12eb vmovddup xmm13, xmm3
01324B2B c5fa1015516c9508 vmovss xmm2, dword ptr [rip + 0x8956c51]
01324B33 c44241a8c8 vfmadd213ps xmm9, xmm7, xmm8
01324B38 c44241a8d8 vfmadd213ps xmm11, xmm7, xmm8
01324B3D c4411059ee vmulps xmm13, xmm13, xmm14
01324B42 c462791835b9709508 vbroadcastss xmm14, dword ptr [rip + 0x89570b9]
01324B4B c441137ced vhaddps xmm13, xmm13, xmm13
01324B50 c44209aad6 vfmsub213ps xmm10, xmm14, xmm14
01324B55 c4431921e51c vinsertps xmm12, xmm12, xmm13, 0x1c
01324B5B c56059eb vmulps xmm13, xmm3, xmm3
01324B5F c5185fe0 vmaxps xmm12, xmm12, xmm0
01324B63 c44241a8e0 vfmadd213ps xmm12, xmm7, xmm8
01324B68 c441137ced vhaddps xmm13, xmm13, xmm13
01324B6D c4411252f5 vrsqrtss xmm14, xmm13, xmm13
01324B72 c4410a59fe vmulss xmm15, xmm14, xmm14
01324B77 c4410259fd vmulss xmm15, xmm15, xmm13
01324B7C c46269993d7f709508 vfmadd132ss xmm15, xmm2, dword ptr [rip + 0x895707f]
01324B85 c4420999fe vfmadd132ss xmm15, xmm14, xmm14
01324B8A c4410259f5 vmulss xmm14, xmm15, xmm13
01324B8F c44152c2ed02 vcmpless xmm13, xmm5, xmm13
01324B95 c4411054ee vandps xmm13, xmm13, xmm14
01324B9A c4c1782ee5 vucomiss xmm4, xmm13
01324B9F 7208 jb 0x1324ba9
01324BA1 c5f8101dd7e97808 vmovups xmm3, xmmword ptr [rip + 0x878e9d7]
01324BA9 c56059eb vmulps xmm13, xmm3, xmm3
01324BAD c5fa1015cf6b9508 vmovss xmm2, dword ptr [rip + 0x8956bcf]
01324BB5 c4e229b8f6 vfmadd231ps xmm6, xmm10, xmm6
01324BBA c57b12d3 vmovddup xmm10, xmm3
01324BBE c441137ced vhaddps xmm13, xmm13, xmm13
01324BC3 c4411252f5 vrsqrtss xmm14, xmm13, xmm13
01324BC8 c4c152c2ed02 vcmpless xmm5, xmm5, xmm13
01324BCE c4410a59fe vmulss xmm15, xmm14, xmm14
01324BD3 c4410259fd vmulss xmm15, xmm15, xmm13
01324BD8 c46269993d23709508 vfmadd132ss xmm15, xmm2, dword ptr [rip + 0x8957023]
01324BE1 c5fb121557ff9608 vmovddup xmm2, qword ptr [rip + 0x896ff57]
01324BE9 c5a859da vmulps xmm3, xmm10, xmm2
01324BED c5e37cdb vhaddps xmm3, xmm3, xmm3
01324BF1 c4420999fe vfmadd132ss xmm15, xmm14, xmm14
01324BF6 c4410259f5 vmulss xmm14, xmm15, xmm13
01324BFB c46279183dd8569508 vbroadcastss xmm15, dword ptr [rip + 0x89556d8]
01324C04 c50854ed vandps xmm13, xmm14, xmm5
01324C08 c4c1782ee5 vucomiss xmm4, xmm13
01324C0D c4c1005de9 vminps xmm5, xmm15, xmm9
01324C12 c4c1005de3 vminps xmm4, xmm15, xmm11
01324C17 c441005dec vminps xmm13, xmm15, xmm12
01324C1C c530c2c805 vcmpnltps xmm9, xmm9, xmm0
01324C21 c520c2d805 vcmpnltps xmm11, xmm11, xmm0
01324C26 c518c2e005 vcmpnltps xmm12, xmm12, xmm0
01324C2B 720a jb 0x1324c37
01324C2D c57b121593f99608 vmovddup xmm10, qword ptr [rip + 0x896f993]
01324C35 eb0d jmp 0x1324c44
01324C37 c57b123581129708 vmovddup xmm14, qword ptr [rip + 0x8971281]
01324C3F c4412859d6 vmulps xmm10, xmm10, xmm14
01324C44 c4412b7cd2 vhaddps xmm10, xmm10, xmm10
01324C49 c5f0594c2420 vmulps xmm1, xmm1, xmmword ptr [rsp + 0x20]
01324C4F c5b054d5 vandps xmm2, xmm9, xmm5
01324C53 c5fc29542460 vmovaps ymmword ptr [rsp + 0x60], ymm2
01324C59 c5a054d4 vandps xmm2, xmm11, xmm4
01324C5D c5fc299424c0000000 vmovaps ymmword ptr [rsp + 0xc0], ymm2
01324C66 c4c11854d5 vandps xmm2, xmm12, xmm13
01324C6B c5f829542450 vmovaps xmmword ptr [rsp + 0x50], xmm2
01324C71 c4c36121da1c vinsertps xmm3, xmm3, xmm10, 0x1c
01324C77 c5e05fd8 vmaxps xmm3, xmm3, xmm0
01324C7B c4c261a8f8 vfmadd213ps xmm7, xmm3, xmm8
01324C80 c4e279181d53569508 vbroadcastss xmm3, dword ptr [rip + 0x8955653]
01324C89 c5f059ce vmulps xmm1, xmm1, xmm6
01324C8D c5c0c2e005 vcmpnltps xmm4, xmm7, xmm0
01324C92 c4e3710cc008 vblendps xmm0, xmm1, xmm0, 8
01324C98 c5fb7cc0 vhaddps xmm0, xmm0, xmm0
01324C9C c5e05ddf vminps xmm3, xmm3, xmm7
01324CA0 c5d854d3 vandps xmm2, xmm4, xmm3
01324CA4 c5f8299424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm2
01324CAD c5fb7cc0 vhaddps xmm0, xmm0, xmm0
01324CB1 e80a3bc407 call 0x8f687c0
01324CB6 c5fa101d1e569508 vmovss xmm3, dword ptr [rip + 0x895561e]
01324CBE c5fa1025eef1fe0a vmovss xmm4, dword ptr [rip + 0xafef1ee]
01324CC6 c5f828d0 vmovaps xmm2, xmm0
01324CCA c5e25c2ddef1fe0a vsubss xmm5, xmm3, dword ptr [rip + 0xafef1de]
01324CD2 803de71cd10a01 cmp byte ptr [rip + 0xad11ce7], 1
01324CD9 48bf0000000000010000 movabs rdi, 0x10000000000
01324CE3 49b81000000010000000 movabs r8, 0x1000000010
01324CED c5e25ec4 vdivss xmm0, xmm3, xmm4
01324CF1 c5fa590d27719508 vmulss xmm1, xmm0, dword ptr [rip + 0x8957127]
01324CF9 c4e37921f110 vinsertps xmm6, xmm0, xmm1, 0x10
01324CFF 0f85b7000000 jne 0x1324dbc
01324D05 48833d6b1cd10a00 cmp qword ptr [rip + 0xad11c6b], 0
01324D0D 0f84a9000000 je 0x1324dbc
01324D13 48833da54f0c0900 cmp qword ptr [rip + 0x90c4fa5], 0
01324D1B 0f8598a00000 jne 0x132edb9
01324D21 64488b042500000000 mov rax, qword ptr fs:[0]
01324D2A 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01324D31 4885c0 test rax, rax
01324D34 7404 je 0x1324d3a
01324D36 48097820 or qword ptr [rax + 0x20], rdi
01324D3A 48833d26500c0900 cmp qword ptr [rip + 0x90c5026], 0
01324D42 0f8542a10000 jne 0x132ee8a
01324D48 64488b042500000000 mov rax, qword ptr fs:[0]
01324D51 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01324D58 4885c0 test rax, rax
01324D5B 0f85f5a10000 jne 0x132ef56
01324D61 48833d674f0c0900 cmp qword ptr [rip + 0x90c4f67], 0
01324D69 0f85f0a10000 jne 0x132ef5f
01324D6F 64488b042500000000 mov rax, qword ptr fs:[0]
01324D78 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01324D7F 0f8442a20000 je 0x132efc7
01324D85 c4e27d1805ee6e9508 vbroadcastss ymm0, dword ptr [rip + 0x8956eee]
01324D8E c5fc560d6a1cd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad11c6a]
01324D96 c5fc110d621cd10a vmovups ymmword ptr [rip + 0xad11c62], ymm1
01324D9E c5f856057a1cd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad11c7a]
01324DA6 c5f81105721cd10a vmovups xmmword ptr [rip + 0xad11c72], xmm0
01324DAE 4c09057b1cd10a or qword ptr [rip + 0xad11c7b], r8
01324DB5 800d7c1cd10a10 or byte ptr [rip + 0xad11c7c], 0x10
01324DBC c5fc288424c0000000 vmovaps ymm0, ymmword ptr [rsp + 0xc0]
01324DC5 c5fc284c2460 vmovaps ymm1, ymmword ptr [rsp + 0x60]
01324DCB c4e37d188424a000000001 vinsertf128 ymm0, ymm0, xmmword ptr [rsp + 0xa0], 1
01324DD6 c4e375184c245001 vinsertf128 ymm1, ymm1, xmmword ptr [rsp + 0x50], 1
01324DDE 488b05931bd10a mov rax, qword ptr [rip + 0xad11b93]
01324DE5 c5f514c0 vunpcklpd ymm0, ymm1, ymm0
01324DE9 c5fc118070050000 vmovups ymmword ptr [rax + 0x570], ymm0
01324DF1 c5f813b090050000 vmovlps qword ptr [rax + 0x590], xmm6
01324DF9 c5fa119098050000 vmovss dword ptr [rax + 0x598], xmm2
01324E01 c5fa11a09c050000 vmovss dword ptr [rax + 0x59c], xmm4
01324E09 c5fa11a8a0050000 vmovss dword ptr [rax + 0x5a0], xmm5
01324E11 803da81bd10a01 cmp byte ptr [rip + 0xad11ba8], 1
01324E18 0f85b2000000 jne 0x1324ed0
01324E1E 4885c0 test rax, rax
01324E21 0f84a9000000 je 0x1324ed0
01324E27 48833d914e0c0900 cmp qword ptr [rip + 0x90c4e91], 0
01324E2F 0f85d3a20000 jne 0x132f108
01324E35 64488b042500000000 mov rax, qword ptr fs:[0]
01324E3E 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01324E45 4885c0 test rax, rax
01324E48 7404 je 0x1324e4e
01324E4A 48097820 or qword ptr [rax + 0x20], rdi
01324E4E 48833d124f0c0900 cmp qword ptr [rip + 0x90c4f12], 0
01324E56 0f851aa30000 jne 0x132f176
01324E5C 64488b042500000000 mov rax, qword ptr fs:[0]
01324E65 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01324E6C 4885c0 test rax, rax
01324E6F 0f856aa30000 jne 0x132f1df
01324E75 48833d534e0c0900 cmp qword ptr [rip + 0x90c4e53], 0
01324E7D 0f8565a30000 jne 0x132f1e8
01324E83 64488b042500000000 mov rax, qword ptr fs:[0]
01324E8C 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01324E93 0f8475a30000 je 0x132f20e
01324E99 c4e27d1805da6d9508 vbroadcastss ymm0, dword ptr [rip + 0x8956dda]
01324EA2 c5fc560d561bd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad11b56]
01324EAA c5fc110d4e1bd10a vmovups ymmword ptr [rip + 0xad11b4e], ymm1
01324EB2 c5f85605661bd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad11b66]
01324EBA c5f811055e1bd10a vmovups xmmword ptr [rip + 0xad11b5e], xmm0
01324EC2 4c0905671bd10a or qword ptr [rip + 0xad11b67], r8
01324EC9 800d681bd10a10 or byte ptr [rip + 0xad11b68], 0x10
01324ED0 c5fa1005d073470c vmovss xmm0, dword ptr [rip + 0xc4773d0]
01324ED8 c5fa1015cc73470c vmovss xmm2, dword ptr [rip + 0xc4773cc]
01324EE0 c5f057c9 vxorps xmm1, xmm1, xmm1
01324EE4 488b058d1ad10a mov rax, qword ptr [rip + 0xad11a8d]
01324EEB c5f2c2c801 vcmpltss xmm1, xmm1, xmm0
01324EF0 c4e3694ac010 vblendvps xmm0, xmm2, xmm0, xmm1
01324EF6 c5fa100d6e60470c vmovss xmm1, dword ptr [rip + 0xc47606e]
01324EFE c5f2580da6619508 vaddss xmm1, xmm1, dword ptr [rip + 0x89561a6]
01324F06 c5e25cc0 vsubss xmm0, xmm3, xmm0
01324F0A c4e279a9cb vfmadd213ss xmm1, xmm0, xmm3
01324F0F c5f259055160470c vmulss xmm0, xmm1, dword ptr [rip + 0xc476051]
01324F17 c5fa118008050000 vmovss dword ptr [rax + 0x508], xmm0
01324F1F 4885c0 test rax, rax
01324F22 0f84b6000000 je 0x1324fde
01324F28 f605911ad10a01 test byte ptr [rip + 0xad11a91], 1
01324F2F 0f84a9000000 je 0x1324fde
01324F35 48833d834d0c0900 cmp qword ptr [rip + 0x90c4d83], 0
01324F3D 0f85caa30000 jne 0x132f30d
01324F43 64488b042500000000 mov rax, qword ptr fs:[0]
01324F4C 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01324F53 4885c0 test rax, rax
01324F56 7404 je 0x1324f5c
01324F58 48097820 or qword ptr [rax + 0x20], rdi
01324F5C 48833d044e0c0900 cmp qword ptr [rip + 0x90c4e04], 0
01324F64 0f8511a40000 jne 0x132f37b
01324F6A 64488b042500000000 mov rax, qword ptr fs:[0]
01324F73 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01324F7A 4885c0 test rax, rax
01324F7D 0f8561a40000 jne 0x132f3e4
01324F83 48833d454d0c0900 cmp qword ptr [rip + 0x90c4d45], 0
01324F8B 0f855ca40000 jne 0x132f3ed
01324F91 64488b042500000000 mov rax, qword ptr fs:[0]
01324F9A 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01324FA1 0f846ca40000 je 0x132f413
01324FA7 c4e27d1805cc6c9508 vbroadcastss ymm0, dword ptr [rip + 0x8956ccc]
01324FB0 c5fc560d481ad10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad11a48]
01324FB8 c5fc110d401ad10a vmovups ymmword ptr [rip + 0xad11a40], ymm1
01324FC0 c5f85605581ad10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad11a58]
01324FC8 c5f81105501ad10a vmovups xmmword ptr [rip + 0xad11a50], xmm0
01324FD0 4c0905591ad10a or qword ptr [rip + 0xad11a59], r8
01324FD7 800d5a1ad10a10 or byte ptr [rip + 0xad11a5a], 0x10
01324FDE c5fa10052a5d470c vmovss xmm0, dword ptr [rip + 0xc475d2a]
01324FE6 c5fb100d1a5d470c vmovsd xmm1, qword ptr [rip + 0xc475d1a]
01324FEE 488b058319d10a mov rax, qword ptr [rip + 0xad11983]
01324FF5 c5fb1188fc040000 vmovsd qword ptr [rax + 0x4fc], xmm1
01324FFD c5fa118004050000 vmovss dword ptr [rax + 0x504], xmm0
01325005 0fb61d00ae0c0a movzx ebx, byte ptr [rip + 0xa0cae00]
0132500C 440fb635c0ed0c0a movzx r14d, byte ptr [rip + 0xa0cedc0]
01325014 4c8b25ddcbba0a mov r12, qword ptr [rip + 0xabacbdd]
0132501B 4d85e4 test r12, r12
0132501E 0f84eea40000 je 0x132f512
01325024 48833d6c4c0c0900 cmp qword ptr [rip + 0x90c4c6c], 0
0132502C 0f85eca40000 jne 0x132f51e
01325032 64488b042500000000 mov rax, qword ptr fs:[0]
0132503B 498d8c24b0020000 lea rcx, [r12 + 0x2b0]
01325043 4981c440010000 add r12, 0x140
0132504A f68010ffffff06 test byte ptr [rax - 0xf0], 6
01325051 4c0f45e1 cmovne r12, rcx
01325055 c5f857c0 vxorps xmm0, xmm0, xmm0
01325059 c4c178c284240001000000 vcmpeqps xmm0, xmm0, xmmword ptr [r12 + 0x100]
01325064 428d9c7300b30100 lea ebx, [rbx + r14*2 + 0x1b300]
0132506C c5f850c0 vmovmskps eax, xmm0
01325070 f6d0 not al
01325072 a807 test al, 7
01325074 7446 je 0x13250bc
01325076 48833d1a4c0c0900 cmp qword ptr [rip + 0x90c4c1a], 0
0132507E 0f85c0a40000 jne 0x132f544
01325084 64488b042500000000 mov rax, qword ptr fs:[0]
0132508D f68010ffffff06 test byte ptr [rax - 0xf0], 6
01325094 0f84d0a40000 je 0x132f56a
0132509A c5fa6f052e74670a vmovdqu xmm0, xmmword ptr [rip + 0xa67742e]
013250A2 c4e27902c0 vphaddd xmm0, xmm0, xmm0
013250A7 c4e27902c0 vphaddd xmm0, xmm0, xmm0
013250AC c5f97ec0 vmovd eax, xmm0
013250B0 89d9 mov ecx, ebx
013250B2 83c910 or ecx, 0x10
013250B5 85c0 test eax, eax
013250B7 0f44cb cmove ecx, ebx
013250BA 89cb mov ebx, ecx
013250BC 48833dd44b0c0900 cmp qword ptr [rip + 0x90c4bd4], 0
013250C4 0f85aba40000 jne 0x132f575
013250CA 64488b042500000000 mov rax, qword ptr fs:[0]
013250D3 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
013250D9 83e006 and eax, 6
013250DC 0f84b9a40000 je 0x132f59b
013250E2 b901000000 mov ecx, 1
013250E7 2b0d07a4c30a sub ecx, dword ptr [rip + 0xac3a407]
013250ED 89c9 mov ecx, ecx
013250EF 488d1598ebc30a lea rdx, [rip + 0xac3eb98]
013250F6 c5fa10059271470c vmovss xmm0, dword ptr [rip + 0xc477192]
013250FE 8db300008000 lea esi, [rbx + 0x800000]
01325104 c5f057c9 vxorps xmm1, xmm1, xmm1
01325108 4c8b25e9caba0a mov r12, qword ptr [rip + 0xabacae9]
0132510F 803c1100 cmp byte ptr [rcx + rdx], 0
01325113 0f44f3 cmove esi, ebx
01325116 89f1 mov ecx, esi
01325118 83c940 or ecx, 0x40
0132511B c5f82ec1 vucomiss xmm0, xmm1
0132511F 0f46ce cmovbe ecx, esi
01325122 4189ce mov r14d, ecx
01325125 4183ce20 or r14d, 0x20
01325129 803db471470c00 cmp byte ptr [rip + 0xc4771b4], 0
01325130 440f45f1 cmovne r14d, ecx
01325134 4489f3 mov ebx, r14d
01325137 81cb00002000 or ebx, 0x200000
0132513D 4d85e4 test r12, r12
01325140 7443 je 0x1325185
01325142 48833d4e4b0c0900 cmp qword ptr [rip + 0x90c4b4e], 0
0132514A 0f8567a40000 jne 0x132f5b7
01325150 498d8c24b0020000 lea rcx, [r12 + 0x2b0]
01325158 4981c440010000 add r12, 0x140
0132515F 85c0 test eax, eax
01325161 c5f057c9 vxorps xmm1, xmm1, xmm1
01325165 4c0f45e1 cmovne r12, rcx
01325169 c4c17a10842410010000 vmovss xmm0, dword ptr [r12 + 0x110]
01325173 c5f82ec1 vucomiss xmm0, xmm1
01325177 7502 jne 0x132517b
01325179 7b0a jnp 0x1325185
0132517B 4181ce00003000 or r14d, 0x300000
01325182 4489f3 mov ebx, r14d
01325185 803d3418d10a01 cmp byte ptr [rip + 0xad11834], 1
0132518C 0f85b7000000 jne 0x1325249
01325192 48833dde17d10a00 cmp qword ptr [rip + 0xad117de], 0
0132519A 0f84a9000000 je 0x1325249
013251A0 48833d184b0c0900 cmp qword ptr [rip + 0x90c4b18], 0
013251A8 0f8541a40000 jne 0x132f5ef
013251AE 64488b042500000000 mov rax, qword ptr fs:[0]
013251B7 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013251BE 4885c0 test rax, rax
013251C1 7404 je 0x13251c7
013251C3 48097820 or qword ptr [rax + 0x20], rdi
013251C7 48833d994b0c0900 cmp qword ptr [rip + 0x90c4b99], 0
013251CF 0f8588a40000 jne 0x132f65d
013251D5 64488b042500000000 mov rax, qword ptr fs:[0]
013251DE 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013251E5 4885c0 test rax, rax
013251E8 0f85d8a40000 jne 0x132f6c6
013251EE 48833dda4a0c0900 cmp qword ptr [rip + 0x90c4ada], 0
013251F6 0f85d3a40000 jne 0x132f6cf
013251FC 64488b042500000000 mov rax, qword ptr fs:[0]
01325205 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0132520C 0f84e3a40000 je 0x132f6f5
01325212 c4e27d1805616a9508 vbroadcastss ymm0, dword ptr [rip + 0x8956a61]
0132521B c5fc560ddd17d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad117dd]
01325223 c5fc110dd517d10a vmovups ymmword ptr [rip + 0xad117d5], ymm1
0132522B c5f85605ed17d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad117ed]
01325233 c5f81105e517d10a vmovups xmmword ptr [rip + 0xad117e5], xmm0
0132523B 4c0905ee17d10a or qword ptr [rip + 0xad117ee], r8
01325242 800def17d10a10 or byte ptr [rip + 0xad117ef], 0x10
01325249 488b052817d10a mov rax, qword ptr [rip + 0xad11728]
01325250 89980c070000 mov dword ptr [rax + 0x70c], ebx
01325256 488b0da3a03d0c mov rcx, qword ptr [rip + 0xc3da0a3]
0132525D 488b5108 mov rdx, qword ptr [rcx + 8]
01325261 8a4912 mov cl, byte ptr [rcx + 0x12]
01325264 0fb77238 movzx esi, word ptr [rdx + 0x38]
01325268 0fb7523a movzx edx, word ptr [rdx + 0x3a]
0132526C d0e9 shr cl, 1
0132526E 80e10f and cl, 0xf
01325271 c4e273f7de shrx ebx, esi, ecx
01325276 c4e273f7ca shrx ecx, edx, ecx
0132527B 83fb01 cmp ebx, 1
0132527E 83d300 adc ebx, 0
01325281 83f901 cmp ecx, 1
01325284 83d100 adc ecx, 0
01325287 48c1e120 shl rcx, 0x20
0132528B 4809cb or rbx, rcx
0132528E 803d2b17d10a01 cmp byte ptr [rip + 0xad1172b], 1
01325295 0f85b2000000 jne 0x132534d
0132529B 4885c0 test rax, rax
0132529E 0f84a9000000 je 0x132534d
013252A4 48833d144a0c0900 cmp qword ptr [rip + 0x90c4a14], 0
013252AC 0f8542a50000 jne 0x132f7f4
013252B2 64488b042500000000 mov rax, qword ptr fs:[0]
013252BB 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013252C2 4885c0 test rax, rax
013252C5 7404 je 0x13252cb
013252C7 48097820 or qword ptr [rax + 0x20], rdi
013252CB 48833d954a0c0900 cmp qword ptr [rip + 0x90c4a95], 0
013252D3 0f8589a50000 jne 0x132f862
013252D9 64488b042500000000 mov rax, qword ptr fs:[0]
013252E2 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013252E9 4885c0 test rax, rax
013252EC 0f85d9a50000 jne 0x132f8cb
013252F2 48833dd6490c0900 cmp qword ptr [rip + 0x90c49d6], 0
013252FA 0f85d4a50000 jne 0x132f8d4
01325300 64488b042500000000 mov rax, qword ptr fs:[0]
01325309 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01325310 0f84e4a50000 je 0x132f8fa
01325316 c4e27d18055d699508 vbroadcastss ymm0, dword ptr [rip + 0x895695d]
0132531F c5fc560dd916d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad116d9]
01325327 c5fc110dd116d10a vmovups ymmword ptr [rip + 0xad116d1], ymm1
0132532F c5f85605e916d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad116e9]
01325337 c5f81105e116d10a vmovups xmmword ptr [rip + 0xad116e1], xmm0
0132533F 4c0905ea16d10a or qword ptr [rip + 0xad116ea], r8
01325346 800deb16d10a10 or byte ptr [rip + 0xad116eb], 0x10
0132534D 488b052416d10a mov rax, qword ptr [rip + 0xad11624]
01325354 4889980c050000 mov qword ptr [rax + 0x50c], rbx
0132535B c7801405000020000000 mov dword ptr [rax + 0x514], 0x20
01325365 4885c0 test rax, rax
01325368 0f84b6000000 je 0x1325424
0132536E f6054b16d10a01 test byte ptr [rip + 0xad1164b], 1
01325375 0f84a9000000 je 0x1325424
0132537B 48833d3d490c0900 cmp qword ptr [rip + 0x90c493d], 0
01325383 0f8570a60000 jne 0x132f9f9
01325389 64488b042500000000 mov rax, qword ptr fs:[0]
01325392 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01325399 4885c0 test rax, rax
0132539C 7404 je 0x13253a2
0132539E 48097820 or qword ptr [rax + 0x20], rdi
013253A2 48833dbe490c0900 cmp qword ptr [rip + 0x90c49be], 0
013253AA 0f85b7a60000 jne 0x132fa67
013253B0 64488b042500000000 mov rax, qword ptr fs:[0]
013253B9 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013253C0 4885c0 test rax, rax
013253C3 0f8507a70000 jne 0x132fad0
013253C9 48833dff480c0900 cmp qword ptr [rip + 0x90c48ff], 0
013253D1 0f8502a70000 jne 0x132fad9
013253D7 64488b042500000000 mov rax, qword ptr fs:[0]
013253E0 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
013253E7 0f8412a70000 je 0x132faff
013253ED c4e27d180586689508 vbroadcastss ymm0, dword ptr [rip + 0x8956886]
013253F6 c5fc560d0216d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad11602]
013253FE c5fc110dfa15d10a vmovups ymmword ptr [rip + 0xad115fa], ymm1
01325406 c5f856051216d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad11612]
0132540E c5f811050a16d10a vmovups xmmword ptr [rip + 0xad1160a], xmm0
01325416 4c09051316d10a or qword ptr [rip + 0xad11613], r8
0132541D 800d1416d10a10 or byte ptr [rip + 0xad11614], 0x10
01325424 488b054d15d10a mov rax, qword ptr [rip + 0xad1154d]
0132542B c7801805000020000000 mov dword ptr [rax + 0x518], 0x20
01325435 c5f81025a311210a vmovups xmm4, xmmword ptr [rip + 0xa2111a3]
0132543D c5fa1015a311210a vmovss xmm2, dword ptr [rip + 0xa2111a3]
01325445 803d7415d10a01 cmp byte ptr [rip + 0xad11574], 1
0132544C 8b1d9e11210a mov ebx, dword ptr [rip + 0xa21119e]
01325452 448b359b11210a mov r14d, dword ptr [rip + 0xa21119b]
01325459 0f85b2000000 jne 0x1325511
0132545F 4885c0 test rax, rax
01325462 0f84a9000000 je 0x1325511
01325468 48833d50480c0900 cmp qword ptr [rip + 0x90c4850], 0
01325470 0f8588a70000 jne 0x132fbfe
01325476 64488b042500000000 mov rax, qword ptr fs:[0]
0132547F 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01325486 4885c0 test rax, rax
01325489 7404 je 0x132548f
0132548B 48097820 or qword ptr [rax + 0x20], rdi
0132548F 48833dd1480c0900 cmp qword ptr [rip + 0x90c48d1], 0
01325497 0f85f3a70000 jne 0x132fc90
0132549D 64488b042500000000 mov rax, qword ptr fs:[0]
013254A6 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013254AD 4885c0 test rax, rax
013254B0 0f8567a80000 jne 0x132fd1d
013254B6 48833d12480c0900 cmp qword ptr [rip + 0x90c4812], 0
013254BE 0f8562a80000 jne 0x132fd26
013254C4 64488b042500000000 mov rax, qword ptr fs:[0]
013254CD 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
013254D4 0f848aa80000 je 0x132fd64
013254DA c4e27d180599679508 vbroadcastss ymm0, dword ptr [rip + 0x8956799]
013254E3 c5fc560d1515d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad11515]
013254EB c5fc110d0d15d10a vmovups ymmword ptr [rip + 0xad1150d], ymm1
013254F3 c5f856052515d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad11525]
013254FB c5f811051d15d10a vmovups xmmword ptr [rip + 0xad1151d], xmm0
01325503 4c09052615d10a or qword ptr [rip + 0xad11526], r8
0132550A 800d2715d10a10 or byte ptr [rip + 0xad11527], 0x10
01325511 48833d7f470c0900 cmp qword ptr [rip + 0x90c477f], 0
01325519 488b055814d10a mov rax, qword ptr [rip + 0xad11458]
01325520 c5f813a0f8060000 vmovlps qword ptr [rax + 0x6f8], xmm4
01325528 c5fa119000070000 vmovss dword ptr [rax + 0x700], xmm2
01325530 899804070000 mov dword ptr [rax + 0x704], ebx
01325536 4489b008070000 mov dword ptr [rax + 0x708], r14d
0132553D 0f8538a90000 jne 0x132fe7b
01325543 64488b042500000000 mov rax, qword ptr fs:[0]
0132554C 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
01325552 a806 test al, 6
01325554 7509 jne 0x132555f
01325556 b958000000 mov ecx, 0x58
0132555B a820 test al, 0x20
0132555D 7405 je 0x1325564
0132555F b95c000000 mov ecx, 0x5c
01325564 4a630439 movsxd rax, dword ptr [rcx + r15]
01325568 488d0de12d9a0c lea rcx, [rip + 0xc9a2de1]
0132556F 80bc08c125000001 cmp byte ptr [rax + rcx + 0x25c1], 1
01325577 0f846aa90000 je 0x132fee7
0132557D 803d3c14d10a01 cmp byte ptr [rip + 0xad1143c], 1
01325584 0f85b7000000 jne 0x1325641
0132558A 48833de613d10a00 cmp qword ptr [rip + 0xad113e6], 0
01325592 0f84a9000000 je 0x1325641
01325598 48833d20470c0900 cmp qword ptr [rip + 0x90c4720], 0
013255A0 0f855cab0000 jne 0x1330102
013255A6 64488b042500000000 mov rax, qword ptr fs:[0]
013255AF 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013255B6 4885c0 test rax, rax
013255B9 7404 je 0x13255bf
013255BB 48097820 or qword ptr [rax + 0x20], rdi
013255BF 48833da1470c0900 cmp qword ptr [rip + 0x90c47a1], 0
013255C7 0f85a3ab0000 jne 0x1330170
013255CD 64488b042500000000 mov rax, qword ptr fs:[0]
013255D6 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013255DD 4885c0 test rax, rax
013255E0 0f85f3ab0000 jne 0x13301d9
013255E6 48833de2460c0900 cmp qword ptr [rip + 0x90c46e2], 0
013255EE 0f85eeab0000 jne 0x13301e2
013255F4 64488b042500000000 mov rax, qword ptr fs:[0]
013255FD 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01325604 0f84f9a90000 je 0x1330003
0132560A c4e27d180569669508 vbroadcastss ymm0, dword ptr [rip + 0x8956669]
01325613 c5fc560de513d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad113e5]
0132561B c5fc110ddd13d10a vmovups ymmword ptr [rip + 0xad113dd], ymm1
01325623 c5f85605f513d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad113f5]
0132562B c5f81105ed13d10a vmovups xmmword ptr [rip + 0xad113ed], xmm0
01325633 4c0905f613d10a or qword ptr [rip + 0xad113f6], r8
0132563A 800df713d10a10 or byte ptr [rip + 0xad113f7], 0x10
01325641 c5f828442410 vmovaps xmm0, xmmword ptr [rsp + 0x10]
01325647 488b052a13d10a mov rax, qword ptr [rip + 0xad1132a]
0132564E c5f8118020050000 vmovups xmmword ptr [rax + 0x520], xmm0
01325656 c5fb10158a709c0c vmovsd xmm2, qword ptr [rip + 0xc9c708a]
0132565E 803d5b13d10a01 cmp byte ptr [rip + 0xad1135b], 1
01325665 8b1d75709c0c mov ebx, dword ptr [rip + 0xc9c7075]
0132566B 448b3572709c0c mov r14d, dword ptr [rip + 0xc9c7072]
01325672 0f85b2000000 jne 0x132572a
01325678 4885c0 test rax, rax
0132567B 0f84a9000000 je 0x132572a
01325681 48833d37460c0900 cmp qword ptr [rip + 0x90c4637], 0
01325689 0f8579ab0000 jne 0x1330208
0132568F 64488b042500000000 mov rax, qword ptr fs:[0]
01325698 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132569F 4885c0 test rax, rax
013256A2 7404 je 0x13256a8
013256A4 48097820 or qword ptr [rax + 0x20], rdi
013256A8 48833db8460c0900 cmp qword ptr [rip + 0x90c46b8], 0
013256B0 0f85d2ab0000 jne 0x1330288
013256B6 64488b042500000000 mov rax, qword ptr fs:[0]
013256BF 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013256C6 4885c0 test rax, rax
013256C9 0f8534ac0000 jne 0x1330303
013256CF 48833df9450c0900 cmp qword ptr [rip + 0x90c45f9], 0
013256D7 0f852fac0000 jne 0x133030c
013256DD 64488b042500000000 mov rax, qword ptr fs:[0]
013256E6 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
013256ED 0f844bac0000 je 0x133033e
013256F3 c4e27d180580659508 vbroadcastss ymm0, dword ptr [rip + 0x8956580]
013256FC c5fc560dfc12d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad112fc]
01325704 c5fc110df412d10a vmovups ymmword ptr [rip + 0xad112f4], ymm1
0132570C c5f856050c13d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad1130c]
01325714 c5f811050413d10a vmovups xmmword ptr [rip + 0xad11304], xmm0
0132571C 4c09050d13d10a or qword ptr [rip + 0xad1130d], r8
01325723 800d0e13d10a10 or byte ptr [rip + 0xad1130e], 0x10
0132572A c4c1522ac6 vcvtsi2ss xmm0, xmm5, r14d
0132572F 488b054212d10a mov rax, qword ptr [rip + 0xad11242]
01325736 c5d22acb vcvtsi2ss xmm1, xmm5, ebx
0132573A c4e279b90dc55b9508 vfmadd231ss xmm1, xmm0, dword ptr [rip + 0x8955bc5]
01325743 c5f85bc2 vcvtdq2ps xmm0, xmm2
01325747 c5f8590561cd7908 vmulps xmm0, xmm0, xmmword ptr [rip + 0x879cd61]
0132574F c5f258c8 vaddss xmm1, xmm1, xmm0
01325753 c5fa16c0 vmovshdup xmm0, xmm0
01325757 c5f258c0 vaddss xmm0, xmm1, xmm0
0132575B c5fa11801c060000 vmovss dword ptr [rax + 0x61c], xmm0
01325763 c5f96e0585e6440d vmovd xmm0, dword ptr [rip + 0xd44e685]
0132576B 803d4e12d10a01 cmp byte ptr [rip + 0xad1124e], 1
01325772 c4e379220578e6440d01 vpinsrd xmm0, xmm0, dword ptr [rip + 0xd44e678], 1
0132577C c5d22a3d74e6440d vcvtsi2ss xmm7, xmm5, dword ptr [rip + 0xd44e674]
01325784 c5f85bf0 vcvtdq2ps xmm6, xmm0
01325788 c5f96e056ce6440d vmovd xmm0, dword ptr [rip + 0xd44e66c]
01325790 c4e379220566e6440d01 vpinsrd xmm0, xmm0, dword ptr [rip + 0xd44e666], 1
0132579A c5d22a2562e6440d vcvtsi2ss xmm4, xmm5, dword ptr [rip + 0xd44e662]
013257A2 c5c8c6d624 vshufps xmm2, xmm6, xmm6, 0x24
013257A7 c5f85be8 vcvtdq2ps xmm5, xmm0
013257AB c550c6c524 vshufps xmm8, xmm5, xmm5, 0x24
013257B0 0f85b2000000 jne 0x1325868
013257B6 4885c0 test rax, rax
013257B9 0f84a9000000 je 0x1325868
013257BF 48833df9440c0900 cmp qword ptr [rip + 0x90c44f9], 0
013257C7 0f857cac0000 jne 0x1330449
013257CD 64488b042500000000 mov rax, qword ptr fs:[0]
013257D6 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013257DD 4885c0 test rax, rax
013257E0 7404 je 0x13257e6
013257E2 48097820 or qword ptr [rax + 0x20], rdi
013257E6 48833d7a450c0900 cmp qword ptr [rip + 0x90c457a], 0
013257EE 0f8541ad0000 jne 0x1330535
013257F4 64488b042500000000 mov rax, qword ptr fs:[0]
013257FD 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01325804 4885c0 test rax, rax
01325807 0f850fae0000 jne 0x133061c
0132580D 48833dbb440c0900 cmp qword ptr [rip + 0x90c44bb], 0
01325815 0f850aae0000 jne 0x1330625
0132581B 64488b042500000000 mov rax, qword ptr fs:[0]
01325824 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0132582B 0f846eae0000 je 0x133069f
01325831 c4e27d180542649508 vbroadcastss ymm0, dword ptr [rip + 0x8956442]
0132583A c5fc560dbe11d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad111be]
01325842 c5fc110db611d10a vmovups ymmword ptr [rip + 0xad111b6], ymm1
0132584A c5f85605ce11d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad111ce]
01325852 c5f81105c611d10a vmovups xmmword ptr [rip + 0xad111c6], xmm0
0132585A 4c0905cf11d10a or qword ptr [rip + 0xad111cf], r8
01325861 800dd011d10a10 or byte ptr [rip + 0xad111d0], 0x10
01325868 488b050911d10a mov rax, qword ptr [rip + 0xad11109]
0132586F c4e36921d720 vinsertps xmm2, xmm2, xmm7, 0x20
01325875 c4633921c420 vinsertps xmm8, xmm8, xmm4, 0x20
0132587B c5f813b0c8060000 vmovlps qword ptr [rax + 0x6c8], xmm6
01325883 c5fa11b8d0060000 vmovss dword ptr [rax + 0x6d0], xmm7
0132588B 4885c0 test rax, rax
0132588E 0f84b6000000 je 0x132594a
01325894 f6052511d10a01 test byte ptr [rip + 0xad11125], 1
0132589B 0f84a9000000 je 0x132594a
013258A1 48833d17440c0900 cmp qword ptr [rip + 0x90c4417], 0
013258A9 0f8543af0000 jne 0x13307f2
013258AF 64488b042500000000 mov rax, qword ptr fs:[0]
013258B8 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013258BF 4885c0 test rax, rax
013258C2 7404 je 0x13258c8
013258C4 48097820 or qword ptr [rax + 0x20], rdi
013258C8 48833d98440c0900 cmp qword ptr [rip + 0x90c4498], 0
013258D0 0f85d2af0000 jne 0x13308a8
013258D6 64488b042500000000 mov rax, qword ptr fs:[0]
013258DF 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013258E6 4885c0 test rax, rax
013258E9 0f856ab00000 jne 0x1330959
013258EF 48833dd9430c0900 cmp qword ptr [rip + 0x90c43d9], 0
013258F7 0f8565b00000 jne 0x1330962
013258FD 64488b042500000000 mov rax, qword ptr fs:[0]
01325906 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0132590D 0f84a5b00000 je 0x13309b8
01325913 c4e27d180560639508 vbroadcastss ymm0, dword ptr [rip + 0x8956360]
0132591C c5fc560ddc10d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad110dc]
01325924 c5fc110dd410d10a vmovups ymmword ptr [rip + 0xad110d4], ymm1
0132592C c5f85605ec10d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad110ec]
01325934 c5f81105e410d10a vmovups xmmword ptr [rip + 0xad110e4], xmm0
0132593C 4c0905ed10d10a or qword ptr [rip + 0xad110ed], r8
01325943 800dee10d10a10 or byte ptr [rip + 0xad110ee], 0x10
0132594A 488b052710d10a mov rax, qword ptr [rip + 0xad11027]
01325951 c4e279180d82499508 vbroadcastss xmm1, dword ptr [rip + 0x8954982]
0132595A c5f813a8d4060000 vmovlps qword ptr [rax + 0x6d4], xmm5
01325962 c5fa11a0dc060000 vmovss dword ptr [rax + 0x6dc], xmm4
0132596A c5b85ce2 vsubps xmm4, xmm8, xmm2
0132596E c5f853c4 vrcpps xmm0, xmm4
01325972 c4e279aae1 vfmsub213ps xmm4, xmm0, xmm1
01325977 c4e2799ce0 vfnmadd132ps xmm4, xmm0, xmm0
0132597C c5fa16c4 vmovshdup xmm0, xmm4
01325980 c5f8572c24 vxorps xmm5, xmm0, xmmword ptr [rsp]
01325985 4885c0 test rax, rax
01325988 0f84b6000000 je 0x1325a44
0132598E f6052b10d10a01 test byte ptr [rip + 0xad1102b], 1
01325995 0f84a9000000 je 0x1325a44
0132599B 48833d1d430c0900 cmp qword ptr [rip + 0x90c431d], 0
013259A3 0f853eb10000 jne 0x1330ae7
013259A9 64488b042500000000 mov rax, qword ptr fs:[0]
013259B2 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013259B9 4885c0 test rax, rax
013259BC 7404 je 0x13259c2
013259BE 48097820 or qword ptr [rax + 0x20], rdi
013259C2 48833d9e430c0900 cmp qword ptr [rip + 0x90c439e], 0
013259CA 0f85bbb10000 jne 0x1330b8b
013259D0 64488b042500000000 mov rax, qword ptr fs:[0]
013259D9 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013259E0 4885c0 test rax, rax
013259E3 0f8541b20000 jne 0x1330c2a
013259E9 48833ddf420c0900 cmp qword ptr [rip + 0x90c42df], 0
013259F1 0f853cb20000 jne 0x1330c33
013259F7 64488b042500000000 mov rax, qword ptr fs:[0]
01325A00 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01325A07 0f8470b20000 je 0x1330c7d
01325A0D c4e27d180566629508 vbroadcastss ymm0, dword ptr [rip + 0x8956266]
01325A16 c5fc560de20fd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad10fe2]
01325A1E c5fc110dda0fd10a vmovups ymmword ptr [rip + 0xad10fda], ymm1
01325A26 c5f85605f20fd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad10ff2]
01325A2E c5f81105ea0fd10a vmovups xmmword ptr [rip + 0xad10fea], xmm0
01325A36 4c0905f30fd10a or qword ptr [rip + 0xad10ff3], r8
01325A3D 800df40fd10a10 or byte ptr [rip + 0xad10ff4], 0x10
01325A44 488b052d0fd10a mov rax, qword ptr [rip + 0xad10f2d]
01325A4B c5fa11a0e0060000 vmovss dword ptr [rax + 0x6e0], xmm4
01325A53 c5fa11a8e4060000 vmovss dword ptr [rax + 0x6e4], xmm5
01325A5B c4e37917a0e806000002 vextractps dword ptr [rax + 0x6e8], xmm4, 2
01325A65 4885c0 test rax, rax
01325A68 0f84b6000000 je 0x1325b24
01325A6E f6054b0fd10a01 test byte ptr [rip + 0xad10f4b], 1
01325A75 0f84a9000000 je 0x1325b24
01325A7B 48833d3d420c0900 cmp qword ptr [rip + 0x90c423d], 0
01325A83 0f8517b30000 jne 0x1330da0
01325A89 64488b042500000000 mov rax, qword ptr fs:[0]
01325A92 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01325A99 4885c0 test rax, rax
01325A9C 7404 je 0x1325aa2
01325A9E 48097820 or qword ptr [rax + 0x20], rdi
01325AA2 48833dbe420c0900 cmp qword ptr [rip + 0x90c42be], 0
01325AAA 0f8582b30000 jne 0x1330e32
01325AB0 64488b042500000000 mov rax, qword ptr fs:[0]
01325AB9 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01325AC0 4885c0 test rax, rax
01325AC3 0f85f6b30000 jne 0x1330ebf
01325AC9 48833dff410c0900 cmp qword ptr [rip + 0x90c41ff], 0
01325AD1 0f85f1b30000 jne 0x1330ec8
01325AD7 64488b042500000000 mov rax, qword ptr fs:[0]
01325AE0 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01325AE7 0f8419b40000 je 0x1330f06
01325AED c4e27d180586619508 vbroadcastss ymm0, dword ptr [rip + 0x8956186]
01325AF6 c5fc560d020fd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad10f02]
01325AFE c5fc110dfa0ed10a vmovups ymmword ptr [rip + 0xad10efa], ymm1
01325B06 c5f85605120fd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad10f12]
01325B0E c5f811050a0fd10a vmovups xmmword ptr [rip + 0xad10f0a], xmm0
01325B16 4c0905130fd10a or qword ptr [rip + 0xad10f13], r8
01325B1D 800d140fd10a10 or byte ptr [rip + 0xad10f14], 0x10
01325B24 c5e8570424 vxorps xmm0, xmm2, xmmword ptr [rsp]
01325B29 48833d67410c0900 cmp qword ptr [rip + 0x90c4167], 0
01325B31 488b05400ed10a mov rax, qword ptr [rip + 0xad10e40]
01325B38 c5d859c0 vmulps xmm0, xmm4, xmm0
01325B3C c5fa16c8 vmovshdup xmm1, xmm0
01325B40 c5fa1180ec060000 vmovss dword ptr [rax + 0x6ec], xmm0
01325B48 c5e25cc9 vsubss xmm1, xmm3, xmm1
01325B4C c5fa1188f0060000 vmovss dword ptr [rax + 0x6f0], xmm1
01325B54 c4e3791780f406000002 vextractps dword ptr [rax + 0x6f4], xmm0, 2
01325B5E 0f85b9b40000 jne 0x133101d
01325B64 64488b042500000000 mov rax, qword ptr fs:[0]
01325B6D 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
01325B73 a806 test al, 6
01325B75 7509 jne 0x1325b80
01325B77 b958000000 mov ecx, 0x58
01325B7C a820 test al, 0x20
01325B7E 7405 je 0x1325b85
01325B80 b95c000000 mov ecx, 0x5c
01325B85 4a630439 movsxd rax, dword ptr [rcx + r15]
01325B89 4869f030070000 imul rsi, rax, 0x730
01325B90 488d05b9279a0c lea rax, [rip + 0xc9a27b9]
01325B97 4801c6 add rsi, rax
01325B9A 803d1f0ed10a01 cmp byte ptr [rip + 0xad10e1f], 1
01325BA1 0f85b7000000 jne 0x1325c5e
01325BA7 48833dc90dd10a00 cmp qword ptr [rip + 0xad10dc9], 0
01325BAF 0f84a9000000 je 0x1325c5e
01325BB5 48833d03410c0900 cmp qword ptr [rip + 0x90c4103], 0
01325BBD 0f85b6b40000 jne 0x1331079
01325BC3 64488b042500000000 mov rax, qword ptr fs:[0]
01325BCC 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01325BD3 4885c0 test rax, rax
01325BD6 7404 je 0x1325bdc
01325BD8 48097820 or qword ptr [rax + 0x20], rdi
01325BDC 48833d84410c0900 cmp qword ptr [rip + 0x90c4184], 0
01325BE4 0f85f6b40000 jne 0x13310e0
01325BEA 64488b042500000000 mov rax, qword ptr fs:[0]
01325BF3 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01325BFA 4885c0 test rax, rax
01325BFD 0f8535b50000 jne 0x1331138
01325C03 48833dc5400c0900 cmp qword ptr [rip + 0x90c40c5], 0
01325C0B 0f8530b50000 jne 0x1331141
01325C11 64488b042500000000 mov rax, qword ptr fs:[0]
01325C1A 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01325C21 0f8434b50000 je 0x133115b
01325C27 c4e27d18054c609508 vbroadcastss ymm0, dword ptr [rip + 0x895604c]
01325C30 c5fc560dc80dd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad10dc8]
01325C38 c5fc110dc00dd10a vmovups ymmword ptr [rip + 0xad10dc0], ymm1
01325C40 c5f85605d80dd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad10dd8]
01325C48 c5f81105d00dd10a vmovups xmmword ptr [rip + 0xad10dd0], xmm0
01325C50 4c0905d90dd10a or qword ptr [rip + 0xad10dd9], r8
01325C57 800dda0dd10a10 or byte ptr [rip + 0xad10dda], 0x10
01325C5E 488d9c24a0050000 lea rbx, [rsp + 0x5a0]
01325C66 4889df mov rdi, rbx
01325C69 e8f212edff call 0x11f6f60
01325C6E c5fc1003 vmovups ymm0, ymmword ptr [rbx]
01325C72 c5fc104b20 vmovups ymm1, ymmword ptr [rbx + 0x20]
01325C77 488b05fa0cd10a mov rax, qword ptr [rip + 0xad10cfa]
01325C7E 488d3d2ba1bf0a lea rdi, [rip + 0xabfa12b]
01325C85 c5fc118030050000 vmovups ymmword ptr [rax + 0x530], ymm0
01325C8D c5fc118850050000 vmovups ymmword ptr [rax + 0x550], ymm1
01325C95 488b050447bf0a mov rax, qword ptr [rip + 0xabf4704]
01325C9C 8b151683c40a mov edx, dword ptr [rip + 0xac48316]
01325CA2 488b4808 mov rcx, qword ptr [rax + 8]
01325CA6 8a4012 mov al, byte ptr [rax + 0x12]
01325CA9 0fb74938 movzx ecx, word ptr [rcx + 0x38]
01325CAD d0e8 shr al, 1
01325CAF 240f and al, 0xf
01325CB1 c4e27bf7f1 shrx esi, ecx, eax
01325CB6 83fe01 cmp esi, 1
01325CB9 83d600 adc esi, 0
01325CBC c5b22ac6 vcvtsi2ss xmm0, xmm9, esi
01325CC0 c5fa591d0ca2bf0a vmulss xmm3, xmm0, dword ptr [rip + 0xabfa20c]
01325CC8 c5fa590d00a2bf0a vmulss xmm1, xmm0, dword ptr [rip + 0xabfa200]
01325CD0 c5fa591500a2bf0a vmulss xmm2, xmm0, dword ptr [rip + 0xabfa200]
01325CD8 c5fa5905fca1bf0a vmulss xmm0, xmm0, dword ptr [rip + 0xabfa1fc]
01325CE0 c4e1fa2ccb vcvttss2si rcx, xmm3
01325CE5 c4e1fa2cc1 vcvttss2si rax, xmm1
01325CEA 890dcc8f5f09 mov dword ptr [rip + 0x95f8fcc], ecx
01325CF0 c4e1fa2cc8 vcvttss2si rcx, xmm0
01325CF5 8905bd8f5f09 mov dword ptr [rip + 0x95f8fbd], eax
01325CFB c4e1fa2cc2 vcvttss2si rax, xmm2
01325D00 890dbe8f5f09 mov dword ptr [rip + 0x95f8fbe], ecx
01325D06 8b0db082c40a mov ecx, dword ptr [rip + 0xac482b0]
01325D0C 8905ae8f5f09 mov dword ptr [rip + 0x95f8fae], eax
01325D12 e8c9810100 call 0x133dee0
01325D17 8b35d3a1bf0a mov esi, dword ptr [rip + 0xabfa1d3]
01325D1D 85f6 test esi, esi
01325D1F 0f841fb50000 je 0x1331244
01325D25 488b0dbca1bf0a mov rcx, qword ptr [rip + 0xabfa1bc]
01325D2C c5fa1025a8459508 vmovss xmm4, dword ptr [rip + 0x89545a8]
01325D34 b8c67ea90f mov eax, 0xfa97ec6
01325D39 31d2 xor edx, edx
01325D3B 41be00000000 mov r14d, 0
01325D41 48bf0000000000010000 movabs rdi, 0x10000000000
01325D4B 49b81000000010000000 movabs r8, 0x1000000010
01325D55 31db xor ebx, ebx
01325D57 f7f6 div esi
01325D59 488b04d1 mov rax, qword ptr [rcx + rdx*8]
01325D5D 4885c0 test rax, rax
01325D60 7411 je 0x1325d73
01325D62 8138c67ea90f cmp dword ptr [rax], 0xfa97ec6
01325D68 0f85ffb40000 jne 0x133126d
01325D6E 440fb67004 movzx r14d, byte ptr [rax + 4]
01325D73 b8716e1ed1 mov eax, 0xd11e6e71
01325D78 31d2 xor edx, edx
01325D7A f7f6 div esi
01325D7C 488b04d1 mov rax, qword ptr [rcx + rdx*8]
01325D80 4885c0 test rax, rax
01325D83 7410 je 0x1325d95
01325D85 8138716e1ed1 cmp dword ptr [rax], 0xd11e6e71
01325D8B 0f85f1b40000 jne 0x1331282
01325D91 0fb65804 movzx ebx, byte ptr [rax + 4]
01325D95 b88bff5f20 mov eax, 0x205fff8b
01325D9A 31d2 xor edx, edx
01325D9C 4531e4 xor r12d, r12d
01325D9F f7f6 div esi
01325DA1 488b04d1 mov rax, qword ptr [rcx + rdx*8]
01325DA5 4885c0 test rax, rax
01325DA8 7413 je 0x1325dbd
01325DAA 81388bff5f20 cmp dword ptr [rax], 0x205fff8b
01325DB0 7406 je 0x1325db8
01325DB2 488b4008 mov rax, qword ptr [rax + 8]
01325DB6 ebed jmp 0x1325da5
01325DB8 440fb66004 movzx r12d, byte ptr [rax + 4]
01325DBD 803dfc0bd10a01 cmp byte ptr [rip + 0xad10bfc], 1
01325DC4 0f85b7000000 jne 0x1325e81
01325DCA 48833da60bd10a00 cmp qword ptr [rip + 0xad10ba6], 0
01325DD2 0f84a9000000 je 0x1325e81
01325DD8 48833de03e0c0900 cmp qword ptr [rip + 0x90c3ee0], 0
01325DE0 0f85a5b40000 jne 0x133128b
01325DE6 64488b042500000000 mov rax, qword ptr fs:[0]
01325DEF 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01325DF6 4885c0 test rax, rax
01325DF9 7404 je 0x1325dff
01325DFB 48097820 or qword ptr [rax + 0x20], rdi
01325DFF 48833d613f0c0900 cmp qword ptr [rip + 0x90c3f61], 0
01325E07 0f85ecb40000 jne 0x13312f9
01325E0D 64488b042500000000 mov rax, qword ptr fs:[0]
01325E16 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01325E1D 4885c0 test rax, rax
01325E20 0f853cb50000 jne 0x1331362
01325E26 48833da23e0c0900 cmp qword ptr [rip + 0x90c3ea2], 0
01325E2E 0f8537b50000 jne 0x133136b
01325E34 64488b042500000000 mov rax, qword ptr fs:[0]
01325E3D 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01325E44 0f8447b50000 je 0x1331391
01325E4A c4e27d1805295e9508 vbroadcastss ymm0, dword ptr [rip + 0x8955e29]
01325E53 c5fc560da50bd10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad10ba5]
01325E5B c5fc110d9d0bd10a vmovups ymmword ptr [rip + 0xad10b9d], ymm1
01325E63 c5f85605b50bd10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad10bb5]
01325E6B c5f81105ad0bd10a vmovups xmmword ptr [rip + 0xad10bad], xmm0
01325E73 4c0905b60bd10a or qword ptr [rip + 0xad10bb6], r8
01325E7A 800db70bd10a10 or byte ptr [rip + 0xad10bb7], 0x10
01325E81 48833d0f3e0c0900 cmp qword ptr [rip + 0x90c3e0f], 0
01325E89 488b05e80ad10a mov rax, qword ptr [rip + 0xad10ae8]
01325E90 4489b0dc050000 mov dword ptr [rax + 0x5dc], r14d
01325E97 8998e0050000 mov dword ptr [rax + 0x5e0], ebx
01325E9D 4489a0e4050000 mov dword ptr [rax + 0x5e4], r12d
01325EA4 0f85f4b50000 jne 0x133149e
01325EAA 64488b042500000000 mov rax, qword ptr fs:[0]
01325EB3 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
01325EB9 a806 test al, 6
01325EBB 7509 jne 0x1325ec6
01325EBD b958000000 mov ecx, 0x58
01325EC2 a820 test al, 0x20
01325EC4 7405 je 0x1325ecb
01325EC6 b95c000000 mov ecx, 0x5c
01325ECB 4a630439 movsxd rax, dword ptr [rcx + r15]
01325ECF 488d0dda82be0a lea rcx, [rip + 0xabe82da]
01325ED6 c5e057db vxorps xmm3, xmm3, xmm3
01325EDA c5fa102d9a0cd10a vmovss xmm5, dword ptr [rip + 0xad10c9a]
01325EE2 c5fa103d9ebd5f09 vmovss xmm7, dword ptr [rip + 0x95fbd9e]
01325EEA c5fa10359abd5f09 vmovss xmm6, dword ptr [rip + 0x95fbd9a]
01325EF2 448a358bbd5f09 mov r14b, byte ptr [rip + 0x95fbd8b]
01325EF9 c5fa100481 vmovss xmm0, dword ptr [rcx + rax*4]
01325EFE c5f8570c24 vxorps xmm1, xmm0, xmmword ptr [rsp]
01325F03 486305e210390d movsxd rax, dword ptr [rip + 0xd3910e2]
01325F0A 488d0d5f83a20b lea rcx, [rip + 0xba2835f]
01325F11 4869c0501e0100 imul rax, rax, 0x11e50
01325F18 80bc08f00d010001 cmp byte ptr [rax + rcx + 0x10df0], 1
01325F20 c5f25fc0 vmaxss xmm0, xmm1, xmm0
01325F24 c5fa5e0568bd5f09 vdivss xmm0, xmm0, dword ptr [rip + 0x95fbd68]
01325F2C c5fa100de836470d vmovss xmm1, dword ptr [rip + 0xd4736e8]
01325F34 c5f2590d5cbd5f09 vmulss xmm1, xmm1, dword ptr [rip + 0x95fbd5c]
01325F3C c5da5dd1 vminss xmm2, xmm4, xmm1
01325F40 c5f2c2cb01 vcmpltss xmm1, xmm1, xmm3
01325F45 c5f055ca vandnps xmm1, xmm1, xmm2
01325F49 c5fa1015870cd10a vmovss xmm2, dword ptr [rip + 0xad10c87]
01325F51 c5da5dc0 vminss xmm0, xmm4, xmm0
01325F55 c5fa5cda vsubss xmm3, xmm0, xmm2
01325F59 c4e271a9da vfmadd213ss xmm3, xmm1, xmm2
01325F5E c5fa10152abd5f09 vmovss xmm2, dword ptr [rip + 0x95fbd2a]
01325F66 c5fa111d6a0cd10a vmovss dword ptr [rip + 0xad10c6a], xmm3
01325F6E 0f8496b50000 je 0x133150a
01325F74 c57a1005c80ad10a vmovss xmm8, dword ptr [rip + 0xad10ac8]
01325F7C 803d3d0ad10a01 cmp byte ptr [rip + 0xad10a3d], 1
01325F83 0f85b7000000 jne 0x1326040
01325F89 48833de709d10a00 cmp qword ptr [rip + 0xad109e7], 0
01325F91 0f84a9000000 je 0x1326040
01325F97 48833d213d0c0900 cmp qword ptr [rip + 0x90c3d21], 0
01325F9F 0f8548b60000 jne 0x13315ed
01325FA5 64488b042500000000 mov rax, qword ptr fs:[0]
01325FAE 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01325FB5 4885c0 test rax, rax
01325FB8 7404 je 0x1325fbe
01325FBA 48097820 or qword ptr [rax + 0x20], rdi
01325FBE 48833da23d0c0900 cmp qword ptr [rip + 0x90c3da2], 0
01325FC6 0f850db70000 jne 0x13316d9
01325FCC 64488b042500000000 mov rax, qword ptr fs:[0]
01325FD5 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01325FDC 4885c0 test rax, rax
01325FDF 0f85dbb70000 jne 0x13317c0
01325FE5 48833de33c0c0900 cmp qword ptr [rip + 0x90c3ce3], 0
01325FED 0f85d6b70000 jne 0x13317c9
01325FF3 64488b042500000000 mov rax, qword ptr fs:[0]
01325FFC 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01326003 0f843ab80000 je 0x1331843
01326009 c4e27d18056a5c9508 vbroadcastss ymm0, dword ptr [rip + 0x8955c6a]
01326012 c5fc560de609d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad109e6]
0132601A c5fc110dde09d10a vmovups ymmword ptr [rip + 0xad109de], ymm1
01326022 c5f85605f609d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad109f6]
0132602A c5f81105ee09d10a vmovups xmmword ptr [rip + 0xad109ee], xmm0
01326032 4c0905f709d10a or qword ptr [rip + 0xad109f7], r8
01326039 800df809d10a10 or byte ptr [rip + 0xad109f8], 0x10
01326040 c5f857c0 vxorps xmm0, xmm0, xmm0
01326044 4584f6 test r14b, r14b
01326047 7506 jne 0x132604f
01326049 c5f057c9 vxorps xmm1, xmm1, xmm1
0132604D eb11 jmp 0x1326060
0132604F c5ea5cd6 vsubss xmm2, xmm2, xmm6
01326053 c5ea58cd vaddss xmm1, xmm2, xmm5
01326057 c5c25cc9 vsubss xmm1, xmm7, xmm1
0132605B c4e261a9ca vfmadd213ss xmm1, xmm3, xmm2
01326060 c5f25f0d687b9508 vmaxss xmm1, xmm1, dword ptr [rip + 0x8957b68]
01326068 c5da5ec9 vdivss xmm1, xmm4, xmm1
0132606C 7411 je 0x132607f
0132606E c5ba58c6 vaddss xmm0, xmm8, xmm6
01326072 c5d25cd0 vsubss xmm2, xmm5, xmm0
01326076 c4e269a9d8 vfmadd213ss xmm3, xmm2, xmm0
0132607B c5f828c3 vmovaps xmm0, xmm3
0132607F 488b05f208d10a mov rax, qword ptr [rip + 0xad108f2]
01326086 c5fa1180e8050000 vmovss dword ptr [rax + 0x5e8], xmm0
0132608E c5fa1188ec050000 vmovss dword ptr [rax + 0x5ec], xmm1
01326096 c705a409d10a00000000 mov dword ptr [rip + 0xad109a4], 0
013260A0 803de182be0a01 cmp byte ptr [rip + 0xabe82e1], 1
013260A7 0f85c30a0000 jne 0x1326b70
013260AD 48833de33b0c0900 cmp qword ptr [rip + 0x90c3be3], 0
013260B5 0f85aec50000 jne 0x1332669
013260BB 64488b042500000000 mov rax, qword ptr fs:[0]
013260C4 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
013260CA a806 test al, 6
013260CC 7509 jne 0x13260d7
013260CE b958000000 mov ecx, 0x58
013260D3 a820 test al, 0x20
013260D5 7405 je 0x13260dc
013260D7 b95c000000 mov ecx, 0x5c
013260DC 4a630439 movsxd rax, dword ptr [rcx + r15]
013260E0 488d0de981be0a lea rcx, [rip + 0xabe81e9]
013260E7 486bc04c imul rax, rax, 0x4c
013260EB 8b9c0820010000 mov ebx, dword ptr [rax + rcx + 0x120]
013260F2 488b057f08d10a mov rax, qword ptr [rip + 0xad1087f]
013260F9 803dc008d10a01 cmp byte ptr [rip + 0xad108c0], 1
01326100 0f85b2000000 jne 0x13261b8
01326106 4885c0 test rax, rax
01326109 0f84a9000000 je 0x13261b8
0132610F 48833da93b0c0900 cmp qword ptr [rip + 0x90c3ba9], 0
01326117 0f8579b80000 jne 0x1331996
0132611D 64488b042500000000 mov rax, qword ptr fs:[0]
01326126 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132612D 4885c0 test rax, rax
01326130 7404 je 0x1326136
01326132 48097820 or qword ptr [rax + 0x20], rdi
01326136 48833d2a3c0c0900 cmp qword ptr [rip + 0x90c3c2a], 0
0132613E 0f85c0b80000 jne 0x1331a04
01326144 64488b042500000000 mov rax, qword ptr fs:[0]
0132614D 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01326154 4885c0 test rax, rax
01326157 0f8510b90000 jne 0x1331a6d
0132615D 48833d6b3b0c0900 cmp qword ptr [rip + 0x90c3b6b], 0
01326165 0f850bb90000 jne 0x1331a76
0132616B 64488b042500000000 mov rax, qword ptr fs:[0]
01326174 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0132617B 0f841bb90000 je 0x1331a9c
01326181 c4e27d1805f25a9508 vbroadcastss ymm0, dword ptr [rip + 0x8955af2]
0132618A c5fc560d6e08d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad1086e]
01326192 c5fc110d6608d10a vmovups ymmword ptr [rip + 0xad10866], ymm1
0132619A c5f856057e08d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad1087e]
013261A2 c5f811057608d10a vmovups xmmword ptr [rip + 0xad10876], xmm0
013261AA 4c09057f08d10a or qword ptr [rip + 0xad1087f], r8
013261B1 800d8008d10a10 or byte ptr [rip + 0xad10880], 0x10
013261B8 488b05b907d10a mov rax, qword ptr [rip + 0xad107b9]
013261BF 8998f0050000 mov dword ptr [rax + 0x5f0], ebx
013261C5 803dbc81be0a01 cmp byte ptr [rip + 0xabe81bc], 1
013261CC 0f85a5090000 jne 0x1326b77
013261D2 48833dbe3a0c0900 cmp qword ptr [rip + 0x90c3abe], 0
013261DA 0f85f5c40000 jne 0x13326d5
013261E0 64488b042500000000 mov rax, qword ptr fs:[0]
013261E9 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
013261EF a806 test al, 6
013261F1 7509 jne 0x13261fc
013261F3 b958000000 mov ecx, 0x58
013261F8 a820 test al, 0x20
013261FA 7405 je 0x1326201
013261FC b95c000000 mov ecx, 0x5c
01326201 4a630439 movsxd rax, dword ptr [rcx + r15]
01326205 488d0dc480be0a lea rcx, [rip + 0xabe80c4]
0132620C 486bc04c imul rax, rax, 0x4c
01326210 8b8c0820010000 mov ecx, dword ptr [rax + rcx + 0x120]
01326217 488b055a07d10a mov rax, qword ptr [rip + 0xad1075a]
0132621E 89ca mov edx, ecx
01326220 81e255555555 and edx, 0x55555555
01326226 89d6 mov esi, edx
01326228 d1ee shr esi, 1
0132622A 09d6 or esi, edx
0132622C 81e633333333 and esi, 0x33333333
01326232 89f2 mov edx, esi
01326234 c1ea02 shr edx, 2
01326237 09f2 or edx, esi
01326239 81e20f0f0f0f and edx, 0xf0f0f0f
0132623F 89d3 mov ebx, edx
01326241 c1eb04 shr ebx, 4
01326244 09d3 or ebx, edx
01326246 89da mov edx, ebx
01326248 81e3ff000000 and ebx, 0xff
0132624E c1ea08 shr edx, 8
01326251 81e200ff0000 and edx, 0xff00
01326257 09d3 or ebx, edx
01326259 89ca mov edx, ecx
0132625B 81e122222222 and ecx, 0x22222222
01326261 d1ea shr edx, 1
01326263 81e244444444 and edx, 0x44444444
01326269 09d1 or ecx, edx
0132626B 89ca mov edx, ecx
0132626D c1e903 shr ecx, 3
01326270 d1ea shr edx, 1
01326272 09d1 or ecx, edx
01326274 81e10f0f0f0f and ecx, 0xf0f0f0f
0132627A 89ca mov edx, ecx
0132627C c1ea04 shr edx, 4
0132627F 09ca or edx, ecx
01326281 89d1 mov ecx, edx
01326283 81e2ff000000 and edx, 0xff
01326289 c1e908 shr ecx, 8
0132628C 81e100ff0000 and ecx, 0xff00
01326292 09ca or edx, ecx
01326294 48c1e220 shl rdx, 0x20
01326298 4809d3 or rbx, rdx
0132629B 803d1e07d10a01 cmp byte ptr [rip + 0xad1071e], 1
013262A2 0f85b2000000 jne 0x132635a
013262A8 4885c0 test rax, rax
013262AB 0f84a9000000 je 0x132635a
013262B1 48833d073a0c0900 cmp qword ptr [rip + 0x90c3a07], 0
013262B9 0f85dcb80000 jne 0x1331b9b
013262BF 64488b042500000000 mov rax, qword ptr fs:[0]
013262C8 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013262CF 4885c0 test rax, rax
013262D2 7404 je 0x13262d8
013262D4 48097820 or qword ptr [rax + 0x20], rdi
013262D8 48833d883a0c0900 cmp qword ptr [rip + 0x90c3a88], 0
013262E0 0f8523b90000 jne 0x1331c09
013262E6 64488b042500000000 mov rax, qword ptr fs:[0]
013262EF 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013262F6 4885c0 test rax, rax
013262F9 0f8573b90000 jne 0x1331c72
013262FF 48833dc9390c0900 cmp qword ptr [rip + 0x90c39c9], 0
01326307 0f856eb90000 jne 0x1331c7b
0132630D 64488b042500000000 mov rax, qword ptr fs:[0]
01326316 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0132631D 0f847eb90000 je 0x1331ca1
01326323 c4e27d180550599508 vbroadcastss ymm0, dword ptr [rip + 0x8955950]
0132632C c5fc560dcc06d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad106cc]
01326334 c5fc110dc406d10a vmovups ymmword ptr [rip + 0xad106c4], ymm1
0132633C c5f85605dc06d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad106dc]
01326344 c5f81105d406d10a vmovups xmmword ptr [rip + 0xad106d4], xmm0
0132634C 4c0905dd06d10a or qword ptr [rip + 0xad106dd], r8
01326353 800dde06d10a10 or byte ptr [rip + 0xad106de], 0x10
0132635A 488b051706d10a mov rax, qword ptr [rip + 0xad10617]
01326361 488998f4050000 mov qword ptr [rax + 0x5f4], rbx
01326368 803d1980be0a01 cmp byte ptr [rip + 0xabe8019], 1
0132636F 0f8509080000 jne 0x1326b7e
01326375 48833d1b390c0900 cmp qword ptr [rip + 0x90c391b], 0
0132637D 0f85bec30000 jne 0x1332741
01326383 64488b042500000000 mov rax, qword ptr fs:[0]
0132638C 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
01326392 a806 test al, 6
01326394 7509 jne 0x132639f
01326396 b958000000 mov ecx, 0x58
0132639B a820 test al, 0x20
0132639D 7405 je 0x13263a4
0132639F b95c000000 mov ecx, 0x5c
013263A4 4a630439 movsxd rax, dword ptr [rcx + r15]
013263A8 488d0d217fbe0a lea rcx, [rip + 0xabe7f21]
013263AF 486bc04c imul rax, rax, 0x4c
013263B3 8b9c0820010000 mov ebx, dword ptr [rax + rcx + 0x120]
013263BA 488b05b705d10a mov rax, qword ptr [rip + 0xad105b7]
013263C1 89d9 mov ecx, ebx
013263C3 baabaaaaaa mov edx, 0xaaaaaaab
013263C8 480fafd1 imul rdx, rcx
013263CC 48c1ea21 shr rdx, 0x21
013263D0 8d0c52 lea ecx, [rdx + rdx*2]
013263D3 29cb sub ebx, ecx
013263D5 4869ca56555555 imul rcx, rdx, 0x55555556
013263DC 48c1e920 shr rcx, 0x20
013263E0 8d0c49 lea ecx, [rcx + rcx*2]
013263E3 29ca sub edx, ecx
013263E5 48c1e220 shl rdx, 0x20
013263E9 4809d3 or rbx, rdx
013263EC 803dcd05d10a01 cmp byte ptr [rip + 0xad105cd], 1
013263F3 0f85b2000000 jne 0x13264ab
013263F9 4885c0 test rax, rax
013263FC 0f84a9000000 je 0x13264ab
01326402 48833db6380c0900 cmp qword ptr [rip + 0x90c38b6], 0
0132640A 0f8590b90000 jne 0x1331da0
01326410 64488b042500000000 mov rax, qword ptr fs:[0]
01326419 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01326420 4885c0 test rax, rax
01326423 7404 je 0x1326429
01326425 48097820 or qword ptr [rax + 0x20], rdi
01326429 48833d37390c0900 cmp qword ptr [rip + 0x90c3937], 0
01326431 0f85d7b90000 jne 0x1331e0e
01326437 64488b042500000000 mov rax, qword ptr fs:[0]
01326440 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01326447 4885c0 test rax, rax
0132644A 0f8527ba0000 jne 0x1331e77
01326450 48833d78380c0900 cmp qword ptr [rip + 0x90c3878], 0
01326458 0f8522ba0000 jne 0x1331e80
0132645E 64488b042500000000 mov rax, qword ptr fs:[0]
01326467 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0132646E 0f8432ba0000 je 0x1331ea6
01326474 c4e27d1805ff579508 vbroadcastss ymm0, dword ptr [rip + 0x89557ff]
0132647D c5fc560d7b05d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad1057b]
01326485 c5fc110d7305d10a vmovups ymmword ptr [rip + 0xad10573], ymm1
0132648D c5f856058b05d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad1058b]
01326495 c5f811058305d10a vmovups xmmword ptr [rip + 0xad10583], xmm0
0132649D 4c09058c05d10a or qword ptr [rip + 0xad1058c], r8
013264A4 800d8d05d10a10 or byte ptr [rip + 0xad1058d], 0x10
013264AB 488b05c604d10a mov rax, qword ptr [rip + 0xad104c6]
013264B2 488998fc050000 mov qword ptr [rax + 0x5fc], rbx
013264B9 31db xor ebx, ebx
013264BB 803dc67ebe0a00 cmp byte ptr [rip + 0xabe7ec6], 0
013264C2 7406 je 0x13264ca
013264C4 8b1d8e80be0a mov ebx, dword ptr [rip + 0xabe808e]
013264CA 803def04d10a01 cmp byte ptr [rip + 0xad104ef], 1
013264D1 0f85b2000000 jne 0x1326589
013264D7 4885c0 test rax, rax
013264DA 0f84a9000000 je 0x1326589
013264E0 48833dd8370c0900 cmp qword ptr [rip + 0x90c37d8], 0
013264E8 0f85b7ba0000 jne 0x1331fa5
013264EE 64488b042500000000 mov rax, qword ptr fs:[0]
013264F7 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013264FE 4885c0 test rax, rax
01326501 7404 je 0x1326507
01326503 48097820 or qword ptr [rax + 0x20], rdi
01326507 48833d59380c0900 cmp qword ptr [rip + 0x90c3859], 0
0132650F 0f85feba0000 jne 0x1332013
01326515 64488b042500000000 mov rax, qword ptr fs:[0]
0132651E 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01326525 4885c0 test rax, rax
01326528 0f854ebb0000 jne 0x133207c
0132652E 48833d9a370c0900 cmp qword ptr [rip + 0x90c379a], 0
01326536 0f8549bb0000 jne 0x1332085
0132653C 64488b042500000000 mov rax, qword ptr fs:[0]
01326545 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0132654C 0f8459bb0000 je 0x13320ab
01326552 c4e27d180521579508 vbroadcastss ymm0, dword ptr [rip + 0x8955721]
0132655B c5fc560d9d04d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad1049d]
01326563 c5fc110d9504d10a vmovups ymmword ptr [rip + 0xad10495], ymm1
0132656B c5f85605ad04d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad104ad]
01326573 c5f81105a504d10a vmovups xmmword ptr [rip + 0xad104a5], xmm0
0132657B 4c0905ae04d10a or qword ptr [rip + 0xad104ae], r8
01326582 800daf04d10a10 or byte ptr [rip + 0xad104af], 0x10
01326589 488b05e803d10a mov rax, qword ptr [rip + 0xad103e8]
01326590 899804060000 mov dword ptr [rax + 0x604], ebx
01326596 803d2304d10a01 cmp byte ptr [rip + 0xad10423], 1
0132659D 0f85b2000000 jne 0x1326655
013265A3 4885c0 test rax, rax
013265A6 0f84a9000000 je 0x1326655
013265AC 48833d0c370c0900 cmp qword ptr [rip + 0x90c370c], 0
013265B4 0f85f0bb0000 jne 0x13321aa
013265BA 64488b042500000000 mov rax, qword ptr fs:[0]
013265C3 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013265CA 4885c0 test rax, rax
013265CD 7404 je 0x13265d3
013265CF 48097820 or qword ptr [rax + 0x20], rdi
013265D3 48833d8d370c0900 cmp qword ptr [rip + 0x90c378d], 0
013265DB 0f8537bc0000 jne 0x1332218
013265E1 64488b042500000000 mov rax, qword ptr fs:[0]
013265EA 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013265F1 4885c0 test rax, rax
013265F4 0f8587bc0000 jne 0x1332281
013265FA 48833dce360c0900 cmp qword ptr [rip + 0x90c36ce], 0
01326602 0f8582bc0000 jne 0x133228a
01326608 64488b042500000000 mov rax, qword ptr fs:[0]
01326611 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01326618 0f8492bc0000 je 0x13322b0
0132661E c4e27d180555569508 vbroadcastss ymm0, dword ptr [rip + 0x8955655]
01326627 c5fc560dd103d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad103d1]
0132662F c5fc110dc903d10a vmovups ymmword ptr [rip + 0xad103c9], ymm1
01326637 c5f85605e103d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad103e1]
0132663F c5f81105d903d10a vmovups xmmword ptr [rip + 0xad103d9], xmm0
01326647 4c0905e203d10a or qword ptr [rip + 0xad103e2], r8
0132664E 800de303d10a10 or byte ptr [rip + 0xad103e3], 0x10
01326655 8b0d5939310d mov ecx, dword ptr [rip + 0xd313959]
0132665B 488b051603d10a mov rax, qword ptr [rip + 0xad10316]
01326662 898810070000 mov dword ptr [rax + 0x710], ecx
01326668 c5fa1015a85b470c vmovss xmm2, dword ptr [rip + 0xc475ba8]
01326670 803d4903d10a01 cmp byte ptr [rip + 0xad10349], 1
01326677 0f85b2000000 jne 0x132672f
0132667D 4885c0 test rax, rax
01326680 0f84a9000000 je 0x132672f
01326686 48833d32360c0900 cmp qword ptr [rip + 0x90c3632], 0
0132668E 0f851bbd0000 jne 0x13323af
01326694 64488b042500000000 mov rax, qword ptr fs:[0]
0132669D 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013266A4 4885c0 test rax, rax
013266A7 7404 je 0x13266ad
013266A9 48097820 or qword ptr [rax + 0x20], rdi
013266AD 48833db3360c0900 cmp qword ptr [rip + 0x90c36b3], 0
013266B5 0f8574bd0000 jne 0x133242f
013266BB 64488b042500000000 mov rax, qword ptr fs:[0]
013266C4 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013266CB 4885c0 test rax, rax
013266CE 0f85ccbd0000 jne 0x13324a0
013266D4 48833df4350c0900 cmp qword ptr [rip + 0x90c35f4], 0
013266DC 0f85c7bd0000 jne 0x13324a9
013266E2 64488b042500000000 mov rax, qword ptr fs:[0]
013266EB 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
013266F2 0f84d9bd0000 je 0x13324d1
013266F8 c4e27d18057b559508 vbroadcastss ymm0, dword ptr [rip + 0x895557b]
01326701 c5fc560df702d10a vorps ymm1, ymm0, ymmword ptr [rip + 0xad102f7]
01326709 c5fc110def02d10a vmovups ymmword ptr [rip + 0xad102ef], ymm1
01326711 c5f856050703d10a vorps xmm0, xmm0, xmmword ptr [rip + 0xad10307]
01326719 c5f81105ff02d10a vmovups xmmword ptr [rip + 0xad102ff], xmm0
01326721 4c09050803d10a or qword ptr [rip + 0xad10308], r8
01326728 800d0903d10a10 or byte ptr [rip + 0xad10309], 0x10
0132672F c5ea5905dd789508 vmulss xmm0, xmm2, dword ptr [rip + 0x89578dd]
01326737 488b053a02d10a mov rax, qword ptr [rip + 0xad1023a]
0132673E 488d0d0b1c9a0c lea rcx, [rip + 0xc9a1c0b]
01326745 c7803407000003000000 mov dword ptr [rax + 0x734], 3
0132674F c5fa118038070000 vmovss dword ptr [rax + 0x738], xmm0
01326757 4863058e08390d movsxd rax, dword ptr [rip + 0xd39088e]
0132675E c5fa100dbe5a470c vmovss xmm1, dword ptr [rip + 0xc475abe]
01326766 c5fa100506b55f09 vmovss xmm0, dword ptr [rip + 0x95fb506]
0132676E c5fa1015b65a470c vmovss xmm2, dword ptr [rip + 0xc475ab6]
01326776 4869c030070000 imul rax, rax, 0x730
0132677D 48833d13350c0900 cmp qword ptr [rip + 0x90c3513], 0
01326785 c5fa114c2460 vmovss dword ptr [rsp + 0x60], xmm1
0132678B c5f8108c08f0000000 vmovups xmm1, xmmword ptr [rax + rcx + 0xf0]
01326794 c5fa11442420 vmovss dword ptr [rsp + 0x20], xmm0
0132679A c5fa11542450 vmovss dword ptr [rsp + 0x50], xmm2
013267A0 c5f8294c2410 vmovaps xmmword ptr [rsp + 0x10], xmm1
013267A6 0f851cbe0000 jne 0x13325c8
013267AC 64488b042500000000 mov rax, qword ptr fs:[0]
013267B5 f68010ffffff06 test byte ptr [rax - 0xf0], 6
013267BC 0f8442030000 je 0x1326b04
013267C2 b801000000 mov eax, 1
013267C7 2b05278dc30a sub eax, dword ptr [rip + 0xac38d27]
013267CD 89c0 mov eax, eax
013267CF 488d0d5a75090a lea rcx, [rip + 0xa09755a]
013267D6 803c0801 cmp byte ptr [rax + rcx], 1
013267DA 0f85fabd0000 jne 0x13325da
013267E0 488b054175090a mov rax, qword ptr [rip + 0xa097541]
013267E7 488d15c2091805 lea rdx, [rip + 0x51809c2]
013267EE 488b5808 mov rbx, qword ptr [rax + 8]
013267F2 488b03 mov rax, qword ptr [rbx]
013267F5 448bbbf0000000 mov r15d, dword ptr [rbx + 0xf0]
013267FC 448babfc000000 mov r13d, dword ptr [rbx + 0xfc]
01326803 488b88c8000000 mov rcx, qword ptr [rax + 0xc8]
0132680A 4489e8 mov eax, r13d
0132680D 4589fc mov r12d, r15d
01326810 4c89a424c0000000 mov qword ptr [rsp + 0xc0], r12
01326818 48898424a0000000 mov qword ptr [rsp + 0xa0], rax
01326820 48898c2400010000 mov qword ptr [rsp + 0x100], rcx
01326828 4839d1 cmp rcx, rdx
0132682B 0f85c0bd0000 jne 0x13325f1
01326831 448bb3f4000000 mov r14d, dword ptr [rbx + 0xf4]
01326838 488dbc24a0050000 lea rdi, [rsp + 0x5a0]
01326840 c4c1e22ac6 vcvtsi2ss xmm0, xmm3, r14
01326845 c5fa590d374f9508 vmulss xmm1, xmm0, dword ptr [rip + 0x8954f37]
0132684D c4e1e22ad0 vcvtsi2ss xmm2, xmm3, rax
01326852 c5fa1005823a9508 vmovss xmm0, dword ptr [rip + 0x8953a82]
0132685A c5f829942440010000 vmovaps xmmword ptr [rsp + 0x140], xmm2
01326863 c5fa5ec2 vdivss xmm0, xmm0, xmm2
01326867 c5fa11842430010000 vmovss dword ptr [rsp + 0x130], xmm0
01326870 c5f259c0 vmulss xmm0, xmm1, xmm0
01326874 c5f2588b14010000 vaddss xmm1, xmm1, dword ptr [rbx + 0x114]
0132687C c5fa118c2490000000 vmovss dword ptr [rsp + 0x90], xmm1
01326885 e806fec307 call 0x8f66690
0132688A c5fa11842420010000 vmovss dword ptr [rsp + 0x120], xmm0
01326893 c4c1e22ad4 vcvtsi2ss xmm2, xmm3, r12
01326898 c5ea5905e44e9508 vmulss xmm0, xmm2, dword ptr [rip + 0x8954ee4]
013268A0 c5fa100d5c539508 vmovss xmm1, dword ptr [rip + 0x895535c]
013268A8 c4e271a99310010000 vfmadd213ss xmm2, xmm1, dword ptr [rbx + 0x110]
013268B1 488dbc24a0050000 lea rdi, [rsp + 0x5a0]
013268B9 c5fa59842430010000 vmulss xmm0, xmm0, dword ptr [rsp + 0x130]
013268C2 c5fa11942430010000 vmovss dword ptr [rsp + 0x130], xmm2
013268CB e8c0fdc307 call 0x8f66690
013268D0 c5f828a42440010000 vmovaps xmm4, xmmword ptr [rsp + 0x140]
013268D9 c5fa10942420010000 vmovss xmm2, dword ptr [rsp + 0x120]
013268E2 c4e259a9842430010000 vfmadd213ss xmm0, xmm4, dword ptr [rsp + 0x130]
013268EC c4e259afd4 vfnmsub213ss xmm2, xmm4, xmm4
013268F1 c5ea588c2490000000 vaddss xmm1, xmm2, dword ptr [rsp + 0x90]
013268FA c5fa1093f8000000 vmovss xmm2, dword ptr [rbx + 0xf8]
01326902 c5ea591dfa529508 vmulss xmm3, xmm2, dword ptr [rip + 0x89552fa]
0132690A c4e37921c910 vinsertps xmm1, xmm0, xmm1, 0x10
01326910 c4e37121cb20 vinsertps xmm1, xmm1, xmm3, 0x20
01326916 c4e37121c030 vinsertps xmm0, xmm1, xmm0, 0x30
0132691C c4e27918cc vbroadcastss xmm1, xmm4
01326921 c4e37121ca20 vinsertps xmm1, xmm1, xmm2, 0x20
01326927 c5f858c9 vaddps xmm1, xmm0, xmm1
0132692B 4489f8 mov eax, r15d
0132692E 31d2 xor edx, edx
01326930 c4e279181507579508 vbroadcastss xmm2, dword ptr [rip + 0x8955707]
01326939 41f7f5 div r13d
0132693C 31d2 xor edx, edx
0132693E c5f85dc2 vminps xmm0, xmm0, xmm2
01326942 89c1 mov ecx, eax
01326944 4489f0 mov eax, r14d
01326947 41f7f5 div r13d
0132694A 31d2 xor edx, edx
0132694C 0fafc1 imul eax, ecx
0132694F ffc8 dec eax
01326951 f7f1 div ecx
01326953 c5f829842490000000 vmovaps xmmword ptr [rsp + 0x90], xmm0
0132695C c4e27918052b5e9508 vbroadcastss xmm0, dword ptr [rip + 0x8955e2b]
01326965 488d0d44081805 lea rcx, [rip + 0x5180844]
0132696C 4189d4 mov r12d, edx
0132696F c5f05fc0 vmaxps xmm0, xmm1, xmm0
01326973 c5f829842440010000 vmovaps xmmword ptr [rsp + 0x140], xmm0
0132697C 4189c7 mov r15d, eax
0132697F 48398c2400010000 cmp qword ptr [rsp + 0x100], rcx
01326987 0f8592bc0000 jne 0x133261f
0132698D 4489f0 mov eax, r14d
01326990 488dbc24a0050000 lea rdi, [rsp + 0x5a0]
01326998 c4e1d22ac0 vcvtsi2ss xmm0, xmm5, rax
0132699D c4e1d22a9424a0000000 vcvtsi2ss xmm2, xmm5, qword ptr [rsp + 0xa0]
013269A7 c5fa590dd54d9508 vmulss xmm1, xmm0, dword ptr [rip + 0x8954dd5]
013269AF c5fa100525399508 vmovss xmm0, dword ptr [rip + 0x8953925]
013269B7 c5fa5ec2 vdivss xmm0, xmm0, xmm2
013269BB c5f829942400010000 vmovaps xmmword ptr [rsp + 0x100], xmm2
013269C4 c5fa11842430010000 vmovss dword ptr [rsp + 0x130], xmm0
013269CD c5f259c0 vmulss xmm0, xmm1, xmm0
013269D1 c5f2588b14010000 vaddss xmm1, xmm1, dword ptr [rbx + 0x114]
013269D9 c5fa118c24a0000000 vmovss dword ptr [rsp + 0xa0], xmm1
013269E2 e8a9fcc307 call 0x8f66690
013269E7 c4e1d22a8c24c0000000 vcvtsi2ss xmm1, xmm5, qword ptr [rsp + 0xc0]
013269F1 c5fa11842420010000 vmovss dword ptr [rsp + 0x120], xmm0
013269FA 450fafe5 imul r12d, r13d
013269FE 488dbc24a0050000 lea rdi, [rsp + 0x5a0]
01326A06 c5f25905764d9508 vmulss xmm0, xmm1, dword ptr [rip + 0x8954d76]
01326A0E c4c1d22ad4 vcvtsi2ss xmm2, xmm5, r12
01326A13 c4e271b915e8519508 vfmadd231ss xmm2, xmm1, dword ptr [rip + 0x89551e8]
01326A1C c5fa59842430010000 vmulss xmm0, xmm0, dword ptr [rsp + 0x130]
01326A25 c5ea588b10010000 vaddss xmm1, xmm2, dword ptr [rbx + 0x110]
01326A2D c5fa118c24c0000000 vmovss dword ptr [rsp + 0xc0], xmm1
01326A36 e855fcc307 call 0x8f66690
01326A3B c5f828a42400010000 vmovaps xmm4, xmmword ptr [rsp + 0x100]
01326A44 450faffd imul r15d, r13d
01326A48 c5fa1093f8000000 vmovss xmm2, dword ptr [rbx + 0xf8]
01326A50 c5ea591dac519508 vmulss xmm3, xmm2, dword ptr [rip + 0x89551ac]
01326A58 c4c1d22acf vcvtsi2ss xmm1, xmm5, r15
01326A5D c4e259a98424c0000000 vfmadd213ss xmm0, xmm4, dword ptr [rsp + 0xc0]
01326A67 c5da58c9 vaddss xmm1, xmm4, xmm1
01326A6B c4e259bf8c2420010000 vfnmsub231ss xmm1, xmm4, dword ptr [rsp + 0x120]
01326A75 c5f2588c24a0000000 vaddss xmm1, xmm1, dword ptr [rsp + 0xa0]
01326A7E c4e37921c910 vinsertps xmm1, xmm0, xmm1, 0x10
01326A84 c4e37121cb20 vinsertps xmm1, xmm1, xmm3, 0x20
01326A8A c4e37121c030 vinsertps xmm0, xmm1, xmm0, 0x30
01326A90 c4e27918cc vbroadcastss xmm1, xmm4
01326A95 c4e37121ca20 vinsertps xmm1, xmm1, xmm2, 0x20
01326A9B c5f858c9 vaddps xmm1, xmm0, xmm1
01326A9F c5f05f8c2440010000 vmaxps xmm1, xmm1, xmmword ptr [rsp + 0x140]
01326AA8 c5f85d842490000000 vminps xmm0, xmm0, xmmword ptr [rsp + 0x90]
01326AB1 c5fa102523389508 vmovss xmm4, dword ptr [rip + 0x8953823]
01326AB9 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01326ABF c5f05cc8 vsubps xmm1, xmm1, xmm0
01326AC3 48bf00000000ffffffff movabs rdi, 0xffffffff00000000
01326ACD 49b80000000001000000 movabs r8, 0x100000000
01326AD7 c5e85cc0 vsubps xmm0, xmm2, xmm0
01326ADB c5f85ec1 vdivps xmm0, xmm0, xmm1
01326ADF c5f8298424c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm0
01326AE8 c5fa16c0 vmovshdup xmm0, xmm0
01326AEC c5da5cc0 vsubss xmm0, xmm4, xmm0
01326AF0 c5f8298424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm0
01326AF9 8b05e171090a mov eax, dword ptr [rip + 0xa0971e1]
01326AFF e9bfbd0000 jmp 0x13328c3
01326B04 8b0dea89c30a mov ecx, dword ptr [rip + 0xac389ea]
01326B0A b801000000 mov eax, 1
01326B0F 29c8 sub eax, ecx
01326B11 803d7ad1c30a00 cmp byte ptr [rip + 0xac3d17a], 0
01326B18 0f44c1 cmove eax, ecx
01326B1B e9adfcffff jmp 0x13267cd
01326B20 85f6 test esi, esi
01326B22 0f8e61a6ffff jle 0x1321189
01326B28 488d05b1b00a0d lea rax, [rip + 0xd0ab0b1]
01326B2F 31c9 xor ecx, ecx
01326B31 4889c2 mov rdx, rax
01326B34 488d3c49 lea rdi, [rcx + rcx*2]
01326B38 837cf81400 cmp dword ptr [rax + rdi*8 + 0x14], 0
01326B3D 7e1d jle 0x1326b5c
01326B3F 488d34f8 lea rsi, [rax + rdi*8]
01326B43 31ff xor edi, edi
01326B45 804cba0201 or byte ptr [rdx + rdi*4 + 2], 1
01326B4A 48ffc7 inc rdi
01326B4D 4c634614 movsxd r8, dword ptr [rsi + 0x14]
01326B51 4c39c7 cmp rdi, r8
01326B54 7cef jl 0x1326b45
01326B56 8b35ccb00a0d mov esi, dword ptr [rip + 0xd0ab0cc]
01326B5C 48ffc1 inc rcx
01326B5F 4863fe movsxd rdi, esi
01326B62 4883c218 add rdx, 0x18
01326B66 4839f9 cmp rcx, rdi
01326B69 7cc9 jl 0x1326b34
01326B6B e919a6ffff jmp 0x1321189
01326B70 31db xor ebx, ebx
01326B72 e982f5ffff jmp 0x13260f9
01326B77 31c9 xor ecx, ecx
01326B79 e9a0f6ffff jmp 0x132621e
01326B7E 31db xor ebx, ebx
01326B80 e93cf8ffff jmp 0x13263c1
01326B85 c5f82ece vucomiss xmm1, xmm6
01326B89 c5f828de vmovaps xmm3, xmm6
01326B8D 0f86b5ba0000 jbe 0x1332648
01326B93 c5f81015e54f1f0c vmovups xmm2, xmmword ptr [rip + 0xc1f4fe5]
01326B9B c5f81115fd4f1f0c vmovups xmmword ptr [rip + 0xc1f4ffd], xmm2
01326BA3 c5fa10942430010000 vmovss xmm2, dword ptr [rsp + 0x130]
01326BAC c5ea59942420010000 vmulss xmm2, xmm2, dword ptr [rsp + 0x120]
01326BB5 e9a6ba0000 jmp 0x1332660
01326BBA e84194cdfe call 0
01326BBF e9db91ffff jmp 0x131fd9f
01326BC4 e83794cdfe call 0
01326BC9 64488b042500000000 mov rax, qword ptr fs:[0]
01326BD2 f68010ffffff06 test byte ptr [rax - 0xf0], 6
01326BD9 0f853392ffff jne 0x131fe12
01326BDF e81c94cdfe call 0
01326BE4 64488b042500000000 mov rax, qword ptr fs:[0]
01326BED 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
01326BF3 e91192ffff jmp 0x131fe09
01326BF8 e80394cdfe call 0
01326BFD 64488b042500000000 mov rax, qword ptr fs:[0]
01326C06 48b91000000010000000 movabs rcx, 0x1000000010
01326C10 48ba0000000000010000 movabs rdx, 0x10000000000
01326C1A 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01326C22 0f845e92ffff je 0x131fe86
01326C28 e8d393cdfe call 0
01326C2D 64488b042500000000 mov rax, qword ptr fs:[0]
01326C36 48b91000000010000000 movabs rcx, 0x1000000010
01326C40 48ba0000000000010000 movabs rdx, 0x10000000000
01326C4A 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01326C51 e92c92ffff jmp 0x131fe82
01326C56 e8a593cdfe call 0
01326C5B 64488b042500000000 mov rax, qword ptr fs:[0]
01326C64 48b91000000010000000 movabs rcx, 0x1000000010
01326C6E 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01326C76 0f843192ffff je 0x131fead
01326C7C e87f93cdfe call 0
01326C81 64488b042500000000 mov rax, qword ptr fs:[0]
01326C8A 48b91000000010000000 movabs rcx, 0x1000000010
01326C94 48ba0000000000010000 movabs rdx, 0x10000000000
01326C9E 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01326CA5 48095020 or qword ptr [rax + 0x20], rdx
01326CA9 e9ff91ffff jmp 0x131fead
01326CAE e84d93cdfe call 0
01326CB3 48b91000000010000000 movabs rcx, 0x1000000010
01326CBD e9f991ffff jmp 0x131febb
01326CC2 48833d0e300c0900 cmp qword ptr [rip + 0x90c300e], 0
01326CCA 7405 je 0x1326cd1
01326CCC e82f93cdfe call 0
01326CD1 64488b042500000000 mov rax, qword ptr fs:[0]
01326CDA 48833dee2f0c0900 cmp qword ptr [rip + 0x90c2fee], 0
01326CE2 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
01326CEA 7405 je 0x1326cf1
01326CEC e80f93cdfe call 0
01326CF1 64488b042500000000 mov rax, qword ptr fs:[0]
01326CFA 4c8d35fffcd00a lea r14, [rip + 0xad0fcff]
01326D01 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01326D08 4101c4 add r12d, eax
01326D0B 43800ca610 or byte ptr [r14 + r12*4], 0x10
01326D10 48833dc02f0c0900 cmp qword ptr [rip + 0x90c2fc0], 0
01326D18 7405 je 0x1326d1f
01326D1A e8e192cdfe call 0
01326D1F 64488b042500000000 mov rax, qword ptr fs:[0]
01326D28 48833da02f0c0900 cmp qword ptr [rip + 0x90c2fa0], 0
01326D30 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
01326D38 7405 je 0x1326d3f
01326D3A e8c192cdfe call 0
01326D3F 64488b042500000000 mov rax, qword ptr fs:[0]
01326D48 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01326D4F 4101c4 add r12d, eax
01326D52 43804ca61410 or byte ptr [r14 + r12*4 + 0x14], 0x10
01326D58 48833d782f0c0900 cmp qword ptr [rip + 0x90c2f78], 0
01326D60 7405 je 0x1326d67
01326D62 e89992cdfe call 0
01326D67 64488b042500000000 mov rax, qword ptr fs:[0]
01326D70 48833d582f0c0900 cmp qword ptr [rip + 0x90c2f58], 0
01326D78 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
01326D80 7405 je 0x1326d87
01326D82 e87992cdfe call 0
01326D87 64488b042500000000 mov rax, qword ptr fs:[0]
01326D90 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01326D97 4101c4 add r12d, eax
01326D9A 43804ca62810 or byte ptr [r14 + r12*4 + 0x28], 0x10
01326DA0 e96391ffff jmp 0x131ff08
01326DA5 4c89f7 mov rdi, r14
01326DA8 ffd0 call rax
01326DAA 488b0d5f87440d mov rcx, qword ptr [rip + 0xd44875f]
01326DB1 448ba078040000 mov r12d, dword ptr [rax + 0x478]
01326DB8 488d05f148a000 lea rax, [rip + 0xa048f1]
01326DBF 4c8b7108 mov r14, qword ptr [rcx + 8]
01326DC3 498b0e mov rcx, qword ptr [r14]
01326DC6 488b4950 mov rcx, qword ptr [rcx + 0x50]
01326DCA 4839c1 cmp rcx, rax
01326DCD 0f849491ffff je 0x131ff67
01326DD3 4c89f7 mov rdi, r14
01326DD6 ffd1 call rcx
01326DD8 4989c6 mov r14, rax
01326DDB e98e91ffff jmp 0x131ff6e
01326DE0 4189c4 mov r12d, eax
01326DE3 c57a11842460010000 vmovss dword ptr [rsp + 0x160], xmm8
01326DEC c5fa11bc24f0000000 vmovss dword ptr [rsp + 0xf0], xmm7
01326DF5 c5f829a42480010000 vmovaps xmmword ptr [rsp + 0x180], xmm4
01326DFE c5f829742410 vmovaps xmmword ptr [rsp + 0x10], xmm6
01326E04 ffd2 call rdx
01326E06 488b150387440d mov rdx, qword ptr [rip + 0xd448703]
01326E0D c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
01326E13 c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
01326E1C c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
01326E25 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
01326E2E 4889c1 mov rcx, rax
01326E31 49ba1000000010000000 movabs r10, 0x1000000010
01326E3B 49b90000000000010000 movabs r9, 0x10000000000
01326E45 4489e0 mov eax, r12d
01326E48 488b7a08 mov rdi, qword ptr [rdx + 8]
01326E4C 488b17 mov rdx, qword ptr [rdi]
01326E4F 488b5250 mov rdx, qword ptr [rdx + 0x50]
01326E53 e9cb92ffff jmp 0x1320123
01326E58 4189c5 mov r13d, eax
01326E5B c57a11842460010000 vmovss dword ptr [rsp + 0x160], xmm8
01326E64 c5fa11bc24f0000000 vmovss dword ptr [rsp + 0xf0], xmm7
01326E6D c5f829a42480010000 vmovaps xmmword ptr [rsp + 0x180], xmm4
01326E76 c5f829742410 vmovaps xmmword ptr [rsp + 0x10], xmm6
01326E7C ffd2 call rdx
01326E7E c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
01326E84 c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
01326E8D c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
01326E96 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
01326E9F 4889c7 mov rdi, rax
01326EA2 49ba1000000010000000 movabs r10, 0x1000000010
01326EAC 49b90000000000010000 movabs r9, 0x10000000000
01326EB6 4489e8 mov eax, r13d
01326EB9 e9a792ffff jmp 0x1320165
01326EBE 4189c6 mov r14d, eax
01326EC1 c57a11842460010000 vmovss dword ptr [rsp + 0x160], xmm8
01326ECA c5fa11bc24f0000000 vmovss dword ptr [rsp + 0xf0], xmm7
01326ED3 c5f829a42480010000 vmovaps xmmword ptr [rsp + 0x180], xmm4
01326EDC c5f829742410 vmovaps xmmword ptr [rsp + 0x10], xmm6
01326EE2 e81991cdfe call 0
01326EE7 64488b0c2500000000 mov rcx, qword ptr fs:[0]
01326EF0 c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
01326EF6 c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
01326EFF c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
01326F08 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
01326F11 49ba1000000010000000 movabs r10, 0x1000000010
01326F1B 49b90000000000010000 movabs r9, 0x10000000000
01326F25 4489f0 mov eax, r14d
01326F28 f68110ffffff06 test byte ptr [rcx - 0xf0], 6
01326F2F 0f858792ffff jne 0x13201bc
01326F35 e8c690cdfe call 0
01326F3A 64488b0c2500000000 mov rcx, qword ptr fs:[0]
01326F43 c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
01326F49 c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
01326F52 c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
01326F5B c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
01326F64 49ba1000000010000000 movabs r10, 0x1000000010
01326F6E 49b90000000000010000 movabs r9, 0x10000000000
01326F78 4489f0 mov eax, r14d
01326F7B 8b8910ffffff mov ecx, dword ptr [rcx - 0xf0]
01326F81 e92c92ffff jmp 0x13201b2
01326F86 898424a0000000 mov dword ptr [rsp + 0xa0], eax
01326F8D c57a11842460010000 vmovss dword ptr [rsp + 0x160], xmm8
01326F96 c5fa11bc24f0000000 vmovss dword ptr [rsp + 0xf0], xmm7
01326F9F c5f829a42480010000 vmovaps xmmword ptr [rsp + 0x180], xmm4
01326FA8 c5f829742410 vmovaps xmmword ptr [rsp + 0x10], xmm6
01326FAE e84d90cdfe call 0
01326FB3 64488b0c2500000000 mov rcx, qword ptr fs:[0]
01326FBC c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
01326FC2 c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
01326FCB c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
01326FD4 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
01326FDD 8b8424a0000000 mov eax, dword ptr [rsp + 0xa0]
01326FE4 49ba1000000010000000 movabs r10, 0x1000000010
01326FEE 49b90000000000010000 movabs r9, 0x10000000000
01326FF8 f68110ffffff06 test byte ptr [rcx - 0xf0], 6
01326FFF 0f851492ffff jne 0x1320219
01327005 e8f68fcdfe call 0
0132700A 64488b0c2500000000 mov rcx, qword ptr fs:[0]
01327013 c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
01327019 c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
01327022 c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
0132702B c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
01327034 8b8424a0000000 mov eax, dword ptr [rsp + 0xa0]
0132703B 49ba1000000010000000 movabs r10, 0x1000000010
01327045 49b90000000000010000 movabs r9, 0x10000000000
0132704F 8b8910ffffff mov ecx, dword ptr [rcx - 0xf0]
01327055 e9b591ffff jmp 0x132020f
0132705A 898424a0000000 mov dword ptr [rsp + 0xa0], eax
01327061 c57a11842460010000 vmovss dword ptr [rsp + 0x160], xmm8
0132706A c5fa11bc24f0000000 vmovss dword ptr [rsp + 0xf0], xmm7
01327073 c5f829a42480010000 vmovaps xmmword ptr [rsp + 0x180], xmm4
0132707C c5f829742410 vmovaps xmmword ptr [rsp + 0x10], xmm6
01327082 e8798fcdfe call 0
01327087 64488b0c2500000000 mov rcx, qword ptr fs:[0]
01327090 c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
01327096 c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
0132709F c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
013270A8 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
013270B1 8b8424a0000000 mov eax, dword ptr [rsp + 0xa0]
013270B8 49ba1000000010000000 movabs r10, 0x1000000010
013270C2 49b90000000000010000 movabs r9, 0x10000000000
013270CC f68110ffffff06 test byte ptr [rcx - 0xf0], 6
013270D3 0f85a591ffff jne 0x132027e
013270D9 e8228fcdfe call 0
013270DE 64488b0c2500000000 mov rcx, qword ptr fs:[0]
013270E7 c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
013270ED c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
013270F6 c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
013270FF c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
01327108 8b8424a0000000 mov eax, dword ptr [rsp + 0xa0]
0132710F 49ba1000000010000000 movabs r10, 0x1000000010
01327119 49b90000000000010000 movabs r9, 0x10000000000
01327123 8b8910ffffff mov ecx, dword ptr [rcx - 0xf0]
01327129 e94691ffff jmp 0x1320274
0132712E 89c3 mov ebx, eax
01327130 c57a11842460010000 vmovss dword ptr [rsp + 0x160], xmm8
01327139 c5fa11bc24f0000000 vmovss dword ptr [rsp + 0xf0], xmm7
01327142 c5f829a42480010000 vmovaps xmmword ptr [rsp + 0x180], xmm4
0132714B c5f829742410 vmovaps xmmword ptr [rsp + 0x10], xmm6
01327151 c5f97f842440010000 vmovdqa xmmword ptr [rsp + 0x140], xmm0
0132715A e8a18ecdfe call 0
0132715F 64488b0c2500000000 mov rcx, qword ptr fs:[0]
01327168 c5f96f842440010000 vmovdqa xmm0, xmmword ptr [rsp + 0x140]
01327171 c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
01327177 c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
01327180 c5f9289c2490000000 vmovapd xmm3, xmmword ptr [rsp + 0x90]
01327189 c5f928942400010000 vmovapd xmm2, xmmword ptr [rsp + 0x100]
01327192 c5f9288c24a0000000 vmovapd xmm1, xmmword ptr [rsp + 0xa0]
0132719B c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
013271A4 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
013271AD 49ba1000000010000000 movabs r10, 0x1000000010
013271B7 49b90000000000010000 movabs r9, 0x10000000000
013271C1 89d8 mov eax, ebx
013271C3 f68110ffffff06 test byte ptr [rcx - 0xf0], 6
013271CA 0f851f91ffff jne 0x13202ef
013271D0 e82b8ecdfe call 0
013271D5 64488b0c2500000000 mov rcx, qword ptr fs:[0]
013271DE c5f96f842440010000 vmovdqa xmm0, xmmword ptr [rsp + 0x140]
013271E7 c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
013271ED c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
013271F6 c5f9289c2490000000 vmovapd xmm3, xmmword ptr [rsp + 0x90]
013271FF c5f928942400010000 vmovapd xmm2, xmmword ptr [rsp + 0x100]
01327208 c5f9288c24a0000000 vmovapd xmm1, xmmword ptr [rsp + 0xa0]
01327211 c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
0132721A c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
01327223 49ba1000000010000000 movabs r10, 0x1000000010
0132722D 49b90000000000010000 movabs r9, 0x10000000000
01327237 89d8 mov eax, ebx
01327239 8b8910ffffff mov ecx, dword ptr [rcx - 0xf0]
0132723F e9a190ffff jmp 0x13202e5
01327244 c57a11842460010000 vmovss dword ptr [rsp + 0x160], xmm8
0132724D c5fa11bc24f0000000 vmovss dword ptr [rsp + 0xf0], xmm7
01327256 c5f829a42480010000 vmovaps xmmword ptr [rsp + 0x180], xmm4
0132725F c5fc29ac2420020000 vmovaps ymmword ptr [rsp + 0x220], ymm5
01327268 c5f829742410 vmovaps xmmword ptr [rsp + 0x10], xmm6
0132726E c57829ac24a0020000 vmovaps xmmword ptr [rsp + 0x2a0], xmm13
01327277 c5797fb42430010000 vmovdqa xmmword ptr [rsp + 0x130], xmm14
01327280 e87b8dcdfe call 0
01327285 64488b042500000000 mov rax, qword ptr fs:[0]
0132728E c5796fb42430010000 vmovdqa xmm14, xmmword ptr [rsp + 0x130]
01327297 c57828ac24a0020000 vmovaps xmm13, xmmword ptr [rsp + 0x2a0]
013272A0 c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
013272A6 c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
013272AF c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
013272B8 c5f9289c2490000000 vmovapd xmm3, xmmword ptr [rsp + 0x90]
013272C1 c5f928942400010000 vmovapd xmm2, xmmword ptr [rsp + 0x100]
013272CA c5f9288c24a0000000 vmovapd xmm1, xmmword ptr [rsp + 0xa0]
013272D3 c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
013272DC c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
013272E5 49ba1000000010000000 movabs r10, 0x1000000010
013272EF 49b90000000000010000 movabs r9, 0x10000000000
013272F9 f68010ffffff06 test byte ptr [rax - 0xf0], 6
01327300 0f85a390ffff jne 0x13203a9
01327306 e8f58ccdfe call 0
0132730B 64488b042500000000 mov rax, qword ptr fs:[0]
01327314 c5796fb42430010000 vmovdqa xmm14, xmmword ptr [rsp + 0x130]
0132731D c57828ac24a0020000 vmovaps xmm13, xmmword ptr [rsp + 0x2a0]
01327326 c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
0132732C c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
01327335 c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
0132733E c5f9289c2490000000 vmovapd xmm3, xmmword ptr [rsp + 0x90]
01327347 c5f928942400010000 vmovapd xmm2, xmmword ptr [rsp + 0x100]
01327350 c5f9288c24a0000000 vmovapd xmm1, xmmword ptr [rsp + 0xa0]
01327359 c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
01327362 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
0132736B 49ba1000000010000000 movabs r10, 0x1000000010
01327375 49b90000000000010000 movabs r9, 0x10000000000
0132737F 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
01327385 e91690ffff jmp 0x13203a0
0132738A c57a11842460010000 vmovss dword ptr [rsp + 0x160], xmm8
01327393 c5fa11bc24f0000000 vmovss dword ptr [rsp + 0xf0], xmm7
0132739C c5f829a42480010000 vmovaps xmmword ptr [rsp + 0x180], xmm4
013273A5 c5fc29ac2420020000 vmovaps ymmword ptr [rsp + 0x220], ymm5
013273AE c5f829742410 vmovaps xmmword ptr [rsp + 0x10], xmm6
013273B4 c57829ac24a0020000 vmovaps xmmword ptr [rsp + 0x2a0], xmm13
013273BD c57829b42430010000 vmovaps xmmword ptr [rsp + 0x130], xmm14
013273C6 e8358ccdfe call 0
013273CB 64488b042500000000 mov rax, qword ptr fs:[0]
013273D4 c57828b42430010000 vmovaps xmm14, xmmword ptr [rsp + 0x130]
013273DD c57828ac24a0020000 vmovaps xmm13, xmmword ptr [rsp + 0x2a0]
013273E6 c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
013273EC c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
013273F5 c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
013273FE c5f9289c2490000000 vmovapd xmm3, xmmword ptr [rsp + 0x90]
01327407 c5f928942400010000 vmovapd xmm2, xmmword ptr [rsp + 0x100]
01327410 c5f9288c24a0000000 vmovapd xmm1, xmmword ptr [rsp + 0xa0]
01327419 c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
01327422 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
0132742B 49ba1000000010000000 movabs r10, 0x1000000010
01327435 49b90000000000010000 movabs r9, 0x10000000000
0132743F f68010ffffff06 test byte ptr [rax - 0xf0], 6
01327446 0f85b08fffff jne 0x13203fc
0132744C e8af8bcdfe call 0
01327451 64488b042500000000 mov rax, qword ptr fs:[0]
0132745A c57828b42430010000 vmovaps xmm14, xmmword ptr [rsp + 0x130]
01327463 c57828ac24a0020000 vmovaps xmm13, xmmword ptr [rsp + 0x2a0]
0132746C c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
01327472 c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
0132747B c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
01327484 c5f9289c2490000000 vmovapd xmm3, xmmword ptr [rsp + 0x90]
0132748D c5f928942400010000 vmovapd xmm2, xmmword ptr [rsp + 0x100]
01327496 c5f9288c24a0000000 vmovapd xmm1, xmmword ptr [rsp + 0xa0]
0132749F c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
013274A8 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
013274B1 49ba1000000010000000 movabs r10, 0x1000000010
013274BB 49b90000000000010000 movabs r9, 0x10000000000
013274C5 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
013274CB e9238fffff jmp 0x13203f3
013274D0 c57a11842460010000 vmovss dword ptr [rsp + 0x160], xmm8
013274D9 c5fa11bc24f0000000 vmovss dword ptr [rsp + 0xf0], xmm7
013274E2 c5f829a42480010000 vmovaps xmmword ptr [rsp + 0x180], xmm4
013274EB c5fc29ac2420020000 vmovaps ymmword ptr [rsp + 0x220], ymm5
013274F4 c57829ac24a0020000 vmovaps xmmword ptr [rsp + 0x2a0], xmm13
013274FD c5f929b42400030000 vmovapd xmmword ptr [rsp + 0x300], xmm6
01327506 c5f829442410 vmovaps xmmword ptr [rsp + 0x10], xmm0
0132750C e8ef8acdfe call 0
01327511 64488b042500000000 mov rax, qword ptr fs:[0]
0132751A c5f828442410 vmovaps xmm0, xmmword ptr [rsp + 0x10]
01327520 c5f928b42400030000 vmovapd xmm6, xmmword ptr [rsp + 0x300]
01327529 c57828ac24a0020000 vmovaps xmm13, xmmword ptr [rsp + 0x2a0]
01327532 c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
0132753B c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
01327544 c5f9289c2490000000 vmovapd xmm3, xmmword ptr [rsp + 0x90]
0132754D c5f928942400010000 vmovapd xmm2, xmmword ptr [rsp + 0x100]
01327556 c5f9288c24a0000000 vmovapd xmm1, xmmword ptr [rsp + 0xa0]
0132755F c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
01327568 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
01327571 49ba1000000010000000 movabs r10, 0x1000000010
0132757B 49b90000000000010000 movabs r9, 0x10000000000
01327585 f68010ffffff06 test byte ptr [rax - 0xf0], 6
0132758C 0f85b38effff jne 0x1320445
01327592 e8698acdfe call 0
01327597 64488b042500000000 mov rax, qword ptr fs:[0]
013275A0 c5f828442410 vmovaps xmm0, xmmword ptr [rsp + 0x10]
013275A6 c5f928b42400030000 vmovapd xmm6, xmmword ptr [rsp + 0x300]
013275AF c57828ac24a0020000 vmovaps xmm13, xmmword ptr [rsp + 0x2a0]
013275B8 c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
013275C1 c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
013275CA c5f9289c2490000000 vmovapd xmm3, xmmword ptr [rsp + 0x90]
013275D3 c5f928942400010000 vmovapd xmm2, xmmword ptr [rsp + 0x100]
013275DC c5f9288c24a0000000 vmovapd xmm1, xmmword ptr [rsp + 0xa0]
013275E5 c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
013275EE c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
013275F7 49ba1000000010000000 movabs r10, 0x1000000010
01327601 49b90000000000010000 movabs r9, 0x10000000000
0132760B 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
01327611 e9268effff jmp 0x132043c
01327616 c57a11842460010000 vmovss dword ptr [rsp + 0x160], xmm8
0132761F c5fa11bc24f0000000 vmovss dword ptr [rsp + 0xf0], xmm7
01327628 c5f829a42480010000 vmovaps xmmword ptr [rsp + 0x180], xmm4
01327631 c5fc29ac2420020000 vmovaps ymmword ptr [rsp + 0x220], ymm5
0132763A c57829ac24a0020000 vmovaps xmmword ptr [rsp + 0x2a0], xmm13
01327643 c5f929b42400030000 vmovapd xmmword ptr [rsp + 0x300], xmm6
0132764C c57829742410 vmovaps xmmword ptr [rsp + 0x10], xmm14
01327652 c5797fbc2400020000 vmovdqa xmmword ptr [rsp + 0x200], xmm15
0132765B e8a089cdfe call 0
01327660 64488b042500000000 mov rax, qword ptr fs:[0]
01327669 c5796fbc2400020000 vmovdqa xmm15, xmmword ptr [rsp + 0x200]
01327672 c5796f742410 vmovdqa xmm14, xmmword ptr [rsp + 0x10]
01327678 c5f928b42400030000 vmovapd xmm6, xmmword ptr [rsp + 0x300]
01327681 c57828ac24a0020000 vmovaps xmm13, xmmword ptr [rsp + 0x2a0]
0132768A c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
01327693 c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
0132769C c5f9289c2490000000 vmovapd xmm3, xmmword ptr [rsp + 0x90]
013276A5 c5f928942400010000 vmovapd xmm2, xmmword ptr [rsp + 0x100]
013276AE c5f9288c24a0000000 vmovapd xmm1, xmmword ptr [rsp + 0xa0]
013276B7 c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
013276C0 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
013276C9 49ba1000000010000000 movabs r10, 0x1000000010
013276D3 49b90000000000010000 movabs r9, 0x10000000000
013276DD f68010ffffff06 test byte ptr [rax - 0xf0], 6
013276E4 0f85b68dffff jne 0x13204a0
013276EA e81189cdfe call 0
013276EF 64488b042500000000 mov rax, qword ptr fs:[0]
013276F8 c5796fbc2400020000 vmovdqa xmm15, xmmword ptr [rsp + 0x200]
01327701 c5796f742410 vmovdqa xmm14, xmmword ptr [rsp + 0x10]
01327707 c5f928b42400030000 vmovapd xmm6, xmmword ptr [rsp + 0x300]
01327710 c57828ac24a0020000 vmovaps xmm13, xmmword ptr [rsp + 0x2a0]
01327719 c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
01327722 c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
0132772B c5f9289c2490000000 vmovapd xmm3, xmmword ptr [rsp + 0x90]
01327734 c5f928942400010000 vmovapd xmm2, xmmword ptr [rsp + 0x100]
0132773D c5f9288c24a0000000 vmovapd xmm1, xmmword ptr [rsp + 0xa0]
01327746 c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
0132774F c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
01327758 49ba1000000010000000 movabs r10, 0x1000000010
01327762 49b90000000000010000 movabs r9, 0x10000000000
0132776C 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
01327772 e9208dffff jmp 0x1320497
01327777 c57a11842460010000 vmovss dword ptr [rsp + 0x160], xmm8
01327780 c5fa11bc24f0000000 vmovss dword ptr [rsp + 0xf0], xmm7
01327789 c5f829a42480010000 vmovaps xmmword ptr [rsp + 0x180], xmm4
01327792 c5fc29ac2420020000 vmovaps ymmword ptr [rsp + 0x220], ymm5
0132779B c57829ac24a0020000 vmovaps xmmword ptr [rsp + 0x2a0], xmm13
013277A4 c5f929b42400030000 vmovapd xmmword ptr [rsp + 0x300], xmm6
013277AD c5797f742410 vmovdqa xmmword ptr [rsp + 0x10], xmm14
013277B3 c5797fbc2420030000 vmovdqa xmmword ptr [rsp + 0x320], xmm15
013277BC e83f88cdfe call 0
013277C1 64488b042500000000 mov rax, qword ptr fs:[0]
013277CA c5796fbc2420030000 vmovdqa xmm15, xmmword ptr [rsp + 0x320]
013277D3 c5796f742410 vmovdqa xmm14, xmmword ptr [rsp + 0x10]
013277D9 c5f928b42400030000 vmovapd xmm6, xmmword ptr [rsp + 0x300]
013277E2 c57828ac24a0020000 vmovaps xmm13, xmmword ptr [rsp + 0x2a0]
013277EB c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
013277F4 c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
013277FD c5f9289c2490000000 vmovapd xmm3, xmmword ptr [rsp + 0x90]
01327806 c5f928942400010000 vmovapd xmm2, xmmword ptr [rsp + 0x100]
0132780F c5f9288c24a0000000 vmovapd xmm1, xmmword ptr [rsp + 0xa0]
01327818 c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
01327821 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
0132782A 49ba1000000010000000 movabs r10, 0x1000000010
01327834 49b90000000000010000 movabs r9, 0x10000000000
0132783E f68010ffffff06 test byte ptr [rax - 0xf0], 6
01327845 0f85c68cffff jne 0x1320511
0132784B e8b087cdfe call 0
01327850 64488b042500000000 mov rax, qword ptr fs:[0]
01327859 c5796fbc2420030000 vmovdqa xmm15, xmmword ptr [rsp + 0x320]
01327862 c5796f742410 vmovdqa xmm14, xmmword ptr [rsp + 0x10]
01327868 c5f928b42400030000 vmovapd xmm6, xmmword ptr [rsp + 0x300]
01327871 c57828ac24a0020000 vmovaps xmm13, xmmword ptr [rsp + 0x2a0]
0132787A c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
01327883 c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
0132788C c5f9289c2490000000 vmovapd xmm3, xmmword ptr [rsp + 0x90]
01327895 c5f928942400010000 vmovapd xmm2, xmmword ptr [rsp + 0x100]
0132789E c5f9288c24a0000000 vmovapd xmm1, xmmword ptr [rsp + 0xa0]
013278A7 c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
013278B0 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
013278B9 49ba1000000010000000 movabs r10, 0x1000000010
013278C3 49b90000000000010000 movabs r9, 0x10000000000
013278CD 8b8810ffffff mov ecx, dword ptr [rax - 0xf0]
013278D3 e92f8cffff jmp 0x1320507
013278D8 c57a11842460010000 vmovss dword ptr [rsp + 0x160], xmm8
013278E1 c5fa11bc24f0000000 vmovss dword ptr [rsp + 0xf0], xmm7
013278EA c5f829a42480010000 vmovaps xmmword ptr [rsp + 0x180], xmm4
013278F3 c5fc29ac2420020000 vmovaps ymmword ptr [rsp + 0x220], ymm5
013278FC c57829ac24a0020000 vmovaps xmmword ptr [rsp + 0x2a0], xmm13
01327905 c5f929b42400030000 vmovapd xmmword ptr [rsp + 0x300], xmm6
0132790E c5797fb424f0010000 vmovdqa xmmword ptr [rsp + 0x1f0], xmm14
01327917 c5797fbc24e0010000 vmovdqa xmmword ptr [rsp + 0x1e0], xmm15
01327920 e8db86cdfe call 0
01327925 64488b042500000000 mov rax, qword ptr fs:[0]
0132792E c5796fbc24e0010000 vmovdqa xmm15, xmmword ptr [rsp + 0x1e0]
01327937 c5796fb424f0010000 vmovdqa xmm14, xmmword ptr [rsp + 0x1f0]
01327940 c5f928b42400030000 vmovapd xmm6, xmmword ptr [rsp + 0x300]
01327949 c57828ac24a0020000 vmovaps xmm13, xmmword ptr [rsp + 0x2a0]
01327952 c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
0132795B c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
01327964 c5f9289c2490000000 vmovapd xmm3, xmmword ptr [rsp + 0x90]
0132796D c5f928942400010000 vmovapd xmm2, xmmword ptr [rsp + 0x100]
01327976 c5f9288c24a0000000 vmovapd xmm1, xmmword ptr [rsp + 0xa0]
0132797F c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
01327988 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
01327991 49ba1000000010000000 movabs r10, 0x1000000010
0132799B 49b90000000000010000 movabs r9, 0x10000000000
013279A5 f68010ffffff06 test byte ptr [rax - 0xf0], 6
013279AC 0f85db8bffff jne 0x132058d
013279B2 e84986cdfe call 0
013279B7 64488b042500000000 mov rax, qword ptr fs:[0]
013279C0 c5796fbc24e0010000 vmovdqa xmm15, xmmword ptr [rsp + 0x1e0]
013279C9 c5796fb424f0010000 vmovdqa xmm14, xmmword ptr [rsp + 0x1f0]
013279D2 c5f928b42400030000 vmovapd xmm6, xmmword ptr [rsp + 0x300]
013279DB c57828ac24a0020000 vmovaps xmm13, xmmword ptr [rsp + 0x2a0]
013279E4 c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
013279ED c5f828a42480010000 vmovaps xmm4, xmmword ptr [rsp + 0x180]
013279F6 c5f9289c2490000000 vmovapd xmm3, xmmword ptr [rsp + 0x90]
013279FF c5f928942400010000 vmovapd xmm2, xmmword ptr [rsp + 0x100]
01327A08 c5f9288c24a0000000 vmovapd xmm1, xmmword ptr [rsp + 0xa0]
01327A11 c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
01327A1A c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
01327A23 49ba1000000010000000 movabs r10, 0x1000000010
01327A2D 49b90000000000010000 movabs r9, 0x10000000000
01327A37 8b8810ffffff mov ecx, dword ptr [rax - 0xf0]
01327A3D e9418bffff jmp 0x1320583
01327A42 c57a11842460010000 vmovss dword ptr [rsp + 0x160], xmm8
01327A4B c5fa11bc24f0000000 vmovss dword ptr [rsp + 0xf0], xmm7
01327A54 c5fc29ac2420020000 vmovaps ymmword ptr [rsp + 0x220], ymm5
01327A5D c57829ac24a0020000 vmovaps xmmword ptr [rsp + 0x2a0], xmm13
01327A66 c5f929b42400030000 vmovapd xmmword ptr [rsp + 0x300], xmm6
01327A6F c57829742410 vmovaps xmmword ptr [rsp + 0x10], xmm14
01327A75 c5797fbc2440020000 vmovdqa xmmword ptr [rsp + 0x240], xmm15
01327A7E c5f829a42480040000 vmovaps xmmword ptr [rsp + 0x480], xmm4
01327A87 e87485cdfe call 0
01327A8C 64488b042500000000 mov rax, qword ptr fs:[0]
01327A95 c5f828a42480040000 vmovaps xmm4, xmmword ptr [rsp + 0x480]
01327A9E c5796fbc2440020000 vmovdqa xmm15, xmmword ptr [rsp + 0x240]
01327AA7 c57828742410 vmovaps xmm14, xmmword ptr [rsp + 0x10]
01327AAD c5f928b42400030000 vmovapd xmm6, xmmword ptr [rsp + 0x300]
01327AB6 c57828ac24a0020000 vmovaps xmm13, xmmword ptr [rsp + 0x2a0]
01327ABF c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
01327AC8 c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
01327AD1 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
01327ADA 49ba1000000010000000 movabs r10, 0x1000000010
01327AE4 49b90000000000010000 movabs r9, 0x10000000000
01327AEE f68010ffffff06 test byte ptr [rax - 0xf0], 6
01327AF5 0f851e8bffff jne 0x1320619
01327AFB e80085cdfe call 0
01327B00 64488b042500000000 mov rax, qword ptr fs:[0]
01327B09 c5f828a42480040000 vmovaps xmm4, xmmword ptr [rsp + 0x480]
01327B12 c5796fbc2440020000 vmovdqa xmm15, xmmword ptr [rsp + 0x240]
01327B1B c57828742410 vmovaps xmm14, xmmword ptr [rsp + 0x10]
01327B21 c5f928b42400030000 vmovapd xmm6, xmmword ptr [rsp + 0x300]
01327B2A c57828ac24a0020000 vmovaps xmm13, xmmword ptr [rsp + 0x2a0]
01327B33 c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
01327B3C c5fa10bc24f0000000 vmovss xmm7, dword ptr [rsp + 0xf0]
01327B45 c57a10842460010000 vmovss xmm8, dword ptr [rsp + 0x160]
01327B4E 49ba1000000010000000 movabs r10, 0x1000000010
01327B58 49b90000000000010000 movabs r9, 0x10000000000
01327B62 8b8810ffffff mov ecx, dword ptr [rax - 0xf0]
01327B68 e9a28affff jmp 0x132060f
01327B6D c57a11842460010000 vmovss dword ptr [rsp + 0x160], xmm8
01327B76 c5fa11bc24f0000000 vmovss dword ptr [rsp + 0xf0], xmm7
01327B7F c5fc29ac2420020000 vmovaps ymmword ptr [rsp + 0x220], ymm5
01327B88 c5fc299424a0040000 vmovaps ymmword ptr [rsp + 0x4a0], ymm2
01327B91 c5f9299c2450030000 vmovapd xmmword ptr [rsp + 0x350], xmm3
01327B9A e86184cdfe call 0
01327B9F 64488b042500000000 mov rax, qword ptr fs:[0]
01327BA8 c5f9289c2450030000 vmovapd xmm3, xmmword ptr [rsp + 0x350]
01327BB1 c5fc289424a0040000 vmovaps ymm2, ymmword ptr [rsp + 0x4a0]
01327BBA c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
01327BC3 c57a109424f0000000 vmovss xmm10, dword ptr [rsp + 0xf0]
01327BCC c57a10a42460010000 vmovss xmm12, dword ptr [rsp + 0x160]
01327BD5 49ba1000000010000000 movabs r10, 0x1000000010
01327BDF 49b90000000000010000 movabs r9, 0x10000000000
01327BE9 f68010ffffff06 test byte ptr [rax - 0xf0], 6
01327BF0 0f85cd8affff jne 0x13206c3
01327BF6 e80584cdfe call 0
01327BFB 64488b042500000000 mov rax, qword ptr fs:[0]
01327C04 c5f9289c2450030000 vmovapd xmm3, xmmword ptr [rsp + 0x350]
01327C0D c5fc289424a0040000 vmovaps ymm2, ymmword ptr [rsp + 0x4a0]
01327C16 c5fc28ac2420020000 vmovaps ymm5, ymmword ptr [rsp + 0x220]
01327C1F c57a109424f0000000 vmovss xmm10, dword ptr [rsp + 0xf0]
01327C28 c57a10a42460010000 vmovss xmm12, dword ptr [rsp + 0x160]
01327C31 49ba1000000010000000 movabs r10, 0x1000000010
01327C3B 49b90000000000010000 movabs r9, 0x10000000000
01327C45 8b8810ffffff mov ecx, dword ptr [rax - 0xf0]
01327C4B e9698affff jmp 0x13206b9
01327C50 c57a11a42460010000 vmovss dword ptr [rsp + 0x160], xmm12
01327C59 c57a119424f0000000 vmovss dword ptr [rsp + 0xf0], xmm10
01327C62 c5f829a424e0030000 vmovaps xmmword ptr [rsp + 0x3e0], xmm4
01327C6B c5f829bc2490020000 vmovaps xmmword ptr [rsp + 0x290], xmm7
01327C74 c57829842480020000 vmovaps xmmword ptr [rsp + 0x280], xmm8
01327C7D c578298c24d0010000 vmovaps xmmword ptr [rsp + 0x1d0], xmm9
01327C86 c578299c24e0020000 vmovaps xmmword ptr [rsp + 0x2e0], xmm11
01327C8F c57829ac24c0010000 vmovaps xmmword ptr [rsp + 0x1c0], xmm13
01327C98 c57829b424b0010000 vmovaps xmmword ptr [rsp + 0x1b0], xmm14
01327CA1 c57929bc24a0010000 vmovapd xmmword ptr [rsp + 0x1a0], xmm15
01327CAA e85183cdfe call 0
01327CAF 64488b042500000000 mov rax, qword ptr fs:[0]
01327CB8 c57928bc24a0010000 vmovapd xmm15, xmmword ptr [rsp + 0x1a0]
01327CC1 c57828b424b0010000 vmovaps xmm14, xmmword ptr [rsp + 0x1b0]
01327CCA c57828ac24c0010000 vmovaps xmm13, xmmword ptr [rsp + 0x1c0]
01327CD3 c578289c24e0020000 vmovaps xmm11, xmmword ptr [rsp + 0x2e0]
01327CDC c578288c24d0010000 vmovaps xmm9, xmmword ptr [rsp + 0x1d0]
01327CE5 c57828842480020000 vmovaps xmm8, xmmword ptr [rsp + 0x280]
01327CEE c5f828bc2490020000 vmovaps xmm7, xmmword ptr [rsp + 0x290]
01327CF7 c5f828a424e0030000 vmovaps xmm4, xmmword ptr [rsp + 0x3e0]
01327D00 c5f828b42440020000 vmovaps xmm6, xmmword ptr [rsp + 0x240]
01327D09 c5f8289c2490000000 vmovaps xmm3, xmmword ptr [rsp + 0x90]
01327D12 c5f828942400010000 vmovaps xmm2, xmmword ptr [rsp + 0x100]
01327D1B c57a109424f0000000 vmovss xmm10, dword ptr [rsp + 0xf0]
01327D24 c57a10a42460010000 vmovss xmm12, dword ptr [rsp + 0x160]
01327D2D 49ba1000000010000000 movabs r10, 0x1000000010
01327D37 49b90000000000010000 movabs r9, 0x10000000000
01327D41 c5d057ed vxorps xmm5, xmm5, xmm5
01327D45 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01327D4D 0f84e98bffff je 0x132093c
01327D53 e8a882cdfe call 0
01327D58 64488b042500000000 mov rax, qword ptr fs:[0]
01327D61 c57928bc24a0010000 vmovapd xmm15, xmmword ptr [rsp + 0x1a0]
01327D6A c57828b424b0010000 vmovaps xmm14, xmmword ptr [rsp + 0x1b0]
01327D73 c57828ac24c0010000 vmovaps xmm13, xmmword ptr [rsp + 0x1c0]
01327D7C c578289c24e0020000 vmovaps xmm11, xmmword ptr [rsp + 0x2e0]
01327D85 c578288c24d0010000 vmovaps xmm9, xmmword ptr [rsp + 0x1d0]
01327D8E c57828842480020000 vmovaps xmm8, xmmword ptr [rsp + 0x280]
01327D97 c5f828bc2490020000 vmovaps xmm7, xmmword ptr [rsp + 0x290]
01327DA0 c5f828a424e0030000 vmovaps xmm4, xmmword ptr [rsp + 0x3e0]
01327DA9 c5f828b42440020000 vmovaps xmm6, xmmword ptr [rsp + 0x240]
01327DB2 c5f8289c2490000000 vmovaps xmm3, xmmword ptr [rsp + 0x90]
01327DBB c5f828942400010000 vmovaps xmm2, xmmword ptr [rsp + 0x100]
01327DC4 c57a109424f0000000 vmovss xmm10, dword ptr [rsp + 0xf0]
01327DCD c57a10a42460010000 vmovss xmm12, dword ptr [rsp + 0x160]
01327DD6 49ba1000000010000000 movabs r10, 0x1000000010
01327DE0 49b90000000000010000 movabs r9, 0x10000000000
01327DEA c5d057ed vxorps xmm5, xmm5, xmm5
01327DEE 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01327DF5 e93e8bffff jmp 0x1320938
01327DFA c57a11a42460010000 vmovss dword ptr [rsp + 0x160], xmm12
01327E03 c57a119424f0000000 vmovss dword ptr [rsp + 0xf0], xmm10
01327E0C c5f829a424e0030000 vmovaps xmmword ptr [rsp + 0x3e0], xmm4
01327E15 c5f829bc2490020000 vmovaps xmmword ptr [rsp + 0x290], xmm7
01327E1E c57829842480020000 vmovaps xmmword ptr [rsp + 0x280], xmm8
01327E27 c578298c24d0010000 vmovaps xmmword ptr [rsp + 0x1d0], xmm9
01327E30 c578299c24e0020000 vmovaps xmmword ptr [rsp + 0x2e0], xmm11
01327E39 c57829ac24c0010000 vmovaps xmmword ptr [rsp + 0x1c0], xmm13
01327E42 c57829b424b0010000 vmovaps xmmword ptr [rsp + 0x1b0], xmm14
01327E4B c57929bc24a0010000 vmovapd xmmword ptr [rsp + 0x1a0], xmm15
01327E54 e8a781cdfe call 0
01327E59 64488b042500000000 mov rax, qword ptr fs:[0]
01327E62 c57928bc24a0010000 vmovapd xmm15, xmmword ptr [rsp + 0x1a0]
01327E6B c57828b424b0010000 vmovaps xmm14, xmmword ptr [rsp + 0x1b0]
01327E74 c57828ac24c0010000 vmovaps xmm13, xmmword ptr [rsp + 0x1c0]
01327E7D c578289c24e0020000 vmovaps xmm11, xmmword ptr [rsp + 0x2e0]
01327E86 c578288c24d0010000 vmovaps xmm9, xmmword ptr [rsp + 0x1d0]
01327E8F c57828842480020000 vmovaps xmm8, xmmword ptr [rsp + 0x280]
01327E98 c5f828bc2490020000 vmovaps xmm7, xmmword ptr [rsp + 0x290]
01327EA1 c5f828a424e0030000 vmovaps xmm4, xmmword ptr [rsp + 0x3e0]
01327EAA c5f828b42440020000 vmovaps xmm6, xmmword ptr [rsp + 0x240]
01327EB3 c5f8289c2490000000 vmovaps xmm3, xmmword ptr [rsp + 0x90]
01327EBC c5f828942400010000 vmovaps xmm2, xmmword ptr [rsp + 0x100]
01327EC5 c57a109424f0000000 vmovss xmm10, dword ptr [rsp + 0xf0]
01327ECE c57a10a42460010000 vmovss xmm12, dword ptr [rsp + 0x160]
01327ED7 49ba1000000010000000 movabs r10, 0x1000000010
01327EE1 c5d057ed vxorps xmm5, xmm5, xmm5
01327EE5 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01327EED 0f84708affff je 0x1320963
01327EF3 e80881cdfe call 0
01327EF8 64488b042500000000 mov rax, qword ptr fs:[0]
01327F01 c57928bc24a0010000 vmovapd xmm15, xmmword ptr [rsp + 0x1a0]
01327F0A c57828b424b0010000 vmovaps xmm14, xmmword ptr [rsp + 0x1b0]
01327F13 c57828ac24c0010000 vmovaps xmm13, xmmword ptr [rsp + 0x1c0]
01327F1C c578289c24e0020000 vmovaps xmm11, xmmword ptr [rsp + 0x2e0]
01327F25 c578288c24d0010000 vmovaps xmm9, xmmword ptr [rsp + 0x1d0]
01327F2E c57828842480020000 vmovaps xmm8, xmmword ptr [rsp + 0x280]
01327F37 c5f828bc2490020000 vmovaps xmm7, xmmword ptr [rsp + 0x290]
01327F40 c5f828a424e0030000 vmovaps xmm4, xmmword ptr [rsp + 0x3e0]
01327F49 c5f828b42440020000 vmovaps xmm6, xmmword ptr [rsp + 0x240]
01327F52 c5f8289c2490000000 vmovaps xmm3, xmmword ptr [rsp + 0x90]
01327F5B c5f828942400010000 vmovaps xmm2, xmmword ptr [rsp + 0x100]
01327F64 c57a109424f0000000 vmovss xmm10, dword ptr [rsp + 0xf0]
01327F6D c57a10a42460010000 vmovss xmm12, dword ptr [rsp + 0x160]
01327F76 49ba1000000010000000 movabs r10, 0x1000000010
01327F80 49b90000000000010000 movabs r9, 0x10000000000
01327F8A c5d057ed vxorps xmm5, xmm5, xmm5
01327F8E 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01327F95 4c094820 or qword ptr [rax + 0x20], r9
01327F99 e9c589ffff jmp 0x1320963
01327F9E c57a11a42460010000 vmovss dword ptr [rsp + 0x160], xmm12
01327FA7 c57a119424f0000000 vmovss dword ptr [rsp + 0xf0], xmm10
01327FB0 c5f829a424e0030000 vmovaps xmmword ptr [rsp + 0x3e0], xmm4
01327FB9 c5f829bc2490020000 vmovaps xmmword ptr [rsp + 0x290], xmm7
01327FC2 c57829842480020000 vmovaps xmmword ptr [rsp + 0x280], xmm8
01327FCB c578298c24d0010000 vmovaps xmmword ptr [rsp + 0x1d0], xmm9
01327FD4 c578299c24e0020000 vmovaps xmmword ptr [rsp + 0x2e0], xmm11
01327FDD c57829ac24c0010000 vmovaps xmmword ptr [rsp + 0x1c0], xmm13
01327FE6 c57829b424b0010000 vmovaps xmmword ptr [rsp + 0x1b0], xmm14
01327FEF c57929bc24a0010000 vmovapd xmmword ptr [rsp + 0x1a0], xmm15
01327FF8 e80380cdfe call 0
01327FFD c57928bc24a0010000 vmovapd xmm15, xmmword ptr [rsp + 0x1a0]
01328006 c57828b424b0010000 vmovaps xmm14, xmmword ptr [rsp + 0x1b0]
0132800F c57828ac24c0010000 vmovaps xmm13, xmmword ptr [rsp + 0x1c0]
01328018 c578289c24e0020000 vmovaps xmm11, xmmword ptr [rsp + 0x2e0]
01328021 c578288c24d0010000 vmovaps xmm9, xmmword ptr [rsp + 0x1d0]
0132802A c57828842480020000 vmovaps xmm8, xmmword ptr [rsp + 0x280]
01328033 c5f828bc2490020000 vmovaps xmm7, xmmword ptr [rsp + 0x290]
0132803C c5f828a424e0030000 vmovaps xmm4, xmmword ptr [rsp + 0x3e0]
01328045 c5f828b42440020000 vmovaps xmm6, xmmword ptr [rsp + 0x240]
0132804E c5f8289c2490000000 vmovaps xmm3, xmmword ptr [rsp + 0x90]
01328057 c5f828942400010000 vmovaps xmm2, xmmword ptr [rsp + 0x100]
01328060 c57a109424f0000000 vmovss xmm10, dword ptr [rsp + 0xf0]
01328069 c57a10a42460010000 vmovss xmm12, dword ptr [rsp + 0x160]
01328072 49ba1000000010000000 movabs r10, 0x1000000010
0132807C c5d057ed vxorps xmm5, xmm5, xmm5
01328080 e9ec88ffff jmp 0x1320971
01328085 48833d4b1c0c0900 cmp qword ptr [rip + 0x90c1c4b], 0
0132808D c57929bc24a0010000 vmovapd xmmword ptr [rsp + 0x1a0], xmm15
01328096 c57829b424b0010000 vmovaps xmmword ptr [rsp + 0x1b0], xmm14
0132809F c57829ac24c0010000 vmovaps xmmword ptr [rsp + 0x1c0], xmm13
013280A8 c578299c24e0020000 vmovaps xmmword ptr [rsp + 0x2e0], xmm11
013280B1 c578298c24d0010000 vmovaps xmmword ptr [rsp + 0x1d0], xmm9
013280BA c57829842480020000 vmovaps xmmword ptr [rsp + 0x280], xmm8
013280C3 c5f829bc2490020000 vmovaps xmmword ptr [rsp + 0x290], xmm7
013280CC c5f829a424e0030000 vmovaps xmmword ptr [rsp + 0x3e0], xmm4
013280D5 c57a119424f0000000 vmovss dword ptr [rsp + 0xf0], xmm10
013280DE c57a11a42460010000 vmovss dword ptr [rsp + 0x160], xmm12
013280E7 7405 je 0x13280ee
013280E9 e8127fcdfe call 0
013280EE 64488b042500000000 mov rax, qword ptr fs:[0]
013280F7 48833dd11b0c0900 cmp qword ptr [rip + 0x90c1bd1], 0
013280FF 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01328107 7405 je 0x132810e
01328109 e8f27ecdfe call 0
0132810E 64488b042500000000 mov rax, qword ptr fs:[0]
01328117 488d1de2e8d00a lea rbx, [rip + 0xad0e8e2]
0132811E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01328125 4101c6 add r14d, eax
01328128 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132812D 48833da31b0c0900 cmp qword ptr [rip + 0x90c1ba3], 0
01328135 7405 je 0x132813c
01328137 e8c47ecdfe call 0
0132813C 64488b042500000000 mov rax, qword ptr fs:[0]
01328145 48833d831b0c0900 cmp qword ptr [rip + 0x90c1b83], 0
0132814D 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01328155 7405 je 0x132815c
01328157 e8a47ecdfe call 0
0132815C 64488b042500000000 mov rax, qword ptr fs:[0]
01328165 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132816C 4101c6 add r14d, eax
0132816F 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01328175 48833d5b1b0c0900 cmp qword ptr [rip + 0x90c1b5b], 0
0132817D 7405 je 0x1328184
0132817F e87c7ecdfe call 0
01328184 64488b042500000000 mov rax, qword ptr fs:[0]
0132818D 48833d3b1b0c0900 cmp qword ptr [rip + 0x90c1b3b], 0
01328195 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132819D 7405 je 0x13281a4
0132819F e85c7ecdfe call 0
013281A4 64488b042500000000 mov rax, qword ptr fs:[0]
013281AD c57a10a42460010000 vmovss xmm12, dword ptr [rsp + 0x160]
013281B6 c57a109424f0000000 vmovss xmm10, dword ptr [rsp + 0xf0]
013281BF c5f828942400010000 vmovaps xmm2, xmmword ptr [rsp + 0x100]
013281C8 c5f8289c2490000000 vmovaps xmm3, xmmword ptr [rsp + 0x90]
013281D1 c5f828b42440020000 vmovaps xmm6, xmmword ptr [rsp + 0x240]
013281DA c5f828a424e0030000 vmovaps xmm4, xmmword ptr [rsp + 0x3e0]
013281E3 c5f828bc2490020000 vmovaps xmm7, xmmword ptr [rsp + 0x290]
013281EC c57828842480020000 vmovaps xmm8, xmmword ptr [rsp + 0x280]
013281F5 c578288c24d0010000 vmovaps xmm9, xmmword ptr [rsp + 0x1d0]
013281FE c578289c24e0020000 vmovaps xmm11, xmmword ptr [rsp + 0x2e0]
01328207 c57828ac24c0010000 vmovaps xmm13, xmmword ptr [rsp + 0x1c0]
01328210 c57828b424b0010000 vmovaps xmm14, xmmword ptr [rsp + 0x1b0]
01328219 c57928bc24a0010000 vmovapd xmm15, xmmword ptr [rsp + 0x1a0]
01328222 c5d057ed vxorps xmm5, xmm5, xmm5
01328226 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132822D 4101c6 add r14d, eax
01328230 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
01328236 e98387ffff jmp 0x13209be
0132823B e8c07dcdfe call 0
01328240 e9158affff jmp 0x1320c5a
01328245 8b8920020000 mov ecx, dword ptr [rcx + 0x220]
0132824B 83f901 cmp ecx, 1
0132824E 0f8559a50000 jne 0x13327ad
01328254 c5fa10403c vmovss xmm0, dword ptr [rax + 0x3c]
01328259 e9f78affff jmp 0x1320d55
0132825E c5fa114c2420 vmovss dword ptr [rsp + 0x20], xmm1
01328264 c5fa110424 vmovss dword ptr [rsp], xmm0
01328269 e8927dcdfe call 0
0132826E 64488b042500000000 mov rax, qword ptr fs:[0]
01328277 f68010ffffff06 test byte ptr [rax - 0xf0], 6
0132827E 0f8508a60000 jne 0x133288c
01328284 e8777dcdfe call 0
01328289 64488b042500000000 mov rax, qword ptr fs:[0]
01328292 c5fa100424 vmovss xmm0, dword ptr [rsp]
01328297 c5fa104c2420 vmovss xmm1, dword ptr [rsp + 0x20]
0132829D 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
013282A3 e9e78affff jmp 0x1320d8f
013282A8 c5fa115330 vmovss dword ptr [rbx + 0x30], xmm2
013282AD e9468bffff jmp 0x1320df8
013282B2 c5fa114340 vmovss dword ptr [rbx + 0x40], xmm0
013282B7 c5fa114344 vmovss dword ptr [rbx + 0x44], xmm0
013282BC e9578bffff jmp 0x1320e18
013282C1 c5fa111c24 vmovss dword ptr [rsp], xmm3
013282C6 e8357dcdfe call 0
013282CB 64488b042500000000 mov rax, qword ptr fs:[0]
013282D4 f68010ffffff06 test byte ptr [rax - 0xf0], 6
013282DB 0f85c0a50000 jne 0x13328a1
013282E1 e81a7dcdfe call 0
013282E6 64488b042500000000 mov rax, qword ptr fs:[0]
013282EF c5fa101c24 vmovss xmm3, dword ptr [rsp]
013282F4 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
013282FA e9788bffff jmp 0x1320e77
013282FF e8fc7ccdfe call 0
01328304 64488b042500000000 mov rax, qword ptr fs:[0]
0132830D f68010ffffff06 test byte ptr [rax - 0xf0], 6
01328314 0f85ee8bffff jne 0x1320f08
0132831A e8e17ccdfe call 0
0132831F 64488b042500000000 mov rax, qword ptr fs:[0]
01328328 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
0132832E e9cc8bffff jmp 0x1320eff
01328333 c5f96e157170c60a vmovd xmm2, dword ptr [rip + 0xac67071]
0132833B c5fa100d7970c60a vmovss xmm1, dword ptr [rip + 0xac67079]
01328343 c5fa10056970c60a vmovss xmm0, dword ptr [rip + 0xac67069]
0132834B c4e36922155b70c60a01 vpinsrd xmm2, xmm2, dword ptr [rip + 0xac6705b], 1
01328355 e92e8dffff jmp 0x1321088
0132835A e8a17ccdfe call 0
0132835F e89c7ccdfe call 0
01328364 e8977ccdfe call 0
01328369 e97b8dffff jmp 0x13210e9
0132836E 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
01328378 4889df mov rdi, rbx
0132837B 41b881000000 mov r8d, 0x81
01328381 31f6 xor esi, esi
01328383 c6832421010001 mov byte ptr [rbx + 0x12124], 1
0132838A e80175f1fe call 0x23f890
0132838F e9928dffff jmp 0x1321126
01328394 e8677ccdfe call 0
01328399 e95b8effff jmp 0x13211f9
0132839E e85d7ccdfe call 0
013283A3 e8587ccdfe call 0
013283A8 e8537ccdfe call 0
013283AD e9e18effff jmp 0x1321293
013283B2 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
013283BC 4c89f7 mov rdi, r14
013283BF 41b881000000 mov r8d, 0x81
013283C5 31f6 xor esi, esi
013283C7 41c6862421010001 mov byte ptr [r14 + 0x12124], 1
013283CF e8bc74f1fe call 0x23f890
013283D4 e9f08effff jmp 0x13212c9
013283D9 e8227ccdfe call 0
013283DE 64488b042500000000 mov rax, qword ptr fs:[0]
013283E7 c5fa1015ed1e9508 vmovss xmm2, dword ptr [rip + 0x8951eed]
013283EF 48bf1000000010000000 movabs rdi, 0x1000000010
013283F9 48be0000000000010000 movabs rsi, 0x10000000000
01328403 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132840B 0f841c8fffff je 0x132132d
01328411 e8ea7bcdfe call 0
01328416 64488b042500000000 mov rax, qword ptr fs:[0]
0132841F c5fa1015b51e9508 vmovss xmm2, dword ptr [rip + 0x8951eb5]
01328427 48bf1000000010000000 movabs rdi, 0x1000000010
01328431 48be0000000000010000 movabs rsi, 0x10000000000
0132843B 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01328442 e9e28effff jmp 0x1321329
01328447 e8b47bcdfe call 0
0132844C 64488b042500000000 mov rax, qword ptr fs:[0]
01328455 c5fa10157f1e9508 vmovss xmm2, dword ptr [rip + 0x8951e7f]
0132845D 48bf1000000010000000 movabs rdi, 0x1000000010
01328467 48be0000000000010000 movabs rsi, 0x10000000000
01328471 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01328479 0f84d58effff je 0x1321354
0132847F e87c7bcdfe call 0
01328484 64488b042500000000 mov rax, qword ptr fs:[0]
0132848D c5fa1015471e9508 vmovss xmm2, dword ptr [rip + 0x8951e47]
01328495 48bf1000000010000000 movabs rdi, 0x1000000010
0132849F 48be0000000000010000 movabs rsi, 0x10000000000
013284A9 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013284B0 48097020 or qword ptr [rax + 0x20], rsi
013284B4 e99b8effff jmp 0x1321354
013284B9 e8427bcdfe call 0
013284BE c5fa1015161e9508 vmovss xmm2, dword ptr [rip + 0x8951e16]
013284C6 48bf1000000010000000 movabs rdi, 0x1000000010
013284D0 48be0000000000010000 movabs rsi, 0x10000000000
013284DA e9838effff jmp 0x1321362
013284DF 48833df1170c0900 cmp qword ptr [rip + 0x90c17f1], 0
013284E7 7405 je 0x13284ee
013284E9 e8127bcdfe call 0
013284EE 64488b042500000000 mov rax, qword ptr fs:[0]
013284F7 48833dd1170c0900 cmp qword ptr [rip + 0x90c17d1], 0
013284FF 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
01328507 7405 je 0x132850e
01328509 e8f27acdfe call 0
0132850E 64488b042500000000 mov rax, qword ptr fs:[0]
01328517 4c8d35e2e4d00a lea r14, [rip + 0xad0e4e2]
0132851E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01328525 4101c4 add r12d, eax
01328528 43800ca610 or byte ptr [r14 + r12*4], 0x10
0132852D 48833da3170c0900 cmp qword ptr [rip + 0x90c17a3], 0
01328535 7405 je 0x132853c
01328537 e8c47acdfe call 0
0132853C 64488b042500000000 mov rax, qword ptr fs:[0]
01328545 48833d83170c0900 cmp qword ptr [rip + 0x90c1783], 0
0132854D 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
01328555 7405 je 0x132855c
01328557 e8a47acdfe call 0
0132855C 64488b042500000000 mov rax, qword ptr fs:[0]
01328565 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132856C 4101c4 add r12d, eax
0132856F 43804ca61410 or byte ptr [r14 + r12*4 + 0x14], 0x10
01328575 48833d5b170c0900 cmp qword ptr [rip + 0x90c175b], 0
0132857D 7405 je 0x1328584
0132857F e87c7acdfe call 0
01328584 64488b042500000000 mov rax, qword ptr fs:[0]
0132858D 48833d3b170c0900 cmp qword ptr [rip + 0x90c173b], 0
01328595 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132859D 7405 je 0x13285a4
0132859F e85c7acdfe call 0
013285A4 64488b042500000000 mov rax, qword ptr fs:[0]
013285AD c5fa1015271d9508 vmovss xmm2, dword ptr [rip + 0x8951d27]
013285B5 48be0000000000010000 movabs rsi, 0x10000000000
013285BF 48bf1000000010000000 movabs rdi, 0x1000000010
013285C9 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013285D0 4101c4 add r12d, eax
013285D3 43804ca62810 or byte ptr [r14 + r12*4 + 0x28], 0x10
013285D9 e9d18dffff jmp 0x13213af
013285DE c5fa111c24 vmovss dword ptr [rsp], xmm3
013285E3 c5fb11542420 vmovsd qword ptr [rsp + 0x20], xmm2
013285E9 e8127acdfe call 0
013285EE 64488b042500000000 mov rax, qword ptr fs:[0]
013285F7 c5fb10542420 vmovsd xmm2, qword ptr [rsp + 0x20]
013285FD c5fa101c24 vmovss xmm3, dword ptr [rsp]
01328602 48bf1000000010000000 movabs rdi, 0x1000000010
0132860C 48be0000000000010000 movabs rsi, 0x10000000000
01328616 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132861E 0f84fa8dffff je 0x132141e
01328624 e8d779cdfe call 0
01328629 64488b042500000000 mov rax, qword ptr fs:[0]
01328632 c5fb10542420 vmovsd xmm2, qword ptr [rsp + 0x20]
01328638 c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132863D 48bf1000000010000000 movabs rdi, 0x1000000010
01328647 48be0000000000010000 movabs rsi, 0x10000000000
01328651 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01328658 e9bd8dffff jmp 0x132141a
0132865D c5fa111c24 vmovss dword ptr [rsp], xmm3
01328662 c5fb11542420 vmovsd qword ptr [rsp + 0x20], xmm2
01328668 e89379cdfe call 0
0132866D 64488b042500000000 mov rax, qword ptr fs:[0]
01328676 c5fb10542420 vmovsd xmm2, qword ptr [rsp + 0x20]
0132867C c5fa101c24 vmovss xmm3, dword ptr [rsp]
01328681 48bf1000000010000000 movabs rdi, 0x1000000010
0132868B 48be0000000000010000 movabs rsi, 0x10000000000
01328695 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132869D 0f84a28dffff je 0x1321445
013286A3 e85879cdfe call 0
013286A8 64488b042500000000 mov rax, qword ptr fs:[0]
013286B1 c5fb10542420 vmovsd xmm2, qword ptr [rsp + 0x20]
013286B7 c5fa101c24 vmovss xmm3, dword ptr [rsp]
013286BC 48bf1000000010000000 movabs rdi, 0x1000000010
013286C6 48be0000000000010000 movabs rsi, 0x10000000000
013286D0 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013286D7 48097020 or qword ptr [rax + 0x20], rsi
013286DB e9658dffff jmp 0x1321445
013286E0 c5fa111c24 vmovss dword ptr [rsp], xmm3
013286E5 c5fb11542420 vmovsd qword ptr [rsp + 0x20], xmm2
013286EB e81079cdfe call 0
013286F0 c5fb10542420 vmovsd xmm2, qword ptr [rsp + 0x20]
013286F6 c5fa101c24 vmovss xmm3, dword ptr [rsp]
013286FB 48bf1000000010000000 movabs rdi, 0x1000000010
01328705 48be0000000000010000 movabs rsi, 0x10000000000
0132870F e93f8dffff jmp 0x1321453
01328714 48833dbc150c0900 cmp qword ptr [rip + 0x90c15bc], 0
0132871C c5fb11542420 vmovsd qword ptr [rsp + 0x20], xmm2
01328722 c5fa111c24 vmovss dword ptr [rsp], xmm3
01328727 7405 je 0x132872e
01328729 e8d278cdfe call 0
0132872E 64488b042500000000 mov rax, qword ptr fs:[0]
01328737 48833d91150c0900 cmp qword ptr [rip + 0x90c1591], 0
0132873F 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01328747 7405 je 0x132874e
01328749 e8b278cdfe call 0
0132874E 64488b042500000000 mov rax, qword ptr fs:[0]
01328757 488d1da2e2d00a lea rbx, [rip + 0xad0e2a2]
0132875E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01328765 4101c6 add r14d, eax
01328768 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132876D 48833d63150c0900 cmp qword ptr [rip + 0x90c1563], 0
01328775 7405 je 0x132877c
01328777 e88478cdfe call 0
0132877C 64488b042500000000 mov rax, qword ptr fs:[0]
01328785 48833d43150c0900 cmp qword ptr [rip + 0x90c1543], 0
0132878D 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01328795 7405 je 0x132879c
01328797 e86478cdfe call 0
0132879C 64488b042500000000 mov rax, qword ptr fs:[0]
013287A5 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013287AC 4101c6 add r14d, eax
013287AF 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
013287B5 48833d1b150c0900 cmp qword ptr [rip + 0x90c151b], 0
013287BD 7405 je 0x13287c4
013287BF e83c78cdfe call 0
013287C4 64488b042500000000 mov rax, qword ptr fs:[0]
013287CD 48833dfb140c0900 cmp qword ptr [rip + 0x90c14fb], 0
013287D5 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
013287DD 7405 je 0x13287e4
013287DF e81c78cdfe call 0
013287E4 64488b042500000000 mov rax, qword ptr fs:[0]
013287ED c5fa101c24 vmovss xmm3, dword ptr [rsp]
013287F2 c5fb10542420 vmovsd xmm2, qword ptr [rsp + 0x20]
013287F8 48be0000000000010000 movabs rsi, 0x10000000000
01328802 48bf1000000010000000 movabs rdi, 0x1000000010
0132880C 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01328813 4101c6 add r14d, eax
01328816 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132881C e97f8cffff jmp 0x13214a0
01328821 c5fa111424 vmovss dword ptr [rsp], xmm2
01328826 e8d577cdfe call 0
0132882B 64488b042500000000 mov rax, qword ptr fs:[0]
01328834 c5fa101424 vmovss xmm2, dword ptr [rsp]
01328839 48bf1000000010000000 movabs rdi, 0x1000000010
01328843 48be0000000000010000 movabs rsi, 0x10000000000
0132884D 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01328855 0f84958cffff je 0x13214f0
0132885B e8a077cdfe call 0
01328860 64488b042500000000 mov rax, qword ptr fs:[0]
01328869 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132886E 48bf1000000010000000 movabs rdi, 0x1000000010
01328878 48be0000000000010000 movabs rsi, 0x10000000000
01328882 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01328889 e95e8cffff jmp 0x13214ec
0132888E c5fa111424 vmovss dword ptr [rsp], xmm2
01328893 e86877cdfe call 0
01328898 64488b042500000000 mov rax, qword ptr fs:[0]
013288A1 c5fa101424 vmovss xmm2, dword ptr [rsp]
013288A6 48bf1000000010000000 movabs rdi, 0x1000000010
013288B0 48be0000000000010000 movabs rsi, 0x10000000000
013288BA 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
013288C2 0f844f8cffff je 0x1321517
013288C8 e83377cdfe call 0
013288CD 64488b042500000000 mov rax, qword ptr fs:[0]
013288D6 c5fa101424 vmovss xmm2, dword ptr [rsp]
013288DB 48bf1000000010000000 movabs rdi, 0x1000000010
013288E5 48be0000000000010000 movabs rsi, 0x10000000000
013288EF 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013288F6 48097020 or qword ptr [rax + 0x20], rsi
013288FA e9188cffff jmp 0x1321517
013288FF c5fa111424 vmovss dword ptr [rsp], xmm2
01328904 e8f776cdfe call 0
01328909 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132890E 48bf1000000010000000 movabs rdi, 0x1000000010
01328918 48be0000000000010000 movabs rsi, 0x10000000000
01328922 e9fe8bffff jmp 0x1321525
01328927 48833da9130c0900 cmp qword ptr [rip + 0x90c13a9], 0
0132892F c5fa111424 vmovss dword ptr [rsp], xmm2
01328934 7405 je 0x132893b
01328936 e8c576cdfe call 0
0132893B 64488b042500000000 mov rax, qword ptr fs:[0]
01328944 48833d84130c0900 cmp qword ptr [rip + 0x90c1384], 0
0132894C 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01328954 7405 je 0x132895b
01328956 e8a576cdfe call 0
0132895B 64488b042500000000 mov rax, qword ptr fs:[0]
01328964 488d1d95e0d00a lea rbx, [rip + 0xad0e095]
0132896B 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01328972 4101c6 add r14d, eax
01328975 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132897A 48833d56130c0900 cmp qword ptr [rip + 0x90c1356], 0
01328982 7405 je 0x1328989
01328984 e87776cdfe call 0
01328989 64488b042500000000 mov rax, qword ptr fs:[0]
01328992 48833d36130c0900 cmp qword ptr [rip + 0x90c1336], 0
0132899A 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
013289A2 7405 je 0x13289a9
013289A4 e85776cdfe call 0
013289A9 64488b042500000000 mov rax, qword ptr fs:[0]
013289B2 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013289B9 4101c6 add r14d, eax
013289BC 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
013289C2 48833d0e130c0900 cmp qword ptr [rip + 0x90c130e], 0
013289CA 7405 je 0x13289d1
013289CC e82f76cdfe call 0
013289D1 64488b042500000000 mov rax, qword ptr fs:[0]
013289DA 48833dee120c0900 cmp qword ptr [rip + 0x90c12ee], 0
013289E2 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
013289EA 7405 je 0x13289f1
013289EC e80f76cdfe call 0
013289F1 64488b042500000000 mov rax, qword ptr fs:[0]
013289FA c5fa101424 vmovss xmm2, dword ptr [rsp]
013289FF 48be0000000000010000 movabs rsi, 0x10000000000
01328A09 48bf1000000010000000 movabs rdi, 0x1000000010
01328A13 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01328A1A 4101c6 add r14d, eax
01328A1D 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
01328A23 e94a8bffff jmp 0x1321572
01328A28 e8d375cdfe call 0
01328A2D 64488b042500000000 mov rax, qword ptr fs:[0]
01328A36 48bf1000000010000000 movabs rdi, 0x1000000010
01328A40 48be0000000000010000 movabs rsi, 0x10000000000
01328A4A 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01328A52 0f846e8bffff je 0x13215c6
01328A58 e8a375cdfe call 0
01328A5D 64488b042500000000 mov rax, qword ptr fs:[0]
01328A66 48bf1000000010000000 movabs rdi, 0x1000000010
01328A70 48be0000000000010000 movabs rsi, 0x10000000000
01328A7A 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01328A81 e93c8bffff jmp 0x13215c2
01328A86 e87575cdfe call 0
01328A8B 64488b042500000000 mov rax, qword ptr fs:[0]
01328A94 48bf1000000010000000 movabs rdi, 0x1000000010
01328A9E 48be0000000000010000 movabs rsi, 0x10000000000
01328AA8 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01328AB0 0f84378bffff je 0x13215ed
01328AB6 e84575cdfe call 0
01328ABB 64488b042500000000 mov rax, qword ptr fs:[0]
01328AC4 48bf1000000010000000 movabs rdi, 0x1000000010
01328ACE 48be0000000000010000 movabs rsi, 0x10000000000
01328AD8 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01328ADF 48097020 or qword ptr [rax + 0x20], rsi
01328AE3 e9058bffff jmp 0x13215ed
01328AE8 e81375cdfe call 0
01328AED 48bf1000000010000000 movabs rdi, 0x1000000010
01328AF7 48be0000000000010000 movabs rsi, 0x10000000000
01328B01 e9f58affff jmp 0x13215fb
01328B06 48833dca110c0900 cmp qword ptr [rip + 0x90c11ca], 0
01328B0E 7405 je 0x1328b15
01328B10 e8eb74cdfe call 0
01328B15 64488b042500000000 mov rax, qword ptr fs:[0]
01328B1E 48833daa110c0900 cmp qword ptr [rip + 0x90c11aa], 0
01328B26 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01328B2E 7405 je 0x1328b35
01328B30 e8cb74cdfe call 0
01328B35 64488b042500000000 mov rax, qword ptr fs:[0]
01328B3E 488d1dbbded00a lea rbx, [rip + 0xad0debb]
01328B45 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01328B4C 4101c6 add r14d, eax
01328B4F 42800cb310 or byte ptr [rbx + r14*4], 0x10
01328B54 48833d7c110c0900 cmp qword ptr [rip + 0x90c117c], 0
01328B5C 7405 je 0x1328b63
01328B5E e89d74cdfe call 0
01328B63 64488b042500000000 mov rax, qword ptr fs:[0]
01328B6C 48833d5c110c0900 cmp qword ptr [rip + 0x90c115c], 0
01328B74 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01328B7C 7405 je 0x1328b83
01328B7E e87d74cdfe call 0
01328B83 64488b042500000000 mov rax, qword ptr fs:[0]
01328B8C 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01328B93 4101c6 add r14d, eax
01328B96 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01328B9C 48833d34110c0900 cmp qword ptr [rip + 0x90c1134], 0
01328BA4 7405 je 0x1328bab
01328BA6 e85574cdfe call 0
01328BAB 64488b042500000000 mov rax, qword ptr fs:[0]
01328BB4 48833d14110c0900 cmp qword ptr [rip + 0x90c1114], 0
01328BBC 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01328BC4 7405 je 0x1328bcb
01328BC6 e83574cdfe call 0
01328BCB 64488b042500000000 mov rax, qword ptr fs:[0]
01328BD4 48be0000000000010000 movabs rsi, 0x10000000000
01328BDE 48bf1000000010000000 movabs rdi, 0x1000000010
01328BE8 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01328BEF 4101c6 add r14d, eax
01328BF2 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
01328BF8 e94b8affff jmp 0x1321648
01328BFD c5fa111424 vmovss dword ptr [rsp], xmm2
01328C02 e8f973cdfe call 0
01328C07 64488b042500000000 mov rax, qword ptr fs:[0]
01328C10 c5fa101424 vmovss xmm2, dword ptr [rsp]
01328C15 48bf1000000010000000 movabs rdi, 0x1000000010
01328C1F 48be0000000000010000 movabs rsi, 0x10000000000
01328C29 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01328C31 0f84a88affff je 0x13216df
01328C37 e8c473cdfe call 0
01328C3C 64488b042500000000 mov rax, qword ptr fs:[0]
01328C45 c5fa101424 vmovss xmm2, dword ptr [rsp]
01328C4A 48bf1000000010000000 movabs rdi, 0x1000000010
01328C54 48be0000000000010000 movabs rsi, 0x10000000000
01328C5E 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01328C65 e9718affff jmp 0x13216db
01328C6A c5fa111424 vmovss dword ptr [rsp], xmm2
01328C6F e88c73cdfe call 0
01328C74 64488b042500000000 mov rax, qword ptr fs:[0]
01328C7D c5fa101424 vmovss xmm2, dword ptr [rsp]
01328C82 48bf1000000010000000 movabs rdi, 0x1000000010
01328C8C 48be0000000000010000 movabs rsi, 0x10000000000
01328C96 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01328C9E 0f84628affff je 0x1321706
01328CA4 e85773cdfe call 0
01328CA9 64488b042500000000 mov rax, qword ptr fs:[0]
01328CB2 c5fa101424 vmovss xmm2, dword ptr [rsp]
01328CB7 48bf1000000010000000 movabs rdi, 0x1000000010
01328CC1 48be0000000000010000 movabs rsi, 0x10000000000
01328CCB 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01328CD2 48097020 or qword ptr [rax + 0x20], rsi
01328CD6 e92b8affff jmp 0x1321706
01328CDB c5fa111424 vmovss dword ptr [rsp], xmm2
01328CE0 e81b73cdfe call 0
01328CE5 c5fa101424 vmovss xmm2, dword ptr [rsp]
01328CEA 48bf1000000010000000 movabs rdi, 0x1000000010
01328CF4 48be0000000000010000 movabs rsi, 0x10000000000
01328CFE e9118affff jmp 0x1321714
01328D03 48833dcd0f0c0900 cmp qword ptr [rip + 0x90c0fcd], 0
01328D0B c5fa111424 vmovss dword ptr [rsp], xmm2
01328D10 7405 je 0x1328d17
01328D12 e8e972cdfe call 0
01328D17 64488b042500000000 mov rax, qword ptr fs:[0]
01328D20 48833da80f0c0900 cmp qword ptr [rip + 0x90c0fa8], 0
01328D28 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01328D30 7405 je 0x1328d37
01328D32 e8c972cdfe call 0
01328D37 64488b042500000000 mov rax, qword ptr fs:[0]
01328D40 488d1db9dcd00a lea rbx, [rip + 0xad0dcb9]
01328D47 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01328D4E 4101c6 add r14d, eax
01328D51 42800cb310 or byte ptr [rbx + r14*4], 0x10
01328D56 48833d7a0f0c0900 cmp qword ptr [rip + 0x90c0f7a], 0
01328D5E 7405 je 0x1328d65
01328D60 e89b72cdfe call 0
01328D65 64488b042500000000 mov rax, qword ptr fs:[0]
01328D6E 48833d5a0f0c0900 cmp qword ptr [rip + 0x90c0f5a], 0
01328D76 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01328D7E 7405 je 0x1328d85
01328D80 e87b72cdfe call 0
01328D85 64488b042500000000 mov rax, qword ptr fs:[0]
01328D8E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01328D95 4101c6 add r14d, eax
01328D98 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01328D9E 48833d320f0c0900 cmp qword ptr [rip + 0x90c0f32], 0
01328DA6 7405 je 0x1328dad
01328DA8 e85372cdfe call 0
01328DAD 64488b042500000000 mov rax, qword ptr fs:[0]
01328DB6 48833d120f0c0900 cmp qword ptr [rip + 0x90c0f12], 0
01328DBE 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01328DC6 7405 je 0x1328dcd
01328DC8 e83372cdfe call 0
01328DCD 64488b042500000000 mov rax, qword ptr fs:[0]
01328DD6 c5fa101424 vmovss xmm2, dword ptr [rsp]
01328DDB 48be0000000000010000 movabs rsi, 0x10000000000
01328DE5 48bf1000000010000000 movabs rdi, 0x1000000010
01328DEF 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01328DF6 4101c6 add r14d, eax
01328DF9 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
01328DFF e95d89ffff jmp 0x1321761
01328E04 e8f771cdfe call 0
01328E09 64488b042500000000 mov rax, qword ptr fs:[0]
01328E12 48bf1000000010000000 movabs rdi, 0x1000000010
01328E1C 48be0000000000010000 movabs rsi, 0x10000000000
01328E26 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01328E2E 0f847989ffff je 0x13217ad
01328E34 e8c771cdfe call 0
01328E39 64488b042500000000 mov rax, qword ptr fs:[0]
01328E42 48bf1000000010000000 movabs rdi, 0x1000000010
01328E4C 48be0000000000010000 movabs rsi, 0x10000000000
01328E56 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01328E5D e94789ffff jmp 0x13217a9
01328E62 e89971cdfe call 0
01328E67 64488b042500000000 mov rax, qword ptr fs:[0]
01328E70 48bf1000000010000000 movabs rdi, 0x1000000010
01328E7A 48be0000000000010000 movabs rsi, 0x10000000000
01328E84 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01328E8C 0f844289ffff je 0x13217d4
01328E92 e86971cdfe call 0
01328E97 64488b042500000000 mov rax, qword ptr fs:[0]
01328EA0 48bf1000000010000000 movabs rdi, 0x1000000010
01328EAA 48be0000000000010000 movabs rsi, 0x10000000000
01328EB4 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01328EBB 48097020 or qword ptr [rax + 0x20], rsi
01328EBF e91089ffff jmp 0x13217d4
01328EC4 e83771cdfe call 0
01328EC9 48bf1000000010000000 movabs rdi, 0x1000000010
01328ED3 48be0000000000010000 movabs rsi, 0x10000000000
01328EDD e90089ffff jmp 0x13217e2
01328EE2 48833dee0d0c0900 cmp qword ptr [rip + 0x90c0dee], 0
01328EEA 7405 je 0x1328ef1
01328EEC e80f71cdfe call 0
01328EF1 64488b042500000000 mov rax, qword ptr fs:[0]
01328EFA 48833dce0d0c0900 cmp qword ptr [rip + 0x90c0dce], 0
01328F02 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01328F0A 7405 je 0x1328f11
01328F0C e8ef70cdfe call 0
01328F11 64488b042500000000 mov rax, qword ptr fs:[0]
01328F1A 488d1ddfdad00a lea rbx, [rip + 0xad0dadf]
01328F21 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01328F28 4101c6 add r14d, eax
01328F2B 42800cb310 or byte ptr [rbx + r14*4], 0x10
01328F30 48833da00d0c0900 cmp qword ptr [rip + 0x90c0da0], 0
01328F38 7405 je 0x1328f3f
01328F3A e8c170cdfe call 0
01328F3F 64488b042500000000 mov rax, qword ptr fs:[0]
01328F48 48833d800d0c0900 cmp qword ptr [rip + 0x90c0d80], 0
01328F50 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01328F58 7405 je 0x1328f5f
01328F5A e8a170cdfe call 0
01328F5F 64488b042500000000 mov rax, qword ptr fs:[0]
01328F68 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01328F6F 4101c6 add r14d, eax
01328F72 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01328F78 48833d580d0c0900 cmp qword ptr [rip + 0x90c0d58], 0
01328F80 7405 je 0x1328f87
01328F82 e87970cdfe call 0
01328F87 64488b042500000000 mov rax, qword ptr fs:[0]
01328F90 48833d380d0c0900 cmp qword ptr [rip + 0x90c0d38], 0
01328F98 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01328FA0 7405 je 0x1328fa7
01328FA2 e85970cdfe call 0
01328FA7 64488b042500000000 mov rax, qword ptr fs:[0]
01328FB0 48be0000000000010000 movabs rsi, 0x10000000000
01328FBA 48bf1000000010000000 movabs rdi, 0x1000000010
01328FC4 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01328FCB 4101c6 add r14d, eax
01328FCE 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
01328FD4 e95688ffff jmp 0x132182f
01328FD9 488b0598d9d00a mov rax, qword ptr [rip + 0xad0d998]
01328FE0 c5f857c0 vxorps xmm0, xmm0, xmm0
01328FE4 48c70000000000 mov qword ptr [rax], 0
01328FEB e9be88ffff jmp 0x13218ae
01328FF0 c5fa111424 vmovss dword ptr [rsp], xmm2
01328FF5 e80670cdfe call 0
01328FFA 64488b042500000000 mov rax, qword ptr fs:[0]
01329003 c5fa101424 vmovss xmm2, dword ptr [rsp]
01329008 48bf1000000010000000 movabs rdi, 0x1000000010
01329012 48be0000000000010000 movabs rsi, 0x10000000000
0132901C 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01329024 0f84c788ffff je 0x13218f1
0132902A e8d16fcdfe call 0
0132902F 64488b042500000000 mov rax, qword ptr fs:[0]
01329038 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132903D 48bf1000000010000000 movabs rdi, 0x1000000010
01329047 48be0000000000010000 movabs rsi, 0x10000000000
01329051 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01329058 e99088ffff jmp 0x13218ed
0132905D c5fa111424 vmovss dword ptr [rsp], xmm2
01329062 e8996fcdfe call 0
01329067 64488b042500000000 mov rax, qword ptr fs:[0]
01329070 c5fa101424 vmovss xmm2, dword ptr [rsp]
01329075 48bf1000000010000000 movabs rdi, 0x1000000010
0132907F 48be0000000000010000 movabs rsi, 0x10000000000
01329089 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01329091 0f848188ffff je 0x1321918
01329097 e8646fcdfe call 0
0132909C 64488b042500000000 mov rax, qword ptr fs:[0]
013290A5 c5fa101424 vmovss xmm2, dword ptr [rsp]
013290AA 48bf1000000010000000 movabs rdi, 0x1000000010
013290B4 48be0000000000010000 movabs rsi, 0x10000000000
013290BE 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013290C5 48097020 or qword ptr [rax + 0x20], rsi
013290C9 e94a88ffff jmp 0x1321918
013290CE c5fa111424 vmovss dword ptr [rsp], xmm2
013290D3 e8286fcdfe call 0
013290D8 c5fa101424 vmovss xmm2, dword ptr [rsp]
013290DD 48bf1000000010000000 movabs rdi, 0x1000000010
013290E7 48be0000000000010000 movabs rsi, 0x10000000000
013290F1 e93088ffff jmp 0x1321926
013290F6 48833dda0b0c0900 cmp qword ptr [rip + 0x90c0bda], 0
013290FE c5fa111424 vmovss dword ptr [rsp], xmm2
01329103 7405 je 0x132910a
01329105 e8f66ecdfe call 0
0132910A 64488b042500000000 mov rax, qword ptr fs:[0]
01329113 48833db50b0c0900 cmp qword ptr [rip + 0x90c0bb5], 0
0132911B 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01329123 7405 je 0x132912a
01329125 e8d66ecdfe call 0
0132912A 64488b042500000000 mov rax, qword ptr fs:[0]
01329133 488d1dc6d8d00a lea rbx, [rip + 0xad0d8c6]
0132913A 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01329141 4101c6 add r14d, eax
01329144 42800cb310 or byte ptr [rbx + r14*4], 0x10
01329149 48833d870b0c0900 cmp qword ptr [rip + 0x90c0b87], 0
01329151 7405 je 0x1329158
01329153 e8a86ecdfe call 0
01329158 64488b042500000000 mov rax, qword ptr fs:[0]
01329161 48833d670b0c0900 cmp qword ptr [rip + 0x90c0b67], 0
01329169 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01329171 7405 je 0x1329178
01329173 e8886ecdfe call 0
01329178 64488b042500000000 mov rax, qword ptr fs:[0]
01329181 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01329188 4101c6 add r14d, eax
0132918B 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01329191 48833d3f0b0c0900 cmp qword ptr [rip + 0x90c0b3f], 0
01329199 7405 je 0x13291a0
0132919B e8606ecdfe call 0
013291A0 64488b042500000000 mov rax, qword ptr fs:[0]
013291A9 48833d1f0b0c0900 cmp qword ptr [rip + 0x90c0b1f], 0
013291B1 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
013291B9 7405 je 0x13291c0
013291BB e8406ecdfe call 0
013291C0 64488b042500000000 mov rax, qword ptr fs:[0]
013291C9 c5fa101424 vmovss xmm2, dword ptr [rsp]
013291CE 48be0000000000010000 movabs rsi, 0x10000000000
013291D8 48bf1000000010000000 movabs rdi, 0x1000000010
013291E2 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013291E9 4101c6 add r14d, eax
013291EC 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
013291F2 e97c87ffff jmp 0x1321973
013291F7 e8046ecdfe call 0
013291FC 64488b042500000000 mov rax, qword ptr fs:[0]
01329205 48bf1000000010000000 movabs rdi, 0x1000000010
0132920F 48be0000000000010000 movabs rsi, 0x10000000000
01329219 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01329221 0f849887ffff je 0x13219bf
01329227 e8d46dcdfe call 0
0132922C 64488b042500000000 mov rax, qword ptr fs:[0]
01329235 48bf1000000010000000 movabs rdi, 0x1000000010
0132923F 48be0000000000010000 movabs rsi, 0x10000000000
01329249 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01329250 e96687ffff jmp 0x13219bb
01329255 e8a66dcdfe call 0
0132925A 64488b042500000000 mov rax, qword ptr fs:[0]
01329263 48bf1000000010000000 movabs rdi, 0x1000000010
0132926D 48be0000000000010000 movabs rsi, 0x10000000000
01329277 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132927F 0f846187ffff je 0x13219e6
01329285 e8766dcdfe call 0
0132928A 64488b042500000000 mov rax, qword ptr fs:[0]
01329293 48bf1000000010000000 movabs rdi, 0x1000000010
0132929D 48be0000000000010000 movabs rsi, 0x10000000000
013292A7 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013292AE 48097020 or qword ptr [rax + 0x20], rsi
013292B2 e92f87ffff jmp 0x13219e6
013292B7 e8446dcdfe call 0
013292BC 48bf1000000010000000 movabs rdi, 0x1000000010
013292C6 48be0000000000010000 movabs rsi, 0x10000000000
013292D0 e91f87ffff jmp 0x13219f4
013292D5 48833dfb090c0900 cmp qword ptr [rip + 0x90c09fb], 0
013292DD 7405 je 0x13292e4
013292DF e81c6dcdfe call 0
013292E4 64488b042500000000 mov rax, qword ptr fs:[0]
013292ED 48833ddb090c0900 cmp qword ptr [rip + 0x90c09db], 0
013292F5 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
013292FD 7405 je 0x1329304
013292FF e8fc6ccdfe call 0
01329304 64488b042500000000 mov rax, qword ptr fs:[0]
0132930D 488d1decd6d00a lea rbx, [rip + 0xad0d6ec]
01329314 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132931B 4101c6 add r14d, eax
0132931E 42800cb310 or byte ptr [rbx + r14*4], 0x10
01329323 48833dad090c0900 cmp qword ptr [rip + 0x90c09ad], 0
0132932B 7405 je 0x1329332
0132932D e8ce6ccdfe call 0
01329332 64488b042500000000 mov rax, qword ptr fs:[0]
0132933B 48833d8d090c0900 cmp qword ptr [rip + 0x90c098d], 0
01329343 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132934B 7405 je 0x1329352
0132934D e8ae6ccdfe call 0
01329352 64488b042500000000 mov rax, qword ptr fs:[0]
0132935B 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01329362 4101c6 add r14d, eax
01329365 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132936B 48833d65090c0900 cmp qword ptr [rip + 0x90c0965], 0
01329373 7405 je 0x132937a
01329375 e8866ccdfe call 0
0132937A 64488b042500000000 mov rax, qword ptr fs:[0]
01329383 48833d45090c0900 cmp qword ptr [rip + 0x90c0945], 0
0132938B 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01329393 7405 je 0x132939a
01329395 e8666ccdfe call 0
0132939A 64488b042500000000 mov rax, qword ptr fs:[0]
013293A3 48be0000000000010000 movabs rsi, 0x10000000000
013293AD 48bf1000000010000000 movabs rdi, 0x1000000010
013293B7 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013293BE 4101c6 add r14d, eax
013293C1 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
013293C7 e97586ffff jmp 0x1321a41
013293CC c5fa111424 vmovss dword ptr [rsp], xmm2
013293D1 e82a6ccdfe call 0
013293D6 64488b042500000000 mov rax, qword ptr fs:[0]
013293DF c5fa101424 vmovss xmm2, dword ptr [rsp]
013293E4 48bf1000000010000000 movabs rdi, 0x1000000010
013293EE 48be0000000000010000 movabs rsi, 0x10000000000
013293F8 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01329400 0f849786ffff je 0x1321a9d
01329406 e8f56bcdfe call 0
0132940B 64488b042500000000 mov rax, qword ptr fs:[0]
01329414 c5fa101424 vmovss xmm2, dword ptr [rsp]
01329419 48bf1000000010000000 movabs rdi, 0x1000000010
01329423 48be0000000000010000 movabs rsi, 0x10000000000
0132942D 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01329434 e96086ffff jmp 0x1321a99
01329439 c5fa111424 vmovss dword ptr [rsp], xmm2
0132943E e8bd6bcdfe call 0
01329443 64488b042500000000 mov rax, qword ptr fs:[0]
0132944C c5fa101424 vmovss xmm2, dword ptr [rsp]
01329451 48bf1000000010000000 movabs rdi, 0x1000000010
0132945B 48be0000000000010000 movabs rsi, 0x10000000000
01329465 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132946D 0f845186ffff je 0x1321ac4
01329473 e8886bcdfe call 0
01329478 64488b042500000000 mov rax, qword ptr fs:[0]
01329481 c5fa101424 vmovss xmm2, dword ptr [rsp]
01329486 48bf1000000010000000 movabs rdi, 0x1000000010
01329490 48be0000000000010000 movabs rsi, 0x10000000000
0132949A 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013294A1 48097020 or qword ptr [rax + 0x20], rsi
013294A5 e91a86ffff jmp 0x1321ac4
013294AA c5fa111424 vmovss dword ptr [rsp], xmm2
013294AF e84c6bcdfe call 0
013294B4 c5fa101424 vmovss xmm2, dword ptr [rsp]
013294B9 48bf1000000010000000 movabs rdi, 0x1000000010
013294C3 48be0000000000010000 movabs rsi, 0x10000000000
013294CD e90086ffff jmp 0x1321ad2
013294D2 48833dfe070c0900 cmp qword ptr [rip + 0x90c07fe], 0
013294DA c5fa111424 vmovss dword ptr [rsp], xmm2
013294DF 7405 je 0x13294e6
013294E1 e81a6bcdfe call 0
013294E6 64488b042500000000 mov rax, qword ptr fs:[0]
013294EF 48833dd9070c0900 cmp qword ptr [rip + 0x90c07d9], 0
013294F7 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
013294FF 7405 je 0x1329506
01329501 e8fa6acdfe call 0
01329506 64488b042500000000 mov rax, qword ptr fs:[0]
0132950F 488d1dead4d00a lea rbx, [rip + 0xad0d4ea]
01329516 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132951D 4101c6 add r14d, eax
01329520 42800cb310 or byte ptr [rbx + r14*4], 0x10
01329525 48833dab070c0900 cmp qword ptr [rip + 0x90c07ab], 0
0132952D 7405 je 0x1329534
0132952F e8cc6acdfe call 0
01329534 64488b042500000000 mov rax, qword ptr fs:[0]
0132953D 48833d8b070c0900 cmp qword ptr [rip + 0x90c078b], 0
01329545 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132954D 7405 je 0x1329554
0132954F e8ac6acdfe call 0
01329554 64488b042500000000 mov rax, qword ptr fs:[0]
0132955D 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01329564 4101c6 add r14d, eax
01329567 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132956D 48833d63070c0900 cmp qword ptr [rip + 0x90c0763], 0
01329575 7405 je 0x132957c
01329577 e8846acdfe call 0
0132957C 64488b042500000000 mov rax, qword ptr fs:[0]
01329585 48833d43070c0900 cmp qword ptr [rip + 0x90c0743], 0
0132958D 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01329595 7405 je 0x132959c
01329597 e8646acdfe call 0
0132959C 64488b042500000000 mov rax, qword ptr fs:[0]
013295A5 c5fa101424 vmovss xmm2, dword ptr [rsp]
013295AA 48be0000000000010000 movabs rsi, 0x10000000000
013295B4 48bf1000000010000000 movabs rdi, 0x1000000010
013295BE 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013295C5 4101c6 add r14d, eax
013295C8 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
013295CE e94c85ffff jmp 0x1321b1f
013295D3 c5fa111424 vmovss dword ptr [rsp], xmm2
013295D8 e8236acdfe call 0
013295DD 64488b042500000000 mov rax, qword ptr fs:[0]
013295E6 c5fa101424 vmovss xmm2, dword ptr [rsp]
013295EB 48bf1000000010000000 movabs rdi, 0x1000000010
013295F5 48be0000000000010000 movabs rsi, 0x10000000000
013295FF 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01329607 0f846685ffff je 0x1321b73
0132960D e8ee69cdfe call 0
01329612 64488b042500000000 mov rax, qword ptr fs:[0]
0132961B c5fa101424 vmovss xmm2, dword ptr [rsp]
01329620 48bf1000000010000000 movabs rdi, 0x1000000010
0132962A 48be0000000000010000 movabs rsi, 0x10000000000
01329634 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132963B e92f85ffff jmp 0x1321b6f
01329640 c5fa111424 vmovss dword ptr [rsp], xmm2
01329645 e8b669cdfe call 0
0132964A 64488b042500000000 mov rax, qword ptr fs:[0]
01329653 c5fa101424 vmovss xmm2, dword ptr [rsp]
01329658 48bf1000000010000000 movabs rdi, 0x1000000010
01329662 48be0000000000010000 movabs rsi, 0x10000000000
0132966C 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01329674 0f842085ffff je 0x1321b9a
0132967A e88169cdfe call 0
0132967F 64488b042500000000 mov rax, qword ptr fs:[0]
01329688 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132968D 48bf1000000010000000 movabs rdi, 0x1000000010
01329697 48be0000000000010000 movabs rsi, 0x10000000000
013296A1 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013296A8 48097020 or qword ptr [rax + 0x20], rsi
013296AC e9e984ffff jmp 0x1321b9a
013296B1 c5fa111424 vmovss dword ptr [rsp], xmm2
013296B6 e84569cdfe call 0
013296BB c5fa101424 vmovss xmm2, dword ptr [rsp]
013296C0 48bf1000000010000000 movabs rdi, 0x1000000010
013296CA 48be0000000000010000 movabs rsi, 0x10000000000
013296D4 e9cf84ffff jmp 0x1321ba8
013296D9 48833df7050c0900 cmp qword ptr [rip + 0x90c05f7], 0
013296E1 c5fa111424 vmovss dword ptr [rsp], xmm2
013296E6 7405 je 0x13296ed
013296E8 e81369cdfe call 0
013296ED 64488b042500000000 mov rax, qword ptr fs:[0]
013296F6 48833dd2050c0900 cmp qword ptr [rip + 0x90c05d2], 0
013296FE 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01329706 7405 je 0x132970d
01329708 e8f368cdfe call 0
0132970D 64488b042500000000 mov rax, qword ptr fs:[0]
01329716 488d1de3d2d00a lea rbx, [rip + 0xad0d2e3]
0132971D 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01329724 4101c6 add r14d, eax
01329727 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132972C 48833da4050c0900 cmp qword ptr [rip + 0x90c05a4], 0
01329734 7405 je 0x132973b
01329736 e8c568cdfe call 0
0132973B 64488b042500000000 mov rax, qword ptr fs:[0]
01329744 48833d84050c0900 cmp qword ptr [rip + 0x90c0584], 0
0132974C 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01329754 7405 je 0x132975b
01329756 e8a568cdfe call 0
0132975B 64488b042500000000 mov rax, qword ptr fs:[0]
01329764 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132976B 4101c6 add r14d, eax
0132976E 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01329774 48833d5c050c0900 cmp qword ptr [rip + 0x90c055c], 0
0132977C 7405 je 0x1329783
0132977E e87d68cdfe call 0
01329783 64488b042500000000 mov rax, qword ptr fs:[0]
0132978C 48833d3c050c0900 cmp qword ptr [rip + 0x90c053c], 0
01329794 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132979C 7405 je 0x13297a3
0132979E e85d68cdfe call 0
013297A3 64488b042500000000 mov rax, qword ptr fs:[0]
013297AC c5fa101424 vmovss xmm2, dword ptr [rsp]
013297B1 48be0000000000010000 movabs rsi, 0x10000000000
013297BB 48bf1000000010000000 movabs rdi, 0x1000000010
013297C5 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013297CC 4101c6 add r14d, eax
013297CF 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
013297D5 e91b84ffff jmp 0x1321bf5
013297DA e82168cdfe call 0
013297DF 64488b042500000000 mov rax, qword ptr fs:[0]
013297E8 48bf1000000010000000 movabs rdi, 0x1000000010
013297F2 48be0000000000010000 movabs rsi, 0x10000000000
013297FC 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01329804 0f843784ffff je 0x1321c41
0132980A e8f167cdfe call 0
0132980F 64488b042500000000 mov rax, qword ptr fs:[0]
01329818 48bf1000000010000000 movabs rdi, 0x1000000010
01329822 48be0000000000010000 movabs rsi, 0x10000000000
0132982C 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01329833 e90584ffff jmp 0x1321c3d
01329838 e8c367cdfe call 0
0132983D 64488b042500000000 mov rax, qword ptr fs:[0]
01329846 48bf1000000010000000 movabs rdi, 0x1000000010
01329850 48be0000000000010000 movabs rsi, 0x10000000000
0132985A 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01329862 0f840084ffff je 0x1321c68
01329868 e89367cdfe call 0
0132986D 64488b042500000000 mov rax, qword ptr fs:[0]
01329876 48bf1000000010000000 movabs rdi, 0x1000000010
01329880 48be0000000000010000 movabs rsi, 0x10000000000
0132988A 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01329891 48097020 or qword ptr [rax + 0x20], rsi
01329895 e9ce83ffff jmp 0x1321c68
0132989A e86167cdfe call 0
0132989F 48bf1000000010000000 movabs rdi, 0x1000000010
013298A9 48be0000000000010000 movabs rsi, 0x10000000000
013298B3 e9be83ffff jmp 0x1321c76
013298B8 48833d18040c0900 cmp qword ptr [rip + 0x90c0418], 0
013298C0 7405 je 0x13298c7
013298C2 e83967cdfe call 0
013298C7 64488b042500000000 mov rax, qword ptr fs:[0]
013298D0 48833df8030c0900 cmp qword ptr [rip + 0x90c03f8], 0
013298D8 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
013298E0 7405 je 0x13298e7
013298E2 e81967cdfe call 0
013298E7 64488b042500000000 mov rax, qword ptr fs:[0]
013298F0 488d1d09d1d00a lea rbx, [rip + 0xad0d109]
013298F7 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013298FE 4101c6 add r14d, eax
01329901 42800cb310 or byte ptr [rbx + r14*4], 0x10
01329906 48833dca030c0900 cmp qword ptr [rip + 0x90c03ca], 0
0132990E 7405 je 0x1329915
01329910 e8eb66cdfe call 0
01329915 64488b042500000000 mov rax, qword ptr fs:[0]
0132991E 48833daa030c0900 cmp qword ptr [rip + 0x90c03aa], 0
01329926 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132992E 7405 je 0x1329935
01329930 e8cb66cdfe call 0
01329935 64488b042500000000 mov rax, qword ptr fs:[0]
0132993E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01329945 4101c6 add r14d, eax
01329948 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132994E 48833d82030c0900 cmp qword ptr [rip + 0x90c0382], 0
01329956 7405 je 0x132995d
01329958 e8a366cdfe call 0
0132995D 64488b042500000000 mov rax, qword ptr fs:[0]
01329966 48833d62030c0900 cmp qword ptr [rip + 0x90c0362], 0
0132996E 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01329976 7405 je 0x132997d
01329978 e88366cdfe call 0
0132997D 64488b042500000000 mov rax, qword ptr fs:[0]
01329986 48be0000000000010000 movabs rsi, 0x10000000000
01329990 48bf1000000010000000 movabs rdi, 0x1000000010
0132999A 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013299A1 4101c6 add r14d, eax
013299A4 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
013299AA e91483ffff jmp 0x1321cc3
013299AF e84c66cdfe call 0
013299B4 64488b042500000000 mov rax, qword ptr fs:[0]
013299BD 48bf1000000010000000 movabs rdi, 0x1000000010
013299C7 48be0000000000010000 movabs rsi, 0x10000000000
013299D1 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
013299D9 0f843883ffff je 0x1321d17
013299DF e81c66cdfe call 0
013299E4 64488b042500000000 mov rax, qword ptr fs:[0]
013299ED 48bf1000000010000000 movabs rdi, 0x1000000010
013299F7 48be0000000000010000 movabs rsi, 0x10000000000
01329A01 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01329A08 e90683ffff jmp 0x1321d13
01329A0D e8ee65cdfe call 0
01329A12 64488b042500000000 mov rax, qword ptr fs:[0]
01329A1B 48bf1000000010000000 movabs rdi, 0x1000000010
01329A25 48be0000000000010000 movabs rsi, 0x10000000000
01329A2F 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01329A37 0f840183ffff je 0x1321d3e
01329A3D e8be65cdfe call 0
01329A42 64488b042500000000 mov rax, qword ptr fs:[0]
01329A4B 48bf1000000010000000 movabs rdi, 0x1000000010
01329A55 48be0000000000010000 movabs rsi, 0x10000000000
01329A5F 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01329A66 48097020 or qword ptr [rax + 0x20], rsi
01329A6A e9cf82ffff jmp 0x1321d3e
01329A6F e88c65cdfe call 0
01329A74 48bf1000000010000000 movabs rdi, 0x1000000010
01329A7E 48be0000000000010000 movabs rsi, 0x10000000000
01329A88 e9bf82ffff jmp 0x1321d4c
01329A8D 48833d43020c0900 cmp qword ptr [rip + 0x90c0243], 0
01329A95 7405 je 0x1329a9c
01329A97 e86465cdfe call 0
01329A9C 64488b042500000000 mov rax, qword ptr fs:[0]
01329AA5 48833d23020c0900 cmp qword ptr [rip + 0x90c0223], 0
01329AAD 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01329AB5 7405 je 0x1329abc
01329AB7 e84465cdfe call 0
01329ABC 64488b042500000000 mov rax, qword ptr fs:[0]
01329AC5 488d1d34cfd00a lea rbx, [rip + 0xad0cf34]
01329ACC 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01329AD3 4101c6 add r14d, eax
01329AD6 42800cb310 or byte ptr [rbx + r14*4], 0x10
01329ADB 48833df5010c0900 cmp qword ptr [rip + 0x90c01f5], 0
01329AE3 7405 je 0x1329aea
01329AE5 e81665cdfe call 0
01329AEA 64488b042500000000 mov rax, qword ptr fs:[0]
01329AF3 48833dd5010c0900 cmp qword ptr [rip + 0x90c01d5], 0
01329AFB 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01329B03 7405 je 0x1329b0a
01329B05 e8f664cdfe call 0
01329B0A 64488b042500000000 mov rax, qword ptr fs:[0]
01329B13 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01329B1A 4101c6 add r14d, eax
01329B1D 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01329B23 48833dad010c0900 cmp qword ptr [rip + 0x90c01ad], 0
01329B2B 7405 je 0x1329b32
01329B2D e8ce64cdfe call 0
01329B32 64488b042500000000 mov rax, qword ptr fs:[0]
01329B3B 48833d8d010c0900 cmp qword ptr [rip + 0x90c018d], 0
01329B43 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01329B4B 7405 je 0x1329b52
01329B4D e8ae64cdfe call 0
01329B52 64488b042500000000 mov rax, qword ptr fs:[0]
01329B5B 48be0000000000010000 movabs rsi, 0x10000000000
01329B65 48bf1000000010000000 movabs rdi, 0x1000000010
01329B6F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01329B76 4101c6 add r14d, eax
01329B79 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
01329B7F e91582ffff jmp 0x1321d99
01329B84 c5fa111424 vmovss dword ptr [rsp], xmm2
01329B89 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
01329B8F c5fa11642460 vmovss dword ptr [rsp + 0x60], xmm4
01329B95 e86664cdfe call 0
01329B9A 64488b042500000000 mov rax, qword ptr fs:[0]
01329BA3 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
01329BA9 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
01329BAF c5fa101424 vmovss xmm2, dword ptr [rsp]
01329BB4 48bf1000000010000000 movabs rdi, 0x1000000010
01329BBE 48be0000000000010000 movabs rsi, 0x10000000000
01329BC8 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01329BD0 0f843382ffff je 0x1321e09
01329BD6 e82564cdfe call 0
01329BDB 64488b042500000000 mov rax, qword ptr fs:[0]
01329BE4 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
01329BEA c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
01329BF0 c5fa101424 vmovss xmm2, dword ptr [rsp]
01329BF5 48bf1000000010000000 movabs rdi, 0x1000000010
01329BFF 48be0000000000010000 movabs rsi, 0x10000000000
01329C09 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01329C10 e9f081ffff jmp 0x1321e05
01329C15 c5fa111424 vmovss dword ptr [rsp], xmm2
01329C1A c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
01329C20 c5fa11642460 vmovss dword ptr [rsp + 0x60], xmm4
01329C26 e8d563cdfe call 0
01329C2B 64488b042500000000 mov rax, qword ptr fs:[0]
01329C34 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
01329C3A c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
01329C40 c5fa101424 vmovss xmm2, dword ptr [rsp]
01329C45 48bf1000000010000000 movabs rdi, 0x1000000010
01329C4F 48be0000000000010000 movabs rsi, 0x10000000000
01329C59 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01329C61 0f84c981ffff je 0x1321e30
01329C67 e89463cdfe call 0
01329C6C 64488b042500000000 mov rax, qword ptr fs:[0]
01329C75 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
01329C7B c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
01329C81 c5fa101424 vmovss xmm2, dword ptr [rsp]
01329C86 48bf1000000010000000 movabs rdi, 0x1000000010
01329C90 48be0000000000010000 movabs rsi, 0x10000000000
01329C9A 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01329CA1 48097020 or qword ptr [rax + 0x20], rsi
01329CA5 e98681ffff jmp 0x1321e30
01329CAA c5fa111424 vmovss dword ptr [rsp], xmm2
01329CAF c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
01329CB5 c5fa11642460 vmovss dword ptr [rsp + 0x60], xmm4
01329CBB e84063cdfe call 0
01329CC0 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
01329CC6 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
01329CCC c5fa101424 vmovss xmm2, dword ptr [rsp]
01329CD1 48bf1000000010000000 movabs rdi, 0x1000000010
01329CDB 48be0000000000010000 movabs rsi, 0x10000000000
01329CE5 e95481ffff jmp 0x1321e3e
01329CEA 48833de6ff0b0900 cmp qword ptr [rip + 0x90bffe6], 0
01329CF2 c5fa11642460 vmovss dword ptr [rsp + 0x60], xmm4
01329CF8 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
01329CFE c5fa111424 vmovss dword ptr [rsp], xmm2
01329D03 7405 je 0x1329d0a
01329D05 e8f662cdfe call 0
01329D0A 64488b042500000000 mov rax, qword ptr fs:[0]
01329D13 48833db5ff0b0900 cmp qword ptr [rip + 0x90bffb5], 0
01329D1B 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01329D23 7405 je 0x1329d2a
01329D25 e8d662cdfe call 0
01329D2A 64488b042500000000 mov rax, qword ptr fs:[0]
01329D33 488d1dc6ccd00a lea rbx, [rip + 0xad0ccc6]
01329D3A 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01329D41 4101c6 add r14d, eax
01329D44 42800cb310 or byte ptr [rbx + r14*4], 0x10
01329D49 48833d87ff0b0900 cmp qword ptr [rip + 0x90bff87], 0
01329D51 7405 je 0x1329d58
01329D53 e8a862cdfe call 0
01329D58 64488b042500000000 mov rax, qword ptr fs:[0]
01329D61 48833d67ff0b0900 cmp qword ptr [rip + 0x90bff67], 0
01329D69 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01329D71 7405 je 0x1329d78
01329D73 e88862cdfe call 0
01329D78 64488b042500000000 mov rax, qword ptr fs:[0]
01329D81 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01329D88 4101c6 add r14d, eax
01329D8B 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01329D91 48833d3fff0b0900 cmp qword ptr [rip + 0x90bff3f], 0
01329D99 7405 je 0x1329da0
01329D9B e86062cdfe call 0
01329DA0 64488b042500000000 mov rax, qword ptr fs:[0]
01329DA9 48833d1fff0b0900 cmp qword ptr [rip + 0x90bff1f], 0
01329DB1 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01329DB9 7405 je 0x1329dc0
01329DBB e84062cdfe call 0
01329DC0 64488b042500000000 mov rax, qword ptr fs:[0]
01329DC9 c5fa101424 vmovss xmm2, dword ptr [rsp]
01329DCE c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
01329DD4 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
01329DDA 48be0000000000010000 movabs rsi, 0x10000000000
01329DE4 48bf1000000010000000 movabs rdi, 0x1000000010
01329DEE 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01329DF5 4101c6 add r14d, eax
01329DF8 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
01329DFE e98880ffff jmp 0x1321e8b
01329E03 c5fa111424 vmovss dword ptr [rsp], xmm2
01329E08 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
01329E0E e8ed61cdfe call 0
01329E13 64488b042500000000 mov rax, qword ptr fs:[0]
01329E1C c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
01329E22 c5fa101424 vmovss xmm2, dword ptr [rsp]
01329E27 48bf1000000010000000 movabs rdi, 0x1000000010
01329E31 48be0000000000010000 movabs rsi, 0x10000000000
01329E3B 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01329E43 0f849280ffff je 0x1321edb
01329E49 e8b261cdfe call 0
01329E4E 64488b042500000000 mov rax, qword ptr fs:[0]
01329E57 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
01329E5D c5fa101424 vmovss xmm2, dword ptr [rsp]
01329E62 48bf1000000010000000 movabs rdi, 0x1000000010
01329E6C 48be0000000000010000 movabs rsi, 0x10000000000
01329E76 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01329E7D e95580ffff jmp 0x1321ed7
01329E82 c5fa111424 vmovss dword ptr [rsp], xmm2
01329E87 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
01329E8D e86e61cdfe call 0
01329E92 64488b042500000000 mov rax, qword ptr fs:[0]
01329E9B c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
01329EA1 c5fa101424 vmovss xmm2, dword ptr [rsp]
01329EA6 48bf1000000010000000 movabs rdi, 0x1000000010
01329EB0 48be0000000000010000 movabs rsi, 0x10000000000
01329EBA 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01329EC2 0f843a80ffff je 0x1321f02
01329EC8 e83361cdfe call 0
01329ECD 64488b042500000000 mov rax, qword ptr fs:[0]
01329ED6 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
01329EDC c5fa101424 vmovss xmm2, dword ptr [rsp]
01329EE1 48bf1000000010000000 movabs rdi, 0x1000000010
01329EEB 48be0000000000010000 movabs rsi, 0x10000000000
01329EF5 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01329EFC 48097020 or qword ptr [rax + 0x20], rsi
01329F00 e9fd7fffff jmp 0x1321f02
01329F05 c5fa111424 vmovss dword ptr [rsp], xmm2
01329F0A c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
01329F10 e8eb60cdfe call 0
01329F15 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
01329F1B c5fa101424 vmovss xmm2, dword ptr [rsp]
01329F20 48bf1000000010000000 movabs rdi, 0x1000000010
01329F2A 48be0000000000010000 movabs rsi, 0x10000000000
01329F34 e9d77fffff jmp 0x1321f10
01329F39 48833d97fd0b0900 cmp qword ptr [rip + 0x90bfd97], 0
01329F41 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
01329F47 c5fa111424 vmovss dword ptr [rsp], xmm2
01329F4C 7405 je 0x1329f53
01329F4E e8ad60cdfe call 0
01329F53 64488b042500000000 mov rax, qword ptr fs:[0]
01329F5C 48833d6cfd0b0900 cmp qword ptr [rip + 0x90bfd6c], 0
01329F64 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01329F6C 7405 je 0x1329f73
01329F6E e88d60cdfe call 0
01329F73 64488b042500000000 mov rax, qword ptr fs:[0]
01329F7C 488d1d7dcad00a lea rbx, [rip + 0xad0ca7d]
01329F83 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01329F8A 4101c6 add r14d, eax
01329F8D 42800cb310 or byte ptr [rbx + r14*4], 0x10
01329F92 48833d3efd0b0900 cmp qword ptr [rip + 0x90bfd3e], 0
01329F9A 7405 je 0x1329fa1
01329F9C e85f60cdfe call 0
01329FA1 64488b042500000000 mov rax, qword ptr fs:[0]
01329FAA 48833d1efd0b0900 cmp qword ptr [rip + 0x90bfd1e], 0
01329FB2 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01329FBA 7405 je 0x1329fc1
01329FBC e83f60cdfe call 0
01329FC1 64488b042500000000 mov rax, qword ptr fs:[0]
01329FCA 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01329FD1 4101c6 add r14d, eax
01329FD4 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01329FDA 48833df6fc0b0900 cmp qword ptr [rip + 0x90bfcf6], 0
01329FE2 7405 je 0x1329fe9
01329FE4 e81760cdfe call 0
01329FE9 64488b042500000000 mov rax, qword ptr fs:[0]
01329FF2 48833dd6fc0b0900 cmp qword ptr [rip + 0x90bfcd6], 0
01329FFA 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132A002 7405 je 0x132a009
0132A004 e8f75fcdfe call 0
0132A009 64488b042500000000 mov rax, qword ptr fs:[0]
0132A012 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A017 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132A01D 48be0000000000010000 movabs rsi, 0x10000000000
0132A027 48bf1000000010000000 movabs rdi, 0x1000000010
0132A031 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132A038 4101c6 add r14d, eax
0132A03B 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132A041 e9177fffff jmp 0x1321f5d
0132A046 c5fa111424 vmovss dword ptr [rsp], xmm2
0132A04B e8b05fcdfe call 0
0132A050 64488b042500000000 mov rax, qword ptr fs:[0]
0132A059 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A05E 48bf1000000010000000 movabs rdi, 0x1000000010
0132A068 48be0000000000010000 movabs rsi, 0x10000000000
0132A072 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132A07A 0f84297fffff je 0x1321fa9
0132A080 e87b5fcdfe call 0
0132A085 64488b042500000000 mov rax, qword ptr fs:[0]
0132A08E c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A093 48bf1000000010000000 movabs rdi, 0x1000000010
0132A09D 48be0000000000010000 movabs rsi, 0x10000000000
0132A0A7 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132A0AE e9f27effff jmp 0x1321fa5
0132A0B3 c5fa111424 vmovss dword ptr [rsp], xmm2
0132A0B8 e8435fcdfe call 0
0132A0BD 64488b042500000000 mov rax, qword ptr fs:[0]
0132A0C6 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A0CB 48bf1000000010000000 movabs rdi, 0x1000000010
0132A0D5 48be0000000000010000 movabs rsi, 0x10000000000
0132A0DF 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132A0E7 0f84e37effff je 0x1321fd0
0132A0ED e80e5fcdfe call 0
0132A0F2 64488b042500000000 mov rax, qword ptr fs:[0]
0132A0FB c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A100 48bf1000000010000000 movabs rdi, 0x1000000010
0132A10A 48be0000000000010000 movabs rsi, 0x10000000000
0132A114 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132A11B 48097020 or qword ptr [rax + 0x20], rsi
0132A11F e9ac7effff jmp 0x1321fd0
0132A124 c5fa111424 vmovss dword ptr [rsp], xmm2
0132A129 e8d25ecdfe call 0
0132A12E c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A133 48bf1000000010000000 movabs rdi, 0x1000000010
0132A13D 48be0000000000010000 movabs rsi, 0x10000000000
0132A147 e9927effff jmp 0x1321fde
0132A14C 48833d84fb0b0900 cmp qword ptr [rip + 0x90bfb84], 0
0132A154 c5fa111424 vmovss dword ptr [rsp], xmm2
0132A159 7405 je 0x132a160
0132A15B e8a05ecdfe call 0
0132A160 64488b042500000000 mov rax, qword ptr fs:[0]
0132A169 48833d5ffb0b0900 cmp qword ptr [rip + 0x90bfb5f], 0
0132A171 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132A179 7405 je 0x132a180
0132A17B e8805ecdfe call 0
0132A180 64488b042500000000 mov rax, qword ptr fs:[0]
0132A189 488d1d70c8d00a lea rbx, [rip + 0xad0c870]
0132A190 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132A197 4101c6 add r14d, eax
0132A19A 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132A19F 48833d31fb0b0900 cmp qword ptr [rip + 0x90bfb31], 0
0132A1A7 7405 je 0x132a1ae
0132A1A9 e8525ecdfe call 0
0132A1AE 64488b042500000000 mov rax, qword ptr fs:[0]
0132A1B7 48833d11fb0b0900 cmp qword ptr [rip + 0x90bfb11], 0
0132A1BF 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132A1C7 7405 je 0x132a1ce
0132A1C9 e8325ecdfe call 0
0132A1CE 64488b042500000000 mov rax, qword ptr fs:[0]
0132A1D7 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132A1DE 4101c6 add r14d, eax
0132A1E1 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132A1E7 48833de9fa0b0900 cmp qword ptr [rip + 0x90bfae9], 0
0132A1EF 7405 je 0x132a1f6
0132A1F1 e80a5ecdfe call 0
0132A1F6 64488b042500000000 mov rax, qword ptr fs:[0]
0132A1FF 48833dc9fa0b0900 cmp qword ptr [rip + 0x90bfac9], 0
0132A207 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132A20F 7405 je 0x132a216
0132A211 e8ea5dcdfe call 0
0132A216 64488b042500000000 mov rax, qword ptr fs:[0]
0132A21F c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A224 48be0000000000010000 movabs rsi, 0x10000000000
0132A22E 48bf1000000010000000 movabs rdi, 0x1000000010
0132A238 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132A23F 4101c6 add r14d, eax
0132A242 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132A248 e9de7dffff jmp 0x132202b
0132A24D c5fa111424 vmovss dword ptr [rsp], xmm2
0132A252 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132A258 e8a35dcdfe call 0
0132A25D 64488b042500000000 mov rax, qword ptr fs:[0]
0132A266 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132A26C c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A271 48bf1000000010000000 movabs rdi, 0x1000000010
0132A27B 48be0000000000010000 movabs rsi, 0x10000000000
0132A285 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132A28D 0f84f47dffff je 0x1322087
0132A293 e8685dcdfe call 0
0132A298 64488b042500000000 mov rax, qword ptr fs:[0]
0132A2A1 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132A2A7 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A2AC 48bf1000000010000000 movabs rdi, 0x1000000010
0132A2B6 48be0000000000010000 movabs rsi, 0x10000000000
0132A2C0 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132A2C7 e9b77dffff jmp 0x1322083
0132A2CC c5fa111424 vmovss dword ptr [rsp], xmm2
0132A2D1 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132A2D7 e8245dcdfe call 0
0132A2DC 64488b042500000000 mov rax, qword ptr fs:[0]
0132A2E5 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132A2EB c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A2F0 48bf1000000010000000 movabs rdi, 0x1000000010
0132A2FA 48be0000000000010000 movabs rsi, 0x10000000000
0132A304 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132A30C 0f849c7dffff je 0x13220ae
0132A312 e8e95ccdfe call 0
0132A317 64488b042500000000 mov rax, qword ptr fs:[0]
0132A320 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132A326 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A32B 48bf1000000010000000 movabs rdi, 0x1000000010
0132A335 48be0000000000010000 movabs rsi, 0x10000000000
0132A33F 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132A346 48097020 or qword ptr [rax + 0x20], rsi
0132A34A e95f7dffff jmp 0x13220ae
0132A34F c5fa111424 vmovss dword ptr [rsp], xmm2
0132A354 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132A35A e8a15ccdfe call 0
0132A35F c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132A365 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A36A 48bf1000000010000000 movabs rdi, 0x1000000010
0132A374 48be0000000000010000 movabs rsi, 0x10000000000
0132A37E e9397dffff jmp 0x13220bc
0132A383 48833d4df90b0900 cmp qword ptr [rip + 0x90bf94d], 0
0132A38B c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132A391 c5fa111424 vmovss dword ptr [rsp], xmm2
0132A396 7405 je 0x132a39d
0132A398 e8635ccdfe call 0
0132A39D 64488b042500000000 mov rax, qword ptr fs:[0]
0132A3A6 48833d22f90b0900 cmp qword ptr [rip + 0x90bf922], 0
0132A3AE 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132A3B6 7405 je 0x132a3bd
0132A3B8 e8435ccdfe call 0
0132A3BD 64488b042500000000 mov rax, qword ptr fs:[0]
0132A3C6 488d1d33c6d00a lea rbx, [rip + 0xad0c633]
0132A3CD 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132A3D4 4101c6 add r14d, eax
0132A3D7 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132A3DC 48833df4f80b0900 cmp qword ptr [rip + 0x90bf8f4], 0
0132A3E4 7405 je 0x132a3eb
0132A3E6 e8155ccdfe call 0
0132A3EB 64488b042500000000 mov rax, qword ptr fs:[0]
0132A3F4 48833dd4f80b0900 cmp qword ptr [rip + 0x90bf8d4], 0
0132A3FC 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132A404 7405 je 0x132a40b
0132A406 e8f55bcdfe call 0
0132A40B 64488b042500000000 mov rax, qword ptr fs:[0]
0132A414 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132A41B 4101c6 add r14d, eax
0132A41E 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132A424 48833dacf80b0900 cmp qword ptr [rip + 0x90bf8ac], 0
0132A42C 7405 je 0x132a433
0132A42E e8cd5bcdfe call 0
0132A433 64488b042500000000 mov rax, qword ptr fs:[0]
0132A43C 48833d8cf80b0900 cmp qword ptr [rip + 0x90bf88c], 0
0132A444 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132A44C 7405 je 0x132a453
0132A44E e8ad5bcdfe call 0
0132A453 64488b042500000000 mov rax, qword ptr fs:[0]
0132A45C c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A461 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132A467 48be0000000000010000 movabs rsi, 0x10000000000
0132A471 48bf1000000010000000 movabs rdi, 0x1000000010
0132A47B 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132A482 4101c6 add r14d, eax
0132A485 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132A48B e9797cffff jmp 0x1322109
0132A490 c5fa111424 vmovss dword ptr [rsp], xmm2
0132A495 e8665bcdfe call 0
0132A49A 64488b042500000000 mov rax, qword ptr fs:[0]
0132A4A3 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A4A8 48bf1000000010000000 movabs rdi, 0x1000000010
0132A4B2 48be0000000000010000 movabs rsi, 0x10000000000
0132A4BC 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132A4C4 0f848b7cffff je 0x1322155
0132A4CA e8315bcdfe call 0
0132A4CF 64488b042500000000 mov rax, qword ptr fs:[0]
0132A4D8 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A4DD 48bf1000000010000000 movabs rdi, 0x1000000010
0132A4E7 48be0000000000010000 movabs rsi, 0x10000000000
0132A4F1 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132A4F8 e9547cffff jmp 0x1322151
0132A4FD c5fa111424 vmovss dword ptr [rsp], xmm2
0132A502 e8f95acdfe call 0
0132A507 64488b042500000000 mov rax, qword ptr fs:[0]
0132A510 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A515 48bf1000000010000000 movabs rdi, 0x1000000010
0132A51F 48be0000000000010000 movabs rsi, 0x10000000000
0132A529 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132A531 0f84457cffff je 0x132217c
0132A537 e8c45acdfe call 0
0132A53C 64488b042500000000 mov rax, qword ptr fs:[0]
0132A545 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A54A 48bf1000000010000000 movabs rdi, 0x1000000010
0132A554 48be0000000000010000 movabs rsi, 0x10000000000
0132A55E 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132A565 48097020 or qword ptr [rax + 0x20], rsi
0132A569 e90e7cffff jmp 0x132217c
0132A56E c5fa111424 vmovss dword ptr [rsp], xmm2
0132A573 e8885acdfe call 0
0132A578 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A57D 48bf1000000010000000 movabs rdi, 0x1000000010
0132A587 48be0000000000010000 movabs rsi, 0x10000000000
0132A591 e9f47bffff jmp 0x132218a
0132A596 48833d3af70b0900 cmp qword ptr [rip + 0x90bf73a], 0
0132A59E c5fa111424 vmovss dword ptr [rsp], xmm2
0132A5A3 7405 je 0x132a5aa
0132A5A5 e8565acdfe call 0
0132A5AA 64488b042500000000 mov rax, qword ptr fs:[0]
0132A5B3 48833d15f70b0900 cmp qword ptr [rip + 0x90bf715], 0
0132A5BB 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132A5C3 7405 je 0x132a5ca
0132A5C5 e8365acdfe call 0
0132A5CA 64488b042500000000 mov rax, qword ptr fs:[0]
0132A5D3 488d1d26c4d00a lea rbx, [rip + 0xad0c426]
0132A5DA 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132A5E1 4101c6 add r14d, eax
0132A5E4 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132A5E9 48833de7f60b0900 cmp qword ptr [rip + 0x90bf6e7], 0
0132A5F1 7405 je 0x132a5f8
0132A5F3 e8085acdfe call 0
0132A5F8 64488b042500000000 mov rax, qword ptr fs:[0]
0132A601 48833dc7f60b0900 cmp qword ptr [rip + 0x90bf6c7], 0
0132A609 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132A611 7405 je 0x132a618
0132A613 e8e859cdfe call 0
0132A618 64488b042500000000 mov rax, qword ptr fs:[0]
0132A621 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132A628 4101c6 add r14d, eax
0132A62B 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132A631 48833d9ff60b0900 cmp qword ptr [rip + 0x90bf69f], 0
0132A639 7405 je 0x132a640
0132A63B e8c059cdfe call 0
0132A640 64488b042500000000 mov rax, qword ptr fs:[0]
0132A649 48833d7ff60b0900 cmp qword ptr [rip + 0x90bf67f], 0
0132A651 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132A659 7405 je 0x132a660
0132A65B e8a059cdfe call 0
0132A660 64488b042500000000 mov rax, qword ptr fs:[0]
0132A669 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A66E 48be0000000000010000 movabs rsi, 0x10000000000
0132A678 48bf1000000010000000 movabs rdi, 0x1000000010
0132A682 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132A689 4101c6 add r14d, eax
0132A68C 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132A692 e9407bffff jmp 0x13221d7
0132A697 c5fa111424 vmovss dword ptr [rsp], xmm2
0132A69C c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132A6A2 e85959cdfe call 0
0132A6A7 64488b042500000000 mov rax, qword ptr fs:[0]
0132A6B0 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132A6B6 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A6BB 48bf1000000010000000 movabs rdi, 0x1000000010
0132A6C5 48be0000000000010000 movabs rsi, 0x10000000000
0132A6CF 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132A6D7 0f84567bffff je 0x1322233
0132A6DD e81e59cdfe call 0
0132A6E2 64488b042500000000 mov rax, qword ptr fs:[0]
0132A6EB c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132A6F1 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A6F6 48bf1000000010000000 movabs rdi, 0x1000000010
0132A700 48be0000000000010000 movabs rsi, 0x10000000000
0132A70A 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132A711 e9197bffff jmp 0x132222f
0132A716 c5fa111424 vmovss dword ptr [rsp], xmm2
0132A71B c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132A721 e8da58cdfe call 0
0132A726 64488b042500000000 mov rax, qword ptr fs:[0]
0132A72F c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132A735 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A73A 48bf1000000010000000 movabs rdi, 0x1000000010
0132A744 48be0000000000010000 movabs rsi, 0x10000000000
0132A74E 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132A756 0f84fe7affff je 0x132225a
0132A75C e89f58cdfe call 0
0132A761 64488b042500000000 mov rax, qword ptr fs:[0]
0132A76A c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132A770 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A775 48bf1000000010000000 movabs rdi, 0x1000000010
0132A77F 48be0000000000010000 movabs rsi, 0x10000000000
0132A789 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132A790 48097020 or qword ptr [rax + 0x20], rsi
0132A794 e9c17affff jmp 0x132225a
0132A799 c5fa111424 vmovss dword ptr [rsp], xmm2
0132A79E c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132A7A4 e85758cdfe call 0
0132A7A9 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132A7AF c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A7B4 48bf1000000010000000 movabs rdi, 0x1000000010
0132A7BE 48be0000000000010000 movabs rsi, 0x10000000000
0132A7C8 e99b7affff jmp 0x1322268
0132A7CD 48833d03f50b0900 cmp qword ptr [rip + 0x90bf503], 0
0132A7D5 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132A7DB c5fa111424 vmovss dword ptr [rsp], xmm2
0132A7E0 7405 je 0x132a7e7
0132A7E2 e81958cdfe call 0
0132A7E7 64488b042500000000 mov rax, qword ptr fs:[0]
0132A7F0 48833dd8f40b0900 cmp qword ptr [rip + 0x90bf4d8], 0
0132A7F8 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132A800 7405 je 0x132a807
0132A802 e8f957cdfe call 0
0132A807 64488b042500000000 mov rax, qword ptr fs:[0]
0132A810 488d1de9c1d00a lea rbx, [rip + 0xad0c1e9]
0132A817 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132A81E 4101c6 add r14d, eax
0132A821 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132A826 48833daaf40b0900 cmp qword ptr [rip + 0x90bf4aa], 0
0132A82E 7405 je 0x132a835
0132A830 e8cb57cdfe call 0
0132A835 64488b042500000000 mov rax, qword ptr fs:[0]
0132A83E 48833d8af40b0900 cmp qword ptr [rip + 0x90bf48a], 0
0132A846 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132A84E 7405 je 0x132a855
0132A850 e8ab57cdfe call 0
0132A855 64488b042500000000 mov rax, qword ptr fs:[0]
0132A85E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132A865 4101c6 add r14d, eax
0132A868 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132A86E 48833d62f40b0900 cmp qword ptr [rip + 0x90bf462], 0
0132A876 7405 je 0x132a87d
0132A878 e88357cdfe call 0
0132A87D 64488b042500000000 mov rax, qword ptr fs:[0]
0132A886 48833d42f40b0900 cmp qword ptr [rip + 0x90bf442], 0
0132A88E 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132A896 7405 je 0x132a89d
0132A898 e86357cdfe call 0
0132A89D 64488b042500000000 mov rax, qword ptr fs:[0]
0132A8A6 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A8AB c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132A8B1 48be0000000000010000 movabs rsi, 0x10000000000
0132A8BB 48bf1000000010000000 movabs rdi, 0x1000000010
0132A8C5 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132A8CC 4101c6 add r14d, eax
0132A8CF 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132A8D5 e9db79ffff jmp 0x13222b5
0132A8DA c5fa111424 vmovss dword ptr [rsp], xmm2
0132A8DF e81c57cdfe call 0
0132A8E4 64488b042500000000 mov rax, qword ptr fs:[0]
0132A8ED c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A8F2 48bf1000000010000000 movabs rdi, 0x1000000010
0132A8FC 48be0000000000010000 movabs rsi, 0x10000000000
0132A906 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132A90E 0f84ed79ffff je 0x1322301
0132A914 e8e756cdfe call 0
0132A919 64488b042500000000 mov rax, qword ptr fs:[0]
0132A922 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A927 48bf1000000010000000 movabs rdi, 0x1000000010
0132A931 48be0000000000010000 movabs rsi, 0x10000000000
0132A93B 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132A942 e9b679ffff jmp 0x13222fd
0132A947 c5fa111424 vmovss dword ptr [rsp], xmm2
0132A94C e8af56cdfe call 0
0132A951 64488b042500000000 mov rax, qword ptr fs:[0]
0132A95A c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A95F 48bf1000000010000000 movabs rdi, 0x1000000010
0132A969 48be0000000000010000 movabs rsi, 0x10000000000
0132A973 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132A97B 0f84a779ffff je 0x1322328
0132A981 e87a56cdfe call 0
0132A986 64488b042500000000 mov rax, qword ptr fs:[0]
0132A98F c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A994 48bf1000000010000000 movabs rdi, 0x1000000010
0132A99E 48be0000000000010000 movabs rsi, 0x10000000000
0132A9A8 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132A9AF 48097020 or qword ptr [rax + 0x20], rsi
0132A9B3 e97079ffff jmp 0x1322328
0132A9B8 c5fa111424 vmovss dword ptr [rsp], xmm2
0132A9BD e83e56cdfe call 0
0132A9C2 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132A9C7 48bf1000000010000000 movabs rdi, 0x1000000010
0132A9D1 48be0000000000010000 movabs rsi, 0x10000000000
0132A9DB e95679ffff jmp 0x1322336
0132A9E0 48833df0f20b0900 cmp qword ptr [rip + 0x90bf2f0], 0
0132A9E8 c5fa111424 vmovss dword ptr [rsp], xmm2
0132A9ED 7405 je 0x132a9f4
0132A9EF e80c56cdfe call 0
0132A9F4 64488b042500000000 mov rax, qword ptr fs:[0]
0132A9FD 48833dcbf20b0900 cmp qword ptr [rip + 0x90bf2cb], 0
0132AA05 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132AA0D 7405 je 0x132aa14
0132AA0F e8ec55cdfe call 0
0132AA14 64488b042500000000 mov rax, qword ptr fs:[0]
0132AA1D 488d1ddcbfd00a lea rbx, [rip + 0xad0bfdc]
0132AA24 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132AA2B 4101c6 add r14d, eax
0132AA2E 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132AA33 48833d9df20b0900 cmp qword ptr [rip + 0x90bf29d], 0
0132AA3B 7405 je 0x132aa42
0132AA3D e8be55cdfe call 0
0132AA42 64488b042500000000 mov rax, qword ptr fs:[0]
0132AA4B 48833d7df20b0900 cmp qword ptr [rip + 0x90bf27d], 0
0132AA53 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132AA5B 7405 je 0x132aa62
0132AA5D e89e55cdfe call 0
0132AA62 64488b042500000000 mov rax, qword ptr fs:[0]
0132AA6B 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132AA72 4101c6 add r14d, eax
0132AA75 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132AA7B 48833d55f20b0900 cmp qword ptr [rip + 0x90bf255], 0
0132AA83 7405 je 0x132aa8a
0132AA85 e87655cdfe call 0
0132AA8A 64488b042500000000 mov rax, qword ptr fs:[0]
0132AA93 48833d35f20b0900 cmp qword ptr [rip + 0x90bf235], 0
0132AA9B 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132AAA3 7405 je 0x132aaaa
0132AAA5 e85655cdfe call 0
0132AAAA 64488b042500000000 mov rax, qword ptr fs:[0]
0132AAB3 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132AAB8 48be0000000000010000 movabs rsi, 0x10000000000
0132AAC2 48bf1000000010000000 movabs rdi, 0x1000000010
0132AACC 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132AAD3 4101c6 add r14d, eax
0132AAD6 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132AADC e9a278ffff jmp 0x1322383
0132AAE1 c5fa111424 vmovss dword ptr [rsp], xmm2
0132AAE6 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132AAEC e80f55cdfe call 0
0132AAF1 64488b042500000000 mov rax, qword ptr fs:[0]
0132AAFA c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132AB00 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132AB05 48bf1000000010000000 movabs rdi, 0x1000000010
0132AB0F 48be0000000000010000 movabs rsi, 0x10000000000
0132AB19 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132AB21 0f84b878ffff je 0x13223df
0132AB27 e8d454cdfe call 0
0132AB2C 64488b042500000000 mov rax, qword ptr fs:[0]
0132AB35 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132AB3B c5fa101424 vmovss xmm2, dword ptr [rsp]
0132AB40 48bf1000000010000000 movabs rdi, 0x1000000010
0132AB4A 48be0000000000010000 movabs rsi, 0x10000000000
0132AB54 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132AB5B e97b78ffff jmp 0x13223db
0132AB60 c5fa111424 vmovss dword ptr [rsp], xmm2
0132AB65 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132AB6B e89054cdfe call 0
0132AB70 64488b042500000000 mov rax, qword ptr fs:[0]
0132AB79 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132AB7F c5fa101424 vmovss xmm2, dword ptr [rsp]
0132AB84 48bf1000000010000000 movabs rdi, 0x1000000010
0132AB8E 48be0000000000010000 movabs rsi, 0x10000000000
0132AB98 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132ABA0 0f846078ffff je 0x1322406
0132ABA6 e85554cdfe call 0
0132ABAB 64488b042500000000 mov rax, qword ptr fs:[0]
0132ABB4 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132ABBA c5fa101424 vmovss xmm2, dword ptr [rsp]
0132ABBF 48bf1000000010000000 movabs rdi, 0x1000000010
0132ABC9 48be0000000000010000 movabs rsi, 0x10000000000
0132ABD3 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132ABDA 48097020 or qword ptr [rax + 0x20], rsi
0132ABDE e92378ffff jmp 0x1322406
0132ABE3 c5fa111424 vmovss dword ptr [rsp], xmm2
0132ABE8 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132ABEE e80d54cdfe call 0
0132ABF3 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132ABF9 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132ABFE 48bf1000000010000000 movabs rdi, 0x1000000010
0132AC08 48be0000000000010000 movabs rsi, 0x10000000000
0132AC12 e9fd77ffff jmp 0x1322414
0132AC17 48833db9f00b0900 cmp qword ptr [rip + 0x90bf0b9], 0
0132AC1F c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132AC25 c5fa111424 vmovss dword ptr [rsp], xmm2
0132AC2A 7405 je 0x132ac31
0132AC2C e8cf53cdfe call 0
0132AC31 64488b042500000000 mov rax, qword ptr fs:[0]
0132AC3A 48833d8ef00b0900 cmp qword ptr [rip + 0x90bf08e], 0
0132AC42 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132AC4A 7405 je 0x132ac51
0132AC4C e8af53cdfe call 0
0132AC51 64488b042500000000 mov rax, qword ptr fs:[0]
0132AC5A 488d1d9fbdd00a lea rbx, [rip + 0xad0bd9f]
0132AC61 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132AC68 4101c6 add r14d, eax
0132AC6B 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132AC70 48833d60f00b0900 cmp qword ptr [rip + 0x90bf060], 0
0132AC78 7405 je 0x132ac7f
0132AC7A e88153cdfe call 0
0132AC7F 64488b042500000000 mov rax, qword ptr fs:[0]
0132AC88 48833d40f00b0900 cmp qword ptr [rip + 0x90bf040], 0
0132AC90 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132AC98 7405 je 0x132ac9f
0132AC9A e86153cdfe call 0
0132AC9F 64488b042500000000 mov rax, qword ptr fs:[0]
0132ACA8 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132ACAF 4101c6 add r14d, eax
0132ACB2 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132ACB8 48833d18f00b0900 cmp qword ptr [rip + 0x90bf018], 0
0132ACC0 7405 je 0x132acc7
0132ACC2 e83953cdfe call 0
0132ACC7 64488b042500000000 mov rax, qword ptr fs:[0]
0132ACD0 48833df8ef0b0900 cmp qword ptr [rip + 0x90beff8], 0
0132ACD8 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132ACE0 7405 je 0x132ace7
0132ACE2 e81953cdfe call 0
0132ACE7 64488b042500000000 mov rax, qword ptr fs:[0]
0132ACF0 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132ACF5 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132ACFB 48be0000000000010000 movabs rsi, 0x10000000000
0132AD05 48bf1000000010000000 movabs rdi, 0x1000000010
0132AD0F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132AD16 4101c6 add r14d, eax
0132AD19 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132AD1F e93d77ffff jmp 0x1322461
0132AD24 c5fa111424 vmovss dword ptr [rsp], xmm2
0132AD29 e8d252cdfe call 0
0132AD2E 64488b042500000000 mov rax, qword ptr fs:[0]
0132AD37 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132AD3C 48bf1000000010000000 movabs rdi, 0x1000000010
0132AD46 48be0000000000010000 movabs rsi, 0x10000000000
0132AD50 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132AD58 0f844f77ffff je 0x13224ad
0132AD5E e89d52cdfe call 0
0132AD63 64488b042500000000 mov rax, qword ptr fs:[0]
0132AD6C c5fa101424 vmovss xmm2, dword ptr [rsp]
0132AD71 48bf1000000010000000 movabs rdi, 0x1000000010
0132AD7B 48be0000000000010000 movabs rsi, 0x10000000000
0132AD85 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132AD8C e91877ffff jmp 0x13224a9
0132AD91 c5fa111424 vmovss dword ptr [rsp], xmm2
0132AD96 e86552cdfe call 0
0132AD9B 64488b042500000000 mov rax, qword ptr fs:[0]
0132ADA4 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132ADA9 48bf1000000010000000 movabs rdi, 0x1000000010
0132ADB3 48be0000000000010000 movabs rsi, 0x10000000000
0132ADBD 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132ADC5 0f840977ffff je 0x13224d4
0132ADCB e83052cdfe call 0
0132ADD0 64488b042500000000 mov rax, qword ptr fs:[0]
0132ADD9 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132ADDE 48bf1000000010000000 movabs rdi, 0x1000000010
0132ADE8 48be0000000000010000 movabs rsi, 0x10000000000
0132ADF2 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132ADF9 48097020 or qword ptr [rax + 0x20], rsi
0132ADFD e9d276ffff jmp 0x13224d4
0132AE02 c5fa111424 vmovss dword ptr [rsp], xmm2
0132AE07 e8f451cdfe call 0
0132AE0C c5fa101424 vmovss xmm2, dword ptr [rsp]
0132AE11 48bf1000000010000000 movabs rdi, 0x1000000010
0132AE1B 48be0000000000010000 movabs rsi, 0x10000000000
0132AE25 e9b876ffff jmp 0x13224e2
0132AE2A 48833da6ee0b0900 cmp qword ptr [rip + 0x90beea6], 0
0132AE32 c5fa111424 vmovss dword ptr [rsp], xmm2
0132AE37 7405 je 0x132ae3e
0132AE39 e8c251cdfe call 0
0132AE3E 64488b042500000000 mov rax, qword ptr fs:[0]
0132AE47 48833d81ee0b0900 cmp qword ptr [rip + 0x90bee81], 0
0132AE4F 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132AE57 7405 je 0x132ae5e
0132AE59 e8a251cdfe call 0
0132AE5E 64488b042500000000 mov rax, qword ptr fs:[0]
0132AE67 488d1d92bbd00a lea rbx, [rip + 0xad0bb92]
0132AE6E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132AE75 4101c6 add r14d, eax
0132AE78 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132AE7D 48833d53ee0b0900 cmp qword ptr [rip + 0x90bee53], 0
0132AE85 7405 je 0x132ae8c
0132AE87 e87451cdfe call 0
0132AE8C 64488b042500000000 mov rax, qword ptr fs:[0]
0132AE95 48833d33ee0b0900 cmp qword ptr [rip + 0x90bee33], 0
0132AE9D 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132AEA5 7405 je 0x132aeac
0132AEA7 e85451cdfe call 0
0132AEAC 64488b042500000000 mov rax, qword ptr fs:[0]
0132AEB5 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132AEBC 4101c6 add r14d, eax
0132AEBF 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132AEC5 48833d0bee0b0900 cmp qword ptr [rip + 0x90bee0b], 0
0132AECD 7405 je 0x132aed4
0132AECF e82c51cdfe call 0
0132AED4 64488b042500000000 mov rax, qword ptr fs:[0]
0132AEDD 48833debed0b0900 cmp qword ptr [rip + 0x90bedeb], 0
0132AEE5 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132AEED 7405 je 0x132aef4
0132AEEF e80c51cdfe call 0
0132AEF4 64488b042500000000 mov rax, qword ptr fs:[0]
0132AEFD c5fa101424 vmovss xmm2, dword ptr [rsp]
0132AF02 48be0000000000010000 movabs rsi, 0x10000000000
0132AF0C 48bf1000000010000000 movabs rdi, 0x1000000010
0132AF16 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132AF1D 4101c6 add r14d, eax
0132AF20 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132AF26 e90476ffff jmp 0x132252f
0132AF2B 4889c7 mov rdi, rax
0132AF2E c5fa11642460 vmovss dword ptr [rsp + 0x60], xmm4
0132AF34 c5fa113424 vmovss dword ptr [rsp], xmm6
0132AF39 c5fa114c2420 vmovss dword ptr [rsp + 0x20], xmm1
0132AF3F c5fa11442450 vmovss dword ptr [rsp + 0x50], xmm0
0132AF45 ffd2 call rdx
0132AF47 c5fa10442450 vmovss xmm0, dword ptr [rsp + 0x50]
0132AF4D c5fa104c2420 vmovss xmm1, dword ptr [rsp + 0x20]
0132AF53 c5fa103424 vmovss xmm6, dword ptr [rsp]
0132AF58 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
0132AF5E 488b0d13bad00a mov rcx, qword ptr [rip + 0xad0ba13]
0132AF65 48bf1000000010000000 movabs rdi, 0x1000000010
0132AF6F 48be0000000000010000 movabs rsi, 0x10000000000
0132AF79 e93276ffff jmp 0x13225b0
0132AF7E c5fa111424 vmovss dword ptr [rsp], xmm2
0132AF83 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132AF89 c5fa11642460 vmovss dword ptr [rsp + 0x60], xmm4
0132AF8F c5fa116c2450 vmovss dword ptr [rsp + 0x50], xmm5
0132AF95 e86650cdfe call 0
0132AF9A 64488b042500000000 mov rax, qword ptr fs:[0]
0132AFA3 c5fa106c2450 vmovss xmm5, dword ptr [rsp + 0x50]
0132AFA9 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
0132AFAF c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132AFB5 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132AFBA 48bf1000000010000000 movabs rdi, 0x1000000010
0132AFC4 48be0000000000010000 movabs rsi, 0x10000000000
0132AFCE 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132AFD6 0f843276ffff je 0x132260e
0132AFDC e81f50cdfe call 0
0132AFE1 64488b042500000000 mov rax, qword ptr fs:[0]
0132AFEA c5fa106c2450 vmovss xmm5, dword ptr [rsp + 0x50]
0132AFF0 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
0132AFF6 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132AFFC c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B001 48bf1000000010000000 movabs rdi, 0x1000000010
0132B00B 48be0000000000010000 movabs rsi, 0x10000000000
0132B015 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132B01C e9e975ffff jmp 0x132260a
0132B021 c5fa111424 vmovss dword ptr [rsp], xmm2
0132B026 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132B02C c5fa11642460 vmovss dword ptr [rsp + 0x60], xmm4
0132B032 c5fa116c2450 vmovss dword ptr [rsp + 0x50], xmm5
0132B038 e8c34fcdfe call 0
0132B03D 64488b042500000000 mov rax, qword ptr fs:[0]
0132B046 c5fa106c2450 vmovss xmm5, dword ptr [rsp + 0x50]
0132B04C c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
0132B052 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B058 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B05D 48bf1000000010000000 movabs rdi, 0x1000000010
0132B067 48be0000000000010000 movabs rsi, 0x10000000000
0132B071 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132B079 0f84b675ffff je 0x1322635
0132B07F e87c4fcdfe call 0
0132B084 64488b042500000000 mov rax, qword ptr fs:[0]
0132B08D c5fa106c2450 vmovss xmm5, dword ptr [rsp + 0x50]
0132B093 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
0132B099 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B09F c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B0A4 48bf1000000010000000 movabs rdi, 0x1000000010
0132B0AE 48be0000000000010000 movabs rsi, 0x10000000000
0132B0B8 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132B0BF 48097020 or qword ptr [rax + 0x20], rsi
0132B0C3 e96d75ffff jmp 0x1322635
0132B0C8 c5fa111424 vmovss dword ptr [rsp], xmm2
0132B0CD c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132B0D3 c5fa11642460 vmovss dword ptr [rsp + 0x60], xmm4
0132B0D9 c5fa116c2450 vmovss dword ptr [rsp + 0x50], xmm5
0132B0DF e81c4fcdfe call 0
0132B0E4 c5fa106c2450 vmovss xmm5, dword ptr [rsp + 0x50]
0132B0EA c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
0132B0F0 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B0F6 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B0FB 48bf1000000010000000 movabs rdi, 0x1000000010
0132B105 48be0000000000010000 movabs rsi, 0x10000000000
0132B10F e92f75ffff jmp 0x1322643
0132B114 48833dbceb0b0900 cmp qword ptr [rip + 0x90bebbc], 0
0132B11C c5fa116c2450 vmovss dword ptr [rsp + 0x50], xmm5
0132B122 c5fa11642460 vmovss dword ptr [rsp + 0x60], xmm4
0132B128 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132B12E c5fa111424 vmovss dword ptr [rsp], xmm2
0132B133 7405 je 0x132b13a
0132B135 e8c64ecdfe call 0
0132B13A 64488b042500000000 mov rax, qword ptr fs:[0]
0132B143 48833d85eb0b0900 cmp qword ptr [rip + 0x90beb85], 0
0132B14B 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132B153 7405 je 0x132b15a
0132B155 e8a64ecdfe call 0
0132B15A 64488b042500000000 mov rax, qword ptr fs:[0]
0132B163 488d1d96b8d00a lea rbx, [rip + 0xad0b896]
0132B16A 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132B171 4101c6 add r14d, eax
0132B174 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132B179 48833d57eb0b0900 cmp qword ptr [rip + 0x90beb57], 0
0132B181 7405 je 0x132b188
0132B183 e8784ecdfe call 0
0132B188 64488b042500000000 mov rax, qword ptr fs:[0]
0132B191 48833d37eb0b0900 cmp qword ptr [rip + 0x90beb37], 0
0132B199 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132B1A1 7405 je 0x132b1a8
0132B1A3 e8584ecdfe call 0
0132B1A8 64488b042500000000 mov rax, qword ptr fs:[0]
0132B1B1 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132B1B8 4101c6 add r14d, eax
0132B1BB 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132B1C1 48833d0feb0b0900 cmp qword ptr [rip + 0x90beb0f], 0
0132B1C9 7405 je 0x132b1d0
0132B1CB e8304ecdfe call 0
0132B1D0 64488b042500000000 mov rax, qword ptr fs:[0]
0132B1D9 48833defea0b0900 cmp qword ptr [rip + 0x90beaef], 0
0132B1E1 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132B1E9 7405 je 0x132b1f0
0132B1EB e8104ecdfe call 0
0132B1F0 64488b042500000000 mov rax, qword ptr fs:[0]
0132B1F9 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B1FE c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B204 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
0132B20A c5fa106c2450 vmovss xmm5, dword ptr [rsp + 0x50]
0132B210 48be0000000000010000 movabs rsi, 0x10000000000
0132B21A 48bf1000000010000000 movabs rdi, 0x1000000010
0132B224 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132B22B 4101c6 add r14d, eax
0132B22E 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132B234 e95774ffff jmp 0x1322690
0132B239 c5fa111424 vmovss dword ptr [rsp], xmm2
0132B23E c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132B244 c5fa11642460 vmovss dword ptr [rsp + 0x60], xmm4
0132B24A e8b14dcdfe call 0
0132B24F 64488b042500000000 mov rax, qword ptr fs:[0]
0132B258 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
0132B25E c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B264 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B269 48bf1000000010000000 movabs rdi, 0x1000000010
0132B273 48be0000000000010000 movabs rsi, 0x10000000000
0132B27D 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132B285 0f845574ffff je 0x13226e0
0132B28B e8704dcdfe call 0
0132B290 64488b042500000000 mov rax, qword ptr fs:[0]
0132B299 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
0132B29F c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B2A5 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B2AA 48bf1000000010000000 movabs rdi, 0x1000000010
0132B2B4 48be0000000000010000 movabs rsi, 0x10000000000
0132B2BE 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132B2C5 e91274ffff jmp 0x13226dc
0132B2CA c5fa111424 vmovss dword ptr [rsp], xmm2
0132B2CF c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132B2D5 c5fa11642460 vmovss dword ptr [rsp + 0x60], xmm4
0132B2DB e8204dcdfe call 0
0132B2E0 64488b042500000000 mov rax, qword ptr fs:[0]
0132B2E9 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
0132B2EF c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B2F5 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B2FA 48bf1000000010000000 movabs rdi, 0x1000000010
0132B304 48be0000000000010000 movabs rsi, 0x10000000000
0132B30E 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132B316 0f84eb73ffff je 0x1322707
0132B31C e8df4ccdfe call 0
0132B321 64488b042500000000 mov rax, qword ptr fs:[0]
0132B32A c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
0132B330 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B336 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B33B 48bf1000000010000000 movabs rdi, 0x1000000010
0132B345 48be0000000000010000 movabs rsi, 0x10000000000
0132B34F 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132B356 48097020 or qword ptr [rax + 0x20], rsi
0132B35A e9a873ffff jmp 0x1322707
0132B35F c5fa111424 vmovss dword ptr [rsp], xmm2
0132B364 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132B36A c5fa11642460 vmovss dword ptr [rsp + 0x60], xmm4
0132B370 e88b4ccdfe call 0
0132B375 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
0132B37B c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B381 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B386 48bf1000000010000000 movabs rdi, 0x1000000010
0132B390 48be0000000000010000 movabs rsi, 0x10000000000
0132B39A e97673ffff jmp 0x1322715
0132B39F 48833d31e90b0900 cmp qword ptr [rip + 0x90be931], 0
0132B3A7 c5fa11642460 vmovss dword ptr [rsp + 0x60], xmm4
0132B3AD c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132B3B3 c5fa111424 vmovss dword ptr [rsp], xmm2
0132B3B8 7405 je 0x132b3bf
0132B3BA e8414ccdfe call 0
0132B3BF 64488b042500000000 mov rax, qword ptr fs:[0]
0132B3C8 48833d00e90b0900 cmp qword ptr [rip + 0x90be900], 0
0132B3D0 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132B3D8 7405 je 0x132b3df
0132B3DA e8214ccdfe call 0
0132B3DF 64488b042500000000 mov rax, qword ptr fs:[0]
0132B3E8 488d1d11b6d00a lea rbx, [rip + 0xad0b611]
0132B3EF 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132B3F6 4101c6 add r14d, eax
0132B3F9 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132B3FE 48833dd2e80b0900 cmp qword ptr [rip + 0x90be8d2], 0
0132B406 7405 je 0x132b40d
0132B408 e8f34bcdfe call 0
0132B40D 64488b042500000000 mov rax, qword ptr fs:[0]
0132B416 48833db2e80b0900 cmp qword ptr [rip + 0x90be8b2], 0
0132B41E 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132B426 7405 je 0x132b42d
0132B428 e8d34bcdfe call 0
0132B42D 64488b042500000000 mov rax, qword ptr fs:[0]
0132B436 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132B43D 4101c6 add r14d, eax
0132B440 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132B446 48833d8ae80b0900 cmp qword ptr [rip + 0x90be88a], 0
0132B44E 7405 je 0x132b455
0132B450 e8ab4bcdfe call 0
0132B455 64488b042500000000 mov rax, qword ptr fs:[0]
0132B45E 48833d6ae80b0900 cmp qword ptr [rip + 0x90be86a], 0
0132B466 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132B46E 7405 je 0x132b475
0132B470 e88b4bcdfe call 0
0132B475 64488b042500000000 mov rax, qword ptr fs:[0]
0132B47E c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B483 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B489 c5fa10642460 vmovss xmm4, dword ptr [rsp + 0x60]
0132B48F 48be0000000000010000 movabs rsi, 0x10000000000
0132B499 48bf1000000010000000 movabs rdi, 0x1000000010
0132B4A3 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132B4AA 4101c6 add r14d, eax
0132B4AD 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132B4B3 e9aa72ffff jmp 0x1322762
0132B4B8 c5fa111424 vmovss dword ptr [rsp], xmm2
0132B4BD c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132B4C3 e8384bcdfe call 0
0132B4C8 64488b042500000000 mov rax, qword ptr fs:[0]
0132B4D1 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B4D7 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B4DC 48bf1000000010000000 movabs rdi, 0x1000000010
0132B4E6 48be0000000000010000 movabs rsi, 0x10000000000
0132B4F0 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132B4F8 0f84b472ffff je 0x13227b2
0132B4FE e8fd4acdfe call 0
0132B503 64488b042500000000 mov rax, qword ptr fs:[0]
0132B50C c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B512 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B517 48bf1000000010000000 movabs rdi, 0x1000000010
0132B521 48be0000000000010000 movabs rsi, 0x10000000000
0132B52B 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132B532 e97772ffff jmp 0x13227ae
0132B537 c5fa111424 vmovss dword ptr [rsp], xmm2
0132B53C c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132B542 e8b94acdfe call 0
0132B547 64488b042500000000 mov rax, qword ptr fs:[0]
0132B550 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B556 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B55B 48bf1000000010000000 movabs rdi, 0x1000000010
0132B565 48be0000000000010000 movabs rsi, 0x10000000000
0132B56F 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132B577 0f845c72ffff je 0x13227d9
0132B57D e87e4acdfe call 0
0132B582 64488b042500000000 mov rax, qword ptr fs:[0]
0132B58B c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B591 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B596 48bf1000000010000000 movabs rdi, 0x1000000010
0132B5A0 48be0000000000010000 movabs rsi, 0x10000000000
0132B5AA 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132B5B1 48097020 or qword ptr [rax + 0x20], rsi
0132B5B5 e91f72ffff jmp 0x13227d9
0132B5BA c5fa111424 vmovss dword ptr [rsp], xmm2
0132B5BF c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132B5C5 e8364acdfe call 0
0132B5CA c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B5D0 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B5D5 48bf1000000010000000 movabs rdi, 0x1000000010
0132B5DF 48be0000000000010000 movabs rsi, 0x10000000000
0132B5E9 e9f971ffff jmp 0x13227e7
0132B5EE 48833de2e60b0900 cmp qword ptr [rip + 0x90be6e2], 0
0132B5F6 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132B5FC c5fa111424 vmovss dword ptr [rsp], xmm2
0132B601 7405 je 0x132b608
0132B603 e8f849cdfe call 0
0132B608 64488b042500000000 mov rax, qword ptr fs:[0]
0132B611 48833db7e60b0900 cmp qword ptr [rip + 0x90be6b7], 0
0132B619 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132B621 7405 je 0x132b628
0132B623 e8d849cdfe call 0
0132B628 64488b042500000000 mov rax, qword ptr fs:[0]
0132B631 488d1dc8b3d00a lea rbx, [rip + 0xad0b3c8]
0132B638 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132B63F 4101c6 add r14d, eax
0132B642 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132B647 48833d89e60b0900 cmp qword ptr [rip + 0x90be689], 0
0132B64F 7405 je 0x132b656
0132B651 e8aa49cdfe call 0
0132B656 64488b042500000000 mov rax, qword ptr fs:[0]
0132B65F 48833d69e60b0900 cmp qword ptr [rip + 0x90be669], 0
0132B667 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132B66F 7405 je 0x132b676
0132B671 e88a49cdfe call 0
0132B676 64488b042500000000 mov rax, qword ptr fs:[0]
0132B67F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132B686 4101c6 add r14d, eax
0132B689 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132B68F 48833d41e60b0900 cmp qword ptr [rip + 0x90be641], 0
0132B697 7405 je 0x132b69e
0132B699 e86249cdfe call 0
0132B69E 64488b042500000000 mov rax, qword ptr fs:[0]
0132B6A7 48833d21e60b0900 cmp qword ptr [rip + 0x90be621], 0
0132B6AF 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132B6B7 7405 je 0x132b6be
0132B6B9 e84249cdfe call 0
0132B6BE 64488b042500000000 mov rax, qword ptr fs:[0]
0132B6C7 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B6CC c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132B6D2 48be0000000000010000 movabs rsi, 0x10000000000
0132B6DC 48bf1000000010000000 movabs rdi, 0x1000000010
0132B6E6 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132B6ED 4101c6 add r14d, eax
0132B6F0 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132B6F6 e93971ffff jmp 0x1322834
0132B6FB c5fa111424 vmovss dword ptr [rsp], xmm2
0132B700 e8fb48cdfe call 0
0132B705 64488b042500000000 mov rax, qword ptr fs:[0]
0132B70E c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B713 48bf1000000010000000 movabs rdi, 0x1000000010
0132B71D 48be0000000000010000 movabs rsi, 0x10000000000
0132B727 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132B72F 0f844f71ffff je 0x1322884
0132B735 e8c648cdfe call 0
0132B73A 64488b042500000000 mov rax, qword ptr fs:[0]
0132B743 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B748 48bf1000000010000000 movabs rdi, 0x1000000010
0132B752 48be0000000000010000 movabs rsi, 0x10000000000
0132B75C 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132B763 e91871ffff jmp 0x1322880
0132B768 c5fa111424 vmovss dword ptr [rsp], xmm2
0132B76D e88e48cdfe call 0
0132B772 64488b042500000000 mov rax, qword ptr fs:[0]
0132B77B c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B780 48bf1000000010000000 movabs rdi, 0x1000000010
0132B78A 48be0000000000010000 movabs rsi, 0x10000000000
0132B794 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132B79C 0f840971ffff je 0x13228ab
0132B7A2 e85948cdfe call 0
0132B7A7 64488b042500000000 mov rax, qword ptr fs:[0]
0132B7B0 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B7B5 48bf1000000010000000 movabs rdi, 0x1000000010
0132B7BF 48be0000000000010000 movabs rsi, 0x10000000000
0132B7C9 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132B7D0 48097020 or qword ptr [rax + 0x20], rsi
0132B7D4 e9d270ffff jmp 0x13228ab
0132B7D9 c5fa111424 vmovss dword ptr [rsp], xmm2
0132B7DE e81d48cdfe call 0
0132B7E3 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B7E8 48bf1000000010000000 movabs rdi, 0x1000000010
0132B7F2 48be0000000000010000 movabs rsi, 0x10000000000
0132B7FC e9b870ffff jmp 0x13228b9
0132B801 48833dcfe40b0900 cmp qword ptr [rip + 0x90be4cf], 0
0132B809 c5fa111424 vmovss dword ptr [rsp], xmm2
0132B80E 7405 je 0x132b815
0132B810 e8eb47cdfe call 0
0132B815 64488b042500000000 mov rax, qword ptr fs:[0]
0132B81E 48833daae40b0900 cmp qword ptr [rip + 0x90be4aa], 0
0132B826 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132B82E 7405 je 0x132b835
0132B830 e8cb47cdfe call 0
0132B835 64488b042500000000 mov rax, qword ptr fs:[0]
0132B83E 488d1dbbb1d00a lea rbx, [rip + 0xad0b1bb]
0132B845 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132B84C 4101c6 add r14d, eax
0132B84F 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132B854 48833d7ce40b0900 cmp qword ptr [rip + 0x90be47c], 0
0132B85C 7405 je 0x132b863
0132B85E e89d47cdfe call 0
0132B863 64488b042500000000 mov rax, qword ptr fs:[0]
0132B86C 48833d5ce40b0900 cmp qword ptr [rip + 0x90be45c], 0
0132B874 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132B87C 7405 je 0x132b883
0132B87E e87d47cdfe call 0
0132B883 64488b042500000000 mov rax, qword ptr fs:[0]
0132B88C 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132B893 4101c6 add r14d, eax
0132B896 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132B89C 48833d34e40b0900 cmp qword ptr [rip + 0x90be434], 0
0132B8A4 7405 je 0x132b8ab
0132B8A6 e85547cdfe call 0
0132B8AB 64488b042500000000 mov rax, qword ptr fs:[0]
0132B8B4 48833d14e40b0900 cmp qword ptr [rip + 0x90be414], 0
0132B8BC 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132B8C4 7405 je 0x132b8cb
0132B8C6 e83547cdfe call 0
0132B8CB 64488b042500000000 mov rax, qword ptr fs:[0]
0132B8D4 c5fa101424 vmovss xmm2, dword ptr [rsp]
0132B8D9 48be0000000000010000 movabs rsi, 0x10000000000
0132B8E3 48bf1000000010000000 movabs rdi, 0x1000000010
0132B8ED 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132B8F4 4101c6 add r14d, eax
0132B8F7 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132B8FD e90470ffff jmp 0x1322906
0132B902 e8f946cdfe call 0
0132B907 64488b042500000000 mov rax, qword ptr fs:[0]
0132B910 48bf1000000010000000 movabs rdi, 0x1000000010
0132B91A 48be0000000000010000 movabs rsi, 0x10000000000
0132B924 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132B92C 0f842070ffff je 0x1322952
0132B932 e8c946cdfe call 0
0132B937 64488b042500000000 mov rax, qword ptr fs:[0]
0132B940 48bf1000000010000000 movabs rdi, 0x1000000010
0132B94A 48be0000000000010000 movabs rsi, 0x10000000000
0132B954 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132B95B e9ee6fffff jmp 0x132294e
0132B960 e89b46cdfe call 0
0132B965 64488b042500000000 mov rax, qword ptr fs:[0]
0132B96E 48bf1000000010000000 movabs rdi, 0x1000000010
0132B978 48be0000000000010000 movabs rsi, 0x10000000000
0132B982 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132B98A 0f84e96fffff je 0x1322979
0132B990 e86b46cdfe call 0
0132B995 64488b042500000000 mov rax, qword ptr fs:[0]
0132B99E 48bf1000000010000000 movabs rdi, 0x1000000010
0132B9A8 48be0000000000010000 movabs rsi, 0x10000000000
0132B9B2 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132B9B9 48097020 or qword ptr [rax + 0x20], rsi
0132B9BD e9b76fffff jmp 0x1322979
0132B9C2 e83946cdfe call 0
0132B9C7 48bf1000000010000000 movabs rdi, 0x1000000010
0132B9D1 48be0000000000010000 movabs rsi, 0x10000000000
0132B9DB e9a76fffff jmp 0x1322987
0132B9E0 48833df0e20b0900 cmp qword ptr [rip + 0x90be2f0], 0
0132B9E8 7405 je 0x132b9ef
0132B9EA e81146cdfe call 0
0132B9EF 64488b042500000000 mov rax, qword ptr fs:[0]
0132B9F8 48833dd0e20b0900 cmp qword ptr [rip + 0x90be2d0], 0
0132BA00 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132BA08 7405 je 0x132ba0f
0132BA0A e8f145cdfe call 0
0132BA0F 64488b042500000000 mov rax, qword ptr fs:[0]
0132BA18 488d1de1afd00a lea rbx, [rip + 0xad0afe1]
0132BA1F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132BA26 4101c6 add r14d, eax
0132BA29 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132BA2E 48833da2e20b0900 cmp qword ptr [rip + 0x90be2a2], 0
0132BA36 7405 je 0x132ba3d
0132BA38 e8c345cdfe call 0
0132BA3D 64488b042500000000 mov rax, qword ptr fs:[0]
0132BA46 48833d82e20b0900 cmp qword ptr [rip + 0x90be282], 0
0132BA4E 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132BA56 7405 je 0x132ba5d
0132BA58 e8a345cdfe call 0
0132BA5D 64488b042500000000 mov rax, qword ptr fs:[0]
0132BA66 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132BA6D 4101c6 add r14d, eax
0132BA70 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132BA76 48833d5ae20b0900 cmp qword ptr [rip + 0x90be25a], 0
0132BA7E 7405 je 0x132ba85
0132BA80 e87b45cdfe call 0
0132BA85 64488b042500000000 mov rax, qword ptr fs:[0]
0132BA8E 48833d3ae20b0900 cmp qword ptr [rip + 0x90be23a], 0
0132BA96 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132BA9E 7405 je 0x132baa5
0132BAA0 e85b45cdfe call 0
0132BAA5 64488b042500000000 mov rax, qword ptr fs:[0]
0132BAAE 48be0000000000010000 movabs rsi, 0x10000000000
0132BAB8 48bf1000000010000000 movabs rdi, 0x1000000010
0132BAC2 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132BAC9 4101c6 add r14d, eax
0132BACC 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132BAD2 e9fd6effff jmp 0x13229d4
0132BAD7 e82445cdfe call 0
0132BADC 64488b042500000000 mov rax, qword ptr fs:[0]
0132BAE5 48bf1000000010000000 movabs rdi, 0x1000000010
0132BAEF 48be0000000000010000 movabs rsi, 0x10000000000
0132BAF9 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132BB01 0f84296fffff je 0x1322a30
0132BB07 e8f444cdfe call 0
0132BB0C 64488b042500000000 mov rax, qword ptr fs:[0]
0132BB15 48bf1000000010000000 movabs rdi, 0x1000000010
0132BB1F 48be0000000000010000 movabs rsi, 0x10000000000
0132BB29 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132BB30 e9f76effff jmp 0x1322a2c
0132BB35 e8c644cdfe call 0
0132BB3A 64488b042500000000 mov rax, qword ptr fs:[0]
0132BB43 48bf1000000010000000 movabs rdi, 0x1000000010
0132BB4D 48be0000000000010000 movabs rsi, 0x10000000000
0132BB57 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132BB5F 0f84f26effff je 0x1322a57
0132BB65 e89644cdfe call 0
0132BB6A 64488b042500000000 mov rax, qword ptr fs:[0]
0132BB73 48bf1000000010000000 movabs rdi, 0x1000000010
0132BB7D 48be0000000000010000 movabs rsi, 0x10000000000
0132BB87 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132BB8E 48097020 or qword ptr [rax + 0x20], rsi
0132BB92 e9c06effff jmp 0x1322a57
0132BB97 e86444cdfe call 0
0132BB9C 48bf1000000010000000 movabs rdi, 0x1000000010
0132BBA6 48be0000000000010000 movabs rsi, 0x10000000000
0132BBB0 e9b06effff jmp 0x1322a65
0132BBB5 48833d1be10b0900 cmp qword ptr [rip + 0x90be11b], 0
0132BBBD 7405 je 0x132bbc4
0132BBBF e83c44cdfe call 0
0132BBC4 64488b042500000000 mov rax, qword ptr fs:[0]
0132BBCD 48833dfbe00b0900 cmp qword ptr [rip + 0x90be0fb], 0
0132BBD5 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132BBDD 7405 je 0x132bbe4
0132BBDF e81c44cdfe call 0
0132BBE4 64488b042500000000 mov rax, qword ptr fs:[0]
0132BBED 488d1d0caed00a lea rbx, [rip + 0xad0ae0c]
0132BBF4 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132BBFB 4101c6 add r14d, eax
0132BBFE 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132BC03 48833dcde00b0900 cmp qword ptr [rip + 0x90be0cd], 0
0132BC0B 7405 je 0x132bc12
0132BC0D e8ee43cdfe call 0
0132BC12 64488b042500000000 mov rax, qword ptr fs:[0]
0132BC1B 48833dade00b0900 cmp qword ptr [rip + 0x90be0ad], 0
0132BC23 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132BC2B 7405 je 0x132bc32
0132BC2D e8ce43cdfe call 0
0132BC32 64488b042500000000 mov rax, qword ptr fs:[0]
0132BC3B 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132BC42 4101c6 add r14d, eax
0132BC45 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132BC4B 48833d85e00b0900 cmp qword ptr [rip + 0x90be085], 0
0132BC53 7405 je 0x132bc5a
0132BC55 e8a643cdfe call 0
0132BC5A 64488b042500000000 mov rax, qword ptr fs:[0]
0132BC63 48833d65e00b0900 cmp qword ptr [rip + 0x90be065], 0
0132BC6B 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132BC73 7405 je 0x132bc7a
0132BC75 e88643cdfe call 0
0132BC7A 64488b042500000000 mov rax, qword ptr fs:[0]
0132BC83 48be0000000000010000 movabs rsi, 0x10000000000
0132BC8D 48bf1000000010000000 movabs rdi, 0x1000000010
0132BC97 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132BC9E 4101c6 add r14d, eax
0132BCA1 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132BCA7 e9066effff jmp 0x1322ab2
0132BCAC e84f43cdfe call 0
0132BCB1 64488b042500000000 mov rax, qword ptr fs:[0]
0132BCBA 48bf1000000010000000 movabs rdi, 0x1000000010
0132BCC4 48be0000000000010000 movabs rsi, 0x10000000000
0132BCCE 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132BCD6 0f84326effff je 0x1322b0e
0132BCDC e81f43cdfe call 0
0132BCE1 64488b042500000000 mov rax, qword ptr fs:[0]
0132BCEA 48bf1000000010000000 movabs rdi, 0x1000000010
0132BCF4 48be0000000000010000 movabs rsi, 0x10000000000
0132BCFE 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132BD05 e9006effff jmp 0x1322b0a
0132BD0A e8f142cdfe call 0
0132BD0F 64488b042500000000 mov rax, qword ptr fs:[0]
0132BD18 48bf1000000010000000 movabs rdi, 0x1000000010
0132BD22 48be0000000000010000 movabs rsi, 0x10000000000
0132BD2C 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132BD34 0f84fb6dffff je 0x1322b35
0132BD3A e8c142cdfe call 0
0132BD3F 64488b042500000000 mov rax, qword ptr fs:[0]
0132BD48 48bf1000000010000000 movabs rdi, 0x1000000010
0132BD52 48be0000000000010000 movabs rsi, 0x10000000000
0132BD5C 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132BD63 48097020 or qword ptr [rax + 0x20], rsi
0132BD67 e9c96dffff jmp 0x1322b35
0132BD6C e88f42cdfe call 0
0132BD71 48bf1000000010000000 movabs rdi, 0x1000000010
0132BD7B 48be0000000000010000 movabs rsi, 0x10000000000
0132BD85 e9b96dffff jmp 0x1322b43
0132BD8A 48833d46df0b0900 cmp qword ptr [rip + 0x90bdf46], 0
0132BD92 7405 je 0x132bd99
0132BD94 e86742cdfe call 0
0132BD99 64488b042500000000 mov rax, qword ptr fs:[0]
0132BDA2 48833d26df0b0900 cmp qword ptr [rip + 0x90bdf26], 0
0132BDAA 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132BDB2 7405 je 0x132bdb9
0132BDB4 e84742cdfe call 0
0132BDB9 64488b042500000000 mov rax, qword ptr fs:[0]
0132BDC2 488d1d37acd00a lea rbx, [rip + 0xad0ac37]
0132BDC9 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132BDD0 4101c6 add r14d, eax
0132BDD3 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132BDD8 48833df8de0b0900 cmp qword ptr [rip + 0x90bdef8], 0
0132BDE0 7405 je 0x132bde7
0132BDE2 e81942cdfe call 0
0132BDE7 64488b042500000000 mov rax, qword ptr fs:[0]
0132BDF0 48833dd8de0b0900 cmp qword ptr [rip + 0x90bded8], 0
0132BDF8 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132BE00 7405 je 0x132be07
0132BE02 e8f941cdfe call 0
0132BE07 64488b042500000000 mov rax, qword ptr fs:[0]
0132BE10 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132BE17 4101c6 add r14d, eax
0132BE1A 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132BE20 48833db0de0b0900 cmp qword ptr [rip + 0x90bdeb0], 0
0132BE28 7405 je 0x132be2f
0132BE2A e8d141cdfe call 0
0132BE2F 64488b042500000000 mov rax, qword ptr fs:[0]
0132BE38 48833d90de0b0900 cmp qword ptr [rip + 0x90bde90], 0
0132BE40 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132BE48 7405 je 0x132be4f
0132BE4A e8b141cdfe call 0
0132BE4F 64488b042500000000 mov rax, qword ptr fs:[0]
0132BE58 48be0000000000010000 movabs rsi, 0x10000000000
0132BE62 48bf1000000010000000 movabs rdi, 0x1000000010
0132BE6C 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132BE73 4101c6 add r14d, eax
0132BE76 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132BE7C e90f6dffff jmp 0x1322b90
0132BE81 e87a41cdfe call 0
0132BE86 64488b042500000000 mov rax, qword ptr fs:[0]
0132BE8F 48bf1000000010000000 movabs rdi, 0x1000000010
0132BE99 48be0000000000010000 movabs rsi, 0x10000000000
0132BEA3 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132BEAB 0f843b6dffff je 0x1322bec
0132BEB1 e84a41cdfe call 0
0132BEB6 64488b042500000000 mov rax, qword ptr fs:[0]
0132BEBF 48bf1000000010000000 movabs rdi, 0x1000000010
0132BEC9 48be0000000000010000 movabs rsi, 0x10000000000
0132BED3 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132BEDA e9096dffff jmp 0x1322be8
0132BEDF e81c41cdfe call 0
0132BEE4 64488b042500000000 mov rax, qword ptr fs:[0]
0132BEED 48bf1000000010000000 movabs rdi, 0x1000000010
0132BEF7 48be0000000000010000 movabs rsi, 0x10000000000
0132BF01 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132BF09 0f84046dffff je 0x1322c13
0132BF0F e8ec40cdfe call 0
0132BF14 64488b042500000000 mov rax, qword ptr fs:[0]
0132BF1D 48bf1000000010000000 movabs rdi, 0x1000000010
0132BF27 48be0000000000010000 movabs rsi, 0x10000000000
0132BF31 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132BF38 48097020 or qword ptr [rax + 0x20], rsi
0132BF3C e9d26cffff jmp 0x1322c13
0132BF41 e8ba40cdfe call 0
0132BF46 48bf1000000010000000 movabs rdi, 0x1000000010
0132BF50 48be0000000000010000 movabs rsi, 0x10000000000
0132BF5A e9c26cffff jmp 0x1322c21
0132BF5F 48833d71dd0b0900 cmp qword ptr [rip + 0x90bdd71], 0
0132BF67 7405 je 0x132bf6e
0132BF69 e89240cdfe call 0
0132BF6E 64488b042500000000 mov rax, qword ptr fs:[0]
0132BF77 48833d51dd0b0900 cmp qword ptr [rip + 0x90bdd51], 0
0132BF7F 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132BF87 7405 je 0x132bf8e
0132BF89 e87240cdfe call 0
0132BF8E 64488b042500000000 mov rax, qword ptr fs:[0]
0132BF97 488d1d62aad00a lea rbx, [rip + 0xad0aa62]
0132BF9E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132BFA5 4101c6 add r14d, eax
0132BFA8 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132BFAD 48833d23dd0b0900 cmp qword ptr [rip + 0x90bdd23], 0
0132BFB5 7405 je 0x132bfbc
0132BFB7 e84440cdfe call 0
0132BFBC 64488b042500000000 mov rax, qword ptr fs:[0]
0132BFC5 48833d03dd0b0900 cmp qword ptr [rip + 0x90bdd03], 0
0132BFCD 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132BFD5 7405 je 0x132bfdc
0132BFD7 e82440cdfe call 0
0132BFDC 64488b042500000000 mov rax, qword ptr fs:[0]
0132BFE5 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132BFEC 4101c6 add r14d, eax
0132BFEF 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132BFF5 48833ddbdc0b0900 cmp qword ptr [rip + 0x90bdcdb], 0
0132BFFD 7405 je 0x132c004
0132BFFF e8fc3fcdfe call 0
0132C004 64488b042500000000 mov rax, qword ptr fs:[0]
0132C00D 48833dbbdc0b0900 cmp qword ptr [rip + 0x90bdcbb], 0
0132C015 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132C01D 7405 je 0x132c024
0132C01F e8dc3fcdfe call 0
0132C024 64488b042500000000 mov rax, qword ptr fs:[0]
0132C02D 48be0000000000010000 movabs rsi, 0x10000000000
0132C037 48bf1000000010000000 movabs rdi, 0x1000000010
0132C041 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132C048 4101c6 add r14d, eax
0132C04B 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132C051 e9186cffff jmp 0x1322c6e
0132C056 c5fa111c24 vmovss dword ptr [rsp], xmm3
0132C05B c5fa11642420 vmovss dword ptr [rsp + 0x20], xmm4
0132C061 c5fa116c2460 vmovss dword ptr [rsp + 0x60], xmm5
0132C067 e8943fcdfe call 0
0132C06C 64488b042500000000 mov rax, qword ptr fs:[0]
0132C075 c5fa106c2460 vmovss xmm5, dword ptr [rsp + 0x60]
0132C07B c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
0132C081 c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C086 c5fa10154ee29408 vmovss xmm2, dword ptr [rip + 0x894e24e]
0132C08E 48bf1000000010000000 movabs rdi, 0x1000000010
0132C098 48be0000000000010000 movabs rsi, 0x10000000000
0132C0A2 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132C0AA 0f843a6cffff je 0x1322cea
0132C0B0 e84b3fcdfe call 0
0132C0B5 64488b042500000000 mov rax, qword ptr fs:[0]
0132C0BE c5fa106c2460 vmovss xmm5, dword ptr [rsp + 0x60]
0132C0C4 c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
0132C0CA c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C0CF c5fa101505e29408 vmovss xmm2, dword ptr [rip + 0x894e205]
0132C0D7 48bf1000000010000000 movabs rdi, 0x1000000010
0132C0E1 48be0000000000010000 movabs rsi, 0x10000000000
0132C0EB 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132C0F2 e9ef6bffff jmp 0x1322ce6
0132C0F7 c5fa111c24 vmovss dword ptr [rsp], xmm3
0132C0FC c5fa11642420 vmovss dword ptr [rsp + 0x20], xmm4
0132C102 c5fa116c2460 vmovss dword ptr [rsp + 0x60], xmm5
0132C108 e8f33ecdfe call 0
0132C10D 64488b042500000000 mov rax, qword ptr fs:[0]
0132C116 c5fa106c2460 vmovss xmm5, dword ptr [rsp + 0x60]
0132C11C c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
0132C122 c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C127 c5fa1015ade19408 vmovss xmm2, dword ptr [rip + 0x894e1ad]
0132C12F 48bf1000000010000000 movabs rdi, 0x1000000010
0132C139 48be0000000000010000 movabs rsi, 0x10000000000
0132C143 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132C14B 0f84c06bffff je 0x1322d11
0132C151 e8aa3ecdfe call 0
0132C156 64488b042500000000 mov rax, qword ptr fs:[0]
0132C15F c5fa106c2460 vmovss xmm5, dword ptr [rsp + 0x60]
0132C165 c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
0132C16B c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C170 c5fa101564e19408 vmovss xmm2, dword ptr [rip + 0x894e164]
0132C178 48bf1000000010000000 movabs rdi, 0x1000000010
0132C182 48be0000000000010000 movabs rsi, 0x10000000000
0132C18C 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132C193 48097020 or qword ptr [rax + 0x20], rsi
0132C197 e9756bffff jmp 0x1322d11
0132C19C c5fa111c24 vmovss dword ptr [rsp], xmm3
0132C1A1 c5fa11642420 vmovss dword ptr [rsp + 0x20], xmm4
0132C1A7 c5fa116c2460 vmovss dword ptr [rsp + 0x60], xmm5
0132C1AD e84e3ecdfe call 0
0132C1B2 c5fa106c2460 vmovss xmm5, dword ptr [rsp + 0x60]
0132C1B8 c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
0132C1BE c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C1C3 c5fa101511e19408 vmovss xmm2, dword ptr [rip + 0x894e111]
0132C1CB 48bf1000000010000000 movabs rdi, 0x1000000010
0132C1D5 48be0000000000010000 movabs rsi, 0x10000000000
0132C1DF e93b6bffff jmp 0x1322d1f
0132C1E4 48833decda0b0900 cmp qword ptr [rip + 0x90bdaec], 0
0132C1EC c5fa116c2460 vmovss dword ptr [rsp + 0x60], xmm5
0132C1F2 c5fa11642420 vmovss dword ptr [rsp + 0x20], xmm4
0132C1F8 c5fa111c24 vmovss dword ptr [rsp], xmm3
0132C1FD 7405 je 0x132c204
0132C1FF e8fc3dcdfe call 0
0132C204 64488b042500000000 mov rax, qword ptr fs:[0]
0132C20D 48833dbbda0b0900 cmp qword ptr [rip + 0x90bdabb], 0
0132C215 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132C21D 7405 je 0x132c224
0132C21F e8dc3dcdfe call 0
0132C224 64488b042500000000 mov rax, qword ptr fs:[0]
0132C22D 488d1dcca7d00a lea rbx, [rip + 0xad0a7cc]
0132C234 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132C23B 4101c6 add r14d, eax
0132C23E 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132C243 48833d8dda0b0900 cmp qword ptr [rip + 0x90bda8d], 0
0132C24B 7405 je 0x132c252
0132C24D e8ae3dcdfe call 0
0132C252 64488b042500000000 mov rax, qword ptr fs:[0]
0132C25B 48833d6dda0b0900 cmp qword ptr [rip + 0x90bda6d], 0
0132C263 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132C26B 7405 je 0x132c272
0132C26D e88e3dcdfe call 0
0132C272 64488b042500000000 mov rax, qword ptr fs:[0]
0132C27B 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132C282 4101c6 add r14d, eax
0132C285 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132C28B 48833d45da0b0900 cmp qword ptr [rip + 0x90bda45], 0
0132C293 7405 je 0x132c29a
0132C295 e8663dcdfe call 0
0132C29A 64488b042500000000 mov rax, qword ptr fs:[0]
0132C2A3 48833d25da0b0900 cmp qword ptr [rip + 0x90bda25], 0
0132C2AB 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132C2B3 7405 je 0x132c2ba
0132C2B5 e8463dcdfe call 0
0132C2BA 64488b042500000000 mov rax, qword ptr fs:[0]
0132C2C3 c5fa101511e09408 vmovss xmm2, dword ptr [rip + 0x894e011]
0132C2CB c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C2D0 c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
0132C2D6 c5fa106c2460 vmovss xmm5, dword ptr [rsp + 0x60]
0132C2DC 48be0000000000010000 movabs rsi, 0x10000000000
0132C2E6 48bf1000000010000000 movabs rdi, 0x1000000010
0132C2F0 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132C2F7 4101c6 add r14d, eax
0132C2FA 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132C300 e9676affff jmp 0x1322d6c
0132C305 c5fa111c24 vmovss dword ptr [rsp], xmm3
0132C30A c5fa11642420 vmovss dword ptr [rsp + 0x20], xmm4
0132C310 e8eb3ccdfe call 0
0132C315 64488b042500000000 mov rax, qword ptr fs:[0]
0132C31E c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
0132C324 c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C329 c5fa1015abdf9408 vmovss xmm2, dword ptr [rip + 0x894dfab]
0132C331 48bf1000000010000000 movabs rdi, 0x1000000010
0132C33B 48be0000000000010000 movabs rsi, 0x10000000000
0132C345 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132C34D 0f84656affff je 0x1322db8
0132C353 e8a83ccdfe call 0
0132C358 64488b042500000000 mov rax, qword ptr fs:[0]
0132C361 c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
0132C367 c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C36C c5fa101568df9408 vmovss xmm2, dword ptr [rip + 0x894df68]
0132C374 48bf1000000010000000 movabs rdi, 0x1000000010
0132C37E 48be0000000000010000 movabs rsi, 0x10000000000
0132C388 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132C38F e9206affff jmp 0x1322db4
0132C394 c5fa111c24 vmovss dword ptr [rsp], xmm3
0132C399 c5fa11642420 vmovss dword ptr [rsp + 0x20], xmm4
0132C39F e85c3ccdfe call 0
0132C3A4 64488b042500000000 mov rax, qword ptr fs:[0]
0132C3AD c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
0132C3B3 c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C3B8 c5fa10151cdf9408 vmovss xmm2, dword ptr [rip + 0x894df1c]
0132C3C0 48bf1000000010000000 movabs rdi, 0x1000000010
0132C3CA 48be0000000000010000 movabs rsi, 0x10000000000
0132C3D4 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132C3DC 0f84fd69ffff je 0x1322ddf
0132C3E2 e8193ccdfe call 0
0132C3E7 64488b042500000000 mov rax, qword ptr fs:[0]
0132C3F0 c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
0132C3F6 c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C3FB c5fa1015d9de9408 vmovss xmm2, dword ptr [rip + 0x894ded9]
0132C403 48bf1000000010000000 movabs rdi, 0x1000000010
0132C40D 48be0000000000010000 movabs rsi, 0x10000000000
0132C417 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132C41E 48097020 or qword ptr [rax + 0x20], rsi
0132C422 e9b869ffff jmp 0x1322ddf
0132C427 c5fa111c24 vmovss dword ptr [rsp], xmm3
0132C42C c5fa11642420 vmovss dword ptr [rsp + 0x20], xmm4
0132C432 e8c93bcdfe call 0
0132C437 c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
0132C43D c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C442 c5fa101592de9408 vmovss xmm2, dword ptr [rip + 0x894de92]
0132C44A 48bf1000000010000000 movabs rdi, 0x1000000010
0132C454 48be0000000000010000 movabs rsi, 0x10000000000
0132C45E e98a69ffff jmp 0x1322ded
0132C463 48833d6dd80b0900 cmp qword ptr [rip + 0x90bd86d], 0
0132C46B c5fa11642420 vmovss dword ptr [rsp + 0x20], xmm4
0132C471 c5fa111c24 vmovss dword ptr [rsp], xmm3
0132C476 7405 je 0x132c47d
0132C478 e8833bcdfe call 0
0132C47D 64488b042500000000 mov rax, qword ptr fs:[0]
0132C486 48833d42d80b0900 cmp qword ptr [rip + 0x90bd842], 0
0132C48E 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132C496 7405 je 0x132c49d
0132C498 e8633bcdfe call 0
0132C49D 64488b042500000000 mov rax, qword ptr fs:[0]
0132C4A6 488d1d53a5d00a lea rbx, [rip + 0xad0a553]
0132C4AD 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132C4B4 4101c6 add r14d, eax
0132C4B7 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132C4BC 48833d14d80b0900 cmp qword ptr [rip + 0x90bd814], 0
0132C4C4 7405 je 0x132c4cb
0132C4C6 e8353bcdfe call 0
0132C4CB 64488b042500000000 mov rax, qword ptr fs:[0]
0132C4D4 48833df4d70b0900 cmp qword ptr [rip + 0x90bd7f4], 0
0132C4DC 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132C4E4 7405 je 0x132c4eb
0132C4E6 e8153bcdfe call 0
0132C4EB 64488b042500000000 mov rax, qword ptr fs:[0]
0132C4F4 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132C4FB 4101c6 add r14d, eax
0132C4FE 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132C504 48833dccd70b0900 cmp qword ptr [rip + 0x90bd7cc], 0
0132C50C 7405 je 0x132c513
0132C50E e8ed3acdfe call 0
0132C513 64488b042500000000 mov rax, qword ptr fs:[0]
0132C51C 48833dacd70b0900 cmp qword ptr [rip + 0x90bd7ac], 0
0132C524 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132C52C 7405 je 0x132c533
0132C52E e8cd3acdfe call 0
0132C533 64488b042500000000 mov rax, qword ptr fs:[0]
0132C53C c5fa101598dd9408 vmovss xmm2, dword ptr [rip + 0x894dd98]
0132C544 c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C549 c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
0132C54F 48be0000000000010000 movabs rsi, 0x10000000000
0132C559 48bf1000000010000000 movabs rdi, 0x1000000010
0132C563 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132C56A 4101c6 add r14d, eax
0132C56D 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132C573 e9c268ffff jmp 0x1322e3a
0132C578 c5fa111c24 vmovss dword ptr [rsp], xmm3
0132C57D e87e3acdfe call 0
0132C582 64488b042500000000 mov rax, qword ptr fs:[0]
0132C58B c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C590 c5fa101544dd9408 vmovss xmm2, dword ptr [rip + 0x894dd44]
0132C598 48bf1000000010000000 movabs rdi, 0x1000000010
0132C5A2 48be0000000000010000 movabs rsi, 0x10000000000
0132C5AC 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132C5B4 0f84cc68ffff je 0x1322e86
0132C5BA e8413acdfe call 0
0132C5BF 64488b042500000000 mov rax, qword ptr fs:[0]
0132C5C8 c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C5CD c5fa101507dd9408 vmovss xmm2, dword ptr [rip + 0x894dd07]
0132C5D5 48bf1000000010000000 movabs rdi, 0x1000000010
0132C5DF 48be0000000000010000 movabs rsi, 0x10000000000
0132C5E9 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132C5F0 e98d68ffff jmp 0x1322e82
0132C5F5 c5fa111c24 vmovss dword ptr [rsp], xmm3
0132C5FA e8013acdfe call 0
0132C5FF 64488b042500000000 mov rax, qword ptr fs:[0]
0132C608 c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C60D c5fa1015c7dc9408 vmovss xmm2, dword ptr [rip + 0x894dcc7]
0132C615 48bf1000000010000000 movabs rdi, 0x1000000010
0132C61F 48be0000000000010000 movabs rsi, 0x10000000000
0132C629 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132C631 0f847668ffff je 0x1322ead
0132C637 e8c439cdfe call 0
0132C63C 64488b042500000000 mov rax, qword ptr fs:[0]
0132C645 c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C64A c5fa10158adc9408 vmovss xmm2, dword ptr [rip + 0x894dc8a]
0132C652 48bf1000000010000000 movabs rdi, 0x1000000010
0132C65C 48be0000000000010000 movabs rsi, 0x10000000000
0132C666 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132C66D 48097020 or qword ptr [rax + 0x20], rsi
0132C671 e93768ffff jmp 0x1322ead
0132C676 c5fa111c24 vmovss dword ptr [rsp], xmm3
0132C67B e88039cdfe call 0
0132C680 c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C685 c5fa10154fdc9408 vmovss xmm2, dword ptr [rip + 0x894dc4f]
0132C68D 48bf1000000010000000 movabs rdi, 0x1000000010
0132C697 48be0000000000010000 movabs rsi, 0x10000000000
0132C6A1 e91568ffff jmp 0x1322ebb
0132C6A6 48833d2ad60b0900 cmp qword ptr [rip + 0x90bd62a], 0
0132C6AE c5fa111c24 vmovss dword ptr [rsp], xmm3
0132C6B3 7405 je 0x132c6ba
0132C6B5 e84639cdfe call 0
0132C6BA 64488b042500000000 mov rax, qword ptr fs:[0]
0132C6C3 48833d05d60b0900 cmp qword ptr [rip + 0x90bd605], 0
0132C6CB 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132C6D3 7405 je 0x132c6da
0132C6D5 e82639cdfe call 0
0132C6DA 64488b042500000000 mov rax, qword ptr fs:[0]
0132C6E3 488d1d16a3d00a lea rbx, [rip + 0xad0a316]
0132C6EA 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132C6F1 4101c6 add r14d, eax
0132C6F4 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132C6F9 48833dd7d50b0900 cmp qword ptr [rip + 0x90bd5d7], 0
0132C701 7405 je 0x132c708
0132C703 e8f838cdfe call 0
0132C708 64488b042500000000 mov rax, qword ptr fs:[0]
0132C711 48833db7d50b0900 cmp qword ptr [rip + 0x90bd5b7], 0
0132C719 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132C721 7405 je 0x132c728
0132C723 e8d838cdfe call 0
0132C728 64488b042500000000 mov rax, qword ptr fs:[0]
0132C731 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132C738 4101c6 add r14d, eax
0132C73B 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132C741 48833d8fd50b0900 cmp qword ptr [rip + 0x90bd58f], 0
0132C749 7405 je 0x132c750
0132C74B e8b038cdfe call 0
0132C750 64488b042500000000 mov rax, qword ptr fs:[0]
0132C759 48833d6fd50b0900 cmp qword ptr [rip + 0x90bd56f], 0
0132C761 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132C769 7405 je 0x132c770
0132C76B e89038cdfe call 0
0132C770 64488b042500000000 mov rax, qword ptr fs:[0]
0132C779 c5fa10155bdb9408 vmovss xmm2, dword ptr [rip + 0x894db5b]
0132C781 c5fa101c24 vmovss xmm3, dword ptr [rsp]
0132C786 48be0000000000010000 movabs rsi, 0x10000000000
0132C790 48bf1000000010000000 movabs rdi, 0x1000000010
0132C79A 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132C7A1 4101c6 add r14d, eax
0132C7A4 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132C7AA e95967ffff jmp 0x1322f08
0132C7AF e84c38cdfe call 0
0132C7B4 64488b042500000000 mov rax, qword ptr fs:[0]
0132C7BD c5fa101517db9408 vmovss xmm2, dword ptr [rip + 0x894db17]
0132C7C5 48bf1000000010000000 movabs rdi, 0x1000000010
0132C7CF 48be0000000000010000 movabs rsi, 0x10000000000
0132C7D9 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132C7E1 0f846d67ffff je 0x1322f54
0132C7E7 e81438cdfe call 0
0132C7EC 64488b042500000000 mov rax, qword ptr fs:[0]
0132C7F5 c5fa1015dfda9408 vmovss xmm2, dword ptr [rip + 0x894dadf]
0132C7FD 48bf1000000010000000 movabs rdi, 0x1000000010
0132C807 48be0000000000010000 movabs rsi, 0x10000000000
0132C811 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132C818 e93367ffff jmp 0x1322f50
0132C81D e8de37cdfe call 0
0132C822 64488b042500000000 mov rax, qword ptr fs:[0]
0132C82B c5fa1015a9da9408 vmovss xmm2, dword ptr [rip + 0x894daa9]
0132C833 48bf1000000010000000 movabs rdi, 0x1000000010
0132C83D 48be0000000000010000 movabs rsi, 0x10000000000
0132C847 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132C84F 0f842667ffff je 0x1322f7b
0132C855 e8a637cdfe call 0
0132C85A 64488b042500000000 mov rax, qword ptr fs:[0]
0132C863 c5fa101571da9408 vmovss xmm2, dword ptr [rip + 0x894da71]
0132C86B 48bf1000000010000000 movabs rdi, 0x1000000010
0132C875 48be0000000000010000 movabs rsi, 0x10000000000
0132C87F 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132C886 48097020 or qword ptr [rax + 0x20], rsi
0132C88A e9ec66ffff jmp 0x1322f7b
0132C88F e86c37cdfe call 0
0132C894 c5fa101540da9408 vmovss xmm2, dword ptr [rip + 0x894da40]
0132C89C 48bf1000000010000000 movabs rdi, 0x1000000010
0132C8A6 48be0000000000010000 movabs rsi, 0x10000000000
0132C8B0 e9d466ffff jmp 0x1322f89
0132C8B5 48833d1bd40b0900 cmp qword ptr [rip + 0x90bd41b], 0
0132C8BD 7405 je 0x132c8c4
0132C8BF e83c37cdfe call 0
0132C8C4 64488b042500000000 mov rax, qword ptr fs:[0]
0132C8CD 48833dfbd30b0900 cmp qword ptr [rip + 0x90bd3fb], 0
0132C8D5 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132C8DD 7405 je 0x132c8e4
0132C8DF e81c37cdfe call 0
0132C8E4 64488b042500000000 mov rax, qword ptr fs:[0]
0132C8ED 488d1d0ca1d00a lea rbx, [rip + 0xad0a10c]
0132C8F4 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132C8FB 4101c6 add r14d, eax
0132C8FE 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132C903 48833dcdd30b0900 cmp qword ptr [rip + 0x90bd3cd], 0
0132C90B 7405 je 0x132c912
0132C90D e8ee36cdfe call 0
0132C912 64488b042500000000 mov rax, qword ptr fs:[0]
0132C91B 48833dadd30b0900 cmp qword ptr [rip + 0x90bd3ad], 0
0132C923 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132C92B 7405 je 0x132c932
0132C92D e8ce36cdfe call 0
0132C932 64488b042500000000 mov rax, qword ptr fs:[0]
0132C93B 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132C942 4101c6 add r14d, eax
0132C945 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132C94B 48833d85d30b0900 cmp qword ptr [rip + 0x90bd385], 0
0132C953 7405 je 0x132c95a
0132C955 e8a636cdfe call 0
0132C95A 64488b042500000000 mov rax, qword ptr fs:[0]
0132C963 48833d65d30b0900 cmp qword ptr [rip + 0x90bd365], 0
0132C96B 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132C973 7405 je 0x132c97a
0132C975 e88636cdfe call 0
0132C97A 64488b042500000000 mov rax, qword ptr fs:[0]
0132C983 c5fa101551d99408 vmovss xmm2, dword ptr [rip + 0x894d951]
0132C98B 48be0000000000010000 movabs rsi, 0x10000000000
0132C995 48bf1000000010000000 movabs rdi, 0x1000000010
0132C99F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132C9A6 4101c6 add r14d, eax
0132C9A9 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132C9AF e92266ffff jmp 0x1322fd6
0132C9B4 e84736cdfe call 0
0132C9B9 64488b042500000000 mov rax, qword ptr fs:[0]
0132C9C2 c5fa101512d99408 vmovss xmm2, dword ptr [rip + 0x894d912]
0132C9CA 48bf1000000010000000 movabs rdi, 0x1000000010
0132C9D4 48be0000000000010000 movabs rsi, 0x10000000000
0132C9DE 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132C9E6 0f843e66ffff je 0x132302a
0132C9EC e80f36cdfe call 0
0132C9F1 64488b042500000000 mov rax, qword ptr fs:[0]
0132C9FA c5fa1015dad89408 vmovss xmm2, dword ptr [rip + 0x894d8da]
0132CA02 48bf1000000010000000 movabs rdi, 0x1000000010
0132CA0C 48be0000000000010000 movabs rsi, 0x10000000000
0132CA16 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132CA1D e90466ffff jmp 0x1323026
0132CA22 e8d935cdfe call 0
0132CA27 64488b042500000000 mov rax, qword ptr fs:[0]
0132CA30 c5fa1015a4d89408 vmovss xmm2, dword ptr [rip + 0x894d8a4]
0132CA38 48bf1000000010000000 movabs rdi, 0x1000000010
0132CA42 48be0000000000010000 movabs rsi, 0x10000000000
0132CA4C 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132CA54 0f84f765ffff je 0x1323051
0132CA5A e8a135cdfe call 0
0132CA5F 64488b042500000000 mov rax, qword ptr fs:[0]
0132CA68 c5fa10156cd89408 vmovss xmm2, dword ptr [rip + 0x894d86c]
0132CA70 48bf1000000010000000 movabs rdi, 0x1000000010
0132CA7A 48be0000000000010000 movabs rsi, 0x10000000000
0132CA84 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132CA8B 48097020 or qword ptr [rax + 0x20], rsi
0132CA8F e9bd65ffff jmp 0x1323051
0132CA94 e86735cdfe call 0
0132CA99 c5fa10153bd89408 vmovss xmm2, dword ptr [rip + 0x894d83b]
0132CAA1 48bf1000000010000000 movabs rdi, 0x1000000010
0132CAAB 48be0000000000010000 movabs rsi, 0x10000000000
0132CAB5 e9a565ffff jmp 0x132305f
0132CABA 48833d16d20b0900 cmp qword ptr [rip + 0x90bd216], 0
0132CAC2 7405 je 0x132cac9
0132CAC4 e83735cdfe call 0
0132CAC9 64488b042500000000 mov rax, qword ptr fs:[0]
0132CAD2 48833df6d10b0900 cmp qword ptr [rip + 0x90bd1f6], 0
0132CADA 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132CAE2 7405 je 0x132cae9
0132CAE4 e81735cdfe call 0
0132CAE9 64488b042500000000 mov rax, qword ptr fs:[0]
0132CAF2 488d1d079fd00a lea rbx, [rip + 0xad09f07]
0132CAF9 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132CB00 4101c6 add r14d, eax
0132CB03 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132CB08 48833dc8d10b0900 cmp qword ptr [rip + 0x90bd1c8], 0
0132CB10 7405 je 0x132cb17
0132CB12 e8e934cdfe call 0
0132CB17 64488b042500000000 mov rax, qword ptr fs:[0]
0132CB20 48833da8d10b0900 cmp qword ptr [rip + 0x90bd1a8], 0
0132CB28 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132CB30 7405 je 0x132cb37
0132CB32 e8c934cdfe call 0
0132CB37 64488b042500000000 mov rax, qword ptr fs:[0]
0132CB40 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132CB47 4101c6 add r14d, eax
0132CB4A 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132CB50 48833d80d10b0900 cmp qword ptr [rip + 0x90bd180], 0
0132CB58 7405 je 0x132cb5f
0132CB5A e8a134cdfe call 0
0132CB5F 64488b042500000000 mov rax, qword ptr fs:[0]
0132CB68 48833d60d10b0900 cmp qword ptr [rip + 0x90bd160], 0
0132CB70 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132CB78 7405 je 0x132cb7f
0132CB7A e88134cdfe call 0
0132CB7F 64488b042500000000 mov rax, qword ptr fs:[0]
0132CB88 c5fa10154cd79408 vmovss xmm2, dword ptr [rip + 0x894d74c]
0132CB90 48be0000000000010000 movabs rsi, 0x10000000000
0132CB9A 48bf1000000010000000 movabs rdi, 0x1000000010
0132CBA4 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132CBAB 4101c6 add r14d, eax
0132CBAE 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132CBB4 e9f364ffff jmp 0x13230ac
0132CBB9 e84234cdfe call 0
0132CBBE 64488b042500000000 mov rax, qword ptr fs:[0]
0132CBC7 c5fa10150dd79408 vmovss xmm2, dword ptr [rip + 0x894d70d]
0132CBCF 48bf1000000010000000 movabs rdi, 0x1000000010
0132CBD9 48be0000000000010000 movabs rsi, 0x10000000000
0132CBE3 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132CBEB 0f841565ffff je 0x1323106
0132CBF1 e80a34cdfe call 0
0132CBF6 64488b042500000000 mov rax, qword ptr fs:[0]
0132CBFF c5fa1015d5d69408 vmovss xmm2, dword ptr [rip + 0x894d6d5]
0132CC07 48bf1000000010000000 movabs rdi, 0x1000000010
0132CC11 48be0000000000010000 movabs rsi, 0x10000000000
0132CC1B 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132CC22 e9db64ffff jmp 0x1323102
0132CC27 e8d433cdfe call 0
0132CC2C 64488b042500000000 mov rax, qword ptr fs:[0]
0132CC35 c5fa10159fd69408 vmovss xmm2, dword ptr [rip + 0x894d69f]
0132CC3D 48bf1000000010000000 movabs rdi, 0x1000000010
0132CC47 48be0000000000010000 movabs rsi, 0x10000000000
0132CC51 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132CC59 0f84ce64ffff je 0x132312d
0132CC5F e89c33cdfe call 0
0132CC64 64488b042500000000 mov rax, qword ptr fs:[0]
0132CC6D c5fa101567d69408 vmovss xmm2, dword ptr [rip + 0x894d667]
0132CC75 48bf1000000010000000 movabs rdi, 0x1000000010
0132CC7F 48be0000000000010000 movabs rsi, 0x10000000000
0132CC89 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132CC90 48097020 or qword ptr [rax + 0x20], rsi
0132CC94 e99464ffff jmp 0x132312d
0132CC99 e86233cdfe call 0
0132CC9E c5fa101536d69408 vmovss xmm2, dword ptr [rip + 0x894d636]
0132CCA6 48bf1000000010000000 movabs rdi, 0x1000000010
0132CCB0 48be0000000000010000 movabs rsi, 0x10000000000
0132CCBA e97c64ffff jmp 0x132313b
0132CCBF 48833d11d00b0900 cmp qword ptr [rip + 0x90bd011], 0
0132CCC7 7405 je 0x132ccce
0132CCC9 e83233cdfe call 0
0132CCCE 64488b042500000000 mov rax, qword ptr fs:[0]
0132CCD7 48833df1cf0b0900 cmp qword ptr [rip + 0x90bcff1], 0
0132CCDF 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132CCE7 7405 je 0x132ccee
0132CCE9 e81233cdfe call 0
0132CCEE 64488b042500000000 mov rax, qword ptr fs:[0]
0132CCF7 4c8d35029dd00a lea r14, [rip + 0xad09d02]
0132CCFE 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132CD05 4101c4 add r12d, eax
0132CD08 43800ca610 or byte ptr [r14 + r12*4], 0x10
0132CD0D 48833dc3cf0b0900 cmp qword ptr [rip + 0x90bcfc3], 0
0132CD15 7405 je 0x132cd1c
0132CD17 e8e432cdfe call 0
0132CD1C 64488b042500000000 mov rax, qword ptr fs:[0]
0132CD25 48833da3cf0b0900 cmp qword ptr [rip + 0x90bcfa3], 0
0132CD2D 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132CD35 7405 je 0x132cd3c
0132CD37 e8c432cdfe call 0
0132CD3C 64488b042500000000 mov rax, qword ptr fs:[0]
0132CD45 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132CD4C 4101c4 add r12d, eax
0132CD4F 43804ca61410 or byte ptr [r14 + r12*4 + 0x14], 0x10
0132CD55 48833d7bcf0b0900 cmp qword ptr [rip + 0x90bcf7b], 0
0132CD5D 7405 je 0x132cd64
0132CD5F e89c32cdfe call 0
0132CD64 64488b042500000000 mov rax, qword ptr fs:[0]
0132CD6D 48833d5bcf0b0900 cmp qword ptr [rip + 0x90bcf5b], 0
0132CD75 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132CD7D 7405 je 0x132cd84
0132CD7F e87c32cdfe call 0
0132CD84 64488b042500000000 mov rax, qword ptr fs:[0]
0132CD8D c5fa101547d59408 vmovss xmm2, dword ptr [rip + 0x894d547]
0132CD95 48be0000000000010000 movabs rsi, 0x10000000000
0132CD9F 48bf1000000010000000 movabs rdi, 0x1000000010
0132CDA9 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132CDB0 4101c4 add r12d, eax
0132CDB3 43804ca62810 or byte ptr [r14 + r12*4 + 0x28], 0x10
0132CDB9 e9ca63ffff jmp 0x1323188
0132CDBE e83d32cdfe call 0
0132CDC3 64488b042500000000 mov rax, qword ptr fs:[0]
0132CDCC 48bf1000000010000000 movabs rdi, 0x1000000010
0132CDD6 48be0000000000010000 movabs rsi, 0x10000000000
0132CDE0 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132CDE8 0f842c64ffff je 0x132321a
0132CDEE e80d32cdfe call 0
0132CDF3 64488b042500000000 mov rax, qword ptr fs:[0]
0132CDFC 48bf1000000010000000 movabs rdi, 0x1000000010
0132CE06 48be0000000000010000 movabs rsi, 0x10000000000
0132CE10 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132CE17 e9fa63ffff jmp 0x1323216
0132CE1C e8df31cdfe call 0
0132CE21 64488b042500000000 mov rax, qword ptr fs:[0]
0132CE2A 48bf1000000010000000 movabs rdi, 0x1000000010
0132CE34 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132CE3C 0f84ff63ffff je 0x1323241
0132CE42 e8b931cdfe call 0
0132CE47 64488b042500000000 mov rax, qword ptr fs:[0]
0132CE50 48bf1000000010000000 movabs rdi, 0x1000000010
0132CE5A 48be0000000000010000 movabs rsi, 0x10000000000
0132CE64 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132CE6B 48097020 or qword ptr [rax + 0x20], rsi
0132CE6F e9cd63ffff jmp 0x1323241
0132CE74 e88731cdfe call 0
0132CE79 48bf1000000010000000 movabs rdi, 0x1000000010
0132CE83 e9c763ffff jmp 0x132324f
0132CE88 48833d48ce0b0900 cmp qword ptr [rip + 0x90bce48], 0
0132CE90 7405 je 0x132ce97
0132CE92 e86931cdfe call 0
0132CE97 64488b042500000000 mov rax, qword ptr fs:[0]
0132CEA0 48833d28ce0b0900 cmp qword ptr [rip + 0x90bce28], 0
0132CEA8 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132CEB0 7405 je 0x132ceb7
0132CEB2 e84931cdfe call 0
0132CEB7 64488b042500000000 mov rax, qword ptr fs:[0]
0132CEC0 4c8d35399bd00a lea r14, [rip + 0xad09b39]
0132CEC7 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132CECE 4101c4 add r12d, eax
0132CED1 43800ca610 or byte ptr [r14 + r12*4], 0x10
0132CED6 48833dfacd0b0900 cmp qword ptr [rip + 0x90bcdfa], 0
0132CEDE 7405 je 0x132cee5
0132CEE0 e81b31cdfe call 0
0132CEE5 64488b042500000000 mov rax, qword ptr fs:[0]
0132CEEE 48833ddacd0b0900 cmp qword ptr [rip + 0x90bcdda], 0
0132CEF6 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132CEFE 7405 je 0x132cf05
0132CF00 e8fb30cdfe call 0
0132CF05 64488b042500000000 mov rax, qword ptr fs:[0]
0132CF0E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132CF15 4101c4 add r12d, eax
0132CF18 43804ca61410 or byte ptr [r14 + r12*4 + 0x14], 0x10
0132CF1E 48833db2cd0b0900 cmp qword ptr [rip + 0x90bcdb2], 0
0132CF26 7405 je 0x132cf2d
0132CF28 e8d330cdfe call 0
0132CF2D 64488b042500000000 mov rax, qword ptr fs:[0]
0132CF36 48833d92cd0b0900 cmp qword ptr [rip + 0x90bcd92], 0
0132CF3E 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132CF46 7405 je 0x132cf4d
0132CF48 e8b330cdfe call 0
0132CF4D 64488b042500000000 mov rax, qword ptr fs:[0]
0132CF56 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132CF5D 4101c4 add r12d, eax
0132CF60 43804ca62810 or byte ptr [r14 + r12*4 + 0x28], 0x10
0132CF66 e93163ffff jmp 0x132329c
0132CF6B c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
0132CF71 c5fa115c2460 vmovss dword ptr [rsp + 0x60], xmm3
0132CF77 c5fa11642450 vmovss dword ptr [rsp + 0x50], xmm4
0132CF7D c5fa11ac24c0000000 vmovss dword ptr [rsp + 0xc0], xmm5
0132CF86 c5fa11b424a0000000 vmovss dword ptr [rsp + 0xa0], xmm6
0132CF8F c5fa11bc2400010000 vmovss dword ptr [rsp + 0x100], xmm7
0132CF98 c57a11842490000000 vmovss dword ptr [rsp + 0x90], xmm8
0132CFA1 c57a118c2440010000 vmovss dword ptr [rsp + 0x140], xmm9
0132CFAA c57a11942420010000 vmovss dword ptr [rsp + 0x120], xmm10
0132CFB3 c57a119c2430010000 vmovss dword ptr [rsp + 0x130], xmm11
0132CFBC c57a11a42400020000 vmovss dword ptr [rsp + 0x200], xmm12
0132CFC5 e83630cdfe call 0
0132CFCA 64488b042500000000 mov rax, qword ptr fs:[0]
0132CFD3 c57a10a42400020000 vmovss xmm12, dword ptr [rsp + 0x200]
0132CFDC c57a109c2430010000 vmovss xmm11, dword ptr [rsp + 0x130]
0132CFE5 c57a10942420010000 vmovss xmm10, dword ptr [rsp + 0x120]
0132CFEE c57a108c2440010000 vmovss xmm9, dword ptr [rsp + 0x140]
0132CFF7 c57a10842490000000 vmovss xmm8, dword ptr [rsp + 0x90]
0132D000 c5fa10bc2400010000 vmovss xmm7, dword ptr [rsp + 0x100]
0132D009 c5fa10b424a0000000 vmovss xmm6, dword ptr [rsp + 0xa0]
0132D012 c5fa10ac24c0000000 vmovss xmm5, dword ptr [rsp + 0xc0]
0132D01B c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132D021 c5fa105c2460 vmovss xmm3, dword ptr [rsp + 0x60]
0132D027 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
0132D02D 48ba1000000010000000 movabs rdx, 0x1000000010
0132D037 48b90000000000010000 movabs rcx, 0x10000000000
0132D041 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132D049 0f842a63ffff je 0x1323379
0132D04F e8ac2fcdfe call 0
0132D054 64488b042500000000 mov rax, qword ptr fs:[0]
0132D05D c57a10a42400020000 vmovss xmm12, dword ptr [rsp + 0x200]
0132D066 c57a109c2430010000 vmovss xmm11, dword ptr [rsp + 0x130]
0132D06F c57a10942420010000 vmovss xmm10, dword ptr [rsp + 0x120]
0132D078 c57a108c2440010000 vmovss xmm9, dword ptr [rsp + 0x140]
0132D081 c57a10842490000000 vmovss xmm8, dword ptr [rsp + 0x90]
0132D08A c5fa10bc2400010000 vmovss xmm7, dword ptr [rsp + 0x100]
0132D093 c5fa10b424a0000000 vmovss xmm6, dword ptr [rsp + 0xa0]
0132D09C c5fa10ac24c0000000 vmovss xmm5, dword ptr [rsp + 0xc0]
0132D0A5 c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132D0AB c5fa105c2460 vmovss xmm3, dword ptr [rsp + 0x60]
0132D0B1 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
0132D0B7 48ba1000000010000000 movabs rdx, 0x1000000010
0132D0C1 48b90000000000010000 movabs rcx, 0x10000000000
0132D0CB 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132D0D2 e99e62ffff jmp 0x1323375
0132D0D7 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
0132D0DD c5fa115c2460 vmovss dword ptr [rsp + 0x60], xmm3
0132D0E3 c5fa11642450 vmovss dword ptr [rsp + 0x50], xmm4
0132D0E9 c5fa11ac24c0000000 vmovss dword ptr [rsp + 0xc0], xmm5
0132D0F2 c5fa11b424a0000000 vmovss dword ptr [rsp + 0xa0], xmm6
0132D0FB c5fa11bc2400010000 vmovss dword ptr [rsp + 0x100], xmm7
0132D104 c57a11842490000000 vmovss dword ptr [rsp + 0x90], xmm8
0132D10D c57a118c2440010000 vmovss dword ptr [rsp + 0x140], xmm9
0132D116 c57a11942420010000 vmovss dword ptr [rsp + 0x120], xmm10
0132D11F c57a119c2430010000 vmovss dword ptr [rsp + 0x130], xmm11
0132D128 c57a11a42400020000 vmovss dword ptr [rsp + 0x200], xmm12
0132D131 e8ca2ecdfe call 0
0132D136 64488b042500000000 mov rax, qword ptr fs:[0]
0132D13F c57a10a42400020000 vmovss xmm12, dword ptr [rsp + 0x200]
0132D148 c57a109c2430010000 vmovss xmm11, dword ptr [rsp + 0x130]
0132D151 c57a10942420010000 vmovss xmm10, dword ptr [rsp + 0x120]
0132D15A c57a108c2440010000 vmovss xmm9, dword ptr [rsp + 0x140]
0132D163 c57a10842490000000 vmovss xmm8, dword ptr [rsp + 0x90]
0132D16C c5fa10bc2400010000 vmovss xmm7, dword ptr [rsp + 0x100]
0132D175 c5fa10b424a0000000 vmovss xmm6, dword ptr [rsp + 0xa0]
0132D17E c5fa10ac24c0000000 vmovss xmm5, dword ptr [rsp + 0xc0]
0132D187 c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132D18D c5fa105c2460 vmovss xmm3, dword ptr [rsp + 0x60]
0132D193 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
0132D199 48ba1000000010000000 movabs rdx, 0x1000000010
0132D1A3 48b90000000000010000 movabs rcx, 0x10000000000
0132D1AD 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132D1B5 0f84e561ffff je 0x13233a0
0132D1BB e8402ecdfe call 0
0132D1C0 64488b042500000000 mov rax, qword ptr fs:[0]
0132D1C9 c57a10a42400020000 vmovss xmm12, dword ptr [rsp + 0x200]
0132D1D2 c57a109c2430010000 vmovss xmm11, dword ptr [rsp + 0x130]
0132D1DB c57a10942420010000 vmovss xmm10, dword ptr [rsp + 0x120]
0132D1E4 c57a108c2440010000 vmovss xmm9, dword ptr [rsp + 0x140]
0132D1ED c57a10842490000000 vmovss xmm8, dword ptr [rsp + 0x90]
0132D1F6 c5fa10bc2400010000 vmovss xmm7, dword ptr [rsp + 0x100]
0132D1FF c5fa10b424a0000000 vmovss xmm6, dword ptr [rsp + 0xa0]
0132D208 c5fa10ac24c0000000 vmovss xmm5, dword ptr [rsp + 0xc0]
0132D211 c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132D217 c5fa105c2460 vmovss xmm3, dword ptr [rsp + 0x60]
0132D21D c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
0132D223 48ba1000000010000000 movabs rdx, 0x1000000010
0132D22D 48b90000000000010000 movabs rcx, 0x10000000000
0132D237 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132D23E 48094820 or qword ptr [rax + 0x20], rcx
0132D242 e95961ffff jmp 0x13233a0
0132D247 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
0132D24D c5fa115c2460 vmovss dword ptr [rsp + 0x60], xmm3
0132D253 c5fa11642450 vmovss dword ptr [rsp + 0x50], xmm4
0132D259 c5fa11ac24c0000000 vmovss dword ptr [rsp + 0xc0], xmm5
0132D262 c5fa11b424a0000000 vmovss dword ptr [rsp + 0xa0], xmm6
0132D26B c5fa11bc2400010000 vmovss dword ptr [rsp + 0x100], xmm7
0132D274 c57a11842490000000 vmovss dword ptr [rsp + 0x90], xmm8
0132D27D c57a118c2440010000 vmovss dword ptr [rsp + 0x140], xmm9
0132D286 c57a11942420010000 vmovss dword ptr [rsp + 0x120], xmm10
0132D28F c57a119c2430010000 vmovss dword ptr [rsp + 0x130], xmm11
0132D298 c57a11a42400020000 vmovss dword ptr [rsp + 0x200], xmm12
0132D2A1 e85a2dcdfe call 0
0132D2A6 c57a10a42400020000 vmovss xmm12, dword ptr [rsp + 0x200]
0132D2AF c57a109c2430010000 vmovss xmm11, dword ptr [rsp + 0x130]
0132D2B8 c57a10942420010000 vmovss xmm10, dword ptr [rsp + 0x120]
0132D2C1 c57a108c2440010000 vmovss xmm9, dword ptr [rsp + 0x140]
0132D2CA c57a10842490000000 vmovss xmm8, dword ptr [rsp + 0x90]
0132D2D3 c5fa10bc2400010000 vmovss xmm7, dword ptr [rsp + 0x100]
0132D2DC c5fa10b424a0000000 vmovss xmm6, dword ptr [rsp + 0xa0]
0132D2E5 c5fa10ac24c0000000 vmovss xmm5, dword ptr [rsp + 0xc0]
0132D2EE c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132D2F4 c5fa105c2460 vmovss xmm3, dword ptr [rsp + 0x60]
0132D2FA c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
0132D300 48ba1000000010000000 movabs rdx, 0x1000000010
0132D30A 48b90000000000010000 movabs rcx, 0x10000000000
0132D314 e99560ffff jmp 0x13233ae
0132D319 48833db7c90b0900 cmp qword ptr [rip + 0x90bc9b7], 0
0132D321 c57a11a42400020000 vmovss dword ptr [rsp + 0x200], xmm12
0132D32A c57a119c2430010000 vmovss dword ptr [rsp + 0x130], xmm11
0132D333 c57a11942420010000 vmovss dword ptr [rsp + 0x120], xmm10
0132D33C c57a118c2440010000 vmovss dword ptr [rsp + 0x140], xmm9
0132D345 c57a11842490000000 vmovss dword ptr [rsp + 0x90], xmm8
0132D34E c5fa11bc2400010000 vmovss dword ptr [rsp + 0x100], xmm7
0132D357 c5fa11b424a0000000 vmovss dword ptr [rsp + 0xa0], xmm6
0132D360 c5fa11ac24c0000000 vmovss dword ptr [rsp + 0xc0], xmm5
0132D369 c5fa11642450 vmovss dword ptr [rsp + 0x50], xmm4
0132D36F c5fa115c2460 vmovss dword ptr [rsp + 0x60], xmm3
0132D375 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
0132D37B 7405 je 0x132d382
0132D37D e87e2ccdfe call 0
0132D382 64488b042500000000 mov rax, qword ptr fs:[0]
0132D38B 48833d3dc90b0900 cmp qword ptr [rip + 0x90bc93d], 0
0132D393 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132D39B 7405 je 0x132d3a2
0132D39D e85e2ccdfe call 0
0132D3A2 64488b042500000000 mov rax, qword ptr fs:[0]
0132D3AB 488d1d4e96d00a lea rbx, [rip + 0xad0964e]
0132D3B2 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132D3B9 4101c6 add r14d, eax
0132D3BC 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132D3C1 48833d0fc90b0900 cmp qword ptr [rip + 0x90bc90f], 0
0132D3C9 7405 je 0x132d3d0
0132D3CB e8302ccdfe call 0
0132D3D0 64488b042500000000 mov rax, qword ptr fs:[0]
0132D3D9 48833defc80b0900 cmp qword ptr [rip + 0x90bc8ef], 0
0132D3E1 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132D3E9 7405 je 0x132d3f0
0132D3EB e8102ccdfe call 0
0132D3F0 64488b042500000000 mov rax, qword ptr fs:[0]
0132D3F9 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132D400 4101c6 add r14d, eax
0132D403 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132D409 48833dc7c80b0900 cmp qword ptr [rip + 0x90bc8c7], 0
0132D411 7405 je 0x132d418
0132D413 e8e82bcdfe call 0
0132D418 64488b042500000000 mov rax, qword ptr fs:[0]
0132D421 48833da7c80b0900 cmp qword ptr [rip + 0x90bc8a7], 0
0132D429 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132D431 7405 je 0x132d438
0132D433 e8c82bcdfe call 0
0132D438 64488b042500000000 mov rax, qword ptr fs:[0]
0132D441 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
0132D447 c5fa105c2460 vmovss xmm3, dword ptr [rsp + 0x60]
0132D44D c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132D453 c5fa10ac24c0000000 vmovss xmm5, dword ptr [rsp + 0xc0]
0132D45C c5fa10b424a0000000 vmovss xmm6, dword ptr [rsp + 0xa0]
0132D465 c5fa10bc2400010000 vmovss xmm7, dword ptr [rsp + 0x100]
0132D46E c57a10842490000000 vmovss xmm8, dword ptr [rsp + 0x90]
0132D477 c57a108c2440010000 vmovss xmm9, dword ptr [rsp + 0x140]
0132D480 c57a10942420010000 vmovss xmm10, dword ptr [rsp + 0x120]
0132D489 c57a109c2430010000 vmovss xmm11, dword ptr [rsp + 0x130]
0132D492 c57a10a42400020000 vmovss xmm12, dword ptr [rsp + 0x200]
0132D49B 48b90000000000010000 movabs rcx, 0x10000000000
0132D4A5 48ba1000000010000000 movabs rdx, 0x1000000010
0132D4AF 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132D4B6 4101c6 add r14d, eax
0132D4B9 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132D4BF e9375fffff jmp 0x13233fb
0132D4C4 e8372bcdfe call 0
0132D4C9 64488b042500000000 mov rax, qword ptr fs:[0]
0132D4D2 48ba1000000010000000 movabs rdx, 0x1000000010
0132D4DC 48b90000000000010000 movabs rcx, 0x10000000000
0132D4E6 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132D4EE 0f849a5fffff je 0x132348e
0132D4F4 e8072bcdfe call 0
0132D4F9 64488b042500000000 mov rax, qword ptr fs:[0]
0132D502 48ba1000000010000000 movabs rdx, 0x1000000010
0132D50C 48b90000000000010000 movabs rcx, 0x10000000000
0132D516 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132D51D e9685fffff jmp 0x132348a
0132D522 e8d92acdfe call 0
0132D527 64488b042500000000 mov rax, qword ptr fs:[0]
0132D530 48ba1000000010000000 movabs rdx, 0x1000000010
0132D53A 48b90000000000010000 movabs rcx, 0x10000000000
0132D544 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132D54C 0f84635fffff je 0x13234b5
0132D552 e8a92acdfe call 0
0132D557 64488b042500000000 mov rax, qword ptr fs:[0]
0132D560 48ba1000000010000000 movabs rdx, 0x1000000010
0132D56A 48b90000000000010000 movabs rcx, 0x10000000000
0132D574 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132D57B 48094820 or qword ptr [rax + 0x20], rcx
0132D57F e9315fffff jmp 0x13234b5
0132D584 e8772acdfe call 0
0132D589 48ba1000000010000000 movabs rdx, 0x1000000010
0132D593 48b90000000000010000 movabs rcx, 0x10000000000
0132D59D e9215fffff jmp 0x13234c3
0132D5A2 48833d2ec70b0900 cmp qword ptr [rip + 0x90bc72e], 0
0132D5AA 7405 je 0x132d5b1
0132D5AC e84f2acdfe call 0
0132D5B1 64488b042500000000 mov rax, qword ptr fs:[0]
0132D5BA 48833d0ec70b0900 cmp qword ptr [rip + 0x90bc70e], 0
0132D5C2 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132D5CA 7405 je 0x132d5d1
0132D5CC e82f2acdfe call 0
0132D5D1 64488b042500000000 mov rax, qword ptr fs:[0]
0132D5DA 488d1d1f94d00a lea rbx, [rip + 0xad0941f]
0132D5E1 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132D5E8 4101c6 add r14d, eax
0132D5EB 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132D5F0 48833de0c60b0900 cmp qword ptr [rip + 0x90bc6e0], 0
0132D5F8 7405 je 0x132d5ff
0132D5FA e8012acdfe call 0
0132D5FF 64488b042500000000 mov rax, qword ptr fs:[0]
0132D608 48833dc0c60b0900 cmp qword ptr [rip + 0x90bc6c0], 0
0132D610 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132D618 7405 je 0x132d61f
0132D61A e8e129cdfe call 0
0132D61F 64488b042500000000 mov rax, qword ptr fs:[0]
0132D628 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132D62F 4101c6 add r14d, eax
0132D632 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132D638 48833d98c60b0900 cmp qword ptr [rip + 0x90bc698], 0
0132D640 7405 je 0x132d647
0132D642 e8b929cdfe call 0
0132D647 64488b042500000000 mov rax, qword ptr fs:[0]
0132D650 48833d78c60b0900 cmp qword ptr [rip + 0x90bc678], 0
0132D658 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132D660 7405 je 0x132d667
0132D662 e89929cdfe call 0
0132D667 64488b042500000000 mov rax, qword ptr fs:[0]
0132D670 48b90000000000010000 movabs rcx, 0x10000000000
0132D67A 48ba1000000010000000 movabs rdx, 0x1000000010
0132D684 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132D68B 4101c6 add r14d, eax
0132D68E 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132D694 e9775effff jmp 0x1323510
0132D699 c5fa10053bcc9408 vmovss xmm0, dword ptr [rip + 0x894cc3b]
0132D6A1 c5f82ec2 vucomiss xmm0, xmm2
0132D6A5 0f829d5effff jb 0x1323548
0132D6AB c5fa100509ea9408 vmovss xmm0, dword ptr [rip + 0x894ea09]
0132D6B3 c4e271a90564039508 vfmadd213ss xmm0, xmm1, dword ptr [rip + 0x8950364]
0132D6BC c5fa100d90cc9408 vmovss xmm1, dword ptr [rip + 0x894cc90]
0132D6C4 e877b2c307 call 0x8f68940
0132D6C9 48ba1000000010000000 movabs rdx, 0x1000000010
0132D6D3 48b90000000000010000 movabs rcx, 0x10000000000
0132D6DD c5e057db vxorps xmm3, xmm3, xmm3
0132D6E1 e9625effff jmp 0x1323548
0132D6E6 c5f2591da2ce9408 vmulss xmm3, xmm1, dword ptr [rip + 0x894cea2]
0132D6EE e9d05effff jmp 0x13235c3
0132D6F3 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
0132D6F9 c5fa115c2460 vmovss dword ptr [rsp + 0x60], xmm3
0132D6FF c5f8296c2450 vmovaps xmmword ptr [rsp + 0x50], xmm5
0132D705 c5fc29a424c0000000 vmovaps ymmword ptr [rsp + 0xc0], ymm4
0132D70E c5fc29b424a0000000 vmovaps ymmword ptr [rsp + 0xa0], ymm6
0132D717 c5f829bc2400010000 vmovaps xmmword ptr [rsp + 0x100], xmm7
0132D720 e8db28cdfe call 0
0132D725 64488b042500000000 mov rax, qword ptr fs:[0]
0132D72E c5f828bc2400010000 vmovaps xmm7, xmmword ptr [rsp + 0x100]
0132D737 c5fc28b424a0000000 vmovaps ymm6, ymmword ptr [rsp + 0xa0]
0132D740 c5fc28a424c0000000 vmovaps ymm4, ymmword ptr [rsp + 0xc0]
0132D749 c5f8286c2450 vmovaps xmm5, xmmword ptr [rsp + 0x50]
0132D74F c5fa105c2460 vmovss xmm3, dword ptr [rsp + 0x60]
0132D755 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
0132D75B 48ba1000000010000000 movabs rdx, 0x1000000010
0132D765 48b90000000000010000 movabs rcx, 0x10000000000
0132D76F 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132D777 0f84b25effff je 0x132362f
0132D77D e87e28cdfe call 0
0132D782 64488b042500000000 mov rax, qword ptr fs:[0]
0132D78B c5f828bc2400010000 vmovaps xmm7, xmmword ptr [rsp + 0x100]
0132D794 c5fc28b424a0000000 vmovaps ymm6, ymmword ptr [rsp + 0xa0]
0132D79D c5fc28a424c0000000 vmovaps ymm4, ymmword ptr [rsp + 0xc0]
0132D7A6 c5f8286c2450 vmovaps xmm5, xmmword ptr [rsp + 0x50]
0132D7AC c5fa105c2460 vmovss xmm3, dword ptr [rsp + 0x60]
0132D7B2 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
0132D7B8 48ba1000000010000000 movabs rdx, 0x1000000010
0132D7C2 48b90000000000010000 movabs rcx, 0x10000000000
0132D7CC 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132D7D3 e9535effff jmp 0x132362b
0132D7D8 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
0132D7DE c5fa115c2460 vmovss dword ptr [rsp + 0x60], xmm3
0132D7E4 c5f8296c2450 vmovaps xmmword ptr [rsp + 0x50], xmm5
0132D7EA c5fc29a424c0000000 vmovaps ymmword ptr [rsp + 0xc0], ymm4
0132D7F3 c5fc29b424a0000000 vmovaps ymmword ptr [rsp + 0xa0], ymm6
0132D7FC c5f829bc2400010000 vmovaps xmmword ptr [rsp + 0x100], xmm7
0132D805 e8f627cdfe call 0
0132D80A 64488b042500000000 mov rax, qword ptr fs:[0]
0132D813 c5f828bc2400010000 vmovaps xmm7, xmmword ptr [rsp + 0x100]
0132D81C c5fc28b424a0000000 vmovaps ymm6, ymmword ptr [rsp + 0xa0]
0132D825 c5fc28a424c0000000 vmovaps ymm4, ymmword ptr [rsp + 0xc0]
0132D82E c5f8286c2450 vmovaps xmm5, xmmword ptr [rsp + 0x50]
0132D834 c5fa105c2460 vmovss xmm3, dword ptr [rsp + 0x60]
0132D83A c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
0132D840 48ba1000000010000000 movabs rdx, 0x1000000010
0132D84A 48b90000000000010000 movabs rcx, 0x10000000000
0132D854 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132D85C 0f84f45dffff je 0x1323656
0132D862 e89927cdfe call 0
0132D867 64488b042500000000 mov rax, qword ptr fs:[0]
0132D870 c5f828bc2400010000 vmovaps xmm7, xmmword ptr [rsp + 0x100]
0132D879 c5fc28b424a0000000 vmovaps ymm6, ymmword ptr [rsp + 0xa0]
0132D882 c5fc28a424c0000000 vmovaps ymm4, ymmword ptr [rsp + 0xc0]
0132D88B c5f8286c2450 vmovaps xmm5, xmmword ptr [rsp + 0x50]
0132D891 c5fa105c2460 vmovss xmm3, dword ptr [rsp + 0x60]
0132D897 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
0132D89D 48ba1000000010000000 movabs rdx, 0x1000000010
0132D8A7 48b90000000000010000 movabs rcx, 0x10000000000
0132D8B1 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132D8B8 48094820 or qword ptr [rax + 0x20], rcx
0132D8BC e9955dffff jmp 0x1323656
0132D8C1 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
0132D8C7 c5fa115c2460 vmovss dword ptr [rsp + 0x60], xmm3
0132D8CD c5f8296c2450 vmovaps xmmword ptr [rsp + 0x50], xmm5
0132D8D3 c5fc29a424c0000000 vmovaps ymmword ptr [rsp + 0xc0], ymm4
0132D8DC c5fc29b424a0000000 vmovaps ymmword ptr [rsp + 0xa0], ymm6
0132D8E5 c5f829bc2400010000 vmovaps xmmword ptr [rsp + 0x100], xmm7
0132D8EE e80d27cdfe call 0
0132D8F3 c5f828bc2400010000 vmovaps xmm7, xmmword ptr [rsp + 0x100]
0132D8FC c5fc28b424a0000000 vmovaps ymm6, ymmword ptr [rsp + 0xa0]
0132D905 c5fc28a424c0000000 vmovaps ymm4, ymmword ptr [rsp + 0xc0]
0132D90E c5f8286c2450 vmovaps xmm5, xmmword ptr [rsp + 0x50]
0132D914 c5fa105c2460 vmovss xmm3, dword ptr [rsp + 0x60]
0132D91A c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
0132D920 48ba1000000010000000 movabs rdx, 0x1000000010
0132D92A 48b90000000000010000 movabs rcx, 0x10000000000
0132D934 e92b5dffff jmp 0x1323664
0132D939 48833d97c30b0900 cmp qword ptr [rip + 0x90bc397], 0
0132D941 c5f829bc2400010000 vmovaps xmmword ptr [rsp + 0x100], xmm7
0132D94A c5fc29b424a0000000 vmovaps ymmword ptr [rsp + 0xa0], ymm6
0132D953 c5fc29a424c0000000 vmovaps ymmword ptr [rsp + 0xc0], ymm4
0132D95C c5f8296c2450 vmovaps xmmword ptr [rsp + 0x50], xmm5
0132D962 c5fa115c2460 vmovss dword ptr [rsp + 0x60], xmm3
0132D968 c5f829542420 vmovaps xmmword ptr [rsp + 0x20], xmm2
0132D96E 7405 je 0x132d975
0132D970 e88b26cdfe call 0
0132D975 64488b042500000000 mov rax, qword ptr fs:[0]
0132D97E 48833d4ac30b0900 cmp qword ptr [rip + 0x90bc34a], 0
0132D986 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132D98E 7405 je 0x132d995
0132D990 e86b26cdfe call 0
0132D995 64488b042500000000 mov rax, qword ptr fs:[0]
0132D99E 488d1d5b90d00a lea rbx, [rip + 0xad0905b]
0132D9A5 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132D9AC 4101c6 add r14d, eax
0132D9AF 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132D9B4 48833d1cc30b0900 cmp qword ptr [rip + 0x90bc31c], 0
0132D9BC 7405 je 0x132d9c3
0132D9BE e83d26cdfe call 0
0132D9C3 64488b042500000000 mov rax, qword ptr fs:[0]
0132D9CC 48833dfcc20b0900 cmp qword ptr [rip + 0x90bc2fc], 0
0132D9D4 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132D9DC 7405 je 0x132d9e3
0132D9DE e81d26cdfe call 0
0132D9E3 64488b042500000000 mov rax, qword ptr fs:[0]
0132D9EC 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132D9F3 4101c6 add r14d, eax
0132D9F6 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132D9FC 48833dd4c20b0900 cmp qword ptr [rip + 0x90bc2d4], 0
0132DA04 7405 je 0x132da0b
0132DA06 e8f525cdfe call 0
0132DA0B 64488b042500000000 mov rax, qword ptr fs:[0]
0132DA14 48833db4c20b0900 cmp qword ptr [rip + 0x90bc2b4], 0
0132DA1C 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132DA24 7405 je 0x132da2b
0132DA26 e8d525cdfe call 0
0132DA2B 64488b042500000000 mov rax, qword ptr fs:[0]
0132DA34 c5f828542420 vmovaps xmm2, xmmword ptr [rsp + 0x20]
0132DA3A c5fa105c2460 vmovss xmm3, dword ptr [rsp + 0x60]
0132DA40 c5f8286c2450 vmovaps xmm5, xmmword ptr [rsp + 0x50]
0132DA46 c5fc28a424c0000000 vmovaps ymm4, ymmword ptr [rsp + 0xc0]
0132DA4F c5fc28b424a0000000 vmovaps ymm6, ymmword ptr [rsp + 0xa0]
0132DA58 c5f828bc2400010000 vmovaps xmm7, xmmword ptr [rsp + 0x100]
0132DA61 48b90000000000010000 movabs rcx, 0x10000000000
0132DA6B 48ba1000000010000000 movabs rdx, 0x1000000010
0132DA75 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132DA7C 4101c6 add r14d, eax
0132DA7F 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132DA85 e9275cffff jmp 0x13236b1
0132DA8A c5f829ac24d0010000 vmovaps xmmword ptr [rsp + 0x1d0], xmm5
0132DA93 c5fc29b424e0020000 vmovaps ymmword ptr [rsp + 0x2e0], ymm6
0132DA9C c5f829bc24c0010000 vmovaps xmmword ptr [rsp + 0x1c0], xmm7
0132DAA5 c578298424b0010000 vmovaps xmmword ptr [rsp + 0x1b0], xmm8
0132DAAE c578298c24a0010000 vmovaps xmmword ptr [rsp + 0x1a0], xmm9
0132DAB7 c57c299424c0030000 vmovaps ymmword ptr [rsp + 0x3c0], ymm10
0132DAC0 c578299c2470020000 vmovaps xmmword ptr [rsp + 0x270], xmm11
0132DAC9 c57829a42460020000 vmovaps xmmword ptr [rsp + 0x260], xmm12
0132DAD2 c57829ac2450020000 vmovaps xmmword ptr [rsp + 0x250], xmm13
0132DADB c57829b424d0020000 vmovaps xmmword ptr [rsp + 0x2d0], xmm14
0132DAE4 c57c29bc2420040000 vmovaps ymmword ptr [rsp + 0x420], ymm15
0132DAED c5f8299c24c0020000 vmovaps xmmword ptr [rsp + 0x2c0], xmm3
0132DAF6 c5fc29942400040000 vmovaps ymmword ptr [rsp + 0x400], ymm2
0132DAFF e8fc24cdfe call 0
0132DB04 64488b042500000000 mov rax, qword ptr fs:[0]
0132DB0D c5fc28942400040000 vmovaps ymm2, ymmword ptr [rsp + 0x400]
0132DB16 c5f8289c24c0020000 vmovaps xmm3, xmmword ptr [rsp + 0x2c0]
0132DB1F c57c28bc2420040000 vmovaps ymm15, ymmword ptr [rsp + 0x420]
0132DB28 c57828b424d0020000 vmovaps xmm14, xmmword ptr [rsp + 0x2d0]
0132DB31 c57828ac2450020000 vmovaps xmm13, xmmword ptr [rsp + 0x250]
0132DB3A c57828a42460020000 vmovaps xmm12, xmmword ptr [rsp + 0x260]
0132DB43 c578289c2470020000 vmovaps xmm11, xmmword ptr [rsp + 0x270]
0132DB4C c57c289424c0030000 vmovaps ymm10, ymmword ptr [rsp + 0x3c0]
0132DB55 c578288c24a0010000 vmovaps xmm9, xmmword ptr [rsp + 0x1a0]
0132DB5E c578288424b0010000 vmovaps xmm8, xmmword ptr [rsp + 0x1b0]
0132DB67 c5f828bc24c0010000 vmovaps xmm7, xmmword ptr [rsp + 0x1c0]
0132DB70 c5fc28b424e0020000 vmovaps ymm6, ymmword ptr [rsp + 0x2e0]
0132DB79 c5f828ac24d0010000 vmovaps xmm5, xmmword ptr [rsp + 0x1d0]
0132DB82 48ba1000000010000000 movabs rdx, 0x1000000010
0132DB8C 48b90000000000010000 movabs rcx, 0x10000000000
0132DB96 c5d857e4 vxorps xmm4, xmm4, xmm4
0132DB9A 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132DBA2 0f84435effff je 0x13239eb
0132DBA8 e85324cdfe call 0
0132DBAD 64488b042500000000 mov rax, qword ptr fs:[0]
0132DBB6 c5fc28942400040000 vmovaps ymm2, ymmword ptr [rsp + 0x400]
0132DBBF c5f8289c24c0020000 vmovaps xmm3, xmmword ptr [rsp + 0x2c0]
0132DBC8 c57c28bc2420040000 vmovaps ymm15, ymmword ptr [rsp + 0x420]
0132DBD1 c57828b424d0020000 vmovaps xmm14, xmmword ptr [rsp + 0x2d0]
0132DBDA c57828ac2450020000 vmovaps xmm13, xmmword ptr [rsp + 0x250]
0132DBE3 c57828a42460020000 vmovaps xmm12, xmmword ptr [rsp + 0x260]
0132DBEC c578289c2470020000 vmovaps xmm11, xmmword ptr [rsp + 0x270]
0132DBF5 c57c289424c0030000 vmovaps ymm10, ymmword ptr [rsp + 0x3c0]
0132DBFE c578288c24a0010000 vmovaps xmm9, xmmword ptr [rsp + 0x1a0]
0132DC07 c578288424b0010000 vmovaps xmm8, xmmword ptr [rsp + 0x1b0]
0132DC10 c5f828bc24c0010000 vmovaps xmm7, xmmword ptr [rsp + 0x1c0]
0132DC19 c5fc28b424e0020000 vmovaps ymm6, ymmword ptr [rsp + 0x2e0]
0132DC22 c5f828ac24d0010000 vmovaps xmm5, xmmword ptr [rsp + 0x1d0]
0132DC2B 48ba1000000010000000 movabs rdx, 0x1000000010
0132DC35 48b90000000000010000 movabs rcx, 0x10000000000
0132DC3F c5d857e4 vxorps xmm4, xmm4, xmm4
0132DC43 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132DC4A e9985dffff jmp 0x13239e7
0132DC4F c5f829ac24d0010000 vmovaps xmmword ptr [rsp + 0x1d0], xmm5
0132DC58 c5fc29b424e0020000 vmovaps ymmword ptr [rsp + 0x2e0], ymm6
0132DC61 c5f829bc24c0010000 vmovaps xmmword ptr [rsp + 0x1c0], xmm7
0132DC6A c578298424b0010000 vmovaps xmmword ptr [rsp + 0x1b0], xmm8
0132DC73 c578298c24a0010000 vmovaps xmmword ptr [rsp + 0x1a0], xmm9
0132DC7C c57c299424c0030000 vmovaps ymmword ptr [rsp + 0x3c0], ymm10
0132DC85 c578299c2470020000 vmovaps xmmword ptr [rsp + 0x270], xmm11
0132DC8E c57829a42460020000 vmovaps xmmword ptr [rsp + 0x260], xmm12
0132DC97 c57829ac2450020000 vmovaps xmmword ptr [rsp + 0x250], xmm13
0132DCA0 c57829b424d0020000 vmovaps xmmword ptr [rsp + 0x2d0], xmm14
0132DCA9 c57c29bc2420040000 vmovaps ymmword ptr [rsp + 0x420], ymm15
0132DCB2 c5f8299c24c0020000 vmovaps xmmword ptr [rsp + 0x2c0], xmm3
0132DCBB c5fc29942400040000 vmovaps ymmword ptr [rsp + 0x400], ymm2
0132DCC4 e83723cdfe call 0
0132DCC9 64488b042500000000 mov rax, qword ptr fs:[0]
0132DCD2 c5fc28942400040000 vmovaps ymm2, ymmword ptr [rsp + 0x400]
0132DCDB c5f8289c24c0020000 vmovaps xmm3, xmmword ptr [rsp + 0x2c0]
0132DCE4 c57c28bc2420040000 vmovaps ymm15, ymmword ptr [rsp + 0x420]
0132DCED c57828b424d0020000 vmovaps xmm14, xmmword ptr [rsp + 0x2d0]
0132DCF6 c57828ac2450020000 vmovaps xmm13, xmmword ptr [rsp + 0x250]
0132DCFF c57828a42460020000 vmovaps xmm12, xmmword ptr [rsp + 0x260]
0132DD08 c578289c2470020000 vmovaps xmm11, xmmword ptr [rsp + 0x270]
0132DD11 c57c289424c0030000 vmovaps ymm10, ymmword ptr [rsp + 0x3c0]
0132DD1A c578288c24a0010000 vmovaps xmm9, xmmword ptr [rsp + 0x1a0]
0132DD23 c578288424b0010000 vmovaps xmm8, xmmword ptr [rsp + 0x1b0]
0132DD2C c5f828bc24c0010000 vmovaps xmm7, xmmword ptr [rsp + 0x1c0]
0132DD35 c5fc28b424e0020000 vmovaps ymm6, ymmword ptr [rsp + 0x2e0]
0132DD3E c5f828ac24d0010000 vmovaps xmm5, xmmword ptr [rsp + 0x1d0]
0132DD47 48ba1000000010000000 movabs rdx, 0x1000000010
0132DD51 48b90000000000010000 movabs rcx, 0x10000000000
0132DD5B c5d857e4 vxorps xmm4, xmm4, xmm4
0132DD5F 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132DD67 0f84a55cffff je 0x1323a12
0132DD6D e88e22cdfe call 0
0132DD72 64488b042500000000 mov rax, qword ptr fs:[0]
0132DD7B c5fc28942400040000 vmovaps ymm2, ymmword ptr [rsp + 0x400]
0132DD84 c5f8289c24c0020000 vmovaps xmm3, xmmword ptr [rsp + 0x2c0]
0132DD8D c57c28bc2420040000 vmovaps ymm15, ymmword ptr [rsp + 0x420]
0132DD96 c57828b424d0020000 vmovaps xmm14, xmmword ptr [rsp + 0x2d0]
0132DD9F c57828ac2450020000 vmovaps xmm13, xmmword ptr [rsp + 0x250]
0132DDA8 c57828a42460020000 vmovaps xmm12, xmmword ptr [rsp + 0x260]
0132DDB1 c578289c2470020000 vmovaps xmm11, xmmword ptr [rsp + 0x270]
0132DDBA c57c289424c0030000 vmovaps ymm10, ymmword ptr [rsp + 0x3c0]
0132DDC3 c578288c24a0010000 vmovaps xmm9, xmmword ptr [rsp + 0x1a0]
0132DDCC c578288424b0010000 vmovaps xmm8, xmmword ptr [rsp + 0x1b0]
0132DDD5 c5f828bc24c0010000 vmovaps xmm7, xmmword ptr [rsp + 0x1c0]
0132DDDE c5fc28b424e0020000 vmovaps ymm6, ymmword ptr [rsp + 0x2e0]
0132DDE7 c5f828ac24d0010000 vmovaps xmm5, xmmword ptr [rsp + 0x1d0]
0132DDF0 48ba1000000010000000 movabs rdx, 0x1000000010
0132DDFA 48b90000000000010000 movabs rcx, 0x10000000000
0132DE04 c5d857e4 vxorps xmm4, xmm4, xmm4
0132DE08 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132DE0F 48094820 or qword ptr [rax + 0x20], rcx
0132DE13 e9fa5bffff jmp 0x1323a12
0132DE18 c5f829ac24d0010000 vmovaps xmmword ptr [rsp + 0x1d0], xmm5
0132DE21 c5fc29b424e0020000 vmovaps ymmword ptr [rsp + 0x2e0], ymm6
0132DE2A c5f829bc24c0010000 vmovaps xmmword ptr [rsp + 0x1c0], xmm7
0132DE33 c578298424b0010000 vmovaps xmmword ptr [rsp + 0x1b0], xmm8
0132DE3C c578298c24a0010000 vmovaps xmmword ptr [rsp + 0x1a0], xmm9
0132DE45 c57c299424c0030000 vmovaps ymmword ptr [rsp + 0x3c0], ymm10
0132DE4E c578299c2470020000 vmovaps xmmword ptr [rsp + 0x270], xmm11
0132DE57 c57829a42460020000 vmovaps xmmword ptr [rsp + 0x260], xmm12
0132DE60 c57829ac2450020000 vmovaps xmmword ptr [rsp + 0x250], xmm13
0132DE69 c57829b424d0020000 vmovaps xmmword ptr [rsp + 0x2d0], xmm14
0132DE72 c57c29bc2420040000 vmovaps ymmword ptr [rsp + 0x420], ymm15
0132DE7B c5f8299c24c0020000 vmovaps xmmword ptr [rsp + 0x2c0], xmm3
0132DE84 c5fc29942400040000 vmovaps ymmword ptr [rsp + 0x400], ymm2
0132DE8D e86e21cdfe call 0
0132DE92 c5fc28942400040000 vmovaps ymm2, ymmword ptr [rsp + 0x400]
0132DE9B c5f8289c24c0020000 vmovaps xmm3, xmmword ptr [rsp + 0x2c0]
0132DEA4 c57c28bc2420040000 vmovaps ymm15, ymmword ptr [rsp + 0x420]
0132DEAD c57828b424d0020000 vmovaps xmm14, xmmword ptr [rsp + 0x2d0]
0132DEB6 c57828ac2450020000 vmovaps xmm13, xmmword ptr [rsp + 0x250]
0132DEBF c57828a42460020000 vmovaps xmm12, xmmword ptr [rsp + 0x260]
0132DEC8 c578289c2470020000 vmovaps xmm11, xmmword ptr [rsp + 0x270]
0132DED1 c57c289424c0030000 vmovaps ymm10, ymmword ptr [rsp + 0x3c0]
0132DEDA c578288c24a0010000 vmovaps xmm9, xmmword ptr [rsp + 0x1a0]
0132DEE3 c578288424b0010000 vmovaps xmm8, xmmword ptr [rsp + 0x1b0]
0132DEEC c5f828bc24c0010000 vmovaps xmm7, xmmword ptr [rsp + 0x1c0]
0132DEF5 c5fc28b424e0020000 vmovaps ymm6, ymmword ptr [rsp + 0x2e0]
0132DEFE c5f828ac24d0010000 vmovaps xmm5, xmmword ptr [rsp + 0x1d0]
0132DF07 48ba1000000010000000 movabs rdx, 0x1000000010
0132DF11 48b90000000000010000 movabs rcx, 0x10000000000
0132DF1B c5d857e4 vxorps xmm4, xmm4, xmm4
0132DF1F e9fc5affff jmp 0x1323a20
0132DF24 48833dacbd0b0900 cmp qword ptr [rip + 0x90bbdac], 0
0132DF2C c5fc29942400040000 vmovaps ymmword ptr [rsp + 0x400], ymm2
0132DF35 c5f8299c24c0020000 vmovaps xmmword ptr [rsp + 0x2c0], xmm3
0132DF3E c57c29bc2420040000 vmovaps ymmword ptr [rsp + 0x420], ymm15
0132DF47 c57829b424d0020000 vmovaps xmmword ptr [rsp + 0x2d0], xmm14
0132DF50 c57829ac2450020000 vmovaps xmmword ptr [rsp + 0x250], xmm13
0132DF59 c57829a42460020000 vmovaps xmmword ptr [rsp + 0x260], xmm12
0132DF62 c578299c2470020000 vmovaps xmmword ptr [rsp + 0x270], xmm11
0132DF6B c57c299424c0030000 vmovaps ymmword ptr [rsp + 0x3c0], ymm10
0132DF74 c578298c24a0010000 vmovaps xmmword ptr [rsp + 0x1a0], xmm9
0132DF7D c578298424b0010000 vmovaps xmmword ptr [rsp + 0x1b0], xmm8
0132DF86 c5f829bc24c0010000 vmovaps xmmword ptr [rsp + 0x1c0], xmm7
0132DF8F c5fc29b424e0020000 vmovaps ymmword ptr [rsp + 0x2e0], ymm6
0132DF98 c5f829ac24d0010000 vmovaps xmmword ptr [rsp + 0x1d0], xmm5
0132DFA1 7405 je 0x132dfa8
0132DFA3 e85820cdfe call 0
0132DFA8 64488b042500000000 mov rax, qword ptr fs:[0]
0132DFB1 48833d17bd0b0900 cmp qword ptr [rip + 0x90bbd17], 0
0132DFB9 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132DFC1 7405 je 0x132dfc8
0132DFC3 e83820cdfe call 0
0132DFC8 64488b042500000000 mov rax, qword ptr fs:[0]
0132DFD1 488d1d288ad00a lea rbx, [rip + 0xad08a28]
0132DFD8 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132DFDF 4101c6 add r14d, eax
0132DFE2 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132DFE7 48833de9bc0b0900 cmp qword ptr [rip + 0x90bbce9], 0
0132DFEF 7405 je 0x132dff6
0132DFF1 e80a20cdfe call 0
0132DFF6 64488b042500000000 mov rax, qword ptr fs:[0]
0132DFFF 48833dc9bc0b0900 cmp qword ptr [rip + 0x90bbcc9], 0
0132E007 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132E00F 7405 je 0x132e016
0132E011 e8ea1fcdfe call 0
0132E016 64488b042500000000 mov rax, qword ptr fs:[0]
0132E01F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132E026 4101c6 add r14d, eax
0132E029 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132E02F 48833da1bc0b0900 cmp qword ptr [rip + 0x90bbca1], 0
0132E037 7405 je 0x132e03e
0132E039 e8c21fcdfe call 0
0132E03E 64488b042500000000 mov rax, qword ptr fs:[0]
0132E047 48833d81bc0b0900 cmp qword ptr [rip + 0x90bbc81], 0
0132E04F 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132E057 7405 je 0x132e05e
0132E059 e8a21fcdfe call 0
0132E05E 64488b042500000000 mov rax, qword ptr fs:[0]
0132E067 c5f828ac24d0010000 vmovaps xmm5, xmmword ptr [rsp + 0x1d0]
0132E070 c5fc28b424e0020000 vmovaps ymm6, ymmword ptr [rsp + 0x2e0]
0132E079 c5f828bc24c0010000 vmovaps xmm7, xmmword ptr [rsp + 0x1c0]
0132E082 c578288424b0010000 vmovaps xmm8, xmmword ptr [rsp + 0x1b0]
0132E08B c578288c24a0010000 vmovaps xmm9, xmmword ptr [rsp + 0x1a0]
0132E094 c57c289424c0030000 vmovaps ymm10, ymmword ptr [rsp + 0x3c0]
0132E09D c578289c2470020000 vmovaps xmm11, xmmword ptr [rsp + 0x270]
0132E0A6 c57828a42460020000 vmovaps xmm12, xmmword ptr [rsp + 0x260]
0132E0AF c57828ac2450020000 vmovaps xmm13, xmmword ptr [rsp + 0x250]
0132E0B8 c57828b424d0020000 vmovaps xmm14, xmmword ptr [rsp + 0x2d0]
0132E0C1 c57c28bc2420040000 vmovaps ymm15, ymmword ptr [rsp + 0x420]
0132E0CA c5f8289c24c0020000 vmovaps xmm3, xmmword ptr [rsp + 0x2c0]
0132E0D3 c5fc28942400040000 vmovaps ymm2, ymmword ptr [rsp + 0x400]
0132E0DC 48b90000000000010000 movabs rcx, 0x10000000000
0132E0E6 48ba1000000010000000 movabs rdx, 0x1000000010
0132E0F0 c5d857e4 vxorps xmm4, xmm4, xmm4
0132E0F4 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132E0FB 4101c6 add r14d, eax
0132E0FE 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132E104 e96459ffff jmp 0x1323a6d
0132E109 c5f97f7c2420 vmovdqa xmmword ptr [rsp + 0x20], xmm7
0132E10F c57a11442460 vmovss dword ptr [rsp + 0x60], xmm8
0132E115 c5fa11642450 vmovss dword ptr [rsp + 0x50], xmm4
0132E11B c5f829ac24c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm5
0132E124 c57a118c24a0000000 vmovss dword ptr [rsp + 0xa0], xmm9
0132E12D c57a11942400010000 vmovss dword ptr [rsp + 0x100], xmm10
0132E136 c5f8299c2490000000 vmovaps xmmword ptr [rsp + 0x90], xmm3
0132E13F c5fa11b42440010000 vmovss dword ptr [rsp + 0x140], xmm6
0132E148 c5fa11942420010000 vmovss dword ptr [rsp + 0x120], xmm2
0132E151 e8aa1ecdfe call 0
0132E156 64488b042500000000 mov rax, qword ptr fs:[0]
0132E15F c5fa10942420010000 vmovss xmm2, dword ptr [rsp + 0x120]
0132E168 c5fa10b42440010000 vmovss xmm6, dword ptr [rsp + 0x140]
0132E171 c5f8289c2490000000 vmovaps xmm3, xmmword ptr [rsp + 0x90]
0132E17A c57a10942400010000 vmovss xmm10, dword ptr [rsp + 0x100]
0132E183 c57a108c24a0000000 vmovss xmm9, dword ptr [rsp + 0xa0]
0132E18C c5f828ac24c0000000 vmovaps xmm5, xmmword ptr [rsp + 0xc0]
0132E195 c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132E19B c57a10442460 vmovss xmm8, dword ptr [rsp + 0x60]
0132E1A1 c5f96f7c2420 vmovdqa xmm7, xmmword ptr [rsp + 0x20]
0132E1A7 48ba1000000010000000 movabs rdx, 0x1000000010
0132E1B1 48b90000000000010000 movabs rcx, 0x10000000000
0132E1BB 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132E1C3 0f84785cffff je 0x1323e41
0132E1C9 e8321ecdfe call 0
0132E1CE 64488b042500000000 mov rax, qword ptr fs:[0]
0132E1D7 c5fa10942420010000 vmovss xmm2, dword ptr [rsp + 0x120]
0132E1E0 c5fa10b42440010000 vmovss xmm6, dword ptr [rsp + 0x140]
0132E1E9 c5f8289c2490000000 vmovaps xmm3, xmmword ptr [rsp + 0x90]
0132E1F2 c57a10942400010000 vmovss xmm10, dword ptr [rsp + 0x100]
0132E1FB c57a108c24a0000000 vmovss xmm9, dword ptr [rsp + 0xa0]
0132E204 c5f828ac24c0000000 vmovaps xmm5, xmmword ptr [rsp + 0xc0]
0132E20D c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132E213 c57a10442460 vmovss xmm8, dword ptr [rsp + 0x60]
0132E219 c5f96f7c2420 vmovdqa xmm7, xmmword ptr [rsp + 0x20]
0132E21F 48ba1000000010000000 movabs rdx, 0x1000000010
0132E229 48b90000000000010000 movabs rcx, 0x10000000000
0132E233 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132E23A e9fe5bffff jmp 0x1323e3d
0132E23F c5f97f7c2420 vmovdqa xmmword ptr [rsp + 0x20], xmm7
0132E245 c57a11442460 vmovss dword ptr [rsp + 0x60], xmm8
0132E24B c5fa11642450 vmovss dword ptr [rsp + 0x50], xmm4
0132E251 c5f829ac24c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm5
0132E25A c57a118c24a0000000 vmovss dword ptr [rsp + 0xa0], xmm9
0132E263 c57a11942400010000 vmovss dword ptr [rsp + 0x100], xmm10
0132E26C c5f8299c2490000000 vmovaps xmmword ptr [rsp + 0x90], xmm3
0132E275 c5fa11b42440010000 vmovss dword ptr [rsp + 0x140], xmm6
0132E27E c5fa11942420010000 vmovss dword ptr [rsp + 0x120], xmm2
0132E287 e8741dcdfe call 0
0132E28C 64488b042500000000 mov rax, qword ptr fs:[0]
0132E295 c5fa10942420010000 vmovss xmm2, dword ptr [rsp + 0x120]
0132E29E c5fa10b42440010000 vmovss xmm6, dword ptr [rsp + 0x140]
0132E2A7 c5f8289c2490000000 vmovaps xmm3, xmmword ptr [rsp + 0x90]
0132E2B0 c57a10942400010000 vmovss xmm10, dword ptr [rsp + 0x100]
0132E2B9 c57a108c24a0000000 vmovss xmm9, dword ptr [rsp + 0xa0]
0132E2C2 c5f828ac24c0000000 vmovaps xmm5, xmmword ptr [rsp + 0xc0]
0132E2CB c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132E2D1 c57a10442460 vmovss xmm8, dword ptr [rsp + 0x60]
0132E2D7 c5f96f7c2420 vmovdqa xmm7, xmmword ptr [rsp + 0x20]
0132E2DD 48ba1000000010000000 movabs rdx, 0x1000000010
0132E2E7 48b90000000000010000 movabs rcx, 0x10000000000
0132E2F1 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132E2F9 0f84695bffff je 0x1323e68
0132E2FF e8fc1ccdfe call 0
0132E304 64488b042500000000 mov rax, qword ptr fs:[0]
0132E30D c5fa10942420010000 vmovss xmm2, dword ptr [rsp + 0x120]
0132E316 c5fa10b42440010000 vmovss xmm6, dword ptr [rsp + 0x140]
0132E31F c5f8289c2490000000 vmovaps xmm3, xmmword ptr [rsp + 0x90]
0132E328 c57a10942400010000 vmovss xmm10, dword ptr [rsp + 0x100]
0132E331 c57a108c24a0000000 vmovss xmm9, dword ptr [rsp + 0xa0]
0132E33A c5f828ac24c0000000 vmovaps xmm5, xmmword ptr [rsp + 0xc0]
0132E343 c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132E349 c57a10442460 vmovss xmm8, dword ptr [rsp + 0x60]
0132E34F c5f96f7c2420 vmovdqa xmm7, xmmword ptr [rsp + 0x20]
0132E355 48ba1000000010000000 movabs rdx, 0x1000000010
0132E35F 48b90000000000010000 movabs rcx, 0x10000000000
0132E369 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132E370 48094820 or qword ptr [rax + 0x20], rcx
0132E374 e9ef5affff jmp 0x1323e68
0132E379 c5f97f7c2420 vmovdqa xmmword ptr [rsp + 0x20], xmm7
0132E37F c57a11442460 vmovss dword ptr [rsp + 0x60], xmm8
0132E385 c5fa11642450 vmovss dword ptr [rsp + 0x50], xmm4
0132E38B c5f829ac24c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm5
0132E394 c57a118c24a0000000 vmovss dword ptr [rsp + 0xa0], xmm9
0132E39D c57a11942400010000 vmovss dword ptr [rsp + 0x100], xmm10
0132E3A6 c5f8299c2490000000 vmovaps xmmword ptr [rsp + 0x90], xmm3
0132E3AF c5fa11b42440010000 vmovss dword ptr [rsp + 0x140], xmm6
0132E3B8 c5fa11942420010000 vmovss dword ptr [rsp + 0x120], xmm2
0132E3C1 e83a1ccdfe call 0
0132E3C6 c5fa10942420010000 vmovss xmm2, dword ptr [rsp + 0x120]
0132E3CF c5fa10b42440010000 vmovss xmm6, dword ptr [rsp + 0x140]
0132E3D8 c5f8289c2490000000 vmovaps xmm3, xmmword ptr [rsp + 0x90]
0132E3E1 c57a10942400010000 vmovss xmm10, dword ptr [rsp + 0x100]
0132E3EA c57a108c24a0000000 vmovss xmm9, dword ptr [rsp + 0xa0]
0132E3F3 c5f828ac24c0000000 vmovaps xmm5, xmmword ptr [rsp + 0xc0]
0132E3FC c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132E402 c57a10442460 vmovss xmm8, dword ptr [rsp + 0x60]
0132E408 c5f96f7c2420 vmovdqa xmm7, xmmword ptr [rsp + 0x20]
0132E40E 48ba1000000010000000 movabs rdx, 0x1000000010
0132E418 48b90000000000010000 movabs rcx, 0x10000000000
0132E422 e94f5affff jmp 0x1323e76
0132E427 48833da9b80b0900 cmp qword ptr [rip + 0x90bb8a9], 0
0132E42F c5fa11942420010000 vmovss dword ptr [rsp + 0x120], xmm2
0132E438 c5fa11b42440010000 vmovss dword ptr [rsp + 0x140], xmm6
0132E441 c5f8299c2490000000 vmovaps xmmword ptr [rsp + 0x90], xmm3
0132E44A c57a11942400010000 vmovss dword ptr [rsp + 0x100], xmm10
0132E453 c57a118c24a0000000 vmovss dword ptr [rsp + 0xa0], xmm9
0132E45C c5f829ac24c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm5
0132E465 c5fa11642450 vmovss dword ptr [rsp + 0x50], xmm4
0132E46B c57a11442460 vmovss dword ptr [rsp + 0x60], xmm8
0132E471 c5f97f7c2420 vmovdqa xmmword ptr [rsp + 0x20], xmm7
0132E477 7405 je 0x132e47e
0132E479 e8821bcdfe call 0
0132E47E 64488b042500000000 mov rax, qword ptr fs:[0]
0132E487 48833d41b80b0900 cmp qword ptr [rip + 0x90bb841], 0
0132E48F 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132E497 7405 je 0x132e49e
0132E499 e8621bcdfe call 0
0132E49E 64488b042500000000 mov rax, qword ptr fs:[0]
0132E4A7 488d1d5285d00a lea rbx, [rip + 0xad08552]
0132E4AE 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132E4B5 4101c6 add r14d, eax
0132E4B8 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132E4BD 48833d13b80b0900 cmp qword ptr [rip + 0x90bb813], 0
0132E4C5 7405 je 0x132e4cc
0132E4C7 e8341bcdfe call 0
0132E4CC 64488b042500000000 mov rax, qword ptr fs:[0]
0132E4D5 48833df3b70b0900 cmp qword ptr [rip + 0x90bb7f3], 0
0132E4DD 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132E4E5 7405 je 0x132e4ec
0132E4E7 e8141bcdfe call 0
0132E4EC 64488b042500000000 mov rax, qword ptr fs:[0]
0132E4F5 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132E4FC 4101c6 add r14d, eax
0132E4FF 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132E505 48833dcbb70b0900 cmp qword ptr [rip + 0x90bb7cb], 0
0132E50D 7405 je 0x132e514
0132E50F e8ec1acdfe call 0
0132E514 64488b042500000000 mov rax, qword ptr fs:[0]
0132E51D 48833dabb70b0900 cmp qword ptr [rip + 0x90bb7ab], 0
0132E525 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132E52D 7405 je 0x132e534
0132E52F e8cc1acdfe call 0
0132E534 64488b042500000000 mov rax, qword ptr fs:[0]
0132E53D c5f96f7c2420 vmovdqa xmm7, xmmword ptr [rsp + 0x20]
0132E543 c57a10442460 vmovss xmm8, dword ptr [rsp + 0x60]
0132E549 c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132E54F c5f828ac24c0000000 vmovaps xmm5, xmmword ptr [rsp + 0xc0]
0132E558 c57a108c24a0000000 vmovss xmm9, dword ptr [rsp + 0xa0]
0132E561 c57a10942400010000 vmovss xmm10, dword ptr [rsp + 0x100]
0132E56A c5f8289c2490000000 vmovaps xmm3, xmmword ptr [rsp + 0x90]
0132E573 c5fa10b42440010000 vmovss xmm6, dword ptr [rsp + 0x140]
0132E57C c5fa10942420010000 vmovss xmm2, dword ptr [rsp + 0x120]
0132E585 48b90000000000010000 movabs rcx, 0x10000000000
0132E58F 48ba1000000010000000 movabs rdx, 0x1000000010
0132E599 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132E5A0 4101c6 add r14d, eax
0132E5A3 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132E5A9 e91559ffff jmp 0x1323ec3
0132E5AE c5fa11057a03de09 vmovss dword ptr [rip + 0x9de037a], xmm0
0132E5B6 c6059ce0050b01 mov byte ptr [rip + 0xb05e09c], 1
0132E5BD e96c59ffff jmp 0x1323f2e
0132E5C2 e8391acdfe call 0
0132E5C7 64488b042500000000 mov rax, qword ptr fs:[0]
0132E5D0 48ba1000000010000000 movabs rdx, 0x1000000010
0132E5DA 48b90000000000010000 movabs rcx, 0x10000000000
0132E5E4 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132E5EC 0f847959ffff je 0x1323f6b
0132E5F2 e8091acdfe call 0
0132E5F7 64488b042500000000 mov rax, qword ptr fs:[0]
0132E600 48ba1000000010000000 movabs rdx, 0x1000000010
0132E60A 48b90000000000010000 movabs rcx, 0x10000000000
0132E614 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132E61B e94759ffff jmp 0x1323f67
0132E620 e8db19cdfe call 0
0132E625 64488b042500000000 mov rax, qword ptr fs:[0]
0132E62E 48ba1000000010000000 movabs rdx, 0x1000000010
0132E638 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132E640 0f844c59ffff je 0x1323f92
0132E646 e8b519cdfe call 0
0132E64B 64488b042500000000 mov rax, qword ptr fs:[0]
0132E654 48ba1000000010000000 movabs rdx, 0x1000000010
0132E65E 48b90000000000010000 movabs rcx, 0x10000000000
0132E668 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132E66F 48094820 or qword ptr [rax + 0x20], rcx
0132E673 e91a59ffff jmp 0x1323f92
0132E678 e88319cdfe call 0
0132E67D 48ba1000000010000000 movabs rdx, 0x1000000010
0132E687 e91459ffff jmp 0x1323fa0
0132E68C 48833d44b60b0900 cmp qword ptr [rip + 0x90bb644], 0
0132E694 7405 je 0x132e69b
0132E696 e86519cdfe call 0
0132E69B 64488b042500000000 mov rax, qword ptr fs:[0]
0132E6A4 48833d24b60b0900 cmp qword ptr [rip + 0x90bb624], 0
0132E6AC 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132E6B4 7405 je 0x132e6bb
0132E6B6 e84519cdfe call 0
0132E6BB 64488b042500000000 mov rax, qword ptr fs:[0]
0132E6C4 488d1d3583d00a lea rbx, [rip + 0xad08335]
0132E6CB 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132E6D2 4101c6 add r14d, eax
0132E6D5 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132E6DA 48833df6b50b0900 cmp qword ptr [rip + 0x90bb5f6], 0
0132E6E2 7405 je 0x132e6e9
0132E6E4 e81719cdfe call 0
0132E6E9 64488b042500000000 mov rax, qword ptr fs:[0]
0132E6F2 48833dd6b50b0900 cmp qword ptr [rip + 0x90bb5d6], 0
0132E6FA 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132E702 7405 je 0x132e709
0132E704 e8f718cdfe call 0
0132E709 64488b042500000000 mov rax, qword ptr fs:[0]
0132E712 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132E719 4101c6 add r14d, eax
0132E71C 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132E722 48833daeb50b0900 cmp qword ptr [rip + 0x90bb5ae], 0
0132E72A 7405 je 0x132e731
0132E72C e8cf18cdfe call 0
0132E731 64488b042500000000 mov rax, qword ptr fs:[0]
0132E73A 48833d8eb50b0900 cmp qword ptr [rip + 0x90bb58e], 0
0132E742 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132E74A 7405 je 0x132e751
0132E74C e8af18cdfe call 0
0132E751 64488b042500000000 mov rax, qword ptr fs:[0]
0132E75A 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132E761 4101c6 add r14d, eax
0132E764 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132E76A e97e58ffff jmp 0x1323fed
0132E76F c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132E775 c5f829542460 vmovaps xmmword ptr [rsp + 0x60], xmm2
0132E77B c5fa11642450 vmovss dword ptr [rsp + 0x50], xmm4
0132E781 e87a18cdfe call 0
0132E786 64488b042500000000 mov rax, qword ptr fs:[0]
0132E78F c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132E795 c5f828542460 vmovaps xmm2, xmmword ptr [rsp + 0x60]
0132E79B c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132E7A1 48ba1000000010000000 movabs rdx, 0x1000000010
0132E7AB 48b90000000000010000 movabs rcx, 0x10000000000
0132E7B5 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132E7BD 0f84e558ffff je 0x13240a8
0132E7C3 e83818cdfe call 0
0132E7C8 64488b042500000000 mov rax, qword ptr fs:[0]
0132E7D1 c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132E7D7 c5f828542460 vmovaps xmm2, xmmword ptr [rsp + 0x60]
0132E7DD c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132E7E3 48ba1000000010000000 movabs rdx, 0x1000000010
0132E7ED 48b90000000000010000 movabs rcx, 0x10000000000
0132E7F7 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132E7FE e9a158ffff jmp 0x13240a4
0132E803 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132E809 c5f829542460 vmovaps xmmword ptr [rsp + 0x60], xmm2
0132E80F c5fa11642450 vmovss dword ptr [rsp + 0x50], xmm4
0132E815 e8e617cdfe call 0
0132E81A 64488b042500000000 mov rax, qword ptr fs:[0]
0132E823 c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132E829 c5f828542460 vmovaps xmm2, xmmword ptr [rsp + 0x60]
0132E82F c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132E835 48ba1000000010000000 movabs rdx, 0x1000000010
0132E83F 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132E847 0f848258ffff je 0x13240cf
0132E84D e8ae17cdfe call 0
0132E852 64488b042500000000 mov rax, qword ptr fs:[0]
0132E85B c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132E861 c5f828542460 vmovaps xmm2, xmmword ptr [rsp + 0x60]
0132E867 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132E86D 48ba1000000010000000 movabs rdx, 0x1000000010
0132E877 48b90000000000010000 movabs rcx, 0x10000000000
0132E881 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132E888 48094820 or qword ptr [rax + 0x20], rcx
0132E88C e93e58ffff jmp 0x13240cf
0132E891 c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132E897 c5f829542460 vmovaps xmmword ptr [rsp + 0x60], xmm2
0132E89D c5fa11642450 vmovss dword ptr [rsp + 0x50], xmm4
0132E8A3 e85817cdfe call 0
0132E8A8 c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132E8AE c5f828542460 vmovaps xmm2, xmmword ptr [rsp + 0x60]
0132E8B4 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132E8BA 48ba1000000010000000 movabs rdx, 0x1000000010
0132E8C4 e91458ffff jmp 0x13240dd
0132E8C9 48833d07b40b0900 cmp qword ptr [rip + 0x90bb407], 0
0132E8D1 c5fa11642450 vmovss dword ptr [rsp + 0x50], xmm4
0132E8D7 c5f829542460 vmovaps xmmword ptr [rsp + 0x60], xmm2
0132E8DD c5fa115c2420 vmovss dword ptr [rsp + 0x20], xmm3
0132E8E3 7405 je 0x132e8ea
0132E8E5 e81617cdfe call 0
0132E8EA 64488b042500000000 mov rax, qword ptr fs:[0]
0132E8F3 48833dd5b30b0900 cmp qword ptr [rip + 0x90bb3d5], 0
0132E8FB 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132E903 7405 je 0x132e90a
0132E905 e8f616cdfe call 0
0132E90A 64488b042500000000 mov rax, qword ptr fs:[0]
0132E913 4c8d35e680d00a lea r14, [rip + 0xad080e6]
0132E91A 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132E921 4101c4 add r12d, eax
0132E924 43800ca610 or byte ptr [r14 + r12*4], 0x10
0132E929 48833da7b30b0900 cmp qword ptr [rip + 0x90bb3a7], 0
0132E931 7405 je 0x132e938
0132E933 e8c816cdfe call 0
0132E938 64488b042500000000 mov rax, qword ptr fs:[0]
0132E941 48833d87b30b0900 cmp qword ptr [rip + 0x90bb387], 0
0132E949 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132E951 7405 je 0x132e958
0132E953 e8a816cdfe call 0
0132E958 64488b042500000000 mov rax, qword ptr fs:[0]
0132E961 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132E968 4101c4 add r12d, eax
0132E96B 43804ca61410 or byte ptr [r14 + r12*4 + 0x14], 0x10
0132E971 48833d5fb30b0900 cmp qword ptr [rip + 0x90bb35f], 0
0132E979 7405 je 0x132e980
0132E97B e88016cdfe call 0
0132E980 64488b042500000000 mov rax, qword ptr fs:[0]
0132E989 48833d3fb30b0900 cmp qword ptr [rip + 0x90bb33f], 0
0132E991 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132E999 7405 je 0x132e9a0
0132E99B e86016cdfe call 0
0132E9A0 64488b042500000000 mov rax, qword ptr fs:[0]
0132E9A9 c5fa105c2420 vmovss xmm3, dword ptr [rsp + 0x20]
0132E9AF c5f828542460 vmovaps xmm2, xmmword ptr [rsp + 0x60]
0132E9B5 c5fa10642450 vmovss xmm4, dword ptr [rsp + 0x50]
0132E9BB 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132E9C2 4101c4 add r12d, eax
0132E9C5 43804ca62810 or byte ptr [r14 + r12*4 + 0x28], 0x10
0132E9CB e95a57ffff jmp 0x132412a
0132E9D0 c5f828a42440010000 vmovaps xmm4, xmmword ptr [rsp + 0x140]
0132E9D9 e9da5affff jmp 0x13244b8
0132E9DE c5fa116c2420 vmovss dword ptr [rsp + 0x20], xmm5
0132E9E4 c5f829742460 vmovaps xmmword ptr [rsp + 0x60], xmm6
0132E9EA c5f8295c2450 vmovaps xmmword ptr [rsp + 0x50], xmm3
0132E9F0 c5f829bc24c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm7
0132E9F9 c578298424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm8
0132EA02 c5f829942400010000 vmovaps xmmword ptr [rsp + 0x100], xmm2
0132EA0B e8f015cdfe call 0
0132EA10 64488b042500000000 mov rax, qword ptr fs:[0]
0132EA19 c5f828942400010000 vmovaps xmm2, xmmword ptr [rsp + 0x100]
0132EA22 c578288424a0000000 vmovaps xmm8, xmmword ptr [rsp + 0xa0]
0132EA2B c5f828bc24c0000000 vmovaps xmm7, xmmword ptr [rsp + 0xc0]
0132EA34 c5f8285c2450 vmovaps xmm3, xmmword ptr [rsp + 0x50]
0132EA3A c5f828742460 vmovaps xmm6, xmmword ptr [rsp + 0x60]
0132EA40 c5fa106c2420 vmovss xmm5, dword ptr [rsp + 0x20]
0132EA46 c57a103d36cd9408 vmovss xmm15, dword ptr [rip + 0x894cd36]
0132EA4E c5fa102586b89408 vmovss xmm4, dword ptr [rip + 0x894b886]
0132EA56 48ba1000000010000000 movabs rdx, 0x1000000010
0132EA60 48b90000000000010000 movabs rcx, 0x10000000000
0132EA6A 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132EA72 0f84d85cffff je 0x1324750
0132EA78 e88315cdfe call 0
0132EA7D 64488b042500000000 mov rax, qword ptr fs:[0]
0132EA86 c5f828942400010000 vmovaps xmm2, xmmword ptr [rsp + 0x100]
0132EA8F c578288424a0000000 vmovaps xmm8, xmmword ptr [rsp + 0xa0]
0132EA98 c5f828bc24c0000000 vmovaps xmm7, xmmword ptr [rsp + 0xc0]
0132EAA1 c5f8285c2450 vmovaps xmm3, xmmword ptr [rsp + 0x50]
0132EAA7 c5f828742460 vmovaps xmm6, xmmword ptr [rsp + 0x60]
0132EAAD c5fa106c2420 vmovss xmm5, dword ptr [rsp + 0x20]
0132EAB3 c57a103dc9cc9408 vmovss xmm15, dword ptr [rip + 0x894ccc9]
0132EABB c5fa102519b89408 vmovss xmm4, dword ptr [rip + 0x894b819]
0132EAC3 48ba1000000010000000 movabs rdx, 0x1000000010
0132EACD 48b90000000000010000 movabs rcx, 0x10000000000
0132EAD7 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132EADE e9695cffff jmp 0x132474c
0132EAE3 c5fa116c2420 vmovss dword ptr [rsp + 0x20], xmm5
0132EAE9 c5f829742460 vmovaps xmmword ptr [rsp + 0x60], xmm6
0132EAEF c5f8295c2450 vmovaps xmmword ptr [rsp + 0x50], xmm3
0132EAF5 c5f829bc24c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm7
0132EAFE c578298424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm8
0132EB07 c5f829942400010000 vmovaps xmmword ptr [rsp + 0x100], xmm2
0132EB10 e8eb14cdfe call 0
0132EB15 64488b042500000000 mov rax, qword ptr fs:[0]
0132EB1E c5f828942400010000 vmovaps xmm2, xmmword ptr [rsp + 0x100]
0132EB27 c578288424a0000000 vmovaps xmm8, xmmword ptr [rsp + 0xa0]
0132EB30 c5f828bc24c0000000 vmovaps xmm7, xmmword ptr [rsp + 0xc0]
0132EB39 c5f8285c2450 vmovaps xmm3, xmmword ptr [rsp + 0x50]
0132EB3F c5f828742460 vmovaps xmm6, xmmword ptr [rsp + 0x60]
0132EB45 c5fa106c2420 vmovss xmm5, dword ptr [rsp + 0x20]
0132EB4B c57a103d31cc9408 vmovss xmm15, dword ptr [rip + 0x894cc31]
0132EB53 c5fa102581b79408 vmovss xmm4, dword ptr [rip + 0x894b781]
0132EB5B 48ba1000000010000000 movabs rdx, 0x1000000010
0132EB65 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132EB6D 0f84045cffff je 0x1324777
0132EB73 e88814cdfe call 0
0132EB78 64488b042500000000 mov rax, qword ptr fs:[0]
0132EB81 c5f828942400010000 vmovaps xmm2, xmmword ptr [rsp + 0x100]
0132EB8A c578288424a0000000 vmovaps xmm8, xmmword ptr [rsp + 0xa0]
0132EB93 c5f828bc24c0000000 vmovaps xmm7, xmmword ptr [rsp + 0xc0]
0132EB9C c5f8285c2450 vmovaps xmm3, xmmword ptr [rsp + 0x50]
0132EBA2 c5f828742460 vmovaps xmm6, xmmword ptr [rsp + 0x60]
0132EBA8 c5fa106c2420 vmovss xmm5, dword ptr [rsp + 0x20]
0132EBAE c57a103dcecb9408 vmovss xmm15, dword ptr [rip + 0x894cbce]
0132EBB6 c5fa10251eb79408 vmovss xmm4, dword ptr [rip + 0x894b71e]
0132EBBE 48ba1000000010000000 movabs rdx, 0x1000000010
0132EBC8 48b90000000000010000 movabs rcx, 0x10000000000
0132EBD2 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132EBD9 48094820 or qword ptr [rax + 0x20], rcx
0132EBDD e9955bffff jmp 0x1324777
0132EBE2 c5fa116c2420 vmovss dword ptr [rsp + 0x20], xmm5
0132EBE8 c5f829742460 vmovaps xmmword ptr [rsp + 0x60], xmm6
0132EBEE c5f8295c2450 vmovaps xmmword ptr [rsp + 0x50], xmm3
0132EBF4 c5f829bc24c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm7
0132EBFD c578298424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm8
0132EC06 c5f829942400010000 vmovaps xmmword ptr [rsp + 0x100], xmm2
0132EC0F e8ec13cdfe call 0
0132EC14 c5f828942400010000 vmovaps xmm2, xmmword ptr [rsp + 0x100]
0132EC1D c578288424a0000000 vmovaps xmm8, xmmword ptr [rsp + 0xa0]
0132EC26 c5f828bc24c0000000 vmovaps xmm7, xmmword ptr [rsp + 0xc0]
0132EC2F c5f8285c2450 vmovaps xmm3, xmmword ptr [rsp + 0x50]
0132EC35 c5f828742460 vmovaps xmm6, xmmword ptr [rsp + 0x60]
0132EC3B c5fa106c2420 vmovss xmm5, dword ptr [rsp + 0x20]
0132EC41 c57a103d3bcb9408 vmovss xmm15, dword ptr [rip + 0x894cb3b]
0132EC49 c5fa10258bb69408 vmovss xmm4, dword ptr [rip + 0x894b68b]
0132EC51 48ba1000000010000000 movabs rdx, 0x1000000010
0132EC5B e9255bffff jmp 0x1324785
0132EC60 48833d70b00b0900 cmp qword ptr [rip + 0x90bb070], 0
0132EC68 c5f829942400010000 vmovaps xmmword ptr [rsp + 0x100], xmm2
0132EC71 c578298424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm8
0132EC7A c5f829bc24c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm7
0132EC83 c5f8295c2450 vmovaps xmmword ptr [rsp + 0x50], xmm3
0132EC89 c5f829742460 vmovaps xmmword ptr [rsp + 0x60], xmm6
0132EC8F c5fa116c2420 vmovss dword ptr [rsp + 0x20], xmm5
0132EC95 7405 je 0x132ec9c
0132EC97 e86413cdfe call 0
0132EC9C 64488b042500000000 mov rax, qword ptr fs:[0]
0132ECA5 48833d23b00b0900 cmp qword ptr [rip + 0x90bb023], 0
0132ECAD 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132ECB5 7405 je 0x132ecbc
0132ECB7 e84413cdfe call 0
0132ECBC 64488b042500000000 mov rax, qword ptr fs:[0]
0132ECC5 488d1d347dd00a lea rbx, [rip + 0xad07d34]
0132ECCC 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132ECD3 4101c6 add r14d, eax
0132ECD6 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132ECDB 48833df5af0b0900 cmp qword ptr [rip + 0x90baff5], 0
0132ECE3 7405 je 0x132ecea
0132ECE5 e81613cdfe call 0
0132ECEA 64488b042500000000 mov rax, qword ptr fs:[0]
0132ECF3 48833dd5af0b0900 cmp qword ptr [rip + 0x90bafd5], 0
0132ECFB 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132ED03 7405 je 0x132ed0a
0132ED05 e8f612cdfe call 0
0132ED0A 64488b042500000000 mov rax, qword ptr fs:[0]
0132ED13 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132ED1A 4101c6 add r14d, eax
0132ED1D 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132ED23 48833dadaf0b0900 cmp qword ptr [rip + 0x90bafad], 0
0132ED2B 7405 je 0x132ed32
0132ED2D e8ce12cdfe call 0
0132ED32 64488b042500000000 mov rax, qword ptr fs:[0]
0132ED3B 48833d8daf0b0900 cmp qword ptr [rip + 0x90baf8d], 0
0132ED43 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132ED4B 7405 je 0x132ed52
0132ED4D e8ae12cdfe call 0
0132ED52 64488b042500000000 mov rax, qword ptr fs:[0]
0132ED5B c5fa102579b59408 vmovss xmm4, dword ptr [rip + 0x894b579]
0132ED63 c57a103d19ca9408 vmovss xmm15, dword ptr [rip + 0x894ca19]
0132ED6B c5fa106c2420 vmovss xmm5, dword ptr [rsp + 0x20]
0132ED71 c5f828742460 vmovaps xmm6, xmmword ptr [rsp + 0x60]
0132ED77 c5f8285c2450 vmovaps xmm3, xmmword ptr [rsp + 0x50]
0132ED7D c5f828bc24c0000000 vmovaps xmm7, xmmword ptr [rsp + 0xc0]
0132ED86 c578288424a0000000 vmovaps xmm8, xmmword ptr [rsp + 0xa0]
0132ED8F c5f828942400010000 vmovaps xmm2, xmmword ptr [rsp + 0x100]
0132ED98 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132ED9F 4101c6 add r14d, eax
0132EDA2 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132EDA8 e9255affff jmp 0x13247d2
0132EDAD 488d05cccd1e0c lea rax, [rip + 0xc1ecdcc]
0132EDB4 e9b75affff jmp 0x1324870
0132EDB9 c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
0132EDBF c5fa11a42400010000 vmovss dword ptr [rsp + 0x100], xmm4
0132EDC8 c5fa11ac2490000000 vmovss dword ptr [rsp + 0x90], xmm5
0132EDD1 c5f829b42440010000 vmovaps xmmword ptr [rsp + 0x140], xmm6
0132EDDA e82112cdfe call 0
0132EDDF 64488b042500000000 mov rax, qword ptr fs:[0]
0132EDE8 c5f828b42440010000 vmovaps xmm6, xmmword ptr [rsp + 0x140]
0132EDF1 c5fa10ac2490000000 vmovss xmm5, dword ptr [rsp + 0x90]
0132EDFA c5fa10a42400010000 vmovss xmm4, dword ptr [rsp + 0x100]
0132EE03 c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
0132EE09 c5fa101dcbb49408 vmovss xmm3, dword ptr [rip + 0x894b4cb]
0132EE11 49b81000000010000000 movabs r8, 0x1000000010
0132EE1B 48bf0000000000010000 movabs rdi, 0x10000000000
0132EE25 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132EE2D 0f84075fffff je 0x1324d3a
0132EE33 e8c811cdfe call 0
0132EE38 64488b042500000000 mov rax, qword ptr fs:[0]
0132EE41 c5f828b42440010000 vmovaps xmm6, xmmword ptr [rsp + 0x140]
0132EE4A c5fa10ac2490000000 vmovss xmm5, dword ptr [rsp + 0x90]
0132EE53 c5fa10a42400010000 vmovss xmm4, dword ptr [rsp + 0x100]
0132EE5C c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
0132EE62 c5fa101d72b49408 vmovss xmm3, dword ptr [rip + 0x894b472]
0132EE6A 49b81000000010000000 movabs r8, 0x1000000010
0132EE74 48bf0000000000010000 movabs rdi, 0x10000000000
0132EE7E 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132EE85 e9ac5effff jmp 0x1324d36
0132EE8A c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
0132EE90 c5fa11a42400010000 vmovss dword ptr [rsp + 0x100], xmm4
0132EE99 c5fa11ac2490000000 vmovss dword ptr [rsp + 0x90], xmm5
0132EEA2 c5f829b42440010000 vmovaps xmmword ptr [rsp + 0x140], xmm6
0132EEAB e85011cdfe call 0
0132EEB0 64488b042500000000 mov rax, qword ptr fs:[0]
0132EEB9 c5f828b42440010000 vmovaps xmm6, xmmword ptr [rsp + 0x140]
0132EEC2 c5fa10ac2490000000 vmovss xmm5, dword ptr [rsp + 0x90]
0132EECB c5fa10a42400010000 vmovss xmm4, dword ptr [rsp + 0x100]
0132EED4 c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
0132EEDA c5fa101dfab39408 vmovss xmm3, dword ptr [rip + 0x894b3fa]
0132EEE2 49b81000000010000000 movabs r8, 0x1000000010
0132EEEC 48bf0000000000010000 movabs rdi, 0x10000000000
0132EEF6 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132EEFE 0f845d5effff je 0x1324d61
0132EF04 e8f710cdfe call 0
0132EF09 64488b042500000000 mov rax, qword ptr fs:[0]
0132EF12 c5f828b42440010000 vmovaps xmm6, xmmword ptr [rsp + 0x140]
0132EF1B c5fa10ac2490000000 vmovss xmm5, dword ptr [rsp + 0x90]
0132EF24 c5fa10a42400010000 vmovss xmm4, dword ptr [rsp + 0x100]
0132EF2D c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
0132EF33 c5fa101da1b39408 vmovss xmm3, dword ptr [rip + 0x894b3a1]
0132EF3B 49b81000000010000000 movabs r8, 0x1000000010
0132EF45 48bf0000000000010000 movabs rdi, 0x10000000000
0132EF4F 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132EF56 48097820 or qword ptr [rax + 0x20], rdi
0132EF5A e9025effff jmp 0x1324d61
0132EF5F c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
0132EF65 c5fa11a42400010000 vmovss dword ptr [rsp + 0x100], xmm4
0132EF6E c5fa11ac2490000000 vmovss dword ptr [rsp + 0x90], xmm5
0132EF77 c5f829b42440010000 vmovaps xmmword ptr [rsp + 0x140], xmm6
0132EF80 e87b10cdfe call 0
0132EF85 c5f828b42440010000 vmovaps xmm6, xmmword ptr [rsp + 0x140]
0132EF8E c5fa10ac2490000000 vmovss xmm5, dword ptr [rsp + 0x90]
0132EF97 c5fa10a42400010000 vmovss xmm4, dword ptr [rsp + 0x100]
0132EFA0 c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
0132EFA6 c5fa101d2eb39408 vmovss xmm3, dword ptr [rip + 0x894b32e]
0132EFAE 49b81000000010000000 movabs r8, 0x1000000010
0132EFB8 48bf0000000000010000 movabs rdi, 0x10000000000
0132EFC2 e9a85dffff jmp 0x1324d6f
0132EFC7 48833d09ad0b0900 cmp qword ptr [rip + 0x90bad09], 0
0132EFCF c5f829b42440010000 vmovaps xmmword ptr [rsp + 0x140], xmm6
0132EFD8 c5fa11ac2490000000 vmovss dword ptr [rsp + 0x90], xmm5
0132EFE1 c5fa11a42400010000 vmovss dword ptr [rsp + 0x100], xmm4
0132EFEA c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
0132EFF0 7405 je 0x132eff7
0132EFF2 e80910cdfe call 0
0132EFF7 64488b042500000000 mov rax, qword ptr fs:[0]
0132F000 48833dc8ac0b0900 cmp qword ptr [rip + 0x90bacc8], 0
0132F008 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132F010 7405 je 0x132f017
0132F012 e8e90fcdfe call 0
0132F017 64488b042500000000 mov rax, qword ptr fs:[0]
0132F020 488d1dd979d00a lea rbx, [rip + 0xad079d9]
0132F027 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132F02E 4101c6 add r14d, eax
0132F031 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132F036 48833d9aac0b0900 cmp qword ptr [rip + 0x90bac9a], 0
0132F03E 7405 je 0x132f045
0132F040 e8bb0fcdfe call 0
0132F045 64488b042500000000 mov rax, qword ptr fs:[0]
0132F04E 48833d7aac0b0900 cmp qword ptr [rip + 0x90bac7a], 0
0132F056 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132F05E 7405 je 0x132f065
0132F060 e89b0fcdfe call 0
0132F065 64488b042500000000 mov rax, qword ptr fs:[0]
0132F06E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132F075 4101c6 add r14d, eax
0132F078 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132F07E 48833d52ac0b0900 cmp qword ptr [rip + 0x90bac52], 0
0132F086 7405 je 0x132f08d
0132F088 e8730fcdfe call 0
0132F08D 64488b042500000000 mov rax, qword ptr fs:[0]
0132F096 48833d32ac0b0900 cmp qword ptr [rip + 0x90bac32], 0
0132F09E 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132F0A6 7405 je 0x132f0ad
0132F0A8 e8530fcdfe call 0
0132F0AD 64488b042500000000 mov rax, qword ptr fs:[0]
0132F0B6 c5fa101d1eb29408 vmovss xmm3, dword ptr [rip + 0x894b21e]
0132F0BE c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
0132F0C4 c5fa10a42400010000 vmovss xmm4, dword ptr [rsp + 0x100]
0132F0CD c5fa10ac2490000000 vmovss xmm5, dword ptr [rsp + 0x90]
0132F0D6 c5f828b42440010000 vmovaps xmm6, xmmword ptr [rsp + 0x140]
0132F0DF 48bf0000000000010000 movabs rdi, 0x10000000000
0132F0E9 49b81000000010000000 movabs r8, 0x1000000010
0132F0F3 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132F0FA 4101c6 add r14d, eax
0132F0FD 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132F103 e9b45cffff jmp 0x1324dbc
0132F108 e8f30ecdfe call 0
0132F10D 64488b042500000000 mov rax, qword ptr fs:[0]
0132F116 c5fa101dbeb19408 vmovss xmm3, dword ptr [rip + 0x894b1be]
0132F11E 49b81000000010000000 movabs r8, 0x1000000010
0132F128 48bf0000000000010000 movabs rdi, 0x10000000000
0132F132 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132F13A 0f840e5dffff je 0x1324e4e
0132F140 e8bb0ecdfe call 0
0132F145 64488b042500000000 mov rax, qword ptr fs:[0]
0132F14E c5fa101d86b19408 vmovss xmm3, dword ptr [rip + 0x894b186]
0132F156 49b81000000010000000 movabs r8, 0x1000000010
0132F160 48bf0000000000010000 movabs rdi, 0x10000000000
0132F16A 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132F171 e9d45cffff jmp 0x1324e4a
0132F176 e8850ecdfe call 0
0132F17B 64488b042500000000 mov rax, qword ptr fs:[0]
0132F184 c5fa101d50b19408 vmovss xmm3, dword ptr [rip + 0x894b150]
0132F18C 49b81000000010000000 movabs r8, 0x1000000010
0132F196 48bf0000000000010000 movabs rdi, 0x10000000000
0132F1A0 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132F1A8 0f84c75cffff je 0x1324e75
0132F1AE e84d0ecdfe call 0
0132F1B3 64488b042500000000 mov rax, qword ptr fs:[0]
0132F1BC c5fa101d18b19408 vmovss xmm3, dword ptr [rip + 0x894b118]
0132F1C4 49b81000000010000000 movabs r8, 0x1000000010
0132F1CE 48bf0000000000010000 movabs rdi, 0x10000000000
0132F1D8 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132F1DF 48097820 or qword ptr [rax + 0x20], rdi
0132F1E3 e98d5cffff jmp 0x1324e75
0132F1E8 e8130ecdfe call 0
0132F1ED c5fa101de7b09408 vmovss xmm3, dword ptr [rip + 0x894b0e7]
0132F1F5 49b81000000010000000 movabs r8, 0x1000000010
0132F1FF 48bf0000000000010000 movabs rdi, 0x10000000000
0132F209 e9755cffff jmp 0x1324e83
0132F20E 48833dc2aa0b0900 cmp qword ptr [rip + 0x90baac2], 0
0132F216 7405 je 0x132f21d
0132F218 e8e30dcdfe call 0
0132F21D 64488b042500000000 mov rax, qword ptr fs:[0]
0132F226 48833da2aa0b0900 cmp qword ptr [rip + 0x90baaa2], 0
0132F22E 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132F236 7405 je 0x132f23d
0132F238 e8c30dcdfe call 0
0132F23D 64488b042500000000 mov rax, qword ptr fs:[0]
0132F246 488d1db377d00a lea rbx, [rip + 0xad077b3]
0132F24D 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132F254 4101c6 add r14d, eax
0132F257 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132F25C 48833d74aa0b0900 cmp qword ptr [rip + 0x90baa74], 0
0132F264 7405 je 0x132f26b
0132F266 e8950dcdfe call 0
0132F26B 64488b042500000000 mov rax, qword ptr fs:[0]
0132F274 48833d54aa0b0900 cmp qword ptr [rip + 0x90baa54], 0
0132F27C 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132F284 7405 je 0x132f28b
0132F286 e8750dcdfe call 0
0132F28B 64488b042500000000 mov rax, qword ptr fs:[0]
0132F294 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132F29B 4101c6 add r14d, eax
0132F29E 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132F2A4 48833d2caa0b0900 cmp qword ptr [rip + 0x90baa2c], 0
0132F2AC 7405 je 0x132f2b3
0132F2AE e84d0dcdfe call 0
0132F2B3 64488b042500000000 mov rax, qword ptr fs:[0]
0132F2BC 48833d0caa0b0900 cmp qword ptr [rip + 0x90baa0c], 0
0132F2C4 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132F2CC 7405 je 0x132f2d3
0132F2CE e82d0dcdfe call 0
0132F2D3 64488b042500000000 mov rax, qword ptr fs:[0]
0132F2DC c5fa101df8af9408 vmovss xmm3, dword ptr [rip + 0x894aff8]
0132F2E4 48bf0000000000010000 movabs rdi, 0x10000000000
0132F2EE 49b81000000010000000 movabs r8, 0x1000000010
0132F2F8 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132F2FF 4101c6 add r14d, eax
0132F302 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132F308 e9c35bffff jmp 0x1324ed0
0132F30D e8ee0ccdfe call 0
0132F312 64488b042500000000 mov rax, qword ptr fs:[0]
0132F31B c5fa101db9af9408 vmovss xmm3, dword ptr [rip + 0x894afb9]
0132F323 49b81000000010000000 movabs r8, 0x1000000010
0132F32D 48bf0000000000010000 movabs rdi, 0x10000000000
0132F337 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132F33F 0f84175cffff je 0x1324f5c
0132F345 e8b60ccdfe call 0
0132F34A 64488b042500000000 mov rax, qword ptr fs:[0]
0132F353 c5fa101d81af9408 vmovss xmm3, dword ptr [rip + 0x894af81]
0132F35B 49b81000000010000000 movabs r8, 0x1000000010
0132F365 48bf0000000000010000 movabs rdi, 0x10000000000
0132F36F 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132F376 e9dd5bffff jmp 0x1324f58
0132F37B e8800ccdfe call 0
0132F380 64488b042500000000 mov rax, qword ptr fs:[0]
0132F389 c5fa101d4baf9408 vmovss xmm3, dword ptr [rip + 0x894af4b]
0132F391 49b81000000010000000 movabs r8, 0x1000000010
0132F39B 48bf0000000000010000 movabs rdi, 0x10000000000
0132F3A5 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132F3AD 0f84d05bffff je 0x1324f83
0132F3B3 e8480ccdfe call 0
0132F3B8 64488b042500000000 mov rax, qword ptr fs:[0]
0132F3C1 c5fa101d13af9408 vmovss xmm3, dword ptr [rip + 0x894af13]
0132F3C9 49b81000000010000000 movabs r8, 0x1000000010
0132F3D3 48bf0000000000010000 movabs rdi, 0x10000000000
0132F3DD 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132F3E4 48097820 or qword ptr [rax + 0x20], rdi
0132F3E8 e9965bffff jmp 0x1324f83
0132F3ED e80e0ccdfe call 0
0132F3F2 c5fa101de2ae9408 vmovss xmm3, dword ptr [rip + 0x894aee2]
0132F3FA 49b81000000010000000 movabs r8, 0x1000000010
0132F404 48bf0000000000010000 movabs rdi, 0x10000000000
0132F40E e97e5bffff jmp 0x1324f91
0132F413 48833dbda80b0900 cmp qword ptr [rip + 0x90ba8bd], 0
0132F41B 7405 je 0x132f422
0132F41D e8de0bcdfe call 0
0132F422 64488b042500000000 mov rax, qword ptr fs:[0]
0132F42B 48833d9da80b0900 cmp qword ptr [rip + 0x90ba89d], 0
0132F433 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132F43B 7405 je 0x132f442
0132F43D e8be0bcdfe call 0
0132F442 64488b042500000000 mov rax, qword ptr fs:[0]
0132F44B 488d1dae75d00a lea rbx, [rip + 0xad075ae]
0132F452 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132F459 4101c6 add r14d, eax
0132F45C 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132F461 48833d6fa80b0900 cmp qword ptr [rip + 0x90ba86f], 0
0132F469 7405 je 0x132f470
0132F46B e8900bcdfe call 0
0132F470 64488b042500000000 mov rax, qword ptr fs:[0]
0132F479 48833d4fa80b0900 cmp qword ptr [rip + 0x90ba84f], 0
0132F481 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132F489 7405 je 0x132f490
0132F48B e8700bcdfe call 0
0132F490 64488b042500000000 mov rax, qword ptr fs:[0]
0132F499 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132F4A0 4101c6 add r14d, eax
0132F4A3 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132F4A9 48833d27a80b0900 cmp qword ptr [rip + 0x90ba827], 0
0132F4B1 7405 je 0x132f4b8
0132F4B3 e8480bcdfe call 0
0132F4B8 64488b042500000000 mov rax, qword ptr fs:[0]
0132F4C1 48833d07a80b0900 cmp qword ptr [rip + 0x90ba807], 0
0132F4C9 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132F4D1 7405 je 0x132f4d8
0132F4D3 e8280bcdfe call 0
0132F4D8 64488b042500000000 mov rax, qword ptr fs:[0]
0132F4E1 c5fa101df3ad9408 vmovss xmm3, dword ptr [rip + 0x894adf3]
0132F4E9 48bf0000000000010000 movabs rdi, 0x10000000000
0132F4F3 49b81000000010000000 movabs r8, 0x1000000010
0132F4FD 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132F504 4101c6 add r14d, eax
0132F507 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132F50D e9cc5affff jmp 0x1324fde
0132F512 4c8d2507a45e09 lea r12, [rip + 0x95ea407]
0132F519 e9375bffff jmp 0x1325055
0132F51E e8dd0acdfe call 0
0132F523 c5fa101db1ad9408 vmovss xmm3, dword ptr [rip + 0x894adb1]
0132F52B 49b81000000010000000 movabs r8, 0x1000000010
0132F535 48bf0000000000010000 movabs rdi, 0x10000000000
0132F53F e9ee5affff jmp 0x1325032
0132F544 e8b70acdfe call 0
0132F549 c5fa101d8bad9408 vmovss xmm3, dword ptr [rip + 0x894ad8b]
0132F551 49b81000000010000000 movabs r8, 0x1000000010
0132F55B 48bf0000000000010000 movabs rdi, 0x10000000000
0132F565 e91a5bffff jmp 0x1325084
0132F56A 8b05acb92b0a mov eax, dword ptr [rip + 0xa2bb9ac]
0132F570 e93b5bffff jmp 0x13250b0
0132F575 e8860acdfe call 0
0132F57A c5fa101d5aad9408 vmovss xmm3, dword ptr [rip + 0x894ad5a]
0132F582 49b81000000010000000 movabs r8, 0x1000000010
0132F58C 48bf0000000000010000 movabs rdi, 0x10000000000
0132F596 e92f5bffff jmp 0x13250ca
0132F59B 8b1553ffc20a mov edx, dword ptr [rip + 0xac2ff53]
0132F5A1 b901000000 mov ecx, 1
0132F5A6 29d1 sub ecx, edx
0132F5A8 803de346c30a00 cmp byte ptr [rip + 0xac346e3], 0
0132F5AF 0f44ca cmove ecx, edx
0132F5B2 e9365bffff jmp 0x13250ed
0132F5B7 e8440acdfe call 0
0132F5BC 64488b042500000000 mov rax, qword ptr fs:[0]
0132F5C5 c5fa101d0fad9408 vmovss xmm3, dword ptr [rip + 0x894ad0f]
0132F5CD 49b81000000010000000 movabs r8, 0x1000000010
0132F5D7 48bf0000000000010000 movabs rdi, 0x10000000000
0132F5E1 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
0132F5E7 83e006 and eax, 6
0132F5EA e9615bffff jmp 0x1325150
0132F5EF e80c0acdfe call 0
0132F5F4 64488b042500000000 mov rax, qword ptr fs:[0]
0132F5FD c5fa101dd7ac9408 vmovss xmm3, dword ptr [rip + 0x894acd7]
0132F605 49b81000000010000000 movabs r8, 0x1000000010
0132F60F 48bf0000000000010000 movabs rdi, 0x10000000000
0132F619 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132F621 0f84a05bffff je 0x13251c7
0132F627 e8d409cdfe call 0
0132F62C 64488b042500000000 mov rax, qword ptr fs:[0]
0132F635 c5fa101d9fac9408 vmovss xmm3, dword ptr [rip + 0x894ac9f]
0132F63D 49b81000000010000000 movabs r8, 0x1000000010
0132F647 48bf0000000000010000 movabs rdi, 0x10000000000
0132F651 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132F658 e9665bffff jmp 0x13251c3
0132F65D e89e09cdfe call 0
0132F662 64488b042500000000 mov rax, qword ptr fs:[0]
0132F66B c5fa101d69ac9408 vmovss xmm3, dword ptr [rip + 0x894ac69]
0132F673 49b81000000010000000 movabs r8, 0x1000000010
0132F67D 48bf0000000000010000 movabs rdi, 0x10000000000
0132F687 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132F68F 0f84595bffff je 0x13251ee
0132F695 e86609cdfe call 0
0132F69A 64488b042500000000 mov rax, qword ptr fs:[0]
0132F6A3 c5fa101d31ac9408 vmovss xmm3, dword ptr [rip + 0x894ac31]
0132F6AB 49b81000000010000000 movabs r8, 0x1000000010
0132F6B5 48bf0000000000010000 movabs rdi, 0x10000000000
0132F6BF 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132F6C6 48097820 or qword ptr [rax + 0x20], rdi
0132F6CA e91f5bffff jmp 0x13251ee
0132F6CF e82c09cdfe call 0
0132F6D4 c5fa101d00ac9408 vmovss xmm3, dword ptr [rip + 0x894ac00]
0132F6DC 49b81000000010000000 movabs r8, 0x1000000010
0132F6E6 48bf0000000000010000 movabs rdi, 0x10000000000
0132F6F0 e9075bffff jmp 0x13251fc
0132F6F5 48833ddba50b0900 cmp qword ptr [rip + 0x90ba5db], 0
0132F6FD 7405 je 0x132f704
0132F6FF e8fc08cdfe call 0
0132F704 64488b042500000000 mov rax, qword ptr fs:[0]
0132F70D 48833dbba50b0900 cmp qword ptr [rip + 0x90ba5bb], 0
0132F715 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132F71D 7405 je 0x132f724
0132F71F e8dc08cdfe call 0
0132F724 64488b042500000000 mov rax, qword ptr fs:[0]
0132F72D 4c8d35cc72d00a lea r14, [rip + 0xad072cc]
0132F734 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132F73B 4101c4 add r12d, eax
0132F73E 43800ca610 or byte ptr [r14 + r12*4], 0x10
0132F743 48833d8da50b0900 cmp qword ptr [rip + 0x90ba58d], 0
0132F74B 7405 je 0x132f752
0132F74D e8ae08cdfe call 0
0132F752 64488b042500000000 mov rax, qword ptr fs:[0]
0132F75B 48833d6da50b0900 cmp qword ptr [rip + 0x90ba56d], 0
0132F763 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132F76B 7405 je 0x132f772
0132F76D e88e08cdfe call 0
0132F772 64488b042500000000 mov rax, qword ptr fs:[0]
0132F77B 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132F782 4101c4 add r12d, eax
0132F785 43804ca61410 or byte ptr [r14 + r12*4 + 0x14], 0x10
0132F78B 48833d45a50b0900 cmp qword ptr [rip + 0x90ba545], 0
0132F793 7405 je 0x132f79a
0132F795 e86608cdfe call 0
0132F79A 64488b042500000000 mov rax, qword ptr fs:[0]
0132F7A3 48833d25a50b0900 cmp qword ptr [rip + 0x90ba525], 0
0132F7AB 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132F7B3 7405 je 0x132f7ba
0132F7B5 e84608cdfe call 0
0132F7BA 64488b042500000000 mov rax, qword ptr fs:[0]
0132F7C3 c5fa101d11ab9408 vmovss xmm3, dword ptr [rip + 0x894ab11]
0132F7CB 48bf0000000000010000 movabs rdi, 0x10000000000
0132F7D5 49b81000000010000000 movabs r8, 0x1000000010
0132F7DF 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132F7E6 4101c4 add r12d, eax
0132F7E9 43804ca62810 or byte ptr [r14 + r12*4 + 0x28], 0x10
0132F7EF e9555affff jmp 0x1325249
0132F7F4 e80708cdfe call 0
0132F7F9 64488b042500000000 mov rax, qword ptr fs:[0]
0132F802 c5fa101dd2aa9408 vmovss xmm3, dword ptr [rip + 0x894aad2]
0132F80A 49b81000000010000000 movabs r8, 0x1000000010
0132F814 48bf0000000000010000 movabs rdi, 0x10000000000
0132F81E 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132F826 0f849f5affff je 0x13252cb
0132F82C e8cf07cdfe call 0
0132F831 64488b042500000000 mov rax, qword ptr fs:[0]
0132F83A c5fa101d9aaa9408 vmovss xmm3, dword ptr [rip + 0x894aa9a]
0132F842 49b81000000010000000 movabs r8, 0x1000000010
0132F84C 48bf0000000000010000 movabs rdi, 0x10000000000
0132F856 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132F85D e9655affff jmp 0x13252c7
0132F862 e89907cdfe call 0
0132F867 64488b042500000000 mov rax, qword ptr fs:[0]
0132F870 c5fa101d64aa9408 vmovss xmm3, dword ptr [rip + 0x894aa64]
0132F878 49b81000000010000000 movabs r8, 0x1000000010
0132F882 48bf0000000000010000 movabs rdi, 0x10000000000
0132F88C 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132F894 0f84585affff je 0x13252f2
0132F89A e86107cdfe call 0
0132F89F 64488b042500000000 mov rax, qword ptr fs:[0]
0132F8A8 c5fa101d2caa9408 vmovss xmm3, dword ptr [rip + 0x894aa2c]
0132F8B0 49b81000000010000000 movabs r8, 0x1000000010
0132F8BA 48bf0000000000010000 movabs rdi, 0x10000000000
0132F8C4 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132F8CB 48097820 or qword ptr [rax + 0x20], rdi
0132F8CF e91e5affff jmp 0x13252f2
0132F8D4 e82707cdfe call 0
0132F8D9 c5fa101dfba99408 vmovss xmm3, dword ptr [rip + 0x894a9fb]
0132F8E1 49b81000000010000000 movabs r8, 0x1000000010
0132F8EB 48bf0000000000010000 movabs rdi, 0x10000000000
0132F8F5 e9065affff jmp 0x1325300
0132F8FA 48833dd6a30b0900 cmp qword ptr [rip + 0x90ba3d6], 0
0132F902 7405 je 0x132f909
0132F904 e8f706cdfe call 0
0132F909 64488b042500000000 mov rax, qword ptr fs:[0]
0132F912 48833db6a30b0900 cmp qword ptr [rip + 0x90ba3b6], 0
0132F91A 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132F922 7405 je 0x132f929
0132F924 e8d706cdfe call 0
0132F929 64488b042500000000 mov rax, qword ptr fs:[0]
0132F932 4c8d35c770d00a lea r14, [rip + 0xad070c7]
0132F939 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132F940 4101c4 add r12d, eax
0132F943 43800ca610 or byte ptr [r14 + r12*4], 0x10
0132F948 48833d88a30b0900 cmp qword ptr [rip + 0x90ba388], 0
0132F950 7405 je 0x132f957
0132F952 e8a906cdfe call 0
0132F957 64488b042500000000 mov rax, qword ptr fs:[0]
0132F960 48833d68a30b0900 cmp qword ptr [rip + 0x90ba368], 0
0132F968 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132F970 7405 je 0x132f977
0132F972 e88906cdfe call 0
0132F977 64488b042500000000 mov rax, qword ptr fs:[0]
0132F980 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132F987 4101c4 add r12d, eax
0132F98A 43804ca61410 or byte ptr [r14 + r12*4 + 0x14], 0x10
0132F990 48833d40a30b0900 cmp qword ptr [rip + 0x90ba340], 0
0132F998 7405 je 0x132f99f
0132F99A e86106cdfe call 0
0132F99F 64488b042500000000 mov rax, qword ptr fs:[0]
0132F9A8 48833d20a30b0900 cmp qword ptr [rip + 0x90ba320], 0
0132F9B0 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0132F9B8 7405 je 0x132f9bf
0132F9BA e84106cdfe call 0
0132F9BF 64488b042500000000 mov rax, qword ptr fs:[0]
0132F9C8 c5fa101d0ca99408 vmovss xmm3, dword ptr [rip + 0x894a90c]
0132F9D0 48bf0000000000010000 movabs rdi, 0x10000000000
0132F9DA 49b81000000010000000 movabs r8, 0x1000000010
0132F9E4 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132F9EB 4101c4 add r12d, eax
0132F9EE 43804ca62810 or byte ptr [r14 + r12*4 + 0x28], 0x10
0132F9F4 e95459ffff jmp 0x132534d
0132F9F9 e80206cdfe call 0
0132F9FE 64488b042500000000 mov rax, qword ptr fs:[0]
0132FA07 c5fa101dcda89408 vmovss xmm3, dword ptr [rip + 0x894a8cd]
0132FA0F 49b81000000010000000 movabs r8, 0x1000000010
0132FA19 48bf0000000000010000 movabs rdi, 0x10000000000
0132FA23 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132FA2B 0f847159ffff je 0x13253a2
0132FA31 e8ca05cdfe call 0
0132FA36 64488b042500000000 mov rax, qword ptr fs:[0]
0132FA3F c5fa101d95a89408 vmovss xmm3, dword ptr [rip + 0x894a895]
0132FA47 49b81000000010000000 movabs r8, 0x1000000010
0132FA51 48bf0000000000010000 movabs rdi, 0x10000000000
0132FA5B 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132FA62 e93759ffff jmp 0x132539e
0132FA67 e89405cdfe call 0
0132FA6C 64488b042500000000 mov rax, qword ptr fs:[0]
0132FA75 c5fa101d5fa89408 vmovss xmm3, dword ptr [rip + 0x894a85f]
0132FA7D 49b81000000010000000 movabs r8, 0x1000000010
0132FA87 48bf0000000000010000 movabs rdi, 0x10000000000
0132FA91 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132FA99 0f842a59ffff je 0x13253c9
0132FA9F e85c05cdfe call 0
0132FAA4 64488b042500000000 mov rax, qword ptr fs:[0]
0132FAAD c5fa101d27a89408 vmovss xmm3, dword ptr [rip + 0x894a827]
0132FAB5 49b81000000010000000 movabs r8, 0x1000000010
0132FABF 48bf0000000000010000 movabs rdi, 0x10000000000
0132FAC9 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132FAD0 48097820 or qword ptr [rax + 0x20], rdi
0132FAD4 e9f058ffff jmp 0x13253c9
0132FAD9 e82205cdfe call 0
0132FADE c5fa101df6a79408 vmovss xmm3, dword ptr [rip + 0x894a7f6]
0132FAE6 49b81000000010000000 movabs r8, 0x1000000010
0132FAF0 48bf0000000000010000 movabs rdi, 0x10000000000
0132FAFA e9d858ffff jmp 0x13253d7
0132FAFF 48833dd1a10b0900 cmp qword ptr [rip + 0x90ba1d1], 0
0132FB07 7405 je 0x132fb0e
0132FB09 e8f204cdfe call 0
0132FB0E 64488b042500000000 mov rax, qword ptr fs:[0]
0132FB17 48833db1a10b0900 cmp qword ptr [rip + 0x90ba1b1], 0
0132FB1F 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132FB27 7405 je 0x132fb2e
0132FB29 e8d204cdfe call 0
0132FB2E 64488b042500000000 mov rax, qword ptr fs:[0]
0132FB37 488d1dc26ed00a lea rbx, [rip + 0xad06ec2]
0132FB3E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132FB45 4101c6 add r14d, eax
0132FB48 42800cb310 or byte ptr [rbx + r14*4], 0x10
0132FB4D 48833d83a10b0900 cmp qword ptr [rip + 0x90ba183], 0
0132FB55 7405 je 0x132fb5c
0132FB57 e8a404cdfe call 0
0132FB5C 64488b042500000000 mov rax, qword ptr fs:[0]
0132FB65 48833d63a10b0900 cmp qword ptr [rip + 0x90ba163], 0
0132FB6D 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132FB75 7405 je 0x132fb7c
0132FB77 e88404cdfe call 0
0132FB7C 64488b042500000000 mov rax, qword ptr fs:[0]
0132FB85 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132FB8C 4101c6 add r14d, eax
0132FB8F 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0132FB95 48833d3ba10b0900 cmp qword ptr [rip + 0x90ba13b], 0
0132FB9D 7405 je 0x132fba4
0132FB9F e85c04cdfe call 0
0132FBA4 64488b042500000000 mov rax, qword ptr fs:[0]
0132FBAD 48833d1ba10b0900 cmp qword ptr [rip + 0x90ba11b], 0
0132FBB5 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0132FBBD 7405 je 0x132fbc4
0132FBBF e83c04cdfe call 0
0132FBC4 64488b042500000000 mov rax, qword ptr fs:[0]
0132FBCD c5fa101d07a79408 vmovss xmm3, dword ptr [rip + 0x894a707]
0132FBD5 48bf0000000000010000 movabs rdi, 0x10000000000
0132FBDF 49b81000000010000000 movabs r8, 0x1000000010
0132FBE9 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132FBF0 4101c6 add r14d, eax
0132FBF3 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0132FBF9 e92658ffff jmp 0x1325424
0132FBFE c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
0132FC04 c5f829642460 vmovaps xmmword ptr [rsp + 0x60], xmm4
0132FC0A e8f103cdfe call 0
0132FC0F 64488b042500000000 mov rax, qword ptr fs:[0]
0132FC18 c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
0132FC1E c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
0132FC24 c5fa101db0a69408 vmovss xmm3, dword ptr [rip + 0x894a6b0]
0132FC2C 49b81000000010000000 movabs r8, 0x1000000010
0132FC36 48bf0000000000010000 movabs rdi, 0x10000000000
0132FC40 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132FC48 0f844158ffff je 0x132548f
0132FC4E e8ad03cdfe call 0
0132FC53 64488b042500000000 mov rax, qword ptr fs:[0]
0132FC5C c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
0132FC62 c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
0132FC68 c5fa101d6ca69408 vmovss xmm3, dword ptr [rip + 0x894a66c]
0132FC70 49b81000000010000000 movabs r8, 0x1000000010
0132FC7A 48bf0000000000010000 movabs rdi, 0x10000000000
0132FC84 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132FC8B e9fb57ffff jmp 0x132548b
0132FC90 c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
0132FC96 c5f829642460 vmovaps xmmword ptr [rsp + 0x60], xmm4
0132FC9C e85f03cdfe call 0
0132FCA1 64488b042500000000 mov rax, qword ptr fs:[0]
0132FCAA c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
0132FCB0 c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
0132FCB6 c5fa101d1ea69408 vmovss xmm3, dword ptr [rip + 0x894a61e]
0132FCBE 49b81000000010000000 movabs r8, 0x1000000010
0132FCC8 48bf0000000000010000 movabs rdi, 0x10000000000
0132FCD2 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132FCDA 0f84d657ffff je 0x13254b6
0132FCE0 e81b03cdfe call 0
0132FCE5 64488b042500000000 mov rax, qword ptr fs:[0]
0132FCEE c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
0132FCF4 c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
0132FCFA c5fa101ddaa59408 vmovss xmm3, dword ptr [rip + 0x894a5da]
0132FD02 49b81000000010000000 movabs r8, 0x1000000010
0132FD0C 48bf0000000000010000 movabs rdi, 0x10000000000
0132FD16 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132FD1D 48097820 or qword ptr [rax + 0x20], rdi
0132FD21 e99057ffff jmp 0x13254b6
0132FD26 c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
0132FD2C c5f829642460 vmovaps xmmword ptr [rsp + 0x60], xmm4
0132FD32 e8c902cdfe call 0
0132FD37 c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
0132FD3D c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
0132FD43 c5fa101d91a59408 vmovss xmm3, dword ptr [rip + 0x894a591]
0132FD4B 49b81000000010000000 movabs r8, 0x1000000010
0132FD55 48bf0000000000010000 movabs rdi, 0x10000000000
0132FD5F e96057ffff jmp 0x13254c4
0132FD64 48833d6c9f0b0900 cmp qword ptr [rip + 0x90b9f6c], 0
0132FD6C c5f829642460 vmovaps xmmword ptr [rsp + 0x60], xmm4
0132FD72 c5fa11542420 vmovss dword ptr [rsp + 0x20], xmm2
0132FD78 7405 je 0x132fd7f
0132FD7A e88102cdfe call 0
0132FD7F 64488b042500000000 mov rax, qword ptr fs:[0]
0132FD88 48833d409f0b0900 cmp qword ptr [rip + 0x90b9f40], 0
0132FD90 440fb6a8bcfeffff movzx r13d, byte ptr [rax - 0x144]
0132FD98 7405 je 0x132fd9f
0132FD9A e86102cdfe call 0
0132FD9F 64488b042500000000 mov rax, qword ptr fs:[0]
0132FDA8 4c8d25516cd00a lea r12, [rip + 0xad06c51]
0132FDAF 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132FDB6 4101c5 add r13d, eax
0132FDB9 43800cac10 or byte ptr [r12 + r13*4], 0x10
0132FDBE 48833d129f0b0900 cmp qword ptr [rip + 0x90b9f12], 0
0132FDC6 7405 je 0x132fdcd
0132FDC8 e83302cdfe call 0
0132FDCD 64488b042500000000 mov rax, qword ptr fs:[0]
0132FDD6 48833df29e0b0900 cmp qword ptr [rip + 0x90b9ef2], 0
0132FDDE 440fb6a8bcfeffff movzx r13d, byte ptr [rax - 0x144]
0132FDE6 7405 je 0x132fded
0132FDE8 e81302cdfe call 0
0132FDED 64488b042500000000 mov rax, qword ptr fs:[0]
0132FDF6 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132FDFD 4101c5 add r13d, eax
0132FE00 43804cac1410 or byte ptr [r12 + r13*4 + 0x14], 0x10
0132FE06 48833dca9e0b0900 cmp qword ptr [rip + 0x90b9eca], 0
0132FE0E 7405 je 0x132fe15
0132FE10 e8eb01cdfe call 0
0132FE15 64488b042500000000 mov rax, qword ptr fs:[0]
0132FE1E 48833daa9e0b0900 cmp qword ptr [rip + 0x90b9eaa], 0
0132FE26 440fb6a8bcfeffff movzx r13d, byte ptr [rax - 0x144]
0132FE2E 7405 je 0x132fe35
0132FE30 e8cb01cdfe call 0
0132FE35 64488b042500000000 mov rax, qword ptr fs:[0]
0132FE3E c5fa101d96a49408 vmovss xmm3, dword ptr [rip + 0x894a496]
0132FE46 c5fa10542420 vmovss xmm2, dword ptr [rsp + 0x20]
0132FE4C c5f828642460 vmovaps xmm4, xmmword ptr [rsp + 0x60]
0132FE52 48bf0000000000010000 movabs rdi, 0x10000000000
0132FE5C 49b81000000010000000 movabs r8, 0x1000000010
0132FE66 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0132FE6D 4101c5 add r13d, eax
0132FE70 43804cac2810 or byte ptr [r12 + r13*4 + 0x28], 0x10
0132FE76 e99656ffff jmp 0x1325511
0132FE7B e88001cdfe call 0
0132FE80 64488b042500000000 mov rax, qword ptr fs:[0]
0132FE89 c5fa101d4ba49408 vmovss xmm3, dword ptr [rip + 0x894a44b]
0132FE91 49b81000000010000000 movabs r8, 0x1000000010
0132FE9B 48bf0000000000010000 movabs rdi, 0x10000000000
0132FEA5 f68010ffffff06 test byte ptr [rax - 0xf0], 6
0132FEAC 0f85ad56ffff jne 0x132555f
0132FEB2 e84901cdfe call 0
0132FEB7 64488b042500000000 mov rax, qword ptr fs:[0]
0132FEC0 c5fa101d14a49408 vmovss xmm3, dword ptr [rip + 0x894a414]
0132FEC8 49b81000000010000000 movabs r8, 0x1000000010
0132FED2 48bf0000000000010000 movabs rdi, 0x10000000000
0132FEDC 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
0132FEE2 e96f56ffff jmp 0x1325556
0132FEE7 c5fa10051daa990c vmovss xmm0, dword ptr [rip + 0xc99aa1d]
0132FEEF c5fa100de5a39408 vmovss xmm1, dword ptr [rip + 0x894a3e5]
0132FEF7 c4e2791815dca39408 vbroadcastss xmm2, dword ptr [rip + 0x894a3dc]
0132FF00 803db96ad00a01 cmp byte ptr [rip + 0xad06ab9], 1
0132FF07 c5f25cc8 vsubss xmm1, xmm1, xmm0
0132FF0B c4e37921c910 vinsertps xmm1, xmm0, xmm1, 0x10
0132FF11 c5e85ec9 vdivps xmm1, xmm2, xmm1
0132FF15 c5f8571424 vxorps xmm2, xmm0, xmmword ptr [rsp]
0132FF1A c5fa16d9 vmovshdup xmm3, xmm1
0132FF1E c5e259d2 vmulss xmm2, xmm3, xmm2
0132FF22 c5fb12d2 vmovddup xmm2, xmm2
0132FF26 c4e36921c030 vinsertps xmm0, xmm2, xmm0, 0x30
0132FF2C c4e3790cc103 vblendps xmm0, xmm0, xmm1, 3
0132FF32 c5f829442410 vmovaps xmmword ptr [rsp + 0x10], xmm0
0132FF38 0f85b7010000 jne 0x13300f5
0132FF3E 48833d326ad00a00 cmp qword ptr [rip + 0xad06a32], 0
0132FF46 0f84a9010000 je 0x13300f5
0132FF4C 48833d6c9d0b0900 cmp qword ptr [rip + 0x90b9d6c], 0
0132FF54 0f84f6280000 je 0x1332850
0132FF5A e8a100cdfe call 0
0132FF5F 64488b042500000000 mov rax, qword ptr fs:[0]
0132FF68 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0132FF70 7423 je 0x132ff95
0132FF72 e88900cdfe call 0
0132FF77 64488b042500000000 mov rax, qword ptr fs:[0]
0132FF80 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0132FF87 48b90000000000010000 movabs rcx, 0x10000000000
0132FF91 48094820 or qword ptr [rax + 0x20], rcx
0132FF95 48833dcb9d0b0900 cmp qword ptr [rip + 0x90b9dcb], 0
0132FF9D 0f84cb280000 je 0x133286e
0132FFA3 e85800cdfe call 0
0132FFA8 64488b042500000000 mov rax, qword ptr fs:[0]
0132FFB1 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0132FFB9 7423 je 0x132ffde
0132FFBB e84000cdfe call 0
0132FFC0 64488b042500000000 mov rax, qword ptr fs:[0]
0132FFC9 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0132FFD0 48b90000000000010000 movabs rcx, 0x10000000000
0132FFDA 48094820 or qword ptr [rax + 0x20], rcx
0132FFDE 48833dea9c0b0900 cmp qword ptr [rip + 0x90b9cea], 0
0132FFE6 7405 je 0x132ffed
0132FFE8 e81300cdfe call 0
0132FFED 64488b042500000000 mov rax, qword ptr fs:[0]
0132FFF6 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0132FFFD 0f85fd270000 jne 0x1332800
01330003 48833dcd9c0b0900 cmp qword ptr [rip + 0x90b9ccd], 0
0133000B 7405 je 0x1330012
0133000D e8eeffccfe call 0
01330012 64488b042500000000 mov rax, qword ptr fs:[0]
0133001B 48833dad9c0b0900 cmp qword ptr [rip + 0x90b9cad], 0
01330023 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0133002B 7405 je 0x1330032
0133002D e8ceffccfe call 0
01330032 64488b042500000000 mov rax, qword ptr fs:[0]
0133003B 488d1dbe69d00a lea rbx, [rip + 0xad069be]
01330042 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01330049 4101c6 add r14d, eax
0133004C 42800cb310 or byte ptr [rbx + r14*4], 0x10
01330051 48833d7f9c0b0900 cmp qword ptr [rip + 0x90b9c7f], 0
01330059 7405 je 0x1330060
0133005B e8a0ffccfe call 0
01330060 64488b042500000000 mov rax, qword ptr fs:[0]
01330069 48833d5f9c0b0900 cmp qword ptr [rip + 0x90b9c5f], 0
01330071 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01330079 7405 je 0x1330080
0133007B e880ffccfe call 0
01330080 64488b042500000000 mov rax, qword ptr fs:[0]
01330089 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01330090 4101c6 add r14d, eax
01330093 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01330099 48833d379c0b0900 cmp qword ptr [rip + 0x90b9c37], 0
013300A1 7405 je 0x13300a8
013300A3 e858ffccfe call 0
013300A8 64488b042500000000 mov rax, qword ptr fs:[0]
013300B1 48833d179c0b0900 cmp qword ptr [rip + 0x90b9c17], 0
013300B9 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
013300C1 7405 je 0x13300c8
013300C3 e838ffccfe call 0
013300C8 64488b042500000000 mov rax, qword ptr fs:[0]
013300D1 48bf0000000000010000 movabs rdi, 0x10000000000
013300DB 49b81000000010000000 movabs r8, 0x1000000010
013300E5 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013300EC 4101c6 add r14d, eax
013300EF 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
013300F5 c5fa101ddfa19408 vmovss xmm3, dword ptr [rip + 0x894a1df]
013300FD e93f55ffff jmp 0x1325641
01330102 e8f9feccfe call 0
01330107 64488b042500000000 mov rax, qword ptr fs:[0]
01330110 c5fa101dc4a19408 vmovss xmm3, dword ptr [rip + 0x894a1c4]
01330118 49b81000000010000000 movabs r8, 0x1000000010
01330122 48bf0000000000010000 movabs rdi, 0x10000000000
0133012C 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01330134 0f848554ffff je 0x13255bf
0133013A e8c1feccfe call 0
0133013F 64488b042500000000 mov rax, qword ptr fs:[0]
01330148 c5fa101d8ca19408 vmovss xmm3, dword ptr [rip + 0x894a18c]
01330150 49b81000000010000000 movabs r8, 0x1000000010
0133015A 48bf0000000000010000 movabs rdi, 0x10000000000
01330164 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0133016B e94b54ffff jmp 0x13255bb
01330170 e88bfeccfe call 0
01330175 64488b042500000000 mov rax, qword ptr fs:[0]
0133017E c5fa101d56a19408 vmovss xmm3, dword ptr [rip + 0x894a156]
01330186 49b81000000010000000 movabs r8, 0x1000000010
01330190 48bf0000000000010000 movabs rdi, 0x10000000000
0133019A 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
013301A2 0f843e54ffff je 0x13255e6
013301A8 e853feccfe call 0
013301AD 64488b042500000000 mov rax, qword ptr fs:[0]
013301B6 c5fa101d1ea19408 vmovss xmm3, dword ptr [rip + 0x894a11e]
013301BE 49b81000000010000000 movabs r8, 0x1000000010
013301C8 48bf0000000000010000 movabs rdi, 0x10000000000
013301D2 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013301D9 48097820 or qword ptr [rax + 0x20], rdi
013301DD e90454ffff jmp 0x13255e6
013301E2 e819feccfe call 0
013301E7 c5fa101deda09408 vmovss xmm3, dword ptr [rip + 0x894a0ed]
013301EF 49b81000000010000000 movabs r8, 0x1000000010
013301F9 48bf0000000000010000 movabs rdi, 0x10000000000
01330203 e9ec53ffff jmp 0x13255f4
01330208 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0133020E e8edfdccfe call 0
01330213 64488b042500000000 mov rax, qword ptr fs:[0]
0133021C c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330222 c5fa101db2a09408 vmovss xmm3, dword ptr [rip + 0x894a0b2]
0133022A 49b81000000010000000 movabs r8, 0x1000000010
01330234 48bf0000000000010000 movabs rdi, 0x10000000000
0133023E 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01330246 0f845c54ffff je 0x13256a8
0133024C e8affdccfe call 0
01330251 64488b042500000000 mov rax, qword ptr fs:[0]
0133025A c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330260 c5fa101d74a09408 vmovss xmm3, dword ptr [rip + 0x894a074]
01330268 49b81000000010000000 movabs r8, 0x1000000010
01330272 48bf0000000000010000 movabs rdi, 0x10000000000
0133027C 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01330283 e91c54ffff jmp 0x13256a4
01330288 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0133028E e86dfdccfe call 0
01330293 64488b042500000000 mov rax, qword ptr fs:[0]
0133029C c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
013302A2 c5fa101d32a09408 vmovss xmm3, dword ptr [rip + 0x894a032]
013302AA 49b81000000010000000 movabs r8, 0x1000000010
013302B4 48bf0000000000010000 movabs rdi, 0x10000000000
013302BE 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
013302C6 0f840354ffff je 0x13256cf
013302CC e82ffdccfe call 0
013302D1 64488b042500000000 mov rax, qword ptr fs:[0]
013302DA c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
013302E0 c5fa101df49f9408 vmovss xmm3, dword ptr [rip + 0x8949ff4]
013302E8 49b81000000010000000 movabs r8, 0x1000000010
013302F2 48bf0000000000010000 movabs rdi, 0x10000000000
013302FC 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01330303 48097820 or qword ptr [rax + 0x20], rdi
01330307 e9c353ffff jmp 0x13256cf
0133030C c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01330312 e8e9fcccfe call 0
01330317 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0133031D c5fa101db79f9408 vmovss xmm3, dword ptr [rip + 0x8949fb7]
01330325 49b81000000010000000 movabs r8, 0x1000000010
0133032F 48bf0000000000010000 movabs rdi, 0x10000000000
01330339 e99f53ffff jmp 0x13256dd
0133033E 48833d92990b0900 cmp qword ptr [rip + 0x90b9992], 0
01330346 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0133034C 7405 je 0x1330353
0133034E e8adfcccfe call 0
01330353 64488b042500000000 mov rax, qword ptr fs:[0]
0133035C 48833d6c990b0900 cmp qword ptr [rip + 0x90b996c], 0
01330364 440fb6a8bcfeffff movzx r13d, byte ptr [rax - 0x144]
0133036C 7405 je 0x1330373
0133036E e88dfcccfe call 0
01330373 64488b042500000000 mov rax, qword ptr fs:[0]
0133037C 4c8d257d66d00a lea r12, [rip + 0xad0667d]
01330383 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0133038A 4101c5 add r13d, eax
0133038D 43800cac10 or byte ptr [r12 + r13*4], 0x10
01330392 48833d3e990b0900 cmp qword ptr [rip + 0x90b993e], 0
0133039A 7405 je 0x13303a1
0133039C e85ffcccfe call 0
013303A1 64488b042500000000 mov rax, qword ptr fs:[0]
013303AA 48833d1e990b0900 cmp qword ptr [rip + 0x90b991e], 0
013303B2 440fb6a8bcfeffff movzx r13d, byte ptr [rax - 0x144]
013303BA 7405 je 0x13303c1
013303BC e83ffcccfe call 0
013303C1 64488b042500000000 mov rax, qword ptr fs:[0]
013303CA 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013303D1 4101c5 add r13d, eax
013303D4 43804cac1410 or byte ptr [r12 + r13*4 + 0x14], 0x10
013303DA 48833df6980b0900 cmp qword ptr [rip + 0x90b98f6], 0
013303E2 7405 je 0x13303e9
013303E4 e817fcccfe call 0
013303E9 64488b042500000000 mov rax, qword ptr fs:[0]
013303F2 48833dd6980b0900 cmp qword ptr [rip + 0x90b98d6], 0
013303FA 440fb6a8bcfeffff movzx r13d, byte ptr [rax - 0x144]
01330402 7405 je 0x1330409
01330404 e8f7fbccfe call 0
01330409 64488b042500000000 mov rax, qword ptr fs:[0]
01330412 c5fa101dc29e9408 vmovss xmm3, dword ptr [rip + 0x8949ec2]
0133041A c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330420 48bf0000000000010000 movabs rdi, 0x10000000000
0133042A 49b81000000010000000 movabs r8, 0x1000000010
01330434 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0133043B 4101c5 add r13d, eax
0133043E 43804cac2810 or byte ptr [r12 + r13*4 + 0x28], 0x10
01330444 e9e152ffff jmp 0x132572a
01330449 c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
0133044F c5f8296c2460 vmovaps xmmword ptr [rsp + 0x60], xmm5
01330455 c5f829742410 vmovaps xmmword ptr [rsp + 0x10], xmm6
0133045B c5f8297c2450 vmovaps xmmword ptr [rsp + 0x50], xmm7
01330461 c5f8299424c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm2
0133046A c578298424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm8
01330473 e888fbccfe call 0
01330478 64488b042500000000 mov rax, qword ptr fs:[0]
01330481 c578288424a0000000 vmovaps xmm8, xmmword ptr [rsp + 0xa0]
0133048A c5f8289424c0000000 vmovaps xmm2, xmmword ptr [rsp + 0xc0]
01330493 c5f8287c2450 vmovaps xmm7, xmmword ptr [rsp + 0x50]
01330499 c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
0133049F c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
013304A5 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
013304AB c5fa101d299e9408 vmovss xmm3, dword ptr [rip + 0x8949e29]
013304B3 49b81000000010000000 movabs r8, 0x1000000010
013304BD 48bf0000000000010000 movabs rdi, 0x10000000000
013304C7 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
013304CF 0f841153ffff je 0x13257e6
013304D5 e826fbccfe call 0
013304DA 64488b042500000000 mov rax, qword ptr fs:[0]
013304E3 c578288424a0000000 vmovaps xmm8, xmmword ptr [rsp + 0xa0]
013304EC c5f8289424c0000000 vmovaps xmm2, xmmword ptr [rsp + 0xc0]
013304F5 c5f8287c2450 vmovaps xmm7, xmmword ptr [rsp + 0x50]
013304FB c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
01330501 c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
01330507 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
0133050D c5fa101dc79d9408 vmovss xmm3, dword ptr [rip + 0x8949dc7]
01330515 49b81000000010000000 movabs r8, 0x1000000010
0133051F 48bf0000000000010000 movabs rdi, 0x10000000000
01330529 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01330530 e9ad52ffff jmp 0x13257e2
01330535 c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
0133053B c5f8296c2460 vmovaps xmmword ptr [rsp + 0x60], xmm5
01330541 c5f829742410 vmovaps xmmword ptr [rsp + 0x10], xmm6
01330547 c5f8297c2450 vmovaps xmmword ptr [rsp + 0x50], xmm7
0133054D c5f8299424c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm2
01330556 c578298424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm8
0133055F e89cfaccfe call 0
01330564 64488b042500000000 mov rax, qword ptr fs:[0]
0133056D c578288424a0000000 vmovaps xmm8, xmmword ptr [rsp + 0xa0]
01330576 c5f8289424c0000000 vmovaps xmm2, xmmword ptr [rsp + 0xc0]
0133057F c5f8287c2450 vmovaps xmm7, xmmword ptr [rsp + 0x50]
01330585 c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
0133058B c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
01330591 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330597 c5fa101d3d9d9408 vmovss xmm3, dword ptr [rip + 0x8949d3d]
0133059F 49b81000000010000000 movabs r8, 0x1000000010
013305A9 48bf0000000000010000 movabs rdi, 0x10000000000
013305B3 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
013305BB 0f844c52ffff je 0x132580d
013305C1 e83afaccfe call 0
013305C6 64488b042500000000 mov rax, qword ptr fs:[0]
013305CF c578288424a0000000 vmovaps xmm8, xmmword ptr [rsp + 0xa0]
013305D8 c5f8289424c0000000 vmovaps xmm2, xmmword ptr [rsp + 0xc0]
013305E1 c5f8287c2450 vmovaps xmm7, xmmword ptr [rsp + 0x50]
013305E7 c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
013305ED c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
013305F3 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
013305F9 c5fa101ddb9c9408 vmovss xmm3, dword ptr [rip + 0x8949cdb]
01330601 49b81000000010000000 movabs r8, 0x1000000010
0133060B 48bf0000000000010000 movabs rdi, 0x10000000000
01330615 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0133061C 48097820 or qword ptr [rax + 0x20], rdi
01330620 e9e851ffff jmp 0x132580d
01330625 c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
0133062B c5f8296c2460 vmovaps xmmword ptr [rsp + 0x60], xmm5
01330631 c5f829742410 vmovaps xmmword ptr [rsp + 0x10], xmm6
01330637 c5f8297c2450 vmovaps xmmword ptr [rsp + 0x50], xmm7
0133063D c5f8299424c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm2
01330646 c578298424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm8
0133064F e8acf9ccfe call 0
01330654 c578288424a0000000 vmovaps xmm8, xmmword ptr [rsp + 0xa0]
0133065D c5f8289424c0000000 vmovaps xmm2, xmmword ptr [rsp + 0xc0]
01330666 c5f8287c2450 vmovaps xmm7, xmmword ptr [rsp + 0x50]
0133066C c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
01330672 c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
01330678 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
0133067E c5fa101d569c9408 vmovss xmm3, dword ptr [rip + 0x8949c56]
01330686 49b81000000010000000 movabs r8, 0x1000000010
01330690 48bf0000000000010000 movabs rdi, 0x10000000000
0133069A e97c51ffff jmp 0x132581b
0133069F 48833d31960b0900 cmp qword ptr [rip + 0x90b9631], 0
013306A7 c578298424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm8
013306B0 c5f8299424c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm2
013306B9 c5f8297c2450 vmovaps xmmword ptr [rsp + 0x50], xmm7
013306BF c5f829742410 vmovaps xmmword ptr [rsp + 0x10], xmm6
013306C5 c5f8296c2460 vmovaps xmmword ptr [rsp + 0x60], xmm5
013306CB c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
013306D1 7405 je 0x13306d8
013306D3 e828f9ccfe call 0
013306D8 64488b042500000000 mov rax, qword ptr fs:[0]
013306E1 48833de7950b0900 cmp qword ptr [rip + 0x90b95e7], 0
013306E9 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
013306F1 7405 je 0x13306f8
013306F3 e808f9ccfe call 0
013306F8 64488b042500000000 mov rax, qword ptr fs:[0]
01330701 488d1df862d00a lea rbx, [rip + 0xad062f8]
01330708 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0133070F 4101c6 add r14d, eax
01330712 42800cb310 or byte ptr [rbx + r14*4], 0x10
01330717 48833db9950b0900 cmp qword ptr [rip + 0x90b95b9], 0
0133071F 7405 je 0x1330726
01330721 e8daf8ccfe call 0
01330726 64488b042500000000 mov rax, qword ptr fs:[0]
0133072F 48833d99950b0900 cmp qword ptr [rip + 0x90b9599], 0
01330737 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0133073F 7405 je 0x1330746
01330741 e8baf8ccfe call 0
01330746 64488b042500000000 mov rax, qword ptr fs:[0]
0133074F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01330756 4101c6 add r14d, eax
01330759 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0133075F 48833d71950b0900 cmp qword ptr [rip + 0x90b9571], 0
01330767 7405 je 0x133076e
01330769 e892f8ccfe call 0
0133076E 64488b042500000000 mov rax, qword ptr fs:[0]
01330777 48833d51950b0900 cmp qword ptr [rip + 0x90b9551], 0
0133077F 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01330787 7405 je 0x133078e
01330789 e872f8ccfe call 0
0133078E 64488b042500000000 mov rax, qword ptr fs:[0]
01330797 c5fa101d3d9b9408 vmovss xmm3, dword ptr [rip + 0x8949b3d]
0133079F c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
013307A5 c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
013307AB c5f828742410 vmovaps xmm6, xmmword ptr [rsp + 0x10]
013307B1 c5f8287c2450 vmovaps xmm7, xmmword ptr [rsp + 0x50]
013307B7 c5f8289424c0000000 vmovaps xmm2, xmmword ptr [rsp + 0xc0]
013307C0 c578288424a0000000 vmovaps xmm8, xmmword ptr [rsp + 0xa0]
013307C9 48bf0000000000010000 movabs rdi, 0x10000000000
013307D3 49b81000000010000000 movabs r8, 0x1000000010
013307DD 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013307E4 4101c6 add r14d, eax
013307E7 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
013307ED e97650ffff jmp 0x1325868
013307F2 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
013307F8 c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
013307FE c5f8296c2460 vmovaps xmmword ptr [rsp + 0x60], xmm5
01330804 c57829442450 vmovaps xmmword ptr [rsp + 0x50], xmm8
0133080A e8f1f7ccfe call 0
0133080F 64488b042500000000 mov rax, qword ptr fs:[0]
01330818 c57828442450 vmovaps xmm8, xmmword ptr [rsp + 0x50]
0133081E c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
01330824 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
0133082A c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330830 c5fa101da49a9408 vmovss xmm3, dword ptr [rip + 0x8949aa4]
01330838 49b81000000010000000 movabs r8, 0x1000000010
01330842 48bf0000000000010000 movabs rdi, 0x10000000000
0133084C 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01330854 0f846e50ffff je 0x13258c8
0133085A e8a1f7ccfe call 0
0133085F 64488b042500000000 mov rax, qword ptr fs:[0]
01330868 c57828442450 vmovaps xmm8, xmmword ptr [rsp + 0x50]
0133086E c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
01330874 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
0133087A c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330880 c5fa101d549a9408 vmovss xmm3, dword ptr [rip + 0x8949a54]
01330888 49b81000000010000000 movabs r8, 0x1000000010
01330892 48bf0000000000010000 movabs rdi, 0x10000000000
0133089C 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013308A3 e91c50ffff jmp 0x13258c4
013308A8 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
013308AE c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
013308B4 c5f8296c2460 vmovaps xmmword ptr [rsp + 0x60], xmm5
013308BA c57829442450 vmovaps xmmword ptr [rsp + 0x50], xmm8
013308C0 e83bf7ccfe call 0
013308C5 64488b042500000000 mov rax, qword ptr fs:[0]
013308CE c57828442450 vmovaps xmm8, xmmword ptr [rsp + 0x50]
013308D4 c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
013308DA c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
013308E0 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
013308E6 c5fa101dee999408 vmovss xmm3, dword ptr [rip + 0x89499ee]
013308EE 49b81000000010000000 movabs r8, 0x1000000010
013308F8 48bf0000000000010000 movabs rdi, 0x10000000000
01330902 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0133090A 0f84df4fffff je 0x13258ef
01330910 e8ebf6ccfe call 0
01330915 64488b042500000000 mov rax, qword ptr fs:[0]
0133091E c57828442450 vmovaps xmm8, xmmword ptr [rsp + 0x50]
01330924 c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
0133092A c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330930 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330936 c5fa101d9e999408 vmovss xmm3, dword ptr [rip + 0x894999e]
0133093E 49b81000000010000000 movabs r8, 0x1000000010
01330948 48bf0000000000010000 movabs rdi, 0x10000000000
01330952 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01330959 48097820 or qword ptr [rax + 0x20], rdi
0133095D e98d4fffff jmp 0x13258ef
01330962 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01330968 c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
0133096E c5f8296c2460 vmovaps xmmword ptr [rsp + 0x60], xmm5
01330974 c57829442450 vmovaps xmmword ptr [rsp + 0x50], xmm8
0133097A e881f6ccfe call 0
0133097F c57828442450 vmovaps xmm8, xmmword ptr [rsp + 0x50]
01330985 c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
0133098B c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330991 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330997 c5fa101d3d999408 vmovss xmm3, dword ptr [rip + 0x894993d]
0133099F 49b81000000010000000 movabs r8, 0x1000000010
013309A9 48bf0000000000010000 movabs rdi, 0x10000000000
013309B3 e9454fffff jmp 0x13258fd
013309B8 48833d18930b0900 cmp qword ptr [rip + 0x90b9318], 0
013309C0 c57829442450 vmovaps xmmword ptr [rsp + 0x50], xmm8
013309C6 c5f8296c2460 vmovaps xmmword ptr [rsp + 0x60], xmm5
013309CC c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
013309D2 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
013309D8 7405 je 0x13309df
013309DA e821f6ccfe call 0
013309DF 64488b042500000000 mov rax, qword ptr fs:[0]
013309E8 48833de0920b0900 cmp qword ptr [rip + 0x90b92e0], 0
013309F0 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
013309F8 7405 je 0x13309ff
013309FA e801f6ccfe call 0
013309FF 64488b042500000000 mov rax, qword ptr fs:[0]
01330A08 488d1df15fd00a lea rbx, [rip + 0xad05ff1]
01330A0F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01330A16 4101c6 add r14d, eax
01330A19 42800cb310 or byte ptr [rbx + r14*4], 0x10
01330A1E 48833db2920b0900 cmp qword ptr [rip + 0x90b92b2], 0
01330A26 7405 je 0x1330a2d
01330A28 e8d3f5ccfe call 0
01330A2D 64488b042500000000 mov rax, qword ptr fs:[0]
01330A36 48833d92920b0900 cmp qword ptr [rip + 0x90b9292], 0
01330A3E 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01330A46 7405 je 0x1330a4d
01330A48 e8b3f5ccfe call 0
01330A4D 64488b042500000000 mov rax, qword ptr fs:[0]
01330A56 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01330A5D 4101c6 add r14d, eax
01330A60 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01330A66 48833d6a920b0900 cmp qword ptr [rip + 0x90b926a], 0
01330A6E 7405 je 0x1330a75
01330A70 e88bf5ccfe call 0
01330A75 64488b042500000000 mov rax, qword ptr fs:[0]
01330A7E 48833d4a920b0900 cmp qword ptr [rip + 0x90b924a], 0
01330A86 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01330A8E 7405 je 0x1330a95
01330A90 e86bf5ccfe call 0
01330A95 64488b042500000000 mov rax, qword ptr fs:[0]
01330A9E c5fa101d36989408 vmovss xmm3, dword ptr [rip + 0x8949836]
01330AA6 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330AAC c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330AB2 c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
01330AB8 c57828442450 vmovaps xmm8, xmmword ptr [rsp + 0x50]
01330ABE 48bf0000000000010000 movabs rdi, 0x10000000000
01330AC8 49b81000000010000000 movabs r8, 0x1000000010
01330AD2 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01330AD9 4101c6 add r14d, eax
01330ADC 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
01330AE2 e9634effff jmp 0x132594a
01330AE7 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01330AED c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
01330AF3 c5f8296c2460 vmovaps xmmword ptr [rsp + 0x60], xmm5
01330AF9 e802f5ccfe call 0
01330AFE 64488b042500000000 mov rax, qword ptr fs:[0]
01330B07 c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
01330B0D c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330B13 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330B19 c5fa101dbb979408 vmovss xmm3, dword ptr [rip + 0x89497bb]
01330B21 49b81000000010000000 movabs r8, 0x1000000010
01330B2B 48bf0000000000010000 movabs rdi, 0x10000000000
01330B35 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01330B3D 0f847f4effff je 0x13259c2
01330B43 e8b8f4ccfe call 0
01330B48 64488b042500000000 mov rax, qword ptr fs:[0]
01330B51 c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
01330B57 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330B5D c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330B63 c5fa101d71979408 vmovss xmm3, dword ptr [rip + 0x8949771]
01330B6B 49b81000000010000000 movabs r8, 0x1000000010
01330B75 48bf0000000000010000 movabs rdi, 0x10000000000
01330B7F 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01330B86 e9334effff jmp 0x13259be
01330B8B c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01330B91 c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
01330B97 c5f8296c2460 vmovaps xmmword ptr [rsp + 0x60], xmm5
01330B9D e85ef4ccfe call 0
01330BA2 64488b042500000000 mov rax, qword ptr fs:[0]
01330BAB c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
01330BB1 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330BB7 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330BBD c5fa101d17979408 vmovss xmm3, dword ptr [rip + 0x8949717]
01330BC5 49b81000000010000000 movabs r8, 0x1000000010
01330BCF 48bf0000000000010000 movabs rdi, 0x10000000000
01330BD9 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01330BE1 0f84024effff je 0x13259e9
01330BE7 e814f4ccfe call 0
01330BEC 64488b042500000000 mov rax, qword ptr fs:[0]
01330BF5 c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
01330BFB c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330C01 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330C07 c5fa101dcd969408 vmovss xmm3, dword ptr [rip + 0x89496cd]
01330C0F 49b81000000010000000 movabs r8, 0x1000000010
01330C19 48bf0000000000010000 movabs rdi, 0x10000000000
01330C23 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01330C2A 48097820 or qword ptr [rax + 0x20], rdi
01330C2E e9b64dffff jmp 0x13259e9
01330C33 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01330C39 c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
01330C3F c5f8296c2460 vmovaps xmmword ptr [rsp + 0x60], xmm5
01330C45 e8b6f3ccfe call 0
01330C4A c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
01330C50 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330C56 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330C5C c5fa101d78969408 vmovss xmm3, dword ptr [rip + 0x8949678]
01330C64 49b81000000010000000 movabs r8, 0x1000000010
01330C6E 48bf0000000000010000 movabs rdi, 0x10000000000
01330C78 e97a4dffff jmp 0x13259f7
01330C7D 48833d53900b0900 cmp qword ptr [rip + 0x90b9053], 0
01330C85 c5f8296c2460 vmovaps xmmword ptr [rsp + 0x60], xmm5
01330C8B c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
01330C91 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01330C97 7405 je 0x1330c9e
01330C99 e862f3ccfe call 0
01330C9E 64488b042500000000 mov rax, qword ptr fs:[0]
01330CA7 48833d21900b0900 cmp qword ptr [rip + 0x90b9021], 0
01330CAF 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01330CB7 7405 je 0x1330cbe
01330CB9 e842f3ccfe call 0
01330CBE 64488b042500000000 mov rax, qword ptr fs:[0]
01330CC7 488d1d325dd00a lea rbx, [rip + 0xad05d32]
01330CCE 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01330CD5 4101c6 add r14d, eax
01330CD8 42800cb310 or byte ptr [rbx + r14*4], 0x10
01330CDD 48833df38f0b0900 cmp qword ptr [rip + 0x90b8ff3], 0
01330CE5 7405 je 0x1330cec
01330CE7 e814f3ccfe call 0
01330CEC 64488b042500000000 mov rax, qword ptr fs:[0]
01330CF5 48833dd38f0b0900 cmp qword ptr [rip + 0x90b8fd3], 0
01330CFD 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01330D05 7405 je 0x1330d0c
01330D07 e8f4f2ccfe call 0
01330D0C 64488b042500000000 mov rax, qword ptr fs:[0]
01330D15 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01330D1C 4101c6 add r14d, eax
01330D1F 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01330D25 48833dab8f0b0900 cmp qword ptr [rip + 0x90b8fab], 0
01330D2D 7405 je 0x1330d34
01330D2F e8ccf2ccfe call 0
01330D34 64488b042500000000 mov rax, qword ptr fs:[0]
01330D3D 48833d8b8f0b0900 cmp qword ptr [rip + 0x90b8f8b], 0
01330D45 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01330D4D 7405 je 0x1330d54
01330D4F e8acf2ccfe call 0
01330D54 64488b042500000000 mov rax, qword ptr fs:[0]
01330D5D c5fa101d77959408 vmovss xmm3, dword ptr [rip + 0x8949577]
01330D65 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330D6B c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330D71 c5f8286c2460 vmovaps xmm5, xmmword ptr [rsp + 0x60]
01330D77 48bf0000000000010000 movabs rdi, 0x10000000000
01330D81 49b81000000010000000 movabs r8, 0x1000000010
01330D8B 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01330D92 4101c6 add r14d, eax
01330D95 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
01330D9B e9a44cffff jmp 0x1325a44
01330DA0 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01330DA6 c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
01330DAC e84ff2ccfe call 0
01330DB1 64488b042500000000 mov rax, qword ptr fs:[0]
01330DBA c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330DC0 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330DC6 c5fa101d0e959408 vmovss xmm3, dword ptr [rip + 0x894950e]
01330DCE 49b81000000010000000 movabs r8, 0x1000000010
01330DD8 48bf0000000000010000 movabs rdi, 0x10000000000
01330DE2 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01330DEA 0f84b24cffff je 0x1325aa2
01330DF0 e80bf2ccfe call 0
01330DF5 64488b042500000000 mov rax, qword ptr fs:[0]
01330DFE c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330E04 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330E0A c5fa101dca949408 vmovss xmm3, dword ptr [rip + 0x89494ca]
01330E12 49b81000000010000000 movabs r8, 0x1000000010
01330E1C 48bf0000000000010000 movabs rdi, 0x10000000000
01330E26 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01330E2D e96c4cffff jmp 0x1325a9e
01330E32 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01330E38 c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
01330E3E e8bdf1ccfe call 0
01330E43 64488b042500000000 mov rax, qword ptr fs:[0]
01330E4C c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330E52 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330E58 c5fa101d7c949408 vmovss xmm3, dword ptr [rip + 0x894947c]
01330E60 49b81000000010000000 movabs r8, 0x1000000010
01330E6A 48bf0000000000010000 movabs rdi, 0x10000000000
01330E74 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01330E7C 0f84474cffff je 0x1325ac9
01330E82 e879f1ccfe call 0
01330E87 64488b042500000000 mov rax, qword ptr fs:[0]
01330E90 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330E96 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330E9C c5fa101d38949408 vmovss xmm3, dword ptr [rip + 0x8949438]
01330EA4 49b81000000010000000 movabs r8, 0x1000000010
01330EAE 48bf0000000000010000 movabs rdi, 0x10000000000
01330EB8 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01330EBF 48097820 or qword ptr [rax + 0x20], rdi
01330EC3 e9014cffff jmp 0x1325ac9
01330EC8 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01330ECE c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
01330ED4 e827f1ccfe call 0
01330ED9 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330EDF c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330EE5 c5fa101def939408 vmovss xmm3, dword ptr [rip + 0x89493ef]
01330EED 49b81000000010000000 movabs r8, 0x1000000010
01330EF7 48bf0000000000010000 movabs rdi, 0x10000000000
01330F01 e9d14bffff jmp 0x1325ad7
01330F06 48833dca8d0b0900 cmp qword ptr [rip + 0x90b8dca], 0
01330F0E c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
01330F14 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01330F1A 7405 je 0x1330f21
01330F1C e8dff0ccfe call 0
01330F21 64488b042500000000 mov rax, qword ptr fs:[0]
01330F2A 48833d9e8d0b0900 cmp qword ptr [rip + 0x90b8d9e], 0
01330F32 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01330F3A 7405 je 0x1330f41
01330F3C e8bff0ccfe call 0
01330F41 64488b042500000000 mov rax, qword ptr fs:[0]
01330F4A 488d1daf5ad00a lea rbx, [rip + 0xad05aaf]
01330F51 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01330F58 4101c6 add r14d, eax
01330F5B 42800cb310 or byte ptr [rbx + r14*4], 0x10
01330F60 48833d708d0b0900 cmp qword ptr [rip + 0x90b8d70], 0
01330F68 7405 je 0x1330f6f
01330F6A e891f0ccfe call 0
01330F6F 64488b042500000000 mov rax, qword ptr fs:[0]
01330F78 48833d508d0b0900 cmp qword ptr [rip + 0x90b8d50], 0
01330F80 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01330F88 7405 je 0x1330f8f
01330F8A e871f0ccfe call 0
01330F8F 64488b042500000000 mov rax, qword ptr fs:[0]
01330F98 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01330F9F 4101c6 add r14d, eax
01330FA2 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01330FA8 48833d288d0b0900 cmp qword ptr [rip + 0x90b8d28], 0
01330FB0 7405 je 0x1330fb7
01330FB2 e849f0ccfe call 0
01330FB7 64488b042500000000 mov rax, qword ptr fs:[0]
01330FC0 48833d088d0b0900 cmp qword ptr [rip + 0x90b8d08], 0
01330FC8 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01330FD0 7405 je 0x1330fd7
01330FD2 e829f0ccfe call 0
01330FD7 64488b042500000000 mov rax, qword ptr fs:[0]
01330FE0 c5fa101df4929408 vmovss xmm3, dword ptr [rip + 0x89492f4]
01330FE8 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01330FEE c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01330FF4 48bf0000000000010000 movabs rdi, 0x10000000000
01330FFE 49b81000000010000000 movabs r8, 0x1000000010
01331008 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0133100F 4101c6 add r14d, eax
01331012 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
01331018 e9074bffff jmp 0x1325b24
0133101D e8deefccfe call 0
01331022 64488b042500000000 mov rax, qword ptr fs:[0]
0133102B 49b81000000010000000 movabs r8, 0x1000000010
01331035 48bf0000000000010000 movabs rdi, 0x10000000000
0133103F f68010ffffff06 test byte ptr [rax - 0xf0], 6
01331046 0f85344bffff jne 0x1325b80
0133104C e8afefccfe call 0
01331051 64488b042500000000 mov rax, qword ptr fs:[0]
0133105A 49b81000000010000000 movabs r8, 0x1000000010
01331064 48bf0000000000010000 movabs rdi, 0x10000000000
0133106E 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
01331074 e9fe4affff jmp 0x1325b77
01331079 4889f3 mov rbx, rsi
0133107C e87fefccfe call 0
01331081 64488b042500000000 mov rax, qword ptr fs:[0]
0133108A 49b81000000010000000 movabs r8, 0x1000000010
01331094 48bf0000000000010000 movabs rdi, 0x10000000000
0133109E 4889de mov rsi, rbx
013310A1 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
013310A9 0f842d4bffff je 0x1325bdc
013310AF e84cefccfe call 0
013310B4 64488b042500000000 mov rax, qword ptr fs:[0]
013310BD 49b81000000010000000 movabs r8, 0x1000000010
013310C7 48bf0000000000010000 movabs rdi, 0x10000000000
013310D1 4889de mov rsi, rbx
013310D4 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013310DB e9f84affff jmp 0x1325bd8
013310E0 4889f3 mov rbx, rsi
013310E3 e818efccfe call 0
013310E8 64488b042500000000 mov rax, qword ptr fs:[0]
013310F1 49b81000000010000000 movabs r8, 0x1000000010
013310FB 4889de mov rsi, rbx
013310FE 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01331106 0f84f74affff je 0x1325c03
0133110C e8efeeccfe call 0
01331111 64488b042500000000 mov rax, qword ptr fs:[0]
0133111A 49b81000000010000000 movabs r8, 0x1000000010
01331124 48bf0000000000010000 movabs rdi, 0x10000000000
0133112E 4889de mov rsi, rbx
01331131 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01331138 48097820 or qword ptr [rax + 0x20], rdi
0133113C e9c24affff jmp 0x1325c03
01331141 4889f3 mov rbx, rsi
01331144 e8b7eeccfe call 0
01331149 49b81000000010000000 movabs r8, 0x1000000010
01331153 4889de mov rsi, rbx
01331156 e9b64affff jmp 0x1325c11
0133115B 48833d758b0b0900 cmp qword ptr [rip + 0x90b8b75], 0
01331163 4889f3 mov rbx, rsi
01331166 7405 je 0x133116d
01331168 e893eeccfe call 0
0133116D 64488b042500000000 mov rax, qword ptr fs:[0]
01331176 48833d528b0b0900 cmp qword ptr [rip + 0x90b8b52], 0
0133117E 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
01331186 7405 je 0x133118d
01331188 e873eeccfe call 0
0133118D 64488b042500000000 mov rax, qword ptr fs:[0]
01331196 4c8d356358d00a lea r14, [rip + 0xad05863]
0133119D 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013311A4 4101c4 add r12d, eax
013311A7 43800ca610 or byte ptr [r14 + r12*4], 0x10
013311AC 48833d248b0b0900 cmp qword ptr [rip + 0x90b8b24], 0
013311B4 7405 je 0x13311bb
013311B6 e845eeccfe call 0
013311BB 64488b042500000000 mov rax, qword ptr fs:[0]
013311C4 48833d048b0b0900 cmp qword ptr [rip + 0x90b8b04], 0
013311CC 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
013311D4 7405 je 0x13311db
013311D6 e825eeccfe call 0
013311DB 64488b042500000000 mov rax, qword ptr fs:[0]
013311E4 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013311EB 4101c4 add r12d, eax
013311EE 43804ca61410 or byte ptr [r14 + r12*4 + 0x14], 0x10
013311F4 48833ddc8a0b0900 cmp qword ptr [rip + 0x90b8adc], 0
013311FC 7405 je 0x1331203
013311FE e8fdedccfe call 0
01331203 64488b042500000000 mov rax, qword ptr fs:[0]
0133120C 48833dbc8a0b0900 cmp qword ptr [rip + 0x90b8abc], 0
01331214 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0133121C 7405 je 0x1331223
0133121E e8ddedccfe call 0
01331223 64488b042500000000 mov rax, qword ptr fs:[0]
0133122C 4889de mov rsi, rbx
0133122F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01331236 4101c4 add r12d, eax
01331239 43804ca62810 or byte ptr [r14 + r12*4 + 0x28], 0x10
0133123F e91a4affff jmp 0x1325c5e
01331244 c5fa102590909408 vmovss xmm4, dword ptr [rip + 0x8949090]
0133124C 4531f6 xor r14d, r14d
0133124F 31db xor ebx, ebx
01331251 4531e4 xor r12d, r12d
01331254 48bf0000000000010000 movabs rdi, 0x10000000000
0133125E 49b81000000010000000 movabs r8, 0x1000000010
01331268 e9504bffff jmp 0x1325dbd
0133126D 488b4008 mov rax, qword ptr [rax + 8]
01331271 4885c0 test rax, rax
01331274 0f85e84affff jne 0x1325d62
0133127A 4531f6 xor r14d, r14d
0133127D e9f14affff jmp 0x1325d73
01331282 488b4008 mov rax, qword ptr [rax + 8]
01331286 e9f54affff jmp 0x1325d80
0133128B e870edccfe call 0
01331290 64488b042500000000 mov rax, qword ptr fs:[0]
01331299 c5fa10253b909408 vmovss xmm4, dword ptr [rip + 0x894903b]
013312A1 49b81000000010000000 movabs r8, 0x1000000010
013312AB 48bf0000000000010000 movabs rdi, 0x10000000000
013312B5 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
013312BD 0f843c4bffff je 0x1325dff
013312C3 e838edccfe call 0
013312C8 64488b042500000000 mov rax, qword ptr fs:[0]
013312D1 c5fa102503909408 vmovss xmm4, dword ptr [rip + 0x8949003]
013312D9 49b81000000010000000 movabs r8, 0x1000000010
013312E3 48bf0000000000010000 movabs rdi, 0x10000000000
013312ED 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013312F4 e9024bffff jmp 0x1325dfb
013312F9 e802edccfe call 0
013312FE 64488b042500000000 mov rax, qword ptr fs:[0]
01331307 c5fa1025cd8f9408 vmovss xmm4, dword ptr [rip + 0x8948fcd]
0133130F 49b81000000010000000 movabs r8, 0x1000000010
01331319 48bf0000000000010000 movabs rdi, 0x10000000000
01331323 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0133132B 0f84f54affff je 0x1325e26
01331331 e8caecccfe call 0
01331336 64488b042500000000 mov rax, qword ptr fs:[0]
0133133F c5fa1025958f9408 vmovss xmm4, dword ptr [rip + 0x8948f95]
01331347 49b81000000010000000 movabs r8, 0x1000000010
01331351 48bf0000000000010000 movabs rdi, 0x10000000000
0133135B 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01331362 48097820 or qword ptr [rax + 0x20], rdi
01331366 e9bb4affff jmp 0x1325e26
0133136B e890ecccfe call 0
01331370 c5fa1025648f9408 vmovss xmm4, dword ptr [rip + 0x8948f64]
01331378 49b81000000010000000 movabs r8, 0x1000000010
01331382 48bf0000000000010000 movabs rdi, 0x10000000000
0133138C e9a34affff jmp 0x1325e34
01331391 48833d3f890b0900 cmp qword ptr [rip + 0x90b893f], 0
01331399 7405 je 0x13313a0
0133139B e860ecccfe call 0
013313A0 64488b042500000000 mov rax, qword ptr fs:[0]
013313A9 48833d1f890b0900 cmp qword ptr [rip + 0x90b891f], 0
013313B1 440fb6a8bcfeffff movzx r13d, byte ptr [rax - 0x144]
013313B9 7405 je 0x13313c0
013313BB e840ecccfe call 0
013313C0 64488b042500000000 mov rax, qword ptr fs:[0]
013313C9 488d0d3056d00a lea rcx, [rip + 0xad05630]
013313D0 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013313D7 4101c5 add r13d, eax
013313DA 42800ca910 or byte ptr [rcx + r13*4], 0x10
013313DF 48833df1880b0900 cmp qword ptr [rip + 0x90b88f1], 0
013313E7 7405 je 0x13313ee
013313E9 e812ecccfe call 0
013313EE 64488b042500000000 mov rax, qword ptr fs:[0]
013313F7 48833dd1880b0900 cmp qword ptr [rip + 0x90b88d1], 0
013313FF 440fb6a8bcfeffff movzx r13d, byte ptr [rax - 0x144]
01331407 7405 je 0x133140e
01331409 e8f2ebccfe call 0
0133140E 64488b042500000000 mov rax, qword ptr fs:[0]
01331417 488d0de255d00a lea rcx, [rip + 0xad055e2]
0133141E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01331425 4101c5 add r13d, eax
01331428 42804ca91410 or byte ptr [rcx + r13*4 + 0x14], 0x10
0133142E 48833da2880b0900 cmp qword ptr [rip + 0x90b88a2], 0
01331436 7405 je 0x133143d
01331438 e8c3ebccfe call 0
0133143D 64488b042500000000 mov rax, qword ptr fs:[0]
01331446 48833d82880b0900 cmp qword ptr [rip + 0x90b8882], 0
0133144E 440fb6a8bcfeffff movzx r13d, byte ptr [rax - 0x144]
01331456 7405 je 0x133145d
01331458 e8a3ebccfe call 0
0133145D 64488b042500000000 mov rax, qword ptr fs:[0]
01331466 488d0d9355d00a lea rcx, [rip + 0xad05593]
0133146D c5fa1025678e9408 vmovss xmm4, dword ptr [rip + 0x8948e67]
01331475 48bf0000000000010000 movabs rdi, 0x10000000000
0133147F 49b81000000010000000 movabs r8, 0x1000000010
01331489 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01331490 4101c5 add r13d, eax
01331493 42804ca92810 or byte ptr [rcx + r13*4 + 0x28], 0x10
01331499 e9e349ffff jmp 0x1325e81
0133149E e85debccfe call 0
013314A3 64488b042500000000 mov rax, qword ptr fs:[0]
013314AC c5fa1025288e9408 vmovss xmm4, dword ptr [rip + 0x8948e28]
013314B4 49b81000000010000000 movabs r8, 0x1000000010
013314BE 48bf0000000000010000 movabs rdi, 0x10000000000
013314C8 f68010ffffff06 test byte ptr [rax - 0xf0], 6
013314CF 0f85f149ffff jne 0x1325ec6
013314D5 e826ebccfe call 0
013314DA 64488b042500000000 mov rax, qword ptr fs:[0]
013314E3 c5fa1025f18d9408 vmovss xmm4, dword ptr [rip + 0x8948df1]
013314EB 49b81000000010000000 movabs r8, 0x1000000010
013314F5 48bf0000000000010000 movabs rdi, 0x10000000000
013314FF 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
01331505 e9b349ffff jmp 0x1325ebd
0133150A 488b1d575e4f0c mov rbx, qword ptr [rip + 0xc4f5e57]
01331511 8b3d495e4f0c mov edi, dword ptr [rip + 0xc4f5e49]
01331517 babcc0e39b mov edx, 0x9be3c0bc
0133151C c5fa115c2410 vmovss dword ptr [rsp + 0x10], xmm3
01331522 c5fa116c2420 vmovss dword ptr [rsp + 0x20], xmm5
01331528 c5fa11742460 vmovss dword ptr [rsp + 0x60], xmm6
0133152E c5fa117c2450 vmovss dword ptr [rsp + 0x50], xmm7
01331534 c5fa119424c0000000 vmovss dword ptr [rsp + 0xc0], xmm2
0133153D 4889de mov rsi, rbx
01331540 e85bad8300 call 0x1b6c2a0
01331545 89c1 mov ecx, eax
01331547 83e00f and eax, 0xf
0133154A c5fa106c2420 vmovss xmm5, dword ptr [rsp + 0x20]
01331550 c5d25f0d44075f09 vmaxss xmm1, xmm5, dword ptr [rip + 0x95f0744]
01331558 c5fa107c2450 vmovss xmm7, dword ptr [rsp + 0x50]
0133155E c5fa10742460 vmovss xmm6, dword ptr [rsp + 0x60]
01331564 c5fa109424c0000000 vmovss xmm2, dword ptr [rsp + 0xc0]
0133156D c5fa105c2410 vmovss xmm3, dword ptr [rsp + 0x10]
01331573 c5fa1025618d9408 vmovss xmm4, dword ptr [rip + 0x8948d61]
0133157B 49b81000000010000000 movabs r8, 0x1000000010
01331585 48bf0000000000010000 movabs rdi, 0x10000000000
0133158F c1e904 shr ecx, 4
01331592 c1e004 shl eax, 4
01331595 4869c910010000 imul rcx, rcx, 0x110
0133159C 4801d9 add rcx, rbx
0133159F 488b440818 mov rax, qword ptr [rax + rcx + 0x18]
013315A4 c5f25ccd vsubss xmm1, xmm1, xmm5
013315A8 c5fa108004010000 vmovss xmm0, dword ptr [rax + 0x104]
013315B0 c4e279b9e9 vfmadd231ss xmm5, xmm0, xmm1
013315B5 c5c25f0de3065f09 vmaxss xmm1, xmm7, dword ptr [rip + 0x95f06e3]
013315BD c5f25ccf vsubss xmm1, xmm1, xmm7
013315C1 c4e279b9f9 vfmadd231ss xmm7, xmm0, xmm1
013315C6 c5ca5f0dd6065f09 vmaxss xmm1, xmm6, dword ptr [rip + 0x95f06d6]
013315CE c5f25cce vsubss xmm1, xmm1, xmm6
013315D2 c4e279b9f1 vfmadd231ss xmm6, xmm0, xmm1
013315D7 c5ea5f0dc9065f09 vmaxss xmm1, xmm2, dword ptr [rip + 0x95f06c9]
013315DF c5f25cca vsubss xmm1, xmm1, xmm2
013315E3 c4e279b9d1 vfmadd231ss xmm2, xmm0, xmm1
013315E8 e98749ffff jmp 0x1325f74
013315ED c5fa115c2410 vmovss dword ptr [rsp + 0x10], xmm3
013315F3 c5fa116c2420 vmovss dword ptr [rsp + 0x20], xmm5
013315F9 c5fa11742460 vmovss dword ptr [rsp + 0x60], xmm6
013315FF c5fa117c2450 vmovss dword ptr [rsp + 0x50], xmm7
01331605 c5fa119424c0000000 vmovss dword ptr [rsp + 0xc0], xmm2
0133160E c57a118424a0000000 vmovss dword ptr [rsp + 0xa0], xmm8
01331617 e8e4e9ccfe call 0
0133161C 64488b042500000000 mov rax, qword ptr fs:[0]
01331625 c57a108424a0000000 vmovss xmm8, dword ptr [rsp + 0xa0]
0133162E c5fa109424c0000000 vmovss xmm2, dword ptr [rsp + 0xc0]
01331637 c5fa107c2450 vmovss xmm7, dword ptr [rsp + 0x50]
0133163D c5fa10742460 vmovss xmm6, dword ptr [rsp + 0x60]
01331643 c5fa106c2420 vmovss xmm5, dword ptr [rsp + 0x20]
01331649 c5fa105c2410 vmovss xmm3, dword ptr [rsp + 0x10]
0133164F c5fa1025858c9408 vmovss xmm4, dword ptr [rip + 0x8948c85]
01331657 49b81000000010000000 movabs r8, 0x1000000010
01331661 48bf0000000000010000 movabs rdi, 0x10000000000
0133166B 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01331673 0f844549ffff je 0x1325fbe
01331679 e882e9ccfe call 0
0133167E 64488b042500000000 mov rax, qword ptr fs:[0]
01331687 c57a108424a0000000 vmovss xmm8, dword ptr [rsp + 0xa0]
01331690 c5fa109424c0000000 vmovss xmm2, dword ptr [rsp + 0xc0]
01331699 c5fa107c2450 vmovss xmm7, dword ptr [rsp + 0x50]
0133169F c5fa10742460 vmovss xmm6, dword ptr [rsp + 0x60]
013316A5 c5fa106c2420 vmovss xmm5, dword ptr [rsp + 0x20]
013316AB c5fa105c2410 vmovss xmm3, dword ptr [rsp + 0x10]
013316B1 c5fa1025238c9408 vmovss xmm4, dword ptr [rip + 0x8948c23]
013316B9 49b81000000010000000 movabs r8, 0x1000000010
013316C3 48bf0000000000010000 movabs rdi, 0x10000000000
013316CD 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013316D4 e9e148ffff jmp 0x1325fba
013316D9 c5fa115c2410 vmovss dword ptr [rsp + 0x10], xmm3
013316DF c5fa116c2420 vmovss dword ptr [rsp + 0x20], xmm5
013316E5 c5fa11742460 vmovss dword ptr [rsp + 0x60], xmm6
013316EB c5fa117c2450 vmovss dword ptr [rsp + 0x50], xmm7
013316F1 c5fa119424c0000000 vmovss dword ptr [rsp + 0xc0], xmm2
013316FA c57a118424a0000000 vmovss dword ptr [rsp + 0xa0], xmm8
01331703 e8f8e8ccfe call 0
01331708 64488b042500000000 mov rax, qword ptr fs:[0]
01331711 c57a108424a0000000 vmovss xmm8, dword ptr [rsp + 0xa0]
0133171A c5fa109424c0000000 vmovss xmm2, dword ptr [rsp + 0xc0]
01331723 c5fa107c2450 vmovss xmm7, dword ptr [rsp + 0x50]
01331729 c5fa10742460 vmovss xmm6, dword ptr [rsp + 0x60]
0133172F c5fa106c2420 vmovss xmm5, dword ptr [rsp + 0x20]
01331735 c5fa105c2410 vmovss xmm3, dword ptr [rsp + 0x10]
0133173B c5fa1025998b9408 vmovss xmm4, dword ptr [rip + 0x8948b99]
01331743 49b81000000010000000 movabs r8, 0x1000000010
0133174D 48bf0000000000010000 movabs rdi, 0x10000000000
01331757 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0133175F 0f848048ffff je 0x1325fe5
01331765 e896e8ccfe call 0
0133176A 64488b042500000000 mov rax, qword ptr fs:[0]
01331773 c57a108424a0000000 vmovss xmm8, dword ptr [rsp + 0xa0]
0133177C c5fa109424c0000000 vmovss xmm2, dword ptr [rsp + 0xc0]
01331785 c5fa107c2450 vmovss xmm7, dword ptr [rsp + 0x50]
0133178B c5fa10742460 vmovss xmm6, dword ptr [rsp + 0x60]
01331791 c5fa106c2420 vmovss xmm5, dword ptr [rsp + 0x20]
01331797 c5fa105c2410 vmovss xmm3, dword ptr [rsp + 0x10]
0133179D c5fa1025378b9408 vmovss xmm4, dword ptr [rip + 0x8948b37]
013317A5 49b81000000010000000 movabs r8, 0x1000000010
013317AF 48bf0000000000010000 movabs rdi, 0x10000000000
013317B9 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013317C0 48097820 or qword ptr [rax + 0x20], rdi
013317C4 e91c48ffff jmp 0x1325fe5
013317C9 c5fa115c2410 vmovss dword ptr [rsp + 0x10], xmm3
013317CF c5fa116c2420 vmovss dword ptr [rsp + 0x20], xmm5
013317D5 c5fa11742460 vmovss dword ptr [rsp + 0x60], xmm6
013317DB c5fa117c2450 vmovss dword ptr [rsp + 0x50], xmm7
013317E1 c5fa119424c0000000 vmovss dword ptr [rsp + 0xc0], xmm2
013317EA c57a118424a0000000 vmovss dword ptr [rsp + 0xa0], xmm8
013317F3 e808e8ccfe call 0
013317F8 c57a108424a0000000 vmovss xmm8, dword ptr [rsp + 0xa0]
01331801 c5fa109424c0000000 vmovss xmm2, dword ptr [rsp + 0xc0]
0133180A c5fa107c2450 vmovss xmm7, dword ptr [rsp + 0x50]
01331810 c5fa10742460 vmovss xmm6, dword ptr [rsp + 0x60]
01331816 c5fa106c2420 vmovss xmm5, dword ptr [rsp + 0x20]
0133181C c5fa105c2410 vmovss xmm3, dword ptr [rsp + 0x10]
01331822 c5fa1025b28a9408 vmovss xmm4, dword ptr [rip + 0x8948ab2]
0133182A 49b81000000010000000 movabs r8, 0x1000000010
01331834 48bf0000000000010000 movabs rdi, 0x10000000000
0133183E e9b047ffff jmp 0x1325ff3
01331843 48833d8d840b0900 cmp qword ptr [rip + 0x90b848d], 0
0133184B c57a118424a0000000 vmovss dword ptr [rsp + 0xa0], xmm8
01331854 c5fa119424c0000000 vmovss dword ptr [rsp + 0xc0], xmm2
0133185D c5fa117c2450 vmovss dword ptr [rsp + 0x50], xmm7
01331863 c5fa11742460 vmovss dword ptr [rsp + 0x60], xmm6
01331869 c5fa116c2420 vmovss dword ptr [rsp + 0x20], xmm5
0133186F c5fa115c2410 vmovss dword ptr [rsp + 0x10], xmm3
01331875 7405 je 0x133187c
01331877 e884e7ccfe call 0
0133187C 64488b042500000000 mov rax, qword ptr fs:[0]
01331885 48833d43840b0900 cmp qword ptr [rip + 0x90b8443], 0
0133188D 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
01331895 7405 je 0x133189c
01331897 e864e7ccfe call 0
0133189C 64488b042500000000 mov rax, qword ptr fs:[0]
013318A5 488d1d5451d00a lea rbx, [rip + 0xad05154]
013318AC 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013318B3 4101c4 add r12d, eax
013318B6 42800ca310 or byte ptr [rbx + r12*4], 0x10
013318BB 48833d15840b0900 cmp qword ptr [rip + 0x90b8415], 0
013318C3 7405 je 0x13318ca
013318C5 e836e7ccfe call 0
013318CA 64488b042500000000 mov rax, qword ptr fs:[0]
013318D3 48833df5830b0900 cmp qword ptr [rip + 0x90b83f5], 0
013318DB 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
013318E3 7405 je 0x13318ea
013318E5 e816e7ccfe call 0
013318EA 64488b042500000000 mov rax, qword ptr fs:[0]
013318F3 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013318FA 4101c4 add r12d, eax
013318FD 42804ca31410 or byte ptr [rbx + r12*4 + 0x14], 0x10
01331903 48833dcd830b0900 cmp qword ptr [rip + 0x90b83cd], 0
0133190B 7405 je 0x1331912
0133190D e8eee6ccfe call 0
01331912 64488b042500000000 mov rax, qword ptr fs:[0]
0133191B 48833dad830b0900 cmp qword ptr [rip + 0x90b83ad], 0
01331923 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0133192B 7405 je 0x1331932
0133192D e8cee6ccfe call 0
01331932 64488b042500000000 mov rax, qword ptr fs:[0]
0133193B c5fa102599899408 vmovss xmm4, dword ptr [rip + 0x8948999]
01331943 c5fa105c2410 vmovss xmm3, dword ptr [rsp + 0x10]
01331949 c5fa106c2420 vmovss xmm5, dword ptr [rsp + 0x20]
0133194F c5fa10742460 vmovss xmm6, dword ptr [rsp + 0x60]
01331955 c5fa107c2450 vmovss xmm7, dword ptr [rsp + 0x50]
0133195B c5fa109424c0000000 vmovss xmm2, dword ptr [rsp + 0xc0]
01331964 c57a108424a0000000 vmovss xmm8, dword ptr [rsp + 0xa0]
0133196D 48bf0000000000010000 movabs rdi, 0x10000000000
01331977 49b81000000010000000 movabs r8, 0x1000000010
01331981 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01331988 4101c4 add r12d, eax
0133198B 42804ca32810 or byte ptr [rbx + r12*4 + 0x28], 0x10
01331991 e9aa46ffff jmp 0x1326040
01331996 e865e6ccfe call 0
0133199B 64488b042500000000 mov rax, qword ptr fs:[0]
013319A4 c5fa102530899408 vmovss xmm4, dword ptr [rip + 0x8948930]
013319AC 49b81000000010000000 movabs r8, 0x1000000010
013319B6 48bf0000000000010000 movabs rdi, 0x10000000000
013319C0 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
013319C8 0f846847ffff je 0x1326136
013319CE e82de6ccfe call 0
013319D3 64488b042500000000 mov rax, qword ptr fs:[0]
013319DC c5fa1025f8889408 vmovss xmm4, dword ptr [rip + 0x89488f8]
013319E4 49b81000000010000000 movabs r8, 0x1000000010
013319EE 48bf0000000000010000 movabs rdi, 0x10000000000
013319F8 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013319FF e92e47ffff jmp 0x1326132
01331A04 e8f7e5ccfe call 0
01331A09 64488b042500000000 mov rax, qword ptr fs:[0]
01331A12 c5fa1025c2889408 vmovss xmm4, dword ptr [rip + 0x89488c2]
01331A1A 49b81000000010000000 movabs r8, 0x1000000010
01331A24 48bf0000000000010000 movabs rdi, 0x10000000000
01331A2E 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01331A36 0f842147ffff je 0x132615d
01331A3C e8bfe5ccfe call 0
01331A41 64488b042500000000 mov rax, qword ptr fs:[0]
01331A4A c5fa10258a889408 vmovss xmm4, dword ptr [rip + 0x894888a]
01331A52 49b81000000010000000 movabs r8, 0x1000000010
01331A5C 48bf0000000000010000 movabs rdi, 0x10000000000
01331A66 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01331A6D 48097820 or qword ptr [rax + 0x20], rdi
01331A71 e9e746ffff jmp 0x132615d
01331A76 e885e5ccfe call 0
01331A7B c5fa102559889408 vmovss xmm4, dword ptr [rip + 0x8948859]
01331A83 49b81000000010000000 movabs r8, 0x1000000010
01331A8D 48bf0000000000010000 movabs rdi, 0x10000000000
01331A97 e9cf46ffff jmp 0x132616b
01331A9C 48833d34820b0900 cmp qword ptr [rip + 0x90b8234], 0
01331AA4 7405 je 0x1331aab
01331AA6 e855e5ccfe call 0
01331AAB 64488b042500000000 mov rax, qword ptr fs:[0]
01331AB4 48833d14820b0900 cmp qword ptr [rip + 0x90b8214], 0
01331ABC 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
01331AC4 7405 je 0x1331acb
01331AC6 e835e5ccfe call 0
01331ACB 64488b042500000000 mov rax, qword ptr fs:[0]
01331AD4 4c8d35254fd00a lea r14, [rip + 0xad04f25]
01331ADB 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01331AE2 4101c4 add r12d, eax
01331AE5 43800ca610 or byte ptr [r14 + r12*4], 0x10
01331AEA 48833de6810b0900 cmp qword ptr [rip + 0x90b81e6], 0
01331AF2 7405 je 0x1331af9
01331AF4 e807e5ccfe call 0
01331AF9 64488b042500000000 mov rax, qword ptr fs:[0]
01331B02 48833dc6810b0900 cmp qword ptr [rip + 0x90b81c6], 0
01331B0A 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
01331B12 7405 je 0x1331b19
01331B14 e8e7e4ccfe call 0
01331B19 64488b042500000000 mov rax, qword ptr fs:[0]
01331B22 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01331B29 4101c4 add r12d, eax
01331B2C 43804ca61410 or byte ptr [r14 + r12*4 + 0x14], 0x10
01331B32 48833d9e810b0900 cmp qword ptr [rip + 0x90b819e], 0
01331B3A 7405 je 0x1331b41
01331B3C e8bfe4ccfe call 0
01331B41 64488b042500000000 mov rax, qword ptr fs:[0]
01331B4A 48833d7e810b0900 cmp qword ptr [rip + 0x90b817e], 0
01331B52 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
01331B5A 7405 je 0x1331b61
01331B5C e89fe4ccfe call 0
01331B61 64488b042500000000 mov rax, qword ptr fs:[0]
01331B6A c5fa10256a879408 vmovss xmm4, dword ptr [rip + 0x894876a]
01331B72 48bf0000000000010000 movabs rdi, 0x10000000000
01331B7C 49b81000000010000000 movabs r8, 0x1000000010
01331B86 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01331B8D 4101c4 add r12d, eax
01331B90 43804ca62810 or byte ptr [r14 + r12*4 + 0x28], 0x10
01331B96 e91d46ffff jmp 0x13261b8
01331B9B e860e4ccfe call 0
01331BA0 64488b042500000000 mov rax, qword ptr fs:[0]
01331BA9 c5fa10252b879408 vmovss xmm4, dword ptr [rip + 0x894872b]
01331BB1 49b81000000010000000 movabs r8, 0x1000000010
01331BBB 48bf0000000000010000 movabs rdi, 0x10000000000
01331BC5 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01331BCD 0f840547ffff je 0x13262d8
01331BD3 e828e4ccfe call 0
01331BD8 64488b042500000000 mov rax, qword ptr fs:[0]
01331BE1 c5fa1025f3869408 vmovss xmm4, dword ptr [rip + 0x89486f3]
01331BE9 49b81000000010000000 movabs r8, 0x1000000010
01331BF3 48bf0000000000010000 movabs rdi, 0x10000000000
01331BFD 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01331C04 e9cb46ffff jmp 0x13262d4
01331C09 e8f2e3ccfe call 0
01331C0E 64488b042500000000 mov rax, qword ptr fs:[0]
01331C17 c5fa1025bd869408 vmovss xmm4, dword ptr [rip + 0x89486bd]
01331C1F 49b81000000010000000 movabs r8, 0x1000000010
01331C29 48bf0000000000010000 movabs rdi, 0x10000000000
01331C33 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01331C3B 0f84be46ffff je 0x13262ff
01331C41 e8bae3ccfe call 0
01331C46 64488b042500000000 mov rax, qword ptr fs:[0]
01331C4F c5fa102585869408 vmovss xmm4, dword ptr [rip + 0x8948685]
01331C57 49b81000000010000000 movabs r8, 0x1000000010
01331C61 48bf0000000000010000 movabs rdi, 0x10000000000
01331C6B 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01331C72 48097820 or qword ptr [rax + 0x20], rdi
01331C76 e98446ffff jmp 0x13262ff
01331C7B e880e3ccfe call 0
01331C80 c5fa102554869408 vmovss xmm4, dword ptr [rip + 0x8948654]
01331C88 49b81000000010000000 movabs r8, 0x1000000010
01331C92 48bf0000000000010000 movabs rdi, 0x10000000000
01331C9C e96c46ffff jmp 0x132630d
01331CA1 48833d2f800b0900 cmp qword ptr [rip + 0x90b802f], 0
01331CA9 7405 je 0x1331cb0
01331CAB e850e3ccfe call 0
01331CB0 64488b042500000000 mov rax, qword ptr fs:[0]
01331CB9 48833d0f800b0900 cmp qword ptr [rip + 0x90b800f], 0
01331CC1 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
01331CC9 7405 je 0x1331cd0
01331CCB e830e3ccfe call 0
01331CD0 64488b042500000000 mov rax, qword ptr fs:[0]
01331CD9 4c8d35204dd00a lea r14, [rip + 0xad04d20]
01331CE0 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01331CE7 4101c4 add r12d, eax
01331CEA 43800ca610 or byte ptr [r14 + r12*4], 0x10
01331CEF 48833de17f0b0900 cmp qword ptr [rip + 0x90b7fe1], 0
01331CF7 7405 je 0x1331cfe
01331CF9 e802e3ccfe call 0
01331CFE 64488b042500000000 mov rax, qword ptr fs:[0]
01331D07 48833dc17f0b0900 cmp qword ptr [rip + 0x90b7fc1], 0
01331D0F 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
01331D17 7405 je 0x1331d1e
01331D19 e8e2e2ccfe call 0
01331D1E 64488b042500000000 mov rax, qword ptr fs:[0]
01331D27 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01331D2E 4101c4 add r12d, eax
01331D31 43804ca61410 or byte ptr [r14 + r12*4 + 0x14], 0x10
01331D37 48833d997f0b0900 cmp qword ptr [rip + 0x90b7f99], 0
01331D3F 7405 je 0x1331d46
01331D41 e8bae2ccfe call 0
01331D46 64488b042500000000 mov rax, qword ptr fs:[0]
01331D4F 48833d797f0b0900 cmp qword ptr [rip + 0x90b7f79], 0
01331D57 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
01331D5F 7405 je 0x1331d66
01331D61 e89ae2ccfe call 0
01331D66 64488b042500000000 mov rax, qword ptr fs:[0]
01331D6F c5fa102565859408 vmovss xmm4, dword ptr [rip + 0x8948565]
01331D77 48bf0000000000010000 movabs rdi, 0x10000000000
01331D81 49b81000000010000000 movabs r8, 0x1000000010
01331D8B 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01331D92 4101c4 add r12d, eax
01331D95 43804ca62810 or byte ptr [r14 + r12*4 + 0x28], 0x10
01331D9B e9ba45ffff jmp 0x132635a
01331DA0 e85be2ccfe call 0
01331DA5 64488b042500000000 mov rax, qword ptr fs:[0]
01331DAE c5fa102526859408 vmovss xmm4, dword ptr [rip + 0x8948526]
01331DB6 49b81000000010000000 movabs r8, 0x1000000010
01331DC0 48bf0000000000010000 movabs rdi, 0x10000000000
01331DCA 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01331DD2 0f845146ffff je 0x1326429
01331DD8 e823e2ccfe call 0
01331DDD 64488b042500000000 mov rax, qword ptr fs:[0]
01331DE6 c5fa1025ee849408 vmovss xmm4, dword ptr [rip + 0x89484ee]
01331DEE 49b81000000010000000 movabs r8, 0x1000000010
01331DF8 48bf0000000000010000 movabs rdi, 0x10000000000
01331E02 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01331E09 e91746ffff jmp 0x1326425
01331E0E e8ede1ccfe call 0
01331E13 64488b042500000000 mov rax, qword ptr fs:[0]
01331E1C c5fa1025b8849408 vmovss xmm4, dword ptr [rip + 0x89484b8]
01331E24 49b81000000010000000 movabs r8, 0x1000000010
01331E2E 48bf0000000000010000 movabs rdi, 0x10000000000
01331E38 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01331E40 0f840a46ffff je 0x1326450
01331E46 e8b5e1ccfe call 0
01331E4B 64488b042500000000 mov rax, qword ptr fs:[0]
01331E54 c5fa102580849408 vmovss xmm4, dword ptr [rip + 0x8948480]
01331E5C 49b81000000010000000 movabs r8, 0x1000000010
01331E66 48bf0000000000010000 movabs rdi, 0x10000000000
01331E70 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01331E77 48097820 or qword ptr [rax + 0x20], rdi
01331E7B e9d045ffff jmp 0x1326450
01331E80 e87be1ccfe call 0
01331E85 c5fa10254f849408 vmovss xmm4, dword ptr [rip + 0x894844f]
01331E8D 49b81000000010000000 movabs r8, 0x1000000010
01331E97 48bf0000000000010000 movabs rdi, 0x10000000000
01331EA1 e9b845ffff jmp 0x132645e
01331EA6 48833d2a7e0b0900 cmp qword ptr [rip + 0x90b7e2a], 0
01331EAE 7405 je 0x1331eb5
01331EB0 e84be1ccfe call 0
01331EB5 64488b042500000000 mov rax, qword ptr fs:[0]
01331EBE 48833d0a7e0b0900 cmp qword ptr [rip + 0x90b7e0a], 0
01331EC6 440fb6b8bcfeffff movzx r15d, byte ptr [rax - 0x144]
01331ECE 7405 je 0x1331ed5
01331ED0 e82be1ccfe call 0
01331ED5 64488b042500000000 mov rax, qword ptr fs:[0]
01331EDE 4c8d351b4bd00a lea r14, [rip + 0xad04b1b]
01331EE5 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01331EEC 4101c7 add r15d, eax
01331EEF 43800cbe10 or byte ptr [r14 + r15*4], 0x10
01331EF4 48833ddc7d0b0900 cmp qword ptr [rip + 0x90b7ddc], 0
01331EFC 7405 je 0x1331f03
01331EFE e8fde0ccfe call 0
01331F03 64488b042500000000 mov rax, qword ptr fs:[0]
01331F0C 48833dbc7d0b0900 cmp qword ptr [rip + 0x90b7dbc], 0
01331F14 440fb6b8bcfeffff movzx r15d, byte ptr [rax - 0x144]
01331F1C 7405 je 0x1331f23
01331F1E e8dde0ccfe call 0
01331F23 64488b042500000000 mov rax, qword ptr fs:[0]
01331F2C 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01331F33 4101c7 add r15d, eax
01331F36 43804cbe1410 or byte ptr [r14 + r15*4 + 0x14], 0x10
01331F3C 48833d947d0b0900 cmp qword ptr [rip + 0x90b7d94], 0
01331F44 7405 je 0x1331f4b
01331F46 e8b5e0ccfe call 0
01331F4B 64488b042500000000 mov rax, qword ptr fs:[0]
01331F54 48833d747d0b0900 cmp qword ptr [rip + 0x90b7d74], 0
01331F5C 440fb6b8bcfeffff movzx r15d, byte ptr [rax - 0x144]
01331F64 7405 je 0x1331f6b
01331F66 e895e0ccfe call 0
01331F6B 64488b042500000000 mov rax, qword ptr fs:[0]
01331F74 c5fa102560839408 vmovss xmm4, dword ptr [rip + 0x8948360]
01331F7C 48bf0000000000010000 movabs rdi, 0x10000000000
01331F86 49b81000000010000000 movabs r8, 0x1000000010
01331F90 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01331F97 4101c7 add r15d, eax
01331F9A 43804cbe2810 or byte ptr [r14 + r15*4 + 0x28], 0x10
01331FA0 e90645ffff jmp 0x13264ab
01331FA5 e856e0ccfe call 0
01331FAA 64488b042500000000 mov rax, qword ptr fs:[0]
01331FB3 c5fa102521839408 vmovss xmm4, dword ptr [rip + 0x8948321]
01331FBB 49b81000000010000000 movabs r8, 0x1000000010
01331FC5 48bf0000000000010000 movabs rdi, 0x10000000000
01331FCF 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01331FD7 0f842a45ffff je 0x1326507
01331FDD e81ee0ccfe call 0
01331FE2 64488b042500000000 mov rax, qword ptr fs:[0]
01331FEB c5fa1025e9829408 vmovss xmm4, dword ptr [rip + 0x89482e9]
01331FF3 49b81000000010000000 movabs r8, 0x1000000010
01331FFD 48bf0000000000010000 movabs rdi, 0x10000000000
01332007 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0133200E e9f044ffff jmp 0x1326503
01332013 e8e8dfccfe call 0
01332018 64488b042500000000 mov rax, qword ptr fs:[0]
01332021 c5fa1025b3829408 vmovss xmm4, dword ptr [rip + 0x89482b3]
01332029 49b81000000010000000 movabs r8, 0x1000000010
01332033 48bf0000000000010000 movabs rdi, 0x10000000000
0133203D 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01332045 0f84e344ffff je 0x132652e
0133204B e8b0dfccfe call 0
01332050 64488b042500000000 mov rax, qword ptr fs:[0]
01332059 c5fa10257b829408 vmovss xmm4, dword ptr [rip + 0x894827b]
01332061 49b81000000010000000 movabs r8, 0x1000000010
0133206B 48bf0000000000010000 movabs rdi, 0x10000000000
01332075 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0133207C 48097820 or qword ptr [rax + 0x20], rdi
01332080 e9a944ffff jmp 0x132652e
01332085 e876dfccfe call 0
0133208A c5fa10254a829408 vmovss xmm4, dword ptr [rip + 0x894824a]
01332092 49b81000000010000000 movabs r8, 0x1000000010
0133209C 48bf0000000000010000 movabs rdi, 0x10000000000
013320A6 e99144ffff jmp 0x132653c
013320AB 48833d257c0b0900 cmp qword ptr [rip + 0x90b7c25], 0
013320B3 7405 je 0x13320ba
013320B5 e846dfccfe call 0
013320BA 64488b042500000000 mov rax, qword ptr fs:[0]
013320C3 48833d057c0b0900 cmp qword ptr [rip + 0x90b7c05], 0
013320CB 440fb6b8bcfeffff movzx r15d, byte ptr [rax - 0x144]
013320D3 7405 je 0x13320da
013320D5 e826dfccfe call 0
013320DA 64488b042500000000 mov rax, qword ptr fs:[0]
013320E3 4c8d351649d00a lea r14, [rip + 0xad04916]
013320EA 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013320F1 4101c7 add r15d, eax
013320F4 43800cbe10 or byte ptr [r14 + r15*4], 0x10
013320F9 48833dd77b0b0900 cmp qword ptr [rip + 0x90b7bd7], 0
01332101 7405 je 0x1332108
01332103 e8f8deccfe call 0
01332108 64488b042500000000 mov rax, qword ptr fs:[0]
01332111 48833db77b0b0900 cmp qword ptr [rip + 0x90b7bb7], 0
01332119 440fb6b8bcfeffff movzx r15d, byte ptr [rax - 0x144]
01332121 7405 je 0x1332128
01332123 e8d8deccfe call 0
01332128 64488b042500000000 mov rax, qword ptr fs:[0]
01332131 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01332138 4101c7 add r15d, eax
0133213B 43804cbe1410 or byte ptr [r14 + r15*4 + 0x14], 0x10
01332141 48833d8f7b0b0900 cmp qword ptr [rip + 0x90b7b8f], 0
01332149 7405 je 0x1332150
0133214B e8b0deccfe call 0
01332150 64488b042500000000 mov rax, qword ptr fs:[0]
01332159 48833d6f7b0b0900 cmp qword ptr [rip + 0x90b7b6f], 0
01332161 440fb6b8bcfeffff movzx r15d, byte ptr [rax - 0x144]
01332169 7405 je 0x1332170
0133216B e890deccfe call 0
01332170 64488b042500000000 mov rax, qword ptr fs:[0]
01332179 c5fa10255b819408 vmovss xmm4, dword ptr [rip + 0x894815b]
01332181 48bf0000000000010000 movabs rdi, 0x10000000000
0133218B 49b81000000010000000 movabs r8, 0x1000000010
01332195 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0133219C 4101c7 add r15d, eax
0133219F 43804cbe2810 or byte ptr [r14 + r15*4 + 0x28], 0x10
013321A5 e9df43ffff jmp 0x1326589
013321AA e851deccfe call 0
013321AF 64488b042500000000 mov rax, qword ptr fs:[0]
013321B8 c5fa10251c819408 vmovss xmm4, dword ptr [rip + 0x894811c]
013321C0 49b81000000010000000 movabs r8, 0x1000000010
013321CA 48bf0000000000010000 movabs rdi, 0x10000000000
013321D4 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
013321DC 0f84f143ffff je 0x13265d3
013321E2 e819deccfe call 0
013321E7 64488b042500000000 mov rax, qword ptr fs:[0]
013321F0 c5fa1025e4809408 vmovss xmm4, dword ptr [rip + 0x89480e4]
013321F8 49b81000000010000000 movabs r8, 0x1000000010
01332202 48bf0000000000010000 movabs rdi, 0x10000000000
0133220C 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01332213 e9b743ffff jmp 0x13265cf
01332218 e8e3ddccfe call 0
0133221D 64488b042500000000 mov rax, qword ptr fs:[0]
01332226 c5fa1025ae809408 vmovss xmm4, dword ptr [rip + 0x89480ae]
0133222E 49b81000000010000000 movabs r8, 0x1000000010
01332238 48bf0000000000010000 movabs rdi, 0x10000000000
01332242 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0133224A 0f84aa43ffff je 0x13265fa
01332250 e8abddccfe call 0
01332255 64488b042500000000 mov rax, qword ptr fs:[0]
0133225E c5fa102576809408 vmovss xmm4, dword ptr [rip + 0x8948076]
01332266 49b81000000010000000 movabs r8, 0x1000000010
01332270 48bf0000000000010000 movabs rdi, 0x10000000000
0133227A 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01332281 48097820 or qword ptr [rax + 0x20], rdi
01332285 e97043ffff jmp 0x13265fa
0133228A e871ddccfe call 0
0133228F c5fa102545809408 vmovss xmm4, dword ptr [rip + 0x8948045]
01332297 49b81000000010000000 movabs r8, 0x1000000010
013322A1 48bf0000000000010000 movabs rdi, 0x10000000000
013322AB e95843ffff jmp 0x1326608
013322B0 48833d207a0b0900 cmp qword ptr [rip + 0x90b7a20], 0
013322B8 7405 je 0x13322bf
013322BA e841ddccfe call 0
013322BF 64488b042500000000 mov rax, qword ptr fs:[0]
013322C8 48833d007a0b0900 cmp qword ptr [rip + 0x90b7a00], 0
013322D0 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
013322D8 7405 je 0x13322df
013322DA e821ddccfe call 0
013322DF 64488b042500000000 mov rax, qword ptr fs:[0]
013322E8 488d1d1147d00a lea rbx, [rip + 0xad04711]
013322EF 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013322F6 4101c6 add r14d, eax
013322F9 42800cb310 or byte ptr [rbx + r14*4], 0x10
013322FE 48833dd2790b0900 cmp qword ptr [rip + 0x90b79d2], 0
01332306 7405 je 0x133230d
01332308 e8f3dcccfe call 0
0133230D 64488b042500000000 mov rax, qword ptr fs:[0]
01332316 48833db2790b0900 cmp qword ptr [rip + 0x90b79b2], 0
0133231E 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01332326 7405 je 0x133232d
01332328 e8d3dcccfe call 0
0133232D 64488b042500000000 mov rax, qword ptr fs:[0]
01332336 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0133233D 4101c6 add r14d, eax
01332340 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01332346 48833d8a790b0900 cmp qword ptr [rip + 0x90b798a], 0
0133234E 7405 je 0x1332355
01332350 e8abdcccfe call 0
01332355 64488b042500000000 mov rax, qword ptr fs:[0]
0133235E 48833d6a790b0900 cmp qword ptr [rip + 0x90b796a], 0
01332366 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0133236E 7405 je 0x1332375
01332370 e88bdcccfe call 0
01332375 64488b042500000000 mov rax, qword ptr fs:[0]
0133237E c5fa1025567f9408 vmovss xmm4, dword ptr [rip + 0x8947f56]
01332386 48bf0000000000010000 movabs rdi, 0x10000000000
01332390 49b81000000010000000 movabs r8, 0x1000000010
0133239A 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013323A1 4101c6 add r14d, eax
013323A4 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
013323AA e9a642ffff jmp 0x1326655
013323AF c5fa11542410 vmovss dword ptr [rsp + 0x10], xmm2
013323B5 e846dcccfe call 0
013323BA 64488b042500000000 mov rax, qword ptr fs:[0]
013323C3 c5fa10542410 vmovss xmm2, dword ptr [rsp + 0x10]
013323C9 c5fa10250b7f9408 vmovss xmm4, dword ptr [rip + 0x8947f0b]
013323D1 49b81000000010000000 movabs r8, 0x1000000010
013323DB 48bf0000000000010000 movabs rdi, 0x10000000000
013323E5 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
013323ED 0f84ba42ffff je 0x13266ad
013323F3 e808dcccfe call 0
013323F8 64488b042500000000 mov rax, qword ptr fs:[0]
01332401 c5fa10542410 vmovss xmm2, dword ptr [rsp + 0x10]
01332407 c5fa1025cd7e9408 vmovss xmm4, dword ptr [rip + 0x8947ecd]
0133240F 49b81000000010000000 movabs r8, 0x1000000010
01332419 48bf0000000000010000 movabs rdi, 0x10000000000
01332423 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0133242A e97a42ffff jmp 0x13266a9
0133242F c5fa11542410 vmovss dword ptr [rsp + 0x10], xmm2
01332435 e8c6dbccfe call 0
0133243A 64488b042500000000 mov rax, qword ptr fs:[0]
01332443 c5fa10542410 vmovss xmm2, dword ptr [rsp + 0x10]
01332449 c5fa10258b7e9408 vmovss xmm4, dword ptr [rip + 0x8947e8b]
01332451 49b81000000010000000 movabs r8, 0x1000000010
0133245B 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01332463 0f846b42ffff je 0x13266d4
01332469 e892dbccfe call 0
0133246E 64488b042500000000 mov rax, qword ptr fs:[0]
01332477 c5fa10542410 vmovss xmm2, dword ptr [rsp + 0x10]
0133247D c5fa1025577e9408 vmovss xmm4, dword ptr [rip + 0x8947e57]
01332485 49b81000000010000000 movabs r8, 0x1000000010
0133248F 48bf0000000000010000 movabs rdi, 0x10000000000
01332499 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013324A0 48097820 or qword ptr [rax + 0x20], rdi
013324A4 e92b42ffff jmp 0x13266d4
013324A9 c5fa11542410 vmovss dword ptr [rsp + 0x10], xmm2
013324AF e84cdbccfe call 0
013324B4 c5fa10542410 vmovss xmm2, dword ptr [rsp + 0x10]
013324BA c5fa10251a7e9408 vmovss xmm4, dword ptr [rip + 0x8947e1a]
013324C2 49b81000000010000000 movabs r8, 0x1000000010
013324CC e91142ffff jmp 0x13266e2
013324D1 48833dff770b0900 cmp qword ptr [rip + 0x90b77ff], 0
013324D9 c5fa11542410 vmovss dword ptr [rsp + 0x10], xmm2
013324DF 7405 je 0x13324e6
013324E1 e81adbccfe call 0
013324E6 64488b042500000000 mov rax, qword ptr fs:[0]
013324EF 48833dd9770b0900 cmp qword ptr [rip + 0x90b77d9], 0
013324F7 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
013324FF 7405 je 0x1332506
01332501 e8fadaccfe call 0
01332506 64488b042500000000 mov rax, qword ptr fs:[0]
0133250F 488d1dea44d00a lea rbx, [rip + 0xad044ea]
01332516 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0133251D 4101c6 add r14d, eax
01332520 42800cb310 or byte ptr [rbx + r14*4], 0x10
01332525 48833dab770b0900 cmp qword ptr [rip + 0x90b77ab], 0
0133252D 7405 je 0x1332534
0133252F e8ccdaccfe call 0
01332534 64488b042500000000 mov rax, qword ptr fs:[0]
0133253D 48833d8b770b0900 cmp qword ptr [rip + 0x90b778b], 0
01332545 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0133254D 7405 je 0x1332554
0133254F e8acdaccfe call 0
01332554 64488b042500000000 mov rax, qword ptr fs:[0]
0133255D 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01332564 4101c6 add r14d, eax
01332567 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
0133256D 48833d63770b0900 cmp qword ptr [rip + 0x90b7763], 0
01332575 7405 je 0x133257c
01332577 e884daccfe call 0
0133257C 64488b042500000000 mov rax, qword ptr fs:[0]
01332585 48833d43770b0900 cmp qword ptr [rip + 0x90b7743], 0
0133258D 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01332595 7405 je 0x133259c
01332597 e864daccfe call 0
0133259C 64488b042500000000 mov rax, qword ptr fs:[0]
013325A5 c5fa10252f7d9408 vmovss xmm4, dword ptr [rip + 0x8947d2f]
013325AD c5fa10542410 vmovss xmm2, dword ptr [rsp + 0x10]
013325B3 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013325BA 4101c6 add r14d, eax
013325BD 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
013325C3 e96741ffff jmp 0x132672f
013325C8 e833daccfe call 0
013325CD c5fa1025077d9408 vmovss xmm4, dword ptr [rip + 0x8947d07]
013325D5 e9d241ffff jmp 0x13267ac
013325DA c4e27918055d9a9408 vbroadcastss xmm0, dword ptr [rip + 0x8949a5d]
013325E3 c4e279180da4a19408 vbroadcastss xmm1, dword ptr [rip + 0x894a1a4]
013325EC e9c844ffff jmp 0x1326ab9
013325F1 4c8db424a0050000 lea r14, [rsp + 0x5a0]
013325F9 4889de mov rsi, rbx
013325FC 31d2 xor edx, edx
013325FE 31c9 xor ecx, ecx
01332600 4c89f7 mov rdi, r14
01332603 e8a84b1705 call 0x64a71b0
01332608 c4c1781006 vmovups xmm0, xmmword ptr [r14]
0133260D c4c178104e10 vmovups xmm1, xmmword ptr [r14 + 0x10]
01332613 448bb3f4000000 mov r14d, dword ptr [rbx + 0xf4]
0133261A e90c43ffff jmp 0x132692b
0133261F 4c8db424a0050000 lea r14, [rsp + 0x5a0]
01332627 4889de mov rsi, rbx
0133262A 4489e2 mov edx, r12d
0133262D 4489f9 mov ecx, r15d
01332630 4c89f7 mov rdi, r14
01332633 e8784b1705 call 0x64a71b0
01332638 c4c1781006 vmovups xmm0, xmmword ptr [r14]
0133263D c4c178104e10 vmovups xmm1, xmmword ptr [r14 + 0x10]
01332643 e95744ffff jmp 0x1326a9f
01332648 c5f81015b0951e0c vmovups xmm2, xmmword ptr [rip + 0xc1e95b0]
01332650 c5f8111548951e0c vmovups xmmword ptr [rip + 0xc1e9548], xmm2
01332658 c5fa10157c7c9408 vmovss xmm2, dword ptr [rip + 0x8947c7c]
01332660 c5f828f3 vmovaps xmm6, xmm3
01332664 e9231effff jmp 0x132448c
01332669 e892d9ccfe call 0
0133266E 64488b042500000000 mov rax, qword ptr fs:[0]
01332677 c5fa10255d7c9408 vmovss xmm4, dword ptr [rip + 0x8947c5d]
0133267F 49b81000000010000000 movabs r8, 0x1000000010
01332689 48bf0000000000010000 movabs rdi, 0x10000000000
01332693 f68010ffffff06 test byte ptr [rax - 0xf0], 6
0133269A 0f85373affff jne 0x13260d7
013326A0 e85bd9ccfe call 0
013326A5 64488b042500000000 mov rax, qword ptr fs:[0]
013326AE c5fa1025267c9408 vmovss xmm4, dword ptr [rip + 0x8947c26]
013326B6 49b81000000010000000 movabs r8, 0x1000000010
013326C0 48bf0000000000010000 movabs rdi, 0x10000000000
013326CA 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
013326D0 e9f939ffff jmp 0x13260ce
013326D5 e826d9ccfe call 0
013326DA 64488b042500000000 mov rax, qword ptr fs:[0]
013326E3 c5fa1025f17b9408 vmovss xmm4, dword ptr [rip + 0x8947bf1]
013326EB 49b81000000010000000 movabs r8, 0x1000000010
013326F5 48bf0000000000010000 movabs rdi, 0x10000000000
013326FF f68010ffffff06 test byte ptr [rax - 0xf0], 6
01332706 0f85f03affff jne 0x13261fc
0133270C e8efd8ccfe call 0
01332711 64488b042500000000 mov rax, qword ptr fs:[0]
0133271A c5fa1025ba7b9408 vmovss xmm4, dword ptr [rip + 0x8947bba]
01332722 49b81000000010000000 movabs r8, 0x1000000010
0133272C 48bf0000000000010000 movabs rdi, 0x10000000000
01332736 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
0133273C e9b23affff jmp 0x13261f3
01332741 e8bad8ccfe call 0
01332746 64488b042500000000 mov rax, qword ptr fs:[0]
0133274F c5fa1025857b9408 vmovss xmm4, dword ptr [rip + 0x8947b85]
01332757 49b81000000010000000 movabs r8, 0x1000000010
01332761 48bf0000000000010000 movabs rdi, 0x10000000000
0133276B f68010ffffff06 test byte ptr [rax - 0xf0], 6
01332772 0f85273cffff jne 0x132639f
01332778 e883d8ccfe call 0
0133277D 64488b042500000000 mov rax, qword ptr fs:[0]
01332786 c5fa10254e7b9408 vmovss xmm4, dword ptr [rip + 0x8947b4e]
0133278E 49b81000000010000000 movabs r8, 0x1000000010
01332798 48bf0000000000010000 movabs rdi, 0x10000000000
013327A2 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
013327A8 e9e93bffff jmp 0x1326396
013327AD 83e1fe and ecx, 0xfffffffe
013327B0 83f902 cmp ecx, 2
013327B3 0f859ce5feff jne 0x1320d55
013327B9 c5fa1005077c9f0b vmovss xmm0, dword ptr [rip + 0xb9f7c07]
013327C1 c5fa100d137b9408 vmovss xmm1, dword ptr [rip + 0x8947b13]
013327C9 488b05607b9f0b mov rax, qword ptr [rip + 0xb9f7b60]
013327D0 c5e857d2 vxorps xmm2, xmm2, xmm2
013327D4 c5fa58c0 vaddss xmm0, xmm0, xmm0
013327D8 c5f25dc8 vminss xmm1, xmm1, xmm0
013327DC c5fac2c201 vcmpltss xmm0, xmm0, xmm2
013327E1 c5f855c9 vandnps xmm1, xmm0, xmm1
013327E5 c5fa10403c vmovss xmm0, dword ptr [rax + 0x3c]
013327EA c5fa5805eebc9408 vaddss xmm0, xmm0, dword ptr [rip + 0x894bcee]
013327F2 c4e271a905098b9408 vfmadd213ss xmm0, xmm1, dword ptr [rip + 0x8948b09]
013327FB e955e5feff jmp 0x1320d55
01332800 c4e27d180573949408 vbroadcastss ymm0, dword ptr [rip + 0x8949473]
01332809 c5fc560def41d00a vorps ymm1, ymm0, ymmword ptr [rip + 0xad041ef]
01332811 49b81000000010000000 movabs r8, 0x1000000010
0133281B 48bf0000000000010000 movabs rdi, 0x10000000000
01332825 c5fc110dd341d00a vmovups ymmword ptr [rip + 0xad041d3], ymm1
0133282D c5f85605eb41d00a vorps xmm0, xmm0, xmmword ptr [rip + 0xad041eb]
01332835 c5f81105e341d00a vmovups xmmword ptr [rip + 0xad041e3], xmm0
0133283D 4c0905ec41d00a or qword ptr [rip + 0xad041ec], r8
01332844 800ded41d00a10 or byte ptr [rip + 0xad041ed], 0x10
0133284B e9a5d8ffff jmp 0x13300f5
01332850 64488b042500000000 mov rax, qword ptr fs:[0]
01332859 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01332860 4885c0 test rax, rax
01332863 0f851ed7ffff jne 0x132ff87
01332869 e927d7ffff jmp 0x132ff95
0133286E 64488b042500000000 mov rax, qword ptr fs:[0]
01332877 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0133287E 4885c0 test rax, rax
01332881 0f8549d7ffff jne 0x132ffd0
01332887 e952d7ffff jmp 0x132ffde
0133288C c5fa100424 vmovss xmm0, dword ptr [rsp]
01332891 c5fa104c2420 vmovss xmm1, dword ptr [rsp + 0x20]
01332897 b800010000 mov eax, 0x100
0133289C e9fbe4feff jmp 0x1320d9c
013328A1 c5fa101c24 vmovss xmm3, dword ptr [rsp]
013328A6 b800010000 mov eax, 0x100
013328AB e9d4e5feff jmp 0x1320e84
013328B0 8d4b01 lea ecx, [rbx + 1]
013328B3 89d8 mov eax, ebx
013328B5 f00fb10d23b4080a lock cmpxchg dword ptr [rip + 0xa08b423], ecx
013328BD 0f842c030000 je 0x1332bef
013328C3 89c3 mov ebx, eax
013328C5 a90000ff01 test eax, 0x1ff0000
013328CA 74e4 je 0x13328b0
013328CC 8d8b00010000 lea ecx, [rbx + 0x100]
013328D2 89d8 mov eax, ebx
013328D4 f00fb10d04b4080a lock cmpxchg dword ptr [rip + 0xa08b404], ecx
013328DC 75e5 jne 0x13328c3
013328DE 488b1503b4080a mov rdx, qword ptr [rip + 0xa08b403]
013328E5 488b0dfcb3080a mov rcx, qword ptr [rip + 0xa08b3fc]
013328EC c1ea07 shr edx, 7
013328EF 81e2ffffff00 and edx, 0xffffff
013328F5 7432 je 0x1332929
013328F7 660f1f840000000000 nop word ptr [rax + rax]
01332900 4c39c1 cmp rcx, r8
01332903 0f8cea1d0000 jl 0x13346f3
01332909 488d3439 lea rsi, [rcx + rdi]
0133290D 4889c8 mov rax, rcx
01332910 f0480fb135cfb3080a lock cmpxchg qword ptr [rip + 0xa08b3cf], rsi
01332919 4839c1 cmp rcx, rax
0133291C 4889c1 mov rcx, rax
0133291F 0f840e020000 je 0x1332b33
01332925 ffca dec edx
01332927 75d7 jne 0x1332900
01332929 4c8b35b8b3080a mov r14, qword ptr [rip + 0xa08b3b8]
01332930 4d39c6 cmp r14, r8
01332933 0f8d39010000 jge 0x1332a72
01332939 8a0539d0db0c mov al, byte ptr [rip + 0xcdbd039]
0133293F 84c0 test al, al
01332941 0f8414200000 je 0x133495b
01332947 4c8b3d22d0db0c mov r15, qword ptr [rip + 0xcdbd022]
0133294E 4589f5 mov r13d, r14d
01332951 4489f0 mov eax, r14d
01332954 247f and al, 0x7f
01332956 4183e57f and r13d, 0x7f
0133295A 440fb6e0 movzx r12d, al
0133295E b8ff000000 mov eax, 0xff
01332963 4c893d6eb2db0c mov qword ptr [rip + 0xcdbb26e], r15
0133296A 4983fd7f cmp r13, 0x7f
0133296E 440f44e0 cmove r12d, eax
01332972 0f851b010000 jne 0x1332a93
01332978 66418b8f78040000 mov cx, word ptr [r15 + 0x478]
01332980 4489f2 mov edx, r14d
01332983 81e280ffff7f and edx, 0x7fffff80
01332989 4189cd mov r13d, ecx
0133298C 41b9ff000000 mov r9d, 0xff
01332992 4183e57f and r13d, 0x7f
01332996 664183fd7f cmp r13w, 0x7f
0133299B 450f44e9 cmove r13d, r9d
0133299F 438a842ff8030000 mov al, byte ptr [r15 + r13 + 0x3f8]
013329A7 247f and al, 0x7f
013329A9 3c7f cmp al, 0x7f
013329AB 0fb6f0 movzx esi, al
013329AE 8d8180000000 lea eax, [rcx + 0x80]
013329B4 410f44f1 cmove esi, r9d
013329B8 25807f0000 and eax, 0x7f80
013329BD 4421ce and esi, r9d
013329C0 09c6 or esi, eax
013329C2 89c8 mov eax, ecx
013329C4 66f0410fb1b778040000 lock cmpxchg word ptr [r15 + 0x478], si
013329CE 6639c1 cmp cx, ax
013329D1 89c1 mov ecx, eax
013329D3 75b4 jne 0x1332989
013329D5 4c89f0 mov rax, r14
013329D8 4489e9 mov ecx, r13d
013329DB 43c6842ff803000001 mov byte ptr [r15 + r13 + 0x3f8], 1
013329E4 4821f8 and rax, rdi
013329E7 83e17f and ecx, 0x7f
013329EA 4801f8 add rax, rdi
013329ED 4809d0 or rax, rdx
013329F0 4809c1 or rcx, rax
013329F3 4c89f0 mov rax, r14
013329F6 f0480fb10de9b2080a lock cmpxchg qword ptr [rip + 0xa08b2e9], rcx
013329FF 4989c4 mov r12, rax
01332A02 4939c6 cmp r14, rax
01332A05 0f85201e0000 jne 0x133482b
01332A0B 4b8b3cef mov rdi, qword ptr [r15 + r13*8]
01332A0F 4c89f0 mov rax, r14
01332A12 be01000000 mov esi, 1
01332A17 31d2 xor edx, edx
01332A19 48c1e820 shr rax, 0x20
01332A1D 29c6 sub esi, eax
01332A1F 48ffcf dec rdi
01332A22 e8c94bc307 call 0x8f675f0
01332A27 438a8c2ff8030000 mov cl, byte ptr [r15 + r13 + 0x3f8]
01332A2F 49b80000000001000000 movabs r8, 0x100000000
01332A39 89ca mov edx, ecx
01332A3B 80e27f and dl, 0x7f
01332A3E 80fa01 cmp dl, 1
01332A41 7516 jne 0x1332a59
01332A43 89c8 mov eax, ecx
01332A45 b2ff mov dl, 0xff
01332A47 f0430fb0942ff8030000 lock cmpxchg byte ptr [r15 + r13 + 0x3f8], dl
01332A51 38c1 cmp cl, al
01332A53 89c1 mov ecx, eax
01332A55 75e2 jne 0x1332a39
01332A57 eb7f jmp 0x1332ad8
01332A59 feca dec dl
01332A5B 89c8 mov eax, ecx
01332A5D f0430fb0942ff8030000 lock cmpxchg byte ptr [r15 + r13 + 0x3f8], dl
01332A67 38c1 cmp cl, al
01332A69 89c1 mov ecx, eax
01332A6B 75cc jne 0x1332a39
01332A6D e9ac000000 jmp 0x1332b1e
01332A72 498d0c3e lea rcx, [r14 + rdi]
01332A76 4c89f0 mov rax, r14
01332A79 f0480fb10d66b2080a lock cmpxchg qword ptr [rip + 0xa08b266], rcx
01332A82 4939c6 cmp r14, rax
01332A85 4989c6 mov r14, rax
01332A88 0f85a2feffff jne 0x1332930
01332A8E e9a0000000 jmp 0x1332b33
01332A93 438a8c2ff8030000 mov cl, byte ptr [r15 + r13 + 0x3f8]
01332A9B 0f1f440000 nop dword ptr [rax + rax]
01332AA0 84c9 test cl, cl
01332AA2 0f8881feffff js 0x1332929
01332AA8 8d5101 lea edx, [rcx + 1]
01332AAB 89c8 mov eax, ecx
01332AAD f0430fb0942ff8030000 lock cmpxchg byte ptr [r15 + r13 + 0x3f8], dl
01332AB7 38c1 cmp cl, al
01332AB9 89c1 mov ecx, eax
01332ABB 75e3 jne 0x1332aa0
01332ABD 498d0c3e lea rcx, [r14 + rdi]
01332AC1 4c89f0 mov rax, r14
01332AC4 f0480fb10d1bb2080a lock cmpxchg qword ptr [rip + 0xa08b21b], rcx
01332ACD 4939c6 cmp r14, rax
01332AD0 0f85961d0000 jne 0x133486c
01332AD6 eb62 jmp 0x1332b3a
01332AD8 66418b8f78040000 mov cx, word ptr [r15 + 0x478]
01332AE0 410fb7d5 movzx edx, r13w
01332AE4 89c8 mov eax, ecx
01332AE6 8db180000000 lea esi, [rcx + 0x80]
01332AEC f7d0 not eax
01332AEE 83e07f and eax, 0x7f
01332AF1 6683f801 cmp ax, 1
01332AF5 19c0 sbb eax, eax
01332AF7 81e6807f0000 and esi, 0x7f80
01332AFD 08c8 or al, cl
01332AFF 09d6 or esi, edx
01332B01 0c80 or al, 0x80
01332B03 4388842ff8030000 mov byte ptr [r15 + r13 + 0x3f8], al
01332B0B 89c8 mov eax, ecx
01332B0D 66f0410fb1b778040000 lock cmpxchg word ptr [r15 + 0x478], si
01332B17 6639c1 cmp cx, ax
01332B1A 89c1 mov ecx, eax
01332B1C 75c6 jne 0x1332ae4
01332B1E 4c89f0 mov rax, r14
01332B21 48bf00000000ffffffff movabs rdi, 0xffffffff00000000
01332B2B 4d39e6 cmp r14, r12
01332B2E e952ffffff jmp 0x1332a85
01332B33 89d8 mov eax, ebx
01332B35 e989fdffff jmp 0x13328c3
01332B3A 4b8b3cef mov rdi, qword ptr [r15 + r13*8]
01332B3E be01000000 mov esi, 1
01332B43 31d2 xor edx, edx
01332B45 48ffcf dec rdi
01332B48 e8a34ac307 call 0x8f675f0
01332B4D 438a8c2ff8030000 mov cl, byte ptr [r15 + r13 + 0x3f8]
01332B55 49b80000000001000000 movabs r8, 0x100000000
01332B5F 89ca mov edx, ecx
01332B61 80e27f and dl, 0x7f
01332B64 80fa01 cmp dl, 1
01332B67 7516 jne 0x1332b7f
01332B69 89c8 mov eax, ecx
01332B6B b2ff mov dl, 0xff
01332B6D f0430fb0942ff8030000 lock cmpxchg byte ptr [r15 + r13 + 0x3f8], dl
01332B77 38c1 cmp cl, al
01332B79 89c1 mov ecx, eax
01332B7B 75e2 jne 0x1332b5f
01332B7D eb16 jmp 0x1332b95
01332B7F feca dec dl
01332B81 89c8 mov eax, ecx
01332B83 f0430fb0942ff8030000 lock cmpxchg byte ptr [r15 + r13 + 0x3f8], dl
01332B8D 38c1 cmp cl, al
01332B8F 89c1 mov ecx, eax
01332B91 75cc jne 0x1332b5f
01332B93 eb49 jmp 0x1332bde
01332B95 66418b8f78040000 mov cx, word ptr [r15 + 0x478]
01332B9D 410fb6c4 movzx eax, r12b
01332BA1 0fb7d0 movzx edx, ax
01332BA4 89c8 mov eax, ecx
01332BA6 8db180000000 lea esi, [rcx + 0x80]
01332BAC f7d0 not eax
01332BAE 83e07f and eax, 0x7f
01332BB1 6683f801 cmp ax, 1
01332BB5 19c0 sbb eax, eax
01332BB7 81e6807f0000 and esi, 0x7f80
01332BBD 08c8 or al, cl
01332BBF 09d6 or esi, edx
01332BC1 0c80 or al, 0x80
01332BC3 4388842ff8030000 mov byte ptr [r15 + r13 + 0x3f8], al
01332BCB 89c8 mov eax, ecx
01332BCD 66f0410fb1b778040000 lock cmpxchg word ptr [r15 + 0x478], si
01332BD7 6639c1 cmp cx, ax
01332BDA 89c1 mov ecx, eax
01332BDC 75c6 jne 0x1332ba4
01332BDE 89d8 mov eax, ebx
01332BE0 48bf00000000ffffffff movabs rdi, 0xffffffff00000000
01332BEA e9d4fcffff jmp 0x13328c3
01332BEF 0fb61d02b1080a movzx ebx, byte ptr [rip + 0xa08b102]
01332BF6 85db test ebx, ebx
01332BF8 0f8472010000 je 0x1332d70
01332BFE c5f8288424c0000000 vmovaps xmm0, xmmword ptr [rsp + 0xc0]
01332C07 c4e379218424a000000010 vinsertps xmm0, xmm0, dword ptr [rsp + 0xa0], 0x10
01332C12 c5f8298424c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm0
01332C1B e8b0360000 call 0x13362d0
01332C20 488b05712c090a mov rax, qword ptr [rip + 0xa092c71]
01332C27 c4e279180dd48f9408 vbroadcastss xmm1, dword ptr [rip + 0x8948fd4]
01332C30 c5fa10154c8b9408 vmovss xmm2, dword ptr [rip + 0x8948b4c]
01332C38 c4e1f96ec0 vmovq xmm0, rax
01332C3D c5f85bc0 vcvtdq2ps xmm0, xmm0
01332C41 c4e271988424c0000000 vfmadd132ps xmm0, xmm1, xmmword ptr [rsp + 0xc0]
01332C4B c5f057c9 vxorps xmm1, xmm1, xmm1
01332C4F c5f8c2c901 vcmpltps xmm1, xmm0, xmm1
01332C54 c5f0c6c950 vshufps xmm1, xmm1, xmm1, 0x50
01332C59 c5f950d1 vmovmskpd edx, xmm1
01332C5D c5fa100d9f8f9408 vmovss xmm1, dword ptr [rip + 0x8948f9f]
01332C65 f6c201 test dl, 1
01332C68 7504 jne 0x1332c6e
01332C6A c5f828ca vmovaps xmm1, xmm2
01332C6E c5f258c8 vaddss xmm1, xmm1, xmm0
01332C72 c5fa2cc9 vcvttss2si ecx, xmm1
01332C76 f6c202 test dl, 2
01332C79 7509 jne 0x1332c84
01332C7B c5fa11942400020000 vmovss dword ptr [rsp + 0x200], xmm2
01332C84 c5fa16c0 vmovshdup xmm0, xmm0
01332C88 c5fa58842400020000 vaddss xmm0, xmm0, dword ptr [rsp + 0x200]
01332C91 8d70ff lea esi, [rax - 1]
01332C94 488b3d052c090a mov rdi, qword ptr [rip + 0xa092c05]
01332C9B 4c8b35ee2b090a mov r14, qword ptr [rip + 0xa092bee]
01332CA2 39f1 cmp ecx, esi
01332CA4 0f4cf1 cmovl esi, ecx
01332CA7 48c1e820 shr rax, 0x20
01332CAB 89f1 mov ecx, esi
01332CAD ffc8 dec eax
01332CAF c1f91f sar ecx, 0x1f
01332CB2 4c8b3f mov r15, qword ptr [rdi]
01332CB5 c4e270f2f6 andn esi, ecx, esi
01332CBA c5fa2cd0 vcvttss2si edx, xmm0
01332CBE 39c2 cmp edx, eax
01332CC0 0f4cc2 cmovl eax, edx
01332CC3 4531c0 xor r8d, r8d
01332CC6 89c1 mov ecx, eax
01332CC8 c1f91f sar ecx, 0x1f
01332CCB c4e270f2d0 andn edx, ecx, eax
01332CD0 31c9 xor ecx, ecx
01332CD2 41ff5718 call qword ptr [r15 + 0x18]
01332CD6 410fb70406 movzx eax, word ptr [r14 + rax]
01332CDB c5fa100d69b49408 vmovss xmm1, dword ptr [rip + 0x894b469]
01332CE3 488d3df6af080a lea rdi, [rip + 0xa08aff6]
01332CEA c5d22ac0 vcvtsi2ss xmm0, xmm5, eax
01332CEE c4e279a90dcd969408 vfmadd213ss xmm1, xmm0, dword ptr [rip + 0x89496cd]
01332CF7 c5f8298c24c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm1
01332D00 e83bb4beff call 0xf1e140
01332D05 c4e3790544241001 vpermilpd xmm0, xmmword ptr [rsp + 0x10], 1
01332D0D c578288c24c0000000 vmovaps xmm9, xmmword ptr [rsp + 0xc0]
01332D16 c5fa100dbe759408 vmovss xmm1, dword ptr [rip + 0x89475be]
01332D1E c5fa10155e8a9408 vmovss xmm2, dword ptr [rip + 0x8948a5e]
01332D26 c5fa10254aef5e09 vmovss xmm4, dword ptr [rip + 0x95eef4a]
01332D2E c5da5c1d46ef5e09 vsubss xmm3, xmm4, dword ptr [rip + 0x95eef46]
01332D36 c5b25cc0 vsubss xmm0, xmm9, xmm0
01332D3A c5f25dc8 vminss xmm1, xmm1, xmm0
01332D3E c5fac2056583940801 vcmpltss xmm0, xmm0, dword ptr [rip + 0x8948365]
01332D47 c4e271a9d2 vfmadd213ss xmm2, xmm1, xmm2
01332D4C c5fa100d548c9408 vmovss xmm1, dword ptr [rip + 0x8948c54]
01332D54 c5f855c2 vandnps xmm0, xmm0, xmm2
01332D58 c4e279ab0dd3a79408 vfmsub213ss xmm1, xmm0, dword ptr [rip + 0x894a7d3]
01332D61 c5fa59c0 vmulss xmm0, xmm0, xmm0
01332D65 c5fa59eb vmulss xmm5, xmm0, xmm3
01332D69 c4e271a9ec vfmadd213ss xmm5, xmm1, xmm4
01332D6E eb18 jmp 0x1332d88
01332D70 488d3d69af080a lea rdi, [rip + 0xa08af69]
01332D77 e8c4b3beff call 0xf1e140
01332D7C c57a100d40969408 vmovss xmm9, dword ptr [rip + 0x8949640]
01332D84 c5d057ed vxorps xmm5, xmm5, xmm5
01332D88 c5fa1035f0ee5e09 vmovss xmm6, dword ptr [rip + 0x95eeef0]
01332D90 c57a100544759408 vmovss xmm8, dword ptr [rip + 0x8947544]
01332D98 803d213cd00a01 cmp byte ptr [rip + 0xad03c21], 1
01332D9F 448b350a7e3c0c mov r14d, dword ptr [rip + 0xc3c7e0a]
01332DA6 448b3d077e3c0c mov r15d, dword ptr [rip + 0xc3c7e07]
01332DAD 49ba0000000000010000 movabs r10, 0x10000000000
01332DB7 49bb1000000010000000 movabs r11, 0x1000000010
01332DC1 0f851f020000 jne 0x1332fe6
01332DC7 48833da93bd00a00 cmp qword ptr [rip + 0xad03ba9], 0
01332DCF 0f8411020000 je 0x1332fe6
01332DD5 48833de36e0b0900 cmp qword ptr [rip + 0x90b6ee3], 0
01332DDD c5f829b424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm6
01332DE6 c5f8296c2410 vmovaps xmmword ptr [rsp + 0x10], xmm5
01332DEC c578298c24c0000000 vmovaps xmmword ptr [rsp + 0xc0], xmm9
01332DF5 0f84bc180000 je 0x13346b7
01332DFB e800d2ccfe call 0
01332E00 64488b042500000000 mov rax, qword ptr fs:[0]
01332E09 49ba0000000000010000 movabs r10, 0x10000000000
01332E13 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01332E1B 7423 je 0x1332e40
01332E1D e8ded1ccfe call 0
01332E22 64488b042500000000 mov rax, qword ptr fs:[0]
01332E2B 49ba0000000000010000 movabs r10, 0x10000000000
01332E35 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01332E3C 4c095020 or qword ptr [rax + 0x20], r10
01332E40 48833d206f0b0900 cmp qword ptr [rip + 0x90b6f20], 0
01332E48 0f8487180000 je 0x13346d5
01332E4E e8add1ccfe call 0
01332E53 64488b042500000000 mov rax, qword ptr fs:[0]
01332E5C 49ba0000000000010000 movabs r10, 0x10000000000
01332E66 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01332E6E 7423 je 0x1332e93
01332E70 e88bd1ccfe call 0
01332E75 64488b042500000000 mov rax, qword ptr fs:[0]
01332E7E 49ba0000000000010000 movabs r10, 0x10000000000
01332E88 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01332E8F 4c095020 or qword ptr [rax + 0x20], r10
01332E93 48833d356e0b0900 cmp qword ptr [rip + 0x90b6e35], 0
01332E9B 740f je 0x1332eac
01332E9D e85ed1ccfe call 0
01332EA2 49ba0000000000010000 movabs r10, 0x10000000000
01332EAC 64488b042500000000 mov rax, qword ptr fs:[0]
01332EB5 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01332EBC 4883f801 cmp rax, 1
01332EC0 0f85bf000000 jne 0x1332f85
01332EC6 48833d0a6e0b0900 cmp qword ptr [rip + 0x90b6e0a], 0
01332ECE 0f842d180000 je 0x1334701
01332ED4 e827d1ccfe call 0
01332ED9 64488b042500000000 mov rax, qword ptr fs:[0]
01332EE2 48833de66d0b0900 cmp qword ptr [rip + 0x90b6de6], 0
01332EEA 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
01332EF2 0f84aa180000 je 0x13347a2
01332EF8 e803d1ccfe call 0
01332EFD 644c8b2c2500000000 mov r13, qword ptr fs:[0]
01332F06 488d0df33ad00a lea rcx, [rip + 0xad03af3]
01332F0D 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
01332F15 4101c4 add r12d, eax
01332F18 42800ca110 or byte ptr [rcx + r12*4], 0x10
01332F1D e8ded0ccfe call 0
01332F22 450fb6a5bcfeffff movzx r12d, byte ptr [r13 - 0x144]
01332F2A e8d1d0ccfe call 0
01332F2F 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
01332F37 488d0dc23ad00a lea rcx, [rip + 0xad03ac2]
01332F3E 4401e0 add eax, r12d
01332F41 804c811410 or byte ptr [rcx + rax*4 + 0x14], 0x10
01332F46 e8b5d0ccfe call 0
01332F4B 450fb6a5bcfeffff movzx r12d, byte ptr [r13 - 0x144]
01332F53 e8a8d0ccfe call 0
01332F58 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
01332F60 488d0d993ad00a lea rcx, [rip + 0xad03a99]
01332F67 4401e0 add eax, r12d
01332F6A 804c812810 or byte ptr [rcx + rax*4 + 0x28], 0x10
01332F6F 49ba0000000000010000 movabs r10, 0x10000000000
01332F79 49bb1000000010000000 movabs r11, 0x1000000010
01332F83 eb41 jmp 0x1332fc6
01332F85 c4e27d1805ee8c9408 vbroadcastss ymm0, dword ptr [rip + 0x8948cee]
01332F8E c5fc560d6a3ad00a vorps ymm1, ymm0, ymmword ptr [rip + 0xad03a6a]
01332F96 49bb1000000010000000 movabs r11, 0x1000000010
01332FA0 c5fc110d583ad00a vmovups ymmword ptr [rip + 0xad03a58], ymm1
01332FA8 c5f85605703ad00a vorps xmm0, xmm0, xmmword ptr [rip + 0xad03a70]
01332FB0 c5f81105683ad00a vmovups xmmword ptr [rip + 0xad03a68], xmm0
01332FB8 4c091d713ad00a or qword ptr [rip + 0xad03a71], r11
01332FBF 800d723ad00a10 or byte ptr [rip + 0xad03a72], 0x10
01332FC6 c57a10050e739408 vmovss xmm8, dword ptr [rip + 0x894730e]
01332FCE c578288c24c0000000 vmovaps xmm9, xmmword ptr [rsp + 0xc0]
01332FD7 c5f8286c2410 vmovaps xmm5, xmmword ptr [rsp + 0x10]
01332FDD c5f828b424a0000000 vmovaps xmm6, xmmword ptr [rsp + 0xa0]
01332FE6 c5fa10542450 vmovss xmm2, dword ptr [rsp + 0x50]
01332FEC c5ea5815e8729408 vaddss xmm2, xmm2, dword ptr [rip + 0x89472e8]
01332FF4 c5fa101d38859408 vmovss xmm3, dword ptr [rip + 0x8948538]
01332FFC c462791815cbab9408 vbroadcastss xmm10, dword ptr [rip + 0x894abcb]
01333005 c4e279183dce729408 vbroadcastss xmm7, dword ptr [rip + 0x89472ce]
0133300E c5d857e4 vxorps xmm4, xmm4, xmm4
01333012 488b055f39d00a mov rax, qword ptr [rip + 0xad0395f]
01333019 c4c1222ac7 vcvtsi2ss xmm0, xmm11, r15d
0133301E c4c1222ace vcvtsi2ss xmm1, xmm11, r14d
01333023 c5e25dda vminss xmm3, xmm3, xmm2
01333027 c5eac2d401 vcmpltss xmm2, xmm2, xmm4
0133302C c5e855d3 vandnps xmm2, xmm2, xmm3
01333030 c4e35121de10 vinsertps xmm3, xmm5, xmm6, 0x10
01333036 c5fa106c2460 vmovss xmm5, dword ptr [rsp + 0x60]
0133303C c5d2586c2420 vaddss xmm5, xmm5, dword ptr [rsp + 0x20]
01333042 c5fa1035869b9408 vmovss xmm6, dword ptr [rip + 0x8949b86]
0133304A c4c1605fda vmaxps xmm3, xmm3, xmm10
0133304F c5c05edb vdivps xmm3, xmm7, xmm3
01333053 c5ca5df5 vminss xmm6, xmm6, xmm5
01333057 c5f81398b0070000 vmovlps qword ptr [rax + 0x7b0], xmm3
0133305F c5fa1188b8070000 vmovss dword ptr [rax + 0x7b8], xmm1
01333067 c4e279180d287e9408 vbroadcastss xmm1, dword ptr [rip + 0x8947e28]
01333070 c5fa1180bc070000 vmovss dword ptr [rax + 0x7bc], xmm0
01333078 c4e3290cc501 vblendps xmm0, xmm10, xmm5, 1
0133307E 8998c0070000 mov dword ptr [rax + 0x7c0], ebx
01333084 c5f828df vmovaps xmm3, xmm7
01333088 bbffffffff mov ebx, 0xffffffff
0133308D c4e37121ca10 vinsertps xmm1, xmm1, xmm2, 0x10
01333093 c4e3290cd601 vblendps xmm2, xmm10, xmm6, 1
01333099 c5f8c2c101 vcmpltps xmm0, xmm0, xmm1
0133309E c4e3694ac100 vblendvps xmm0, xmm2, xmm1, xmm0
013330A4 c5b058c8 vaddps xmm1, xmm9, xmm0
013330A8 c5c05ec0 vdivps xmm0, xmm7, xmm0
013330AC c4e3710cc002 vblendps xmm0, xmm1, xmm0, 2
013330B2 c5f81380c4070000 vmovlps qword ptr [rax + 0x7c4], xmm0
013330BA 488b0def8b9a0c mov rcx, qword ptr [rip + 0xc9a8bef]
013330C1 4885c9 test rcx, rcx
013330C4 740f je 0x13330d5
013330C6 488b4928 mov rcx, qword ptr [rcx + 0x28]
013330CA 4885c9 test rcx, rcx
013330CD 7406 je 0x13330d5
013330CF 8b99c0000000 mov ebx, dword ptr [rcx + 0xc0]
013330D5 803de438d00a01 cmp byte ptr [rip + 0xad038e4], 1
013330DC 0f85b2000000 jne 0x1333194
013330E2 4885c0 test rax, rax
013330E5 0f84a9000000 je 0x1333194
013330EB 48833dcd6b0b0900 cmp qword ptr [rip + 0x90b6bcd], 0
013330F3 0f8586190000 jne 0x1334a7f
013330F9 64488b042500000000 mov rax, qword ptr fs:[0]
01333102 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01333109 4885c0 test rax, rax
0133310C 7404 je 0x1333112
0133310E 4c095020 or qword ptr [rax + 0x20], r10
01333112 48833d4e6c0b0900 cmp qword ptr [rip + 0x90b6c4e], 0
0133311A 0f85df190000 jne 0x1334aff
01333120 64488b042500000000 mov rax, qword ptr fs:[0]
01333129 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01333130 4885c0 test rax, rax
01333133 0f85411a0000 jne 0x1334b7a
01333139 48833d8f6b0b0900 cmp qword ptr [rip + 0x90b6b8f], 0
01333141 0f853c1a0000 jne 0x1334b83
01333147 64488b042500000000 mov rax, qword ptr fs:[0]
01333150 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01333157 0f84551a0000 je 0x1334bb2
0133315D c4e27d1805168b9408 vbroadcastss ymm0, dword ptr [rip + 0x8948b16]
01333166 c5fc560d9238d00a vorps ymm1, ymm0, ymmword ptr [rip + 0xad03892]
0133316E c5fc110d8a38d00a vmovups ymmword ptr [rip + 0xad0388a], ymm1
01333176 c5f85605a238d00a vorps xmm0, xmm0, xmmword ptr [rip + 0xad038a2]
0133317E c5f811059a38d00a vmovups xmmword ptr [rip + 0xad0389a], xmm0
01333186 4c091da338d00a or qword ptr [rip + 0xad038a3], r11
0133318D 800da438d00a10 or byte ptr [rip + 0xad038a4], 0x10
01333194 488b05dd37d00a mov rax, qword ptr [rip + 0xad037dd]
0133319B 899814070000 mov dword ptr [rax + 0x714], ebx
013331A1 c5f96e05077a3c0c vmovd xmm0, dword ptr [rip + 0xc3c7a07]
013331A9 803d1038d00a01 cmp byte ptr [rip + 0xad03810], 1
013331B0 c4e3792205fa793c0c01 vpinsrd xmm0, xmm0, dword ptr [rip + 0xc3c79fa], 1
013331BA c5f85bd0 vcvtdq2ps xmm2, xmm0
013331BE c5e05ee2 vdivps xmm4, xmm3, xmm2
013331C2 0f85b2000000 jne 0x133327a
013331C8 4885c0 test rax, rax
013331CB 0f84a9000000 je 0x133327a
013331D1 48833de76a0b0900 cmp qword ptr [rip + 0x90b6ae7], 0
013331D9 0f85db1a0000 jne 0x1334cba
013331DF 64488b042500000000 mov rax, qword ptr fs:[0]
013331E8 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013331EF 4885c0 test rax, rax
013331F2 7404 je 0x13331f8
013331F4 4c095020 or qword ptr [rax + 0x20], r10
013331F8 48833d686b0b0900 cmp qword ptr [rip + 0x90b6b68], 0
01333200 0f85581b0000 jne 0x1334d5e
01333206 64488b042500000000 mov rax, qword ptr fs:[0]
0133320F 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01333216 4885c0 test rax, rax
01333219 0f85de1b0000 jne 0x1334dfd
0133321F 48833da96a0b0900 cmp qword ptr [rip + 0x90b6aa9], 0
01333227 0f85d91b0000 jne 0x1334e06
0133322D 64488b042500000000 mov rax, qword ptr fs:[0]
01333236 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0133323D 0f840a1c0000 je 0x1334e4d
01333243 c4e27d1805308a9408 vbroadcastss ymm0, dword ptr [rip + 0x8948a30]
0133324C c5fc560dac37d00a vorps ymm1, ymm0, ymmword ptr [rip + 0xad037ac]
01333254 c5fc110da437d00a vmovups ymmword ptr [rip + 0xad037a4], ymm1
0133325C c5f85605bc37d00a vorps xmm0, xmm0, xmmword ptr [rip + 0xad037bc]
01333264 c5f81105b437d00a vmovups xmmword ptr [rip + 0xad037b4], xmm0
0133326C 4c091dbd37d00a or qword ptr [rip + 0xad037bd], r11
01333273 800dbe37d00a10 or byte ptr [rip + 0xad037be], 0x10
0133327A 488b05f736d00a mov rax, qword ptr [rip + 0xad036f7]
01333281 c5e816c4 vmovlhps xmm0, xmm2, xmm4
01333285 c5f81180cc070000 vmovups xmmword ptr [rax + 0x7cc], xmm0
0133328D c5f96e05cbc03c0c vmovd xmm0, dword ptr [rip + 0xc3cc0cb]
01333295 c4e3792205c5c03c0c01 vpinsrd xmm0, xmm0, dword ptr [rip + 0xc3cc0c5], 1
0133329F c5f85bd0 vcvtdq2ps xmm2, xmm0
013332A3 c5e05ee2 vdivps xmm4, xmm3, xmm2
013332A7 4885c0 test rax, rax
013332AA 0f84b6000000 je 0x1333366
013332B0 f6050937d00a01 test byte ptr [rip + 0xad03709], 1
013332B7 0f84a9000000 je 0x1333366
013332BD 48833dfb690b0900 cmp qword ptr [rip + 0x90b69fb], 0
013332C5 0f85a21c0000 jne 0x1334f6d
013332CB 64488b042500000000 mov rax, qword ptr fs:[0]
013332D4 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013332DB 4885c0 test rax, rax
013332DE 7404 je 0x13332e4
013332E0 4c095020 or qword ptr [rax + 0x20], r10
013332E4 48833d7c6a0b0900 cmp qword ptr [rip + 0x90b6a7c], 0
013332EC 0f851f1d0000 jne 0x1335011
013332F2 64488b042500000000 mov rax, qword ptr fs:[0]
013332FB 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01333302 4885c0 test rax, rax
01333305 0f85a51d0000 jne 0x13350b0
0133330B 48833dbd690b0900 cmp qword ptr [rip + 0x90b69bd], 0
01333313 0f85a01d0000 jne 0x13350b9
01333319 64488b042500000000 mov rax, qword ptr fs:[0]
01333322 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01333329 0f84d11d0000 je 0x1335100
0133332F c4e27d180544899408 vbroadcastss ymm0, dword ptr [rip + 0x8948944]
01333338 c5fc560dc036d00a vorps ymm1, ymm0, ymmword ptr [rip + 0xad036c0]
01333340 c5fc110db836d00a vmovups ymmword ptr [rip + 0xad036b8], ymm1
01333348 c5f85605d036d00a vorps xmm0, xmm0, xmmword ptr [rip + 0xad036d0]
01333350 c5f81105c836d00a vmovups xmmword ptr [rip + 0xad036c8], xmm0
01333358 4c091dd136d00a or qword ptr [rip + 0xad036d1], r11
0133335F 800dd236d00a10 or byte ptr [rip + 0xad036d2], 0x10
01333366 488b050b36d00a mov rax, qword ptr [rip + 0xad0360b]
0133336D c5e816c4 vmovlhps xmm0, xmm2, xmm4
01333371 c5f81180dc070000 vmovups xmmword ptr [rax + 0x7dc], xmm0
01333379 8b1d99f9d00a mov ebx, dword ptr [rip + 0xad0f999]
0133337F 448b35ca14a40b mov r14d, dword ptr [rip + 0xba414ca]
01333386 4885c0 test rax, rax
01333389 0f84b6000000 je 0x1333445
0133338F f6052a36d00a01 test byte ptr [rip + 0xad0362a], 1
01333396 0f84a9000000 je 0x1333445
0133339C 48833d1c690b0900 cmp qword ptr [rip + 0x90b691c], 0
013333A4 0f85761e0000 jne 0x1335220
013333AA 64488b042500000000 mov rax, qword ptr fs:[0]
013333B3 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013333BA 4885c0 test rax, rax
013333BD 7404 je 0x13333c3
013333BF 4c095020 or qword ptr [rax + 0x20], r10
013333C3 48833d9d690b0900 cmp qword ptr [rip + 0x90b699d], 0
013333CB 0f85cf1e0000 jne 0x13352a0
013333D1 64488b042500000000 mov rax, qword ptr fs:[0]
013333DA 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013333E1 4885c0 test rax, rax
013333E4 0f85311f0000 jne 0x133531b
013333EA 48833dde680b0900 cmp qword ptr [rip + 0x90b68de], 0
013333F2 0f852c1f0000 jne 0x1335324
013333F8 64488b042500000000 mov rax, qword ptr fs:[0]
01333401 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01333408 0f84451f0000 je 0x1335353
0133340E c4e27d180565889408 vbroadcastss ymm0, dword ptr [rip + 0x8948865]
01333417 c5fc560de135d00a vorps ymm1, ymm0, ymmword ptr [rip + 0xad035e1]
0133341F c5fc110dd935d00a vmovups ymmword ptr [rip + 0xad035d9], ymm1
01333427 c5f85605f135d00a vorps xmm0, xmm0, xmmword ptr [rip + 0xad035f1]
0133342F c5f81105e935d00a vmovups xmmword ptr [rip + 0xad035e9], xmm0
01333437 4c091df235d00a or qword ptr [rip + 0xad035f2], r11
0133343E 800df335d00a10 or byte ptr [rip + 0xad035f3], 0x10
01333445 c5f96ec3 vmovd xmm0, ebx
01333449 488b052835d00a mov rax, qword ptr [rip + 0xad03528]
01333450 488d15f94e990c lea rdx, [rip + 0xc994ef9]
01333457 c4c37922c601 vpinsrd xmm0, xmm0, r14d, 1
0133345D c5f85bc0 vcvtdq2ps xmm0, xmm0
01333461 c5e05ec8 vdivps xmm1, xmm3, xmm0
01333465 c5fa101da3709408 vmovss xmm3, dword ptr [rip + 0x89470a3]
0133346D c5f816c1 vmovlhps xmm0, xmm0, xmm1
01333471 c5f81180ec070000 vmovups xmmword ptr [rax + 0x7ec], xmm0
01333479 c5fa10052f9e5e09 vmovss xmm0, dword ptr [rip + 0x95e9e2f]
01333481 c5fa100d239e5e09 vmovss xmm1, dword ptr [rip + 0x95e9e23]
01333489 48630d5c3b380d movsxd rcx, dword ptr [rip + 0xd383b5c]
01333490 c5fa10253006be0a vmovss xmm4, dword ptr [rip + 0xabe0630]
01333498 4869c930070000 imul rcx, rcx, 0x730
0133349F c5fa5cc1 vsubss xmm0, xmm0, xmm1
013334A3 c5fa10941114020000 vmovss xmm2, dword ptr [rcx + rdx + 0x214]
013334AC c4e269a91dcf829408 vfmadd213ss xmm3, xmm2, dword ptr [rip + 0x89482cf]
013334B5 c5f0570c24 vxorps xmm1, xmm1, xmmword ptr [rsp]
013334BA c5ba5fc0 vmaxss xmm0, xmm8, xmm0
013334BE c5ba5ec0 vdivss xmm0, xmm8, xmm0
013334C2 c4e3610ad30b vroundss xmm2, xmm3, xmm3, 0xb
013334C8 c5fa101d149e5e09 vmovss xmm3, dword ptr [rip + 0x95e9e14]
013334D0 c55a5ccb vsubss xmm9, xmm4, xmm3
013334D4 c5d857e4 vxorps xmm4, xmm4, xmm4
013334D8 c5782ecc vucomiss xmm9, xmm4
013334DC 7502 jne 0x13334e0
013334DE 7b0d jnp 0x13334ed
013334E0 c5fa1025f46d9408 vmovss xmm4, dword ptr [rip + 0x8946df4]
013334E8 c4415a5ec9 vdivss xmm9, xmm4, xmm9
013334ED c5e0572424 vxorps xmm4, xmm3, xmmword ptr [rsp]
013334F2 c5fa101d069e5e09 vmovss xmm3, dword ptr [rip + 0x95e9e06]
013334FA c4e361211d009e5e0910 vinsertps xmm3, xmm3, dword ptr [rip + 0x95e9e00], 0x10
01333504 488d15454e990c lea rdx, [rip + 0xc994e45]
0133350B c5fa59e9 vmulss xmm5, xmm0, xmm1
0133350F c5fa103db905be0a vmovss xmm7, dword ptr [rip + 0xabe05b9]
01333517 c5fa1035959d5e09 vmovss xmm6, dword ptr [rip + 0x95e9d95]
0133351F c4e361211da305be0a20 vinsertps xmm3, xmm3, dword ptr [rip + 0xabe05a3], 0x20
01333529 c5ea598c1194000000 vmulss xmm1, xmm2, dword ptr [rcx + rdx + 0x94]
01333532 c5fa1015c29d5e09 vmovss xmm2, dword ptr [rip + 0x95e9dc2]
0133353A c4436121d030 vinsertps xmm10, xmm3, xmm8, 0x30
01333540 c5fa101dc49d5e09 vmovss xmm3, dword ptr [rip + 0x95e9dc4]
01333548 c5f82efb vucomiss xmm7, xmm3
0133354C 7502 jne 0x1333550
0133354E 7b16 jnp 0x1333566
01333550 c57a1005846d9408 vmovss xmm8, dword ptr [rip + 0x8946d84]
01333558 c5c25cfb vsubss xmm7, xmm7, xmm3
0133355C c53a5ec7 vdivss xmm8, xmm8, xmm7
01333560 c4432921d030 vinsertps xmm10, xmm10, xmm8, 0x30
01333566 c4e37921fd10 vinsertps xmm7, xmm0, xmm5, 0x10
0133356C c5fa10056c9d5e09 vmovss xmm0, dword ptr [rip + 0x95e9d6c]
01333574 c54a5ed9 vdivss xmm11, xmm6, xmm1
01333578 c5ea5ed1 vdivss xmm2, xmm2, xmm1
0133357C c5fa100d649d5e09 vmovss xmm1, dword ptr [rip + 0x95e9d64]
01333584 c57a10252c9d5e09 vmovss xmm12, dword ptr [rip + 0x95e9d2c]
0133358C c57a102d309d5e09 vmovss xmm13, dword ptr [rip + 0x95e9d30]
01333594 c5fa102d2c9d5e09 vmovss xmm5, dword ptr [rip + 0x95e9d2c]
0133359C c5fa1035289d5e09 vmovss xmm6, dword ptr [rip + 0x95e9d28]
013335A4 c57a10352c9d5e09 vmovss xmm14, dword ptr [rip + 0x95e9d2c]
013335AC c57a103d289d5e09 vmovss xmm15, dword ptr [rip + 0x95e9d28]
013335B4 803d0534d00a01 cmp byte ptr [rip + 0xad03405], 1
013335BB 448b35fa9c5e09 mov r14d, dword ptr [rip + 0x95e9cfa]
013335C2 448b3df79c5e09 mov r15d, dword ptr [rip + 0x95e9cf7]
013335C9 448b25009d5e09 mov r12d, dword ptr [rip + 0x95e9d00]
013335D0 448b2dfd9c5e09 mov r13d, dword ptr [rip + 0x95e9cfd]
013335D7 c5b259e4 vmulss xmm4, xmm9, xmm4
013335DB c5fa11442410 vmovss dword ptr [rsp + 0x10], xmm0
013335E1 c5fa1005db04be0a vmovss xmm0, dword ptr [rip + 0xabe04db]
013335E9 c5fa11442420 vmovss dword ptr [rsp + 0x20], xmm0
013335EF c5fa1005f59c5e09 vmovss xmm0, dword ptr [rip + 0x95e9cf5]
013335F7 c5fa11442460 vmovss dword ptr [rsp + 0x60], xmm0
013335FD c5e0570424 vxorps xmm0, xmm3, xmmword ptr [rsp]
01333602 c5fa110c24 vmovss dword ptr [rsp], xmm1
01333607 c5fa100de19c5e09 vmovss xmm1, dword ptr [rip + 0x95e9ce1]
0133360F c5fa114c2450 vmovss dword ptr [rsp + 0x50], xmm1
01333615 c5ba59d8 vmulss xmm3, xmm8, xmm0
01333619 c57a1005e79c5e09 vmovss xmm8, dword ptr [rip + 0x95e9ce7]
01333621 0f85b2000000 jne 0x13336d9
01333627 4885c0 test rax, rax
0133362A 0f84a9000000 je 0x13336d9
01333630 48833d88660b0900 cmp qword ptr [rip + 0x90b6688], 0
01333638 0f851d1e0000 jne 0x133545b
0133363E 64488b042500000000 mov rax, qword ptr fs:[0]
01333647 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0133364E 4885c0 test rax, rax
01333651 7404 je 0x1333657
01333653 4c095020 or qword ptr [rax + 0x20], r10
01333657 48833d09670b0900 cmp qword ptr [rip + 0x90b6709], 0
0133365F 0f85ce1f0000 jne 0x1335633
01333665 64488b042500000000 mov rax, qword ptr fs:[0]
0133366E 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01333675 4885c0 test rax, rax
01333678 0f8588210000 jne 0x1335806
0133367E 48833d4a660b0900 cmp qword ptr [rip + 0x90b664a], 0
01333686 0f8583210000 jne 0x133580f
0133368C 64488b042500000000 mov rax, qword ptr fs:[0]
01333695 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
0133369C 0f8487220000 je 0x1335929
013336A2 c4e27d1805d1859408 vbroadcastss ymm0, dword ptr [rip + 0x89485d1]
013336AB c5fc560d4d33d00a vorps ymm1, ymm0, ymmword ptr [rip + 0xad0334d]
013336B3 c5fc110d4533d00a vmovups ymmword ptr [rip + 0xad03345], ymm1
013336BB c5f856055d33d00a vorps xmm0, xmm0, xmmword ptr [rip + 0xad0335d]
013336C3 c5f811055533d00a vmovups xmmword ptr [rip + 0xad03355], xmm0
013336CB 4c091d5e33d00a or qword ptr [rip + 0xad0335e], r11
013336D2 800d5f33d00a10 or byte ptr [rip + 0xad0335f], 0x10
013336D9 c5fa10442410 vmovss xmm0, dword ptr [rsp + 0x10]
013336DF 488b1d9232d00a mov rbx, qword ptr [rip + 0xad03292]
013336E6 c5f813bb3c070000 vmovlps qword ptr [rbx + 0x73c], xmm7
013336EE c57a119b44070000 vmovss dword ptr [rbx + 0x744], xmm11
013336F6 c57a11a348070000 vmovss dword ptr [rbx + 0x748], xmm12
013336FE 4489b34c070000 mov dword ptr [rbx + 0x74c], r14d
01333705 4489bb50070000 mov dword ptr [rbx + 0x750], r15d
0133370C c57a11ab54070000 vmovss dword ptr [rbx + 0x754], xmm13
01333714 4489a358070000 mov dword ptr [rbx + 0x758], r12d
0133371B 4489ab5c070000 mov dword ptr [rbx + 0x75c], r13d
01333722 c5fa11ab60070000 vmovss dword ptr [rbx + 0x760], xmm5
0133372A c5fa11b364070000 vmovss dword ptr [rbx + 0x764], xmm6
01333732 c57a11b368070000 vmovss dword ptr [rbx + 0x768], xmm14
0133373A c57a11bb6c070000 vmovss dword ptr [rbx + 0x76c], xmm15
01333742 c5fa118370070000 vmovss dword ptr [rbx + 0x770], xmm0
0133374A c5fa10442420 vmovss xmm0, dword ptr [rsp + 0x20]
01333750 c5fa118374070000 vmovss dword ptr [rbx + 0x774], xmm0
01333758 c5fa100424 vmovss xmm0, dword ptr [rsp]
0133375D c57a118b78070000 vmovss dword ptr [rbx + 0x778], xmm9
01333765 c5fa11a37c070000 vmovss dword ptr [rbx + 0x77c], xmm4
0133376D c5fa118380070000 vmovss dword ptr [rbx + 0x780], xmm0
01333775 c5fa10442460 vmovss xmm0, dword ptr [rsp + 0x60]
0133377B c5fa118384070000 vmovss dword ptr [rbx + 0x784], xmm0
01333783 c5fa10442450 vmovss xmm0, dword ptr [rsp + 0x50]
01333789 c5fa118388070000 vmovss dword ptr [rbx + 0x788], xmm0
01333791 c5fa1005436b9408 vmovss xmm0, dword ptr [rip + 0x8946b43]
01333799 48c7838c07000000000000 mov qword ptr [rbx + 0x78c], 0
013337A4 c5fa119394070000 vmovss dword ptr [rbx + 0x794], xmm2
013337AC c578119398070000 vmovups xmmword ptr [rbx + 0x798], xmm10
013337B4 c5fa119ba8070000 vmovss dword ptr [rbx + 0x7a8], xmm3
013337BC c57a1183ac070000 vmovss dword ptr [rbx + 0x7ac], xmm8
013337C4 8b0d963b4f0c mov ecx, dword ptr [rip + 0xc4f3b96]
013337CA 85c9 test ecx, ecx
013337CC 747d je 0x133384b
013337CE c5fa1025569b5e09 vmovss xmm4, dword ptr [rip + 0x95e9b56]
013337D6 c5fa102d529b5e09 vmovss xmm5, dword ptr [rip + 0x95e9b52]
013337DE c4e279780de77f9e08 vpbroadcastb xmm1, byte ptr [rip + 0x89e7fe7]
013337E7 488b057a3b4f0c mov rax, qword ptr [rip + 0xc4f3b7a]
013337EE ffc9 dec ecx
013337F0 ba81c73701 mov edx, 0x137c781
013337F5 21ca and edx, ecx
013337F7 4869f210010000 imul rsi, rdx, 0x110
013337FE c5fa6f1430 vmovdqu xmm2, xmmword ptr [rax + rsi]
01333803 c5e974d9 vpcmpeqb xmm3, xmm2, xmm1
01333807 c5f9d7fb vpmovmskb edi, xmm3
0133380B 85ff test edi, edi
0133380D 742b je 0x133383a
0133380F 4801c6 add rsi, rax
01333812 0fb7ff movzx edi, di
01333815 4883c610 add rsi, 0x10
01333819 f3440fbcc7 tzcnt r8d, edi
0133381E 4589c1 mov r9d, r8d
01333821 41c1e104 shl r9d, 4
01333825 42813c0ebcc0e39b cmp dword ptr [rsi + r9], 0x9be3c0bc
0133382D 0f84600d0000 je 0x1334593
01333833 c4e240f3cf blsr edi, edi
01333838 75df jne 0x1333819
0133383A c4e26908d2 vpsignb xmm2, xmm2, xmm2
0133383F c5f9d7f2 vpmovmskb esi, xmm2
01333843 85f6 test esi, esi
01333845 0f8402110000 je 0x133494d
0133384B c5fa5925e99a5e09 vmulss xmm4, xmm0, dword ptr [rip + 0x95e9ae9]
01333853 c5fa592de59a5e09 vmulss xmm5, xmm0, dword ptr [rip + 0x95e9ae5]
0133385B c5fa1015d19a5e09 vmovss xmm2, dword ptr [rip + 0x95e9ad1]
01333863 c5fa101dcd9a5e09 vmovss xmm3, dword ptr [rip + 0x95e9acd]
0133386B c5fa1035d19a5e09 vmovss xmm6, dword ptr [rip + 0x95e9ad1]
01333873 c5fa103dcd9a5e09 vmovss xmm7, dword ptr [rip + 0x95e9acd]
0133387B 803d3e31d00a01 cmp byte ptr [rip + 0xad0313e], 1
01333882 0f85b2000000 jne 0x133393a
01333888 4885db test rbx, rbx
0133388B 0f84a9000000 je 0x133393a
01333891 48833d27640b0900 cmp qword ptr [rip + 0x90b6427], 0
01333899 0f8582220000 jne 0x1335b21
0133389F 64488b042500000000 mov rax, qword ptr fs:[0]
013338A8 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013338AF 4885c0 test rax, rax
013338B2 7404 je 0x13338b8
013338B4 4c095020 or qword ptr [rax + 0x20], r10
013338B8 48833da8640b0900 cmp qword ptr [rip + 0x90b64a8], 0
013338C0 0f852b230000 jne 0x1335bf1
013338C6 64488b042500000000 mov rax, qword ptr fs:[0]
013338CF 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013338D6 4885c0 test rax, rax
013338D9 0f85dd230000 jne 0x1335cbc
013338DF 48833de9630b0900 cmp qword ptr [rip + 0x90b63e9], 0
013338E7 0f85d8230000 jne 0x1335cc5
013338ED 64488b042500000000 mov rax, qword ptr fs:[0]
013338F6 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
013338FD 0f842c240000 je 0x1335d2f
01333903 c4e27d180570839408 vbroadcastss ymm0, dword ptr [rip + 0x8948370]
0133390C c5fc560dec30d00a vorps ymm1, ymm0, ymmword ptr [rip + 0xad030ec]
01333914 c5fc110de430d00a vmovups ymmword ptr [rip + 0xad030e4], ymm1
0133391C c5f85605fc30d00a vorps xmm0, xmm0, xmmword ptr [rip + 0xad030fc]
01333924 c5f81105f430d00a vmovups xmmword ptr [rip + 0xad030f4], xmm0
0133392C 4c091dfd30d00a or qword ptr [rip + 0xad030fd], r11
01333933 800dfe30d00a10 or byte ptr [rip + 0xad030fe], 0x10
0133393A 488b053730d00a mov rax, qword ptr [rip + 0xad03037]
01333941 c5fa119030010000 vmovss dword ptr [rax + 0x130], xmm2
01333949 c5fa119834010000 vmovss dword ptr [rax + 0x134], xmm3
01333951 c5fa11a038010000 vmovss dword ptr [rax + 0x138], xmm4
01333959 c5fa11a83c010000 vmovss dword ptr [rax + 0x13c], xmm5
01333961 c5fa11b040010000 vmovss dword ptr [rax + 0x140], xmm6
01333969 c5fa11b844010000 vmovss dword ptr [rax + 0x144], xmm7
01333971 c5fa1015c7869408 vmovss xmm2, dword ptr [rip + 0x89486c7]
01333979 488b0db03ee30a mov rcx, qword ptr [rip + 0xae33eb0]
01333980 4883b94003000000 cmp qword ptr [rcx + 0x340], 0
01333988 7410 je 0x133399a
0133398A f6410c01 test byte ptr [rcx + 0xc], 1
0133398E 740a je 0x133399a
01333990 f6410e01 test byte ptr [rcx + 0xe], 1
01333994 0f8519290000 jne 0x13362b3
0133399A 803d1f30d00a01 cmp byte ptr [rip + 0xad0301f], 1
013339A1 0f85b2000000 jne 0x1333a59
013339A7 4885c0 test rax, rax
013339AA 0f84a9000000 je 0x1333a59
013339B0 48833d08630b0900 cmp qword ptr [rip + 0x90b6308], 0
013339B8 0f85b4240000 jne 0x1335e72
013339BE 64488b042500000000 mov rax, qword ptr fs:[0]
013339C7 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013339CE 4885c0 test rax, rax
013339D1 7404 je 0x13339d7
013339D3 4c095020 or qword ptr [rax + 0x20], r10
013339D7 48833d89630b0900 cmp qword ptr [rip + 0x90b6389], 0
013339DF 0f85fa240000 jne 0x1335edf
013339E5 64488b042500000000 mov rax, qword ptr fs:[0]
013339EE 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013339F5 4885c0 test rax, rax
013339F8 0f853f250000 jne 0x1335f3d
013339FE 48833dca620b0900 cmp qword ptr [rip + 0x90b62ca], 0
01333A06 0f853a250000 jne 0x1335f46
01333A0C 64488b042500000000 mov rax, qword ptr fs:[0]
01333A15 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01333A1C 0f8442250000 je 0x1335f64
01333A22 c4e27d180551829408 vbroadcastss ymm0, dword ptr [rip + 0x8948251]
01333A2B c5fc560dcd2fd00a vorps ymm1, ymm0, ymmword ptr [rip + 0xad02fcd]
01333A33 c5fc110dc52fd00a vmovups ymmword ptr [rip + 0xad02fc5], ymm1
01333A3B c5f85605dd2fd00a vorps xmm0, xmm0, xmmword ptr [rip + 0xad02fdd]
01333A43 c5f81105d52fd00a vmovups xmmword ptr [rip + 0xad02fd5], xmm0
01333A4B 4c091dde2fd00a or qword ptr [rip + 0xad02fde], r11
01333A52 800ddf2fd00a10 or byte ptr [rip + 0xad02fdf], 0x10
01333A59 48833d5f620b0900 cmp qword ptr [rip + 0x90b625f], 0
01333A61 488b05102fd00a mov rax, qword ptr [rip + 0xad02f10]
01333A68 c5fa11908c060000 vmovss dword ptr [rax + 0x68c], xmm2
01333A70 0f85db250000 jne 0x1336051
01333A76 64488b042500000000 mov rax, qword ptr fs:[0]
01333A7F 4c8b35fa2ed00a mov r14, qword ptr [rip + 0xad02efa]
01333A86 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
01333A8D 4c89f7 mov rdi, r14
01333A90 e86bb1eefe call 0x21ec00
01333A95 89c0 mov eax, eax
01333A97 498b14c6 mov rdx, qword ptr [r14 + rax*8]
01333A9B 4885d2 test rdx, rdx
01333A9E 7413 je 0x1333ab3
01333AA0 0fb74212 movzx eax, word ptr [rdx + 0x12]
01333AA4 ffc8 dec eax
01333AA6 663b05a381480d cmp ax, word ptr [rip + 0xd4881a3]
01333AAD 0f82b2250000 jb 0x1336065
01333AB3 488b3506a5a10b mov rsi, qword ptr [rip + 0xba1a506]
01333ABA 48c705b32ed00a00000000 mov qword ptr [rip + 0xad02eb3], 0
01333AC5 c605f42ed00a00 mov byte ptr [rip + 0xad02ef4], 0
01333ACC 4885f6 test rsi, rsi
01333ACF 0f84d5000000 je 0x1333baa
01333AD5 4881c6d8010000 add rsi, 0x1d8
01333ADC 488d3d512dd00a lea rdi, [rip + 0xad02d51]
01333AE3 ba40010000 mov edx, 0x140
01333AE8 e8533dc307 call 0x8f67840
01333AED 48833dcb610b0900 cmp qword ptr [rip + 0x90b61cb], 0
01333AF5 0f8590250000 jne 0x133608b
01333AFB 64488b042500000000 mov rax, qword ptr fs:[0]
01333B04 48b90000000000010000 movabs rcx, 0x10000000000
01333B0E 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01333B15 4885c0 test rax, rax
01333B18 7404 je 0x1333b1e
01333B1A 48094820 or qword ptr [rax + 0x20], rcx
01333B1E 48833d42620b0900 cmp qword ptr [rip + 0x90b6242], 0
01333B26 0f85a9250000 jne 0x13360d5
01333B2C 64488b042500000000 mov rax, qword ptr fs:[0]
01333B35 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01333B3C 4885c0 test rax, rax
01333B3F 0f85cb250000 jne 0x1336110
01333B45 48833d83610b0900 cmp qword ptr [rip + 0x90b6183], 0
01333B4D 0f85c6250000 jne 0x1336119
01333B53 64488b042500000000 mov rax, qword ptr fs:[0]
01333B5C 80b808fcffff01 cmp byte ptr [rax - 0x3f8], 1
01333B63 0f84ba250000 je 0x1336123
01333B69 c4e27d18057e8a9408 vbroadcastss ymm0, dword ptr [rip + 0x8948a7e]
01333B72 c5fc560d862ed00a vorps ymm1, ymm0, ymmword ptr [rip + 0xad02e86]
01333B7A 48b80004000000040000 movabs rax, 0x40000000400
01333B84 c5fc110d742ed00a vmovups ymmword ptr [rip + 0xad02e74], ymm1
01333B8C c5f856058c2ed00a vorps xmm0, xmm0, xmmword ptr [rip + 0xad02e8c]
01333B94 c5f81105842ed00a vmovups xmmword ptr [rip + 0xad02e84], xmm0
01333B9C 4809058d2ed00a or qword ptr [rip + 0xad02e8d], rax
01333BA3 800d8f2ed00a04 or byte ptr [rip + 0xad02e8f], 4
01333BAA 48833d0e610b0900 cmp qword ptr [rip + 0x90b610e], 0
01333BB2 0f854f260000 jne 0x1336207
01333BB8 48833d18610b0900 cmp qword ptr [rip + 0x90b6118], 0
01333BC0 0f854b260000 jne 0x1336211
01333BC6 64488b042500000000 mov rax, qword ptr fs:[0]
01333BCF 48833df9600b0900 cmp qword ptr [rip + 0x90b60f9], 0
01333BD7 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
01333BDE 0f8537260000 jne 0x133621b
01333BE4 64488b042500000000 mov rax, qword ptr fs:[0]
01333BED 488d0d0c2ed00a lea rcx, [rip + 0xad02e0c]
01333BF4 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01333BFB 01c3 add ebx, eax
01333BFD f644990104 test byte ptr [rcx + rbx*4 + 1], 4
01333C02 0f84ac000000 je 0x1333cb4
01333C08 48833db0600b0900 cmp qword ptr [rip + 0x90b60b0], 0
01333C10 488b1d712dd00a mov rbx, qword ptr [rip + 0xad02d71]
01333C17 0f8508260000 jne 0x1336225
01333C1D 488db42460050000 lea rsi, [rsp + 0x560]
01333C25 4889df mov rdi, rbx
01333C28 e8d3a90000 call 0x133e600
01333C2D 84c0 test al, al
01333C2F 741f je 0x1333c50
01333C31 488b03 mov rax, qword ptr [rbx]
01333C34 0fb7480c movzx ecx, word ptr [rax + 0xc]
01333C38 81e1ff0f0000 and ecx, 0xfff
01333C3E 0faf4808 imul ecx, dword ptr [rax + 8]
01333C42 898c246c050000 mov dword ptr [rsp + 0x56c], ecx
01333C49 898c2468050000 mov dword ptr [rsp + 0x568], ecx
01333C50 488bbc2460050000 mov rdi, qword ptr [rsp + 0x560]
01333C58 488d35d52bd00a lea rsi, [rip + 0xad02bd5]
01333C5F ba40010000 mov edx, 0x140
01333C64 e8d73bc307 call 0x8f67840
01333C69 48833d4f600b0900 cmp qword ptr [rip + 0x90b604f], 0
01333C71 0f85b8250000 jne 0x133622f
01333C77 64488b042500000000 mov rax, qword ptr fs:[0]
01333C80 4c8b35012dd00a mov r14, qword ptr [rip + 0xad02d01]
01333C87 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
01333C8E 4c89f7 mov rdi, r14
01333C91 e86aafeefe call 0x21ec00
01333C96 89c0 mov eax, eax
01333C98 498b14c6 mov rdx, qword ptr [r14 + rax*8]
01333C9C 4885d2 test rdx, rdx
01333C9F 7413 je 0x1333cb4
01333CA1 0fb74212 movzx eax, word ptr [rdx + 0x12]
01333CA5 ffc8 dec eax
01333CA7 663b05a27f480d cmp ax, word ptr [rip + 0xd487fa2]
01333CAE 0f828f250000 jb 0x1336243
01333CB4 c5f81005c4bd3c0c vmovups xmm0, xmmword ptr [rip + 0xc3cbdc4]
01333CBC c5fb100de0bd3c0c vmovsd xmm1, qword ptr [rip + 0xc3cbde0]
01333CC4 c5fb101538be3c0c vmovsd xmm2, qword ptr [rip + 0xc3cbe38]
01333CCC c5fb101d90be3c0c vmovsd xmm3, qword ptr [rip + 0xc3cbe90]
01333CD4 c5fb1025e8be3c0c vmovsd xmm4, qword ptr [rip + 0xc3cbee8]
01333CDC 48833ddc5f0b0900 cmp qword ptr [rip + 0x90b5fdc], 0
01333CE4 488b3da52cd00a mov rdi, qword ptr [rip + 0xad02ca5]
01333CEB c5f8298424c0030000 vmovaps xmmword ptr [rsp + 0x3c0], xmm0
01333CF4 c5f8100594bd3c0c vmovups xmm0, xmmword ptr [rip + 0xc3cbd94]
01333CFC c5f8294c2450 vmovaps xmmword ptr [rsp + 0x50], xmm1
01333D02 c5f8299424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm2
01333D0B c5f8299c24e0020000 vmovaps xmmword ptr [rsp + 0x2e0], xmm3
01333D14 c5f829a42420050000 vmovaps xmmword ptr [rsp + 0x520], xmm4
01333D1D c5f829842450020000 vmovaps xmmword ptr [rsp + 0x250], xmm0
01333D26 c5fa100566bd3c0c vmovss xmm0, dword ptr [rip + 0xc3cbd66]
01333D2E c5fa11842490000000 vmovss dword ptr [rsp + 0x90], xmm0
01333D37 c5fa100559bd3c0c vmovss xmm0, dword ptr [rip + 0xc3cbd59]
01333D3F c5fa11842440010000 vmovss dword ptr [rsp + 0x140], xmm0
01333D48 c5fa10055cbd3c0c vmovss xmm0, dword ptr [rip + 0xc3cbd5c]
01333D50 c5fa118424c0000000 vmovss dword ptr [rsp + 0xc0], xmm0
01333D59 c5f810057fbd3c0c vmovups xmm0, xmmword ptr [rip + 0xc3cbd7f]
01333D61 c5f829842470020000 vmovaps xmmword ptr [rsp + 0x270], xmm0
01333D6A c5f810057ebd3c0c vmovups xmm0, xmmword ptr [rip + 0xc3cbd7e]
01333D72 c5f8298424d0020000 vmovaps xmmword ptr [rsp + 0x2d0], xmm0
01333D7B c5fa100571bd3c0c vmovss xmm0, dword ptr [rip + 0xc3cbd71]
01333D83 c5fa11842420010000 vmovss dword ptr [rsp + 0x120], xmm0
01333D8C c5fa100564bd3c0c vmovss xmm0, dword ptr [rip + 0xc3cbd64]
01333D94 c5fa11842430010000 vmovss dword ptr [rsp + 0x130], xmm0
01333D9D c5fa100567bd3c0c vmovss xmm0, dword ptr [rip + 0xc3cbd67]
01333DA5 c5fa11842400010000 vmovss dword ptr [rsp + 0x100], xmm0
01333DAE c5f810058abd3c0c vmovups xmm0, xmmword ptr [rip + 0xc3cbd8a]
01333DB6 c5f829842460020000 vmovaps xmmword ptr [rsp + 0x260], xmm0
01333DBF c5f8100589bd3c0c vmovups xmm0, xmmword ptr [rip + 0xc3cbd89]
01333DC7 c5f829842420040000 vmovaps xmmword ptr [rsp + 0x420], xmm0
01333DD0 c5fa10057cbd3c0c vmovss xmm0, dword ptr [rip + 0xc3cbd7c]
01333DD8 c5fa11842400020000 vmovss dword ptr [rsp + 0x200], xmm0
01333DE1 c5f857c0 vxorps xmm0, xmm0, xmm0
01333DE5 c5f8118424ac050000 vmovups xmmword ptr [rsp + 0x5ac], xmm0
01333DEE c5f8118424a0050000 vmovups xmmword ptr [rsp + 0x5a0], xmm0
01333DF7 c5f8118424c0050000 vmovups xmmword ptr [rsp + 0x5c0], xmm0
01333E00 c5f8118424cc050000 vmovups xmmword ptr [rsp + 0x5cc], xmm0
01333E09 c5fa100547bd3c0c vmovss xmm0, dword ptr [rip + 0xc3cbd47]
01333E11 c68424dc05000001 mov byte ptr [rsp + 0x5dc], 1
01333E19 c5fa11842480020000 vmovss dword ptr [rsp + 0x280], xmm0
01333E22 c5fa100542bd3c0c vmovss xmm0, dword ptr [rip + 0xc3cbd42]
01333E2A c5fa118424c0010000 vmovss dword ptr [rsp + 0x1c0], xmm0
01333E33 c5f8100565bd3c0c vmovups xmm0, xmmword ptr [rip + 0xc3cbd65]
01333E3B c5f829842440050000 vmovaps xmmword ptr [rsp + 0x540], xmm0
01333E44 c5f8100564bd3c0c vmovups xmm0, xmmword ptr [rip + 0xc3cbd64]
01333E4C c5f829842430050000 vmovaps xmmword ptr [rsp + 0x530], xmm0
01333E55 c5fa100557bd3c0c vmovss xmm0, dword ptr [rip + 0xc3cbd57]
01333E5D c5fa118424b0010000 vmovss dword ptr [rsp + 0x1b0], xmm0
01333E66 c5fa10054abd3c0c vmovss xmm0, dword ptr [rip + 0xc3cbd4a]
01333E6E c5fa118424a0010000 vmovss dword ptr [rsp + 0x1a0], xmm0
01333E77 c5fa100599bd3c0c vmovss xmm0, dword ptr [rip + 0xc3cbd99]
01333E7F c5f8298424c0020000 vmovaps xmmword ptr [rsp + 0x2c0], xmm0
01333E88 c5fb100538bd3c0c vmovsd xmm0, qword ptr [rip + 0xc3cbd38]
01333E90 c5fc29442420 vmovaps ymmword ptr [rsp + 0x20], ymm0
01333E96 c5fa10056ebd3c0c vmovss xmm0, dword ptr [rip + 0xc3cbd6e]
01333E9E c5f8298424e0030000 vmovaps xmmword ptr [rsp + 0x3e0], xmm0
01333EA7 c5f8100551bd3c0c vmovups xmm0, xmmword ptr [rip + 0xc3cbd51]
01333EAF c5f829442460 vmovaps xmmword ptr [rsp + 0x60], xmm0
01333EB5 c5f8c6c0f9 vshufps xmm0, xmm0, xmm0, 0xf9
01333EBA c5f8298424d0010000 vmovaps xmmword ptr [rsp + 0x1d0], xmm0
01333EC3 c5fa100555bd3c0c vmovss xmm0, dword ptr [rip + 0xc3cbd55]
01333ECB c5fa11842460030000 vmovss dword ptr [rsp + 0x360], xmm0
01333ED4 c5fb100540bd3c0c vmovsd xmm0, qword ptr [rip + 0xc3cbd40]
01333EDC c5f8290424 vmovaps xmmword ptr [rsp], xmm0
01333EE1 c5fa10052bbd3c0c vmovss xmm0, dword ptr [rip + 0xc3cbd2b]
01333EE9 c5fa11842490020000 vmovss dword ptr [rsp + 0x290], xmm0
01333EF2 c5fb100516bd3c0c vmovsd xmm0, qword ptr [rip + 0xc3cbd16]
01333EFA c5f829442410 vmovaps xmmword ptr [rsp + 0x10], xmm0
01333F00 c5f81005c8b93c0c vmovups xmm0, xmmword ptr [rip + 0xc3cb9c8]
01333F08 c5f829842400030000 vmovaps xmmword ptr [rsp + 0x300], xmm0
01333F11 c5f81005c7b93c0c vmovups xmm0, xmmword ptr [rip + 0xc3cb9c7]
01333F19 c5f829842480010000 vmovaps xmmword ptr [rsp + 0x180], xmm0
01333F22 c5fb1005cab93c0c vmovsd xmm0, qword ptr [rip + 0xc3cb9ca]
01333F2A c5f829842440020000 vmovaps xmmword ptr [rsp + 0x240], xmm0
01333F33 c5f25cc0 vsubss xmm0, xmm1, xmm0
01333F37 c5f8100d1dbb3c0c vmovups xmm1, xmmword ptr [rip + 0xc3cbb1d]
01333F3F c5fa118424b4030000 vmovss dword ptr [rsp + 0x3b4], xmm0
01333F48 c5fa1005acb93c0c vmovss xmm0, dword ptr [rip + 0xc3cb9ac]
01333F50 c5f8298c24f0000000 vmovaps xmmword ptr [rsp + 0xf0], xmm1
01333F59 c5fa118424a0030000 vmovss dword ptr [rsp + 0x3a0], xmm0
01333F62 c5f81005c6b93c0c vmovups xmm0, xmmword ptr [rip + 0xc3cb9c6]
01333F6A c5f829842420020000 vmovaps xmmword ptr [rsp + 0x220], xmm0
01333F73 c5f81005c5b93c0c vmovups xmm0, xmmword ptr [rip + 0xc3cb9c5]
01333F7B c5f8298424f0010000 vmovaps xmmword ptr [rsp + 0x1f0], xmm0
01333F84 c5fb1005c8b93c0c vmovsd xmm0, qword ptr [rip + 0xc3cb9c8]
01333F8C c5f829842480040000 vmovaps xmmword ptr [rsp + 0x480], xmm0
01333F95 c5ea5cc0 vsubss xmm0, xmm2, xmm0
01333F99 c5fc1015b3ba3c0c vmovups ymm2, ymmword ptr [rip + 0xc3cbab3]
01333FA1 c5fa118424b8030000 vmovss dword ptr [rsp + 0x3b8], xmm0
01333FAA c5fa1005aab93c0c vmovss xmm0, dword ptr [rip + 0xc3cb9aa]
01333FB2 c5fc29942420030000 vmovaps ymmword ptr [rsp + 0x320], ymm2
01333FBB c5fa118424a0040000 vmovss dword ptr [rsp + 0x4a0], xmm0
01333FC4 c5f81005c4b93c0c vmovups xmm0, xmmword ptr [rip + 0xc3cb9c4]
01333FCC c5f829842450030000 vmovaps xmmword ptr [rsp + 0x350], xmm0
01333FD5 c5f81005c3b93c0c vmovups xmm0, xmmword ptr [rip + 0xc3cb9c3]
01333FDD c5f8298424e0010000 vmovaps xmmword ptr [rsp + 0x1e0], xmm0
01333FE6 c5fb1005c6b93c0c vmovsd xmm0, qword ptr [rip + 0xc3cb9c6]
01333FEE c5f8298424e0040000 vmovaps xmmword ptr [rsp + 0x4e0], xmm0
01333FF7 c5e25cc0 vsubss xmm0, xmm3, xmm0
01333FFB c5fb101d69ba3c0c vmovsd xmm3, qword ptr [rip + 0xc3cba69]
01334003 c5fa118424bc030000 vmovss dword ptr [rsp + 0x3bc], xmm0
0133400C c5fa1005a8b93c0c vmovss xmm0, dword ptr [rip + 0xc3cb9a8]
01334014 c5f8299c2480030000 vmovaps xmmword ptr [rsp + 0x380], xmm3
0133401D c5fa11842460040000 vmovss dword ptr [rsp + 0x460], xmm0
01334026 c5f81005c2b93c0c vmovups xmm0, xmmword ptr [rip + 0xc3cb9c2]
0133402E c5f8298424c0040000 vmovaps xmmword ptr [rsp + 0x4c0], xmm0
01334037 c5f81005c1b93c0c vmovups xmm0, xmmword ptr [rip + 0xc3cb9c1]
0133403F c5f829842470040000 vmovaps xmmword ptr [rsp + 0x470], xmm0
01334048 c5fb1005c4b93c0c vmovsd xmm0, qword ptr [rip + 0xc3cb9c4]
01334050 c5f829842450040000 vmovaps xmmword ptr [rsp + 0x450], xmm0
01334059 c5da5cc0 vsubss xmm0, xmm4, xmm0
0133405D c5fa11842400040000 vmovss dword ptr [rsp + 0x400], xmm0
01334066 c5fc1005aeb93c0c vmovups ymm0, ymmword ptr [rip + 0xc3cb9ae]
0133406E c5fc298424a0020000 vmovaps ymmword ptr [rsp + 0x2a0], ymm0
01334077 c5fa1005d1b93c0c vmovss xmm0, dword ptr [rip + 0xc3cb9d1]
0133407F c5f829842460010000 vmovaps xmmword ptr [rsp + 0x160], xmm0
01334088 0f85db210000 jne 0x1336269
0133408E 488d9c24a0050000 lea rbx, [rsp + 0x5a0]
01334096 4889de mov rsi, rbx
01334099 e862a50000 call 0x133e600
0133409E c5f8288424c0030000 vmovaps xmm0, xmmword ptr [rsp + 0x3c0]
013340A7 c4e3792194245002000030 vinsertps xmm2, xmm0, dword ptr [rsp + 0x250], 0x30
013340B2 c5f828842470020000 vmovaps xmm0, xmmword ptr [rsp + 0x270]
013340BB c46379218424d002000030 vinsertps xmm8, xmm0, dword ptr [rsp + 0x2d0], 0x30
013340C6 c57a10942490000000 vmovss xmm10, dword ptr [rsp + 0x90]
013340CF c57a109c2440010000 vmovss xmm11, dword ptr [rsp + 0x140]
013340D8 c5f828742450 vmovaps xmm6, xmmword ptr [rsp + 0x50]
013340DE c5fa10bc24c0000000 vmovss xmm7, dword ptr [rsp + 0xc0]
013340E7 488b03 mov rax, qword ptr [rbx]
013340EA c5f828842460020000 vmovaps xmm0, xmmword ptr [rsp + 0x260]
013340F3 c4637921b4242004000030 vinsertps xmm14, xmm0, dword ptr [rsp + 0x420], 0x30
013340FE c5f828842440050000 vmovaps xmm0, xmmword ptr [rsp + 0x540]
01334107 c4e379219c243005000030 vinsertps xmm3, xmm0, dword ptr [rsp + 0x530], 0x30
01334112 c5f8284c2460 vmovaps xmm1, xmmword ptr [rsp + 0x60]
01334118 c5f828842420050000 vmovaps xmm0, xmmword ptr [rsp + 0x520]
01334121 c57a10a42420010000 vmovss xmm12, dword ptr [rsp + 0x120]
0133412A c57a10ac2430010000 vmovss xmm13, dword ptr [rsp + 0x130]
01334133 c57a108c2400010000 vmovss xmm9, dword ptr [rsp + 0x100]
0133413C c57828bc24e0020000 vmovaps xmm15, xmmword ptr [rsp + 0x2e0]
01334145 48833d735b0b0900 cmp qword ptr [rip + 0x90b5b73], 0
0133414D c4e37921e134 vinsertps xmm4, xmm0, xmm1, 0x34
01334153 c5fc28442420 vmovaps ymm0, ymmword ptr [rsp + 0x20]
01334159 c5f0c6e9e9 vshufps xmm5, xmm1, xmm1, 0xe9
0133415E c5fa108c2480020000 vmovss xmm1, dword ptr [rsp + 0x280]
01334167 c5f81110 vmovups xmmword ptr [rax], xmm2
0133416B c57a115010 vmovss dword ptr [rax + 0x10], xmm10
01334170 c57a115814 vmovss dword ptr [rax + 0x14], xmm11
01334175 c5f8137018 vmovlps qword ptr [rax + 0x18], xmm6
0133417A c5fa117820 vmovss dword ptr [rax + 0x20], xmm7
0133417F c578114024 vmovups xmmword ptr [rax + 0x24], xmm8
01334184 c57829842450020000 vmovaps xmmword ptr [rsp + 0x250], xmm8
0133418D c578288424a0000000 vmovaps xmm8, xmmword ptr [rsp + 0xa0]
01334196 c5f829942410050000 vmovaps xmmword ptr [rsp + 0x510], xmm2
0133419F c57a116034 vmovss dword ptr [rax + 0x34], xmm12
013341A4 c57a116838 vmovss dword ptr [rax + 0x38], xmm13
013341A9 c57829b42460020000 vmovaps xmmword ptr [rsp + 0x260], xmm14
013341B2 c5fa109424c0010000 vmovss xmm2, dword ptr [rsp + 0x1c0]
013341BB c4e35d18e501 vinsertf128 ymm4, ymm4, xmm5, 1
013341C1 c5f8299c2470020000 vmovaps xmmword ptr [rsp + 0x270], xmm3
013341CA c5fcc6ec31 vshufps ymm5, ymm0, ymm4, 0x31
013341CF c4e27d188424c0020000 vbroadcastss ymm0, dword ptr [rsp + 0x2c0]
013341D9 c57813403c vmovlps qword ptr [rax + 0x3c], xmm8
013341DE c57a114844 vmovss dword ptr [rax + 0x44], xmm9
013341E3 c578117048 vmovups xmmword ptr [rax + 0x48], xmm14
013341E8 c57a10b42400020000 vmovss xmm14, dword ptr [rsp + 0x200]
013341F1 c5dcc6e584 vshufps ymm4, ymm4, ymm5, 0x84
013341F6 c5fa10ac24a0010000 vmovss xmm5, dword ptr [rsp + 0x1a0]
013341FF c4e35d0ce040 vblendps ymm4, ymm4, ymm0, 0x40
01334205 c5fc298424c0030000 vmovaps ymmword ptr [rsp + 0x3c0], ymm0
0133420E c5f828442410 vmovaps xmm0, xmmword ptr [rsp + 0x10]
01334214 c57a117058 vmovss dword ptr [rax + 0x58], xmm14
01334219 c5fa11485c vmovss dword ptr [rax + 0x5c], xmm1
0133421E c578137860 vmovlps qword ptr [rax + 0x60], xmm15
01334223 c5fa115068 vmovss dword ptr [rax + 0x68], xmm2
01334228 c5f811586c vmovups xmmword ptr [rax + 0x6c], xmm3
0133422D c5fa109c24b0010000 vmovss xmm3, dword ptr [rsp + 0x1b0]
01334236 c5fa11587c vmovss dword ptr [rax + 0x7c], xmm3
0133423B c5fa11a880000000 vmovss dword ptr [rax + 0x80], xmm5
01334243 c5fc11a084000000 vmovups ymmword ptr [rax + 0x84], ymm4
0133424B c5f9142424 vunpcklpd xmm4, xmm0, xmmword ptr [rsp]
01334250 c5f828842410050000 vmovaps xmm0, xmmword ptr [rsp + 0x510]
01334259 c5f811a0a4000000 vmovups xmmword ptr [rax + 0xa4], xmm4
01334261 c5f81180b4000000 vmovups xmmword ptr [rax + 0xb4], xmm0
01334269 c5fa10a424b4030000 vmovss xmm4, dword ptr [rsp + 0x3b4]
01334272 c5f828842450020000 vmovaps xmm0, xmmword ptr [rsp + 0x250]
0133427B c57a1190c4000000 vmovss dword ptr [rax + 0xc4], xmm10
01334283 c57a1198c8000000 vmovss dword ptr [rax + 0xc8], xmm11
0133428B c5fa11a0cc000000 vmovss dword ptr [rax + 0xcc], xmm4
01334293 c4e37917b0d000000001 vextractps dword ptr [rax + 0xd0], xmm6, 1
0133429D c5fa11b8d4000000 vmovss dword ptr [rax + 0xd4], xmm7
013342A5 c5f81180d8000000 vmovups xmmword ptr [rax + 0xd8], xmm0
013342AD c5fa10a424b8030000 vmovss xmm4, dword ptr [rsp + 0x3b8]
013342B6 c5f828842460020000 vmovaps xmm0, xmmword ptr [rsp + 0x260]
013342BF c57a11a0e8000000 vmovss dword ptr [rax + 0xe8], xmm12
013342C7 c57a11a8ec000000 vmovss dword ptr [rax + 0xec], xmm13
013342CF c5fa11a0f0000000 vmovss dword ptr [rax + 0xf0], xmm4
013342D7 c463791780f400000001 vextractps dword ptr [rax + 0xf4], xmm8, 1
013342E1 c57a1188f8000000 vmovss dword ptr [rax + 0xf8], xmm9
013342E9 c5f81180fc000000 vmovups xmmword ptr [rax + 0xfc], xmm0
013342F1 c5fa108424bc030000 vmovss xmm0, dword ptr [rsp + 0x3bc]
013342FA c57a11b00c010000 vmovss dword ptr [rax + 0x10c], xmm14
01334302 c5fa118810010000 vmovss dword ptr [rax + 0x110], xmm1
0133430A c5f8288c2480010000 vmovaps xmm1, xmmword ptr [rsp + 0x180]
01334313 c5fa118014010000 vmovss dword ptr [rax + 0x114], xmm0
0133431B c5f828842470020000 vmovaps xmm0, xmmword ptr [rsp + 0x270]
01334324 c4637917b81801000001 vextractps dword ptr [rax + 0x118], xmm15, 1
0133432E c5fa11901c010000 vmovss dword ptr [rax + 0x11c], xmm2
01334336 c5f8118020010000 vmovups xmmword ptr [rax + 0x120], xmm0
0133433E c5fa10842400040000 vmovss xmm0, dword ptr [rsp + 0x400]
01334347 c5fa119830010000 vmovss dword ptr [rax + 0x130], xmm3
0133434F c5fa11a834010000 vmovss dword ptr [rax + 0x134], xmm5
01334357 c5fa118038010000 vmovss dword ptr [rax + 0x138], xmm0
0133435F c5fc28442420 vmovaps ymm0, ymmword ptr [rsp + 0x20]
01334365 c5f813803c010000 vmovlps qword ptr [rax + 0x13c], xmm0
0133436D c5f828442460 vmovaps xmm0, xmmword ptr [rsp + 0x60]
01334373 c5fa118044010000 vmovss dword ptr [rax + 0x144], xmm0
0133437B c5fb128424c0030000 vmovddup xmm0, qword ptr [rsp + 0x3c0]
01334384 c4e379218424e003000030 vinsertps xmm0, xmm0, dword ptr [rsp + 0x3e0], 0x30
0133438F c4e3790c8424d001000003 vblendps xmm0, xmm0, xmmword ptr [rsp + 0x1d0], 3
0133439A c5f8118048010000 vmovups xmmword ptr [rax + 0x148], xmm0
013343A2 c5f828442410 vmovaps xmm0, xmmword ptr [rsp + 0x10]
013343A8 c5fa118058010000 vmovss dword ptr [rax + 0x158], xmm0
013343B0 c5fa10842490020000 vmovss xmm0, dword ptr [rsp + 0x290]
013343B9 c5fa11805c010000 vmovss dword ptr [rax + 0x15c], xmm0
013343C1 c5f8280424 vmovaps xmm0, xmmword ptr [rsp]
013343C6 c5fa118060010000 vmovss dword ptr [rax + 0x160], xmm0
013343CE c5fa10842460030000 vmovss xmm0, dword ptr [rsp + 0x360]
013343D7 c5fa118064010000 vmovss dword ptr [rax + 0x164], xmm0
013343DF c5f828842400030000 vmovaps xmm0, xmmword ptr [rsp + 0x300]
013343E8 c4e37921c130 vinsertps xmm0, xmm0, xmm1, 0x30
013343EE c5f8118068010000 vmovups xmmword ptr [rax + 0x168], xmm0
013343F6 c5f0c684244002000049 vshufps xmm0, xmm1, xmmword ptr [rsp + 0x240], 0x49
01334400 c5f8288c24f0010000 vmovaps xmm1, xmmword ptr [rsp + 0x1f0]
01334409 c5f8118078010000 vmovups xmmword ptr [rax + 0x178], xmm0
01334411 c5fa108424a0030000 vmovss xmm0, dword ptr [rsp + 0x3a0]
0133441A c5fa118088010000 vmovss dword ptr [rax + 0x188], xmm0
01334422 c5f828842420020000 vmovaps xmm0, xmmword ptr [rsp + 0x220]
0133442B c4e37921c130 vinsertps xmm0, xmm0, xmm1, 0x30
01334431 c5f811808c010000 vmovups xmmword ptr [rax + 0x18c], xmm0
01334439 c5f0c684248004000049 vshufps xmm0, xmm1, xmmword ptr [rsp + 0x480], 0x49
01334443 c5f8288c24e0010000 vmovaps xmm1, xmmword ptr [rsp + 0x1e0]
0133444C c5f811809c010000 vmovups xmmword ptr [rax + 0x19c], xmm0
01334454 c5fa108424a0040000 vmovss xmm0, dword ptr [rsp + 0x4a0]
0133445D c5fa1180ac010000 vmovss dword ptr [rax + 0x1ac], xmm0
01334465 c5f828842450030000 vmovaps xmm0, xmmword ptr [rsp + 0x350]
0133446E c4e37921c130 vinsertps xmm0, xmm0, xmm1, 0x30
01334474 c5f81180b0010000 vmovups xmmword ptr [rax + 0x1b0], xmm0
0133447C c5f0c68424e004000049 vshufps xmm0, xmm1, xmmword ptr [rsp + 0x4e0], 0x49
01334486 c5f8288c2470040000 vmovaps xmm1, xmmword ptr [rsp + 0x470]
0133448F c5f81180c0010000 vmovups xmmword ptr [rax + 0x1c0], xmm0
01334497 c5fa10842460040000 vmovss xmm0, dword ptr [rsp + 0x460]
013344A0 c5fa1180d0010000 vmovss dword ptr [rax + 0x1d0], xmm0
013344A8 c5f8288424c0040000 vmovaps xmm0, xmmword ptr [rsp + 0x4c0]
013344B1 c4e37921c130 vinsertps xmm0, xmm0, xmm1, 0x30
013344B7 c5f81180d4010000 vmovups xmmword ptr [rax + 0x1d4], xmm0
013344BF c5f0c684245004000049 vshufps xmm0, xmm1, xmmword ptr [rsp + 0x450], 0x49
013344C9 c4e379048c24f000000093 vpermilps xmm1, xmmword ptr [rsp + 0xf0], 0x93
013344D4 c5f81180e4010000 vmovups xmmword ptr [rax + 0x1e4], xmm0
013344DC c5fc288424a0020000 vmovaps ymm0, ymmword ptr [rsp + 0x2a0]
013344E5 c4e3792184246001000010 vinsertps xmm0, xmm0, dword ptr [rsp + 0x160], 0x10
013344F0 c4e37d18c901 vinsertf128 ymm1, ymm0, xmm1, 1
013344F6 c4e3750cc00f vblendps ymm0, ymm1, ymm0, 0xf
013344FC c5fb128c2420030000 vmovddup xmm1, qword ptr [rsp + 0x320]
01334505 c4e37d0cc10c vblendps ymm0, ymm0, ymm1, 0xc
0133450B c5f8288c2480030000 vmovaps xmm1, xmmword ptr [rsp + 0x380]
01334514 c5fc1180f4010000 vmovups ymmword ptr [rax + 0x1f4], ymm0
0133451C c5f8138814020000 vmovlps qword ptr [rax + 0x214], xmm1
01334524 0f854f1d0000 jne 0x1336279
0133452A 64488b042500000000 mov rax, qword ptr fs:[0]
01334533 4c8b355624d00a mov r14, qword ptr [rip + 0xad02456]
0133453A 488b98d8ffffff mov rbx, qword ptr [rax - 0x28]
01334541 4c89f7 mov rdi, r14
01334544 e8b7a6eefe call 0x21ec00
01334549 89c0 mov eax, eax
0133454B 498b14c6 mov rdx, qword ptr [r14 + rax*8]
0133454F 4885d2 test rdx, rdx
01334552 7413 je 0x1334567
01334554 0fb74212 movzx eax, word ptr [rdx + 0x12]
01334558 ffc8 dec eax
0133455A 663b05ef76480d cmp ax, word ptr [rip + 0xd4876ef]
01334561 0f82261d0000 jb 0x133628d
01334567 e8741e0000 call 0x13363e0
0133456C 488b05355a0b09 mov rax, qword ptr [rip + 0x90b5a35]
01334573 488b00 mov rax, qword ptr [rax]
01334576 483b8424e0050000 cmp rax, qword ptr [rsp + 0x5e0]
0133457E 0f85f4040000 jne 0x1334a78
01334584 488d65d8 lea rsp, [rbp - 0x28]
01334588 5b pop rbx
01334589 415c pop r12
0133458B 415d pop r13
0133458D 415e pop r14
0133458F 415f pop r15
01334591 5d pop rbp
01334592 c3 ret
01334593 c1e204 shl edx, 4
01334596 4109d0 or r8d, edx
01334599 4183f8ff cmp r8d, -1
0133459D 0f84a8f2ffff je 0x133384b
013345A3 ba81c73701 mov edx, 0x137c781
013345A8 21ca and edx, ecx
013345AA 4869fa10010000 imul rdi, rdx, 0x110
013345B1 c5fa6f1438 vmovdqu xmm2, xmmword ptr [rax + rdi]
013345B6 c5e974d9 vpcmpeqb xmm3, xmm2, xmm1
013345BA c5f9d7f3 vpmovmskb esi, xmm3
013345BE 85f6 test esi, esi
013345C0 742c je 0x13345ee
013345C2 4801c7 add rdi, rax
013345C5 440fb7c6 movzx r8d, si
013345C9 4883c710 add rdi, 0x10
013345CD f3410fbcf0 tzcnt esi, r8d
013345D2 4189f1 mov r9d, esi
013345D5 41c1e104 shl r9d, 4
013345D9 42813c0fbcc0e39b cmp dword ptr [rdi + r9], 0x9be3c0bc
013345E1 0f84b1010000 je 0x1334798
013345E7 c4c238f3c8 blsr r8d, r8d
013345EC 75df jne 0x13345cd
013345EE c4e26908d2 vpsignb xmm2, xmm2, xmm2
013345F3 beffffffff mov esi, 0xffffffff
013345F8 c5f9d7fa vpmovmskb edi, xmm2
013345FC 85ff test edi, edi
013345FE 0f8450030000 je 0x1334954
01334604 89f1 mov ecx, esi
01334606 83e60f and esi, 0xf
01334609 c1e904 shr ecx, 4
0133460C c1e604 shl esi, 4
0133460F 4869c910010000 imul rcx, rcx, 0x110
01334616 4801c8 add rax, rcx
01334619 488b440618 mov rax, qword ptr [rsi + rax + 0x18]
0133461E 4885c0 test rax, rax
01334621 0f8424f2ffff je 0x133384b
01334627 0fb78054010000 movzx eax, word ptr [rax + 0x154]
0133462E a980090000 test eax, 0x980
01334633 0f8412f2ffff je 0x133384b
01334639 c5fa10057f234f0c vmovss xmm0, dword ptr [rip + 0xc4f237f]
01334641 c5fa5905639c9408 vmulss xmm0, xmm0, dword ptr [rip + 0x8949c63]
01334649 c5fa11642410 vmovss dword ptr [rsp + 0x10], xmm4
0133464F c5fa112c24 vmovss dword ptr [rsp], xmm5
01334654 e85743c307 call 0x8f689b0
01334659 c5fa100ddb5e9408 vmovss xmm1, dword ptr [rip + 0x8945edb]
01334661 c5e9efd2 vpxor xmm2, xmm2, xmm2
01334665 49bb1000000010000000 movabs r11, 0x1000000010
0133466F 49ba0000000000010000 movabs r10, 0x10000000000
01334679 c5f25ec0 vdivss xmm0, xmm1, xmm0
0133467D c5fa100d575c9408 vmovss xmm1, dword ptr [rip + 0x8945c57]
01334685 c5fa5fc1 vmaxss xmm0, xmm0, xmm1
01334689 c5f25ec0 vdivss xmm0, xmm1, xmm0
0133468D c5f25cc0 vsubss xmm0, xmm1, xmm0
01334691 c5f25dc8 vminss xmm1, xmm1, xmm0
01334695 c5fac2c201 vcmpltss xmm0, xmm0, xmm2
0133469A c5fa10542410 vmovss xmm2, dword ptr [rsp + 0x10]
013346A0 c5f855c9 vandnps xmm1, xmm0, xmm1
013346A4 c5fa100424 vmovss xmm0, dword ptr [rsp]
013346A9 c5fa5cc2 vsubss xmm0, xmm0, xmm2
013346AD c4e271a9c2 vfmadd213ss xmm0, xmm1, xmm2
013346B2 e994f1ffff jmp 0x133384b
013346B7 64488b042500000000 mov rax, qword ptr fs:[0]
013346C0 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013346C7 4885c0 test rax, rax
013346CA 0f856ce7ffff jne 0x1332e3c
013346D0 e96be7ffff jmp 0x1332e40
013346D5 64488b042500000000 mov rax, qword ptr fs:[0]
013346DE 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013346E5 4885c0 test rax, rax
013346E8 0f85a1e7ffff jne 0x1332e8f
013346EE e9a0e7ffff jmp 0x1332e93
013346F3 f390 pause
013346F5 488b0dec95080a mov rcx, qword ptr [rip + 0xa0895ec]
013346FC e924e2ffff jmp 0x1332925
01334701 48833dc7550b0900 cmp qword ptr [rip + 0x90b55c7], 0
01334709 0f84f5000000 je 0x1334804
0133470F 644c8b242500000000 mov r12, qword ptr fs:[0]
01334718 450fb6ac24bcfeffff movzx r13d, byte ptr [r12 - 0x144]
01334721 e8dab8ccfe call 0
01334726 410fb6842408fcffff movzx eax, byte ptr [r12 - 0x3f8]
0133472F 488d0dca22d00a lea rcx, [rip + 0xad022ca]
01334736 4401e8 add eax, r13d
01334739 450fb6ac24bcfeffff movzx r13d, byte ptr [r12 - 0x144]
01334742 800c8110 or byte ptr [rcx + rax*4], 0x10
01334746 e8b5b8ccfe call 0
0133474B 410fb6842408fcffff movzx eax, byte ptr [r12 - 0x3f8]
01334754 488d0da522d00a lea rcx, [rip + 0xad022a5]
0133475B 4401e8 add eax, r13d
0133475E 450fb6ac24bcfeffff movzx r13d, byte ptr [r12 - 0x144]
01334767 804c811410 or byte ptr [rcx + rax*4 + 0x14], 0x10
0133476C e88fb8ccfe call 0
01334771 410fb6842408fcffff movzx eax, byte ptr [r12 - 0x3f8]
0133477A 49ba0000000000010000 movabs r10, 0x10000000000
01334784 488d0d7522d00a lea rcx, [rip + 0xad02275]
0133478B 4401e8 add eax, r13d
0133478E 804c812810 or byte ptr [rcx + rax*4 + 0x28], 0x10
01334793 e9e1e7ffff jmp 0x1332f79
01334798 c1e204 shl edx, 4
0133479B 09d6 or esi, edx
0133479D e962feffff jmp 0x1334604
013347A2 644c8b2c2500000000 mov r13, qword ptr fs:[0]
013347AB 488d0d4e22d00a lea rcx, [rip + 0xad0224e]
013347B2 410fb68508fcffff movzx eax, byte ptr [r13 - 0x3f8]
013347BA 4101c4 add r12d, eax
013347BD 42800ca110 or byte ptr [rcx + r12*4], 0x10
013347C2 4989cc mov r12, rcx
013347C5 e836b8ccfe call 0
013347CA 410fb685bcfeffff movzx eax, byte ptr [r13 - 0x144]
013347D2 410fb68d08fcffff movzx ecx, byte ptr [r13 - 0x3f8]
013347DA 01c1 add ecx, eax
013347DC 41804c8c1410 or byte ptr [r12 + rcx*4 + 0x14], 0x10
013347E2 e819b8ccfe call 0
013347E7 410fb685bcfeffff movzx eax, byte ptr [r13 - 0x144]
013347EF 410fb68d08fcffff movzx ecx, byte ptr [r13 - 0x3f8]
013347F7 01c1 add ecx, eax
013347F9 41804c8c2810 or byte ptr [r12 + rcx*4 + 0x28], 0x10
013347FF e96be7ffff jmp 0x1332f6f
01334804 64488b0c2500000000 mov rcx, qword ptr fs:[0]
0133480D 0fb689bcfeffff movzx ecx, byte ptr [rcx - 0x144]
01334814 01c8 add eax, ecx
01334816 488d0de321d00a lea rcx, [rip + 0xad021e3]
0133481D 800c8110 or byte ptr [rcx + rax*4], 0x10
01334821 804c811410 or byte ptr [rcx + rax*4 + 0x14], 0x10
01334826 e963ffffff jmp 0x133478e
0133482B 438a8c2ff8030000 mov cl, byte ptr [r15 + r13 + 0x3f8]
01334833 89ca mov edx, ecx
01334835 80e27f and dl, 0x7f
01334838 80fa01 cmp dl, 1
0133483B 7516 jne 0x1334853
0133483D 89c8 mov eax, ecx
0133483F b2ff mov dl, 0xff
01334841 f0430fb0942ff8030000 lock cmpxchg byte ptr [r15 + r13 + 0x3f8], dl
0133484B 38c1 cmp cl, al
0133484D 89c1 mov ecx, eax
0133484F 75e2 jne 0x1334833
01334851 eb5e jmp 0x13348b1
01334853 feca dec dl
01334855 89c8 mov eax, ecx
01334857 f0430fb0942ff8030000 lock cmpxchg byte ptr [r15 + r13 + 0x3f8], dl
01334861 38c1 cmp cl, al
01334863 89c1 mov ecx, eax
01334865 75cc jne 0x1334833
01334867 e98b000000 jmp 0x13348f7
0133486C 438a8c2ff8030000 mov cl, byte ptr [r15 + r13 + 0x3f8]
01334874 4989c6 mov r14, rax
01334877 89ca mov edx, ecx
01334879 80e27f and dl, 0x7f
0133487C 80fa01 cmp dl, 1
0133487F 7516 jne 0x1334897
01334881 89c8 mov eax, ecx
01334883 b2ff mov dl, 0xff
01334885 f0430fb0942ff8030000 lock cmpxchg byte ptr [r15 + r13 + 0x3f8], dl
0133488F 38c1 cmp cl, al
01334891 89c1 mov ecx, eax
01334893 75e2 jne 0x1334877
01334895 eb68 jmp 0x13348ff
01334897 feca dec dl
01334899 89c8 mov eax, ecx
0133489B f0430fb0942ff8030000 lock cmpxchg byte ptr [r15 + r13 + 0x3f8], dl
013348A5 38c1 cmp cl, al
013348A7 89c1 mov ecx, eax
013348A9 0f8481e0ffff je 0x1332930
013348AF ebc6 jmp 0x1334877
013348B1 66418b8f78040000 mov cx, word ptr [r15 + 0x478]
013348B9 410fb7d5 movzx edx, r13w
013348BD 89c8 mov eax, ecx
013348BF 8db180000000 lea esi, [rcx + 0x80]
013348C5 f7d0 not eax
013348C7 83e07f and eax, 0x7f
013348CA 6683f801 cmp ax, 1
013348CE 19c0 sbb eax, eax
013348D0 81e6807f0000 and esi, 0x7f80
013348D6 08c8 or al, cl
013348D8 09d6 or esi, edx
013348DA 0c80 or al, 0x80
013348DC 4388842ff8030000 mov byte ptr [r15 + r13 + 0x3f8], al
013348E4 89c8 mov eax, ecx
013348E6 66f0410fb1b778040000 lock cmpxchg word ptr [r15 + 0x478], si
013348F0 6639c1 cmp cx, ax
013348F3 89c1 mov ecx, eax
013348F5 75c6 jne 0x13348bd
013348F7 4c89e0 mov rax, r12
013348FA e92ce2ffff jmp 0x1332b2b
013348FF 66418b8f78040000 mov cx, word ptr [r15 + 0x478]
01334907 410fb6c4 movzx eax, r12b
0133490B 0fb7d0 movzx edx, ax
0133490E 89c8 mov eax, ecx
01334910 8db180000000 lea esi, [rcx + 0x80]
01334916 f7d0 not eax
01334918 83e07f and eax, 0x7f
0133491B 6683f801 cmp ax, 1
0133491F 19c0 sbb eax, eax
01334921 81e6807f0000 and esi, 0x7f80
01334927 08c8 or al, cl
01334929 09d6 or esi, edx
0133492B 0c80 or al, 0x80
0133492D 4388842ff8030000 mov byte ptr [r15 + r13 + 0x3f8], al
01334935 89c8 mov eax, ecx
01334937 66f0410fb1b778040000 lock cmpxchg word ptr [r15 + 0x478], si
01334941 6639c1 cmp cx, ax
01334944 89c1 mov ecx, eax
01334946 75c6 jne 0x133490e
01334948 e9e3dfffff jmp 0x1332930
0133494D ffc2 inc edx
0133494F e9a1eeffff jmp 0x13337f5
01334954 ffc2 inc edx
01334956 e94dfcffff jmp 0x13345a8
0133495B 488d3d16b0db0c lea rdi, [rip + 0xcdbb016]
01334962 e8c91bc307 call 0x8f66530
01334967 49b80000000001000000 movabs r8, 0x100000000
01334971 48bf00000000ffffffff movabs rdi, 0xffffffff00000000
0133497B 85c0 test eax, eax
0133497D 0f84c4dfffff je 0x1332947
01334983 4c8d2d66abdb0c lea r13, [rip + 0xcdbab66]
0133498A 4c8dbc24a0050000 lea r15, [rsp + 0x5a0]
01334992 4531e4 xor r12d, r12d
01334995 4c89ff mov rdi, r15
01334998 488d352bc49208 lea rsi, [rip + 0x892c42b]
0133499F ba01000000 mov edx, 1
013349A4 41b8ff7f0000 mov r8d, 0x7fff
013349AA 31c9 xor ecx, ecx
013349AC 4531c9 xor r9d, r9d
013349AF e81c2cc307 call 0x8f675d0
013349B4 85c0 test eax, eax
013349B6 7430 je 0x13349e8
013349B8 cd41 int 0x41
013349BA 31c0 xor eax, eax
013349BC 49894500 mov qword ptr [r13], rax
013349C0 498d442401 lea rax, [r12 + 1]
013349C5 488d1524abdb0c lea rdx, [rip + 0xcdbab24]
013349CC 4983c508 add r13, 8
013349D0 89c1 mov ecx, eax
013349D2 80c980 or cl, 0x80
013349D5 41888c14f8030000 mov byte ptr [r12 + rdx + 0x3f8], cl
013349DD 4989c4 mov r12, rax
013349E0 4883f87e cmp rax, 0x7e
013349E4 75af jne 0x1334995
013349E6 eb0d jmp 0x13349f5
013349E8 488b8424a0050000 mov rax, qword ptr [rsp + 0x5a0]
013349F0 48ffc0 inc rax
013349F3 ebc7 jmp 0x13349bc
013349F5 488d35cec39208 lea rsi, [rip + 0x892c3ce]
013349FC 488dbc24a0050000 lea rdi, [rsp + 0x5a0]
01334A04 ba01000000 mov edx, 1
01334A09 41b8ff7f0000 mov r8d, 0x7fff
01334A0F 31c9 xor ecx, ecx
01334A11 4531c9 xor r9d, r9d
01334A14 e8b72bc307 call 0x8f675d0
01334A19 85c0 test eax, eax
01334A1B 744e je 0x1334a6b
01334A1D cd41 int 0x41
01334A1F 31c0 xor eax, eax
01334A21 488d3d50afdb0c lea rdi, [rip + 0xcdbaf50]
01334A28 488d0dc1aadb0c lea rcx, [rip + 0xcdbaac1]
01334A2F 488905aaaedb0c mov qword ptr [rip + 0xcdbaeaa], rax
01334A36 c60529afdb0cff mov byte ptr [rip + 0xcdbaf29], 0xff
01334A3D 31c0 xor eax, eax
01334A3F 66890522afdb0c mov word ptr [rip + 0xcdbaf22], ax
01334A46 48890d23afdb0c mov qword ptr [rip + 0xcdbaf23], rcx
01334A4D e8ee1ac307 call 0x8f66540
01334A52 48bf00000000ffffffff movabs rdi, 0xffffffff00000000
01334A5C 49b80000000001000000 movabs r8, 0x100000000
01334A66 e9dcdeffff jmp 0x1332947
01334A6B 488b8424a0050000 mov rax, qword ptr [rsp + 0x5a0]
01334A73 48ffc0 inc rax
01334A76 eba9 jmp 0x1334a21
01334A78 e8833fc307 call 0x8f68a00
01334A7D 0f0b ud2
01334A7F e87cb5ccfe call 0
01334A84 64488b042500000000 mov rax, qword ptr fs:[0]
01334A8D c4e279181d46589408 vbroadcastss xmm3, dword ptr [rip + 0x8945846]
01334A96 c57a10053e589408 vmovss xmm8, dword ptr [rip + 0x894583e]
01334A9E 49bb1000000010000000 movabs r11, 0x1000000010
01334AA8 49ba0000000000010000 movabs r10, 0x10000000000
01334AB2 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01334ABA 0f8452e6ffff je 0x1333112
01334AC0 e83bb5ccfe call 0
01334AC5 64488b042500000000 mov rax, qword ptr fs:[0]
01334ACE c4e279181d05589408 vbroadcastss xmm3, dword ptr [rip + 0x8945805]
01334AD7 c57a1005fd579408 vmovss xmm8, dword ptr [rip + 0x89457fd]
01334ADF 49bb1000000010000000 movabs r11, 0x1000000010
01334AE9 49ba0000000000010000 movabs r10, 0x10000000000
01334AF3 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01334AFA e90fe6ffff jmp 0x133310e
01334AFF e8fcb4ccfe call 0
01334B04 64488b042500000000 mov rax, qword ptr fs:[0]
01334B0D c4e279181dc6579408 vbroadcastss xmm3, dword ptr [rip + 0x89457c6]
01334B16 c57a1005be579408 vmovss xmm8, dword ptr [rip + 0x89457be]
01334B1E 49bb1000000010000000 movabs r11, 0x1000000010
01334B28 49ba0000000000010000 movabs r10, 0x10000000000
01334B32 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01334B3A 0f84f9e5ffff je 0x1333139
01334B40 e8bbb4ccfe call 0
01334B45 64488b042500000000 mov rax, qword ptr fs:[0]
01334B4E c4e279181d85579408 vbroadcastss xmm3, dword ptr [rip + 0x8945785]
01334B57 c57a10057d579408 vmovss xmm8, dword ptr [rip + 0x894577d]
01334B5F 49bb1000000010000000 movabs r11, 0x1000000010
01334B69 49ba0000000000010000 movabs r10, 0x10000000000
01334B73 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01334B7A 4c095020 or qword ptr [rax + 0x20], r10
01334B7E e9b6e5ffff jmp 0x1333139
01334B83 e878b4ccfe call 0
01334B88 c4e279181d4b579408 vbroadcastss xmm3, dword ptr [rip + 0x894574b]
01334B91 c57a100543579408 vmovss xmm8, dword ptr [rip + 0x8945743]
01334B99 49bb1000000010000000 movabs r11, 0x1000000010
01334BA3 49ba0000000000010000 movabs r10, 0x10000000000
01334BAD e995e5ffff jmp 0x1333147
01334BB2 48833d1e510b0900 cmp qword ptr [rip + 0x90b511e], 0
01334BBA 7405 je 0x1334bc1
01334BBC e83fb4ccfe call 0
01334BC1 64488b042500000000 mov rax, qword ptr fs:[0]
01334BCA 48833dfe500b0900 cmp qword ptr [rip + 0x90b50fe], 0
01334BD2 440fb6b8bcfeffff movzx r15d, byte ptr [rax - 0x144]
01334BDA 7405 je 0x1334be1
01334BDC e81fb4ccfe call 0
01334BE1 64488b042500000000 mov rax, qword ptr fs:[0]
01334BEA 4c8d350f1ed00a lea r14, [rip + 0xad01e0f]
01334BF1 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01334BF8 4101c7 add r15d, eax
01334BFB 43800cbe10 or byte ptr [r14 + r15*4], 0x10
01334C00 48833dd0500b0900 cmp qword ptr [rip + 0x90b50d0], 0
01334C08 7405 je 0x1334c0f
01334C0A e8f1b3ccfe call 0
01334C0F 64488b042500000000 mov rax, qword ptr fs:[0]
01334C18 48833db0500b0900 cmp qword ptr [rip + 0x90b50b0], 0
01334C20 440fb6b8bcfeffff movzx r15d, byte ptr [rax - 0x144]
01334C28 7405 je 0x1334c2f
01334C2A e8d1b3ccfe call 0
01334C2F 64488b042500000000 mov rax, qword ptr fs:[0]
01334C38 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01334C3F 4101c7 add r15d, eax
01334C42 43804cbe1410 or byte ptr [r14 + r15*4 + 0x14], 0x10
01334C48 48833d88500b0900 cmp qword ptr [rip + 0x90b5088], 0
01334C50 7405 je 0x1334c57
01334C52 e8a9b3ccfe call 0
01334C57 64488b042500000000 mov rax, qword ptr fs:[0]
01334C60 48833d68500b0900 cmp qword ptr [rip + 0x90b5068], 0
01334C68 440fb6b8bcfeffff movzx r15d, byte ptr [rax - 0x144]
01334C70 7405 je 0x1334c77
01334C72 e889b3ccfe call 0
01334C77 64488b042500000000 mov rax, qword ptr fs:[0]
01334C80 c57a100554569408 vmovss xmm8, dword ptr [rip + 0x8945654]
01334C88 c4e279181d4b569408 vbroadcastss xmm3, dword ptr [rip + 0x894564b]
01334C91 49ba0000000000010000 movabs r10, 0x10000000000
01334C9B 49bb1000000010000000 movabs r11, 0x1000000010
01334CA5 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01334CAC 4101c7 add r15d, eax
01334CAF 43804cbe2810 or byte ptr [r14 + r15*4 + 0x28], 0x10
01334CB5 e9dae4ffff jmp 0x1333194
01334CBA c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01334CC0 c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
01334CC6 e835b3ccfe call 0
01334CCB 64488b042500000000 mov rax, qword ptr fs:[0]
01334CD4 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01334CDA c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01334CE0 c4e279181df3559408 vbroadcastss xmm3, dword ptr [rip + 0x89455f3]
01334CE9 c57a1005eb559408 vmovss xmm8, dword ptr [rip + 0x89455eb]
01334CF1 49bb1000000010000000 movabs r11, 0x1000000010
01334CFB 49ba0000000000010000 movabs r10, 0x10000000000
01334D05 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01334D0D 0f84e5e4ffff je 0x13331f8
01334D13 e8e8b2ccfe call 0
01334D18 64488b042500000000 mov rax, qword ptr fs:[0]
01334D21 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01334D27 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01334D2D c4e279181da6559408 vbroadcastss xmm3, dword ptr [rip + 0x89455a6]
01334D36 c57a10059e559408 vmovss xmm8, dword ptr [rip + 0x894559e]
01334D3E 49bb1000000010000000 movabs r11, 0x1000000010
01334D48 49ba0000000000010000 movabs r10, 0x10000000000
01334D52 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01334D59 e996e4ffff jmp 0x13331f4
01334D5E c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01334D64 c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
01334D6A e891b2ccfe call 0
01334D6F 64488b042500000000 mov rax, qword ptr fs:[0]
01334D78 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01334D7E c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01334D84 c4e279181d4f559408 vbroadcastss xmm3, dword ptr [rip + 0x894554f]
01334D8D c57a100547559408 vmovss xmm8, dword ptr [rip + 0x8945547]
01334D95 49bb1000000010000000 movabs r11, 0x1000000010
01334D9F 49ba0000000000010000 movabs r10, 0x10000000000
01334DA9 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01334DB1 0f8468e4ffff je 0x133321f
01334DB7 e844b2ccfe call 0
01334DBC 64488b042500000000 mov rax, qword ptr fs:[0]
01334DC5 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01334DCB c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01334DD1 c4e279181d02559408 vbroadcastss xmm3, dword ptr [rip + 0x8945502]
01334DDA c57a1005fa549408 vmovss xmm8, dword ptr [rip + 0x89454fa]
01334DE2 49bb1000000010000000 movabs r11, 0x1000000010
01334DEC 49ba0000000000010000 movabs r10, 0x10000000000
01334DF6 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01334DFD 4c095020 or qword ptr [rax + 0x20], r10
01334E01 e919e4ffff jmp 0x133321f
01334E06 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01334E0C c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
01334E12 e8e9b1ccfe call 0
01334E17 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01334E1D c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01334E23 c4e279181db0549408 vbroadcastss xmm3, dword ptr [rip + 0x89454b0]
01334E2C c57a1005a8549408 vmovss xmm8, dword ptr [rip + 0x89454a8]
01334E34 49bb1000000010000000 movabs r11, 0x1000000010
01334E3E 49ba0000000000010000 movabs r10, 0x10000000000
01334E48 e9e0e3ffff jmp 0x133322d
01334E4D 48833d834e0b0900 cmp qword ptr [rip + 0x90b4e83], 0
01334E55 c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
01334E5B c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01334E61 7405 je 0x1334e68
01334E63 e898b1ccfe call 0
01334E68 64488b042500000000 mov rax, qword ptr fs:[0]
01334E71 48833d574e0b0900 cmp qword ptr [rip + 0x90b4e57], 0
01334E79 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01334E81 7405 je 0x1334e88
01334E83 e878b1ccfe call 0
01334E88 64488b042500000000 mov rax, qword ptr fs:[0]
01334E91 488d1d681bd00a lea rbx, [rip + 0xad01b68]
01334E98 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01334E9F 4101c6 add r14d, eax
01334EA2 42800cb310 or byte ptr [rbx + r14*4], 0x10
01334EA7 48833d294e0b0900 cmp qword ptr [rip + 0x90b4e29], 0
01334EAF 7405 je 0x1334eb6
01334EB1 e84ab1ccfe call 0
01334EB6 64488b042500000000 mov rax, qword ptr fs:[0]
01334EBF 48833d094e0b0900 cmp qword ptr [rip + 0x90b4e09], 0
01334EC7 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01334ECF 7405 je 0x1334ed6
01334ED1 e82ab1ccfe call 0
01334ED6 64488b042500000000 mov rax, qword ptr fs:[0]
01334EDF 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01334EE6 4101c6 add r14d, eax
01334EE9 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01334EEF 48833de14d0b0900 cmp qword ptr [rip + 0x90b4de1], 0
01334EF7 7405 je 0x1334efe
01334EF9 e802b1ccfe call 0
01334EFE 64488b042500000000 mov rax, qword ptr fs:[0]
01334F07 48833dc14d0b0900 cmp qword ptr [rip + 0x90b4dc1], 0
01334F0F 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01334F17 7405 je 0x1334f1e
01334F19 e8e2b0ccfe call 0
01334F1E 64488b042500000000 mov rax, qword ptr fs:[0]
01334F27 c57a1005ad539408 vmovss xmm8, dword ptr [rip + 0x89453ad]
01334F2F c4e279181da4539408 vbroadcastss xmm3, dword ptr [rip + 0x89453a4]
01334F38 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01334F3E c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01334F44 49ba0000000000010000 movabs r10, 0x10000000000
01334F4E 49bb1000000010000000 movabs r11, 0x1000000010
01334F58 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01334F5F 4101c6 add r14d, eax
01334F62 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
01334F68 e90de3ffff jmp 0x133327a
01334F6D c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01334F73 c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
01334F79 e882b0ccfe call 0
01334F7E 64488b042500000000 mov rax, qword ptr fs:[0]
01334F87 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01334F8D c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01334F93 c4e279181d40539408 vbroadcastss xmm3, dword ptr [rip + 0x8945340]
01334F9C c57a100538539408 vmovss xmm8, dword ptr [rip + 0x8945338]
01334FA4 49bb1000000010000000 movabs r11, 0x1000000010
01334FAE 49ba0000000000010000 movabs r10, 0x10000000000
01334FB8 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01334FC0 0f841ee3ffff je 0x13332e4
01334FC6 e835b0ccfe call 0
01334FCB 64488b042500000000 mov rax, qword ptr fs:[0]
01334FD4 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01334FDA c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01334FE0 c4e279181df3529408 vbroadcastss xmm3, dword ptr [rip + 0x89452f3]
01334FE9 c57a1005eb529408 vmovss xmm8, dword ptr [rip + 0x89452eb]
01334FF1 49bb1000000010000000 movabs r11, 0x1000000010
01334FFB 49ba0000000000010000 movabs r10, 0x10000000000
01335005 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0133500C e9cfe2ffff jmp 0x13332e0
01335011 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01335017 c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
0133501D e8deafccfe call 0
01335022 64488b042500000000 mov rax, qword ptr fs:[0]
0133502B c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
01335031 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01335037 c4e279181d9c529408 vbroadcastss xmm3, dword ptr [rip + 0x894529c]
01335040 c57a100594529408 vmovss xmm8, dword ptr [rip + 0x8945294]
01335048 49bb1000000010000000 movabs r11, 0x1000000010
01335052 49ba0000000000010000 movabs r10, 0x10000000000
0133505C 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01335064 0f84a1e2ffff je 0x133330b
0133506A e891afccfe call 0
0133506F 64488b042500000000 mov rax, qword ptr fs:[0]
01335078 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
0133507E c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
01335084 c4e279181d4f529408 vbroadcastss xmm3, dword ptr [rip + 0x894524f]
0133508D c57a100547529408 vmovss xmm8, dword ptr [rip + 0x8945247]
01335095 49bb1000000010000000 movabs r11, 0x1000000010
0133509F 49ba0000000000010000 movabs r10, 0x10000000000
013350A9 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
013350B0 4c095020 or qword ptr [rax + 0x20], r10
013350B4 e952e2ffff jmp 0x133330b
013350B9 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
013350BF c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
013350C5 e836afccfe call 0
013350CA c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
013350D0 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
013350D6 c4e279181dfd519408 vbroadcastss xmm3, dword ptr [rip + 0x89451fd]
013350DF c57a1005f5519408 vmovss xmm8, dword ptr [rip + 0x89451f5]
013350E7 49bb1000000010000000 movabs r11, 0x1000000010
013350F1 49ba0000000000010000 movabs r10, 0x10000000000
013350FB e919e2ffff jmp 0x1333319
01335100 48833dd04b0b0900 cmp qword ptr [rip + 0x90b4bd0], 0
01335108 c5f829642420 vmovaps xmmword ptr [rsp + 0x20], xmm4
0133510E c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
01335114 7405 je 0x133511b
01335116 e8e5aeccfe call 0
0133511B 64488b042500000000 mov rax, qword ptr fs:[0]
01335124 48833da44b0b0900 cmp qword ptr [rip + 0x90b4ba4], 0
0133512C 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01335134 7405 je 0x133513b
01335136 e8c5aeccfe call 0
0133513B 64488b042500000000 mov rax, qword ptr fs:[0]
01335144 488d1db518d00a lea rbx, [rip + 0xad018b5]
0133514B 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01335152 4101c6 add r14d, eax
01335155 42800cb310 or byte ptr [rbx + r14*4], 0x10
0133515A 48833d764b0b0900 cmp qword ptr [rip + 0x90b4b76], 0
01335162 7405 je 0x1335169
01335164 e897aeccfe call 0
01335169 64488b042500000000 mov rax, qword ptr fs:[0]
01335172 48833d564b0b0900 cmp qword ptr [rip + 0x90b4b56], 0
0133517A 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01335182 7405 je 0x1335189
01335184 e877aeccfe call 0
01335189 64488b042500000000 mov rax, qword ptr fs:[0]
01335192 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01335199 4101c6 add r14d, eax
0133519C 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
013351A2 48833d2e4b0b0900 cmp qword ptr [rip + 0x90b4b2e], 0
013351AA 7405 je 0x13351b1
013351AC e84faeccfe call 0
013351B1 64488b042500000000 mov rax, qword ptr fs:[0]
013351BA 48833d0e4b0b0900 cmp qword ptr [rip + 0x90b4b0e], 0
013351C2 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
013351CA 7405 je 0x13351d1
013351CC e82faeccfe call 0
013351D1 64488b042500000000 mov rax, qword ptr fs:[0]
013351DA c57a1005fa509408 vmovss xmm8, dword ptr [rip + 0x89450fa]
013351E2 c4e279181df1509408 vbroadcastss xmm3, dword ptr [rip + 0x89450f1]
013351EB c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
013351F1 c5f828642420 vmovaps xmm4, xmmword ptr [rsp + 0x20]
013351F7 49ba0000000000010000 movabs r10, 0x10000000000
01335201 49bb1000000010000000 movabs r11, 0x1000000010
0133520B 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01335212 4101c6 add r14d, eax
01335215 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0133521B e946e1ffff jmp 0x1333366
01335220 e8dbadccfe call 0
01335225 64488b042500000000 mov rax, qword ptr fs:[0]
0133522E c4e279181da5509408 vbroadcastss xmm3, dword ptr [rip + 0x89450a5]
01335237 c57a10059d509408 vmovss xmm8, dword ptr [rip + 0x894509d]
0133523F 49bb1000000010000000 movabs r11, 0x1000000010
01335249 49ba0000000000010000 movabs r10, 0x10000000000
01335253 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0133525B 0f8462e1ffff je 0x13333c3
01335261 e89aadccfe call 0
01335266 64488b042500000000 mov rax, qword ptr fs:[0]
0133526F c4e279181d64509408 vbroadcastss xmm3, dword ptr [rip + 0x8945064]
01335278 c57a10055c509408 vmovss xmm8, dword ptr [rip + 0x894505c]
01335280 49bb1000000010000000 movabs r11, 0x1000000010
0133528A 49ba0000000000010000 movabs r10, 0x10000000000
01335294 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0133529B e91fe1ffff jmp 0x13333bf
013352A0 e85badccfe call 0
013352A5 64488b042500000000 mov rax, qword ptr fs:[0]
013352AE c4e279181d25509408 vbroadcastss xmm3, dword ptr [rip + 0x8945025]
013352B7 c57a10051d509408 vmovss xmm8, dword ptr [rip + 0x894501d]
013352BF 49bb1000000010000000 movabs r11, 0x1000000010
013352C9 49ba0000000000010000 movabs r10, 0x10000000000
013352D3 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
013352DB 0f8409e1ffff je 0x13333ea
013352E1 e81aadccfe call 0
013352E6 64488b042500000000 mov rax, qword ptr fs:[0]
013352EF c4e279181de44f9408 vbroadcastss xmm3, dword ptr [rip + 0x8944fe4]
013352F8 c57a1005dc4f9408 vmovss xmm8, dword ptr [rip + 0x8944fdc]
01335300 49bb1000000010000000 movabs r11, 0x1000000010
0133530A 49ba0000000000010000 movabs r10, 0x10000000000
01335314 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0133531B 4c095020 or qword ptr [rax + 0x20], r10
0133531F e9c6e0ffff jmp 0x13333ea
01335324 e8d7acccfe call 0
01335329 c4e279181daa4f9408 vbroadcastss xmm3, dword ptr [rip + 0x8944faa]
01335332 c57a1005a24f9408 vmovss xmm8, dword ptr [rip + 0x8944fa2]
0133533A 49bb1000000010000000 movabs r11, 0x1000000010
01335344 49ba0000000000010000 movabs r10, 0x10000000000
0133534E e9a5e0ffff jmp 0x13333f8
01335353 48833d7d490b0900 cmp qword ptr [rip + 0x90b497d], 0
0133535B 7405 je 0x1335362
0133535D e89eacccfe call 0
01335362 64488b042500000000 mov rax, qword ptr fs:[0]
0133536B 48833d5d490b0900 cmp qword ptr [rip + 0x90b495d], 0
01335373 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0133537B 7405 je 0x1335382
0133537D e87eacccfe call 0
01335382 64488b042500000000 mov rax, qword ptr fs:[0]
0133538B 4c8d3d6e16d00a lea r15, [rip + 0xad0166e]
01335392 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01335399 4101c4 add r12d, eax
0133539C 43800ca710 or byte ptr [r15 + r12*4], 0x10
013353A1 48833d2f490b0900 cmp qword ptr [rip + 0x90b492f], 0
013353A9 7405 je 0x13353b0
013353AB e850acccfe call 0
013353B0 64488b042500000000 mov rax, qword ptr fs:[0]
013353B9 48833d0f490b0900 cmp qword ptr [rip + 0x90b490f], 0
013353C1 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
013353C9 7405 je 0x13353d0
013353CB e830acccfe call 0
013353D0 64488b042500000000 mov rax, qword ptr fs:[0]
013353D9 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013353E0 4101c4 add r12d, eax
013353E3 43804ca71410 or byte ptr [r15 + r12*4 + 0x14], 0x10
013353E9 48833de7480b0900 cmp qword ptr [rip + 0x90b48e7], 0
013353F1 7405 je 0x13353f8
013353F3 e808acccfe call 0
013353F8 64488b042500000000 mov rax, qword ptr fs:[0]
01335401 48833dc7480b0900 cmp qword ptr [rip + 0x90b48c7], 0
01335409 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
01335411 7405 je 0x1335418
01335413 e8e8abccfe call 0
01335418 64488b042500000000 mov rax, qword ptr fs:[0]
01335421 c57a1005b34e9408 vmovss xmm8, dword ptr [rip + 0x8944eb3]
01335429 c4e279181daa4e9408 vbroadcastss xmm3, dword ptr [rip + 0x8944eaa]
01335432 49ba0000000000010000 movabs r10, 0x10000000000
0133543C 49bb1000000010000000 movabs r11, 0x1000000010
01335446 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0133544D 4101c4 add r12d, eax
01335450 43804ca72810 or byte ptr [r15 + r12*4 + 0x28], 0x10
01335456 e9eadfffff jmp 0x1333445
0133545B c57a118c24c0000000 vmovss dword ptr [rsp + 0xc0], xmm9
01335464 c578299424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm10
0133546D c5fa11ac2400010000 vmovss dword ptr [rsp + 0x100], xmm5
01335476 c5fa11b42490000000 vmovss dword ptr [rsp + 0x90], xmm6
0133547F c5fa11942440010000 vmovss dword ptr [rsp + 0x140], xmm2
01335488 c5fa11a42420010000 vmovss dword ptr [rsp + 0x120], xmm4
01335491 c5f829bc2430010000 vmovaps xmmword ptr [rsp + 0x130], xmm7
0133549A c57a119c2400020000 vmovss dword ptr [rsp + 0x200], xmm11
013354A3 c57a11a42480030000 vmovss dword ptr [rsp + 0x380], xmm12
013354AC c57a11ac2420030000 vmovss dword ptr [rsp + 0x320], xmm13
013354B5 c57a11b42460030000 vmovss dword ptr [rsp + 0x360], xmm14
013354BE c57a11bc2480010000 vmovss dword ptr [rsp + 0x180], xmm15
013354C7 c5fa119c24f0010000 vmovss dword ptr [rsp + 0x1f0], xmm3
013354D0 c57a118424e0010000 vmovss dword ptr [rsp + 0x1e0], xmm8
013354D9 e822abccfe call 0
013354DE 64488b042500000000 mov rax, qword ptr fs:[0]
013354E7 c57a108424e0010000 vmovss xmm8, dword ptr [rsp + 0x1e0]
013354F0 c5fa109c24f0010000 vmovss xmm3, dword ptr [rsp + 0x1f0]
013354F9 c57a10bc2480010000 vmovss xmm15, dword ptr [rsp + 0x180]
01335502 c57a10b42460030000 vmovss xmm14, dword ptr [rsp + 0x360]
0133550B c57a10ac2420030000 vmovss xmm13, dword ptr [rsp + 0x320]
01335514 c57a10a42480030000 vmovss xmm12, dword ptr [rsp + 0x380]
0133551D c57a109c2400020000 vmovss xmm11, dword ptr [rsp + 0x200]
01335526 c5f828bc2430010000 vmovaps xmm7, xmmword ptr [rsp + 0x130]
0133552F c5fa10a42420010000 vmovss xmm4, dword ptr [rsp + 0x120]
01335538 c5fa10942440010000 vmovss xmm2, dword ptr [rsp + 0x140]
01335541 c5fa10b42490000000 vmovss xmm6, dword ptr [rsp + 0x90]
0133554A c5fa10ac2400010000 vmovss xmm5, dword ptr [rsp + 0x100]
01335553 c578289424a0000000 vmovaps xmm10, xmmword ptr [rsp + 0xa0]
0133555C c57a108c24c0000000 vmovss xmm9, dword ptr [rsp + 0xc0]
01335565 49bb1000000010000000 movabs r11, 0x1000000010
0133556F 49ba0000000000010000 movabs r10, 0x10000000000
01335579 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01335581 0f84d0e0ffff je 0x1333657
01335587 e874aaccfe call 0
0133558C 64488b042500000000 mov rax, qword ptr fs:[0]
01335595 c57a108424e0010000 vmovss xmm8, dword ptr [rsp + 0x1e0]
0133559E c5fa109c24f0010000 vmovss xmm3, dword ptr [rsp + 0x1f0]
013355A7 c57a10bc2480010000 vmovss xmm15, dword ptr [rsp + 0x180]
013355B0 c57a10b42460030000 vmovss xmm14, dword ptr [rsp + 0x360]
013355B9 c57a10ac2420030000 vmovss xmm13, dword ptr [rsp + 0x320]
013355C2 c57a10a42480030000 vmovss xmm12, dword ptr [rsp + 0x380]
013355CB c57a109c2400020000 vmovss xmm11, dword ptr [rsp + 0x200]
013355D4 c5f828bc2430010000 vmovaps xmm7, xmmword ptr [rsp + 0x130]
013355DD c5fa10a42420010000 vmovss xmm4, dword ptr [rsp + 0x120]
013355E6 c5fa10942440010000 vmovss xmm2, dword ptr [rsp + 0x140]
013355EF c5fa10b42490000000 vmovss xmm6, dword ptr [rsp + 0x90]
013355F8 c5fa10ac2400010000 vmovss xmm5, dword ptr [rsp + 0x100]
01335601 c578289424a0000000 vmovaps xmm10, xmmword ptr [rsp + 0xa0]
0133560A c57a108c24c0000000 vmovss xmm9, dword ptr [rsp + 0xc0]
01335613 49bb1000000010000000 movabs r11, 0x1000000010
0133561D 49ba0000000000010000 movabs r10, 0x10000000000
01335627 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0133562E e920e0ffff jmp 0x1333653
01335633 c57a118c24c0000000 vmovss dword ptr [rsp + 0xc0], xmm9
0133563C c578299424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm10
01335645 c5fa11ac2400010000 vmovss dword ptr [rsp + 0x100], xmm5
0133564E c5fa11b42490000000 vmovss dword ptr [rsp + 0x90], xmm6
01335657 c5fa11942440010000 vmovss dword ptr [rsp + 0x140], xmm2
01335660 c5fa11a42420010000 vmovss dword ptr [rsp + 0x120], xmm4
01335669 c5f829bc2430010000 vmovaps xmmword ptr [rsp + 0x130], xmm7
01335672 c57a119c2400020000 vmovss dword ptr [rsp + 0x200], xmm11
0133567B c57a11a42480030000 vmovss dword ptr [rsp + 0x380], xmm12
01335684 c57a11ac2420030000 vmovss dword ptr [rsp + 0x320], xmm13
0133568D c57a11b42460030000 vmovss dword ptr [rsp + 0x360], xmm14
01335696 c57a11bc2480010000 vmovss dword ptr [rsp + 0x180], xmm15
0133569F c5fa119c24f0010000 vmovss dword ptr [rsp + 0x1f0], xmm3
013356A8 c57a118424e0010000 vmovss dword ptr [rsp + 0x1e0], xmm8
013356B1 e84aa9ccfe call 0
013356B6 64488b042500000000 mov rax, qword ptr fs:[0]
013356BF c57a108424e0010000 vmovss xmm8, dword ptr [rsp + 0x1e0]
013356C8 c5fa109c24f0010000 vmovss xmm3, dword ptr [rsp + 0x1f0]
013356D1 c57a10bc2480010000 vmovss xmm15, dword ptr [rsp + 0x180]
013356DA c57a10b42460030000 vmovss xmm14, dword ptr [rsp + 0x360]
013356E3 c57a10ac2420030000 vmovss xmm13, dword ptr [rsp + 0x320]
013356EC c57a10a42480030000 vmovss xmm12, dword ptr [rsp + 0x380]
013356F5 c57a109c2400020000 vmovss xmm11, dword ptr [rsp + 0x200]
013356FE c5f828bc2430010000 vmovaps xmm7, xmmword ptr [rsp + 0x130]
01335707 c5fa10a42420010000 vmovss xmm4, dword ptr [rsp + 0x120]
01335710 c5fa10942440010000 vmovss xmm2, dword ptr [rsp + 0x140]
01335719 c5fa10b42490000000 vmovss xmm6, dword ptr [rsp + 0x90]
01335722 c5fa10ac2400010000 vmovss xmm5, dword ptr [rsp + 0x100]
0133572B c578289424a0000000 vmovaps xmm10, xmmword ptr [rsp + 0xa0]
01335734 c57a108c24c0000000 vmovss xmm9, dword ptr [rsp + 0xc0]
0133573D 49bb1000000010000000 movabs r11, 0x1000000010
01335747 49ba0000000000010000 movabs r10, 0x10000000000
01335751 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01335759 0f841fdfffff je 0x133367e
0133575F e89ca8ccfe call 0
01335764 64488b042500000000 mov rax, qword ptr fs:[0]
0133576D c57a108424e0010000 vmovss xmm8, dword ptr [rsp + 0x1e0]
01335776 c5fa109c24f0010000 vmovss xmm3, dword ptr [rsp + 0x1f0]
0133577F c57a10bc2480010000 vmovss xmm15, dword ptr [rsp + 0x180]
01335788 c57a10b42460030000 vmovss xmm14, dword ptr [rsp + 0x360]
01335791 c57a10ac2420030000 vmovss xmm13, dword ptr [rsp + 0x320]
0133579A c57a10a42480030000 vmovss xmm12, dword ptr [rsp + 0x380]
013357A3 c57a109c2400020000 vmovss xmm11, dword ptr [rsp + 0x200]
013357AC c5f828bc2430010000 vmovaps xmm7, xmmword ptr [rsp + 0x130]
013357B5 c5fa10a42420010000 vmovss xmm4, dword ptr [rsp + 0x120]
013357BE c5fa10942440010000 vmovss xmm2, dword ptr [rsp + 0x140]
013357C7 c5fa10b42490000000 vmovss xmm6, dword ptr [rsp + 0x90]
013357D0 c5fa10ac2400010000 vmovss xmm5, dword ptr [rsp + 0x100]
013357D9 c578289424a0000000 vmovaps xmm10, xmmword ptr [rsp + 0xa0]
013357E2 c57a108c24c0000000 vmovss xmm9, dword ptr [rsp + 0xc0]
013357EB 49bb1000000010000000 movabs r11, 0x1000000010
013357F5 49ba0000000000010000 movabs r10, 0x10000000000
013357FF 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01335806 4c095020 or qword ptr [rax + 0x20], r10
0133580A e96fdeffff jmp 0x133367e
0133580F c57a118c24c0000000 vmovss dword ptr [rsp + 0xc0], xmm9
01335818 c578299424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm10
01335821 c5fa11ac2400010000 vmovss dword ptr [rsp + 0x100], xmm5
0133582A c5fa11b42490000000 vmovss dword ptr [rsp + 0x90], xmm6
01335833 c5fa11942440010000 vmovss dword ptr [rsp + 0x140], xmm2
0133583C c5fa11a42420010000 vmovss dword ptr [rsp + 0x120], xmm4
01335845 c5f829bc2430010000 vmovaps xmmword ptr [rsp + 0x130], xmm7
0133584E c57a119c2400020000 vmovss dword ptr [rsp + 0x200], xmm11
01335857 c57a11a42480030000 vmovss dword ptr [rsp + 0x380], xmm12
01335860 c57a11ac2420030000 vmovss dword ptr [rsp + 0x320], xmm13
01335869 c57a11b42460030000 vmovss dword ptr [rsp + 0x360], xmm14
01335872 c57a11bc2480010000 vmovss dword ptr [rsp + 0x180], xmm15
0133587B c5fa119c24f0010000 vmovss dword ptr [rsp + 0x1f0], xmm3
01335884 c57a118424e0010000 vmovss dword ptr [rsp + 0x1e0], xmm8
0133588D e86ea7ccfe call 0
01335892 c57a108424e0010000 vmovss xmm8, dword ptr [rsp + 0x1e0]
0133589B c5fa109c24f0010000 vmovss xmm3, dword ptr [rsp + 0x1f0]
013358A4 c57a10bc2480010000 vmovss xmm15, dword ptr [rsp + 0x180]
013358AD c57a10b42460030000 vmovss xmm14, dword ptr [rsp + 0x360]
013358B6 c57a10ac2420030000 vmovss xmm13, dword ptr [rsp + 0x320]
013358BF c57a10a42480030000 vmovss xmm12, dword ptr [rsp + 0x380]
013358C8 c57a109c2400020000 vmovss xmm11, dword ptr [rsp + 0x200]
013358D1 c5f828bc2430010000 vmovaps xmm7, xmmword ptr [rsp + 0x130]
013358DA c5fa10a42420010000 vmovss xmm4, dword ptr [rsp + 0x120]
013358E3 c5fa10942440010000 vmovss xmm2, dword ptr [rsp + 0x140]
013358EC c5fa10b42490000000 vmovss xmm6, dword ptr [rsp + 0x90]
013358F5 c5fa10ac2400010000 vmovss xmm5, dword ptr [rsp + 0x100]
013358FE c578289424a0000000 vmovaps xmm10, xmmword ptr [rsp + 0xa0]
01335907 c57a108c24c0000000 vmovss xmm9, dword ptr [rsp + 0xc0]
01335910 49bb1000000010000000 movabs r11, 0x1000000010
0133591A 49ba0000000000010000 movabs r10, 0x10000000000
01335924 e963ddffff jmp 0x133368c
01335929 48833da7430b0900 cmp qword ptr [rip + 0x90b43a7], 0
01335931 c57a118424e0010000 vmovss dword ptr [rsp + 0x1e0], xmm8
0133593A c5fa119c24f0010000 vmovss dword ptr [rsp + 0x1f0], xmm3
01335943 c57a11bc2480010000 vmovss dword ptr [rsp + 0x180], xmm15
0133594C c57a11b42460030000 vmovss dword ptr [rsp + 0x360], xmm14
01335955 c57a11ac2420030000 vmovss dword ptr [rsp + 0x320], xmm13
0133595E c57a11a42480030000 vmovss dword ptr [rsp + 0x380], xmm12
01335967 c57a119c2400020000 vmovss dword ptr [rsp + 0x200], xmm11
01335970 c5f829bc2430010000 vmovaps xmmword ptr [rsp + 0x130], xmm7
01335979 c5fa11a42420010000 vmovss dword ptr [rsp + 0x120], xmm4
01335982 c5fa11942440010000 vmovss dword ptr [rsp + 0x140], xmm2
0133598B c5fa11b42490000000 vmovss dword ptr [rsp + 0x90], xmm6
01335994 c5fa11ac2400010000 vmovss dword ptr [rsp + 0x100], xmm5
0133599D c578299424a0000000 vmovaps xmmword ptr [rsp + 0xa0], xmm10
013359A6 c57a118c24c0000000 vmovss dword ptr [rsp + 0xc0], xmm9
013359AF 7405 je 0x13359b6
013359B1 e84aa6ccfe call 0
013359B6 64488b042500000000 mov rax, qword ptr fs:[0]
013359BF 48833d09430b0900 cmp qword ptr [rip + 0x90b4309], 0
013359C7 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
013359CE 7405 je 0x13359d5
013359D0 e82ba6ccfe call 0
013359D5 64488b042500000000 mov rax, qword ptr fs:[0]
013359DE 488d0d1b10d00a lea rcx, [rip + 0xad0101b]
013359E5 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013359EC 01c3 add ebx, eax
013359EE 800c9910 or byte ptr [rcx + rbx*4], 0x10
013359F2 48833dde420b0900 cmp qword ptr [rip + 0x90b42de], 0
013359FA 7405 je 0x1335a01
013359FC e8ffa5ccfe call 0
01335A01 64488b042500000000 mov rax, qword ptr fs:[0]
01335A0A 48833dbe420b0900 cmp qword ptr [rip + 0x90b42be], 0
01335A12 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
01335A19 7405 je 0x1335a20
01335A1B e8e0a5ccfe call 0
01335A20 64488b042500000000 mov rax, qword ptr fs:[0]
01335A29 488d0dd00fd00a lea rcx, [rip + 0xad00fd0]
01335A30 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01335A37 01c3 add ebx, eax
01335A39 804c991410 or byte ptr [rcx + rbx*4 + 0x14], 0x10
01335A3E 48833d92420b0900 cmp qword ptr [rip + 0x90b4292], 0
01335A46 7405 je 0x1335a4d
01335A48 e8b3a5ccfe call 0
01335A4D 64488b042500000000 mov rax, qword ptr fs:[0]
01335A56 48833d72420b0900 cmp qword ptr [rip + 0x90b4272], 0
01335A5E 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
01335A65 7405 je 0x1335a6c
01335A67 e894a5ccfe call 0
01335A6C 64488b042500000000 mov rax, qword ptr fs:[0]
01335A75 488d0d840fd00a lea rcx, [rip + 0xad00f84]
01335A7C c57a108c24c0000000 vmovss xmm9, dword ptr [rsp + 0xc0]
01335A85 c578289424a0000000 vmovaps xmm10, xmmword ptr [rsp + 0xa0]
01335A8E c5fa10ac2400010000 vmovss xmm5, dword ptr [rsp + 0x100]
01335A97 c5fa10b42490000000 vmovss xmm6, dword ptr [rsp + 0x90]
01335AA0 c5fa10942440010000 vmovss xmm2, dword ptr [rsp + 0x140]
01335AA9 c5fa10a42420010000 vmovss xmm4, dword ptr [rsp + 0x120]
01335AB2 c5f828bc2430010000 vmovaps xmm7, xmmword ptr [rsp + 0x130]
01335ABB c57a109c2400020000 vmovss xmm11, dword ptr [rsp + 0x200]
01335AC4 c57a10a42480030000 vmovss xmm12, dword ptr [rsp + 0x380]
01335ACD c57a10ac2420030000 vmovss xmm13, dword ptr [rsp + 0x320]
01335AD6 c57a10b42460030000 vmovss xmm14, dword ptr [rsp + 0x360]
01335ADF c57a10bc2480010000 vmovss xmm15, dword ptr [rsp + 0x180]
01335AE8 c5fa109c24f0010000 vmovss xmm3, dword ptr [rsp + 0x1f0]
01335AF1 c57a108424e0010000 vmovss xmm8, dword ptr [rsp + 0x1e0]
01335AFA 49ba0000000000010000 movabs r10, 0x10000000000
01335B04 49bb1000000010000000 movabs r11, 0x1000000010
01335B0E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01335B15 01c3 add ebx, eax
01335B17 804c992810 or byte ptr [rcx + rbx*4 + 0x28], 0x10
01335B1C e9b8dbffff jmp 0x13336d9
01335B21 c5fa111424 vmovss dword ptr [rsp], xmm2
01335B26 c5fa115c2410 vmovss dword ptr [rsp + 0x10], xmm3
01335B2C c5fa11642420 vmovss dword ptr [rsp + 0x20], xmm4
01335B32 c5fa116c2460 vmovss dword ptr [rsp + 0x60], xmm5
01335B38 c5fa11742450 vmovss dword ptr [rsp + 0x50], xmm6
01335B3E c5fa11bc24c0000000 vmovss dword ptr [rsp + 0xc0], xmm7
01335B47 e8b4a4ccfe call 0
01335B4C 64488b042500000000 mov rax, qword ptr fs:[0]
01335B55 c5fa10bc24c0000000 vmovss xmm7, dword ptr [rsp + 0xc0]
01335B5E c5fa10742450 vmovss xmm6, dword ptr [rsp + 0x50]
01335B64 c5fa106c2460 vmovss xmm5, dword ptr [rsp + 0x60]
01335B6A c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
01335B70 c5fa105c2410 vmovss xmm3, dword ptr [rsp + 0x10]
01335B76 c5fa101424 vmovss xmm2, dword ptr [rsp]
01335B7B 49bb1000000010000000 movabs r11, 0x1000000010
01335B85 49ba0000000000010000 movabs r10, 0x10000000000
01335B8F 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01335B97 0f841bddffff je 0x13338b8
01335B9D e85ea4ccfe call 0
01335BA2 64488b042500000000 mov rax, qword ptr fs:[0]
01335BAB c5fa10bc24c0000000 vmovss xmm7, dword ptr [rsp + 0xc0]
01335BB4 c5fa10742450 vmovss xmm6, dword ptr [rsp + 0x50]
01335BBA c5fa106c2460 vmovss xmm5, dword ptr [rsp + 0x60]
01335BC0 c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
01335BC6 c5fa105c2410 vmovss xmm3, dword ptr [rsp + 0x10]
01335BCC c5fa101424 vmovss xmm2, dword ptr [rsp]
01335BD1 49bb1000000010000000 movabs r11, 0x1000000010
01335BDB 49ba0000000000010000 movabs r10, 0x10000000000
01335BE5 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01335BEC e9c3dcffff jmp 0x13338b4
01335BF1 c5fa111424 vmovss dword ptr [rsp], xmm2
01335BF6 c5fa115c2410 vmovss dword ptr [rsp + 0x10], xmm3
01335BFC c5fa11642420 vmovss dword ptr [rsp + 0x20], xmm4
01335C02 c5fa116c2460 vmovss dword ptr [rsp + 0x60], xmm5
01335C08 c5fa11742450 vmovss dword ptr [rsp + 0x50], xmm6
01335C0E c5fa11bc24c0000000 vmovss dword ptr [rsp + 0xc0], xmm7
01335C17 e8e4a3ccfe call 0
01335C1C 64488b042500000000 mov rax, qword ptr fs:[0]
01335C25 c5fa10bc24c0000000 vmovss xmm7, dword ptr [rsp + 0xc0]
01335C2E c5fa10742450 vmovss xmm6, dword ptr [rsp + 0x50]
01335C34 c5fa106c2460 vmovss xmm5, dword ptr [rsp + 0x60]
01335C3A c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
01335C40 c5fa105c2410 vmovss xmm3, dword ptr [rsp + 0x10]
01335C46 c5fa101424 vmovss xmm2, dword ptr [rsp]
01335C4B 49bb1000000010000000 movabs r11, 0x1000000010
01335C55 49ba0000000000010000 movabs r10, 0x10000000000
01335C5F 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01335C67 0f8472dcffff je 0x13338df
01335C6D e88ea3ccfe call 0
01335C72 64488b042500000000 mov rax, qword ptr fs:[0]
01335C7B c5fa10bc24c0000000 vmovss xmm7, dword ptr [rsp + 0xc0]
01335C84 c5fa10742450 vmovss xmm6, dword ptr [rsp + 0x50]
01335C8A c5fa106c2460 vmovss xmm5, dword ptr [rsp + 0x60]
01335C90 c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
01335C96 c5fa105c2410 vmovss xmm3, dword ptr [rsp + 0x10]
01335C9C c5fa101424 vmovss xmm2, dword ptr [rsp]
01335CA1 49bb1000000010000000 movabs r11, 0x1000000010
01335CAB 49ba0000000000010000 movabs r10, 0x10000000000
01335CB5 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01335CBC 4c095020 or qword ptr [rax + 0x20], r10
01335CC0 e91adcffff jmp 0x13338df
01335CC5 c5fa111424 vmovss dword ptr [rsp], xmm2
01335CCA c5fa115c2410 vmovss dword ptr [rsp + 0x10], xmm3
01335CD0 c5fa11642420 vmovss dword ptr [rsp + 0x20], xmm4
01335CD6 c5fa116c2460 vmovss dword ptr [rsp + 0x60], xmm5
01335CDC c5fa11742450 vmovss dword ptr [rsp + 0x50], xmm6
01335CE2 c5fa11bc24c0000000 vmovss dword ptr [rsp + 0xc0], xmm7
01335CEB e810a3ccfe call 0
01335CF0 c5fa10bc24c0000000 vmovss xmm7, dword ptr [rsp + 0xc0]
01335CF9 c5fa10742450 vmovss xmm6, dword ptr [rsp + 0x50]
01335CFF c5fa106c2460 vmovss xmm5, dword ptr [rsp + 0x60]
01335D05 c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
01335D0B c5fa105c2410 vmovss xmm3, dword ptr [rsp + 0x10]
01335D11 c5fa101424 vmovss xmm2, dword ptr [rsp]
01335D16 49bb1000000010000000 movabs r11, 0x1000000010
01335D20 49ba0000000000010000 movabs r10, 0x10000000000
01335D2A e9bedbffff jmp 0x13338ed
01335D2F 48833da13f0b0900 cmp qword ptr [rip + 0x90b3fa1], 0
01335D37 c5fa11bc24c0000000 vmovss dword ptr [rsp + 0xc0], xmm7
01335D40 c5fa11742450 vmovss dword ptr [rsp + 0x50], xmm6
01335D46 c5fa116c2460 vmovss dword ptr [rsp + 0x60], xmm5
01335D4C c5fa11642420 vmovss dword ptr [rsp + 0x20], xmm4
01335D52 c5fa115c2410 vmovss dword ptr [rsp + 0x10], xmm3
01335D58 c5fa111424 vmovss dword ptr [rsp], xmm2
01335D5D 7405 je 0x1335d64
01335D5F e89ca2ccfe call 0
01335D64 64488b042500000000 mov rax, qword ptr fs:[0]
01335D6D 48833d5b3f0b0900 cmp qword ptr [rip + 0x90b3f5b], 0
01335D75 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01335D7D 7405 je 0x1335d84
01335D7F e87ca2ccfe call 0
01335D84 64488b042500000000 mov rax, qword ptr fs:[0]
01335D8D 488d1d6c0cd00a lea rbx, [rip + 0xad00c6c]
01335D94 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01335D9B 4101c6 add r14d, eax
01335D9E 42800cb310 or byte ptr [rbx + r14*4], 0x10
01335DA3 48833d2d3f0b0900 cmp qword ptr [rip + 0x90b3f2d], 0
01335DAB 7405 je 0x1335db2
01335DAD e84ea2ccfe call 0
01335DB2 64488b042500000000 mov rax, qword ptr fs:[0]
01335DBB 48833d0d3f0b0900 cmp qword ptr [rip + 0x90b3f0d], 0
01335DC3 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01335DCB 7405 je 0x1335dd2
01335DCD e82ea2ccfe call 0
01335DD2 64488b042500000000 mov rax, qword ptr fs:[0]
01335DDB 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01335DE2 4101c6 add r14d, eax
01335DE5 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01335DEB 48833de53e0b0900 cmp qword ptr [rip + 0x90b3ee5], 0
01335DF3 7405 je 0x1335dfa
01335DF5 e806a2ccfe call 0
01335DFA 64488b042500000000 mov rax, qword ptr fs:[0]
01335E03 48833dc53e0b0900 cmp qword ptr [rip + 0x90b3ec5], 0
01335E0B 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01335E13 7405 je 0x1335e1a
01335E15 e8e6a1ccfe call 0
01335E1A 64488b042500000000 mov rax, qword ptr fs:[0]
01335E23 c5fa101424 vmovss xmm2, dword ptr [rsp]
01335E28 c5fa105c2410 vmovss xmm3, dword ptr [rsp + 0x10]
01335E2E c5fa10642420 vmovss xmm4, dword ptr [rsp + 0x20]
01335E34 c5fa106c2460 vmovss xmm5, dword ptr [rsp + 0x60]
01335E3A c5fa10742450 vmovss xmm6, dword ptr [rsp + 0x50]
01335E40 c5fa10bc24c0000000 vmovss xmm7, dword ptr [rsp + 0xc0]
01335E49 49ba0000000000010000 movabs r10, 0x10000000000
01335E53 49bb1000000010000000 movabs r11, 0x1000000010
01335E5D 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01335E64 4101c6 add r14d, eax
01335E67 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
01335E6D e9c8daffff jmp 0x133393a
01335E72 c5fa111424 vmovss dword ptr [rsp], xmm2
01335E77 e884a1ccfe call 0
01335E7C 64488b042500000000 mov rax, qword ptr fs:[0]
01335E85 c5fa101424 vmovss xmm2, dword ptr [rsp]
01335E8A 49bb1000000010000000 movabs r11, 0x1000000010
01335E94 49ba0000000000010000 movabs r10, 0x10000000000
01335E9E 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
01335EA6 0f842bdbffff je 0x13339d7
01335EAC e84fa1ccfe call 0
01335EB1 64488b042500000000 mov rax, qword ptr fs:[0]
01335EBA c5fa101424 vmovss xmm2, dword ptr [rsp]
01335EBF 49bb1000000010000000 movabs r11, 0x1000000010
01335EC9 49ba0000000000010000 movabs r10, 0x10000000000
01335ED3 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
01335EDA e9f4daffff jmp 0x13339d3
01335EDF c5fa111424 vmovss dword ptr [rsp], xmm2
01335EE4 e817a1ccfe call 0
01335EE9 64488b042500000000 mov rax, qword ptr fs:[0]
01335EF2 c5fa101424 vmovss xmm2, dword ptr [rsp]
01335EF7 49bb1000000010000000 movabs r11, 0x1000000010
01335F01 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
01335F09 0f84efdaffff je 0x13339fe
01335F0F e8eca0ccfe call 0
01335F14 64488b042500000000 mov rax, qword ptr fs:[0]
01335F1D c5fa101424 vmovss xmm2, dword ptr [rsp]
01335F22 49bb1000000010000000 movabs r11, 0x1000000010
01335F2C 49ba0000000000010000 movabs r10, 0x10000000000
01335F36 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01335F3D 4c095020 or qword ptr [rax + 0x20], r10
01335F41 e9b8daffff jmp 0x13339fe
01335F46 c5fa111424 vmovss dword ptr [rsp], xmm2
01335F4B e8b0a0ccfe call 0
01335F50 c5fa101424 vmovss xmm2, dword ptr [rsp]
01335F55 49bb1000000010000000 movabs r11, 0x1000000010
01335F5F e9a8daffff jmp 0x1333a0c
01335F64 48833d6c3d0b0900 cmp qword ptr [rip + 0x90b3d6c], 0
01335F6C c5fa111424 vmovss dword ptr [rsp], xmm2
01335F71 7405 je 0x1335f78
01335F73 e888a0ccfe call 0
01335F78 64488b042500000000 mov rax, qword ptr fs:[0]
01335F81 48833d473d0b0900 cmp qword ptr [rip + 0x90b3d47], 0
01335F89 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01335F91 7405 je 0x1335f98
01335F93 e868a0ccfe call 0
01335F98 64488b042500000000 mov rax, qword ptr fs:[0]
01335FA1 488d1d580ad00a lea rbx, [rip + 0xad00a58]
01335FA8 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01335FAF 4101c6 add r14d, eax
01335FB2 42800cb310 or byte ptr [rbx + r14*4], 0x10
01335FB7 48833d193d0b0900 cmp qword ptr [rip + 0x90b3d19], 0
01335FBF 7405 je 0x1335fc6
01335FC1 e83aa0ccfe call 0
01335FC6 64488b042500000000 mov rax, qword ptr fs:[0]
01335FCF 48833df93c0b0900 cmp qword ptr [rip + 0x90b3cf9], 0
01335FD7 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01335FDF 7405 je 0x1335fe6
01335FE1 e81aa0ccfe call 0
01335FE6 64488b042500000000 mov rax, qword ptr fs:[0]
01335FEF 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01335FF6 4101c6 add r14d, eax
01335FF9 42804cb31410 or byte ptr [rbx + r14*4 + 0x14], 0x10
01335FFF 48833dd13c0b0900 cmp qword ptr [rip + 0x90b3cd1], 0
01336007 7405 je 0x133600e
01336009 e8f29fccfe call 0
0133600E 64488b042500000000 mov rax, qword ptr fs:[0]
01336017 48833db13c0b0900 cmp qword ptr [rip + 0x90b3cb1], 0
0133601F 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
01336027 7405 je 0x133602e
01336029 e8d29fccfe call 0
0133602E 64488b042500000000 mov rax, qword ptr fs:[0]
01336037 c5fa101424 vmovss xmm2, dword ptr [rsp]
0133603C 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01336043 4101c6 add r14d, eax
01336046 42804cb32810 or byte ptr [rbx + r14*4 + 0x28], 0x10
0133604C e908daffff jmp 0x1333a59
01336051 e8aa9fccfe call 0
01336056 e8a59fccfe call 0
0133605B e8a09fccfe call 0
01336060 e911daffff jmp 0x1333a76
01336065 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
0133606F 4889df mov rdi, rbx
01336072 41b881000000 mov r8d, 0x81
01336078 31f6 xor esi, esi
0133607A c6832421010001 mov byte ptr [rbx + 0x12124], 1
01336081 e80a98f0fe call 0x23f890
01336086 e928daffff jmp 0x1333ab3
0133608B e8709fccfe call 0
01336090 64488b042500000000 mov rax, qword ptr fs:[0]
01336099 48b90000000000010000 movabs rcx, 0x10000000000
013360A3 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
013360AB 0f846ddaffff je 0x1333b1e
013360B1 e84a9fccfe call 0
013360B6 64488b042500000000 mov rax, qword ptr fs:[0]
013360BF 48b90000000000010000 movabs rcx, 0x10000000000
013360C9 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
013360D0 e945daffff jmp 0x1333b1a
013360D5 e8269fccfe call 0
013360DA 64488b042500000000 mov rax, qword ptr fs:[0]
013360E3 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
013360EB 0f8454daffff je 0x1333b45
013360F1 e80a9fccfe call 0
013360F6 64488b042500000000 mov rax, qword ptr fs:[0]
013360FF 48b90000000000010000 movabs rcx, 0x10000000000
01336109 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
01336110 48094820 or qword ptr [rax + 0x20], rcx
01336114 e92cdaffff jmp 0x1333b45
01336119 e8e29eccfe call 0
0133611E e930daffff jmp 0x1333b53
01336123 48833dad3b0b0900 cmp qword ptr [rip + 0x90b3bad], 0
0133612B 7405 je 0x1336132
0133612D e8ce9eccfe call 0
01336132 64488b042500000000 mov rax, qword ptr fs:[0]
0133613B 48833d8d3b0b0900 cmp qword ptr [rip + 0x90b3b8d], 0
01336143 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0133614B 7405 je 0x1336152
0133614D e8ae9eccfe call 0
01336152 64488b042500000000 mov rax, qword ptr fs:[0]
0133615B 488d1d9e08d00a lea rbx, [rip + 0xad0089e]
01336162 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
01336169 4101c6 add r14d, eax
0133616C 42804cb30104 or byte ptr [rbx + r14*4 + 1], 4
01336172 48833d5e3b0b0900 cmp qword ptr [rip + 0x90b3b5e], 0
0133617A 7405 je 0x1336181
0133617C e87f9eccfe call 0
01336181 64488b042500000000 mov rax, qword ptr fs:[0]
0133618A 48833d3e3b0b0900 cmp qword ptr [rip + 0x90b3b3e], 0
01336192 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0133619A 7405 je 0x13361a1
0133619C e85f9eccfe call 0
013361A1 64488b042500000000 mov rax, qword ptr fs:[0]
013361AA 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013361B1 4101c6 add r14d, eax
013361B4 42804cb31504 or byte ptr [rbx + r14*4 + 0x15], 4
013361BA 48833d163b0b0900 cmp qword ptr [rip + 0x90b3b16], 0
013361C2 7405 je 0x13361c9
013361C4 e8379eccfe call 0
013361C9 64488b042500000000 mov rax, qword ptr fs:[0]
013361D2 48833df63a0b0900 cmp qword ptr [rip + 0x90b3af6], 0
013361DA 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
013361E2 7405 je 0x13361e9
013361E4 e8179eccfe call 0
013361E9 64488b042500000000 mov rax, qword ptr fs:[0]
013361F2 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
013361F9 4101c6 add r14d, eax
013361FC 42804cb32904 or byte ptr [rbx + r14*4 + 0x29], 4
01336202 e9a3d9ffff jmp 0x1333baa
01336207 e8f49dccfe call 0
0133620C e9a7d9ffff jmp 0x1333bb8
01336211 e8ea9dccfe call 0
01336216 e9abd9ffff jmp 0x1333bc6
0133621B e8e09dccfe call 0
01336220 e9bfd9ffff jmp 0x1333be4
01336225 e8d69dccfe call 0
0133622A e9eed9ffff jmp 0x1333c1d
0133622F e8cc9dccfe call 0
01336234 e8c79dccfe call 0
01336239 e8c29dccfe call 0
0133623E e934daffff jmp 0x1333c77
01336243 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
0133624D 4889df mov rdi, rbx
01336250 41b881000000 mov r8d, 0x81
01336256 31f6 xor esi, esi
01336258 c6832421010001 mov byte ptr [rbx + 0x12124], 1
0133625F e82c96f0fe call 0x23f890
01336264 e94bdaffff jmp 0x1333cb4
01336269 4889fb mov rbx, rdi
0133626C e88f9dccfe call 0
01336271 4889df mov rdi, rbx
01336274 e915deffff jmp 0x133408e
01336279 e8829dccfe call 0
0133627E e87d9dccfe call 0
01336283 e8789dccfe call 0
01336288 e99de2ffff jmp 0x133452a
0133628D 48b9ffffffffffff0000 movabs rcx, 0xffffffffffff
01336297 4889df mov rdi, rbx
0133629A 41b881000000 mov r8d, 0x81
013362A0 31f6 xor esi, esi
013362A2 c6832421010001 mov byte ptr [rbx + 0x12124], 1
013362A9 e8e295f0fe call 0x23f890
013362AE e9b4e2ffff jmp 0x1334567
013362B3 c5fa104128 vmovss xmm0, dword ptr [rcx + 0x28]
013362B8 c5f1efc9 vpxor xmm1, xmm1, xmm1
013362BC c5fa5fc1 vmaxss xmm0, xmm0, xmm1
013362C0 c5fa59d0 vmulss xmm2, xmm0, xmm0
013362C4 e9d1d6ffff jmp 0x133399a
