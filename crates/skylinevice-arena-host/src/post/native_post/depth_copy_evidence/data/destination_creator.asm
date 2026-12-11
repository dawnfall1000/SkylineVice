03FD140C: 488b8568ffffff mov rax, qword ptr [rbp - 0x98]
03FD1413: 8b0d97977209 mov ecx, dword ptr [rip + 0x9729797]
03FD1419: 66898574ffffff mov word ptr [rbp - 0x8c], ax
03FD1420: 488b8560ffffff mov rax, qword ptr [rbp - 0xa0]
03FD1427: 66898576ffffff mov word ptr [rbp - 0x8a], ax
03FD142E: 66c78578ffffff0100 mov word ptr [rbp - 0x88], 1
03FD1437: c6857effffff01 mov byte ptr [rbp - 0x82], 1
03FD143E: c7857affffff0128ff00 mov dword ptr [rbp - 0x86], 0xff2801
03FD1448: c6458100 mov byte ptr [rbp - 0x7f], 0
03FD144C: 66c7857fffffff0000 mov word ptr [rbp - 0x81], 0
03FD1455: 3b0d05df7209 cmp ecx, dword ptr [rip + 0x972df05]
03FD145B: 7513 jne 0x3fd1470
03FD145D: 8b0d01df7209 mov ecx, dword ptr [rip + 0x972df01]
03FD1463: b848010000 mov eax, 0x148
03FD1468: 390d46977209 cmp dword ptr [rip + 0x9729746], ecx
03FD146E: 7409 je 0x3fd1479
03FD1470: b8c8010000 mov eax, 0x1c8
03FD1475: c6458110 mov byte ptr [rbp - 0x7f], 0x10
03FD1479: 488b35b0dcf307 mov rsi, qword ptr [rip + 0x7f3dcb0]
03FD1480: 488d4db0 lea rcx, [rbp - 0x50]
03FD1484: 31db xor ebx, ebx
03FD1486: 488919 mov qword ptr [rcx], rbx
03FD1489: 4883ec08 sub rsp, 8
03FD148D: 488d9574ffffff lea rdx, [rbp - 0x8c]
03FD1494: bfa500ae00 mov edi, 0xae00a5
03FD1499: 41b801000000 mov r8d, 1
03FD149F: 4531c9 xor r9d, r9d
03FD14A2: 53 push rbx
03FD14A3: 6a00 push 0
03FD14A5: 50 push rax
03FD14A6: e8e59189ff call 0x386a690
03FD14AB: 4883c420 add rsp, 0x20
03FD14AF: 488d75a0 lea rsi, [rbp - 0x60]
03FD14B3: 48890576dcf307 mov qword ptr [rip + 0x7f3dc76], rax
03FD14BA: 488b157fdcf307 mov rdx, qword ptr [rip + 0x7f3dc7f]
03FD14C1: 48891e mov qword ptr [rsi], rbx
03FD14C4: c74608ff0f0000 mov dword ptr [rsi + 8], 0xfff
03FD14CB: 66c7460c0001 mov word ptr [rsi + 0xc], 0x100
03FD14D1: c6460e01 mov byte ptr [rsi + 0xe], 1
03FD14D5: 488b7808 mov rdi, qword ptr [rax + 8]
03FD14D9: e8728dbffd call 0x1bca250
03FD14DE: 4889055bdcf307 mov qword ptr [rip + 0x7f3dc5b], rax
03FD14E5: 8b05c5967209 mov eax, dword ptr [rip + 0x97296c5]
03FD14EB: 3b056fde7209 cmp eax, dword ptr [rip + 0x972de6f]
03FD14F1: 7569 jne 0x3fd155c
03FD14F3: 8b056bde7209 mov eax, dword ptr [rip + 0x972de6b]
03FD14F9: 3905b5967209 cmp dword ptr [rip + 0x97296b5], eax
03FD14FF: 755b jne 0x3fd155c
03FD1501: 488b1d30dcf307 mov rbx, qword ptr [rip + 0x7f3dc30]
03FD1508: 4885db test rbx, rbx
03FD150B: 0f84b0000000 je 0x3fd15c1
03FD1511: 488b4308 mov rax, qword ptr [rbx + 8]
03FD1515: 4885c0 test rax, rax
03FD1518: 7429 je 0x3fd1543
03FD151A: f6401004 test byte ptr [rax + 0x10], 4
03FD151E: 7523 jne 0x3fd1543
03FD1520: 488b4030 mov rax, qword ptr [rax + 0x30]
03FD1524: 4885c0 test rax, rax
03FD1527: 741a je 0x3fd1543
03FD1529: 488b08 mov rcx, qword ptr [rax]
03FD152C: 89ca mov edx, ecx
03FD152E: 83e207 and edx, 7
03FD1531: 83fa02 cmp edx, 2
03FD1534: 0f8431030000 je 0x3fd186b
03FD153A: 4883e1f8 and rcx, 0xfffffffffffffff8
03FD153E: 4889c8 mov rax, rcx
03FD1541: 75e6 jne 0x3fd1529
03FD1543: 4889df mov rdi, rbx
03FD1546: e865a5bffd call 0x1bcbab0
03FD154B: be20000000 mov esi, 0x20
03FD1550: 4889df mov rdi, rbx
03FD1553: e848373dfc call 0x3a4ca0
03FD1558: 31c0 xor eax, eax
03FD155A: eb5e jmp 0x3fd15ba
03FD155C: c5f81005fcf6ad05 vmovups xmm0, xmmword ptr [rip + 0x5adf6fc]
03FD1564: 488b05c5dbf307 mov rax, qword ptr [rip + 0x7f3dbc5]
03FD156B: 488b15c6dbf307 mov rdx, qword ptr [rip + 0x7f3dbc6]
03FD1572: c5f81145b0 vmovups xmmword ptr [rbp - 0x50], xmm0
03FD1577: c745c0ff0f0000 mov dword ptr [rbp - 0x40], 0xfff
03FD157E: 48c745c400000000 mov qword ptr [rbp - 0x3c], 0
03FD1586: 0fb64813 movzx ecx, byte ptr [rax + 0x13]
03FD158A: 4883f937 cmp rcx, 0x37
03FD158E: 7714 ja 0x3fd15a4
03FD1590: 48be0000100000018000 movabs rsi, 0x80010000100000
03FD159A: 480fa3ce bt rsi, rcx
03FD159E: 0f82be020000 jb 0x3fd1862
03FD15A4: 83f976 cmp ecx, 0x76
03FD15A7: 0f84b5020000 je 0x3fd1862
03FD15AD: 488b7808 mov rdi, qword ptr [rax + 8]
03FD15B1: 488d75b0 lea rsi, [rbp - 0x50]
03FD15B5: e8c681bffd call 0x1bc9780
03FD15BA: 48890577dbf307 mov qword ptr [rip + 0x7f3db77], rax
