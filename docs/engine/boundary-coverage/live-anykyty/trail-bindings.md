# Job 82 trail bindings

City20 selected 17 sprites and five trails in the first walk. It built CS1125
through CS1128 and stopped before the five trails and ten viewport dispatches
had been recorded. The [world72zat mapping](../world62.md) established the
shared producer. Its boot only selected sprites. Neither result proves the
following trail bindings reached a GPU consumer.

## What selects the output

At `00B7E4D1`, comparison of definition byte +411h with one and subtraction
of carry select the pass byte at `0CDC6A81` for zero and `0CDC6A82` otherwise.
The CPU builder needs that byte before it constructs the 180h-byte row.
The write view has a different condition. `00B7E031..3F` chooses kind zero,
then `00B819EF..19FD` chooses kind two and skips the publication for every
other nonzero kind. `00B7E074` uses the selector at `0CDC6A94` for kind two.
The native path requires a proven 5F140B9B view before dispatch. Kind one
does not establish this view.

The emitter method at vtable +58h selects the source. `08D23070` loads
`[0E774B20]` at `00B7DFD1`. `08D22400` selects the ring at
`[[0E7996F8]+29550h]` and reads its rotated view at +40h plus eight times
the index at `00B7E905`. Both store the view in stack +170h. An unresolved
method at `00B83C28` needs its own result.

## Shared CPU table

The [historical emitter map](../world62.md) conflated two class-zero
resources. `01360318..52` loads selector `0CDC6AB2`, the first
`MAIN_RESOURCES` entry (F4BEF167). The manager is `[0E7996F8]`, the lane
is byte `[[0E791228]+1]` and the table pointer is
`[manager+29508h+10h*lane]`. The virtual call at +118h takes a byte
count of `byte[manager+29500h] << 7` and a stride of 80h. Both primary
pipelines retain the job's CPU upload at U2+20.

By contrast, `00B7FC69` loads selector `0CDC6AE8`, entry six of
`EXTRA_RESOURCES` at `0CDC6ADC` (675A559F). This selects the bank +60h
root at `00B7FC75..96`. Neither primary shader lists that hash in its
mounted U2 table. The sprite's bank +78h write has independent storage.
See the [selector arrays and publications](../../../../crates/skylinevice-arena-host/src/post/startup_ptx_prerender.rs).

## Mounted CS1126

Offsets in this table are hex. U0 and U2 name the original user table
roots. Brackets mean an indirect pointer. The binding numbers are from
the local probe, with the native typed hint for the temporal grid. Match
on the resource path. The byte counts below distinguish producer spans
from individual shader accesses.

| Binding | Path | Hash | Access and source |
|---:|---|---|---|
| 0 | U2[A0] | C8D4D241 | Read 180h-byte CPU emitter row copied at 00B7F852. CS1126 reads through +17Bh. |
| 1 | U2+10 | C599B321 | Read alias 0E77BB88, 512 × 8 bytes. The indirect branch uses two dwords for count and first index. |
| 2 | U2+70 | 5F140B9B | Read and write the selected trail view. Indexed loads at shader PCs A4h..E4h and stores at 1144h..119Ch reach +A3h of each record. Keep the actual view stride and lease. |
| 3 | U2[C0] | 5DA02933 | Read 10h-byte view row. Primary view zero, then definition lookup, then the retained two dwords of the emitter row. CS1126 reads the first two dwords. |
| 4 | U2[B0] | C1BC91C0 | Read 2D0h bytes at the pointer in emitter +2D0h plus 80h times lane. Last dword at +2CCh. |
| 5 | U2+20 | F4BEF167 | Read the manager's lane table with 80h-byte stride. PCs 100h..114h consume 60h bytes at the first view dword shifted left seven. |
| 6 | U2[A8] | 07487391 | Read 1E0h-byte camera projection block from the same lane as the transform. |
| 7 | U2[B8] | 3C0335DF | Read 18h bytes through the descriptor at definition +390h. PC 348h reads +14h. |
| 8 | U2+50 | 1D970B17 | Read 80h-byte camera transform block. PCs 3ECh and 63Ch read its first 40h bytes. |
| 9 | U2+30 | 8E78E380 | Read 0Ch-byte row at 0C036100 indexed by stack plus lane. |
| 10 | U0+2C0 | FAC22BE4 | Read C17 color table, 8,964 × 4 bytes. |
| 11 | U2+00 | 22ED414C | Read CS1123 tint via alias 0CDC6A78 of 0CDC6A70, 512 × 12 bytes. PC 604h multiplies the lane row index by 12. |
| 12 | U2+40 | 314B8C17 | Read 120h-byte row at 0C036140 indexed by stack plus lane. |
| 13 | U2+60 | B64B096D | Atomic dword add at PC 800h on 0CDC6A28, 6,144 bytes with stride four. |
| 14 | U2+90 | 73C3B6A9 | Atomic signed dword maximum at PC 88Ch on 0CDC6A38, 12,288 bytes with stride eight. |
| 15 | U2+80 | A3693EFF | Atomic dword add at PC 900h on 0CDC69F8, eight counters of four bytes. |
| 16 | U0+300 | 0048742C | Read 7FCh-byte row at 0C032C40 indexed by stack plus lane. |
| 17 | U0+17B0 | 8338771C | Store X at PCs C14h..1104h to the R8_UINT temporal grid. Use the same typed storage view as CS280. |

Compared with [CS1125](../../../../crates/skylinevice-arena-host/src/sched/native_mainview/ptx_sprite.rs),
CS1126 drops the definition texture, its immutable sampler and the bank +78h
write. The remaining four writable U2 slots and five indirect
constants move down 30h. Direct dispatch at `00B8032F` uses the unsigned
count plus 63 shifted right six. Indirect dispatch at `00B80126` skips
slot FFFFh and consumes the CS1124 argument buffer at slot times 32 bytes.
Keep the first walk in pair order. CS1137 reads 0CDC69F8 and CS1138
consumes 0CDC6A28 and 0CDC6A38 after the viewport walk.

## Evidence

Local FXDB member at 40000h, family 5, CS1126 key `e900b137ae7fc188`,
5,216 code bytes, FNV `bf1df7277ba64d50`. The stage manifest is under
`target/world72zan/ptx`. Compare `target/world72zaq/probe.log` lines
540–578 and 842–875, the typed lowering in
[startup_ptx_begin.rs](../../../../crates/skylinevice-arena-host/src/post/startup_ptx_begin.rs)
and the local shader disassembly. All shader PCs above are relative to the
CS1126 code. The original ELF at `00B819EF` begins
`83f8020f858fc6ffffbb64010000e943c6ffff`.

PS5 retail ELF `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`.
Zword revision 105, entry 00B7DE20, graph
`7443c017440e950e1eca6c3bf8e055bbe869f09474783ab9b4e04b6b5643078d`,
decompilation `ef90131fcc32a797204c1546d3e5782a46b04851065424936fcd486177aba435`.
Analysis was partial. Selection and dispatch branches were checked against
the original ELF.
