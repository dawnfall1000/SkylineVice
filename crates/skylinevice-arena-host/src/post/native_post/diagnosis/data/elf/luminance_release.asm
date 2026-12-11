03865E40: 55 push rbp
03865E41: 4889e5 mov rbp, rsp
03865E44: 53 push rbx
03865E45: 50 push rax
03865E46: 488b1d3bdc6908 mov rbx, qword ptr [rip + 0x869dc3b]
03865E4D: 488b3d3cdc6908 mov rdi, qword ptr [rip + 0x869dc3c]
03865E54: 4885ff test rdi, rdi
03865E57: 0f85bb010000 jne 0x3866018
03865E5D: 4885db test rbx, rbx
03865E60: 0f85bc010000 jne 0x3866022
03865E66: c5f857c0 vxorps xmm0, xmm0, xmm0
03865E6A: c5f8110516dc6908 vmovups xmmword ptr [rip + 0x869dc16], xmm0
03865E72: 488b1dffdb6908 mov rbx, qword ptr [rip + 0x869dbff]
03865E79: 488b3d00dc6908 mov rdi, qword ptr [rip + 0x869dc00]
03865E80: 4885ff test rdi, rdi
03865E83: 0f85a6010000 jne 0x386602f
03865E89: 4885db test rbx, rbx
03865E8C: 0f85a7010000 jne 0x3866039
03865E92: c5f857c0 vxorps xmm0, xmm0, xmm0
03865E96: c5f81105dadb6908 vmovups xmmword ptr [rip + 0x869dbda], xmm0
03865E9E: 488b1dabd86908 mov rbx, qword ptr [rip + 0x869d8ab]
03865EA5: 488b3dacd86908 mov rdi, qword ptr [rip + 0x869d8ac]
03865EAC: 4885ff test rdi, rdi
03865EAF: 0f8591010000 jne 0x3866046
03865EB5: 4885db test rbx, rbx
03865EB8: 0f8592010000 jne 0x3866050
03865EBE: c5f857c0 vxorps xmm0, xmm0, xmm0
03865EC2: c5f8110586d86908 vmovups xmmword ptr [rip + 0x869d886], xmm0
03865ECA: 488b1d5fd86908 mov rbx, qword ptr [rip + 0x869d85f]
03865ED1: 488b3d68d86908 mov rdi, qword ptr [rip + 0x869d868]
03865ED8: 4885ff test rdi, rdi
03865EDB: 0f857c010000 jne 0x386605d
03865EE1: 4885db test rbx, rbx
03865EE4: 0f857d010000 jne 0x3866067
03865EEA: 31c0 xor eax, eax
03865EEC: 4889054dd86908 mov qword ptr [rip + 0x869d84d], rax
03865EF3: 48890536d86908 mov qword ptr [rip + 0x869d836], rax
03865EFA: 488b1d37d86908 mov rbx, qword ptr [rip + 0x869d837]
03865F01: 488b3d40d86908 mov rdi, qword ptr [rip + 0x869d840]
03865F08: 4885ff test rdi, rdi
03865F0B: 0f8563010000 jne 0x3866074
03865F11: 4885db test rbx, rbx
03865F14: 0f8564010000 jne 0x386607e
03865F1A: 31c0 xor eax, eax
03865F1C: 48890525d86908 mov qword ptr [rip + 0x869d825], rax
03865F23: 4889050ed86908 mov qword ptr [rip + 0x869d80e], rax
03865F2A: 488b3d3fd86908 mov rdi, qword ptr [rip + 0x869d83f]
03865F31: 4885ff test rdi, rdi
03865F34: 0f8551010000 jne 0x386608b
03865F3A: 488b3d1fd86908 mov rdi, qword ptr [rip + 0x869d81f]
03865F41: 4885ff test rdi, rdi
03865F44: 0f8556010000 jne 0x38660a0
03865F4A: 488b3d27d86908 mov rdi, qword ptr [rip + 0x869d827]
03865F51: 4885ff test rdi, rdi
03865F54: 0f855b010000 jne 0x38660b5
03865F5A: 488b3d07d86908 mov rdi, qword ptr [rip + 0x869d807]
03865F61: 4885ff test rdi, rdi
03865F64: 0f8560010000 jne 0x38660ca
03865F6A: 488b3d0fd86908 mov rdi, qword ptr [rip + 0x869d80f]
03865F71: 4885ff test rdi, rdi
03865F74: 0f8565010000 jne 0x38660df
03865F7A: 488b3d0fd86908 mov rdi, qword ptr [rip + 0x869d80f]
03865F81: 4885ff test rdi, rdi
03865F84: 0f856a010000 jne 0x38660f4
03865F8A: 488b3df7d76908 mov rdi, qword ptr [rip + 0x869d7f7]
03865F91: 4885ff test rdi, rdi
03865F94: 0f856f010000 jne 0x3866109
03865F9A: 488b3dffd76908 mov rdi, qword ptr [rip + 0x869d7ff]
03865FA1: 4885ff test rdi, rdi
03865FA4: 0f8574010000 jne 0x386611e
03865FAA: 488b3de7d76908 mov rdi, qword ptr [rip + 0x869d7e7]
03865FB1: 4885ff test rdi, rdi
03865FB4: 0f8579010000 jne 0x3866133
03865FBA: 488b1de7d76908 mov rbx, qword ptr [rip + 0x869d7e7]
03865FC1: 488b3de8d76908 mov rdi, qword ptr [rip + 0x869d7e8]
03865FC8: 4885ff test rdi, rdi
03865FCB: 0f8577010000 jne 0x3866148
03865FD1: 4885db test rbx, rbx
03865FD4: 0f8578010000 jne 0x3866152
03865FDA: c5f857c0 vxorps xmm0, xmm0, xmm0
03865FDE: c5f81105c2d76908 vmovups xmmword ptr [rip + 0x869d7c2], xmm0
03865FE6: 488b3db3da6908 mov rdi, qword ptr [rip + 0x869dab3]
03865FED: 4885ff test rdi, rdi
03865FF0: 0f8569010000 jne 0x386615f
03865FF6: 488b3d9bda6908 mov rdi, qword ptr [rip + 0x869da9b]
03865FFD: 4885ff test rdi, rdi
03866000: 0f856e010000 jne 0x3866174
03866006: 48c705a7d7690800000000 mov qword ptr [rip + 0x869d7a7], 0
03866011: 4883c408 add rsp, 8
03866015: 5b pop rbx
03866016: 5d pop rbp
03866017: c3 ret
03866018: e8e33e36fe call 0x1bc9f00
0386601D: e93bfeffff jmp 0x3865e5d
03866022: 4889df mov rdi, rbx
03866025: e8268d1600 call 0x39ced50
0386602A: e937feffff jmp 0x3865e66
0386602F: e8cc3e36fe call 0x1bc9f00
03866034: e950feffff jmp 0x3865e89
03866039: 4889df mov rdi, rbx
0386603C: e80f8d1600 call 0x39ced50
03866041: e94cfeffff jmp 0x3865e92
03866046: e8b53e36fe call 0x1bc9f00
0386604B: e965feffff jmp 0x3865eb5
03866050: 4889df mov rdi, rbx
03866053: e8f88c1600 call 0x39ced50
03866058: e961feffff jmp 0x3865ebe
0386605D: e89e3e36fe call 0x1bc9f00
03866062: e97afeffff jmp 0x3865ee1
03866067: 4889df mov rdi, rbx
0386606A: e8e18c1600 call 0x39ced50
0386606F: e976feffff jmp 0x3865eea
03866074: e8873e36fe call 0x1bc9f00
03866079: e993feffff jmp 0x3865f11
0386607E: 4889df mov rdi, rbx
03866081: e8ca8c1600 call 0x39ced50
03866086: e98ffeffff jmp 0x3865f1a
0386608B: e8703e36fe call 0x1bc9f00
03866090: 48c705d5d6690800000000 mov qword ptr [rip + 0x869d6d5], 0
0386609B: e99afeffff jmp 0x3865f3a
038660A0: e8cbf642fd call 0xc95770
038660A5: 48c705b0d6690800000000 mov qword ptr [rip + 0x869d6b0], 0
038660B0: e995feffff jmp 0x3865f4a
038660B5: e8463e36fe call 0x1bc9f00
038660BA: 48c705b3d6690800000000 mov qword ptr [rip + 0x869d6b3], 0
038660C5: e990feffff jmp 0x3865f5a
038660CA: e8a1f642fd call 0xc95770
038660CF: 48c7058ed6690800000000 mov qword ptr [rip + 0x869d68e], 0
038660DA: e98bfeffff jmp 0x3865f6a
038660DF: e88cf642fd call 0xc95770
038660E4: 48c70591d6690800000000 mov qword ptr [rip + 0x869d691], 0
038660EF: e986feffff jmp 0x3865f7a
038660F4: e8073e36fe call 0x1bc9f00
038660F9: 48c7058cd6690800000000 mov qword ptr [rip + 0x869d68c], 0
03866104: e981feffff jmp 0x3865f8a
03866109: e862f642fd call 0xc95770
0386610E: 48c7056fd6690800000000 mov qword ptr [rip + 0x869d66f], 0
03866119: e97cfeffff jmp 0x3865f9a
0386611E: e8dd3d36fe call 0x1bc9f00
03866123: 48c70572d6690800000000 mov qword ptr [rip + 0x869d672], 0
0386612E: e977feffff jmp 0x3865faa
03866133: e838f642fd call 0xc95770
03866138: 48c70555d6690800000000 mov qword ptr [rip + 0x869d655], 0
03866143: e972feffff jmp 0x3865fba
03866148: e8b33d36fe call 0x1bc9f00
0386614D: e97ffeffff jmp 0x3865fd1
03866152: 4889df mov rdi, rbx
03866155: e8f68b1600 call 0x39ced50
0386615A: e97bfeffff jmp 0x3865fda
0386615F: e89c3d36fe call 0x1bc9f00
03866164: 48c70531d9690800000000 mov qword ptr [rip + 0x869d931], 0
0386616F: e982feffff jmp 0x3865ff6
03866174: e8f7f542fd call 0xc95770
03866179: 48c70514d9690800000000 mov qword ptr [rip + 0x869d914], 0
03866184: e97dfeffff jmp 0x3866006
