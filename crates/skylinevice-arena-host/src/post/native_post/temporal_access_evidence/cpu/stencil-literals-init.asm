062954C0: 55 push rbp
062954C1: 4889e5 mov rbp, rsp
062954C4: 4157 push r15
062954C6: 4156 push r14
062954C8: 4155 push r13
062954CA: 4154 push r12
062954CC: 53 push rbx
062954CD: 4883ec68 sub rsp, 0x68
062954D1: 488b05d04a1504 mov rax, qword ptr [rip + 0x4154ad0]
062954D8: 488d154135aafd lea rdx, [rip - 0x255cabf]
062954DF: 488d3d3a981305 lea rdi, [rip + 0x513983a]
062954E6: 488d357334aafd lea rsi, [rip - 0x255cb8d]
062954ED: c5f857c0 vxorps xmm0, xmm0, xmm0
062954F1: 4531ff xor r15d, r15d
062954F4: 488b00 mov rax, qword ptr [rax]
062954F7: 488945d0 mov qword ptr [rbp - 0x30], rax
062954FB: 488d05ce34aafd lea rax, [rip - 0x255cb32]
06295502: 48891597971305 mov qword ptr [rip + 0x5139797], rdx
06295509: 488d15a0971305 lea rdx, [rip + 0x51397a0]
06295510: 44883d68981305 mov byte ptr [rip + 0x5139868], r15b
06295517: c5f81105f9971305 vmovups xmmword ptr [rip + 0x51397f9], xmm0
0629551F: c5f81105fd971305 vmovups xmmword ptr [rip + 0x51397fd], xmm0
06295527: c5f8110508981305 vmovups xmmword ptr [rip + 0x5139808], xmm0
0629552F: 4c893d0e981305 mov qword ptr [rip + 0x513980e], r15
06295536: c5f8110511981305 vmovups xmmword ptr [rip + 0x5139811], xmm0
0629553E: 4c893d17981305 mov qword ptr [rip + 0x5139817], r15
06295545: c5f811051a981305 vmovups xmmword ptr [rip + 0x513981a], xmm0
0629554D: 4889355c971305 mov qword ptr [rip + 0x513975c], rsi
06295554: c5f8110564971305 vmovups xmmword ptr [rip + 0x5139764], xmm0
0629555C: 4c893d11981305 mov qword ptr [rip + 0x5139811], r15
06295563: 488b0d76ff5208 mov rcx, qword ptr [rip + 0x852ff76]
0629556A: 4889051f971305 mov qword ptr [rip + 0x513971f], rax
06295571: 488d0518971305 lea rax, [rip + 0x5139718]
06295578: 48891561ff5208 mov qword ptr [rip + 0x852ff61], rdx
0629557F: 48890522971305 mov qword ptr [rip + 0x5139722], rax
06295586: 48890d0b971305 mov qword ptr [rip + 0x513970b], rcx
0629558D: 488d0d0c971305 lea rcx, [rip + 0x513970c]
06295594: 48890d1d971305 mov qword ptr [rip + 0x513971d], rcx
0629559B: e8809f92fc call 0x2bbf520
062955A0: c5fa1005344d9e03 vmovss xmm0, dword ptr [rip + 0x39e4d34]
062955A8: 488d0d2162b2fd lea rcx, [rip - 0x24d9ddf]
062955AF: b8ffffffff mov eax, 0xffffffff
062955B4: 488d1515bdd6f9 lea rdx, [rip - 0x62942eb]
062955BB: 4c893d9e981305 mov qword ptr [rip + 0x513989e], r15
062955C2: 488d352761b2fd lea rsi, [rip - 0x24d9ed9]
062955C9: 4c893d78981305 mov qword ptr [rip + 0x5139878], r15
062955D0: 44883db9971305 mov byte ptr [rip + 0x51397b9], r15b
062955D7: 66c705e4971305ffff mov word ptr [rip + 0x51397e4], 0xffff
062955E0: 48890d81981305 mov qword ptr [rip + 0x5139881], rcx
062955E7: 488b0df2fe5208 mov rcx, qword ptr [rip + 0x852fef2]
062955EE: 48893593981305 mov qword ptr [rip + 0x5139893], rsi
062955F5: 488d359413aafd lea rsi, [rip - 0x255ec6c]
062955FC: 48893595981305 mov qword ptr [rip + 0x5139895], rsi
06295603: 488d355612aafd lea rsi, [rip - 0x255edaa]
0629560A: 488935b7981305 mov qword ptr [rip + 0x51398b7], rsi
06295611: 48890d58981305 mov qword ptr [rip + 0x5139858], rcx
06295618: 488d0d59981305 lea rcx, [rip + 0x5139859]
0629561F: 48890d6a981305 mov qword ptr [rip + 0x513986a], rcx
06295626: 488d0d6b981305 lea rcx, [rip + 0x513986b]
0629562D: c5f813057399c705 vmovlps qword ptr [rip + 0x5c79973], xmm0
06295635: c4e27d18050a519e03 vbroadcastss ymm0, dword ptr [rip + 0x39e510a]
0629563E: 4c893d6b99c705 mov qword ptr [rip + 0x5c7996b], r15
06295645: 4889056c99c705 mov qword ptr [rip + 0x5c7996c], rax
0629564C: 488d057dbcd6f9 lea rax, [rip - 0x6294383]
06295653: c5fc110545971305 vmovups ymmword ptr [rip + 0x5139745], ymm0
0629565B: c5f857c0 vxorps xmm0, xmm0, xmm0
0629565F: c5f81105e9971305 vmovups xmmword ptr [rip + 0x51397e9], xmm0
06295667: 488915ea971305 mov qword ptr [rip + 0x51397ea], rdx
0629566E: 488d15eb60b2fd lea rdx, [rip - 0x24d9f15]
06295675: c5f81105bb971305 vmovups xmmword ptr [rip + 0x51397bb], xmm0
0629567D: 488905bc971305 mov qword ptr [rip + 0x51397bc], rax
06295684: 488d05dd971305 lea rax, [rip + 0x51397dd]
0629568B: 44893d2e971305 mov dword ptr [rip + 0x513972e], r15d
06295692: 488915df971305 mov qword ptr [rip + 0x51397df], rdx
06295699: 488d158012aafd lea rdx, [rip - 0x255ed80]
062956A0: 488905d9971305 mov qword ptr [rip + 0x51397d9], rax
062956A7: 488d05da971305 lea rax, [rip + 0x51397da]
062956AE: 488915f3971305 mov qword ptr [rip + 0x51397f3], rdx
062956B5: 488d151412aafd lea rdx, [rip - 0x255edec]
062956BC: 488905dd971305 mov qword ptr [rip + 0x51397dd], rax
062956C3: 48890de6971305 mov qword ptr [rip + 0x51397e6], rcx
062956CA: 488d0de7971305 lea rcx, [rip + 0x51397e7]
062956D1: 488d05d0971305 lea rax, [rip + 0x51397d0]
062956D8: 488915d9971305 mov qword ptr [rip + 0x51397d9], rdx
062956DF: 488d15e2971305 lea rdx, [rip + 0x51397e2]
062956E6: 488905d3971305 mov qword ptr [rip + 0x51397d3], rax
062956ED: 48890ddc971305 mov qword ptr [rip + 0x51397dc], rcx
062956F4: 488915e5fd5208 mov qword ptr [rip + 0x852fde5], rdx
062956FB: e800200000 call 0x6297700
06295700: 488d3dd1971305 lea rdi, [rip + 0x51397d1]
06295707: e864220000 call 0x6297970
0629570C: c5f810055cea8103 vmovups xmm0, xmmword ptr [rip + 0x381ea5c]
06295714: 488d3d5da01305 lea rdi, [rip + 0x513a05d]
0629571B: c5f057c9 vxorps xmm1, xmm1, xmm1
0629571F: c5f8110d299f1305 vmovups xmmword ptr [rip + 0x5139f29], xmm1
06295727: c5f81105319f1305 vmovups xmmword ptr [rip + 0x5139f31], xmm0
0629572F: 66c705389f13050100 mov word ptr [rip + 0x5139f38], 1
06295738: 44883d98a01305 mov byte ptr [rip + 0x513a098], r15b
0629573F: c5f8110d31a01305 vmovups xmmword ptr [rip + 0x513a031], xmm1
06295747: 44893d3aa01305 mov dword ptr [rip + 0x513a03a], r15d
0629574E: c5f8110d39a01305 vmovups xmmword ptr [rip + 0x513a039], xmm1
06295756: 4c893d3fa01305 mov qword ptr [rip + 0x513a03f], r15
0629575D: c5f8110d42a01305 vmovups xmmword ptr [rip + 0x513a042], xmm1
06295765: 4c893d48a01305 mov qword ptr [rip + 0x513a048], r15
0629576C: c5f8110d4ba01305 vmovups xmmword ptr [rip + 0x513a04b], xmm1
06295774: 4c893d51a01305 mov qword ptr [rip + 0x513a051], r15
0629577B: e8a09d92fc call 0x2bbf520
06295780: 488b0d59fd5208 mov rcx, qword ptr [rip + 0x852fd59]
06295787: c5f857c0 vxorps xmm0, xmm0, xmm0
0629578B: c5f811055da01305 vmovups xmmword ptr [rip + 0x513a05d], xmm0
06295793: 6644893d05a11305 mov word ptr [rip + 0x513a105], r15w
0629579B: c5f857c0 vxorps xmm0, xmm0, xmm0
0629579F: c5fc110501a11305 vmovups ymmword ptr [rip + 0x513a101], ymm0
062957A7: c5f8100581ab8103 vmovups xmm0, xmmword ptr [rip + 0x381ab81]
062957AF: 488d051abbd6f9 lea rax, [rip - 0x62944e6]
062957B6: 4c893d43a01305 mov qword ptr [rip + 0x513a043], r15
062957BD: 488d152c5da9fd lea rdx, [rip - 0x256a2d4]
062957C4: 488d35e55da9fd lea rsi, [rip - 0x256a21b]
062957CB: 488d3d46a11305 lea rdi, [rip + 0x513a146]
062957D2: c705eca0130520000000 mov dword ptr [rip + 0x513a0ec], 0x20
062957DC: 44893deda01305 mov dword ptr [rip + 0x513a0ed], r15d
062957E3: 44883d8da11305 mov byte ptr [rip + 0x513a18d], r15b
062957EA: 4c893df79f1305 mov qword ptr [rip + 0x5139ff7], r15
062957F1: 44893d30a11305 mov dword ptr [rip + 0x513a130], r15d
062957F8: 488905f99f1305 mov qword ptr [rip + 0x5139ff9], rax
062957FF: 488d054ab1c7fd lea rax, [rip - 0x2384eb6]
06295806: 4889151ba01305 mov qword ptr [rip + 0x513a01b], rdx
0629580D: 488d152c5da9fd lea rdx, [rip - 0x256a2d4]
06295814: 488935fd9f1305 mov qword ptr [rip + 0x5139ffd], rsi
0629581B: 488d354e5ea9fd lea rsi, [rip - 0x256a1b2]
06295822: 488905df9f1305 mov qword ptr [rip + 0x5139fdf], rax
06295829: 488d05d89f1305 lea rax, [rip + 0x5139fd8]
06295830: 48891501a01305 mov qword ptr [rip + 0x513a001], rdx
06295837: 488d15325ca9fd lea rdx, [rip - 0x256a3ce]
0629583E: 48893503a01305 mov qword ptr [rip + 0x513a003], rsi
06295845: 488d35b45da9fd lea rsi, [rip - 0x256a24c]
0629584C: 488905cd9f1305 mov qword ptr [rip + 0x5139fcd], rax
06295853: 488d05ce9f1305 lea rax, [rip + 0x5139fce]
0629585A: 48891507a01305 mov qword ptr [rip + 0x513a007], rdx
06295861: 488d15985ba9fd lea rdx, [rip - 0x256a468]
06295868: 488935e99f1305 mov qword ptr [rip + 0x5139fe9], rsi
0629586F: 488d351a5ba9fd lea rsi, [rip - 0x256a4e6]
06295876: 48890d939f1305 mov qword ptr [rip + 0x5139f93], rcx
0629587D: 488d0d949f1305 lea rcx, [rip + 0x5139f94]
06295884: 488905b59f1305 mov qword ptr [rip + 0x5139fb5], rax
0629588B: 488d05b69f1305 lea rax, [rip + 0x5139fb6]
06295892: 488915df9f1305 mov qword ptr [rip + 0x5139fdf], rdx
06295899: 488d15e89f1305 lea rdx, [rip + 0x5139fe8]
062958A0: 488935e19f1305 mov qword ptr [rip + 0x5139fe1], rsi
062958A7: 48890d829f1305 mov qword ptr [rip + 0x5139f82], rcx
062958AE: 488d0d839f1305 lea rcx, [rip + 0x5139f83]
062958B5: 488905a49f1305 mov qword ptr [rip + 0x5139fa4], rax
062958BC: 488d05a59f1305 lea rax, [rip + 0x5139fa5]
062958C3: 48891516fc5208 mov qword ptr [rip + 0x852fc16], rdx
062958CA: 48890d7f9f1305 mov qword ptr [rip + 0x5139f7f], rcx
062958D1: 488d0d809f1305 lea rcx, [rip + 0x5139f80]
062958D8: 488905a19f1305 mov qword ptr [rip + 0x5139fa1], rax
062958DF: 48890d8a9f1305 mov qword ptr [rip + 0x5139f8a], rcx
062958E6: 488d0d8b9f1305 lea rcx, [rip + 0x5139f8b]
062958ED: c5f81105e39f1305 vmovups xmmword ptr [rip + 0x5139fe3], xmm0
062958F5: c5f857c0 vxorps xmm0, xmm0, xmm0
062958F9: c5f8110517a01305 vmovups xmmword ptr [rip + 0x513a017], xmm0
06295901: 4c893d34a01305 mov qword ptr [rip + 0x513a034], r15
06295908: c5f811051fa01305 vmovups xmmword ptr [rip + 0x513a01f], xmm0
06295910: 4c893d3da01305 mov qword ptr [rip + 0x513a03d], r15
06295917: c5f8110528a01305 vmovups xmmword ptr [rip + 0x513a028], xmm0
0629591F: 4c893d46a01305 mov qword ptr [rip + 0x513a046], r15
06295926: c5f81105ba9f1305 vmovups xmmword ptr [rip + 0x5139fba], xmm0
0629592E: 6644893dc29f1305 mov word ptr [rip + 0x5139fc2], r15w
06295936: c5f8110521a01305 vmovups xmmword ptr [rip + 0x513a021], xmm0
0629593E: 48890d4b9f1305 mov qword ptr [rip + 0x5139f4b], rcx
06295945: e8d69b92fc call 0x2bbf520
0629594A: c5fa10058a499e03 vmovss xmm0, dword ptr [rip + 0x39e498a]
06295952: 488d3d1789ab06 lea rdi, [rip + 0x6ab8917]
06295959: 4c893d28a01305 mov qword ptr [rip + 0x513a028], r15
06295960: 4c893d7996c705 mov qword ptr [rip + 0x5c79679], r15
06295967: c6057a96c705ff mov byte ptr [rip + 0x5c7967a], 0xff
0629596E: 44893d7596c705 mov dword ptr [rip + 0x5c79675], r15d
06295975: 44883da496c705 mov byte ptr [rip + 0x5c796a4], r15b
0629597C: 44893da196c705 mov dword ptr [rip + 0x5c796a1], r15d
06295983: 44893d06a01305 mov dword ptr [rip + 0x513a006], r15d
0629598A: c70504a01305e3541ec0 mov dword ptr [rip + 0x513a004], 0xc01e54e3
06295994: c5f813058c96c705 vmovlps qword ptr [rip + 0x5c7968c], xmm0
0629599C: 44883d8d96c705 mov byte ptr [rip + 0x5c7968d], r15b
062959A3: 44893d8a96c705 mov dword ptr [rip + 0x5c7968a], r15d
062959AA: c5f813058696c705 vmovlps qword ptr [rip + 0x5c79686], xmm0
062959B2: 44883d8796c705 mov byte ptr [rip + 0x5c79687], r15b
062959B9: 44893d8496c705 mov dword ptr [rip + 0x5c79684], r15d
062959C0: c5f813058096c705 vmovlps qword ptr [rip + 0x5c79680], xmm0
062959C8: 44883d8196c705 mov byte ptr [rip + 0x5c79681], r15b
062959CF: 44893d7e96c705 mov dword ptr [rip + 0x5c7967e], r15d
062959D6: c5f813057a96c705 vmovlps qword ptr [rip + 0x5c7967a], xmm0
062959DE: c5f857c0 vxorps xmm0, xmm0, xmm0
062959E2: c5fc11051696c705 vmovups ymmword ptr [rip + 0x5c79616], ymm0
062959EA: c5fc1105fe95c705 vmovups ymmword ptr [rip + 0x5c795fe], ymm0
062959F2: e889210000 call 0x6297b80
062959F7: 488d3dc2a6ac06 lea rdi, [rip + 0x6aca6c2]
062959FE: e87d210000 call 0x6297b80
06295A03: c5fb1005d50e8203 vmovsd xmm0, qword ptr [rip + 0x3820ed5]
06295A0B: c5fb100d2da98103 vmovsd xmm1, qword ptr [rip + 0x381a92d]
06295A13: c5fb1015d5808103 vmovsd xmm2, qword ptr [rip + 0x38180d5]
06295A1B: b8e949ffbe mov eax, 0xbeff49e9
06295A20: b9ae352a3d mov ecx, 0x3d2a35ae
06295A25: bad64a873f mov edx, 0x3f874ad6
06295A2A: 488d3da7a01305 lea rdi, [rip + 0x513a0a7]
06295A31: 44883dffa01305 mov byte ptr [rip + 0x513a0ff], r15b
06295A38: c5fb1105709f1305 vmovsd qword ptr [rip + 0x5139f70], xmm0
06295A40: 8905729f1305 mov dword ptr [rip + 0x5139f72], eax
06295A46: c5fb110d6e9f1305 vmovsd qword ptr [rip + 0x5139f6e], xmm1
06295A4E: 890d709f1305 mov dword ptr [rip + 0x5139f70], ecx
06295A54: c5fb11156c9f1305 vmovsd qword ptr [rip + 0x5139f6c], xmm2
06295A5C: 89156e9f1305 mov dword ptr [rip + 0x5139f6e], edx
06295A62: c5fb11056a9f1305 vmovsd qword ptr [rip + 0x5139f6a], xmm0
06295A6A: c5fb10056e738103 vmovsd xmm0, qword ptr [rip + 0x381736e]
06295A72: 8905649f1305 mov dword ptr [rip + 0x5139f64], eax
06295A78: c5fb110d609f1305 vmovsd qword ptr [rip + 0x5139f60], xmm1
06295A80: 890d629f1305 mov dword ptr [rip + 0x5139f62], ecx
06295A86: c5fb11155e9f1305 vmovsd qword ptr [rip + 0x5139f5e], xmm2
06295A8E: 8915609f1305 mov dword ptr [rip + 0x5139f60], edx
06295A94: c5fb100d74cd8203 vmovsd xmm1, qword ptr [rip + 0x382cd74]
06295A9C: c5fb10151c028203 vmovsd xmm2, qword ptr [rip + 0x382021c]
06295AA4: b8f8cf383e mov eax, 0x3e38cff8
06295AA9: b993d9933d mov ecx, 0x3d93d993
06295AAE: ba1656733f mov edx, 0x3f735616
06295AB3: c5fb11053d9f1305 vmovsd qword ptr [rip + 0x5139f3d], xmm0
06295ABB: c5fb10059db48203 vmovsd xmm0, qword ptr [rip + 0x382b49d]
06295AC3: c705339f13051a5de1be mov dword ptr [rip + 0x5139f33], 0xbee15d1a
06295ACD: c5fb11052f9f1305 vmovsd qword ptr [rip + 0x5139f2f], xmm0
06295AD5: c5fb100523808103 vmovsd xmm0, qword ptr [rip + 0x3818023]
06295ADD: c705259f13059f86b93c mov dword ptr [rip + 0x5139f25], 0x3cb9869f
06295AE7: c5fb1105219f1305 vmovsd qword ptr [rip + 0x5139f21], xmm0
06295AEF: c5fb1005a9c08203 vmovsd xmm0, qword ptr [rip + 0x382c0a9]
06295AF7: c705179f130546eb8c3f mov dword ptr [rip + 0x5139f17], 0x3f8ceb46
06295B01: c5fb1105139f1305 vmovsd qword ptr [rip + 0x5139f13], xmm0
06295B09: c5fb10055fb48203 vmovsd xmm0, qword ptr [rip + 0x382b45f]
06295B11: c705099f130538b981be mov dword ptr [rip + 0x5139f09], 0xbe81b938
06295B1B: c5fb1105059f1305 vmovsd qword ptr [rip + 0x5139f05], xmm0
06295B23: c5fb100585c08203 vmovsd xmm0, qword ptr [rip + 0x382c085]
06295B2B: c705fb9e1305062d813c mov dword ptr [rip + 0x5139efb], 0x3c812d06
06295B35: c5fb1105f79e1305 vmovsd qword ptr [rip + 0x5139ef7], xmm0
06295B3D: c5fb1005ab668203 vmovsd xmm0, qword ptr [rip + 0x38266ab]
06295B45: c705ed9e1305ae2d713f mov dword ptr [rip + 0x5139eed], 0x3f712dae
06295B4F: c5fb1105e99e1305 vmovsd qword ptr [rip + 0x5139ee9], xmm0
06295B57: 8905eb9e1305 mov dword ptr [rip + 0x5139eeb], eax
06295B5D: c5fb110de79e1305 vmovsd qword ptr [rip + 0x5139ee7], xmm1
06295B65: 890de99e1305 mov dword ptr [rip + 0x5139ee9], ecx
06295B6B: c5fb1115e59e1305 vmovsd qword ptr [rip + 0x5139ee5], xmm2
06295B73: 8915e79e1305 mov dword ptr [rip + 0x5139ee7], edx
06295B79: c5fb1105e39e1305 vmovsd qword ptr [rip + 0x5139ee3], xmm0
06295B81: c5fb1005171b8203 vmovsd xmm0, qword ptr [rip + 0x3821b17]
06295B89: 8905dd9e1305 mov dword ptr [rip + 0x5139edd], eax
06295B8F: c5fb110dd99e1305 vmovsd qword ptr [rip + 0x5139ed9], xmm1
06295B97: 890ddb9e1305 mov dword ptr [rip + 0x5139edb], ecx
06295B9D: c5fb1115d79e1305 vmovsd qword ptr [rip + 0x5139ed7], xmm2
06295BA5: 8915d99e1305 mov dword ptr [rip + 0x5139ed9], edx
06295BAB: c5fb1105d59e1305 vmovsd qword ptr [rip + 0x5139ed5], xmm0
06295BB3: c5fb100565c08103 vmovsd xmm0, qword ptr [rip + 0x381c065]
06295BBB: c705cb9e1305da6a303e mov dword ptr [rip + 0x5139ecb], 0x3e306ada
06295BC5: c5fb1105c79e1305 vmovsd qword ptr [rip + 0x5139ec7], xmm0
06295BCD: c5fb1005ebbf8203 vmovsd xmm0, qword ptr [rip + 0x382bfeb]
06295BD5: c705bd9e130548228d3d mov dword ptr [rip + 0x5139ebd], 0x3d8d2248
06295BDF: c5fb1105b99e1305 vmovsd qword ptr [rip + 0x5139eb9], xmm0
06295BE7: c5fb100541c08103 vmovsd xmm0, qword ptr [rip + 0x381c041]
06295BEF: c705af9e13056b48683f mov dword ptr [rip + 0x5139eaf], 0x3f68486b
06295BF9: c5fb1105ab9e1305 vmovsd qword ptr [rip + 0x5139eab], xmm0
06295C01: c5fb1005077f8103 vmovsd xmm0, qword ptr [rip + 0x3817f07]
06295C09: c705a19e130520ef2c3e mov dword ptr [rip + 0x5139ea1], 0x3e2cef20
06295C13: c5fb11059d9e1305 vmovsd qword ptr [rip + 0x5139e9d], xmm0
06295C1B: c5fb1005bd358203 vmovsd xmm0, qword ptr [rip + 0x38235bd]
06295C23: c705939e13055ae6723d mov dword ptr [rip + 0x5139e93], 0x3d72e65a
06295C2D: c5fb11058f9e1305 vmovsd qword ptr [rip + 0x5139e8f], xmm0
06295C35: c5f857c0 vxorps xmm0, xmm0, xmm0
06295C39: c5f811058f9e1305 vmovups xmmword ptr [rip + 0x5139e8f], xmm0
06295C41: c5f81105939e1305 vmovups xmmword ptr [rip + 0x5139e93], xmm0
06295C49: c5f811059e9e1305 vmovups xmmword ptr [rip + 0x5139e9e], xmm0
06295C51: 4c893da49e1305 mov qword ptr [rip + 0x5139ea4], r15
06295C58: c5f81105a79e1305 vmovups xmmword ptr [rip + 0x5139ea7], xmm0
06295C60: 4c893dad9e1305 mov qword ptr [rip + 0x5139ead], r15
06295C67: c5f81105b09e1305 vmovups xmmword ptr [rip + 0x5139eb0], xmm0
06295C6F: c705539e13055ace873f mov dword ptr [rip + 0x5139e53], 0x3f87ce5a
06295C79: 4c893dac9e1305 mov qword ptr [rip + 0x5139eac], r15
06295C80: e89b9892fc call 0x2bbf520
06295C85: c5fc10059731b303 vmovups ymm0, ymmword ptr [rip + 0x3b33197]
06295C8D: 48bbd64f693fd64f693f movabs rbx, 0x3f694fd63f694fd6
06295C97: 49bc3c0cd83f3c0cd83f movabs r12, 0x3fd80c3c3fd80c3c
06295CA1: 44883da09e1305 mov byte ptr [rip + 0x5139ea0], r15b
06295CA8: 48891dc19e1305 mov qword ptr [rip + 0x5139ec1], rbx
06295CAF: c5fc1105999e1305 vmovups ymmword ptr [rip + 0x5139e99], ymm0
06295CB7: c5fc10058d31b303 vmovups ymm0, ymmword ptr [rip + 0x3b3318d]
06295CBF: 4c8925d29e1305 mov qword ptr [rip + 0x5139ed2], r12
06295CC6: c5fc1105aa9e1305 vmovups ymmword ptr [rip + 0x5139eaa], ymm0
06295CCE: c5fa100536499e03 vmovss xmm0, dword ptr [rip + 0x39e4936]
06295CD6: e8152a0000 call 0x62986f0
06295CDB: c5fa118578ffffff vmovss dword ptr [rbp - 0x88], xmm0
06295CE3: c5fa1105b59e1305 vmovss dword ptr [rip + 0x5139eb5], xmm0
06295CEB: c5fa1005d97c9e03 vmovss xmm0, dword ptr [rip + 0x39e7cd9]
06295CF3: 41bd0ad7a33c mov r13d, 0x3ca3d70a
06295CF9: 44892da49e1305 mov dword ptr [rip + 0x5139ea4], r13d
06295D00: e8eb290000 call 0x62986f0
06295D05: c5fa11857cffffff vmovss dword ptr [rbp - 0x84], xmm0
06295D0D: c5fa1105939e1305 vmovss dword ptr [rip + 0x5139e93], xmm0
06295D15: c5fa10058b7f9e03 vmovss xmm0, dword ptr [rip + 0x39e7f8b]
06295D1D: 41be9a999940 mov r14d, 0x4099999a
06295D23: 448935829e1305 mov dword ptr [rip + 0x5139e82], r14d
06295D2A: e8c1290000 call 0x62986f0
06295D2F: c5fa100d31529e03 vmovss xmm1, dword ptr [rip + 0x39e5231]
06295D37: c5fc1015e530b303 vmovups ymm2, ymmword ptr [rip + 0x3b330e5]
06295D3F: c5fc102d0531b303 vmovups ymm5, ymmword ptr [rip + 0x3b33105]
06295D47: c5fa10a578ffffff vmovss xmm4, dword ptr [rbp - 0x88]
06295D4F: c5fa109d7cffffff vmovss xmm3, dword ptr [rbp - 0x84]
06295D57: b80ad7233d mov eax, 0x3d23d70a
06295D5C: c5fa11054c9e1305 vmovss dword ptr [rip + 0x5139e4c], xmm0
06295D64: c5f8130d489e1305 vmovlps qword ptr [rip + 0x5139e48], xmm1
06295D6C: 89054a9e1305 mov dword ptr [rip + 0x5139e4a], eax
06295D72: 48891d679e1305 mov qword ptr [rip + 0x5139e67], rbx
06295D79: c5fc11153f9e1305 vmovups ymmword ptr [rip + 0x5139e3f], ymm2
06295D81: 4c8925809e1305 mov qword ptr [rip + 0x5139e80], r12
06295D88: c5fc112d589e1305 vmovups ymmword ptr [rip + 0x5139e58], ymm5
06295D90: c5fa1125789e1305 vmovss dword ptr [rip + 0x5139e78], xmm4
06295D98: 44892d759e1305 mov dword ptr [rip + 0x5139e75], r13d
06295D9F: c5fa111d719e1305 vmovss dword ptr [rip + 0x5139e71], xmm3
06295DA7: 4489356e9e1305 mov dword ptr [rip + 0x5139e6e], r14d
06295DAE: c5fa11056a9e1305 vmovss dword ptr [rip + 0x5139e6a], xmm0
06295DB6: c5fc1005b630b303 vmovups ymm0, ymmword ptr [rip + 0x3b330b6]
06295DBE: c5f8130d5e9e1305 vmovlps qword ptr [rip + 0x5139e5e], xmm1
06295DC6: 8905609e1305 mov dword ptr [rip + 0x5139e60], eax
06295DCC: 48b89a45a53f9a45a53f movabs rax, 0x3fa5459a3fa5459a
06295DD6: 488905739e1305 mov qword ptr [rip + 0x5139e73], rax
06295DDD: 48b8b8d04040b8d04040 movabs rax, 0x4040d0b84040d0b8
06295DE7: c5fc1105419e1305 vmovups ymmword ptr [rip + 0x5139e41], ymm0
06295DEF: c5fc1005a530b303 vmovups ymm0, ymmword ptr [rip + 0x3b330a5]
06295DF7: 4889057a9e1305 mov qword ptr [rip + 0x5139e7a], rax
06295DFE: c5fc1105529e1305 vmovups ymmword ptr [rip + 0x5139e52], ymm0
06295E06: c5fa10051a839e03 vmovss xmm0, dword ptr [rip + 0x39e831a]
06295E0E: e8dd280000 call 0x62986f0
06295E13: c5fa1105659e1305 vmovss dword ptr [rip + 0x5139e65], xmm0
06295E1B: c5fa10857cffffff vmovss xmm0, dword ptr [rbp - 0x84]
06295E23: c705579e13050ad7a33b mov dword ptr [rip + 0x5139e57], 0x3ba3d70a
06295E2D: c5fa1105539e1305 vmovss dword ptr [rip + 0x5139e53], xmm0
06295E35: c5fa1005df679e03 vmovss xmm0, dword ptr [rip + 0x39e67df]
06295E3D: c705459e130500002041 mov dword ptr [rip + 0x5139e45], 0x41200000
06295E47: e8a4280000 call 0x62986f0
06295E4C: c5fa11053c9e1305 vmovss dword ptr [rip + 0x5139e3c], xmm0
06295E54: c5fa100530429e03 vmovss xmm0, dword ptr [rip + 0x39e4230]
06295E5C: 488d0d6db4d6f9 lea rcx, [rip - 0x6294b93]
06295E63: 4c893d0eb41305 mov qword ptr [rip + 0x513b40e], r15
06295E6A: 4c893d37b41305 mov qword ptr [rip + 0x513b437], r15
06295E71: 488d1558b4d6f9 lea rdx, [rip - 0x6294ba8]
06295E78: 4c893d11b41305 mov qword ptr [rip + 0x513b411], r15
06295E7F: 488d054ab4d6f9 lea rax, [rip - 0x6294bb6]
06295E86: 4c893d33b41305 mov qword ptr [rip + 0x513b433], r15
06295E8D: 4c893dccb31305 mov qword ptr [rip + 0x513b3cc], r15
06295E94: 488d3515a5a0fd lea rsi, [rip - 0x25f5aeb]
06295E9B: 488d3deeb41305 lea rdi, [rip + 0x513b4ee]
06295EA2: 44883d46b51305 mov byte ptr [rip + 0x513b546], r15b
06295EA9: 48893548b41305 mov qword ptr [rip + 0x513b448], rsi
06295EB0: 488d35c95db4fd lea rsi, [rip - 0x24ba237]
06295EB7: 4889354ab41305 mov qword ptr [rip + 0x513b44a], rsi
06295EBE: 488d35cba5a0fd lea rsi, [rip - 0x25f5a35]
06295EC5: 4889356cb41305 mov qword ptr [rip + 0x513b46c], rsi
06295ECC: 488d356d5eb4fd lea rsi, [rip - 0x24ba193]
06295ED3: 4889356eb41305 mov qword ptr [rip + 0x513b46e], rsi
06295EDA: 488d358f68bcfd lea rsi, [rip - 0x2439771]
06295EE1: 48893590b41305 mov qword ptr [rip + 0x513b490], rsi
06295EE8: c5f81305a49d1305 vmovlps qword ptr [rip + 0x5139da4], xmm0
06295EF0: c5f857c0 vxorps xmm0, xmm0, xmm0
06295EF4: c5f811056cb31305 vmovups xmmword ptr [rip + 0x513b36c], xmm0
06295EFC: 48890d6db31305 mov qword ptr [rip + 0x513b36d], rcx
06295F03: 488d0dc6b3d6f9 lea rcx, [rip - 0x6294c3a]
06295F0A: c5f8110586b31305 vmovups xmmword ptr [rip + 0x513b386], xmm0
06295F12: c5f8110566b31305 vmovups xmmword ptr [rip + 0x513b366], xmm0
06295F1A: 48891567b31305 mov qword ptr [rip + 0x513b367], rdx
06295F21: 488d15a8b3d6f9 lea rdx, [rip - 0x6294c58]
06295F28: c5f8110580b31305 vmovups xmmword ptr [rip + 0x513b380], xmm0
06295F30: c5f8110518b31305 vmovups xmmword ptr [rip + 0x513b318], xmm0
06295F38: 48890519b31305 mov qword ptr [rip + 0x513b319], rax
06295F3F: 488d0582b31305 lea rax, [rip + 0x513b382]
06295F46: c5f8110546b41305 vmovups xmmword ptr [rip + 0x513b446], xmm0
06295F4E: c5f8110532b41305 vmovups xmmword ptr [rip + 0x513b432], xmm0
06295F56: 4c893d57b41305 mov qword ptr [rip + 0x513b457], r15
06295F5D: c5f8110542b41305 vmovups xmmword ptr [rip + 0x513b442], xmm0
06295F65: 4c893d60b41305 mov qword ptr [rip + 0x513b460], r15
06295F6C: c5f811054bb41305 vmovups xmmword ptr [rip + 0x513b44b], xmm0
06295F74: 4c893d69b41305 mov qword ptr [rip + 0x513b469], r15
06295F7B: c705179d13058fc2753d mov dword ptr [rip + 0x5139d17], 0x3d75c28f
06295F85: c5f811054ab41305 vmovups xmmword ptr [rip + 0x513b44a], xmm0
06295F8D: 48890d0cb31305 mov qword ptr [rip + 0x513b30c], rcx
06295F94: 488d0de5a5a0fd lea rcx, [rip - 0x25f5a1b]
06295F9B: 48891516b31305 mov qword ptr [rip + 0x513b316], rdx
06295FA2: 488d1557a5a0fd lea rdx, [rip - 0x25f5aa9]
06295FA9: 48890d18b31305 mov qword ptr [rip + 0x513b318], rcx
06295FB0: 488b0d29f55208 mov rcx, qword ptr [rip + 0x852f529]
06295FB7: 4889151ab31305 mov qword ptr [rip + 0x513b31a], rdx
06295FBE: 488d155ba4a0fd lea rdx, [rip - 0x25f5ba5]
06295FC5: 48890514b31305 mov qword ptr [rip + 0x513b314], rax
06295FCC: 488d0515b31305 lea rax, [rip + 0x513b315]
06295FD3: 4889150eb31305 mov qword ptr [rip + 0x513b30e], rdx
06295FDA: 488d152f5cb4fd lea rdx, [rip - 0x24ba3d1]
06295FE1: 48890518b31305 mov qword ptr [rip + 0x513b318], rax
06295FE8: 488d0519b31305 lea rax, [rip + 0x513b319]
06295FEF: 48891522b31305 mov qword ptr [rip + 0x513b322], rdx
06295FF6: 488d1543a3a0fd lea rdx, [rip - 0x25f5cbd]
06295FFD: 4889051cb31305 mov qword ptr [rip + 0x513b31c], rax
06296004: 488d051db31305 lea rax, [rip + 0x513b31d]
0629600B: 48891516b31305 mov qword ptr [rip + 0x513b316], rdx
06296012: 488d15b75cb4fd lea rdx, [rip - 0x24ba349]
06296019: 48890520b31305 mov qword ptr [rip + 0x513b320], rax
06296020: 488d0521b31305 lea rax, [rip + 0x513b321]
06296027: 48890da2b21305 mov qword ptr [rip + 0x513b2a2], rcx
0629602E: 488d0da3b21305 lea rcx, [rip + 0x513b2a3]
06296035: 4889151cb31305 mov qword ptr [rip + 0x513b31c], rdx
0629603C: 488d15dd66bcfd lea rdx, [rip - 0x2439923]
06296043: 48890516b31305 mov qword ptr [rip + 0x513b316], rax
0629604A: 488d0517b31305 lea rax, [rip + 0x513b317]
06296051: 48890d98b21305 mov qword ptr [rip + 0x513b298], rcx
06296058: 488d0d99b21305 lea rcx, [rip + 0x513b299]
0629605F: 48891502b31305 mov qword ptr [rip + 0x513b302], rdx
06296066: 488d150bb31305 lea rdx, [rip + 0x513b30b]
0629606D: 4889050cb31305 mov qword ptr [rip + 0x513b30c], rax
06296074: 48890d95b21305 mov qword ptr [rip + 0x513b295], rcx
0629607B: 488d0d96b21305 lea rcx, [rip + 0x513b296]
06296082: 48891557f45208 mov qword ptr [rip + 0x852f457], rdx
06296089: 48890da0b21305 mov qword ptr [rip + 0x513b2a0], rcx
06296090: 488d0da1b21305 lea rcx, [rip + 0x513b2a1]
06296097: 48890db2b21305 mov qword ptr [rip + 0x513b2b2], rcx
0629609E: 488d0db3b21305 lea rcx, [rip + 0x513b2b3]
062960A5: 48890dc4b21305 mov qword ptr [rip + 0x513b2c4], rcx
062960AC: e86f9492fc call 0x2bbf520
062960B1: c5fc10051646b303 vmovups ymm0, ymmword ptr [rip + 0x3b34616]
062960B9: 488d5da8 lea rbx, [rbp - 0x58]
062960BD: 48b8cdc5b4d6d2d6ca66 movabs rax, 0x66cad6d2d6b4c5cd
062960C7: 44883d32b31305 mov byte ptr [rip + 0x513b332], r15b
062960CE: c5fc1143d8 vmovups ymmword ptr [rbx - 0x28], ymm0
062960D3: 488943f7 mov qword ptr [rbx - 9], rax
062960D7: b0c0 mov al, 0xc0
062960D9: c643ff01 mov byte ptr [rbx - 1], 1
062960DD: 428a4c3d80 mov cl, byte ptr [rbp + r15 - 0x80]
062960E2: 00c1 add cl, al
062960E4: fec8 dec al
062960E6: 42884c3da8 mov byte ptr [rbp + r15 - 0x58], cl
062960EB: 49ffc7 inc r15
062960EE: 4983ff27 cmp r15, 0x27
062960F2: 75e9 jne 0x62960dd
062960F4: 4889df mov rdi, rbx
062960F7: e88404cd02 call 0x8f66580
062960FC: 488d3d05b31305 lea rdi, [rip + 0x513b305]
06296103: 4889de mov rsi, rbx
06296106: 89c2 mov edx, eax
06296108: e8c3ff11fa call 0x3b60d0
0629610D: 807da701 cmp byte ptr [rbp - 0x59], 1
06296111: 7511 jne 0x6296124
06296113: 48c7c0d9ffffff mov rax, 0xffffffffffffffd9
0629611A: c64405cf00 mov byte ptr [rbp + rax - 0x31], 0
0629611F: 48ffc0 inc rax
06296122: 75f6 jne 0x629611a
06296124: c5fa1005b0419e03 vmovss xmm0, dword ptr [rip + 0x39e41b0]
0629612C: 488b0dadf35208 mov rcx, qword ptr [rip + 0x852f3ad]
06296133: 488d0586a8c7fd lea rax, [rip - 0x238577a]
0629613A: 488d35efa8c7fd lea rsi, [rip - 0x2385711]
06296141: 488d3d58a9c7fd lea rdi, [rip - 0x23856a8]
06296148: ba0000803f mov edx, 0x3f800000
0629614D: 31db xor ebx, ebx
0629614F: 881da285c705 mov byte ptr [rip + 0x5c785a2], bl
06296155: 891d4d85c705 mov dword ptr [rip + 0x5c7854d], ebx
0629615B: 488905b6b21305 mov qword ptr [rip + 0x513b2b6], rax
06296162: 488935bfb21305 mov qword ptr [rip + 0x513b2bf], rsi
06296169: 488d05a8b21305 lea rax, [rip + 0x513b2a8]
06296170: 48893dc1b21305 mov qword ptr [rip + 0x513b2c1], rdi
06296177: 488d35bab21305 lea rsi, [rip + 0x513b2ba]
0629617E: 488d3d1385c705 lea rdi, [rip + 0x5c78513]
06296185: 8915cdb21305 mov dword ptr [rip + 0x513b2cd], edx
0629618B: 4889059eb21305 mov qword ptr [rip + 0x513b29e], rax
06296192: 48893547f35208 mov qword ptr [rip + 0x852f347], rsi
06296199: 48890d80b21305 mov qword ptr [rip + 0x513b280], rcx
062961A0: 488d0d81b21305 lea rcx, [rip + 0x513b281]
062961A7: 48890d92b21305 mov qword ptr [rip + 0x513b292], rcx
062961AE: b900000100 mov ecx, 0x10000
062961B3: c5f8130595b21305 vmovlps qword ptr [rip + 0x513b295], xmm0
062961BB: 881d9bb21305 mov byte ptr [rip + 0x513b29b], bl
062961C1: c5f8130597b21305 vmovlps qword ptr [rip + 0x513b297], xmm0
062961C9: 890d99b21305 mov dword ptr [rip + 0x513b299], ecx
062961CF: 881d97b21305 mov byte ptr [rip + 0x513b297], bl
062961D5: 89159db21305 mov dword ptr [rip + 0x513b29d], edx
062961DB: c5f813058db21305 vmovlps qword ptr [rip + 0x513b28d], xmm0
062961E3: 881d93b21305 mov byte ptr [rip + 0x513b293], bl
062961E9: c5f813058fb21305 vmovlps qword ptr [rip + 0x513b28f], xmm0
062961F1: 890d91b21305 mov dword ptr [rip + 0x513b291], ecx
062961F7: 881d8fb21305 mov byte ptr [rip + 0x513b28f], bl
062961FD: 891595b21305 mov dword ptr [rip + 0x513b295], edx
06296203: c5f8130585b21305 vmovlps qword ptr [rip + 0x513b285], xmm0
0629620B: 881d8bb21305 mov byte ptr [rip + 0x513b28b], bl
06296211: c5f8130587b21305 vmovlps qword ptr [rip + 0x513b287], xmm0
06296219: 890d89b21305 mov dword ptr [rip + 0x513b289], ecx
0629621F: 881d87b21305 mov byte ptr [rip + 0x513b287], bl
06296225: 89158db21305 mov dword ptr [rip + 0x513b28d], edx
0629622B: c5f813057db21305 vmovlps qword ptr [rip + 0x513b27d], xmm0
06296233: 881d83b21305 mov byte ptr [rip + 0x513b283], bl
06296239: c5f813057fb21305 vmovlps qword ptr [rip + 0x513b27f], xmm0
06296241: 890d81b21305 mov dword ptr [rip + 0x513b281], ecx
06296247: c5f857c0 vxorps xmm0, xmm0, xmm0
0629624B: c5f811054584c705 vmovups xmmword ptr [rip + 0x5c78445], xmm0
06296253: c5f811055484c705 vmovups xmmword ptr [rip + 0x5c78454], xmm0
0629625B: 48891d5a84c705 mov qword ptr [rip + 0x5c7845a], rbx
06296262: 48891d6b84c705 mov qword ptr [rip + 0x5c7846b], rbx
06296269: c5f811055684c705 vmovups xmmword ptr [rip + 0x5c78456], xmm0
06296271: 48891d7484c705 mov qword ptr [rip + 0x5c78474], rbx
06296278: 881d4eb21305 mov byte ptr [rip + 0x513b24e], bl
0629627E: c5f811055984c705 vmovups xmmword ptr [rip + 0x5c78459], xmm0
06296286: e8959292fc call 0x2bbf520
0629628B: 48891dce8dc705 mov qword ptr [rip + 0x5c78dce], rbx
06296292: c605cf8dc705ff mov byte ptr [rip + 0x5c78dcf], 0xff
06296299: c5f857c0 vxorps xmm0, xmm0, xmm0
0629629D: c5f81105c58dc705 vmovups xmmword ptr [rip + 0x5c78dc5], xmm0
062962A5: c5f81105138ec705 vmovups xmmword ptr [rip + 0x5c78e13], xmm0
062962AD: c5f810051bb98203 vmovups xmm0, xmmword ptr [rip + 0x382b91b]
062962B5: 66891d148ec705 mov word ptr [rip + 0x5c78e14], bx
062962BC: 49be0100000001000000 movabs r14, 0x100000001
062962C6: 4c8d3de3501404 lea r15, [rip + 0x41450e3]
062962CD: 48891d348ec705 mov qword ptr [rip + 0x5c78e34], rbx
062962D4: c705328ec705ffff3f00 mov dword ptr [rip + 0x5c78e32], 0x3fffff
062962DE: 48891d338ec705 mov qword ptr [rip + 0x5c78e33], rbx
062962E5: 48891decb11305 mov qword ptr [rip + 0x513b1ec], rbx
062962EC: 48891df5b11305 mov qword ptr [rip + 0x513b1f5], rbx
062962F3: 48891dfeb11305 mov qword ptr [rip + 0x513b1fe], rbx
062962FA: 881d208ec705 mov byte ptr [rip + 0x5c78e20], bl
06296300: 891ddab11305 mov dword ptr [rip + 0x513b1da], ebx
06296306: 891de4b11305 mov dword ptr [rip + 0x513b1e4], ebx
0629630C: 891deeb11305 mov dword ptr [rip + 0x513b1ee], ebx
06296312: 66891d618dc705 mov word ptr [rip + 0x5c78d61], bx
06296319: c5f81105b38dc705 vmovups xmmword ptr [rip + 0x5c78db3], xmm0
06296321: c5fc1005b7c69e03 vmovups ymm0, ymmword ptr [rip + 0x39ec6b7]
06296329: 891db58dc705 mov dword ptr [rip + 0x5c78db5], ebx
0629632F: c5fc110549b41305 vmovups ymmword ptr [rip + 0x513b449], ymm0
06296337: c5fc1005a1529f03 vmovups ymm0, ymmword ptr [rip + 0x39f52a1]
0629633F: c5fc110559b41305 vmovups ymmword ptr [rip + 0x513b459], ymm0
06296347: c5f857c0 vxorps xmm0, xmm0, xmm0
0629634B: c5fc110595b41305 vmovups ymmword ptr [rip + 0x513b495], ymm0
06296353: c5fc110575b41305 vmovups ymmword ptr [rip + 0x513b475], ymm0
0629635B: 4c89355eb41305 mov qword ptr [rip + 0x513b45e], r14
06296362: 4c893d5fb41305 mov qword ptr [rip + 0x513b45f], r15
06296369: e832250000 call 0x62988a0
0629636E: 488d3d73b51305 lea rdi, [rip + 0x513b573]
06296375: e866270000 call 0x6298ae0
0629637A: e8412d0000 call 0x62990c0
0629637F: c5fc100559c69e03 vmovups ymm0, ymmword ptr [rip + 0x39ec659]
06296387: 488d0d3297a5fd lea rcx, [rip - 0x25a68ce]
0629638E: 488d350b96a5fd lea rsi, [rip - 0x25a69f5]
06296395: 488d157497a5fd lea rdx, [rip - 0x25a688c]
0629639C: 48b80200000002000000 movabs rax, 0x200000002
062963A6: 48891d73bf1305 mov qword ptr [rip + 0x513bf73], rbx
062963AD: 48891d3cbf1305 mov qword ptr [rip + 0x513bf3c], rbx
062963B4: 66c70588bf1305ffff mov word ptr [rip + 0x513bf88], 0xffff
062963BD: c5f057c9 vxorps xmm1, xmm1, xmm1
062963C1: c5fc110da7bd1305 vmovups ymmword ptr [rip + 0x513bda7], ymm1
062963C9: 48891d38bf1305 mov qword ptr [rip + 0x513bf38], rbx
062963D0: c5fc110da8bd1305 vmovups ymmword ptr [rip + 0x513bda8], ymm1
062963D8: 891d32bf1305 mov dword ptr [rip + 0x513bf32], ebx
062963DE: 891d1c01dd05 mov dword ptr [rip + 0x5dd011c], ebx
062963E4: 48891d0d01dd05 mov qword ptr [rip + 0x5dd010d], rbx
062963EB: 48c7051201dd05a8fadd5c mov qword ptr [rip + 0x5dd0112], 0x5cddfaa8
062963F6: 48890da3bd1305 mov qword ptr [rip + 0x513bda3], rcx
062963FD: 488b0ddcf05208 mov rcx, qword ptr [rip + 0x852f0dc]
06296404: 488935a5bd1305 mov qword ptr [rip + 0x513bda5], rsi
0629640B: 488d35fea6c7fd lea rsi, [rip - 0x2385902]
06296412: 488915b7bd1305 mov qword ptr [rip + 0x513bdb7], rdx
06296419: 488d1560a7c7fd lea rdx, [rip - 0x23858a0]
06296420: 48893599bd1305 mov qword ptr [rip + 0x513bd99], rsi
06296427: 488915b2bd1305 mov qword ptr [rip + 0x513bdb2], rdx
0629642E: 488d35bba7c7fd lea rsi, [rip - 0x2385845]
06296435: 488d15c497a5fd lea rdx, [rip - 0x25a683c]
0629643C: 488935adbd1305 mov qword ptr [rip + 0x513bdad], rsi
06296443: 488d358698a5fd lea rsi, [rip - 0x25a677a]
0629644A: 488915bfbd1305 mov qword ptr [rip + 0x513bdbf], rdx
06296451: 488d15f897a5fd lea rdx, [rip - 0x25a6808]
06296458: 488935a1bd1305 mov qword ptr [rip + 0x513bda1], rsi
0629645F: 488915babd1305 mov qword ptr [rip + 0x513bdba], rdx
06296466: 488d35f396a5fd lea rsi, [rip - 0x25a690d]
0629646D: 488d15eca7c7fd lea rdx, [rip - 0x2385814]
06296474: 48890d2dbd1305 mov qword ptr [rip + 0x513bd2d], rcx
0629647B: 488d0d2ebd1305 lea rcx, [rip + 0x513bd2e]
06296482: 488935a7bd1305 mov qword ptr [rip + 0x513bda7], rsi
06296489: 488d35c094a5fd lea rsi, [rip - 0x25a6b40]
06296490: 488915b9bd1305 mov qword ptr [rip + 0x513bdb9], rdx
06296497: 488d151297a5fd lea rdx, [rip - 0x25a68ee]
0629649E: 48890d23bd1305 mov qword ptr [rip + 0x513bd23], rcx
062964A5: 488d0d24bd1305 lea rcx, [rip + 0x513bd24]
062964AC: 4889358dbd1305 mov qword ptr [rip + 0x513bd8d], rsi
062964B3: 488915a6bd1305 mov qword ptr [rip + 0x513bda6], rdx
062964BA: 488d350f93a5fd lea rsi, [rip - 0x25a6cf1]
062964C1: 488d158892a5fd lea rdx, [rip - 0x25a6d78]
062964C8: c5fc110530bb1305 vmovups ymmword ptr [rip + 0x513bb30], ymm0
062964D0: c5fc100508519f03 vmovups ymm0, ymmword ptr [rip + 0x39f5108]
062964D8: 48890d09bd1305 mov qword ptr [rip + 0x513bd09], rcx
062964DF: 488d0d0abd1305 lea rcx, [rip + 0x513bd0a]
062964E6: 48893583bd1305 mov qword ptr [rip + 0x513bd83], rsi
062964ED: 488d350c92a5fd lea rsi, [rip - 0x25a6df4]
062964F4: 48891595bd1305 mov qword ptr [rip + 0x513bd95], rdx
062964FB: 488d15fe93a5fd lea rdx, [rip - 0x25a6c02]
06296502: 48890dffbc1305 mov qword ptr [rip + 0x513bcff], rcx
06296509: 488d0d00bd1305 lea rcx, [rip + 0x513bd00]
06296510: 48893569bd1305 mov qword ptr [rip + 0x513bd69], rsi
06296517: 48891582bd1305 mov qword ptr [rip + 0x513bd82], rdx
0629651E: 488d35cb94a5fd lea rsi, [rip - 0x25a6b35]
06296525: 488d156493a5fd lea rdx, [rip - 0x25a6c9c]
0629652C: 48890df5bc1305 mov qword ptr [rip + 0x513bcf5], rcx
06296533: 488d0df6bc1305 lea rcx, [rip + 0x513bcf6]
0629653A: 4889356fbd1305 mov qword ptr [rip + 0x513bd6f], rsi
06296541: 488d3588a7c7fd lea rsi, [rip - 0x2385878]
06296548: 48891581bd1305 mov qword ptr [rip + 0x513bd81], rdx
0629654F: 488d157aadd6f9 lea rdx, [rip - 0x6295286]
06296556: 48890debbc1305 mov qword ptr [rip + 0x513bceb], rcx
0629655D: 488d0decbc1305 lea rcx, [rip + 0x513bcec]
06296564: 48893555bd1305 mov qword ptr [rip + 0x513bd55], rsi
0629656B: 488d35ae92a5fd lea rsi, [rip - 0x25a6d52]
06296572: 48890defbc1305 mov qword ptr [rip + 0x513bcef], rcx
06296579: 488d0df0bc1305 lea rcx, [rip + 0x513bcf0]
06296580: 48893571bd1305 mov qword ptr [rip + 0x513bd71], rsi
06296587: 48890dfabc1305 mov qword ptr [rip + 0x513bcfa], rcx
0629658E: 488d0dfbbc1305 lea rcx, [rip + 0x513bcfb]
06296595: 48890d0cbd1305 mov qword ptr [rip + 0x513bd0c], rcx
0629659C: 488d0d0dbd1305 lea rcx, [rip + 0x513bd0d]
062965A3: c5fc110575ba1305 vmovups ymmword ptr [rip + 0x513ba75], ymm0
062965AB: c5fc1005cd179f03 vmovups ymm0, ymmword ptr [rip + 0x39f17cd]
062965B3: 48890d0ebd1305 mov qword ptr [rip + 0x513bd0e], rcx
062965BA: 488d0d0fbd1305 lea rcx, [rip + 0x513bd0f]
062965C1: 4c893578ba1305 mov qword ptr [rip + 0x513ba78], r14
062965C8: 48890d31bd1305 mov qword ptr [rip + 0x513bd31], rcx
062965CF: c5fc110589ba1305 vmovups ymmword ptr [rip + 0x513ba89], ymm0
062965D7: c5fc100501929e03 vmovups ymm0, ymmword ptr [rip + 0x39e9201]
062965DF: c5fc110599ba1305 vmovups ymmword ptr [rip + 0x513ba99], ymm0
062965E7: c5fc100511aa9f03 vmovups ymm0, ymmword ptr [rip + 0x39faa11]
062965EF: c5fc1105a9ba1305 vmovups ymmword ptr [rip + 0x513baa9], ymm0
062965F7: c5fc1005417f9f03 vmovups ymm0, ymmword ptr [rip + 0x39f7f41]
062965FF: c5fc1105b9ba1305 vmovups ymmword ptr [rip + 0x513bab9], ymm0
06296607: c5fc1005513d9f03 vmovups ymm0, ymmword ptr [rip + 0x39f3d51]
0629660F: c5fc1105c9ba1305 vmovups ymmword ptr [rip + 0x513bac9], ymm0
06296617: c4e27d210558f29f03 vpmovsxbd ymm0, qword ptr [rip + 0x39ff258]
06296620: c5fe7f05d8ba1305 vmovdqu ymmword ptr [rip + 0x513bad8], ymm0
06296628: 488905f1ba1305 mov qword ptr [rip + 0x513baf1], rax
0629662F: 488d056abb1305 lea rax, [rip + 0x513bb6a]
06296636: c5f9efc0 vpxor xmm0, xmm0, xmm0
0629663A: c5fa7f059ebc1305 vmovdqu xmmword ptr [rip + 0x513bc9e], xmm0
06296642: 4889159fbc1305 mov qword ptr [rip + 0x513bc9f], rdx
06296649: 488d15a8bc1305 lea rdx, [rip + 0x513bca8]
06296650: c5fa7f05fcbc1305 vmovdqu xmmword ptr [rip + 0x513bcfc], xmm0
06296658: c5fa7f05e8bc1305 vmovdqu xmmword ptr [rip + 0x513bce8], xmm0
06296660: c5fa7f0524bd1305 vmovdqu xmmword ptr [rip + 0x513bd24], xmm0
06296668: c5fa7f0510bd1305 vmovdqu xmmword ptr [rip + 0x513bd10], xmm0
06296670: c5fa7f05e8ba1305 vmovdqu xmmword ptr [rip + 0x513bae8], xmm0
06296678: c5f976c0 vpcmpeqd xmm0, xmm0, xmm0
0629667C: c5fc110d1cbd1305 vmovups ymmword ptr [rip + 0x513bd1c], ymm1
06296684: c7053abd1305ffff0100 mov dword ptr [rip + 0x513bd3a], 0x1ffff
0629668E: 48891d3bbd1305 mov qword ptr [rip + 0x513bd3b], rbx
06296695: 891d85bd1305 mov dword ptr [rip + 0x513bd85], ebx
0629669B: 48890516bb1305 mov qword ptr [rip + 0x513bb16], rax
062966A2: 488d0517bb1305 lea rax, [rip + 0x513bb17]
062966A9: c5fa7f0584bc1305 vmovdqu xmmword ptr [rip + 0x513bc84], xmm0
062966B1: c5fa7f056fbc1305 vmovdqu xmmword ptr [rip + 0x513bc6f], xmm0
062966B9: 48891520ee5208 mov qword ptr [rip + 0x852ee20], rdx
062966C0: c7059abc1305ff01ff01 mov dword ptr [rip + 0x513bc9a], 0x1ff01ff
062966CA: 48890507bb1305 mov qword ptr [rip + 0x513bb07], rax
062966D1: 488d0508bb1305 lea rax, [rip + 0x513bb08]
062966D8: 48890519bb1305 mov qword ptr [rip + 0x513bb19], rax
062966DF: 488d051abb1305 lea rax, [rip + 0x513bb1a]
062966E6: 4889052bbb1305 mov qword ptr [rip + 0x513bb2b], rax
062966ED: 488d052cbb1305 lea rax, [rip + 0x513bb2c]
062966F4: 4889053dbb1305 mov qword ptr [rip + 0x513bb3d], rax
062966FB: 488d053ebb1305 lea rax, [rip + 0x513bb3e]
06296702: 4889054fbb1305 mov qword ptr [rip + 0x513bb4f], rax
06296709: 488d0550bb1305 lea rax, [rip + 0x513bb50]
06296710: 48890561bb1305 mov qword ptr [rip + 0x513bb61], rax
06296717: 488d0562bb1305 lea rax, [rip + 0x513bb62]
0629671E: 48890573bb1305 mov qword ptr [rip + 0x513bb73], rax
06296725: 488d0574bb1305 lea rax, [rip + 0x513bb74]
0629672C: 48890585bb1305 mov qword ptr [rip + 0x513bb85], rax
06296733: 488d0586bb1305 lea rax, [rip + 0x513bb86]
0629673A: 48890597bb1305 mov qword ptr [rip + 0x513bb97], rax
06296741: e83a18dafd call 0x4037f80
06296746: c5f9efc0 vpxor xmm0, xmm0, xmm0
0629674A: c5fa7f050ec01305 vmovdqu xmmword ptr [rip + 0x513c00e], xmm0
06296752: c5fa7f051ec01305 vmovdqu xmmword ptr [rip + 0x513c01e], xmm0
0629675A: c5fa7f052ec01305 vmovdqu xmmword ptr [rip + 0x513c02e], xmm0
06296762: c5fa7f053ec01305 vmovdqu xmmword ptr [rip + 0x513c03e], xmm0
0629676A: c5fa7f054ec01305 vmovdqu xmmword ptr [rip + 0x513c04e], xmm0
06296772: c5fa7f055ec01305 vmovdqu xmmword ptr [rip + 0x513c05e], xmm0
0629677A: c5fa7f056ec01305 vmovdqu xmmword ptr [rip + 0x513c06e], xmm0
06296782: c5fa7f057ec01305 vmovdqu xmmword ptr [rip + 0x513c07e], xmm0
0629678A: c5fa7f058ec01305 vmovdqu xmmword ptr [rip + 0x513c08e], xmm0
06296792: c5fa7f059ec01305 vmovdqu xmmword ptr [rip + 0x513c09e], xmm0
0629679A: c5fa7f05aec01305 vmovdqu xmmword ptr [rip + 0x513c0ae], xmm0
062967A2: c5fa7f05bec01305 vmovdqu xmmword ptr [rip + 0x513c0be], xmm0
062967AA: c5fa7f05cec01305 vmovdqu xmmword ptr [rip + 0x513c0ce], xmm0
062967B2: c5fa7f05dec01305 vmovdqu xmmword ptr [rip + 0x513c0de], xmm0
062967BA: c5fa7f05eec01305 vmovdqu xmmword ptr [rip + 0x513c0ee], xmm0
062967C2: c5fa7f05fec01305 vmovdqu xmmword ptr [rip + 0x513c0fe], xmm0
062967CA: c5fa7f050ec11305 vmovdqu xmmword ptr [rip + 0x513c10e], xmm0
062967D2: c5fa7f051ec11305 vmovdqu xmmword ptr [rip + 0x513c11e], xmm0
062967DA: c5fa7f052ec11305 vmovdqu xmmword ptr [rip + 0x513c12e], xmm0
062967E2: c5fa7f053ec11305 vmovdqu xmmword ptr [rip + 0x513c13e], xmm0
062967EA: c5fa7f054ec11305 vmovdqu xmmword ptr [rip + 0x513c14e], xmm0
062967F2: c5fc1005c6c59e03 vmovups ymm0, ymmword ptr [rip + 0x39ec5c6]
062967FA: 488d15afa5c7fd lea rdx, [rip - 0x2385a51]
06296801: 488d3518a6c7fd lea rsi, [rip - 0x23859e8]
06296808: 488b0dd1ec5208 mov rcx, qword ptr [rip + 0x852ecd1]
0629680F: 488d052aa5c7fd lea rax, [rip - 0x2385ad6]
06296816: 48891d53bf1305 mov qword ptr [rip + 0x513bf53], rbx
0629681D: 48891d64bf1305 mov qword ptr [rip + 0x513bf64], rbx
06296824: 48891d75bf1305 mov qword ptr [rip + 0x513bf75], rbx
0629682B: 48891d86bf1305 mov qword ptr [rip + 0x513bf86], rbx
06296832: 48891d97bf1305 mov qword ptr [rip + 0x513bf97], rbx
06296839: 48891da8bf1305 mov qword ptr [rip + 0x513bfa8], rbx
06296840: 48891db9bf1305 mov qword ptr [rip + 0x513bfb9], rbx
06296847: 48891dcabf1305 mov qword ptr [rip + 0x513bfca], rbx
0629684E: 48891ddbbf1305 mov qword ptr [rip + 0x513bfdb], rbx
06296855: 48891decbf1305 mov qword ptr [rip + 0x513bfec], rbx
0629685C: 48891dfdbf1305 mov qword ptr [rip + 0x513bffd], rbx
06296863: 48891d0ec01305 mov qword ptr [rip + 0x513c00e], rbx
0629686A: 48891d1fc01305 mov qword ptr [rip + 0x513c01f], rbx
06296871: 48891d30c01305 mov qword ptr [rip + 0x513c030], rbx
06296878: 48891d41c01305 mov qword ptr [rip + 0x513c041], rbx
0629687F: 48891d52c01305 mov qword ptr [rip + 0x513c052], rbx
06296886: 48891d63c01305 mov qword ptr [rip + 0x513c063], rbx
0629688D: 48891d74c01305 mov qword ptr [rip + 0x513c074], rbx
06296894: 48891d85c01305 mov qword ptr [rip + 0x513c085], rbx
0629689B: 48891d96c01305 mov qword ptr [rip + 0x513c096], rbx
062968A2: 48891da7c01305 mov qword ptr [rip + 0x513c0a7], rbx
062968A9: c5f057c9 vxorps xmm1, xmm1, xmm1
062968AD: 48891d64c11305 mov qword ptr [rip + 0x513c164], rbx
062968B4: c5f8110d4cc11305 vmovups xmmword ptr [rip + 0x513c14c], xmm1
062968BC: 48891d6dc11305 mov qword ptr [rip + 0x513c16d], rbx
062968C3: c5f8110d55c11305 vmovups xmmword ptr [rip + 0x513c155], xmm1
062968CB: 48891d76c11305 mov qword ptr [rip + 0x513c176], rbx
062968D2: c5f8110d5ec11305 vmovups xmmword ptr [rip + 0x513c15e], xmm1
062968DA: 48891d7fc11305 mov qword ptr [rip + 0x513c17f], rbx
062968E1: c5f8110d67c11305 vmovups xmmword ptr [rip + 0x513c167], xmm1
062968E9: 48891d88c11305 mov qword ptr [rip + 0x513c188], rbx
062968F0: c5f8110d70c11305 vmovups xmmword ptr [rip + 0x513c170], xmm1
062968F8: 881d71c21305 mov byte ptr [rip + 0x513c271], bl
062968FE: 891d64c21305 mov dword ptr [rip + 0x513c264], ebx
06296904: c5f8110d4cc21305 vmovups xmmword ptr [rip + 0x513c24c], xmm1
0629690C: 891d6678cd05 mov dword ptr [rip + 0x5cd7866], ebx
06296912: 4c8d353f77cd05 lea r14, [rip + 0x5cd773f]
06296919: 48891540bb1305 mov qword ptr [rip + 0x513bb40], rdx
06296920: 488d15593d9ffd lea rdx, [rip - 0x260c2a7]
06296927: 48893552bb1305 mov qword ptr [rip + 0x513bb52], rsi
0629692E: 488d355ba5c7fd lea rsi, [rip - 0x2385aa5]
06296935: 48890514bb1305 mov qword ptr [rip + 0x513bb14], rax
0629693C: 488d050dbb1305 lea rax, [rip + 0x513bb0d]
06296943: 48891526bb1305 mov qword ptr [rip + 0x513bb26], rdx
0629694A: 488d157f3d9ffd lea rdx, [rip - 0x260c281]
06296951: 48893538bb1305 mov qword ptr [rip + 0x513bb38], rsi
06296958: 488d35a1a5c7fd lea rsi, [rip - 0x2385a5f]
0629695F: 48890502bb1305 mov qword ptr [rip + 0x513bb02], rax
06296966: 488d0503bb1305 lea rax, [rip + 0x513bb03]
0629696D: 4889152cbb1305 mov qword ptr [rip + 0x513bb2c], rdx
06296974: 488d15b5369ffd lea rdx, [rip - 0x260c94b]
0629697B: 4889353ebb1305 mov qword ptr [rip + 0x513bb3e], rsi
06296982: 488d35e7a5c7fd lea rsi, [rip - 0x2385a19]
06296989: 488905f8ba1305 mov qword ptr [rip + 0x513baf8], rax
06296990: 488d05f9ba1305 lea rax, [rip + 0x513baf9]
06296997: 48891512bb1305 mov qword ptr [rip + 0x513bb12], rdx
0629699E: 488d151b359ffd lea rdx, [rip - 0x260cae5]
062969A5: 48893524bb1305 mov qword ptr [rip + 0x513bb24], rsi
062969AC: 488d352da6c7fd lea rsi, [rip - 0x23859d3]
062969B3: 48890d9eba1305 mov qword ptr [rip + 0x513ba9e], rcx
062969BA: 488d0d9fba1305 lea rcx, [rip + 0x513ba9f]
062969C1: 488905e0ba1305 mov qword ptr [rip + 0x513bae0], rax
062969C8: 488d05e1ba1305 lea rax, [rip + 0x513bae1]
062969CF: 4889150abb1305 mov qword ptr [rip + 0x513bb0a], rdx
062969D6: 488d15a3369ffd lea rdx, [rip - 0x260c95d]
062969DD: 4889351cbb1305 mov qword ptr [rip + 0x513bb1c], rsi
062969E4: 488d3565a6c7fd lea rsi, [rip - 0x238599b]
062969EB: 48890d86ba1305 mov qword ptr [rip + 0x513ba86], rcx
062969F2: 488d0d87ba1305 lea rcx, [rip + 0x513ba87]
062969F9: 488905c8ba1305 mov qword ptr [rip + 0x513bac8], rax
06296A00: 488d05c9ba1305 lea rax, [rip + 0x513bac9]
06296A07: 488915e2ba1305 mov qword ptr [rip + 0x513bae2], rdx
06296A0E: 488d15bb369ffd lea rdx, [rip - 0x260c945]
06296A15: 488935f4ba1305 mov qword ptr [rip + 0x513baf4], rsi
06296A1C: 488d35ad389ffd lea rsi, [rip - 0x260c753]
06296A23: 48890d6eba1305 mov qword ptr [rip + 0x513ba6e], rcx
06296A2A: 488d0d6fba1305 lea rcx, [rip + 0x513ba6f]
06296A31: 488905b0ba1305 mov qword ptr [rip + 0x513bab0], rax
06296A38: 488d05b1ba1305 lea rax, [rip + 0x513bab1]
06296A3F: c5fc110559c01305 vmovups ymmword ptr [rip + 0x513c059], ymm0
06296A47: c5fc100551a29e03 vmovups ymm0, ymmword ptr [rip + 0x39ea251]
06296A4F: 488915caba1305 mov qword ptr [rip + 0x513baca], rdx
06296A56: 488d1563a6c7fd lea rdx, [rip - 0x238599d]
06296A5D: 488935dcba1305 mov qword ptr [rip + 0x513badc], rsi
06296A64: 488d35f5379ffd lea rsi, [rip - 0x260c80b]
06296A6B: 48890d46ba1305 mov qword ptr [rip + 0x513ba46], rcx
06296A72: 488d0d47ba1305 lea rcx, [rip + 0x513ba47]
06296A79: 48890588ba1305 mov qword ptr [rip + 0x513ba88], rax
06296A80: 488d0589ba1305 lea rax, [rip + 0x513ba89]
06296A87: 488915a2ba1305 mov qword ptr [rip + 0x513baa2], rdx
06296A8E: 488d15db339ffd lea rdx, [rip - 0x260cc25]
06296A95: 488935b4ba1305 mov qword ptr [rip + 0x513bab4], rsi
06296A9C: 488d358da6c7fd lea rsi, [rip - 0x2385973]
06296AA3: 48890d2eba1305 mov qword ptr [rip + 0x513ba2e], rcx
06296AAA: 488d0d2fba1305 lea rcx, [rip + 0x513ba2f]
06296AB1: 48890570ba1305 mov qword ptr [rip + 0x513ba70], rax
06296AB8: 488d0571ba1305 lea rax, [rip + 0x513ba71]
06296ABF: 4889159aba1305 mov qword ptr [rip + 0x513ba9a], rdx
06296AC6: 488d1553369ffd lea rdx, [rip - 0x260c9ad]
06296ACD: 488935acba1305 mov qword ptr [rip + 0x513baac], rsi
06296AD4: 488d3545339ffd lea rsi, [rip - 0x260ccbb]
06296ADB: 48890d16ba1305 mov qword ptr [rip + 0x513ba16], rcx
06296AE2: 488d0d17ba1305 lea rcx, [rip + 0x513ba17]
06296AE9: 48890558ba1305 mov qword ptr [rip + 0x513ba58], rax
06296AF0: 488d0559ba1305 lea rax, [rip + 0x513ba59]
06296AF7: 48891572ba1305 mov qword ptr [rip + 0x513ba72], rdx
06296AFE: 488d156b369ffd lea rdx, [rip - 0x260c995]
06296B05: 48893584ba1305 mov qword ptr [rip + 0x513ba84], rsi
06296B0C: 488d35bd329ffd lea rsi, [rip - 0x260cd43]
06296B13: 48890dfeb91305 mov qword ptr [rip + 0x513b9fe], rcx
06296B1A: 488d0dffb91305 lea rcx, [rip + 0x513b9ff]
06296B21: 48890540ba1305 mov qword ptr [rip + 0x513ba40], rax
06296B28: 488d0541ba1305 lea rax, [rip + 0x513ba41]
06296B2F: 4889156aba1305 mov qword ptr [rip + 0x513ba6a], rdx
06296B36: 488d1563a6c7fd lea rdx, [rip - 0x238599d]
06296B3D: 4889357cba1305 mov qword ptr [rip + 0x513ba7c], rsi
06296B44: 488d3575369ffd lea rsi, [rip - 0x260c98b]
06296B4B: 48890de6b91305 mov qword ptr [rip + 0x513b9e6], rcx
06296B52: 488d0de7b91305 lea rcx, [rip + 0x513b9e7]
06296B59: 48890528ba1305 mov qword ptr [rip + 0x513ba28], rax
06296B60: 488d0529ba1305 lea rax, [rip + 0x513ba29]
06296B67: 48891542ba1305 mov qword ptr [rip + 0x513ba42], rdx
06296B6E: 488d159ba6c7fd lea rdx, [rip - 0x2385965]
06296B75: 48893554ba1305 mov qword ptr [rip + 0x513ba54], rsi
06296B7C: 488d356da7c7fd lea rsi, [rip - 0x2385893]
06296B83: 48890dceb91305 mov qword ptr [rip + 0x513b9ce], rcx
06296B8A: 488d0dcfb91305 lea rcx, [rip + 0x513b9cf]
06296B91: 48890510ba1305 mov qword ptr [rip + 0x513ba10], rax
06296B98: 488d0511ba1305 lea rax, [rip + 0x513ba11]
06296B9F: 4889153aba1305 mov qword ptr [rip + 0x513ba3a], rdx
06296BA6: 488d15d3a6c7fd lea rdx, [rip - 0x238592d]
06296BAD: 4889354cba1305 mov qword ptr [rip + 0x513ba4c], rsi
06296BB4: 488d35652f9ffd lea rsi, [rip - 0x260d09b]
06296BBB: 48890db6b91305 mov qword ptr [rip + 0x513b9b6], rcx
06296BC2: 488d0db7b91305 lea rcx, [rip + 0x513b9b7]
06296BC9: 488905f8b91305 mov qword ptr [rip + 0x513b9f8], rax
06296BD0: 488d05f9b91305 lea rax, [rip + 0x513b9f9]
06296BD7: c5fc1105e1be1305 vmovups ymmword ptr [rip + 0x513bee1], ymm0
06296BDF: c5fc100539e09e03 vmovups ymm0, ymmword ptr [rip + 0x39ee039]
06296BE7: 48891502ba1305 mov qword ptr [rip + 0x513ba02], rdx
06296BEE: 488d152b2e9ffd lea rdx, [rip - 0x260d1d5]
06296BF5: 48893514ba1305 mov qword ptr [rip + 0x513ba14], rsi
06296BFC: 488d35bd2f9ffd lea rsi, [rip - 0x260d043]
06296C03: 48890d8eb91305 mov qword ptr [rip + 0x513b98e], rcx
06296C0A: 488d0d8fb91305 lea rcx, [rip + 0x513b98f]
06296C11: 488905d0b91305 mov qword ptr [rip + 0x513b9d0], rax
06296C18: 488d05d1b91305 lea rax, [rip + 0x513b9d1]
06296C1F: 488915fab91305 mov qword ptr [rip + 0x513b9fa], rdx
06296C26: 488d15432f9ffd lea rdx, [rip - 0x260d0bd]
06296C2D: 4889350cba1305 mov qword ptr [rip + 0x513ba0c], rsi
06296C34: 488d35952d9ffd lea rsi, [rip - 0x260d26b]
06296C3B: 48890d76b91305 mov qword ptr [rip + 0x513b976], rcx
06296C42: 488d0d77b91305 lea rcx, [rip + 0x513b977]
06296C49: 488905b8b91305 mov qword ptr [rip + 0x513b9b8], rax
06296C50: 488d05b9b91305 lea rax, [rip + 0x513b9b9]
06296C57: 488915d2b91305 mov qword ptr [rip + 0x513b9d2], rdx
06296C5E: 488d15ab2f9ffd lea rdx, [rip - 0x260d055]
06296C65: 488935e4b91305 mov qword ptr [rip + 0x513b9e4], rsi
06296C6C: 488d35eda6c7fd lea rsi, [rip - 0x2385913]
06296C73: 48890d5eb91305 mov qword ptr [rip + 0x513b95e], rcx
06296C7A: 488d0d5fb91305 lea rcx, [rip + 0x513b95f]
06296C81: 488905a0b91305 mov qword ptr [rip + 0x513b9a0], rax
06296C88: 488d05a1b91305 lea rax, [rip + 0x513b9a1]
06296C8F: 488915cab91305 mov qword ptr [rip + 0x513b9ca], rdx
06296C96: 488d15d32d9ffd lea rdx, [rip - 0x260d22d]
06296C9D: 488935dcb91305 mov qword ptr [rip + 0x513b9dc], rsi
06296CA4: 488d35d5309ffd lea rsi, [rip - 0x260cf2b]
06296CAB: 48890d46b91305 mov qword ptr [rip + 0x513b946], rcx
06296CB2: 488d0d47b91305 lea rcx, [rip + 0x513b947]
06296CB9: 48890588b91305 mov qword ptr [rip + 0x513b988], rax
06296CC0: 488d0589b91305 lea rax, [rip + 0x513b989]
06296CC7: 488915a2b91305 mov qword ptr [rip + 0x513b9a2], rdx
06296CCE: 488d155b309ffd lea rdx, [rip - 0x260cfa5]
06296CD5: 488935b4b91305 mov qword ptr [rip + 0x513b9b4], rsi
06296CDC: 488d35cd2f9ffd lea rsi, [rip - 0x260d033]
06296CE3: 48890d2eb91305 mov qword ptr [rip + 0x513b92e], rcx
06296CEA: 488d0d2fb91305 lea rcx, [rip + 0x513b92f]
06296CF1: 48890570b91305 mov qword ptr [rip + 0x513b970], rax
06296CF8: 488d0571b91305 lea rax, [rip + 0x513b971]
06296CFF: 4889159ab91305 mov qword ptr [rip + 0x513b99a], rdx
06296D06: 488d15532f9ffd lea rdx, [rip - 0x260d0ad]
06296D0D: 488935acb91305 mov qword ptr [rip + 0x513b9ac], rsi
06296D14: 488d35f5349ffd lea rsi, [rip - 0x260cb0b]
06296D1B: 48890d16b91305 mov qword ptr [rip + 0x513b916], rcx
06296D22: 488d0d17b91305 lea rcx, [rip + 0x513b917]
06296D29: 48890558b91305 mov qword ptr [rip + 0x513b958], rax
06296D30: 488d0559b91305 lea rax, [rip + 0x513b959]
06296D37: 48891572b91305 mov qword ptr [rip + 0x513b972], rdx
06296D3E: 488d158ba6c7fd lea rdx, [rip - 0x2385975]
06296D45: 48893584b91305 mov qword ptr [rip + 0x513b984], rsi
06296D4C: 488d35cd359ffd lea rsi, [rip - 0x260ca33]
06296D53: 48890dfeb81305 mov qword ptr [rip + 0x513b8fe], rcx
06296D5A: 488d0dffb81305 lea rcx, [rip + 0x513b8ff]
06296D61: 48890540b91305 mov qword ptr [rip + 0x513b940], rax
06296D68: 488d0541b91305 lea rax, [rip + 0x513b941]
06296D6F: c5fc110569bd1305 vmovups ymmword ptr [rip + 0x513bd69], ymm0
06296D77: c5fb1005f1618203 vmovsd xmm0, qword ptr [rip + 0x38261f1]
06296D7F: 4889155ab91305 mov qword ptr [rip + 0x513b95a], rdx
06296D86: 488d1583369ffd lea rdx, [rip - 0x260c97d]
06296D8D: 4889356cb91305 mov qword ptr [rip + 0x513b96c], rsi
06296D94: 488d35d5359ffd lea rsi, [rip - 0x260ca2b]
06296D9B: 48890dd6b81305 mov qword ptr [rip + 0x513b8d6], rcx
06296DA2: 488d0dd7b81305 lea rcx, [rip + 0x513b8d7]
06296DA9: 48890518b91305 mov qword ptr [rip + 0x513b918], rax
06296DB0: 488d0519b91305 lea rax, [rip + 0x513b919]
06296DB7: 48891532b91305 mov qword ptr [rip + 0x513b932], rdx
06296DBE: 488d157ba6c7fd lea rdx, [rip - 0x2385985]
06296DC5: 48893544b91305 mov qword ptr [rip + 0x513b944], rsi
06296DCC: 488d35ed59bcfd lea rsi, [rip - 0x243a613]
06296DD3: 48890dbeb81305 mov qword ptr [rip + 0x513b8be], rcx
06296DDA: 488d0dbfb81305 lea rcx, [rip + 0x513b8bf]
06296DE1: 48890500b91305 mov qword ptr [rip + 0x513b900], rax
06296DE8: 488d0501b91305 lea rax, [rip + 0x513b901]
06296DEF: 4889152ab91305 mov qword ptr [rip + 0x513b92a], rdx
06296DF6: 488d15b3a6c7fd lea rdx, [rip - 0x238594d]
06296DFD: 4889353cb91305 mov qword ptr [rip + 0x513b93c], rsi
06296E04: 488d3515a7c7fd lea rsi, [rip - 0x23858eb]
06296E0B: 48890da6b81305 mov qword ptr [rip + 0x513b8a6], rcx
06296E12: 488d0da7b81305 lea rcx, [rip + 0x513b8a7]
06296E19: 488905e8b81305 mov qword ptr [rip + 0x513b8e8], rax
06296E20: 488d05e9b81305 lea rax, [rip + 0x513b8e9]
06296E27: 48891502b91305 mov qword ptr [rip + 0x513b902], rdx
06296E2E: 488d159ba4d6f9 lea rdx, [rip - 0x6295b65]
06296E35: 48893514b91305 mov qword ptr [rip + 0x513b914], rsi
06296E3C: 488d358da4d6f9 lea rsi, [rip - 0x6295b73]
06296E43: 48890d8eb81305 mov qword ptr [rip + 0x513b88e], rcx
06296E4A: 488d0d8fb81305 lea rcx, [rip + 0x513b88f]
06296E51: 488905d0b81305 mov qword ptr [rip + 0x513b8d0], rax
06296E58: 488d05d1b81305 lea rax, [rip + 0x513b8d1]
06296E5F: 48891502b91305 mov qword ptr [rip + 0x513b902], rdx
06296E66: 488d1563a4d6f9 lea rdx, [rip - 0x6295b9d]
06296E6D: 4889350cb91305 mov qword ptr [rip + 0x513b90c], rsi
06296E74: 488d3555a4d6f9 lea rsi, [rip - 0x6295bab]
06296E7B: 48890d76b81305 mov qword ptr [rip + 0x513b876], rcx
06296E82: 488d0d77b81305 lea rcx, [rip + 0x513b877]
06296E89: 488905b8b81305 mov qword ptr [rip + 0x513b8b8], rax
06296E90: 488d05b9b81305 lea rax, [rip + 0x513b8b9]
06296E97: 488915fab81305 mov qword ptr [rip + 0x513b8fa], rdx
06296E9E: 488d152ba4d6f9 lea rdx, [rip - 0x6295bd5]
06296EA5: 48893504b91305 mov qword ptr [rip + 0x513b904], rsi
06296EAC: 488d351da4d6f9 lea rsi, [rip - 0x6295be3]
06296EB3: 48890d5eb81305 mov qword ptr [rip + 0x513b85e], rcx
06296EBA: 488d0d5fb81305 lea rcx, [rip + 0x513b85f]
06296EC1: 48890518e65208 mov qword ptr [rip + 0x852e618], rax
06296EC8: 488915f9b81305 mov qword ptr [rip + 0x513b8f9], rdx
06296ECF: 488d15faa3d6f9 lea rdx, [rip - 0x6295c06]
06296ED6: 48893503b91305 mov qword ptr [rip + 0x513b903], rsi
06296EDD: 488d35eca3d6f9 lea rsi, [rip - 0x6295c14]
06296EE4: 48890d4db81305 mov qword ptr [rip + 0x513b84d], rcx
06296EEB: 488d0d4eb81305 lea rcx, [rip + 0x513b84e]
06296EF2: c5fb110506bc1305 vmovsd qword ptr [rip + 0x513bc06], xmm0
06296EFA: c5f81005fe938203 vmovups xmm0, xmmword ptr [rip + 0x38293fe]
06296F02: 488915efb81305 mov qword ptr [rip + 0x513b8ef], rdx
06296F09: 488d15c0a3d6f9 lea rdx, [rip - 0x6295c40]
06296F10: 488935f9b81305 mov qword ptr [rip + 0x513b8f9], rsi
06296F17: 488d35b2a3d6f9 lea rsi, [rip - 0x6295c4e]
06296F1E: 48890d33b81305 mov qword ptr [rip + 0x513b833], rcx
06296F25: 488d0d2cba1305 lea rcx, [rip + 0x513ba2c]
06296F2C: c705d2bb13056abc243f mov dword ptr [rip + 0x513bbd2], 0x3f24bc6a
06296F36: 488915ebb81305 mov qword ptr [rip + 0x513b8eb], rdx
06296F3D: 488d158ca3d6f9 lea rdx, [rip - 0x6295c74]
06296F44: 488935f5b81305 mov qword ptr [rip + 0x513b8f5], rsi
06296F4B: 488d357ea3d6f9 lea rsi, [rip - 0x6295c82]
06296F52: 488915ffb81305 mov qword ptr [rip + 0x513b8ff], rdx
06296F59: 488d1570a3d6f9 lea rdx, [rip - 0x6295c90]
06296F60: 48893509b91305 mov qword ptr [rip + 0x513b909], rsi
06296F67: 488d3562a3d6f9 lea rsi, [rip - 0x6295c9e]
06296F6E: 48891513b91305 mov qword ptr [rip + 0x513b913], rdx
06296F75: 488d1554a3d6f9 lea rdx, [rip - 0x6295cac]
06296F7C: 4889351db91305 mov qword ptr [rip + 0x513b91d], rsi
06296F83: 488d3546a3d6f9 lea rsi, [rip - 0x6295cba]
06296F8A: 48891527b91305 mov qword ptr [rip + 0x513b927], rdx
06296F91: 488d1538a3d6f9 lea rdx, [rip - 0x6295cc8]
06296F98: 48893531b91305 mov qword ptr [rip + 0x513b931], rsi
06296F9F: 488d352aa3d6f9 lea rsi, [rip - 0x6295cd6]
06296FA6: 4889153bb91305 mov qword ptr [rip + 0x513b93b], rdx
06296FAD: 488d151ca3d6f9 lea rdx, [rip - 0x6295ce4]
06296FB4: 48893545b91305 mov qword ptr [rip + 0x513b945], rsi
06296FBB: 488d350ea3d6f9 lea rsi, [rip - 0x6295cf2]
06296FC2: 4889154fb91305 mov qword ptr [rip + 0x513b94f], rdx
06296FC9: 488d1500a3d6f9 lea rdx, [rip - 0x6295d00]
06296FD0: 48893559b91305 mov qword ptr [rip + 0x513b959], rsi
06296FD7: 488d35d2359ffd lea rsi, [rip - 0x260ca2e]
06296FDE: c5f811052abb1305 vmovups xmmword ptr [rip + 0x513bb2a], xmm0
06296FE6: c5fb1005426c8203 vmovsd xmm0, qword ptr [rip + 0x3826c42]
06296FEE: 48891553b91305 mov qword ptr [rip + 0x513b953], rdx
06296FF5: 488d1594a5c7fd lea rdx, [rip - 0x2385a6c]
06296FFC: 48893555b91305 mov qword ptr [rip + 0x513b955], rsi
06297003: 488d35d6379ffd lea rsi, [rip - 0x260c82a]
0629700A: 4889054fb91305 mov qword ptr [rip + 0x513b94f], rax
06297011: 488d0550b91305 lea rax, [rip + 0x513b950]
06297018: 48891549b91305 mov qword ptr [rip + 0x513b949], rdx
0629701F: 488d152a389ffd lea rdx, [rip - 0x260c7d6]
06297026: 4889355bb91305 mov qword ptr [rip + 0x513b95b], rsi
0629702D: 488d353c379ffd lea rsi, [rip - 0x260c8c4]
06297034: 48890d35b91305 mov qword ptr [rip + 0x513b935], rcx
0629703B: 488d0d36b91305 lea rcx, [rip + 0x513b936]
06297042: 4889152fb91305 mov qword ptr [rip + 0x513b92f], rdx
06297049: 488d15b0359ffd lea rdx, [rip - 0x260ca50]
06297050: 48893541b91305 mov qword ptr [rip + 0x513b941], rsi
06297057: 488d35a2a5c7fd lea rsi, [rip - 0x2385a5e]
0629705E: 4889051bb91305 mov qword ptr [rip + 0x513b91b], rax
06297065: 488d051cb91305 lea rax, [rip + 0x513b91c]
0629706C: 48890d1db91305 mov qword ptr [rip + 0x513b91d], rcx
06297073: 488d0d1eb91305 lea rcx, [rip + 0x513b91e]
0629707A: 48891527b91305 mov qword ptr [rip + 0x513b927], rdx
06297081: 488d15882e9ffd lea rdx, [rip - 0x260d178]
06297088: 48893539b91305 mov qword ptr [rip + 0x513b939], rsi
0629708F: 488d35daa5c7fd lea rsi, [rip - 0x2385a26]
06297096: 48890503b91305 mov qword ptr [rip + 0x513b903], rax
0629709D: 488d0504b91305 lea rax, [rip + 0x513b904]
062970A4: 48890d05b91305 mov qword ptr [rip + 0x513b905], rcx
062970AB: 488d0d06b91305 lea rcx, [rip + 0x513b906]
062970B2: 488915ffb81305 mov qword ptr [rip + 0x513b8ff], rdx
062970B9: 488d1510349ffd lea rdx, [rip - 0x260cbf0]
062970C0: 48893511b91305 mov qword ptr [rip + 0x513b911], rsi
062970C7: 488d3502a2d6f9 lea rsi, [rip - 0x6295dfe]
062970CE: 488905ebb81305 mov qword ptr [rip + 0x513b8eb], rax
062970D5: 488d05ecb81305 lea rax, [rip + 0x513b8ec]
062970DC: 48890dedb81305 mov qword ptr [rip + 0x513b8ed], rcx
062970E3: 488d0deeb81305 lea rcx, [rip + 0x513b8ee]
062970EA: 488915f7b81305 mov qword ptr [rip + 0x513b8f7], rdx
062970F1: 488d1528349ffd lea rdx, [rip - 0x260cbd8]
062970F8: 48893511b91305 mov qword ptr [rip + 0x513b911], rsi
062970FF: 488d35caa1d6f9 lea rsi, [rip - 0x6295e36]
06297106: 488905d3b81305 mov qword ptr [rip + 0x513b8d3], rax
0629710D: 488d05d4b81305 lea rax, [rip + 0x513b8d4]
06297114: 48890dd5b81305 mov qword ptr [rip + 0x513b8d5], rcx
0629711B: 488d0dd6b81305 lea rcx, [rip + 0x513b8d6]
06297122: 488915cfb81305 mov qword ptr [rip + 0x513b8cf], rdx
06297129: 488d15a0a1d6f9 lea rdx, [rip - 0x6295e60]
06297130: 48893509b91305 mov qword ptr [rip + 0x513b909], rsi
06297137: 488d3592a1d6f9 lea rsi, [rip - 0x6295e6e]
0629713E: 488905bbb81305 mov qword ptr [rip + 0x513b8bb], rax
06297145: 488d0534b91305 lea rax, [rip + 0x513b934]
0629714C: c5fb1105ccb91305 vmovsd qword ptr [rip + 0x513b9cc], xmm0
06297154: c5f81005d4c28103 vmovups xmm0, xmmword ptr [rip + 0x381c2d4]
0629715C: 488915c5b81305 mov qword ptr [rip + 0x513b8c5], rdx
06297163: 488d1566a1d6f9 lea rdx, [rip - 0x6295e9a]
0629716A: 488935ffb81305 mov qword ptr [rip + 0x513b8ff], rsi
06297171: 488d359856bcfd lea rsi, [rip - 0x243a968]
06297178: 488915d9b81305 mov qword ptr [rip + 0x513b8d9], rdx
0629717F: 488d15da329ffd lea rdx, [rip - 0x260cd26]
06297186: 48893503b91305 mov qword ptr [rip + 0x513b903], rsi
0629718D: 48890504b91305 mov qword ptr [rip + 0x513b904], rax
06297194: 488d35654cb4fd lea rsi, [rip - 0x24bb39b]
0629719B: 488d05febf1305 lea rax, [rip + 0x513bffe]
062971A2: 488915d7b81305 mov qword ptr [rip + 0x513b8d7], rdx
062971A9: 488d15e04bb4fd lea rdx, [rip - 0x24bb420]
062971B0: 48890dd1b81305 mov qword ptr [rip + 0x513b8d1], rcx
062971B7: 488935e2bf1305 mov qword ptr [rip + 0x513bfe2], rsi
062971BE: 488d0dcbb81305 lea rcx, [rip + 0x513b8cb]
062971C5: 488d35844cb4fd lea rsi, [rip - 0x24bb37c]
062971CC: 488915ddbf1305 mov qword ptr [rip + 0x513bfdd], rdx
062971D3: 488905debf1305 mov qword ptr [rip + 0x513bfde], rax
062971DA: 488d15df4cb4fd lea rdx, [rip - 0x24bb321]
062971E1: 488d05d8bf1305 lea rax, [rip + 0x513bfd8]
062971E8: 48890db9bf1305 mov qword ptr [rip + 0x513bfb9], rcx
062971EF: 488935dabf1305 mov qword ptr [rip + 0x513bfda], rsi
062971F6: 488d0db3bf1305 lea rcx, [rip + 0x513bfb3]
062971FD: 488915bcbf1305 mov qword ptr [rip + 0x513bfbc], rdx
06297204: 488d15c5bf1305 lea rdx, [rip + 0x513bfc5]
0629720B: 488905c6bf1305 mov qword ptr [rip + 0x513bfc6], rax
06297212: 488d05170ff203 lea rax, [rip + 0x3f20f17]
06297219: 48890da8bf1305 mov qword ptr [rip + 0x513bfa8], rcx
06297220: 488915b9e25208 mov qword ptr [rip + 0x852e2b9], rdx
06297227: c5f8110501b91305 vmovups xmmword ptr [rip + 0x513b901], xmm0
0629722F: c5fb100569828103 vmovsd xmm0, qword ptr [rip + 0x3818269]
06297237: c5fb110501b91305 vmovsd qword ptr [rip + 0x513b901], xmm0
0629723F: c5f857c0 vxorps xmm0, xmm0, xmm0
06297243: c5fc1105d16ecd05 vmovups ymmword ptr [rip + 0x5cd6ed1], ymm0
0629724B: c5fc1105b56ecd05 vmovups ymmword ptr [rip + 0x5cd6eb5], ymm0
06297253: c5fc1105f96ecd05 vmovups ymmword ptr [rip + 0x5cd6ef9], ymm0
0629725B: c5fc1105dd6ecd05 vmovups ymmword ptr [rip + 0x5cd6edd], ymm0
06297263: c5f8110d156fcd05 vmovups xmmword ptr [rip + 0x5cd6f15], xmm1
0629726B: c5fc1105dd6acd05 vmovups ymmword ptr [rip + 0x5cd6add], ymm0
06297273: c5fc1105656ecd05 vmovups ymmword ptr [rip + 0x5cd6e65], ymm0
0629727B: c5fc11053d6ecd05 vmovups ymmword ptr [rip + 0x5cd6e3d], ymm0
06297283: c5fc1105156ecd05 vmovups ymmword ptr [rip + 0x5cd6e15], ymm0
0629728B: c5fc1105ed6dcd05 vmovups ymmword ptr [rip + 0x5cd6ded], ymm0
06297293: c5fc1105c56dcd05 vmovups ymmword ptr [rip + 0x5cd6dc5], ymm0
0629729B: 488905b66dcd05 mov qword ptr [rip + 0x5cd6db6], rax
062972A2: e849200000 call 0x62992f0
062972A7: 488d05f24ef203 lea rax, [rip + 0x3f24ef2]
062972AE: c5f857c0 vxorps xmm0, xmm0, xmm0
062972B2: c5f057c9 vxorps xmm1, xmm1, xmm1
062972B6: c5fc11051ac01305 vmovups ymmword ptr [rip + 0x513c01a], ymm0
062972BE: c5fc110522c11305 vmovups ymmword ptr [rip + 0x513c122], ymm0
062972C6: c5fc1105eac11305 vmovups ymmword ptr [rip + 0x513c1ea], ymm0
062972CE: 48891d136dcd05 mov qword ptr [rip + 0x5cd6d13], rbx
062972D5: c5f8110dfb6ccd05 vmovups xmmword ptr [rip + 0x5cd6cfb], xmm1
062972DD: 488d0ddc2e5b07 lea rcx, [rip + 0x75b2edc]
062972E4: c5fc11054cbf1305 vmovups ymmword ptr [rip + 0x513bf4c], ymm0
062972EC: c5fc110564bf1305 vmovups ymmword ptr [rip + 0x513bf64], ymm0
062972F4: c5fc11057cbf1305 vmovups ymmword ptr [rip + 0x513bf7c], ymm0
062972FC: c5fc110594bf1305 vmovups ymmword ptr [rip + 0x513bf94], ymm0
06297304: c5fc1105acbf1305 vmovups ymmword ptr [rip + 0x513bfac], ymm0
0629730C: c5fc110534c01305 vmovups ymmword ptr [rip + 0x513c034], ymm0
06297314: c5fc11054cc01305 vmovups ymmword ptr [rip + 0x513c04c], ymm0
0629731C: c5fc110564c01305 vmovups ymmword ptr [rip + 0x513c064], ymm0
06297324: c5fc11057cc01305 vmovups ymmword ptr [rip + 0x513c07c], ymm0
0629732C: c5fc110594c01305 vmovups ymmword ptr [rip + 0x513c094], ymm0
06297334: c5fc1105dcc01305 vmovups ymmword ptr [rip + 0x513c0dc], ymm0
0629733C: c5fc1105f4c01305 vmovups ymmword ptr [rip + 0x513c0f4], ymm0
06297344: c5fc11050cc11305 vmovups ymmword ptr [rip + 0x513c10c], ymm0
0629734C: c5fc110524c11305 vmovups ymmword ptr [rip + 0x513c124], ymm0
06297354: c5fc11053cc11305 vmovups ymmword ptr [rip + 0x513c13c], ymm0
0629735C: c5f857c0 vxorps xmm0, xmm0, xmm0
06297360: c5f8110594c41305 vmovups xmmword ptr [rip + 0x513c494], xmm0
06297368: c5f8110580c41305 vmovups xmmword ptr [rip + 0x513c480], xmm0
06297370: c5f8110510c21305 vmovups xmmword ptr [rip + 0x513c210], xmm0
06297378: c4e27d190547cf9f03 vbroadcastsd ymm0, qword ptr [rip + 0x39fcf47]
06297381: 488b3d58e15208 mov rdi, qword ptr [rip + 0x852e158]
06297388: 8a15341e4d08 mov dl, byte ptr [rip + 0x84d1e34]
0629738E: c5f8110d76bf1305 vmovups xmmword ptr [rip + 0x513bf76], xmm1
06297396: c5f8110d62bf1305 vmovups xmmword ptr [rip + 0x513bf62], xmm1
0629739E: c5f8110d7abf1305 vmovups xmmword ptr [rip + 0x513bf7a], xmm1
062973A6: c5f8110d7ebf1305 vmovups xmmword ptr [rip + 0x513bf7e], xmm1
062973AE: c5f057c9 vxorps xmm1, xmm1, xmm1
062973B2: 488d35b7c76afd lea rsi, [rip - 0x2953849]
062973B9: 891d29c41305 mov dword ptr [rip + 0x513c429], ebx
062973BF: c5fc110d01c41305 vmovups ymmword ptr [rip + 0x513c401], ymm1
062973C7: c5fc110dd9c31305 vmovups ymmword ptr [rip + 0x513c3d9], ymm1
062973CF: c5fc110db1c31305 vmovups ymmword ptr [rip + 0x513c3b1], ymm1
062973D7: 4c8d0dd2c66afd lea r9, [rip - 0x295392e]
062973DE: 4c8d05dbc76afd lea r8, [rip - 0x2953825]
062973E5: c5fc110d8bc41305 vmovups ymmword ptr [rip + 0x513c48b], ymm1
062973ED: c5fc110d6bc41305 vmovups ymmword ptr [rip + 0x513c46b], ymm1
062973F5: 891dd9c71305 mov dword ptr [rip + 0x513c7d9], ebx
062973FB: c705cbc7130540030000 mov dword ptr [rip + 0x513c7cb], 0x340
06297405: 891d05be1305 mov dword ptr [rip + 0x513be05], ebx
0629740B: 891d0fbe1305 mov dword ptr [rip + 0x513be0f], ebx
06297411: 48891ddebe1305 mov qword ptr [rip + 0x513bede], rbx
06297418: 48891de7bf1305 mov qword ptr [rip + 0x513bfe7], rbx
0629741F: 48891db0c01305 mov qword ptr [rip + 0x513c0b0], rbx
06297426: c5e857d2 vxorps xmm2, xmm2, xmm2
0629742A: 48891dccc61305 mov qword ptr [rip + 0x513c6cc], rbx
06297431: 4c893d20c41305 mov qword ptr [rip + 0x513c420], r15
06297438: c5fc110dc8c51305 vmovups ymmword ptr [rip + 0x513c5c8], ymm1
06297440: c5fc110de0c51305 vmovups ymmword ptr [rip + 0x513c5e0], ymm1
06297448: c5fc110df8c51305 vmovups ymmword ptr [rip + 0x513c5f8], ymm1
06297450: c5f8111598c61305 vmovups xmmword ptr [rip + 0x513c698], xmm2
06297458: 891d82671505 mov dword ptr [rip + 0x5156782], ebx
0629745E: 4889056b6bcd05 mov qword ptr [rip + 0x5cd6b6b], rax
06297465: b001 mov al, 1
06297467: c7058f6bcd0501000000 mov dword ptr [rip + 0x5cd6b8f], 1
06297471: 881d796bcd05 mov byte ptr [rip + 0x5cd6b79], bl
06297477: 4889350ac61305 mov qword ptr [rip + 0x513c60a], rsi
0629747E: 488d3503c61305 lea rsi, [rip + 0x513c603]
06297485: 4c890d0cc61305 mov qword ptr [rip + 0x513c60c], r9
0629748C: 4c8d0dedc76afd lea r9, [rip - 0x2953813]
06297493: 4c89051ec61305 mov qword ptr [rip + 0x513c61e], r8
0629749A: 4c8d057fc56afd lea r8, [rip - 0x2953a81]
062974A1: 8805696bcd05 mov byte ptr [rip + 0x5cd6b69], al
062974A7: 4c89354a6bcd05 mov qword ptr [rip + 0x5cd6b4a], r14
062974AE: 48890d536bcd05 mov qword ptr [rip + 0x5cd6b53], rcx
062974B5: 48b9efbeaddecdcc4c3e movabs rcx, 0x3e4ccccddeadbeef
062974BF: 880547c31305 mov byte ptr [rip + 0x513c347], al
062974C5: 8805556bcd05 mov byte ptr [rip + 0x5cd6b55], al
062974CB: 0fb7051e1f4d08 movzx eax, word ptr [rip + 0x84d1f1e]
062974D2: 488935c7c51305 mov qword ptr [rip + 0x513c5c7], rsi
062974D9: 488d35c8c51305 lea rsi, [rip + 0x513c5c8]
062974E0: 4c890dc1c51305 mov qword ptr [rip + 0x513c5c1], r9
062974E7: 4c8905dac51305 mov qword ptr [rip + 0x513c5da], r8
062974EE: 48890d7bc01305 mov qword ptr [rip + 0x513c07b], rcx
062974F5: 48b9efbeadde9a99993e movabs rcx, 0x3e99999adeadbeef
062974FF: 488935bac51305 mov qword ptr [rip + 0x513c5ba], rsi
06297506: 488d35bbc51305 lea rsi, [rip + 0x513c5bb]
0629750D: c70561c013054897a712 mov dword ptr [rip + 0x513c061], 0x12a79748
06297517: 48890d5ec01305 mov qword ptr [rip + 0x513c05e], rcx
0629751E: 0fb70d3ff14108 movzx ecx, word ptr [rip + 0x841f13f]
06297525: 48893d64c51305 mov qword ptr [rip + 0x513c564], rdi
0629752C: 488d3d65c51305 lea rdi, [rip + 0x513c565]
06297533: c70547c013053c9439a9 mov dword ptr [rip + 0x513c047], 0xa939943c
0629753D: 8815bdc31305 mov byte ptr [rip + 0x513c3bd], dl
06297543: 8815c1c31305 mov byte ptr [rip + 0x513c3c1], dl
06297549: 8815c3c31305 mov byte ptr [rip + 0x513c3c3], dl
0629754F: 881577c41305 mov byte ptr [rip + 0x513c477], dl
06297555: 48893584df5208 mov qword ptr [rip + 0x852df84], rsi
0629755C: 48893d4dc51305 mov qword ptr [rip + 0x513c54d], rdi
06297563: 488d3d4ec51305 lea rdi, [rip + 0x513c54e]
0629756A: 668905fbc41305 mov word ptr [rip + 0x513c4fb], ax
06297571: 668905fcc41305 mov word ptr [rip + 0x513c4fc], ax
06297578: 668905fdc41305 mov word ptr [rip + 0x513c4fd], ax
0629757F: 668905c6c51305 mov word ptr [rip + 0x513c5c6], ax
06297586: 668905e3c51305 mov word ptr [rip + 0x513c5e3], ax
0629758D: 66890568c31305 mov word ptr [rip + 0x513c368], ax
06297594: 6689056bc31305 mov word ptr [rip + 0x513c36b], ax
0629759B: 6689056cc31305 mov word ptr [rip + 0x513c36c], ax
062975A2: 6689051fc41305 mov word ptr [rip + 0x513c41f], ax
062975A9: 48893d20c51305 mov qword ptr [rip + 0x513c520], rdi
062975B0: c5fc110570c21305 vmovups ymmword ptr [rip + 0x513c270], ymm0
062975B8: c70586c2130504000000 mov dword ptr [rip + 0x513c286], 4
062975C2: 48891db7c11305 mov qword ptr [rip + 0x513c1b7], rbx
062975C9: c5f811153fc21305 vmovups xmmword ptr [rip + 0x513c23f], xmm2
062975D1: 66890d96c41305 mov word ptr [rip + 0x513c496], cx
062975D8: 881592c41305 mov byte ptr [rip + 0x513c492], dl
062975DE: 66890d91c41305 mov word ptr [rip + 0x513c491], cx
062975E5: 88158dc41305 mov byte ptr [rip + 0x513c48d], dl
062975EB: 66890d8cc41305 mov word ptr [rip + 0x513c48c], cx
062975F2: 881588c41305 mov byte ptr [rip + 0x513c488], dl
062975F8: 66890d4fc51305 mov word ptr [rip + 0x513c54f], cx
062975FF: 88154bc51305 mov byte ptr [rip + 0x513c54b], dl
06297605: 66890d66c51305 mov word ptr [rip + 0x513c566], cx
0629760C: 881562c51305 mov byte ptr [rip + 0x513c562], dl
06297612: 881d5dc51305 mov byte ptr [rip + 0x513c55d], bl
06297618: 66890557c51305 mov word ptr [rip + 0x513c557], ax
0629761F: 66890d52c51305 mov word ptr [rip + 0x513c552], cx
06297626: 88154ec51305 mov byte ptr [rip + 0x513c54e], dl
0629762C: 66890dcbc21305 mov word ptr [rip + 0x513c2cb], cx
06297633: 66890dcec21305 mov word ptr [rip + 0x513c2ce], cx
0629763A: 66890dcfc21305 mov word ptr [rip + 0x513c2cf], cx
06297641: 66890d82c31305 mov word ptr [rip + 0x513c382], cx
06297648: 881d23c41305 mov byte ptr [rip + 0x513c423], bl
0629764E: 881d25c41305 mov byte ptr [rip + 0x513c425], bl
06297654: 881d27c41305 mov byte ptr [rip + 0x513c427], bl
0629765A: 881df1c41305 mov byte ptr [rip + 0x513c4f1], bl
06297660: 881d15c51305 mov byte ptr [rip + 0x513c515], bl
06297666: b87f000000 mov eax, 0x7f
0629766B: 48890576651505 mov qword ptr [rip + 0x5156576], rax
06297672: 48890577651505 mov qword ptr [rip + 0x5156577], rax
06297679: 488d0de051bcfd lea rcx, [rip - 0x243ae20]
06297680: 488d15a9651505 lea rdx, [rip + 0x51565a9]
06297687: 48890da2651505 mov qword ptr [rip + 0x51565a2], rcx
0629768E: 488b0d4bde5208 mov rcx, qword ptr [rip + 0x852de4b]
06297695: 0fb705541d4d08 movzx eax, word ptr [rip + 0x84d1d54]
0629769C: 0fb73dc1ef4108 movzx edi, word ptr [rip + 0x841efc1]
062976A3: 408a35181b4d08 mov sil, byte ptr [rip + 0x84d1b18]
062976AA: 4889152fde5208 mov qword ptr [rip + 0x852de2f], rdx
062976B1: 48890d80651505 mov qword ptr [rip + 0x5156580], rcx
062976B8: 488b0de9281504 mov rcx, qword ptr [rip + 0x41528e9]
062976BF: 6689054a651505 mov word ptr [rip + 0x515654a], ax
062976C6: 66893d45651505 mov word ptr [rip + 0x5156545], di
062976CD: 40883540651505 mov byte ptr [rip + 0x5156540], sil
062976D4: 881d3b651505 mov byte ptr [rip + 0x515653b], bl
062976DA: 488b01 mov rax, qword ptr [rcx]
062976DD: 483b45d0 cmp rax, qword ptr [rbp - 0x30]
062976E1: 750f jne 0x62976f2
062976E3: 4883c468 add rsp, 0x68
062976E7: 5b pop rbx
062976E8: 415c pop r12
062976EA: 415d pop r13
062976EC: 415e pop r14
062976EE: 415f pop r15
062976F0: 5d pop rbp
062976F1: c3 ret
062976F2: e80913cd02 call 0x8f68a00
062976F7: 0f0b ud2
