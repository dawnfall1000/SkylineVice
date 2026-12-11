# ELF SHA256 8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a
038581AB: 833d7a9fb70700                   cmp dword ptr [rip + 0x7b79f7a], 0
038581B2: 751e                             jne 0x38581d2
038581B4: e8d7402aff                       call 0x2afc290
038581B9: 85c0                             test eax, eax
038581BB: 89056b9fb707                     mov dword ptr [rip + 0x7b79f6b], eax
038581C1: 0f95c0                           setne al
038581C4: 0a055e9fb707                     or al, byte ptr [rip + 0x7b79f5e]
038581CA: a801                             test al, 1
038581CC: 0f84b5020000                     je 0x3858487
038581D2: 8a0580f4880a                     mov al, byte ptr [rip + 0xa88f480]
038581D8: 84c0                             test al, al
038581DA: 0f8551e9ffff                     jne 0x3856b31
038581E0: 488d3d71f4880a                   lea rdi, [rip + 0xa88f471]
038581E7: e844e37005                       call 0x8f66530
038581EC: 85c0                             test eax, eax
038581EE: 0f843de9ffff                     je 0x3856b31
038581F4: e857f37005                       call 0x8f67550
038581F9: 85c0                             test eax, eax
038581FB: 488d3d56f4880a                   lea rdi, [rip + 0xa88f456]
03858202: 0f950547f4880a                   setne byte ptr [rip + 0xa88f447]
03858209: e832e37005                       call 0x8f66540
0385820E: e91ee9ffff                       jmp 0x3856b31
03858213: 833d129fb70700                   cmp dword ptr [rip + 0x7b79f12], 0
0385821A: 751e                             jne 0x385823a
0385821C: e86f402aff                       call 0x2afc290
03858221: 85c0                             test eax, eax
03858223: 8905039fb707                     mov dword ptr [rip + 0x7b79f03], eax
03858229: 0f95c0                           setne al
0385822C: 0a05f69eb707                     or al, byte ptr [rip + 0x7b79ef6]
03858232: a801                             test al, 1
03858234: 0f845d020000                     je 0x3858497
0385823A: 8a0518f4880a                     mov al, byte ptr [rip + 0xa88f418]
03858240: 84c0                             test al, al
03858242: 0f8453140000                     je 0x385969b
03858248: 803d01f4880a01                   cmp byte ptr [rip + 0xa88f401], 1
0385824F: 0f8572eaffff                     jne 0x3856cc7
03858255: f605d09eb70710                   test byte ptr [rip + 0x7b79ed0], 0x10
0385825C: 0f8525e9ffff                     jne 0x3856b87
03858262: e960eaffff                       jmp 0x3856cc7
03858267: 833dbe9eb70700                   cmp dword ptr [rip + 0x7b79ebe], 0
0385826E: 751e                             jne 0x385828e
03858270: e81b402aff                       call 0x2afc290
03858275: 85c0                             test eax, eax
03858277: 8905af9eb707                     mov dword ptr [rip + 0x7b79eaf], eax
0385827D: 0f95c0                           setne al
03858280: 0a05a29eb707                     or al, byte ptr [rip + 0x7b79ea2]
03858286: a801                             test al, 1
03858288: 0f8419020000                     je 0x38584a7
0385828E: 8a05c4f3880a                     mov al, byte ptr [rip + 0xa88f3c4]
03858294: 84c0                             test al, al
03858296: 0f8432140000                     je 0x38596ce
0385829C: 803dadf3880a01                   cmp byte ptr [rip + 0xa88f3ad], 1
038582A3: 0f85bceeffff                     jne 0x3857165
038582A9: f6057c9eb70710                   test byte ptr [rip + 0x7b79e7c], 0x10
038582B0: 0f852ceeffff                     jne 0x38570e2
038582B6: e9aaeeffff                       jmp 0x3857165
038582BB: 4881e1ffffefff                   and rcx, 0xffffffffffefffff
038582C2: e961f3ffff                       jmp 0x3857628
038582C7: c6832b22010001                   mov byte ptr [rbx + 0x1222b], 1
038582CE: 808bb423010001                   or byte ptr [rbx + 0x123b4], 1
038582D5: e9258fffff                       jmp 0x38511ff
038582DA: c6832b22010001                   mov byte ptr [rbx + 0x1222b], 1
038582E1: 808bb423010001                   or byte ptr [rbx + 0x123b4], 1
038582E8: e90797ffff                       jmp 0x38519f4
038582ED: 41c684242b22010001               mov byte ptr [r12 + 0x1222b], 1
038582F6: 41808c24b423010001               or byte ptr [r12 + 0x123b4], 1
038582FF: e9c0a1ffff                       jmp 0x38524c4
03858304: 41c684242b22010001               mov byte ptr [r12 + 0x1222b], 1
0385830D: 41808c24b423010001               or byte ptr [r12 + 0x123b4], 1
03858316: e9f95bffff                       jmp 0x384df14
0385831B: 41c684242b22010001               mov byte ptr [r12 + 0x1222b], 1
03858324: 41808c24b423010001               or byte ptr [r12 + 0x123b4], 1
0385832D: e91461ffff                       jmp 0x384e446
03858332: 41c684242b22010001               mov byte ptr [r12 + 0x1222b], 1
0385833B: 41808c24b423010001               or byte ptr [r12 + 0x123b4], 1
03858344: e94b66ffff                       jmp 0x384e994
03858349: 41c684242b22010001               mov byte ptr [r12 + 0x1222b], 1
03858352: 41808c24b423010001               or byte ptr [r12 + 0x123b4], 1
0385835B: e9ea6cffff                       jmp 0x384f04a
03858360: 41c684242b22010001               mov byte ptr [r12 + 0x1222b], 1
03858369: 41808c24b423010001               or byte ptr [r12 + 0x123b4], 1
03858372: e92277ffff                       jmp 0x384fa99
03858377: 41c684242b22010001               mov byte ptr [r12 + 0x1222b], 1
03858380: 41808c24b423010001               or byte ptr [r12 + 0x123b4], 1
03858389: e9cb8effff                       jmp 0x3851259
0385838E: 41c684242b22010001               mov byte ptr [r12 + 0x1222b], 1
03858397: 41808c24b423010001               or byte ptr [r12 + 0x123b4], 1
038583A0: e9a996ffff                       jmp 0x3851a4e
038583A5: 833d809db70700                   cmp dword ptr [rip + 0x7b79d80], 0
038583AC: 751e                             jne 0x38583cc
038583AE: e8dd3e2aff                       call 0x2afc290
038583B3: 85c0                             test eax, eax
038583B5: 8905719db707                     mov dword ptr [rip + 0x7b79d71], eax
038583BB: 0f95c0                           setne al
038583BE: 0a05649db707                     or al, byte ptr [rip + 0x7b79d64]
038583C4: a801                             test al, 1
038583C6: 0f84eb000000                     je 0x38584b7
038583CC: 8a0586f2880a                     mov al, byte ptr [rip + 0xa88f286]
038583D2: 84c0                             test al, al
038583D4: 0f844b130000                     je 0x3859725
038583DA: 803d6ff2880a01                   cmp byte ptr [rip + 0xa88f26f], 1
038583E1: 0f8573e7ffff                     jne 0x3856b5a
038583E7: f6053e9db70710                   test byte ptr [rip + 0x7b79d3e], 0x10
038583EE: e95fe7ffff                       jmp 0x3856b52
038583F3: 833d329db70700                   cmp dword ptr [rip + 0x7b79d32], 0
038583FA: 751e                             jne 0x385841a
038583FC: e88f3e2aff                       call 0x2afc290
03858401: 85c0                             test eax, eax
03858403: 8905239db707                     mov dword ptr [rip + 0x7b79d23], eax
03858409: 0f95c0                           setne al
0385840C: 0a05169db707                     or al, byte ptr [rip + 0x7b79d16]
03858412: a801                             test al, 1
03858414: 0f84ad000000                     je 0x38584c7
0385841A: 8a0538f2880a                     mov al, byte ptr [rip + 0xa88f238]
03858420: 4c8b6c2418                       mov r13, qword ptr [rsp + 0x18]
03858425: 84c0                             test al, al
03858427: 0f851e46ffff                     jne 0x384ca4b
0385842D: 488d3d24f2880a                   lea rdi, [rip + 0xa88f224]
03858434: e8f7e07005                       call 0x8f66530
03858439: 85c0                             test eax, eax
0385843B: 0f840a46ffff                     je 0x384ca4b
03858441: e80af17005                       call 0x8f67550
03858446: 85c0                             test eax, eax
03858448: 488d3d09f2880a                   lea rdi, [rip + 0xa88f209]
0385844F: 0f9505faf1880a                   setne byte ptr [rip + 0xa88f1fa]
03858456: e8e5e07005                       call 0x8f66540
0385845B: e9eb45ffff                       jmp 0x384ca4b
03858460: 41c684242b22010001               mov byte ptr [r12 + 0x1222b], 1
03858469: 41808c24b423010001               or byte ptr [r12 + 0x123b4], 1
03858472: e9e686ffff                       jmp 0x3850b5d
03858477: e8143e2aff                       call 0x2afc290
0385847C: 8905aa9cb707                     mov dword ptr [rip + 0x7b79caa], eax
03858482: e9a4fcffff                       jmp 0x385812b
03858487: e8043e2aff                       call 0x2afc290
0385848C: 89059a9cb707                     mov dword ptr [rip + 0x7b79c9a], eax
03858492: e93bfdffff                       jmp 0x38581d2
03858497: e8f43d2aff                       call 0x2afc290
0385849C: 89058a9cb707                     mov dword ptr [rip + 0x7b79c8a], eax
038584A2: e993fdffff                       jmp 0x385823a
038584A7: e8e43d2aff                       call 0x2afc290
038584AC: 89057a9cb707                     mov dword ptr [rip + 0x7b79c7a], eax
038584B2: e9d7fdffff                       jmp 0x385828e
038584B7: e8d43d2aff                       call 0x2afc290
038584BC: 89056a9cb707                     mov dword ptr [rip + 0x7b79c6a], eax
038584C2: e905ffffff                       jmp 0x38583cc
038584C7: e8c43d2aff                       call 0x2afc290
038584CC: 89055a9cb707                     mov dword ptr [rip + 0x7b79c5a], eax
038584D2: e943ffffff                       jmp 0x385841a
038584D7: 803d7abcb20a01                   cmp byte ptr [rip + 0xab2bc7a], 1
038584DE: 0f85b23dffff                     jne 0x384c296
038584E4: 48833dcc18b90600                 cmp qword ptr [rip + 0x6b918cc], 0
038584EC: 7405                             je 0x38584f3
038584EE: e80d7b7afc                       call 0
038584F3: 64488b042500000000               mov rax, qword ptr fs:[0]
038584FC: 4c8b6c2418                       mov r13, qword ptr [rsp + 0x18]
03858501: 4c8ba424a0000000                 mov r12, qword ptr [rsp + 0xa0]
03858509: 4883b8e8fbffff00                 cmp qword ptr [rax - 0x418], 0
03858511: 0f847f3dffff                     je 0x384c296
03858517: 488d0592206c08                   lea rax, [rip + 0x86c2092]
0385851E: e9923dffff                       jmp 0x384c2b5
03858523: e8d87a7afc                       call 0
03858528: e9773dffff                       jmp 0x384c2a4
0385852D: e8ce7a7afc                       call 0
03858532: e95c4bffff                       jmp 0x384d093
03858537: e8c47a7afc                       call 0
0385853C: e9424cffff                       jmp 0x384d183
03858541: e8ba7a7afc                       call 0
03858546: 498b4608                         mov rax, qword ptr [r14 + 8]
0385854A: 4885c0                           test rax, rax
0385854D: 0f84d0000000                     je 0x3858623
03858553: 41807e1801                       cmp byte ptr [r14 + 0x18], 1
03858558: 0f85c5000000                     jne 0x3858623
0385855E: 64488b0c2500000000               mov rcx, qword ptr fs:[0]
03858567: 498b16                           mov rdx, qword ptr [r14]
0385856A: 4531ff                           xor r15d, r15d
0385856D: 488b99d8ffffff                   mov rbx, qword ptr [rcx - 0x28]
03858574: 4885d2                           test rdx, rdx
03858577: 0f8498130000                     je 0x3859915
0385857D: 0fb74a12                         movzx ecx, word ptr [rdx + 0x12]
03858581: ffc9                             dec ecx
03858583: 663b0dc636f60a                   cmp cx, word ptr [rip + 0xaf636c6]
0385858A: 7328                             jae 0x38585b4
0385858C: 48b9ffffffffffff0000             movabs rcx, 0xffffffffffff
03858596: 4889df                           mov rdi, rbx
03858599: 41b898000000                     mov r8d, 0x98
0385859F: 31f6                             xor esi, esi
038585A1: c6832421010001                   mov byte ptr [rbx + 0x12124], 1
038585A8: e8e3729efc                       call 0x23f890
038585AD: 498b16                           mov rdx, qword ptr [r14]
038585B0: 498b4608                         mov rax, qword ptr [r14 + 8]
038585B4: 488db424c0140000                 lea rsi, [rsp + 0x14c0]
038585BC: b9ffffffff                       mov ecx, 0xffffffff
038585C1: 48c7c7ffffffff                   mov rdi, 0xffffffffffffffff
038585C8: 4c8d8424900d0000                 lea r8, [rsp + 0xd90]
038585D0: c6832421010001                   mov byte ptr [rbx + 0x12124], 1
038585D7: c5f857c0                         vxorps xmm0, xmm0, xmm0
038585DB: 44893e                           mov dword ptr [rsi], r15d
038585DE: 48894608                         mov qword ptr [rsi + 8], rax
038585E2: 894e38                           mov dword ptr [rsi + 0x38], ecx
038585E5: 4c897e10                         mov qword ptr [rsi + 0x10], r15
038585E9: 458938                           mov dword ptr [r8], r15d
038585EC: 49895008                         mov qword ptr [r8 + 8], rdx
038585F0: 41894838                         mov dword ptr [r8 + 0x38], ecx
038585F4: 4d897810                         mov qword ptr [r8 + 0x10], r15
038585F8: c5f8114620                       vmovups xmmword ptr [rsi + 0x20], xmm0
038585FD: 4c897e30                         mov qword ptr [rsi + 0x30], r15
03858601: 48897e18                         mov qword ptr [rsi + 0x18], rdi
03858605: c4c178114020                     vmovups xmmword ptr [r8 + 0x20], xmm0
0385860B: 4d897830                         mov qword ptr [r8 + 0x30], r15
0385860F: 49897818                         mov qword ptr [r8 + 0x18], rdi
03858613: 4889df                           mov rdi, rbx
03858616: 4c89c2                           mov rdx, r8
03858619: e8e222a1fc                       call 0x26a900
0385861E: 41c6461800                       mov byte ptr [r14 + 0x18], 0
03858623: e8d8797afc                       call 0
03858628: 4c8b6c2418                       mov r13, qword ptr [rsp + 0x18]
0385862D: 4c8d25544e6b08                   lea r12, [rip + 0x86b4e54]
03858634: e9844cffff                       jmp 0x384d2bd
03858639: e8c2797afc                       call 0
0385863E: 498b4608                         mov rax, qword ptr [r14 + 8]
03858642: 4885c0                           test rax, rax
03858645: 0f84d0000000                     je 0x385871b
0385864B: 41807e1801                       cmp byte ptr [r14 + 0x18], 1
03858650: 0f85c5000000                     jne 0x385871b
03858656: 64488b0c2500000000               mov rcx, qword ptr fs:[0]
0385865F: 498b16                           mov rdx, qword ptr [r14]
03858662: 4531ff                           xor r15d, r15d
03858665: 488b99d8ffffff                   mov rbx, qword ptr [rcx - 0x28]
0385866C: 4885d2                           test rdx, rdx
0385866F: 0f84a7120000                     je 0x385991c
03858675: 0fb74a12                         movzx ecx, word ptr [rdx + 0x12]
03858679: ffc9                             dec ecx
0385867B: 663b0dce35f60a                   cmp cx, word ptr [rip + 0xaf635ce]
03858682: 7328                             jae 0x38586ac
03858684: 48b9ffffffffffff0000             movabs rcx, 0xffffffffffff
0385868E: 4889df                           mov rdi, rbx
03858691: 41b898000000                     mov r8d, 0x98
03858697: 31f6                             xor esi, esi
03858699: c6832421010001                   mov byte ptr [rbx + 0x12124], 1
038586A0: e8eb719efc                       call 0x23f890
038586A5: 498b16                           mov rdx, qword ptr [r14]
038586A8: 498b4608                         mov rax, qword ptr [r14 + 8]
038586AC: 488db424c0140000                 lea rsi, [rsp + 0x14c0]
038586B4: b9ffffffff                       mov ecx, 0xffffffff
038586B9: 48c7c7ffffffff                   mov rdi, 0xffffffffffffffff
038586C0: 4c8d8424900d0000                 lea r8, [rsp + 0xd90]
038586C8: c6832421010001                   mov byte ptr [rbx + 0x12124], 1
038586CF: c5f857c0                         vxorps xmm0, xmm0, xmm0
038586D3: 44893e                           mov dword ptr [rsi], r15d
038586D6: 48894608                         mov qword ptr [rsi + 8], rax
038586DA: 894e38                           mov dword ptr [rsi + 0x38], ecx
038586DD: 4c897e10                         mov qword ptr [rsi + 0x10], r15
038586E1: 458938                           mov dword ptr [r8], r15d
038586E4: 49895008                         mov qword ptr [r8 + 8], rdx
038586E8: 41894838                         mov dword ptr [r8 + 0x38], ecx
038586EC: 4d897810                         mov qword ptr [r8 + 0x10], r15
038586F0: c5f8114620                       vmovups xmmword ptr [rsi + 0x20], xmm0
038586F5: 4c897e30                         mov qword ptr [rsi + 0x30], r15
038586F9: 48897e18                         mov qword ptr [rsi + 0x18], rdi
038586FD: c4c178114020                     vmovups xmmword ptr [r8 + 0x20], xmm0
03858703: 4d897830                         mov qword ptr [r8 + 0x30], r15
03858707: 49897818                         mov qword ptr [r8 + 0x18], rdi
0385870B: 4889df                           mov rdi, rbx
0385870E: 4c89c2                           mov rdx, r8
03858711: e8ea21a1fc                       call 0x26a900
03858716: 41c6461800                       mov byte ptr [r14 + 0x18], 0
0385871B: e8e0787afc                       call 0
03858720: 4c8b6c2418                       mov r13, qword ptr [rsp + 0x18]
03858725: e9cd4cffff                       jmp 0x384d3f7
0385872A: e8d1787afc                       call 0
0385872F: 64488b042500000000               mov rax, qword ptr fs:[0]
03858738: f68010ffffff06                   test byte ptr [rax - 0xf0], 6
0385873F: 0f85214dffff                     jne 0x384d466
03858745: e8b6787afc                       call 0
0385874A: 64488b042500000000               mov rax, qword ptr fs:[0]
03858753: 8b8010ffffff                     mov eax, dword ptr [rax - 0xf0]
03858759: e9ff4cffff                       jmp 0x384d45d
0385875E: c5e857d2                         vxorps xmm2, xmm2, xmm2
03858762: c4c17a108514020000               vmovss xmm0, dword ptr [r13 + 0x214]
0385876B: c4c17b108d24020000               vmovsd xmm1, qword ptr [r13 + 0x224]
03858774: c5fc119424e0140000               vmovups ymmword ptr [rsp + 0x14e0], ymm2
0385877D: c5fc119424c0140000               vmovups ymmword ptr [rsp + 0x14c0], ymm2
03858786: c5fb101552672606                 vmovsd xmm2, qword ptr [rip + 0x6266752]
0385878E: 48833d2a15b90600                 cmp qword ptr [rip + 0x6b9152a], 0
03858796: c5fb11942438150000               vmovsd qword ptr [rsp + 0x1538], xmm2
0385879F: 48c78424401500000000803f         mov qword ptr [rsp + 0x1540], 0x3f800000
038587AB: c784244815000000000000           mov dword ptr [rsp + 0x1548], 0
038587B6: 48c784246015000000000000         mov qword ptr [rsp + 0x1560], 0
038587C2: c5e857d2                         vxorps xmm2, xmm2, xmm2
038587C6: c5f811942490150000               vmovups xmmword ptr [rsp + 0x1590], xmm2
038587CF: c5fa11842408150000               vmovss dword ptr [rsp + 0x1508], xmm0
038587D8: c5fb118c240c150000               vmovsd qword ptr [rsp + 0x150c], xmm1
038587E1: 7405                             je 0x38587e8
038587E3: e818787afc                       call 0
038587E8: 0fb73539af6a08                   movzx esi, word ptr [rip + 0x86aaf39]
038587EF: 4885f6                           test rsi, rsi
038587F2: 7445                             je 0x3858839
038587F4: 64488b042500000000               mov rax, qword ptr fs:[0]
038587FD: 4189f6                           mov r14d, esi
03858800: 488d9424c0140000                 lea rdx, [rsp + 0x14c0]
03858808: b9f0000000                       mov ecx, 0xf0
0385880D: 41c1ee02                         shr r14d, 2
03858811: 488b98d8ffffff                   mov rbx, qword ptr [rax - 0x28]
03858818: 4889df                           mov rdi, rbx
0385881B: e8007d83fc                       call 0x90520
03858820: 4889df                           mov rdi, rbx
03858823: 4c89f6                           mov rsi, r14
03858826: 4889c2                           mov rdx, rax
03858829: e8a2800dfd                       call 0x9308d0
0385882E: 6642c78473807000000000           mov word ptr [rbx + r14*2 + 0x7080], 0
03858839: 4863057cb26a08                   movsxd rax, dword ptr [rip + 0x86ab27c]
03858840: 41bf01000000                     mov r15d, 1
03858846: 4929c7                           sub r15, rax
03858849: 48833d6f14b90600                 cmp qword ptr [rip + 0x6b9146f], 0
03858851: 7405                             je 0x3858858
03858853: e8a8777afc                       call 0
03858858: 4c8d25c9ae6a08                   lea r12, [rip + 0x86aaec9]
0385885F: 4b8b44fc48                       mov rax, qword ptr [r12 + r15*8 + 0x48]
03858864: 488b5008                         mov rdx, qword ptr [rax + 8]
03858868: 4885d2                           test rdx, rdx
0385886B: 7444                             je 0x38588b1
0385886D: 0fb74a12                         movzx ecx, word ptr [rdx + 0x12]
03858871: ffc9                             dec ecx
03858873: 663b0dd633f60a                   cmp cx, word ptr [rip + 0xaf633d6]
0385887A: 7335                             jae 0x38588b1
0385887C: 64488b0c2500000000               mov rcx, qword ptr fs:[0]
03858885: 8b7012                           mov esi, dword ptr [rax + 0x12]
03858888: 41b885000000                     mov r8d, 0x85
0385888E: 488bb9d8ffffff                   mov rdi, qword ptr [rcx - 0x28]
03858895: 0fb74816                         movzx ecx, word ptr [rax + 0x16]
03858899: 48c1e120                         shl rcx, 0x20
0385889D: c6872421010001                   mov byte ptr [rdi + 0x12124], 1
038588A4: 4809f1                           or rcx, rsi
038588A7: be01000000                       mov esi, 1
038588AC: e8df6f9efc                       call 0x23f890
038588B1: 48833d0714b90600                 cmp qword ptr [rip + 0x6b91407], 0
038588B9: 7405                             je 0x38588c0
038588BB: e840777afc                       call 0
038588C0: 64488b042500000000               mov rax, qword ptr fs:[0]
038588C9: 488b98d8ffffff                   mov rbx, qword ptr [rax - 0x28]
038588D0: 0fb705fdae6a08                   movzx eax, word ptr [rip + 0x86aaefd]
038588D7: 4885c0                           test rax, rax
038588DA: 742c                             je 0x3858908
038588DC: 4b8b4cfc48                       mov rcx, qword ptr [r12 + r15*8 + 0x48]
038588E1: 89c2                             mov edx, eax
038588E3: c1ea02                           shr edx, 2
038588E6: 48398cd3c0390000                 cmp qword ptr [rbx + rdx*8 + 0x39c0], rcx
038588EE: 7418                             je 0x3858908
038588F0: 48898cd3c0390000                 mov qword ptr [rbx + rdx*8 + 0x39c0], rcx
038588F8: 2403                             and al, 3
038588FA: b910000000                       mov ecx, 0x10
038588FF: c4e2f9f7c1                       shlx rax, rcx, rax
03858904: 48094320                         or qword ptr [rbx + 0x20], rax
03858908: 48833db013b90600                 cmp qword ptr [rip + 0x6b913b0], 0
03858910: 4c8b35a1ae6a08                   mov r14, qword ptr [rip + 0x86aaea1]
03858917: 7415                             je 0x385892e
03858919: e8e2767afc                       call 0
0385891E: 64488b042500000000               mov rax, qword ptr fs:[0]
03858927: 488b98d8ffffff                   mov rbx, qword ptr [rax - 0x28]
0385892E: 0fb6058bae6a08                   movzx eax, byte ptr [rip + 0x86aae8b]
03858935: 498b96680c0000                   mov rdx, qword ptr [r14 + 0xc68]
0385893C: b90f090000                       mov ecx, 0x90f
03858941: 498bb6700c0000                   mov rsi, qword ptr [r14 + 0xc70]
03858948: c4e270f70482                     bextr eax, dword ptr [rdx + rax*4], ecx
0385894E: 488d0440                         lea rax, [rax + rax*2]
03858952: 488d84c6b0010000                 lea rax, [rsi + rax*8 + 0x1b0]
0385895A: 48898398210100                   mov qword ptr [rbx + 0x12198], rax
03858961: 498b8e600c0000                   mov rcx, qword ptr [r14 + 0xc60]
03858968: 0fb64005                         movzx eax, byte ptr [rax + 5]
0385896C: 488b04c1                         mov rax, qword ptr [rcx + rax*8]
03858970: 488b4b10                         mov rcx, qword ptr [rbx + 0x10]
03858974: 4839c1                           cmp rcx, rax
03858977: 0f8499040000                     je 0x3858e16
0385897D: 4885c0                           test rax, rax
03858980: 0f8480040000                     je 0x3858e06
03858986: 4885c9                           test rcx, rcx
03858989: 0f8477040000                     je 0x3858e06
0385898F: 488b91d0000000                   mov rdx, qword ptr [rcx + 0xd0]
03858996: 4885d2                           test rdx, rdx
03858999: 0f84a0030000                     je 0x3858d3f
0385899F: 488bb0d0000000                   mov rsi, qword ptr [rax + 0xd0]
038589A6: 4885f6                           test rsi, rsi
038589A9: 0f8490030000                     je 0x3858d3f
038589AF: 488b12                           mov rdx, qword ptr [rdx]
038589B2: 483b16                           cmp rdx, qword ptr [rsi]
038589B5: 0f8584030000                     jne 0x3858d3f
038589BB: 8a90f0000000                     mov dl, byte ptr [rax + 0xf0]
038589C1: 3a91f0000000                     cmp dl, byte ptr [rcx + 0xf0]
038589C7: 0f8572030000                     jne 0x3858d3f
038589CD: 48c784242001000000000000         mov qword ptr [rsp + 0x120], 0
038589D9: e96e030000                       jmp 0x3858d4c
