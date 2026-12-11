065492A0 4885ff test rdi, rdi
065492A3 0f84680f0000 je 0x654a211
065492A9 55 push rbp
065492AA 4889e5 mov rbp, rsp
065492AD 4157 push r15
065492AF 4156 push r14
065492B1 4155 push r13
065492B3 4154 push r12
065492B5 53 push rbx
065492B6 4883ec18 sub rsp, 0x18
065492BA 48833d160aea0300 cmp qword ptr [rip + 0x3ea0a16], 0
065492C2 4889fb mov rbx, rdi
065492C5 0f85d1160000 jne 0x654a99c
065492CB 64488b042500000000 mov rax, qword ptr fs:[0]
065492D4 48833df409ea0300 cmp qword ptr [rip + 0x3ea09f4], 0
065492DC 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
065492E4 0f85bc160000 jne 0x654a9a6
065492EA 64488b042500000000 mov rax, qword ptr fs:[0]
065492F3 4c8d3d06d7ae05 lea r15, [rip + 0x5aed706]
065492FA 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
06549301 4101c6 add r14d, eax
06549304 43837cb71400 cmp dword ptr [r15 + r14*4 + 0x14], 0
0654930A 0f84f30e0000 je 0x654a203
06549310 48833dc009ea0300 cmp qword ptr [rip + 0x3ea09c0], 0
06549318 7405 je 0x654931f
0654931A e8e16cabf9 call 0
0654931F 64488b042500000000 mov rax, qword ptr fs:[0]
06549328 48833da009ea0300 cmp qword ptr [rip + 0x3ea09a0], 0
06549330 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
06549338 7405 je 0x654933f
0654933A e8c16cabf9 call 0
0654933F 64488b042500000000 mov rax, qword ptr fs:[0]
06549348 48833d8809ea0300 cmp qword ptr [rip + 0x3ea0988], 0
06549350 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
06549357 8945c8 mov dword ptr [rbp - 0x38], eax
0654935A 7405 je 0x6549361
0654935C e89f6cabf9 call 0
06549361 64488b042500000000 mov rax, qword ptr fs:[0]
0654936A 48833d5e09ea0300 cmp qword ptr [rip + 0x3ea095e], 0
06549372 440fb6a0bcfeffff movzx r12d, byte ptr [rax - 0x144]
0654937A 7405 je 0x6549381
0654937C e87f6cabf9 call 0
06549381 64488b042500000000 mov rax, qword ptr fs:[0]
0654938A 440175c8 add dword ptr [rbp - 0x38], r14d
0654938E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
06549395 4101c4 add r12d, eax
06549398 43f644a71401 test byte ptr [r15 + r12*4 + 0x14], 1
0654939E 0f84d4000000 je 0x6549478
065493A4 440fb725ecd6ae05 movzx r12d, word ptr [rip + 0x5aed6ec]
065493AC 4d85e4 test r12, r12
065493AF 747f je 0x6549430
065493B1 4589e5 mov r13d, r12d
065493B4 8b45c8 mov eax, dword ptr [rbp - 0x38]
065493B7 c1e007 shl eax, 7
065493BA 4c8d35ef8dae05 lea r14, [rip + 0x5ae8def]
065493C1 41c1ed02 shr r13d, 2
065493C5 4901c6 add r14, rax
065493C8 4a8b84eb80e70000 mov rax, qword ptr [rbx + r13*8 + 0xe780]
065493D0 4885c0 test rax, rax
065493D3 742d je 0x6549402
065493D5 482b05b459e707 sub rax, qword ptr [rip + 0x7e759b4]
065493DC 8b0dc259e707 mov ecx, dword ptr [rip + 0x7e759c2]
065493E2 31d2 xor edx, edx
065493E4 48f7f1 div rcx
065493E7 488b0daa59e707 mov rcx, qword ptr [rip + 0x7e759aa]
065493EE 89c0 mov eax, eax
065493F0 488d0480 lea rax, [rax + rax*4]
065493F4 48c1e004 shl rax, 4
065493F8 ff4c0120 dec dword ptr [rcx + rax + 0x20]
065493FC 0f846e100000 je 0x654a470
06549402 4180e403 and r12b, 3
06549406 b801000000 mov eax, 1
0654940B 4ac784eb80e7000000000000 mov qword ptr [rbx + r13*8 + 0xe780], 0
06549417 4e8974eb40 mov qword ptr [rbx + r13*8 + 0x40], r14
0654941C 6642c7846b006200008000 mov word ptr [rbx + r13*2 + 0x6200], 0x80
06549427 c4e299f7c0 shlx rax, rax, r12
0654942C 48094320 or qword ptr [rbx + 0x20], rax
06549430 48833da008ea0300 cmp qword ptr [rip + 0x3ea08a0], 0
06549438 7405 je 0x654943f
0654943A e8c16babf9 call 0
0654943F 64488b042500000000 mov rax, qword ptr fs:[0]
06549448 48833d8008ea0300 cmp qword ptr [rip + 0x3ea0880], 0
06549450 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
06549458 7405 je 0x654945f
0654945A e8a16babf9 call 0
0654945F 64488b042500000000 mov rax, qword ptr fs:[0]
06549468 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654946F 4101c6 add r14d, eax
06549472 438064b714fe and byte ptr [r15 + r14*4 + 0x14], 0xfe
06549478 48833d5808ea0300 cmp qword ptr [rip + 0x3ea0858], 0
06549480 7405 je 0x6549487
06549482 e8796babf9 call 0
06549487 64488b042500000000 mov rax, qword ptr fs:[0]
06549490 48833d3808ea0300 cmp qword ptr [rip + 0x3ea0838], 0
06549498 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
065494A0 7405 je 0x65494a7
065494A2 e8596babf9 call 0
065494A7 64488b042500000000 mov rax, qword ptr fs:[0]
065494B0 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
065494B7 4101c6 add r14d, eax
065494BA 43f644b71402 test byte ptr [r15 + r14*4 + 0x14], 2
065494C0 0f84de000000 je 0x65495a4
065494C6 440fb72dccd5ae05 movzx r13d, word ptr [rip + 0x5aed5cc]
065494CE 4d85ed test r13, r13
065494D1 0f8485000000 je 0x654955c
065494D7 8b4dc8 mov ecx, dword ptr [rbp - 0x38]
065494DA 4589ec mov r12d, r13d
065494DD 4c8d354c8fae05 lea r14, [rip + 0x5ae8f4c]
065494E4 41c1ec02 shr r12d, 2
065494E8 89c8 mov eax, ecx
065494EA c1e106 shl ecx, 6
065494ED 488d0481 lea rax, [rcx + rax*4]
065494F1 4901c6 add r14, rax
065494F4 4a8b84e380e70000 mov rax, qword ptr [rbx + r12*8 + 0xe780]
065494FC 4885c0 test rax, rax
065494FF 742d je 0x654952e
06549501 482b058858e707 sub rax, qword ptr [rip + 0x7e75888]
06549508 8b0d9658e707 mov ecx, dword ptr [rip + 0x7e75896]
0654950E 31d2 xor edx, edx
06549510 48f7f1 div rcx
06549513 488b0d7e58e707 mov rcx, qword ptr [rip + 0x7e7587e]
0654951A 89c0 mov eax, eax
0654951C 488d0480 lea rax, [rax + rax*4]
06549520 48c1e004 shl rax, 4
06549524 ff4c0120 dec dword ptr [rcx + rax + 0x20]
06549528 0f84d50f0000 je 0x654a503
0654952E 4180e503 and r13b, 3
06549532 b801000000 mov eax, 1
06549537 4ac784e380e7000000000000 mov qword ptr [rbx + r12*8 + 0xe780], 0
06549543 4e8974e340 mov qword ptr [rbx + r12*8 + 0x40], r14
06549548 6642c78463006200004400 mov word ptr [rbx + r12*2 + 0x6200], 0x44
06549553 c4e291f7c0 shlx rax, rax, r13
06549558 48094320 or qword ptr [rbx + 0x20], rax
0654955C 48833d7407ea0300 cmp qword ptr [rip + 0x3ea0774], 0
06549564 7405 je 0x654956b
06549566 e8956aabf9 call 0
0654956B 64488b042500000000 mov rax, qword ptr fs:[0]
06549574 48833d5407ea0300 cmp qword ptr [rip + 0x3ea0754], 0
0654957C 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
06549584 7405 je 0x654958b
06549586 e8756aabf9 call 0
0654958B 64488b042500000000 mov rax, qword ptr fs:[0]
06549594 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654959B 4101c6 add r14d, eax
0654959E 438064b714fd and byte ptr [r15 + r14*4 + 0x14], 0xfd
065495A4 48833d2c07ea0300 cmp qword ptr [rip + 0x3ea072c], 0
065495AC 7405 je 0x65495b3
065495AE e84d6aabf9 call 0
065495B3 64488b042500000000 mov rax, qword ptr fs:[0]
065495BC 48833d0c07ea0300 cmp qword ptr [rip + 0x3ea070c], 0
065495C4 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
065495CC 7405 je 0x65495d3
065495CE e82d6aabf9 call 0
065495D3 64488b042500000000 mov rax, qword ptr fs:[0]
065495DC 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
065495E3 4101c6 add r14d, eax
065495E6 43f644b71404 test byte ptr [r15 + r14*4 + 0x14], 4
065495EC 0f84dc000000 je 0x65496ce
065495F2 440fb72da2d4ae05 movzx r13d, word ptr [rip + 0x5aed4a2]
065495FA 4d85ed test r13, r13
065495FD 0f8483000000 je 0x6549686
06549603 8b45c8 mov eax, dword ptr [rbp - 0x38]
06549606 4589ec mov r12d, r13d
06549609 4c8d35808fae05 lea r14, [rip + 0x5ae8f80]
06549610 41c1ec02 shr r12d, 2
06549614 4869c054010000 imul rax, rax, 0x154
0654961B 4901c6 add r14, rax
0654961E 4a8b84e380e70000 mov rax, qword ptr [rbx + r12*8 + 0xe780]
06549626 4885c0 test rax, rax
06549629 742d je 0x6549658
0654962B 482b055e57e707 sub rax, qword ptr [rip + 0x7e7575e]
06549632 8b0d6c57e707 mov ecx, dword ptr [rip + 0x7e7576c]
06549638 31d2 xor edx, edx
0654963A 48f7f1 div rcx
0654963D 488b0d5457e707 mov rcx, qword ptr [rip + 0x7e75754]
06549644 89c0 mov eax, eax
06549646 488d0480 lea rax, [rax + rax*4]
0654964A 48c1e004 shl rax, 4
0654964E ff4c0120 dec dword ptr [rcx + rax + 0x20]
06549652 0f843e0f0000 je 0x654a596
06549658 4180e503 and r13b, 3
0654965C b801000000 mov eax, 1
06549661 4ac784e380e7000000000000 mov qword ptr [rbx + r12*8 + 0xe780], 0
0654966D 4e8974e340 mov qword ptr [rbx + r12*8 + 0x40], r14
06549672 6642c78463006200005401 mov word ptr [rbx + r12*2 + 0x6200], 0x154
0654967D c4e291f7c0 shlx rax, rax, r13
06549682 48094320 or qword ptr [rbx + 0x20], rax
06549686 48833d4a06ea0300 cmp qword ptr [rip + 0x3ea064a], 0
0654968E 7405 je 0x6549695
06549690 e86b69abf9 call 0
06549695 64488b042500000000 mov rax, qword ptr fs:[0]
0654969E 48833d2a06ea0300 cmp qword ptr [rip + 0x3ea062a], 0
065496A6 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
065496AE 7405 je 0x65496b5
065496B0 e84b69abf9 call 0
065496B5 64488b042500000000 mov rax, qword ptr fs:[0]
065496BE 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
065496C5 4101c6 add r14d, eax
065496C8 438064b714fb and byte ptr [r15 + r14*4 + 0x14], 0xfb
065496CE 48833d0206ea0300 cmp qword ptr [rip + 0x3ea0602], 0
065496D6 7405 je 0x65496dd
065496D8 e82369abf9 call 0
065496DD 64488b042500000000 mov rax, qword ptr fs:[0]
065496E6 48833de205ea0300 cmp qword ptr [rip + 0x3ea05e2], 0
065496EE 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
065496F6 7405 je 0x65496fd
065496F8 e80369abf9 call 0
065496FD 64488b042500000000 mov rax, qword ptr fs:[0]
06549706 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654970D 4101c6 add r14d, eax
06549710 43f644b71501 test byte ptr [r15 + r14*4 + 0x15], 1
06549716 0f84da000000 je 0x65497f6
0654971C 440fb72d02d4ae05 movzx r13d, word ptr [rip + 0x5aed402]
06549724 4d85ed test r13, r13
06549727 0f8481000000 je 0x65497ae
0654972D 8b45c8 mov eax, dword ptr [rbp - 0x38]
06549730 4589ec mov r12d, r13d
06549733 488d0dc6c9ae05 lea rcx, [rip + 0x5aec9c6]
0654973A 41c1ec02 shr r12d, 2
0654973E 488d0440 lea rax, [rax + rax*2]
06549742 4c8d3481 lea r14, [rcx + rax*4]
06549746 4a8b84e380e70000 mov rax, qword ptr [rbx + r12*8 + 0xe780]
0654974E 4885c0 test rax, rax
06549751 742d je 0x6549780
06549753 482b053656e707 sub rax, qword ptr [rip + 0x7e75636]
0654975A 8b0d4456e707 mov ecx, dword ptr [rip + 0x7e75644]
06549760 31d2 xor edx, edx
06549762 48f7f1 div rcx
06549765 488b0d2c56e707 mov rcx, qword ptr [rip + 0x7e7562c]
0654976C 89c0 mov eax, eax
0654976E 488d0480 lea rax, [rax + rax*4]
06549772 48c1e004 shl rax, 4
06549776 ff4c0120 dec dword ptr [rcx + rax + 0x20]
0654977A 0f84a90e0000 je 0x654a629
06549780 4180e503 and r13b, 3
06549784 b801000000 mov eax, 1
06549789 4ac784e380e7000000000000 mov qword ptr [rbx + r12*8 + 0xe780], 0
06549795 4e8974e340 mov qword ptr [rbx + r12*8 + 0x40], r14
0654979A 6642c78463006200000c00 mov word ptr [rbx + r12*2 + 0x6200], 0xc
065497A5 c4e291f7c0 shlx rax, rax, r13
065497AA 48094320 or qword ptr [rbx + 0x20], rax
065497AE 48833d2205ea0300 cmp qword ptr [rip + 0x3ea0522], 0
065497B6 7405 je 0x65497bd
065497B8 e84368abf9 call 0
065497BD 64488b042500000000 mov rax, qword ptr fs:[0]
065497C6 48833d0205ea0300 cmp qword ptr [rip + 0x3ea0502], 0
065497CE 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
065497D6 7405 je 0x65497dd
065497D8 e82368abf9 call 0
065497DD 64488b042500000000 mov rax, qword ptr fs:[0]
065497E6 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
065497ED 4101c6 add r14d, eax
065497F0 438064b715fe and byte ptr [r15 + r14*4 + 0x15], 0xfe
065497F6 48833dda04ea0300 cmp qword ptr [rip + 0x3ea04da], 0
065497FE 7405 je 0x6549805
06549800 e8fb67abf9 call 0
06549805 64488b042500000000 mov rax, qword ptr fs:[0]
0654980E 48833dba04ea0300 cmp qword ptr [rip + 0x3ea04ba], 0
06549816 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654981E 7405 je 0x6549825
06549820 e8db67abf9 call 0
06549825 64488b042500000000 mov rax, qword ptr fs:[0]
0654982E 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
06549835 4101c6 add r14d, eax
06549838 43f644b71508 test byte ptr [r15 + r14*4 + 0x15], 8
0654983E 0f84dc000000 je 0x6549920
06549844 440fb72d52d2ae05 movzx r13d, word ptr [rip + 0x5aed252]
0654984C 4d85ed test r13, r13
0654984F 0f8483000000 je 0x65498d8
06549855 8b45c8 mov eax, dword ptr [rbp - 0x38]
06549858 4589ec mov r12d, r13d
0654985B 4c8d35dec8ae05 lea r14, [rip + 0x5aec8de]
06549862 41c1ec02 shr r12d, 2
06549866 488d04c0 lea rax, [rax + rax*8]
0654986A c1e005 shl eax, 5
0654986D 4901c6 add r14, rax
06549870 4a8b84e380e70000 mov rax, qword ptr [rbx + r12*8 + 0xe780]
06549878 4885c0 test rax, rax
0654987B 742d je 0x65498aa
0654987D 482b050c55e707 sub rax, qword ptr [rip + 0x7e7550c]
06549884 8b0d1a55e707 mov ecx, dword ptr [rip + 0x7e7551a]
0654988A 31d2 xor edx, edx
0654988C 48f7f1 div rcx
0654988F 488b0d0255e707 mov rcx, qword ptr [rip + 0x7e75502]
06549896 89c0 mov eax, eax
06549898 488d0480 lea rax, [rax + rax*4]
0654989C 48c1e004 shl rax, 4
065498A0 ff4c0120 dec dword ptr [rcx + rax + 0x20]
065498A4 0f84120e0000 je 0x654a6bc
065498AA 4180e503 and r13b, 3
065498AE b801000000 mov eax, 1
065498B3 4ac784e380e7000000000000 mov qword ptr [rbx + r12*8 + 0xe780], 0
065498BF 4e8974e340 mov qword ptr [rbx + r12*8 + 0x40], r14
065498C4 6642c78463006200002001 mov word ptr [rbx + r12*2 + 0x6200], 0x120
065498CF c4e291f7c0 shlx rax, rax, r13
065498D4 48094320 or qword ptr [rbx + 0x20], rax
065498D8 48833df803ea0300 cmp qword ptr [rip + 0x3ea03f8], 0
065498E0 7405 je 0x65498e7
065498E2 e81967abf9 call 0
065498E7 64488b042500000000 mov rax, qword ptr fs:[0]
065498F0 48833dd803ea0300 cmp qword ptr [rip + 0x3ea03d8], 0
065498F8 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
06549900 7405 je 0x6549907
06549902 e8f966abf9 call 0
06549907 64488b042500000000 mov rax, qword ptr fs:[0]
06549910 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
06549917 4101c6 add r14d, eax
0654991A 438064b715f7 and byte ptr [r15 + r14*4 + 0x15], 0xf7
06549920 48833db003ea0300 cmp qword ptr [rip + 0x3ea03b0], 0
06549928 7405 je 0x654992f
0654992A e8d166abf9 call 0
0654992F 64488b042500000000 mov rax, qword ptr fs:[0]
06549938 48833d9003ea0300 cmp qword ptr [rip + 0x3ea0390], 0
06549940 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
06549948 7405 je 0x654994f
0654994A e8b166abf9 call 0
0654994F 64488b042500000000 mov rax, qword ptr fs:[0]
06549958 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654995F 4101c6 add r14d, eax
06549962 43f644b71510 test byte ptr [r15 + r14*4 + 0x15], 0x10
06549968 0f84de000000 je 0x6549a4c
0654996E 440fb72db4d1ae05 movzx r13d, word ptr [rip + 0x5aed1b4]
06549976 4d85ed test r13, r13
06549979 0f8485000000 je 0x6549a04
0654997F 8b4dc8 mov ecx, dword ptr [rbp - 0x38]
06549982 4589ec mov r12d, r13d
06549985 4c8d3554cdae05 lea r14, [rip + 0x5aecd54]
0654998C 41c1ec02 shr r12d, 2
06549990 89c8 mov eax, ecx
06549992 c1e106 shl ecx, 6
06549995 488d0481 lea rax, [rcx + rax*4]
06549999 4901c6 add r14, rax
0654999C 4a8b84e380e70000 mov rax, qword ptr [rbx + r12*8 + 0xe780]
065499A4 4885c0 test rax, rax
065499A7 742d je 0x65499d6
065499A9 482b05e053e707 sub rax, qword ptr [rip + 0x7e753e0]
065499B0 8b0dee53e707 mov ecx, dword ptr [rip + 0x7e753ee]
065499B6 31d2 xor edx, edx
065499B8 48f7f1 div rcx
065499BB 488b0dd653e707 mov rcx, qword ptr [rip + 0x7e753d6]
065499C2 89c0 mov eax, eax
065499C4 488d0480 lea rax, [rax + rax*4]
065499C8 48c1e004 shl rax, 4
065499CC ff4c0120 dec dword ptr [rcx + rax + 0x20]
065499D0 0f84790d0000 je 0x654a74f
065499D6 4180e503 and r13b, 3
065499DA b801000000 mov eax, 1
065499DF 4ac784e380e7000000000000 mov qword ptr [rbx + r12*8 + 0xe780], 0
065499EB 4e8974e340 mov qword ptr [rbx + r12*8 + 0x40], r14
065499F0 6642c78463006200004400 mov word ptr [rbx + r12*2 + 0x6200], 0x44
065499FB c4e291f7c0 shlx rax, rax, r13
06549A00 48094320 or qword ptr [rbx + 0x20], rax
06549A04 48833dcc02ea0300 cmp qword ptr [rip + 0x3ea02cc], 0
06549A0C 7405 je 0x6549a13
06549A0E e8ed65abf9 call 0
06549A13 64488b042500000000 mov rax, qword ptr fs:[0]
06549A1C 48833dac02ea0300 cmp qword ptr [rip + 0x3ea02ac], 0
06549A24 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
06549A2C 7405 je 0x6549a33
06549A2E e8cd65abf9 call 0
06549A33 64488b042500000000 mov rax, qword ptr fs:[0]
06549A3C 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
06549A43 4101c6 add r14d, eax
06549A46 438064b715ef and byte ptr [r15 + r14*4 + 0x15], 0xef
06549A4C 48833d8402ea0300 cmp qword ptr [rip + 0x3ea0284], 0
06549A54 7405 je 0x6549a5b
06549A56 e8a565abf9 call 0
06549A5B 64488b042500000000 mov rax, qword ptr fs:[0]
06549A64 48833d6402ea0300 cmp qword ptr [rip + 0x3ea0264], 0
06549A6C 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
06549A74 7405 je 0x6549a7b
06549A76 e88565abf9 call 0
06549A7B 64488b042500000000 mov rax, qword ptr fs:[0]
06549A84 48833d4c02ea0300 cmp qword ptr [rip + 0x3ea024c], 0
06549A8C 440fb6a008fcffff movzx r12d, byte ptr [rax - 0x3f8]
06549A94 7405 je 0x6549a9b
06549A96 e86565abf9 call 0
06549A9B 64488b042500000000 mov rax, qword ptr fs:[0]
06549AA4 48833d2402ea0300 cmp qword ptr [rip + 0x3ea0224], 0
06549AAC 440fb6a8bcfeffff movzx r13d, byte ptr [rax - 0x144]
06549AB4 7405 je 0x6549abb
06549AB6 e84565abf9 call 0
06549ABB 64488b042500000000 mov rax, qword ptr fs:[0]
06549AC4 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
06549ACB 4101c5 add r13d, eax
06549ACE 43f644af1408 test byte ptr [r15 + r13*4 + 0x14], 8
06549AD4 0f84dc000000 je 0x6549bb6
06549ADA 440fb72db4cfae05 movzx r13d, word ptr [rip + 0x5aecfb4]
06549AE2 4d85ed test r13, r13
06549AE5 0f8483000000 je 0x6549b6e
06549AEB 4d01f4 add r12, r14
06549AEE 4c8d354b91ae05 lea r14, [rip + 0x5ae914b]
06549AF5 4969c4fc070000 imul rax, r12, 0x7fc
06549AFC 4589ec mov r12d, r13d
06549AFF 41c1ec02 shr r12d, 2
06549B03 4901c6 add r14, rax
06549B06 4a8b84e380e70000 mov rax, qword ptr [rbx + r12*8 + 0xe780]
06549B0E 4885c0 test rax, rax
06549B11 742d je 0x6549b40
06549B13 482b057652e707 sub rax, qword ptr [rip + 0x7e75276]
06549B1A 8b0d8452e707 mov ecx, dword ptr [rip + 0x7e75284]
06549B20 31d2 xor edx, edx
06549B22 48f7f1 div rcx
06549B25 488b0d6c52e707 mov rcx, qword ptr [rip + 0x7e7526c]
06549B2C 89c0 mov eax, eax
06549B2E 488d0480 lea rax, [rax + rax*4]
06549B32 48c1e004 shl rax, 4
06549B36 ff4c0120 dec dword ptr [rcx + rax + 0x20]
06549B3A 0f84a20c0000 je 0x654a7e2
06549B40 4180e503 and r13b, 3
06549B44 b801000000 mov eax, 1
06549B49 4ac784e380e7000000000000 mov qword ptr [rbx + r12*8 + 0xe780], 0
06549B55 4e8974e340 mov qword ptr [rbx + r12*8 + 0x40], r14
06549B5A 6642c7846300620000fc07 mov word ptr [rbx + r12*2 + 0x6200], 0x7fc
06549B65 c4e291f7c0 shlx rax, rax, r13
06549B6A 48094320 or qword ptr [rbx + 0x20], rax
06549B6E 48833d6201ea0300 cmp qword ptr [rip + 0x3ea0162], 0
06549B76 7405 je 0x6549b7d
06549B78 e88364abf9 call 0
06549B7D 64488b042500000000 mov rax, qword ptr fs:[0]
06549B86 48833d4201ea0300 cmp qword ptr [rip + 0x3ea0142], 0
06549B8E 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
06549B96 7405 je 0x6549b9d
06549B98 e86364abf9 call 0
06549B9D 64488b042500000000 mov rax, qword ptr fs:[0]
06549BA6 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
06549BAD 4101c6 add r14d, eax
06549BB0 438064b714f7 and byte ptr [r15 + r14*4 + 0x14], 0xf7
06549BB6 48833d1a01ea0300 cmp qword ptr [rip + 0x3ea011a], 0
06549BBE 7405 je 0x6549bc5
06549BC0 e83b64abf9 call 0
06549BC5 64488b042500000000 mov rax, qword ptr fs:[0]
06549BCE 48833dfa00ea0300 cmp qword ptr [rip + 0x3ea00fa], 0
06549BD6 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
06549BDE 7405 je 0x6549be5
06549BE0 e81b64abf9 call 0
06549BE5 64488b042500000000 mov rax, qword ptr fs:[0]
06549BEE 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
06549BF5 4101c6 add r14d, eax
06549BF8 43f644b71410 test byte ptr [r15 + r14*4 + 0x14], 0x10
06549BFE 0f8434010000 je 0x6549d38
06549C04 4c8b3575cdae05 mov r14, qword ptr [rip + 0x5aecd75]
06549C0B 48833d8500ea0300 cmp qword ptr [rip + 0x3ea0085], 0
06549C13 458b6618 mov r12d, dword ptr [r14 + 0x18]
06549C17 0f85930d0000 jne 0x654a9b0
06549C1D 64488b042500000000 mov rax, qword ptr fs:[0]
06549C26 f68010ffffff06 test byte ptr [rax - 0xf0], 6
06549C2D 7409 je 0x6549c38
06549C2F 488b0592b72708 mov rax, qword ptr [rip + 0x827b792]
06549C36 eb07 jmp 0x6549c3f
06549C38 488d057db72708 lea rax, [rip + 0x827b77d]
06549C3F 8b00 mov eax, dword ptr [rax]
06549C41 41f6c401 test r12b, 1
06549C45 0f85c7050000 jne 0x654a212
06549C4B 4183e402 and r12d, 2
06549C4F 4489e1 mov ecx, r12d
06549C52 83f901 cmp ecx, 1
06549C55 be03000000 mov esi, 3
06549C5A 83de00 sbb esi, 0
06549C5D 31d2 xor edx, edx
06549C5F 31c9 xor ecx, ecx
06549C61 f7f6 div esi
06549C63 498b14d6 mov rdx, qword ptr [r14 + rdx*8]
06549C67 0fb70526ceae05 movzx eax, word ptr [rip + 0x5aece26]
06549C6E 4885d2 test rdx, rdx
06549C71 7404 je 0x6549c77
06549C73 488b4a28 mov rcx, qword ptr [rdx + 0x28]
06549C77 4885c0 test rax, rax
06549C7A 7474 je 0x6549cf0
06549C7C 4189c5 mov r13d, eax
06549C7F 41c1ed02 shr r13d, 2
06549C83 4a394ceb40 cmp qword ptr [rbx + r13*8 + 0x40], rcx
06549C88 7466 je 0x6549cf0
06549C8A 4a894ceb40 mov qword ptr [rbx + r13*8 + 0x40], rcx
06549C8F 2403 and al, 3
06549C91 b901000000 mov ecx, 1
06549C96 c4e2f9f7c1 shlx rax, rcx, rax
06549C9B 48094320 or qword ptr [rbx + 0x20], rax
06549C9F 4a8b84eb80e70000 mov rax, qword ptr [rbx + r13*8 + 0xe780]
06549CA7 4885c0 test rax, rax
06549CAA 742d je 0x6549cd9
06549CAC 482b05dd50e707 sub rax, qword ptr [rip + 0x7e750dd]
06549CB3 8b0deb50e707 mov ecx, dword ptr [rip + 0x7e750eb]
06549CB9 31d2 xor edx, edx
06549CBB 48f7f1 div rcx
06549CBE 488b0dd350e707 mov rcx, qword ptr [rip + 0x7e750d3]
06549CC5 89c0 mov eax, eax
06549CC7 488d0480 lea rax, [rax + rax*4]
06549CCB 48c1e004 shl rax, 4
06549CCF ff4c0120 dec dword ptr [rcx + rax + 0x20]
06549CD3 0f846f060000 je 0x654a348
06549CD9 4ac784eb80e7000000000000 mov qword ptr [rbx + r13*8 + 0xe780], 0
06549CE5 6642c7846b006200000000 mov word ptr [rbx + r13*2 + 0x6200], 0
06549CF0 48833de0ffe90300 cmp qword ptr [rip + 0x3e9ffe0], 0
06549CF8 7405 je 0x6549cff
06549CFA e80163abf9 call 0
06549CFF 64488b042500000000 mov rax, qword ptr fs:[0]
06549D08 48833dc0ffe90300 cmp qword ptr [rip + 0x3e9ffc0], 0
06549D10 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
06549D18 7405 je 0x6549d1f
06549D1A e8e162abf9 call 0
06549D1F 64488b042500000000 mov rax, qword ptr fs:[0]
06549D28 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
06549D2F 4101c6 add r14d, eax
06549D32 438064b714ef and byte ptr [r15 + r14*4 + 0x14], 0xef
06549D38 48833d98ffe90300 cmp qword ptr [rip + 0x3e9ff98], 0
06549D40 7405 je 0x6549d47
06549D42 e8b962abf9 call 0
06549D47 64488b042500000000 mov rax, qword ptr fs:[0]
06549D50 48833d78ffe90300 cmp qword ptr [rip + 0x3e9ff78], 0
06549D58 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
06549D60 7405 je 0x6549d67
06549D62 e89962abf9 call 0
06549D67 64488b042500000000 mov rax, qword ptr fs:[0]
06549D70 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
06549D77 4101c6 add r14d, eax
06549D7A 43f644b71502 test byte ptr [r15 + r14*4 + 0x15], 2
06549D80 0f8441010000 je 0x6549ec7
06549D86 4c8b3503ccae05 mov r14, qword ptr [rip + 0x5aecc03]
06549D8D 48833d03ffe90300 cmp qword ptr [rip + 0x3e9ff03], 0
06549D95 458b6618 mov r12d, dword ptr [r14 + 0x18]
06549D99 0f85350c0000 jne 0x654a9d4
06549D9F 64488b042500000000 mov rax, qword ptr fs:[0]
06549DA8 f68010ffffff06 test byte ptr [rax - 0xf0], 6
06549DAF 7409 je 0x6549dba
06549DB1 488b0510b62708 mov rax, qword ptr [rip + 0x827b610]
06549DB8 eb07 jmp 0x6549dc1
06549DBA 488d05fbb52708 lea rax, [rip + 0x827b5fb]
06549DC1 8b00 mov eax, dword ptr [rax]
06549DC3 41f6c401 test r12b, 1
06549DC7 0f856f040000 jne 0x654a23c
06549DCD 4183e402 and r12d, 2
06549DD1 4489e1 mov ecx, r12d
06549DD4 83f901 cmp ecx, 1
06549DD7 be03000000 mov esi, 3
06549DDC 83de00 sbb esi, 0
06549DDF 31d2 xor edx, edx
06549DE1 f7f6 div esi
06549DE3 498b04d6 mov rax, qword ptr [r14 + rdx*8]
06549DE7 0fb70d308faf05 movzx ecx, word ptr [rip + 0x5af8f30]
06549DEE 6685c9 test cx, cx
06549DF1 0f8467010000 je 0x6549f5e
06549DF7 4885c0 test rax, rax
06549DFA 0f84d1010000 je 0x6549fd1
06549E00 488b4028 mov rax, qword ptr [rax + 0x28]
06549E04 6685c9 test cx, cx
06549E07 7476 je 0x6549e7f
06549E09 440fb7e9 movzx r13d, cx
06549E0D 41c1ed02 shr r13d, 2
06549E11 4a3944eb40 cmp qword ptr [rbx + r13*8 + 0x40], rax
06549E16 7467 je 0x6549e7f
06549E18 4a8944eb40 mov qword ptr [rbx + r13*8 + 0x40], rax
06549E1D 80e103 and cl, 3
06549E20 b801000000 mov eax, 1
06549E25 c4e2f1f7c0 shlx rax, rax, rcx
06549E2A 48094320 or qword ptr [rbx + 0x20], rax
06549E2E 4a8b84eb80e70000 mov rax, qword ptr [rbx + r13*8 + 0xe780]
06549E36 4885c0 test rax, rax
06549E39 742d je 0x6549e68
06549E3B 482b054e4fe707 sub rax, qword ptr [rip + 0x7e74f4e]
06549E42 8b0d5c4fe707 mov ecx, dword ptr [rip + 0x7e74f5c]
06549E48 31d2 xor edx, edx
06549E4A 48f7f1 div rcx
06549E4D 488b0d444fe707 mov rcx, qword ptr [rip + 0x7e74f44]
06549E54 89c0 mov eax, eax
06549E56 488d0480 lea rax, [rax + rax*4]
06549E5A 48c1e004 shl rax, 4
06549E5E ff4c0120 dec dword ptr [rcx + rax + 0x20]
06549E62 0f8474050000 je 0x654a3dc
06549E68 4ac784eb80e7000000000000 mov qword ptr [rbx + r13*8 + 0xe780], 0
06549E74 6642c7846b006200000000 mov word ptr [rbx + r13*2 + 0x6200], 0
06549E7F 48833d51fee90300 cmp qword ptr [rip + 0x3e9fe51], 0
06549E87 7405 je 0x6549e8e
06549E89 e87261abf9 call 0
06549E8E 64488b042500000000 mov rax, qword ptr fs:[0]
06549E97 48833d31fee90300 cmp qword ptr [rip + 0x3e9fe31], 0
06549E9F 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
06549EA7 7405 je 0x6549eae
06549EA9 e85261abf9 call 0
06549EAE 64488b042500000000 mov rax, qword ptr fs:[0]
06549EB7 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
06549EBE 4101c6 add r14d, eax
06549EC1 438064b715fd and byte ptr [r15 + r14*4 + 0x15], 0xfd
06549EC7 48833d09fee90300 cmp qword ptr [rip + 0x3e9fe09], 0
06549ECF 7405 je 0x6549ed6
06549ED1 e82a61abf9 call 0
06549ED6 64488b042500000000 mov rax, qword ptr fs:[0]
06549EDF 48833de9fde90300 cmp qword ptr [rip + 0x3e9fde9], 0
06549EE7 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
06549EEF 7405 je 0x6549ef6
06549EF1 e80a61abf9 call 0
06549EF6 64488b042500000000 mov rax, qword ptr fs:[0]
06549EFF 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
06549F06 4101c6 add r14d, eax
06549F09 43f644b71504 test byte ptr [r15 + r14*4 + 0x15], 4
06549F0F 0f84c3010000 je 0x654a0d8
06549F15 66833d0bccae0500 cmp word ptr [rip + 0x5aecc0b], 0
06549F1D 0f846d010000 je 0x654a090
06549F23 4c8b355ecaae05 mov r14, qword ptr [rip + 0x5aeca5e]
06549F2A 48833d66fde90300 cmp qword ptr [rip + 0x3e9fd66], 0
06549F32 458b6618 mov r12d, dword ptr [r14 + 0x18]
06549F36 0f85bc0a0000 jne 0x654a9f8
06549F3C 64488b042500000000 mov rax, qword ptr fs:[0]
06549F45 f68010ffffff06 test byte ptr [rax - 0xf0], 6
06549F4C 0f8486000000 je 0x6549fd8
06549F52 488b056fb42708 mov rax, qword ptr [rip + 0x827b46f]
06549F59 e981000000 jmp 0x6549fdf
06549F5E 8b1594cbe507 mov edx, dword ptr [rip + 0x7e5cb94]
06549F64 85d2 test edx, edx
06549F66 742c je 0x6549f94
06549F68 488b0d91cbe507 mov rcx, qword ptr [rip + 0x7e5cb91]
06549F6F 8d7aff lea edi, [rdx - 1]
06549F72 89fe mov esi, edi
06549F74 81e60883de4b and esi, 0x4bde8308
06549F7A 448b04f1 mov r8d, dword ptr [rcx + rsi*8]
06549F7E 4181f8bfa98092 cmp r8d, 0x9280a9bf
06549F85 0f8405030000 je 0x654a290
06549F8B 4585c0 test r8d, r8d
06549F8E 0f85d2020000 jne 0x654a266
06549F94 8b159ecbe507 mov edx, dword ptr [rip + 0x7e5cb9e]
06549F9A 85d2 test edx, edx
06549F9C 742c je 0x6549fca
06549F9E 488b0d9bcbe507 mov rcx, qword ptr [rip + 0x7e5cb9b]
06549FA5 8d7aff lea edi, [rdx - 1]
06549FA8 89fe mov esi, edi
06549FAA 81e60883de4b and esi, 0x4bde8308
06549FB0 448b04f1 mov r8d, dword ptr [rcx + rsi*8]
06549FB4 4181f8bfa98092 cmp r8d, 0x9280a9bf
06549FBB 0f845b030000 je 0x654a31c
06549FC1 4585c0 test r8d, r8d
06549FC4 0f8528030000 jne 0x654a2f2
06549FCA 31c9 xor ecx, ecx
06549FCC e9eb020000 jmp 0x654a2bc
06549FD1 31c0 xor eax, eax
06549FD3 e92cfeffff jmp 0x6549e04
06549FD8 488d05ddb32708 lea rax, [rip + 0x827b3dd]
06549FDF 8b00 mov eax, dword ptr [rax]
06549FE1 41f6c401 test r12b, 1
06549FE5 0f85dd020000 jne 0x654a2c8
06549FEB 4183e402 and r12d, 2
06549FEF 4489e1 mov ecx, r12d
06549FF2 83f901 cmp ecx, 1
06549FF5 be03000000 mov esi, 3
06549FFA 83de00 sbb esi, 0
06549FFD 31d2 xor edx, edx
06549FFF 31c9 xor ecx, ecx
0654A001 f7f6 div esi
0654A003 498b14d6 mov rdx, qword ptr [r14 + rdx*8]
0654A007 0fb7051acbae05 movzx eax, word ptr [rip + 0x5aecb1a]
0654A00E 4885d2 test rdx, rdx
0654A011 7404 je 0x654a017
0654A013 488b4a28 mov rcx, qword ptr [rdx + 0x28]
0654A017 4885c0 test rax, rax
0654A01A 7474 je 0x654a090
0654A01C 4189c5 mov r13d, eax
0654A01F 41c1ed02 shr r13d, 2
0654A023 4a394ceb40 cmp qword ptr [rbx + r13*8 + 0x40], rcx
0654A028 7466 je 0x654a090
0654A02A 4a894ceb40 mov qword ptr [rbx + r13*8 + 0x40], rcx
0654A02F 2403 and al, 3
0654A031 b901000000 mov ecx, 1
0654A036 c4e2f9f7c1 shlx rax, rcx, rax
0654A03B 48094320 or qword ptr [rbx + 0x20], rax
0654A03F 4a8b84eb80e70000 mov rax, qword ptr [rbx + r13*8 + 0xe780]
0654A047 4885c0 test rax, rax
0654A04A 742d je 0x654a079
0654A04C 482b053d4de707 sub rax, qword ptr [rip + 0x7e74d3d]
0654A053 8b0d4b4de707 mov ecx, dword ptr [rip + 0x7e74d4b]
0654A059 31d2 xor edx, edx
0654A05B 48f7f1 div rcx
0654A05E 488b0d334de707 mov rcx, qword ptr [rip + 0x7e74d33]
0654A065 89c0 mov eax, eax
0654A067 488d0480 lea rax, [rax + rax*4]
0654A06B 48c1e004 shl rax, 4
0654A06F ff4c0120 dec dword ptr [rcx + rax + 0x20]
0654A073 0f848f080000 je 0x654a908
0654A079 4ac784eb80e7000000000000 mov qword ptr [rbx + r13*8 + 0xe780], 0
0654A085 6642c7846b006200000000 mov word ptr [rbx + r13*2 + 0x6200], 0
0654A090 48833d40fce90300 cmp qword ptr [rip + 0x3e9fc40], 0
0654A098 7405 je 0x654a09f
0654A09A e8615fabf9 call 0
0654A09F 64488b042500000000 mov rax, qword ptr fs:[0]
0654A0A8 48833d20fce90300 cmp qword ptr [rip + 0x3e9fc20], 0
0654A0B0 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654A0B8 7405 je 0x654a0bf
0654A0BA e8415fabf9 call 0
0654A0BF 64488b042500000000 mov rax, qword ptr fs:[0]
0654A0C8 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654A0CF 4101c6 add r14d, eax
0654A0D2 438064b715fb and byte ptr [r15 + r14*4 + 0x15], 0xfb
0654A0D8 48833df8fbe90300 cmp qword ptr [rip + 0x3e9fbf8], 0
0654A0E0 7405 je 0x654a0e7
0654A0E2 e8195fabf9 call 0
0654A0E7 64488b042500000000 mov rax, qword ptr fs:[0]
0654A0F0 48833dd8fbe90300 cmp qword ptr [rip + 0x3e9fbd8], 0
0654A0F8 440fb6b0bcfeffff movzx r14d, byte ptr [rax - 0x144]
0654A100 7405 je 0x654a107
0654A102 e8f95eabf9 call 0
0654A107 64488b042500000000 mov rax, qword ptr fs:[0]
0654A110 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654A117 4101c6 add r14d, eax
0654A11A 43f644b71420 test byte ptr [r15 + r14*4 + 0x14], 0x20
0654A120 0f84dd000000 je 0x654a203
0654A126 440fb735f6c9ae05 movzx r14d, word ptr [rip + 0x5aec9f6]
0654A12E 4d85f6 test r14, r14
0654A131 0f8486000000 je 0x654a1bd
0654A137 8b45c8 mov eax, dword ptr [rbp - 0x38]
0654A13A 4589f5 mov r13d, r14d
0654A13D 4c8d25ecb2ae05 lea r12, [rip + 0x5aeb2ec]
0654A144 41c1ed02 shr r13d, 2
0654A148 4869c090020000 imul rax, rax, 0x290
0654A14F 4901c4 add r12, rax
0654A152 4a8b84ebc0da0000 mov rax, qword ptr [rbx + r13*8 + 0xdac0]
0654A15A 4885c0 test rax, rax
0654A15D 742d je 0x654a18c
0654A15F 482b052a4ce707 sub rax, qword ptr [rip + 0x7e74c2a]
0654A166 8b0d384ce707 mov ecx, dword ptr [rip + 0x7e74c38]
0654A16C 31d2 xor edx, edx
0654A16E 48f7f1 div rcx
0654A171 488b0d204ce707 mov rcx, qword ptr [rip + 0x7e74c20]
0654A178 89c0 mov eax, eax
0654A17A 488d0480 lea rax, [rax + rax*4]
0654A17E 48c1e004 shl rax, 4
0654A182 ff4c0120 dec dword ptr [rcx + rax + 0x20]
0654A186 0f84e9060000 je 0x654a875
0654A18C 4180e603 and r14b, 3
0654A190 b800100000 mov eax, 0x1000
0654A195 4ac784ebc0da000000000000 mov qword ptr [rbx + r13*8 + 0xdac0], 0
0654A1A1 4e89a4eb40550000 mov qword ptr [rbx + r13*8 + 0x5540], r12
0654A1A9 6642c7846b807000009002 mov word ptr [rbx + r13*2 + 0x7080], 0x290
0654A1B4 c4e289f7c0 shlx rax, rax, r14
0654A1B9 48094320 or qword ptr [rbx + 0x20], rax
0654A1BD 48833d13fbe90300 cmp qword ptr [rip + 0x3e9fb13], 0
0654A1C5 7405 je 0x654a1cc
0654A1C7 e8345eabf9 call 0
0654A1CC 64488b042500000000 mov rax, qword ptr fs:[0]
0654A1D5 48833df3fae90300 cmp qword ptr [rip + 0x3e9faf3], 0
0654A1DD 0fb698bcfeffff movzx ebx, byte ptr [rax - 0x144]
0654A1E4 7405 je 0x654a1eb
0654A1E6 e8155eabf9 call 0
0654A1EB 64488b042500000000 mov rax, qword ptr fs:[0]
0654A1F4 0fb68008fcffff movzx eax, byte ptr [rax - 0x3f8]
0654A1FB 01c3 add ebx, eax
0654A1FD 4180649f14df and byte ptr [r15 + rbx*4 + 0x14], 0xdf
0654A203 4883c418 add rsp, 0x18
0654A207 5b pop rbx
0654A208 415c pop r12
0654A20A 415d pop r13
0654A20C 415e pop r14
0654A20E 415f pop r15
0654A210 5d pop rbp
0654A211 c3 ret
0654A212 498b4e20 mov rcx, qword ptr [r14 + 0x20]
0654A216 31f6 xor esi, esi
0654A218 4889ca mov rdx, rcx
0654A21B 48c1ea20 shr rdx, 0x20
0654A21F 4183e402 and r12d, 2
0654A223 400f95c6 setne sil
0654A227 31ff xor edi, edi
0654A229 ffc6 inc esi
0654A22B 39c2 cmp edx, eax
0654A22D 0f47fe cmova edi, esi
0654A230 01cf add edi, ecx
0654A232 4489e1 mov ecx, r12d
0654A235 89f8 mov eax, edi
0654A237 e916faffff jmp 0x6549c52
0654A23C 498b4e20 mov rcx, qword ptr [r14 + 0x20]
0654A240 31f6 xor esi, esi
0654A242 4889ca mov rdx, rcx
0654A245 48c1ea20 shr rdx, 0x20
0654A249 4183e402 and r12d, 2
0654A24D 400f95c6 setne sil
0654A251 31ff xor edi, edi
0654A253 ffc6 inc esi
0654A255 39c2 cmp edx, eax
0654A257 0f47fe cmova edi, esi
0654A25A 01cf add edi, ecx
0654A25C 4489e1 mov ecx, r12d
0654A25F 89f8 mov eax, edi
0654A261 e96efbffff jmp 0x6549dd4
0654A266 89ff mov edi, edi
0654A268 4c8d4108 lea r8, [rcx + 8]
0654A26C 498d34f0 lea rsi, [r8 + rsi*8]
0654A270 4829ce sub rsi, rcx
0654A273 48c1ee03 shr rsi, 3
0654A277 21fe and esi, edi
0654A279 448b0cf1 mov r9d, dword ptr [rcx + rsi*8]
0654A27D 4181f9bfa98092 cmp r9d, 0x9280a9bf
0654A284 740a je 0x654a290
0654A286 4585c9 test r9d, r9d
0654A289 75e1 jne 0x654a26c
0654A28B e904fdffff jmp 0x6549f94
0654A290 488d34f1 lea rsi, [rcx + rsi*8]
0654A294 4829ce sub rsi, rcx
0654A297 48c1ee03 shr rsi, 3
0654A29B 39f2 cmp edx, esi
0654A29D 0f84f1fcffff je 0x6549f94
0654A2A3 89f6 mov esi, esi
0654A2A5 833cf100 cmp dword ptr [rcx + rsi*8], 0
0654A2A9 0f8434080000 je 0x654aae3
0654A2AF 39d6 cmp esi, edx
0654A2B1 0f84ddfcffff je 0x6549f94
0654A2B7 0fb74cf104 movzx ecx, word ptr [rcx + rsi*8 + 4]
0654A2BC 66890d5b8aaf05 mov word ptr [rip + 0x5af8a5b], cx
0654A2C3 e92ffbffff jmp 0x6549df7
0654A2C8 498b4e20 mov rcx, qword ptr [r14 + 0x20]
0654A2CC 31f6 xor esi, esi
0654A2CE 4889ca mov rdx, rcx
0654A2D1 48c1ea20 shr rdx, 0x20
0654A2D5 4183e402 and r12d, 2
0654A2D9 400f95c6 setne sil
0654A2DD 31ff xor edi, edi
0654A2DF ffc6 inc esi
0654A2E1 39c2 cmp edx, eax
0654A2E3 0f47fe cmova edi, esi
0654A2E6 01cf add edi, ecx
0654A2E8 4489e1 mov ecx, r12d
0654A2EB 89f8 mov eax, edi
0654A2ED e900fdffff jmp 0x6549ff2
0654A2F2 89ff mov edi, edi
0654A2F4 4c8d4108 lea r8, [rcx + 8]
0654A2F8 498d34f0 lea rsi, [r8 + rsi*8]
0654A2FC 4829ce sub rsi, rcx
0654A2FF 48c1ee03 shr rsi, 3
0654A303 21fe and esi, edi
0654A305 448b0cf1 mov r9d, dword ptr [rcx + rsi*8]
0654A309 4181f9bfa98092 cmp r9d, 0x9280a9bf
0654A310 740a je 0x654a31c
0654A312 4585c9 test r9d, r9d
0654A315 75e1 jne 0x654a2f8
0654A317 e9aefcffff jmp 0x6549fca
0654A31C 488d34f1 lea rsi, [rcx + rsi*8]
0654A320 4829ce sub rsi, rcx
0654A323 48c1ee03 shr rsi, 3
0654A327 39f2 cmp edx, esi
0654A329 0f849bfcffff je 0x6549fca
0654A32F 89f6 mov esi, esi
0654A331 833cf100 cmp dword ptr [rcx + rsi*8], 0
0654A335 7504 jne 0x654a33b
0654A337 ffc6 inc esi
0654A339 ebec jmp 0x654a327
0654A33B 39d6 cmp esi, edx
0654A33D 0f8487fcffff je 0x6549fca
0654A343 e96fffffff jmp 0x654a2b7
0654A348 4801c1 add rcx, rax
0654A34B 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654A353 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654A35A 488908 mov qword ptr [rax], rcx
0654A35D 4883c138 add rcx, 0x38
0654A361 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654A368 ff8388210100 inc dword ptr [rbx + 0x12188]
0654A36E 4c8bb318210100 mov r14, qword ptr [rbx + 0x12118]
0654A375 418b06 mov eax, dword ptr [r14]
0654A378 a90000000c test eax, 0xc000000
0654A37D 0f8556f9ffff jne 0x6549cd9
0654A383 8b059f9c6504 mov eax, dword ptr [rip + 0x4659c9f]
0654A389 418b0e mov ecx, dword ptr [r14]
0654A38C 0fb6cd movzx ecx, ch
0654A38F d1e8 shr eax, 1
0654A391 39c1 cmp ecx, eax
0654A393 7723 ja 0x654a3b8
0654A395 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654A39B 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654A3A1 31d2 xor edx, edx
0654A3A3 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654A3A9 0f42d0 cmovb edx, eax
0654A3AC d1e8 shr eax, 1
0654A3AE 01d1 add ecx, edx
0654A3B0 39c1 cmp ecx, eax
0654A3B2 0f8621f9ffff jbe 0x6549cd9
0654A3B8 41bc0000000e mov r12d, 0xe000000
0654A3BE 418b06 mov eax, dword ptr [r14]
0654A3C1 4421e0 and eax, r12d
0654A3C4 3d00000002 cmp eax, 0x2000000
0654A3C9 0f851b070000 jne 0x654aaea
0654A3CF 4889df mov rdi, rbx
0654A3D2 e869a2fe01 call 0x8534640
0654A3D7 e9fdf8ffff jmp 0x6549cd9
0654A3DC 4801c1 add rcx, rax
0654A3DF 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654A3E7 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654A3EE 488908 mov qword ptr [rax], rcx
0654A3F1 4883c138 add rcx, 0x38
0654A3F5 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654A3FC ff8388210100 inc dword ptr [rbx + 0x12188]
0654A402 4c8bb318210100 mov r14, qword ptr [rbx + 0x12118]
0654A409 418b06 mov eax, dword ptr [r14]
0654A40C a90000000c test eax, 0xc000000
0654A411 0f8551faffff jne 0x6549e68
0654A417 8b050b9c6504 mov eax, dword ptr [rip + 0x4659c0b]
0654A41D 418b0e mov ecx, dword ptr [r14]
0654A420 0fb6cd movzx ecx, ch
0654A423 d1e8 shr eax, 1
0654A425 39c1 cmp ecx, eax
0654A427 7723 ja 0x654a44c
0654A429 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654A42F 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654A435 31d2 xor edx, edx
0654A437 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654A43D 0f42d0 cmovb edx, eax
0654A440 d1e8 shr eax, 1
0654A442 01d1 add ecx, edx
0654A444 39c1 cmp ecx, eax
0654A446 0f861cfaffff jbe 0x6549e68
0654A44C 41bc0000000e mov r12d, 0xe000000
0654A452 418b06 mov eax, dword ptr [r14]
0654A455 4421e0 and eax, r12d
0654A458 3d00000002 cmp eax, 0x2000000
0654A45D 0f8594060000 jne 0x654aaf7
0654A463 4889df mov rdi, rbx
0654A466 e8d5a1fe01 call 0x8534640
0654A46B e9f8f9ffff jmp 0x6549e68
0654A470 4801c1 add rcx, rax
0654A473 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654A47B 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654A482 488908 mov qword ptr [rax], rcx
0654A485 4883c138 add rcx, 0x38
0654A489 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654A490 ff8388210100 inc dword ptr [rbx + 0x12188]
0654A496 488bb318210100 mov rsi, qword ptr [rbx + 0x12118]
0654A49D 8b06 mov eax, dword ptr [rsi]
0654A49F a90000000c test eax, 0xc000000
0654A4A4 0f8558efffff jne 0x6549402
0654A4AA 8b05789b6504 mov eax, dword ptr [rip + 0x4659b78]
0654A4B0 8b0e mov ecx, dword ptr [rsi]
0654A4B2 0fb6cd movzx ecx, ch
0654A4B5 d1e8 shr eax, 1
0654A4B7 39c1 cmp ecx, eax
0654A4B9 7723 ja 0x654a4de
0654A4BB 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654A4C1 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654A4C7 31d2 xor edx, edx
0654A4C9 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654A4CF 0f42d0 cmovb edx, eax
0654A4D2 d1e8 shr eax, 1
0654A4D4 01d1 add ecx, edx
0654A4D6 39c1 cmp ecx, eax
0654A4D8 0f8624efffff jbe 0x6549402
0654A4DE 488975d0 mov qword ptr [rbp - 0x30], rsi
0654A4E2 b90000000e mov ecx, 0xe000000
0654A4E7 8b06 mov eax, dword ptr [rsi]
0654A4E9 21c8 and eax, ecx
0654A4EB 3d00000002 cmp eax, 0x2000000
0654A4F0 0f850e060000 jne 0x654ab04
0654A4F6 4889df mov rdi, rbx
0654A4F9 e842a1fe01 call 0x8534640
0654A4FE e9ffeeffff jmp 0x6549402
0654A503 4801c1 add rcx, rax
0654A506 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654A50E 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654A515 488908 mov qword ptr [rax], rcx
0654A518 4883c138 add rcx, 0x38
0654A51C 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654A523 ff8388210100 inc dword ptr [rbx + 0x12188]
0654A529 488bb318210100 mov rsi, qword ptr [rbx + 0x12118]
0654A530 8b06 mov eax, dword ptr [rsi]
0654A532 a90000000c test eax, 0xc000000
0654A537 0f85f1efffff jne 0x654952e
0654A53D 8b05e59a6504 mov eax, dword ptr [rip + 0x4659ae5]
0654A543 8b0e mov ecx, dword ptr [rsi]
0654A545 0fb6cd movzx ecx, ch
0654A548 d1e8 shr eax, 1
0654A54A 39c1 cmp ecx, eax
0654A54C 7723 ja 0x654a571
0654A54E 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654A554 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654A55A 31d2 xor edx, edx
0654A55C 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654A562 0f42d0 cmovb edx, eax
0654A565 d1e8 shr eax, 1
0654A567 01d1 add ecx, edx
0654A569 39c1 cmp ecx, eax
0654A56B 0f86bdefffff jbe 0x654952e
0654A571 488975d0 mov qword ptr [rbp - 0x30], rsi
0654A575 b90000000e mov ecx, 0xe000000
0654A57A 8b06 mov eax, dword ptr [rsi]
0654A57C 21c8 and eax, ecx
0654A57E 3d00000002 cmp eax, 0x2000000
0654A583 0f8594050000 jne 0x654ab1d
0654A589 4889df mov rdi, rbx
0654A58C e8afa0fe01 call 0x8534640
0654A591 e998efffff jmp 0x654952e
0654A596 4801c1 add rcx, rax
0654A599 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654A5A1 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654A5A8 488908 mov qword ptr [rax], rcx
0654A5AB 4883c138 add rcx, 0x38
0654A5AF 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654A5B6 ff8388210100 inc dword ptr [rbx + 0x12188]
0654A5BC 488bb318210100 mov rsi, qword ptr [rbx + 0x12118]
0654A5C3 8b06 mov eax, dword ptr [rsi]
0654A5C5 a90000000c test eax, 0xc000000
0654A5CA 0f8588f0ffff jne 0x6549658
0654A5D0 8b05529a6504 mov eax, dword ptr [rip + 0x4659a52]
0654A5D6 8b0e mov ecx, dword ptr [rsi]
0654A5D8 0fb6cd movzx ecx, ch
0654A5DB d1e8 shr eax, 1
0654A5DD 39c1 cmp ecx, eax
0654A5DF 7723 ja 0x654a604
0654A5E1 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654A5E7 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654A5ED 31d2 xor edx, edx
0654A5EF 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654A5F5 0f42d0 cmovb edx, eax
0654A5F8 d1e8 shr eax, 1
0654A5FA 01d1 add ecx, edx
0654A5FC 39c1 cmp ecx, eax
0654A5FE 0f8654f0ffff jbe 0x6549658
0654A604 488975d0 mov qword ptr [rbp - 0x30], rsi
0654A608 b90000000e mov ecx, 0xe000000
0654A60D 8b06 mov eax, dword ptr [rsi]
0654A60F 21c8 and eax, ecx
0654A611 3d00000002 cmp eax, 0x2000000
0654A616 0f851a050000 jne 0x654ab36
0654A61C 4889df mov rdi, rbx
0654A61F e81ca0fe01 call 0x8534640
0654A624 e92ff0ffff jmp 0x6549658
0654A629 4801c1 add rcx, rax
0654A62C 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654A634 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654A63B 488908 mov qword ptr [rax], rcx
0654A63E 4883c138 add rcx, 0x38
0654A642 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654A649 ff8388210100 inc dword ptr [rbx + 0x12188]
0654A64F 488bb318210100 mov rsi, qword ptr [rbx + 0x12118]
0654A656 8b06 mov eax, dword ptr [rsi]
0654A658 a90000000c test eax, 0xc000000
0654A65D 0f851df1ffff jne 0x6549780
0654A663 8b05bf996504 mov eax, dword ptr [rip + 0x46599bf]
0654A669 8b0e mov ecx, dword ptr [rsi]
0654A66B 0fb6cd movzx ecx, ch
0654A66E d1e8 shr eax, 1
0654A670 39c1 cmp ecx, eax
0654A672 7723 ja 0x654a697
0654A674 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654A67A 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654A680 31d2 xor edx, edx
0654A682 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654A688 0f42d0 cmovb edx, eax
0654A68B d1e8 shr eax, 1
0654A68D 01d1 add ecx, edx
0654A68F 39c1 cmp ecx, eax
0654A691 0f86e9f0ffff jbe 0x6549780
0654A697 488975d0 mov qword ptr [rbp - 0x30], rsi
0654A69B b90000000e mov ecx, 0xe000000
0654A6A0 8b06 mov eax, dword ptr [rsi]
0654A6A2 21c8 and eax, ecx
0654A6A4 3d00000002 cmp eax, 0x2000000
0654A6A9 0f85a0040000 jne 0x654ab4f
0654A6AF 4889df mov rdi, rbx
0654A6B2 e8899ffe01 call 0x8534640
0654A6B7 e9c4f0ffff jmp 0x6549780
0654A6BC 4801c1 add rcx, rax
0654A6BF 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654A6C7 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654A6CE 488908 mov qword ptr [rax], rcx
0654A6D1 4883c138 add rcx, 0x38
0654A6D5 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654A6DC ff8388210100 inc dword ptr [rbx + 0x12188]
0654A6E2 488bb318210100 mov rsi, qword ptr [rbx + 0x12118]
0654A6E9 8b06 mov eax, dword ptr [rsi]
0654A6EB a90000000c test eax, 0xc000000
0654A6F0 0f85b4f1ffff jne 0x65498aa
0654A6F6 8b052c996504 mov eax, dword ptr [rip + 0x465992c]
0654A6FC 8b0e mov ecx, dword ptr [rsi]
0654A6FE 0fb6cd movzx ecx, ch
0654A701 d1e8 shr eax, 1
0654A703 39c1 cmp ecx, eax
0654A705 7723 ja 0x654a72a
0654A707 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654A70D 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654A713 31d2 xor edx, edx
0654A715 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654A71B 0f42d0 cmovb edx, eax
0654A71E d1e8 shr eax, 1
0654A720 01d1 add ecx, edx
0654A722 39c1 cmp ecx, eax
0654A724 0f8680f1ffff jbe 0x65498aa
0654A72A 488975d0 mov qword ptr [rbp - 0x30], rsi
0654A72E b90000000e mov ecx, 0xe000000
0654A733 8b06 mov eax, dword ptr [rsi]
0654A735 21c8 and eax, ecx
0654A737 3d00000002 cmp eax, 0x2000000
0654A73C 0f8526040000 jne 0x654ab68
0654A742 4889df mov rdi, rbx
0654A745 e8f69efe01 call 0x8534640
0654A74A e95bf1ffff jmp 0x65498aa
0654A74F 4801c1 add rcx, rax
0654A752 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654A75A 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654A761 488908 mov qword ptr [rax], rcx
0654A764 4883c138 add rcx, 0x38
0654A768 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654A76F ff8388210100 inc dword ptr [rbx + 0x12188]
0654A775 488bb318210100 mov rsi, qword ptr [rbx + 0x12118]
0654A77C 8b06 mov eax, dword ptr [rsi]
0654A77E a90000000c test eax, 0xc000000
0654A783 0f854df2ffff jne 0x65499d6
0654A789 8b0599986504 mov eax, dword ptr [rip + 0x4659899]
0654A78F 8b0e mov ecx, dword ptr [rsi]
0654A791 0fb6cd movzx ecx, ch
0654A794 d1e8 shr eax, 1
0654A796 39c1 cmp ecx, eax
0654A798 7723 ja 0x654a7bd
0654A79A 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654A7A0 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654A7A6 31d2 xor edx, edx
0654A7A8 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654A7AE 0f42d0 cmovb edx, eax
0654A7B1 d1e8 shr eax, 1
0654A7B3 01d1 add ecx, edx
0654A7B5 39c1 cmp ecx, eax
0654A7B7 0f8619f2ffff jbe 0x65499d6
0654A7BD 488975d0 mov qword ptr [rbp - 0x30], rsi
0654A7C1 b90000000e mov ecx, 0xe000000
0654A7C6 8b06 mov eax, dword ptr [rsi]
0654A7C8 21c8 and eax, ecx
0654A7CA 3d00000002 cmp eax, 0x2000000
0654A7CF 0f85ac030000 jne 0x654ab81
0654A7D5 4889df mov rdi, rbx
0654A7D8 e8639efe01 call 0x8534640
0654A7DD e9f4f1ffff jmp 0x65499d6
0654A7E2 4801c1 add rcx, rax
0654A7E5 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654A7ED 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654A7F4 488908 mov qword ptr [rax], rcx
0654A7F7 4883c138 add rcx, 0x38
0654A7FB 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654A802 ff8388210100 inc dword ptr [rbx + 0x12188]
0654A808 488bb318210100 mov rsi, qword ptr [rbx + 0x12118]
0654A80F 8b06 mov eax, dword ptr [rsi]
0654A811 a90000000c test eax, 0xc000000
0654A816 0f8524f3ffff jne 0x6549b40
0654A81C 8b0506986504 mov eax, dword ptr [rip + 0x4659806]
0654A822 8b0e mov ecx, dword ptr [rsi]
0654A824 0fb6cd movzx ecx, ch
0654A827 d1e8 shr eax, 1
0654A829 39c1 cmp ecx, eax
0654A82B 7723 ja 0x654a850
0654A82D 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654A833 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654A839 31d2 xor edx, edx
0654A83B 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654A841 0f42d0 cmovb edx, eax
0654A844 d1e8 shr eax, 1
0654A846 01d1 add ecx, edx
0654A848 39c1 cmp ecx, eax
0654A84A 0f86f0f2ffff jbe 0x6549b40
0654A850 488975d0 mov qword ptr [rbp - 0x30], rsi
0654A854 b90000000e mov ecx, 0xe000000
0654A859 8b06 mov eax, dword ptr [rsi]
0654A85B 21c8 and eax, ecx
0654A85D 3d00000002 cmp eax, 0x2000000
0654A862 0f8532030000 jne 0x654ab9a
0654A868 4889df mov rdi, rbx
0654A86B e8d09dfe01 call 0x8534640
0654A870 e9cbf2ffff jmp 0x6549b40
0654A875 4801c1 add rcx, rax
0654A878 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654A880 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654A887 488908 mov qword ptr [rax], rcx
0654A88A 4883c138 add rcx, 0x38
0654A88E 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654A895 ff8388210100 inc dword ptr [rbx + 0x12188]
0654A89B 488bb318210100 mov rsi, qword ptr [rbx + 0x12118]
0654A8A2 8b06 mov eax, dword ptr [rsi]
0654A8A4 a90000000c test eax, 0xc000000
0654A8A9 0f85ddf8ffff jne 0x654a18c
0654A8AF 8b0573976504 mov eax, dword ptr [rip + 0x4659773]
0654A8B5 8b0e mov ecx, dword ptr [rsi]
0654A8B7 0fb6cd movzx ecx, ch
0654A8BA d1e8 shr eax, 1
0654A8BC 39c1 cmp ecx, eax
0654A8BE 7723 ja 0x654a8e3
0654A8C0 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654A8C6 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654A8CC 31d2 xor edx, edx
0654A8CE 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654A8D4 0f42d0 cmovb edx, eax
0654A8D7 d1e8 shr eax, 1
0654A8D9 01d1 add ecx, edx
0654A8DB 39c1 cmp ecx, eax
0654A8DD 0f86a9f8ffff jbe 0x654a18c
0654A8E3 488975c8 mov qword ptr [rbp - 0x38], rsi
0654A8E7 b90000000e mov ecx, 0xe000000
0654A8EC 8b06 mov eax, dword ptr [rsi]
0654A8EE 21c8 and eax, ecx
0654A8F0 3d00000002 cmp eax, 0x2000000
0654A8F5 0f85b8020000 jne 0x654abb3
0654A8FB 4889df mov rdi, rbx
0654A8FE e83d9dfe01 call 0x8534640
0654A903 e984f8ffff jmp 0x654a18c
0654A908 4801c1 add rcx, rax
0654A90B 48c7414000000000 mov qword ptr [rcx + 0x40], 0
0654A913 488b8380210100 mov rax, qword ptr [rbx + 0x12180]
0654A91A 488908 mov qword ptr [rax], rcx
0654A91D 4883c138 add rcx, 0x38
0654A921 48898b80210100 mov qword ptr [rbx + 0x12180], rcx
0654A928 ff8388210100 inc dword ptr [rbx + 0x12188]
0654A92E 4c8bb318210100 mov r14, qword ptr [rbx + 0x12118]
0654A935 418b06 mov eax, dword ptr [r14]
0654A938 a90000000c test eax, 0xc000000
0654A93D 0f8536f7ffff jne 0x654a079
0654A943 8b05df966504 mov eax, dword ptr [rip + 0x46596df]
0654A949 418b0e mov ecx, dword ptr [r14]
0654A94C 0fb6cd movzx ecx, ch
0654A94F d1e8 shr eax, 1
0654A951 39c1 cmp ecx, eax
0654A953 7723 ja 0x654a978
0654A955 8b8338210100 mov eax, dword ptr [rbx + 0x12138]
0654A95B 8b8b40210100 mov ecx, dword ptr [rbx + 0x12140]
0654A961 31d2 xor edx, edx
0654A963 2b8b3c210100 sub ecx, dword ptr [rbx + 0x1213c]
0654A969 0f42d0 cmovb edx, eax
0654A96C d1e8 shr eax, 1
0654A96E 01d1 add ecx, edx
0654A970 39c1 cmp ecx, eax
0654A972 0f8601f7ffff jbe 0x654a079
0654A978 41bc0000000e mov r12d, 0xe000000
0654A97E 418b06 mov eax, dword ptr [r14]
0654A981 4421e0 and eax, r12d
0654A984 3d00000002 cmp eax, 0x2000000
0654A989 0f853d020000 jne 0x654abcc
0654A98F 4889df mov rdi, rbx
0654A992 e8a99cfe01 call 0x8534640
0654A997 e9ddf6ffff jmp 0x654a079
0654A99C e85f56abf9 call 0
0654A9A1 e925e9ffff jmp 0x65492cb
0654A9A6 e85556abf9 call 0
0654A9AB e93ae9ffff jmp 0x65492ea
0654A9B0 e84b56abf9 call 0
0654A9B5 64488b042500000000 mov rax, qword ptr fs:[0]
0654A9BE 418b4e18 mov ecx, dword ptr [r14 + 0x18]
0654A9C2 f68010ffffff06 test byte ptr [rax - 0xf0], 6
0654A9C9 7458 je 0x654aa23
0654A9CB 488b05f6a92708 mov rax, qword ptr [rip + 0x827a9f6]
0654A9D2 eb56 jmp 0x654aa2a
0654A9D4 e82756abf9 call 0
0654A9D9 64488b042500000000 mov rax, qword ptr fs:[0]
0654A9E2 418b4e18 mov ecx, dword ptr [r14 + 0x18]
0654A9E6 f68010ffffff06 test byte ptr [rax - 0xf0], 6
0654A9ED 7474 je 0x654aa63
0654A9EF 488b05d2a92708 mov rax, qword ptr [rip + 0x827a9d2]
0654A9F6 eb72 jmp 0x654aa6a
0654A9F8 e80356abf9 call 0
0654A9FD 64488b042500000000 mov rax, qword ptr fs:[0]
0654AA06 418b4e18 mov ecx, dword ptr [r14 + 0x18]
0654AA0A f68010ffffff06 test byte ptr [rax - 0xf0], 6
0654AA11 0f848c000000 je 0x654aaa3
0654AA17 488b05aaa92708 mov rax, qword ptr [rip + 0x827a9aa]
0654AA1E e987000000 jmp 0x654aaaa
0654AA23 488d0592a92708 lea rax, [rip + 0x827a992]
0654AA2A 8b00 mov eax, dword ptr [rax]
0654AA2C 83e102 and ecx, 2
0654AA2F 41f6c401 test r12b, 1
0654AA33 0f8419f2ffff je 0x6549c52
0654AA39 498b5620 mov rdx, qword ptr [r14 + 0x20]
0654AA3D bf02000000 mov edi, 2
0654AA42 4889d6 mov rsi, rdx
0654AA45 48c1ee20 shr rsi, 0x20
0654AA49 83f901 cmp ecx, 1
0654AA4C 83df00 sbb edi, 0
0654AA4F 4531c0 xor r8d, r8d
0654AA52 39c6 cmp esi, eax
0654AA54 440f47c7 cmova r8d, edi
0654AA58 4101d0 add r8d, edx
0654AA5B 4489c0 mov eax, r8d
0654AA5E e9eff1ffff jmp 0x6549c52
0654AA63 488d0552a92708 lea rax, [rip + 0x827a952]
0654AA6A 8b00 mov eax, dword ptr [rax]
0654AA6C 83e102 and ecx, 2
0654AA6F 41f6c401 test r12b, 1
0654AA73 0f845bf3ffff je 0x6549dd4
0654AA79 498b5620 mov rdx, qword ptr [r14 + 0x20]
0654AA7D bf02000000 mov edi, 2
0654AA82 4889d6 mov rsi, rdx
0654AA85 48c1ee20 shr rsi, 0x20
0654AA89 83f901 cmp ecx, 1
0654AA8C 83df00 sbb edi, 0
0654AA8F 4531c0 xor r8d, r8d
0654AA92 39c6 cmp esi, eax
0654AA94 440f47c7 cmova r8d, edi
0654AA98 4101d0 add r8d, edx
0654AA9B 4489c0 mov eax, r8d
0654AA9E e931f3ffff jmp 0x6549dd4
0654AAA3 488d0512a92708 lea rax, [rip + 0x827a912]
0654AAAA 8b00 mov eax, dword ptr [rax]
0654AAAC 83e102 and ecx, 2
0654AAAF 41f6c401 test r12b, 1
0654AAB3 0f8439f5ffff je 0x6549ff2
0654AAB9 498b5620 mov rdx, qword ptr [r14 + 0x20]
0654AABD bf02000000 mov edi, 2
0654AAC2 4889d6 mov rsi, rdx
0654AAC5 48c1ee20 shr rsi, 0x20
0654AAC9 83f901 cmp ecx, 1
0654AACC 83df00 sbb edi, 0
0654AACF 4531c0 xor r8d, r8d
0654AAD2 39c6 cmp esi, eax
0654AAD4 440f47c7 cmova r8d, edi
0654AAD8 4101d0 add r8d, edx
0654AADB 4489c0 mov eax, r8d
0654AADE e90ff5ffff jmp 0x6549ff2
0654AAE3 ffc6 inc esi
0654AAE5 e9b1f7ffff jmp 0x654a29b
0654AAEA 4c89f7 mov rdi, r14
0654AAED e87eaddcfa call 0x1315870
0654AAF2 e9c7f8ffff jmp 0x654a3be
0654AAF7 4c89f7 mov rdi, r14
0654AAFA e871addcfa call 0x1315870
0654AAFF e94ef9ffff jmp 0x654a452
0654AB04 488b7dd0 mov rdi, qword ptr [rbp - 0x30]
0654AB08 e863addcfa call 0x1315870
0654AB0D 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654AB11 b90000000e mov ecx, 0xe000000
0654AB16 8b00 mov eax, dword ptr [rax]
0654AB18 e9ccf9ffff jmp 0x654a4e9
0654AB1D 488b7dd0 mov rdi, qword ptr [rbp - 0x30]
0654AB21 e84aaddcfa call 0x1315870
0654AB26 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654AB2A b90000000e mov ecx, 0xe000000
0654AB2F 8b00 mov eax, dword ptr [rax]
0654AB31 e946faffff jmp 0x654a57c
0654AB36 488b7dd0 mov rdi, qword ptr [rbp - 0x30]
0654AB3A e831addcfa call 0x1315870
0654AB3F 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654AB43 b90000000e mov ecx, 0xe000000
0654AB48 8b00 mov eax, dword ptr [rax]
0654AB4A e9c0faffff jmp 0x654a60f
0654AB4F 488b7dd0 mov rdi, qword ptr [rbp - 0x30]
0654AB53 e818addcfa call 0x1315870
0654AB58 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654AB5C b90000000e mov ecx, 0xe000000
0654AB61 8b00 mov eax, dword ptr [rax]
0654AB63 e93afbffff jmp 0x654a6a2
0654AB68 488b7dd0 mov rdi, qword ptr [rbp - 0x30]
0654AB6C e8ffacdcfa call 0x1315870
0654AB71 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654AB75 b90000000e mov ecx, 0xe000000
0654AB7A 8b00 mov eax, dword ptr [rax]
0654AB7C e9b4fbffff jmp 0x654a735
0654AB81 488b7dd0 mov rdi, qword ptr [rbp - 0x30]
0654AB85 e8e6acdcfa call 0x1315870
0654AB8A 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654AB8E b90000000e mov ecx, 0xe000000
0654AB93 8b00 mov eax, dword ptr [rax]
0654AB95 e92efcffff jmp 0x654a7c8
0654AB9A 488b7dd0 mov rdi, qword ptr [rbp - 0x30]
0654AB9E e8cdacdcfa call 0x1315870
0654ABA3 488b45d0 mov rax, qword ptr [rbp - 0x30]
0654ABA7 b90000000e mov ecx, 0xe000000
0654ABAC 8b00 mov eax, dword ptr [rax]
0654ABAE e9a8fcffff jmp 0x654a85b
0654ABB3 488b7dc8 mov rdi, qword ptr [rbp - 0x38]
0654ABB7 e8b4acdcfa call 0x1315870
0654ABBC 488b45c8 mov rax, qword ptr [rbp - 0x38]
0654ABC0 b90000000e mov ecx, 0xe000000
0654ABC5 8b00 mov eax, dword ptr [rax]
0654ABC7 e922fdffff jmp 0x654a8ee
0654ABCC 4c89f7 mov rdi, r14
0654ABCF e89cacdcfa call 0x1315870
0654ABD4 e9a5fdffff jmp 0x654a97e
