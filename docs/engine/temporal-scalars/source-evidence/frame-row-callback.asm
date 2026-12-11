0654C590 55 push rbp
0654C591 4889e5 mov rbp, rsp
0654C594 4157 push r15
0654C596 4156 push r14
0654C598 4155 push r13
0654C59A 4154 push r12
0654C59C 53 push rbx
0654C59D 4883e4e0 and rsp, 0xffffffffffffffe0
0654C5A1 4881ec80000000 sub rsp, 0x80
0654C5A8 64488b042500000000 mov rax, qword ptr fs:[0]
0654C5B1 4889fb mov rbx, rdi
0654C5B4 80b83fefffff00 cmp byte ptr [rax - 0x10c1], 0
0654C5BB 0f8447070000 je 0x654cd08
0654C5C1 64488b042500000000 mov rax, qword ptr fs:[0]
0654C5CA 0fb78070eeffff movzx eax, word ptr [rax - 0x1190]
0654C5D1 a801 test al, 1
0654C5D3 742b je 0x654c600
0654C5D5 a820 test al, 0x20
0654C5D7 7527 jne 0x654c600
0654C5D9 64488b0c2500000000 mov rcx, qword ptr fs:[0]
0654C5E2 8b9174eeffff mov edx, dword ptr [rcx - 0x118c]
0654C5E8 c1e205 shl edx, 5
0654C5EB 83e220 and edx, 0x20
0654C5EE 4883f230 xor rdx, 0x30
0654C5F2 83bc1180eeffff00 cmp dword ptr [rcx + rdx - 0x1180], 0
0654C5FA 0f85e7060000 jne 0x654cce7
0654C600 4889df mov rdi, rbx
0654C603 e8782ac9fa call 0x11df080
0654C608 4885db test rbx, rbx
0654C60B 0f84ee060000 je 0x654ccff
0654C611 48833d7fd6e90300 cmp qword ptr [rip + 0x3e9d67f], 0
0654C619 0f851b070000 jne 0x654cd3a
0654C61F 64488b042500000000 mov rax, qword ptr fs:[0]
0654C628 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
0654C62E a806 test al, 6
0654C630 7509 jne 0x654c63b
0654C632 b958000000 mov ecx, 0x58
0654C637 a820 test al, 0x20
0654C639 7405 je 0x654c640
0654C63B b95c000000 mov ecx, 0x5c
0654C640 488d0549a91608 lea rax, [rip + 0x816a949]
0654C647 48630401 movsxd rax, dword ptr [rcx + rax]
0654C64B 488d0dfebc7707 lea rcx, [rip + 0x777bcfe]
0654C652 4869c030070000 imul rax, rax, 0x730
0654C659 c5f8108408f0000000 vmovups xmm0, xmmword ptr [rax + rcx + 0xf0]
0654C662 c5f85c93f0000000 vsubps xmm2, xmm0, xmmword ptr [rbx + 0xf0]
0654C66A 48833d5ed6e90300 cmp qword ptr [rip + 0x3e9d65e], 0
0654C672 0f85ac060000 jne 0x654cd24
0654C678 64488b042500000000 mov rax, qword ptr fs:[0]
0654C681 48bb0000000000010000 movabs rbx, 0x10000000000
0654C68B 80b808fcffff00 cmp byte ptr [rax - 0x3f8], 0
0654C692 0f84c7010000 je 0x654c85f
0654C698 48833d20d6e90300 cmp qword ptr [rip + 0x3e9d620], 0
0654C6A0 0f85c8060000 jne 0x654cd6e
0654C6A6 64488b042500000000 mov rax, qword ptr fs:[0]
0654C6AF 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0654C6B6 4885c0 test rax, rax
0654C6B9 7404 je 0x654c6bf
0654C6BB 48095820 or qword ptr [rax + 0x20], rbx
0654C6BF 48833da1d6e90300 cmp qword ptr [rip + 0x3e9d6a1], 0
0654C6C7 0f85e9060000 jne 0x654cdb6
0654C6CD 64488b042500000000 mov rax, qword ptr fs:[0]
0654C6D6 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0654C6DD 4885c0 test rax, rax
0654C6E0 7404 je 0x654c6e6
0654C6E2 48095820 or qword ptr [rax + 0x20], rbx
0654C6E6 48833de2d5e90300 cmp qword ptr [rip + 0x3e9d5e2], 0
0654C6EE 0f850a070000 jne 0x654cdfe
0654C6F4 64488b042500000000 mov rax, qword ptr fs:[0]
0654C6FD 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654C704 4883f801 cmp rax, 1
0654C708 0f8506070000 jne 0x654ce14
0654C70E 48833dc2d5e90300 cmp qword ptr [rip + 0x3e9d5c2], 0
0654C716 0f853e070000 jne 0x654ce5a
0654C71C 64488b0c2500000000 mov rcx, qword ptr fs:[0]
0654C725 48833da3d5e90300 cmp qword ptr [rip + 0x3e9d5a3], 0
0654C72D 0fb699bcfeffff movzx ebx, byte ptr [rcx - 0x144]
0654C734 0f85ae070000 jne 0x654cee8
0654C73A 4801d8 add rax, rbx
0654C73D 488d0dbca2ae05 lea rcx, [rip + 0x5aea2bc]
0654C744 804c810108 or byte ptr [rcx + rax*4 + 1], 8
0654C749 804c811508 or byte ptr [rcx + rax*4 + 0x15], 8
0654C74E 488d0daba2ae05 lea rcx, [rip + 0x5aea2ab]
0654C755 804c812908 or byte ptr [rcx + rax*4 + 0x29], 8
0654C75A 48833d76d5e90300 cmp qword ptr [rip + 0x3e9d576], 0
0654C762 0f85ec070000 jne 0x654cf54
0654C768 64488b042500000000 mov rax, qword ptr fs:[0]
0654C771 48833d57d5e90300 cmp qword ptr [rip + 0x3e9d557], 0
0654C779 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0654C780 0f85e4070000 jne 0x654cf6a
0654C786 64488b042500000000 mov rax, qword ptr fs:[0]
0654C78F c5fa16c2 vmovshdup xmm0, xmm2
0654C793 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654C79A 4801d8 add rax, rbx
0654C79D 488d1d9c99ae05 lea rbx, [rip + 0x5ae999c]
0654C7A4 488d04c0 lea rax, [rax + rax*8]
0654C7A8 c1e005 shl eax, 5
0654C7AB 48833d25d5e90300 cmp qword ptr [rip + 0x3e9d525], 0
0654C7B3 c5fa11541854 vmovss dword ptr [rax + rbx + 0x54], xmm2
0654C7B9 0f85c1070000 jne 0x654cf80
0654C7BF 64488b042500000000 mov rax, qword ptr fs:[0]
0654C7C8 48833d00d5e90300 cmp qword ptr [rip + 0x3e9d500], 0
0654C7D0 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654C7D8 0f85c4070000 jne 0x654cfa2
0654C7DE 64488b042500000000 mov rax, qword ptr fs:[0]
0654C7E7 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654C7EE 4c01f0 add rax, r14
0654C7F1 488d04c0 lea rax, [rax + rax*8]
0654C7F5 c1e005 shl eax, 5
0654C7F8 48833dd8d4e90300 cmp qword ptr [rip + 0x3e9d4d8], 0
0654C800 c5fa11441858 vmovss dword ptr [rax + rbx + 0x58], xmm0
0654C806 c5e9c6c201 vshufpd xmm0, xmm2, xmm2, 1
0654C80B 0f85b3070000 jne 0x654cfc4
0654C811 64488b042500000000 mov rax, qword ptr fs:[0]
0654C81A 48833daed4e90300 cmp qword ptr [rip + 0x3e9d4ae], 0
0654C822 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654C82A 0f85aa070000 jne 0x654cfda
0654C830 64488b042500000000 mov rax, qword ptr fs:[0]
0654C839 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654C840 4c01f0 add rax, r14
0654C843 488d04c0 lea rax, [rax + rax*8]
0654C847 c1e005 shl eax, 5
0654C84A c5fa1144185c vmovss dword ptr [rax + rbx + 0x5c], xmm0
0654C850 488d65d8 lea rsp, [rbp - 0x28]
0654C854 5b pop rbx
0654C855 415c pop r12
0654C857 415d pop r13
0654C859 415e pop r14
0654C85B 415f pop r15
0654C85D 5d pop rbp
0654C85E c3 ret
0654C85F c4e27d181dd41a7303 vbroadcastss ymm3, dword ptr [rip + 0x3731ad4]
0654C868 488b0d51d4e903 mov rcx, qword ptr [rip + 0x3e9d451]
0654C86F 488b15f2d4e903 mov rdx, qword ptr [rip + 0x3e9d4f2]
0654C876 4c8b2d53d4e903 mov r13, qword ptr [rip + 0x3e9d453]
0654C87D 488b3554d4e903 mov rsi, qword ptr [rip + 0x3e9d454]
0654C884 c5e9c6ca01 vshufpd xmm1, xmm2, xmm2, 1
0654C889 41be5c000000 mov r14d, 0x5c
0654C88F 4c8d3daa98ae05 lea r15, [rip + 0x5ae98aa]
0654C896 49bc0008000000080000 movabs r12, 0x80000000800
0654C8A0 4885c9 test rcx, rcx
0654C8A3 0f85b2000000 jne 0x654c95b
0654C8A9 64488b042500000000 mov rax, qword ptr fs:[0]
0654C8B2 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0654C8B9 4885c0 test rax, rax
0654C8BC 7404 je 0x654c8c2
0654C8BE 48095820 or qword ptr [rax + 0x20], rbx
0654C8C2 4885d2 test rdx, rdx
0654C8C5 0f8526010000 jne 0x654c9f1
0654C8CB 64488b042500000000 mov rax, qword ptr fs:[0]
0654C8D4 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0654C8DB 4885c0 test rax, rax
0654C8DE 0f859e010000 jne 0x654ca82
0654C8E4 4d85ed test r13, r13
0654C8E7 0f859e010000 jne 0x654ca8b
0654C8ED 64488b042500000000 mov rax, qword ptr fs:[0]
0654C8F6 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654C8FD 4883f801 cmp rax, 1
0654C901 0f84c7010000 je 0x654cace
0654C907 c5e45605f1a0ae05 vorps ymm0, ymm3, ymmword ptr [rip + 0x5aea0f1]
0654C90F c5fc1105e9a0ae05 vmovups ymmword ptr [rip + 0x5aea0e9], ymm0
0654C917 c5e0560501a1ae05 vorps xmm0, xmm3, xmmword ptr [rip + 0x5aea101]
0654C91F c5f81105f9a0ae05 vmovups xmmword ptr [rip + 0x5aea0f9], xmm0
0654C927 4c092502a1ae05 or qword ptr [rip + 0x5aea102], r12
0654C92E 800d04a1ae0508 or byte ptr [rip + 0x5aea104], 8
0654C935 c4817813543ef8 vmovlps qword ptr [r14 + r15 - 8], xmm2
0654C93C c4817a110c3e vmovss dword ptr [r14 + r15], xmm1
0654C942 4981c620010000 add r14, 0x120
0654C949 4981fefc050000 cmp r14, 0x5fc
0654C950 0f854affffff jne 0x654c8a0
0654C956 e9f5feffff jmp 0x654c850
0654C95B c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0654C961 c5f9294c2430 vmovapd xmmword ptr [rsp + 0x30], xmm1
0654C967 c5fc295c2440 vmovaps ymmword ptr [rsp + 0x40], ymm3
0654C96D e88e36abf9 call 0
0654C972 64488b042500000000 mov rax, qword ptr fs:[0]
0654C97B c5fc285c2440 vmovaps ymm3, ymmword ptr [rsp + 0x40]
0654C981 c5f9284c2430 vmovapd xmm1, xmmword ptr [rsp + 0x30]
0654C987 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654C98D 488b3544d3e903 mov rsi, qword ptr [rip + 0x3e9d344]
0654C994 488b15cdd3e903 mov rdx, qword ptr [rip + 0x3e9d3cd]
0654C99B 488b0d1ed3e903 mov rcx, qword ptr [rip + 0x3e9d31e]
0654C9A2 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0654C9AA 0f8412ffffff je 0x654c8c2
0654C9B0 e84b36abf9 call 0
0654C9B5 64488b042500000000 mov rax, qword ptr fs:[0]
0654C9BE c5fc285c2440 vmovaps ymm3, ymmword ptr [rsp + 0x40]
0654C9C4 c5f9284c2430 vmovapd xmm1, xmmword ptr [rsp + 0x30]
0654C9CA c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654C9D0 488b3501d3e903 mov rsi, qword ptr [rip + 0x3e9d301]
0654C9D7 488b158ad3e903 mov rdx, qword ptr [rip + 0x3e9d38a]
0654C9DE 488b0ddbd2e903 mov rcx, qword ptr [rip + 0x3e9d2db]
0654C9E5 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0654C9EC e9cdfeffff jmp 0x654c8be
0654C9F1 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0654C9F7 c5f9294c2430 vmovapd xmmword ptr [rsp + 0x30], xmm1
0654C9FD c5fc295c2440 vmovaps ymmword ptr [rsp + 0x40], ymm3
0654CA03 e8f835abf9 call 0
0654CA08 64488b042500000000 mov rax, qword ptr fs:[0]
0654CA11 c5fc285c2440 vmovaps ymm3, ymmword ptr [rsp + 0x40]
0654CA17 c5f9284c2430 vmovapd xmm1, xmmword ptr [rsp + 0x30]
0654CA1D c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CA23 488b35aed2e903 mov rsi, qword ptr [rip + 0x3e9d2ae]
0654CA2A 488b1537d3e903 mov rdx, qword ptr [rip + 0x3e9d337]
0654CA31 488b0d88d2e903 mov rcx, qword ptr [rip + 0x3e9d288]
0654CA38 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0654CA40 0f849efeffff je 0x654c8e4
0654CA46 e8b535abf9 call 0
0654CA4B 64488b042500000000 mov rax, qword ptr fs:[0]
0654CA54 c5fc285c2440 vmovaps ymm3, ymmword ptr [rsp + 0x40]
0654CA5A c5f9284c2430 vmovapd xmm1, xmmword ptr [rsp + 0x30]
0654CA60 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CA66 488b356bd2e903 mov rsi, qword ptr [rip + 0x3e9d26b]
0654CA6D 488b15f4d2e903 mov rdx, qword ptr [rip + 0x3e9d2f4]
0654CA74 488b0d45d2e903 mov rcx, qword ptr [rip + 0x3e9d245]
0654CA7B 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0654CA82 48095820 or qword ptr [rax + 0x20], rbx
0654CA86 e959feffff jmp 0x654c8e4
0654CA8B c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0654CA91 c5f9294c2430 vmovapd xmmword ptr [rsp + 0x30], xmm1
0654CA97 c5fc295c2440 vmovaps ymmword ptr [rsp + 0x40], ymm3
0654CA9D e85e35abf9 call 0
0654CAA2 c5fc285c2440 vmovaps ymm3, ymmword ptr [rsp + 0x40]
0654CAA8 c5f9284c2430 vmovapd xmm1, xmmword ptr [rsp + 0x30]
0654CAAE c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CAB4 488b351dd2e903 mov rsi, qword ptr [rip + 0x3e9d21d]
0654CABB 488b15a6d2e903 mov rdx, qword ptr [rip + 0x3e9d2a6]
0654CAC2 488b0df7d1e903 mov rcx, qword ptr [rip + 0x3e9d1f7]
0654CAC9 e91ffeffff jmp 0x654c8ed
0654CACE c5fc295c2440 vmovaps ymmword ptr [rsp + 0x40], ymm3
0654CAD4 c5f9294c2430 vmovapd xmmword ptr [rsp + 0x30], xmm1
0654CADA c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0654CAE0 4885f6 test rsi, rsi
0654CAE3 0f8499000000 je 0x654cb82
0654CAE9 e81235abf9 call 0
0654CAEE 64488b042500000000 mov rax, qword ptr fs:[0]
0654CAF7 0fb680bcfeffff movzx eax, byte ptr [rax - 0x144]
0654CAFE 4889442420 mov qword ptr [rsp + 0x20], rax
0654CB03 4d85ed test r13, r13
0654CB06 0f8413010000 je 0x654cc1f
0654CB0C e8ef34abf9 call 0
0654CB11 64488b042500000000 mov rax, qword ptr fs:[0]
0654CB1A 488b4c2420 mov rcx, qword ptr [rsp + 0x20]
0654CB1F 488d15da9eae05 lea rdx, [rip + 0x5ae9eda]
0654CB26 4889442428 mov qword ptr [rsp + 0x28], rax
0654CB2B 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654CB32 01c1 add ecx, eax
0654CB34 804c8a0108 or byte ptr [rdx + rcx*4 + 1], 8
0654CB39 e8c234abf9 call 0
0654CB3E 488b442428 mov rax, qword ptr [rsp + 0x28]
0654CB43 0fb680bcfeffff movzx eax, byte ptr [rax - 0x144]
0654CB4A 89442420 mov dword ptr [rsp + 0x20], eax
0654CB4E e8ad34abf9 call 0
0654CB53 488b442428 mov rax, qword ptr [rsp + 0x28]
0654CB58 488d0da19eae05 lea rcx, [rip + 0x5ae9ea1]
0654CB5F 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654CB66 03442420 add eax, dword ptr [rsp + 0x20]
0654CB6A 804c811508 or byte ptr [rcx + rax*4 + 0x15], 8
0654CB6F e88c34abf9 call 0
0654CB74 488b442428 mov rax, qword ptr [rsp + 0x28]
0654CB79 0fb680bcfeffff movzx eax, byte ptr [rax - 0x144]
0654CB80 eb76 jmp 0x654cbf8
0654CB82 4d85ed test r13, r13
0654CB85 0f8434010000 je 0x654ccbf
0654CB8B 64488b042500000000 mov rax, qword ptr fs:[0]
0654CB94 4889442428 mov qword ptr [rsp + 0x28], rax
0654CB99 0fb680bcfeffff movzx eax, byte ptr [rax - 0x144]
0654CBA0 89442420 mov dword ptr [rsp + 0x20], eax
0654CBA4 e85734abf9 call 0
0654CBA9 488b542428 mov rdx, qword ptr [rsp + 0x28]
0654CBAE 488d0d4b9eae05 lea rcx, [rip + 0x5ae9e4b]
0654CBB5 0fb68208fcffff movzx eax, byte ptr [rdx - 0x3f8]
0654CBBC 03442420 add eax, dword ptr [rsp + 0x20]
0654CBC0 804c810108 or byte ptr [rcx + rax*4 + 1], 8
0654CBC5 0fb682bcfeffff movzx eax, byte ptr [rdx - 0x144]
0654CBCC 89442420 mov dword ptr [rsp + 0x20], eax
0654CBD0 e82b34abf9 call 0
0654CBD5 488b4c2428 mov rcx, qword ptr [rsp + 0x28]
0654CBDA 488d151f9eae05 lea rdx, [rip + 0x5ae9e1f]
0654CBE1 0fb68108fcffff movzx eax, byte ptr [rcx - 0x3f8]
0654CBE8 03442420 add eax, dword ptr [rsp + 0x20]
0654CBEC 804c821508 or byte ptr [rdx + rax*4 + 0x15], 8
0654CBF1 0fb681bcfeffff movzx eax, byte ptr [rcx - 0x144]
0654CBF8 89442420 mov dword ptr [rsp + 0x20], eax
0654CBFC e8ff33abf9 call 0
0654CC01 488b442428 mov rax, qword ptr [rsp + 0x28]
0654CC06 488d0df39dae05 lea rcx, [rip + 0x5ae9df3]
0654CC0D 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654CC14 03442420 add eax, dword ptr [rsp + 0x20]
0654CC18 804c812908 or byte ptr [rcx + rax*4 + 0x29], 8
0654CC1D eb74 jmp 0x654cc93
0654CC1F 64488b042500000000 mov rax, qword ptr fs:[0]
0654CC28 488b4c2420 mov rcx, qword ptr [rsp + 0x20]
0654CC2D 488d15cc9dae05 lea rdx, [rip + 0x5ae9dcc]
0654CC34 4889442428 mov qword ptr [rsp + 0x28], rax
0654CC39 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654CC40 01c1 add ecx, eax
0654CC42 804c8a0108 or byte ptr [rdx + rcx*4 + 1], 8
0654CC47 e8b433abf9 call 0
0654CC4C 488b4c2428 mov rcx, qword ptr [rsp + 0x28]
0654CC51 488d15a89dae05 lea rdx, [rip + 0x5ae9da8]
0654CC58 0fb681bcfeffff movzx eax, byte ptr [rcx - 0x144]
0654CC5F 0fb68908fcffff movzx ecx, byte ptr [rcx - 0x3f8]
0654CC66 01c1 add ecx, eax
0654CC68 804c8a1508 or byte ptr [rdx + rcx*4 + 0x15], 8
0654CC6D e88e33abf9 call 0
0654CC72 488b4c2428 mov rcx, qword ptr [rsp + 0x28]
0654CC77 488d15829dae05 lea rdx, [rip + 0x5ae9d82]
0654CC7E 0fb681bcfeffff movzx eax, byte ptr [rcx - 0x144]
0654CC85 0fb68908fcffff movzx ecx, byte ptr [rcx - 0x3f8]
0654CC8C 01c1 add ecx, eax
0654CC8E 804c8a2908 or byte ptr [rdx + rcx*4 + 0x29], 8
0654CC93 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CC99 c5f9284c2430 vmovapd xmm1, xmmword ptr [rsp + 0x30]
0654CC9F c5fc285c2440 vmovaps ymm3, ymmword ptr [rsp + 0x40]
0654CCA5 488b0d14d0e903 mov rcx, qword ptr [rip + 0x3e9d014]
0654CCAC 488b15b5d0e903 mov rdx, qword ptr [rip + 0x3e9d0b5]
0654CCB3 488b351ed0e903 mov rsi, qword ptr [rip + 0x3e9d01e]
0654CCBA e976fcffff jmp 0x654c935
0654CCBF 64488b0c2500000000 mov rcx, qword ptr fs:[0]
0654CCC8 0fb689bcfeffff movzx ecx, byte ptr [rcx - 0x144]
0654CCCF 01c8 add eax, ecx
0654CCD1 488d0d289dae05 lea rcx, [rip + 0x5ae9d28]
0654CCD8 804c810108 or byte ptr [rcx + rax*4 + 1], 8
0654CCDD 804c811508 or byte ptr [rcx + rax*4 + 0x15], 8
0654CCE2 e931ffffff jmp 0x654cc18
0654CCE7 64488b0c2500000000 mov rcx, qword ptr fs:[0]
0654CCF0 83c820 or eax, 0x20
0654CCF3 66898170eeffff mov word ptr [rcx - 0x1190], ax
0654CCFA e901f9ffff jmp 0x654c600
0654CCFF c5e857d2 vxorps xmm2, xmm2, xmm2
0654CD03 e962f9ffff jmp 0x654c66a
0654CD08 64488b042500000000 mov rax, qword ptr fs:[0]
0654CD11 80a070eefffffe and byte ptr [rax - 0x1190], 0xfe
0654CD18 c6803fefffff01 mov byte ptr [rax - 0x10c1], 1
0654CD1F e99df8ffff jmp 0x654c5c1
0654CD24 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0654CD2A e8d132abf9 call 0
0654CD2F c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CD35 e93ef9ffff jmp 0x654c678
0654CD3A e8c132abf9 call 0
0654CD3F 64488b042500000000 mov rax, qword ptr fs:[0]
0654CD48 f68010ffffff06 test byte ptr [rax - 0xf0], 6
0654CD4F 0f85e6f8ffff jne 0x654c63b
0654CD55 e8a632abf9 call 0
0654CD5A 64488b042500000000 mov rax, qword ptr fs:[0]
0654CD63 8b8010ffffff mov eax, dword ptr [rax - 0xf0]
0654CD69 e9c4f8ffff jmp 0x654c632
0654CD6E c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0654CD74 e88732abf9 call 0
0654CD79 64488b042500000000 mov rax, qword ptr fs:[0]
0654CD82 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CD88 4883b8d8ffffff00 cmp qword ptr [rax - 0x28], 0
0654CD90 0f8429f9ffff je 0x654c6bf
0654CD96 e86532abf9 call 0
0654CD9B 64488b042500000000 mov rax, qword ptr fs:[0]
0654CDA4 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CDAA 488b80d8ffffff mov rax, qword ptr [rax - 0x28]
0654CDB1 e905f9ffff jmp 0x654c6bb
0654CDB6 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0654CDBC e83f32abf9 call 0
0654CDC1 64488b042500000000 mov rax, qword ptr fs:[0]
0654CDCA c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CDD0 4883b810fcffff00 cmp qword ptr [rax - 0x3f0], 0
0654CDD8 0f8408f9ffff je 0x654c6e6
0654CDDE e81d32abf9 call 0
0654CDE3 64488b042500000000 mov rax, qword ptr fs:[0]
0654CDEC c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CDF2 488b8010fcffff mov rax, qword ptr [rax - 0x3f0]
0654CDF9 e9e4f8ffff jmp 0x654c6e2
0654CDFE c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0654CE04 e8f731abf9 call 0
0654CE09 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CE0F e9e0f8ffff jmp 0x654c6f4
0654CE14 c4e27d18051f157303 vbroadcastss ymm0, dword ptr [rip + 0x373151f]
0654CE1D c5fc560ddb9bae05 vorps ymm1, ymm0, ymmword ptr [rip + 0x5ae9bdb]
0654CE25 48b80008000000080000 movabs rax, 0x80000000800
0654CE2F c5fc110dc99bae05 vmovups ymmword ptr [rip + 0x5ae9bc9], ymm1
0654CE37 c5f85605e19bae05 vorps xmm0, xmm0, xmmword ptr [rip + 0x5ae9be1]
0654CE3F c5f81105d99bae05 vmovups xmmword ptr [rip + 0x5ae9bd9], xmm0
0654CE47 480905e29bae05 or qword ptr [rip + 0x5ae9be2], rax
0654CE4E 800de49bae0508 or byte ptr [rip + 0x5ae9be4], 8
0654CE55 e900f9ffff jmp 0x654c75a
0654CE5A c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0654CE60 e89b31abf9 call 0
0654CE65 64488b042500000000 mov rax, qword ptr fs:[0]
0654CE6E 48833d5acee90300 cmp qword ptr [rip + 0x3e9ce5a], 0
0654CE76 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0654CE7D 0f856d010000 jne 0x654cff0
0654CE83 644c8b342500000000 mov r14, qword ptr fs:[0]
0654CE8C 4c8d3d6d9bae05 lea r15, [rip + 0x5ae9b6d]
0654CE93 410fb68608fcffff movzx eax, byte ptr [r14 - 0x3f8]
0654CE9B 01c3 add ebx, eax
0654CE9D 41804c9f0108 or byte ptr [r15 + rbx*4 + 1], 8
0654CEA3 e85831abf9 call 0
0654CEA8 410fb686bcfeffff movzx eax, byte ptr [r14 - 0x144]
0654CEB0 410fb68e08fcffff movzx ecx, byte ptr [r14 - 0x3f8]
0654CEB8 01c1 add ecx, eax
0654CEBA 41804c8f1508 or byte ptr [r15 + rcx*4 + 0x15], 8
0654CEC0 e83b31abf9 call 0
0654CEC5 410fb686bcfeffff movzx eax, byte ptr [r14 - 0x144]
0654CECD 410fb68e08fcffff movzx ecx, byte ptr [r14 - 0x3f8]
0654CED5 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CEDB 01c1 add ecx, eax
0654CEDD 41804c8f2908 or byte ptr [r15 + rcx*4 + 0x29], 8
0654CEE3 e972f8ffff jmp 0x654c75a
0654CEE8 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0654CEEE e80d31abf9 call 0
0654CEF3 644c8b342500000000 mov r14, qword ptr fs:[0]
0654CEFC 4c8d25fd9aae05 lea r12, [rip + 0x5ae9afd]
0654CF03 410fb68608fcffff movzx eax, byte ptr [r14 - 0x3f8]
0654CF0B 450fb6bebcfeffff movzx r15d, byte ptr [r14 - 0x144]
0654CF13 01c3 add ebx, eax
0654CF15 41804c9c0108 or byte ptr [r12 + rbx*4 + 1], 8
0654CF1B e8e030abf9 call 0
0654CF20 410fb68608fcffff movzx eax, byte ptr [r14 - 0x3f8]
0654CF28 410fb69ebcfeffff movzx ebx, byte ptr [r14 - 0x144]
0654CF30 4401f8 add eax, r15d
0654CF33 41804c841508 or byte ptr [r12 + rax*4 + 0x15], 8
0654CF39 e8c230abf9 call 0
0654CF3E c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CF44 410fb68608fcffff movzx eax, byte ptr [r14 - 0x3f8]
0654CF4C 4801d8 add rax, rbx
0654CF4F e9faf7ffff jmp 0x654c74e
0654CF54 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0654CF5A e8a130abf9 call 0
0654CF5F c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CF65 e9fef7ffff jmp 0x654c768
0654CF6A c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0654CF70 e88b30abf9 call 0
0654CF75 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CF7B e906f8ffff jmp 0x654c786
0654CF80 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0654CF86 c5f829442430 vmovaps xmmword ptr [rsp + 0x30], xmm0
0654CF8C e86f30abf9 call 0
0654CF91 c5f828442430 vmovaps xmm0, xmmword ptr [rsp + 0x30]
0654CF97 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CF9D e91df8ffff jmp 0x654c7bf
0654CFA2 c5f829542410 vmovaps xmmword ptr [rsp + 0x10], xmm2
0654CFA8 c5f829442430 vmovaps xmmword ptr [rsp + 0x30], xmm0
0654CFAE e84d30abf9 call 0
0654CFB3 c5f828442430 vmovaps xmm0, xmmword ptr [rsp + 0x30]
0654CFB9 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654CFBF e91af8ffff jmp 0x654c7de
0654CFC4 c5f929442410 vmovapd xmmword ptr [rsp + 0x10], xmm0
0654CFCA e83130abf9 call 0
0654CFCF c5f928442410 vmovapd xmm0, xmmword ptr [rsp + 0x10]
0654CFD5 e937f8ffff jmp 0x654c811
0654CFDA c5f929442410 vmovapd xmmword ptr [rsp + 0x10], xmm0
0654CFE0 e81b30abf9 call 0
0654CFE5 c5f928442410 vmovapd xmm0, xmmword ptr [rsp + 0x10]
0654CFEB e940f8ffff jmp 0x654c830
0654CFF0 e80b30abf9 call 0
0654CFF5 644c8b342500000000 mov r14, qword ptr fs:[0]
0654CFFE 4c8d3dfb99ae05 lea r15, [rip + 0x5ae99fb]
0654D005 410fb68608fcffff movzx eax, byte ptr [r14 - 0x3f8]
0654D00D 01c3 add ebx, eax
0654D00F 41804c9f0108 or byte ptr [r15 + rbx*4 + 1], 8
0654D015 e8e62fabf9 call 0
0654D01A 410fb69ebcfeffff movzx ebx, byte ptr [r14 - 0x144]
0654D022 e8d92fabf9 call 0
0654D027 410fb68608fcffff movzx eax, byte ptr [r14 - 0x3f8]
0654D02F 01d8 add eax, ebx
0654D031 41804c871508 or byte ptr [r15 + rax*4 + 0x15], 8
0654D037 e8c42fabf9 call 0
0654D03C 410fb69ebcfeffff movzx ebx, byte ptr [r14 - 0x144]
0654D044 e8b72fabf9 call 0
0654D049 410fb68608fcffff movzx eax, byte ptr [r14 - 0x3f8]
0654D051 c5f828542410 vmovaps xmm2, xmmword ptr [rsp + 0x10]
0654D057 01d8 add eax, ebx
0654D059 41804c872908 or byte ptr [r15 + rax*4 + 0x29], 8
0654D05F e9f6f6ffff jmp 0x654c75a
