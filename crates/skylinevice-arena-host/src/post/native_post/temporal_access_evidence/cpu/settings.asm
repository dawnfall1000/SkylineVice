062ECF50: 488b0d4182dc06 mov rcx, qword ptr [rip + 0x6dc8241]
062ECF57: 0fb7054282dc06 movzx eax, word ptr [rip + 0x6dc8242]
062ECF5E: 4889ce mov rsi, rcx
062ECF61: 4885c0 test rax, rax
062ECF64: 7432 je 0x62ecf98
062ECF66: 4889ce mov rsi, rcx
062ECF69: 4889c2 mov rdx, rax
062ECF6C: 4989d0 mov r8, rdx
062ECF6F: 49d1e8 shr r8, 1
062ECF72: 4d89c1 mov r9, r8
062ECF75: 4e8d54c608 lea r10, [rsi + r8*8 + 8]
062ECF7A: 49f7d1 not r9
062ECF7D: 4901d1 add r9, rdx
062ECF80: 41817af88dd85808 cmp dword ptr [r10 - 8], 0x858d88d
062ECF88: 4d0f43c8 cmovae r9, r8
062ECF8C: 490f42f2 cmovb rsi, r10
062ECF90: 4c89ca mov rdx, r9
062ECF93: 4d85c9 test r9, r9
062ECF96: 7fd4 jg 0x62ecf6c
062ECF98: c5fa10876c010000 vmovss xmm0, dword ptr [rdi + 0x16c]
062ECFA0: 488d14c1 lea rdx, [rcx + rax*8]
062ECFA4: 4839d6 cmp rsi, rdx
062ECFA7: 7408 je 0x62ecfb1
062ECFA9: 813e8dd85808 cmp dword ptr [rsi], 0x858d88d
062ECFAF: 7447 je 0x62ecff8
062ECFB1: 4889ce mov rsi, rcx
062ECFB4: 4885c0 test rax, rax
062ECFB7: 7432 je 0x62ecfeb
062ECFB9: 4889ce mov rsi, rcx
062ECFBC: 4989c0 mov r8, rax
062ECFBF: 4d89c1 mov r9, r8
062ECFC2: 49d1e9 shr r9, 1
062ECFC5: 4d89ca mov r10, r9
062ECFC8: 4e8d5cce08 lea r11, [rsi + r9*8 + 8]
062ECFCD: 49f7d2 not r10
062ECFD0: 4d01c2 add r10, r8
062ECFD3: 41817bf8ea39eb08 cmp dword ptr [r11 - 8], 0x8eb39ea
062ECFDB: 4d0f43d1 cmovae r10, r9
062ECFDF: 490f42f3 cmovb rsi, r11
062ECFE3: 4d89d0 mov r8, r10
062ECFE6: 4d85d2 test r10, r10
062ECFE9: 7fd4 jg 0x62ecfbf
062ECFEB: 4839d6 cmp rsi, rdx
062ECFEE: 740d je 0x62ecffd
062ECFF0: 813eea39eb08 cmp dword ptr [rsi], 0x8eb39ea
062ECFF6: 7505 jne 0x62ecffd
062ECFF8: c5fa104604 vmovss xmm0, dword ptr [rsi + 4]
062ECFFD: 4889ce mov rsi, rcx
062ED000: c5fa11876c010000 vmovss dword ptr [rdi + 0x16c], xmm0
062ED008: 4885c0 test rax, rax
062ED00B: 7432 je 0x62ed03f
062ED00D: 4889ce mov rsi, rcx
062ED010: 4989c0 mov r8, rax
062ED013: 4d89c1 mov r9, r8
062ED016: 49d1e9 shr r9, 1
062ED019: 4d89ca mov r10, r9
062ED01C: 4e8d5cce08 lea r11, [rsi + r9*8 + 8]
062ED021: 49f7d2 not r10
062ED024: 4d01c2 add r10, r8
062ED027: 41817bf8a76c155e cmp dword ptr [r11 - 8], 0x5e156ca7
062ED02F: 4d0f43d1 cmovae r10, r9
062ED033: 490f42f3 cmovb rsi, r11
062ED037: 4d89d0 mov r8, r10
062ED03A: 4d85d2 test r10, r10
062ED03D: 7fd4 jg 0x62ed013
062ED03F: c5fa108770010000 vmovss xmm0, dword ptr [rdi + 0x170]
062ED047: 4839d6 cmp rsi, rdx
062ED04A: 7408 je 0x62ed054
062ED04C: 813ea76c155e cmp dword ptr [rsi], 0x5e156ca7
062ED052: 7447 je 0x62ed09b
062ED054: 4889ce mov rsi, rcx
062ED057: 4885c0 test rax, rax
062ED05A: 7432 je 0x62ed08e
062ED05C: 4889ce mov rsi, rcx
062ED05F: 4989c0 mov r8, rax
062ED062: 4d89c1 mov r9, r8
062ED065: 49d1e9 shr r9, 1
062ED068: 4d89ca mov r10, r9
062ED06B: 4e8d5cce08 lea r11, [rsi + r9*8 + 8]
062ED070: 49f7d2 not r10
062ED073: 4d01c2 add r10, r8
062ED076: 41817bf8d56b9c68 cmp dword ptr [r11 - 8], 0x689c6bd5
062ED07E: 4d0f43d1 cmovae r10, r9
062ED082: 490f42f3 cmovb rsi, r11
062ED086: 4d89d0 mov r8, r10
062ED089: 4d85d2 test r10, r10
062ED08C: 7fd4 jg 0x62ed062
062ED08E: 4839d6 cmp rsi, rdx
062ED091: 740d je 0x62ed0a0
062ED093: 813ed56b9c68 cmp dword ptr [rsi], 0x689c6bd5
062ED099: 7505 jne 0x62ed0a0
062ED09B: c5fa104604 vmovss xmm0, dword ptr [rsi + 4]
062ED0A0: 4889ce mov rsi, rcx
062ED0A3: c5fa118770010000 vmovss dword ptr [rdi + 0x170], xmm0
062ED0AB: 4885c0 test rax, rax
062ED0AE: 7432 je 0x62ed0e2
062ED0B0: 4889ce mov rsi, rcx
062ED0B3: 4989c0 mov r8, rax
062ED0B6: 4d89c1 mov r9, r8
062ED0B9: 49d1e9 shr r9, 1
062ED0BC: 4d89ca mov r10, r9
062ED0BF: 4e8d5cce08 lea r11, [rsi + r9*8 + 8]
062ED0C4: 49f7d2 not r10
062ED0C7: 4d01c2 add r10, r8
062ED0CA: 41817bf83b285ba7 cmp dword ptr [r11 - 8], 0xa75b283b
062ED0D2: 4d0f43d1 cmovae r10, r9
062ED0D6: 490f42f3 cmovb rsi, r11
062ED0DA: 4d89d0 mov r8, r10
062ED0DD: 4d85d2 test r10, r10
062ED0E0: 7fd4 jg 0x62ed0b6
062ED0E2: 4839d6 cmp rsi, rdx
062ED0E5: 7408 je 0x62ed0ef
062ED0E7: 813e3b285ba7 cmp dword ptr [rsi], 0xa75b283b
062ED0ED: 744b je 0x62ed13a
062ED0EF: 4889ce mov rsi, rcx
062ED0F2: 4885c0 test rax, rax
062ED0F5: 7432 je 0x62ed129
062ED0F7: 4889ce mov rsi, rcx
062ED0FA: 4989c0 mov r8, rax
062ED0FD: 4d89c1 mov r9, r8
062ED100: 49d1e9 shr r9, 1
062ED103: 4d89ca mov r10, r9
062ED106: 4e8d5cce08 lea r11, [rsi + r9*8 + 8]
062ED10B: 49f7d2 not r10
062ED10E: 4d01c2 add r10, r8
062ED111: 41817bf85c1f3aac cmp dword ptr [r11 - 8], 0xac3a1f5c
062ED119: 4d0f43d1 cmovae r10, r9
062ED11D: 490f42f3 cmovb rsi, r11
062ED121: 4d89d0 mov r8, r10
062ED124: 4d85d2 test r10, r10
062ED127: 7fd4 jg 0x62ed0fd
062ED129: c5f857c0 vxorps xmm0, xmm0, xmm0
062ED12D: 4839d6 cmp rsi, rdx
062ED130: 740d je 0x62ed13f
062ED132: 813e5c1f3aac cmp dword ptr [rsi], 0xac3a1f5c
062ED138: 7505 jne 0x62ed13f
062ED13A: c5fa104604 vmovss xmm0, dword ptr [rsi + 4]
062ED13F: 4889ce mov rsi, rcx
062ED142: 4885c0 test rax, rax
062ED145: 7432 je 0x62ed179
062ED147: 4889ce mov rsi, rcx
062ED14A: 4989c0 mov r8, rax
062ED14D: 4d89c1 mov r9, r8
062ED150: 49d1e9 shr r9, 1
062ED153: 4d89ca mov r10, r9
062ED156: 4e8d5cce08 lea r11, [rsi + r9*8 + 8]
062ED15B: 49f7d2 not r10
062ED15E: 4d01c2 add r10, r8
062ED161: 41817bf8ad690291 cmp dword ptr [r11 - 8], 0x910269ad
062ED169: 4d0f43d1 cmovae r10, r9
062ED16D: 490f42f3 cmovb rsi, r11
062ED171: 4d89d0 mov r8, r10
062ED174: 4d85d2 test r10, r10
062ED177: 7fd4 jg 0x62ed14d
062ED179: 4839d6 cmp rsi, rdx
062ED17C: 7408 je 0x62ed186
062ED17E: 813ead690291 cmp dword ptr [rsi], 0x910269ad
062ED184: 744b je 0x62ed1d1
062ED186: 4889ce mov rsi, rcx
062ED189: 4885c0 test rax, rax
062ED18C: 7432 je 0x62ed1c0
062ED18E: 4889ce mov rsi, rcx
062ED191: 4989c0 mov r8, rax
062ED194: 4d89c1 mov r9, r8
062ED197: 49d1e9 shr r9, 1
062ED19A: 4d89ca mov r10, r9
062ED19D: 4e8d5cce08 lea r11, [rsi + r9*8 + 8]
062ED1A2: 49f7d2 not r10
062ED1A5: 4d01c2 add r10, r8
062ED1A8: 41817bf859ef38d4 cmp dword ptr [r11 - 8], 0xd438ef59
062ED1B0: 4d0f43d1 cmovae r10, r9
062ED1B4: 490f42f3 cmovb rsi, r11
062ED1B8: 4d89d0 mov r8, r10
062ED1BB: 4d85d2 test r10, r10
062ED1BE: 7fd4 jg 0x62ed194
062ED1C0: c5f057c9 vxorps xmm1, xmm1, xmm1
062ED1C4: 4839d6 cmp rsi, rdx
062ED1C7: 740d je 0x62ed1d6
062ED1C9: 813e59ef38d4 cmp dword ptr [rsi], 0xd438ef59
062ED1CF: 7505 jne 0x62ed1d6
062ED1D1: c5fa104e04 vmovss xmm1, dword ptr [rsi + 4]
062ED1D6: 4889ce mov rsi, rcx
062ED1D9: 4885c0 test rax, rax
062ED1DC: 7432 je 0x62ed210
062ED1DE: 4889ce mov rsi, rcx
062ED1E1: 4989c0 mov r8, rax
062ED1E4: 4d89c1 mov r9, r8
062ED1E7: 49d1e9 shr r9, 1
062ED1EA: 4d89ca mov r10, r9
062ED1ED: 4e8d5cce08 lea r11, [rsi + r9*8 + 8]
062ED1F2: 49f7d2 not r10
062ED1F5: 4d01c2 add r10, r8
062ED1F8: 41817bf831f4ad63 cmp dword ptr [r11 - 8], 0x63adf431
062ED200: 4d0f43d1 cmovae r10, r9
062ED204: 490f42f3 cmovb rsi, r11
062ED208: 4d89d0 mov r8, r10
062ED20B: 4d85d2 test r10, r10
062ED20E: 7fd4 jg 0x62ed1e4
062ED210: 4839d6 cmp rsi, rdx
062ED213: 7408 je 0x62ed21d
062ED215: 813e31f4ad63 cmp dword ptr [rsi], 0x63adf431
062ED21B: 744b je 0x62ed268
062ED21D: 4889ce mov rsi, rcx
062ED220: 4885c0 test rax, rax
062ED223: 7432 je 0x62ed257
062ED225: 4889ce mov rsi, rcx
062ED228: 4989c0 mov r8, rax
062ED22B: 4d89c1 mov r9, r8
062ED22E: 49d1e9 shr r9, 1
062ED231: 4d89ca mov r10, r9
062ED234: 4e8d5cce08 lea r11, [rsi + r9*8 + 8]
062ED239: 49f7d2 not r10
062ED23C: 4d01c2 add r10, r8
062ED23F: 41817bf8e44b7ec2 cmp dword ptr [r11 - 8], 0xc27e4be4
062ED247: 4d0f43d1 cmovae r10, r9
062ED24B: 490f42f3 cmovb rsi, r11
062ED24F: 4d89d0 mov r8, r10
062ED252: 4d85d2 test r10, r10
062ED255: 7fd4 jg 0x62ed22b
062ED257: c5e857d2 vxorps xmm2, xmm2, xmm2
062ED25B: 4839d6 cmp rsi, rdx
062ED25E: 740d je 0x62ed26d
062ED260: 813ee44b7ec2 cmp dword ptr [rsi], 0xc27e4be4
062ED266: 7505 jne 0x62ed26d
062ED268: c5fa105604 vmovss xmm2, dword ptr [rsi + 4]
062ED26D: 4889ce mov rsi, rcx
062ED270: 4885c0 test rax, rax
062ED273: 7432 je 0x62ed2a7
062ED275: 4889ce mov rsi, rcx
062ED278: 4989c0 mov r8, rax
062ED27B: 4d89c1 mov r9, r8
062ED27E: 49d1e9 shr r9, 1
062ED281: 4d89ca mov r10, r9
062ED284: 4e8d5cce08 lea r11, [rsi + r9*8 + 8]
062ED289: 49f7d2 not r10
062ED28C: 4d01c2 add r10, r8
062ED28F: 41817bf85e68bdb5 cmp dword ptr [r11 - 8], 0xb5bd685e
062ED297: 4d0f43d1 cmovae r10, r9
062ED29B: 490f42f3 cmovb rsi, r11
062ED29F: 4d89d0 mov r8, r10
062ED2A2: 4d85d2 test r10, r10
062ED2A5: 7fd4 jg 0x62ed27b
062ED2A7: 4839d6 cmp rsi, rdx
062ED2AA: 7408 je 0x62ed2b4
062ED2AC: 813e5e68bdb5 cmp dword ptr [rsi], 0xb5bd685e
062ED2B2: 7445 je 0x62ed2f9
062ED2B4: 4889ce mov rsi, rcx
062ED2B7: 4885c0 test rax, rax
062ED2BA: 742c je 0x62ed2e8
062ED2BC: 4889c1 mov rcx, rax
062ED2BF: 48d1e9 shr rcx, 1
062ED2C2: 4989c8 mov r8, rcx
062ED2C5: 4c8d4cce08 lea r9, [rsi + rcx*8 + 8]
062ED2CA: 49f7d0 not r8
062ED2CD: 4901c0 add r8, rax
062ED2D0: 418179f858d75f88 cmp dword ptr [r9 - 8], 0x885fd758
062ED2D8: 4c0f43c1 cmovae r8, rcx
062ED2DC: 490f42f1 cmovb rsi, r9
062ED2E0: 4c89c0 mov rax, r8
062ED2E3: 4d85c0 test r8, r8
062ED2E6: 7fd4 jg 0x62ed2bc
062ED2E8: c5e057db vxorps xmm3, xmm3, xmm3
062ED2EC: 4839d6 cmp rsi, rdx
062ED2EF: 740d je 0x62ed2fe
062ED2F1: 813e58d75f88 cmp dword ptr [rsi], 0x885fd758
062ED2F7: 7505 jne 0x62ed2fe
062ED2F9: c5fa105e04 vmovss xmm3, dword ptr [rsi + 4]
062ED2FE: c5fa114734 vmovss dword ptr [rdi + 0x34], xmm0
062ED303: c5fa114f38 vmovss dword ptr [rdi + 0x38], xmm1
062ED308: c5fa11573c vmovss dword ptr [rdi + 0x3c], xmm2
062ED30D: c5fa115f40 vmovss dword ptr [rdi + 0x40], xmm3
062ED312: c3 ret
