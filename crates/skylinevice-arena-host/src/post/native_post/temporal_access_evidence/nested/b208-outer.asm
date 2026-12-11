
D:/SkylineVice/_decomp/ps5-retail/eboot.elf:	file format elf64-x86-64

Disassembly of section PT_LOAD#0:

0000000000000000:
 384295e: 80 3d db f7 b8 07 00         	cmp	byte ptr [rip + 0x7b8f7db], 0x0 # 0xb3d2140 <PT_LOAD#0+0xb3d2140>
 3842965: 75 0e                        	jne	0x3842975 <PT_LOAD#0+0x3842975>
 3842967: 80 bc 24 ce 0d 00 00 01      	cmp	byte ptr [rsp + 0xdce], 0x1
 384296f: 0f 85 e1 03 00 00            	jne	0x3842d56 <PT_LOAD#0+0x3842d56>
 3842975: 48 83 3d 43 73 ba 06 00      	cmp	qword ptr [rip + 0x6ba7343], 0x0 # 0xa3e9cc0 <PT_LOAD#0+0xa3e9cc0>
 384297d: 74 05                        	je	0x3842984 <PT_LOAD#0+0x3842984>
 384297f: e8 7c d6 7b fc               	call	0x0
 3842984: 64 48 8b 04 25 00 00 00 00   	mov	rax, qword ptr fs:[0x0]
 384298d: c5 e8 57 d2                  	vxorps	xmm2, xmm2, xmm2
 3842991: c5 fc 11 94 24 d0 14 00 00   	vmovups	ymmword ptr [rsp + 0x14d0], ymm2
 384299a: c5 fc 11 94 24 ec 14 00 00   	vmovups	ymmword ptr [rsp + 0x14ec], ymm2
 38429a3: 48 c7 84 24 0c 15 00 00 ff ff ff ff  	mov	qword ptr [rsp + 0x150c], -0x1
 38429af: c5 f9 6e 05 f9 81 eb 09      	vmovd	xmm0, dword ptr [rip + 0x9eb81f9] # 0xd6fabb0 <PT_LOAD#0+0xd6fabb0>
 38429b7: c4 e2 79 18 1d 1c 79 43 06   	vbroadcastss	xmm3, dword ptr [rip + 0x643791c] # 0x9c7a2dc <PT_LOAD#0+0x9c7a2dc>
 38429c0: 48 b9 0a d7 a3 3c 01 00 00 00	movabs	rcx, 0x13ca3d70a
 38429ca: c5 f9 6e 0d 8e c9 eb 09      	vmovd	xmm1, dword ptr [rip + 0x9ebc98e] # 0xd6ff360 <PT_LOAD#0+0xd6ff360>
 38429d2: 0f b7 35 7d 07 b9 07         	movzx	esi, word ptr [rip + 0x7b9077d] # 0xb3d3156 <PT_LOAD#0+0xb3d3156>
 38429d9: c4 e3 79 22 05 d1 81 eb 09 01	vpinsrd	xmm0, xmm0, dword ptr [rip + 0x9eb81d1], 0x1 # 0xd6fabb4 <PT_LOAD#0+0xd6fabb4>
 38429e3: c4 e3 71 22 0d 77 c9 eb 09 01	vpinsrd	xmm1, xmm1, dword ptr [rip + 0x9ebc977], 0x1 # 0xd6ff364 <PT_LOAD#0+0xd6ff364>
 38429ed: 48 8b 98 d8 ff ff ff         	mov	rbx, qword ptr [rax - 0x28]
 38429f4: 31 c0                        	xor	eax, eax
 38429f6: 48 89 84 24 14 15 00 00      	mov	qword ptr [rsp + 0x1514], rax
 38429fe: c7 84 24 1c 15 00 00 03 00 00 00     	mov	dword ptr [rsp + 0x151c], 0x3
 3842a09: c5 fc 11 94 24 20 15 00 00   	vmovups	ymmword ptr [rsp + 0x1520], ymm2
 3842a12: c5 fc 11 94 24 30 15 00 00   	vmovups	ymmword ptr [rsp + 0x1530], ymm2
 3842a1b: c5 f8 10 15 fd e4 26 06      	vmovups	xmm2, xmmword ptr [rip + 0x626e4fd] # 0x9ab0f20 <PT_LOAD#0+0x9ab0f20>
 3842a23: c5 f8 5b c0                  	vcvtdq2ps	xmm0, xmm0
 3842a27: c5 f8 11 94 24 50 15 00 00   	vmovups	xmmword ptr [rsp + 0x1550], xmm2
 3842a30: c5 f8 10 15 58 97 26 06      	vmovups	xmm2, xmmword ptr [rip + 0x6269758] # 0x9aac190 <PT_LOAD#0+0x9aac190>
 3842a38: 48 89 8c 24 60 15 00 00      	mov	qword ptr [rsp + 0x1560], rcx
 3842a40: c5 f8 11 94 24 68 15 00 00   	vmovups	xmmword ptr [rsp + 0x1568], xmm2
 3842a49: c5 e8 57 d2                  	vxorps	xmm2, xmm2, xmm2
 3842a4d: c5 f8 11 94 24 78 15 00 00   	vmovups	xmmword ptr [rsp + 0x1578], xmm2
 3842a56: c5 e0 5e d0                  	vdivps	xmm2, xmm3, xmm0
 3842a5a: 48 89 84 24 88 15 00 00      	mov	qword ptr [rsp + 0x1588], rax
 3842a62: c5 f8 16 c2                  	vmovlhps	xmm0, xmm0, xmm2        # xmm0 = xmm0[0],xmm2[0]
 3842a66: c5 f8 5b d1                  	vcvtdq2ps	xmm2, xmm1
 3842a6a: c5 f8 11 84 24 c0 14 00 00   	vmovups	xmmword ptr [rsp + 0x14c0], xmm0
 3842a73: c5 e0 5e ca                  	vdivps	xmm1, xmm3, xmm2
 3842a77: c5 f8 13 94 24 e0 14 00 00   	vmovlps	qword ptr [rsp + 0x14e0], xmm2
 3842a80: c5 f8 13 8c 24 e8 14 00 00   	vmovlps	qword ptr [rsp + 0x14e8], xmm1
 3842a89: 48 85 f6                     	test	rsi, rsi
 3842a8c: 74 35                        	je	0x3842ac3 <PT_LOAD#0+0x3842ac3>
 3842a8e: 41 89 f6                     	mov	r14d, esi
 3842a91: 48 8d 94 24 c0 14 00 00      	lea	rdx, [rsp + 0x14c0]
 3842a99: b9 d0 00 00 00               	mov	ecx, 0xd0
 3842a9e: 48 89 df                     	mov	rdi, rbx
 3842aa1: 41 c1 ee 02                  	shr	r14d, 0x2
 3842aa5: e8 76 da 84 fc               	call	0x90520 <PT_LOAD#0+0x90520>
 3842aaa: 48 89 df                     	mov	rdi, rbx
 3842aad: 4c 89 f6                     	mov	rsi, r14
 3842ab0: 48 89 c2                     	mov	rdx, rax
 3842ab3: e8 18 de 0e fd               	call	0x9308d0 <PT_LOAD#0+0x9308d0>
 3842ab8: 66 42 c7 84 73 80 70 00 00 00 00     	mov	word ptr [rbx + 2*r14 + 0x7080], 0x0
