# Job 82 particle viewport bindings on PS5 retail

City20 stopped in `08210420` with 22 first-walk pairs (17 sprites and
five trails). The second walk planned five CS1127 dispatches for view 1
and five CS1128 dispatches for view 0. The log reported successful pipeline
creation only for these viewport passes. It did not establish the identity
of each pair across the walks, command submission or output.

## City21b sampled input

The mixed job recorded 17 CS1125 and five CS1126 operations. All ten
viewport requests resolved seven of eight inputs. USER[0]+20h selected
101C26E3C0 for view 1 and 101C26EF00 for view 0. Both records had a null
descriptor at +18h. No viewport dispatch was recorded for this job.

For an embedded sampled view, follow root+28h to root+40h and check the
back pointer at view+8. Pair it with the first walk's writable view at
0E774B20 or ring+40h+8×index. The native grid lease is usable only when
both views agree on root, generation, buffer and the full window of A4h
records with zero bias. Explicit views continue through the existing
buffer resolver. A matching lease alone does not prove GPU completion.

## City22 runtime check

With caster stages 1–6423 omitted, the mixed job recorded 17 CS1125,
five CS1126, five CS1127 for view 1 and five CS1128 for view 0.
The previous missing-input failure did not recur at this checkpoint.
Both RT scenes retired at epoch 1657. The particle output still needs
a downstream consumer check. The second capture showed the loading spinner.

## What the two walks share

At `0821119B`, before either walk, `01360270` publishes **F4BEF167**.
This corrects the older bank interpretation in [world62](../world62.md).
`029A2A16..33` stores its selector at `0CDC6AB2`. At `01360318..52` the
engine reads the manager at `[0E7996F8]`, the lane at `[[0E791228]+1]`
and the row count byte at manager+29500h. Wrapper slot +118h takes
`[manager+29508h+16*lane]`, count × 128 bytes and a 128-byte stride.
`0135F4FB` copies the data and `0135F537` divides by stride. Zero size
takes the unbind path at `0135F5EE`. Retain the immutable CPU upload through
both walks. The bank+60h view at `00B7FC69` and `0082215E` corresponds to
`0CDC6AE8` (675A559F), a different resource. It cannot replace this upload.

## Mounted viewport table

All three programs use eight set-zero storage buffers and groups of
64 × 1 × 1. Byte offsets are hexadecimal relative to USER[0]. Brackets
mean a pointer load. Binding indices are listed in CS1127/1128/1129 order.

| Path | Binding | Hash | Role and producer |
|---|---|---|---|
| +00 | 1/1/3 | C599B321 | Read 512 × 8 bytes at root `[0E77BB80]`, full alias `[0E77BB88]`. See `025D69F7..6A52` and `00B8617C..92`. When emitter row +10h bit 19 is set, row +0Ch selects the count and low 20 bits of the next word give the first particle. Otherwise row +24h supplies count and +0Ch the first particle. |
| +10 | 5/5/6 | F4BEF167 | CPU table above. Sprite scalar loads reach +7Bh per record, trail loads +5Fh. |
| +20 | 3/2/5 | 8663A8DD / CFA5032A | Read the first walk's particle records. `0299AD10..39` and `029A2E47..5C` give cells `0CDC6AC6/8`. At `00B8630D/4D` both use the same sampled view from the emitter's +58h method. Sprite accesses reach +8Fh, trail +8Bh, average tangents +7Fh. |
| +30 | 7/7/7 | CD73A168 | Sole write, two dwords per particle. `08211A19..24` selects alias `[bank+78h+8*viewport]` for root `[bank+60h+8*viewport]`. Bank is `0CDC6910` for direct, `0CDC6940` for indirect. `029A2F91..AF` and `025D5650` construct three distinct 8-byte structured pairs per bank. |
| [+40] | 0/0/0 | C8D4D241 | Read the 180h-byte emitter row from `08211626` → `00820AE0` with system, emitter, ranked component and dword `[0CDC6AF0]`. Highest sprite read ends at +15Bh. Recompute once per selected second-walk pair, before camera changes. |
| [+48] | 2/3/4 | 07487391 | Read P+C0h..CFh of the 1E0h projection. All three shaders fetch only this origin vector. |
| [+50] | 6/6/1 | C1BC91C0 | Read lane data at `[emitter+2D0h+80h*lane]` as in the primary walk. The 2D0h-byte snapshot includes dwords at +294h and +2C0h..2CBh. |
| [+58] | 4/4/2 | 5DA02933 | Read the viewport index. `08211933..1A10` publishes 16 bytes with dword zero equal to viewport and the next dword from the definition lookup at +370h/+378h. The mounted programs do not read the trailing scratch words. |

