# Classed texture dictionary binds

The 34 direct calls in 03837D00 pass the worker context from TLS at offset
−28h, a semantic hash in ESI and a texture backing in RDX. The pinned ELF,
baseline PE and City182 stage agree from each RDI load through its call.
The rule pins those windows and the complete 247-byte body.

012DE4A0 tests RDI and branches directly to the return at 012DE596 for a
missing context. This precedes every dereference. The backing, dictionary
phase 2, bucket count, key match and nonzero handle are checked before
publication. A live context can request access 83h at 012DE541, publish the
backing's +28h view, set a dirty bit and clear the old reference at 012DE57C.
The lookup and unchanged-view exits preserve that distinction.

This is evidence of null-context isolation only. It establishes neither a
bound Vulkan image nor the readiness of the scene composite.

| Call | Load into RDI | TLS base register |
|---|---|---|
| 038389B2 | 038389AB | rax |
| 03840E1C | 03840E11 | rax |
| 03846498 | 03846491 | rax |
| 038491CC | 038491C5 | rax |
| 03849268 | 03849261 | rax |
| 038492FC | 038492F5 | rax |
| 03849386 | 0384937F | rax |
| 0384954C | 03849527 | rax |
| 038496DB | 038496D0 | rax |
| 0384999A | 0384998F | rax |
| 03849A01 | 038499FA | rax |
| 03849A5C | 03849A55 | rax |
| 03849A9D | 03849A78 | rax |
| 03849B40 | 03849B1B | rax |
| 03849B61 | 03849B5A | rax |
| 03849B86 | 03849B7B | rax |
| 03849BBA | 03849BAF | rbx |
| 03849BD8 | 03849BC4 | rbx |
| 03849BF9 | 03849BE9 | rbx |
| 03849C25 | 03849C1A | rbx |
| 03849C3E | 03849C2A | rbx |
| 03849C5A | 03849C4A | rbx |
| 03849C7F | 03849C74 | rax |
| 0384A737 | 0384A730 | rax |
| 0384A7A1 | 0384A79A | rax |
| 0384A809 | 0384A7FE | rax |
| 0384AA1F | 0384AA18 | rax |
| 0384AAAF | 0384AAA4 | rax |
| 0384AADB | 0384AAD0 | rax |
| 0384D532 | 0384D52B | rax |
| 03856567 | 0385654A | rcx |
| 03856636 | 0385662F | rax |
| 03856657 | 03856650 | rax |
| 03858D32 | 03858D0D | rax |
