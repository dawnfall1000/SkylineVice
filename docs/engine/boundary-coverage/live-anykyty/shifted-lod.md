# Shifted shared LOD selection

City22 stopped at epoch 1778 in the primary draw at `001AE14C`.
The engine selected prop_batch_lod technique and pass 24, mesh 2221
(`0ec6fec96754b40c`), segment 1, shared row 30Ah and shift 4.
The [earlier table](../world62.md) labels this pair cleared. That describes
the previously observed input, not every possible call to the shader.

The original ELF at `001ADD34` tests the low 15 header bits against one.
The two BEXTR operations extract 23-bit fields at bits 16 and 40.
The larger field minus one feeds LZCNT, then ESI is reduced by 57.
With owner+A4h bit 2 clear and ESI nonzero, `001ADD80` jumps directly to
`001AE14C`, bypassing the zeroing at `001AE142`. The installed thunk saves
ESI as the shift argument before passing the table in RSI.

The local stock capture of mesh 2221 copies USER10 to s42 at PC 14h.
PC 54h reads its top three bits. PC 138h loads the descriptor at
USER2+560h. PC 148h tests bit 27. The nonzero shift and set bit take
PCs 1F4h–20Ch, which load one dword at `(word << 2) & 0x1ffffffc`
and shift it right by 15. For native word 9800030Ah the load spans
C28h–C2Bh. This path does not require the nested two-queue selector.
The independent USER11 material load at PC 8D0h still needs the existing
material specialization and paired pixel stage 2388.

The proxy row owner retains the selection allocation and exposes
four bytes per argument row starting at offset zero. The direct binding
must preserve USER10. Clearing it would skip the count read. A successful
bind alone does not establish a recorded draw or visible output.