For emitter method `08D23070`, the sampled record at +20 comes from
`[[0E774B18]+28h]`. The primary write alias is `[0E774B20]` and
`025D4906..59` creates C800h records with stride A4h. For `08D22400`,
use `ring=[[0E7996F8]+29550h]` and the current rotation index from
`00B86418..7E`. Its sampled view is `[[ring+8*index]+28h]`, distinct
from the primary write slot at ring+40h+8*index. Other vtable targets
remain unresolved. Keep the actual sampled and output leases. Order the
primary writes before this read, then the viewport writes before the root
transitions at `08211E6F` and subsequent users. An indirect launch reads
12 bytes at `[0CDC6A40]` plus slot × 32, following the CS1124 producer.

## Selected camera and dispatch order

`061FB299..2B5` copies 730h bytes from `[0DCCA190]+10h` when present.
`082104D3` activates the destination `0CDC6B40` for the job. The control
flow does not identify this persistent object with phase+7C0h.

* View 0 uses that initial camera. Only the trail path visits this view.
* View 1 requires emitter+374h equal to 1. At `08210465..49E` the
  source is `0BE85980 + 30F0h + 3360h * i32([0BED0A50] XOR worker)`,
  where worker is one when the TLS flags at -F0h have either bit of mask
  6 set. The destination is `0CDC7290`. At `08210578..5AF`, the new
  translation is the direction at `0D51BA60` multiplied by 20,000
  (`09C7E4AC`) and added to the initial camera's +F0h vector with FMA.
  `0196A1E9..25A` refines the reciprocal of 32, truncates the sector
  coordinates, saves residual X/Y and original Z, and packs saturated
  signed halfwords into the last lane at camera+400h.
* View 2 requires definition+413h bit 1. `08211B35..74` uses
  `[0BED1C70]` on the main path, or `[0BED1C68]+7A0h+730h*TLS[-144h]`
  on the worker path.

The scope callback at `08211CF3` uses `082103D0` to restore the prior
camera and republish its projection. The [native helper](../../../../crates/skylinevice-arena-host/src/sched/native_mainview/ptx_view_camera.rs)
computes the consumed vector without mutating title TLS. In mode 1
`0136088A` reads camera+400h. Other modes take `0136119D` → `0853DB00`
with a zero origin. This local calculation covers the mounted shaders'
origin fetches only. It does not reproduce the whole secondary camera.

Use the second pass over the engine pair list, preserving duplicates and
view order. Selector 3 chooses CS1127, selector 4 CS1128, and selector 5
CS1129 when component bit 28 resolves to mode 1. Only selector 5 forces
the direct group count to one. The indirect branch first checks the
FFFFh slot sentinel at `08211A86`. The two launches are at `08211AB4`
and `08211AF3`. Preserve the eventual CS1137/1138 consumer order.

## Evidence limits

* ELF `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`,
  Zword revision 105 at `08210420`, graph
  `5ef4018f9aa326f9a69d098fb66ba99f31b09f9ac7c1a6fb0b8041af25cdc6fd`,
  decompilation `a9be94c209aaa62d62803c17e26f4c5a71ae21ef669ad63235f37810cc482167`.
  Partial with 17 unmodeled instructions. Checked original ELF machine
  code including camera copies at `082104A3/AC/C1/CA`.
* FXDB member 40000h. Extracted CS1127/8/9 stage keys
  `5374bf25f9298d63`, `6d80dff40115bd7a`, `3b9576f6f52bc966` from
  local `target/world72zan/ptx/manifest.tsv`. The shader disassembly
  shows the final stores at +910h, +5A8h and +5BCh. The mounted probe
  `target/city21_probe.log` confirms descriptor order and writability.
  City20 did not select CS1129. Actual GPU results remain unverified.
