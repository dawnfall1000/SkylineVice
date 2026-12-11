# Picker callbacks and the copy/reset seal

## Result, scope and pins

**Static checkpoint, not a production seal certificate.** The receiver chain, original callback ABIs, phase-query methods, two static-object choices and reset/bounds separation below are recovered. Known callback bodies collapse to numeric/table reads, a mask store and explicit trap/RET leaves. The remaining selection obligation is **which entity vptrs can actually reach the bounds virtuals**, plus the executing `__cxa_guard_*` provider and allocator slow-path ordering. These have concrete autonomous follow-up work; `completed_ingress_reentrancy_closed`, `all_selected_receivers_closed`, `deadlock_safe_capture_schedule_closed`, and `production_borrow_issuer_exists` stay **false**. No constructor for a production source-borrow token is authorized.

Private worktree base: `bb9d7abb3da0e0c36dca7379442c62ce38d06f5b`, containing runtime `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542` and research `0eacbdde`. Original ELF: `D:/SkylineVice/_decomp/ps5-retail/eboot.elf`, SHA256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. All addresses are original ELF VAs. They are not a 1.002 mapping. Findings are static; no race, runtime type selection or lock contention was observed.

Exclusive outputs are this directory's five files. No runtime, installer, other contract, IDA database, main-tree or shared build-cache edits; no tests/build/boot/GPU/window execution. The source collector was actually run against the original ELF. It parses FDE starts/ends, decodes from original entries, retains raw dynamic/PLT RELA records, original bytes and source-export hashes, and marks missing exports. Entry bytes are evidence, not authorized trampoline windows. `names.tsv` is an unapplied alias queue for the canonical single writer.

## 1. The two receivers at ingress are different

At each of `01EB3589/35A4/3890/38A7/38BF/38DA`, the ABI is:

```text
entity = resolved request handle in R15
proxy = qword[entity+28]
drawable = qword[proxy+8]
EAX = drawable.vptr[48](RDI=drawable, ESI=0)
```

The `+48` receiver is **the drawable**, not the entity and not the proxy. The caller tests `EAX & FF00` (AH, bits8–15) and then, through separate repeated calls, AL masks1/8/4 (bits0/3/2). The path to `01EB35AF` is `(AH-nonzero && low-bit0) || (AH-nonzero && low-bit3) || (AH-nonzero && low-bit2)`, with original short-circuit order. Do not CSE these separately executed getter reads into one load without a source-stability proof.

At `01EB35C9`, by contrast:

```text
proxy.vptr[60](RDI=proxy, RSI=entity,
              RDX=qword[BED1A50], RCX=&stack_u16_initially_1)
```

The return is unused; the possibly modified stack word is stored in the selected 112-byte row at `+62`. This call happens **before** the `+ED4` reservation at `01EB35ED`. Thus these callbacks cannot see an unfinished 112-byte reservation belonging to this call. They do run after its free-list pop/ref increment; a recursively invoked snapshot would still violate whole-ingress completion. Cached input does not run this callback route. The enclosing request's actual completion remains stores `01EB34D8/DD`, full u32 EAX at `01EB34EE`, RET `01EB3502`; this work does not repeat the solved 22-site census.

### Constructor and publication joins, not offset-subtraction guesses

`01494B80` saves incoming RDX at `01494B98`, then stores it to `proxy+8` at `01494E02`. `01180F50` receives this drawable in RSI, saves it in R15, and forwards it as the third base-constructor input. The composite arm calls `01493920` at `011812D6`, installs address point `A34D1F0` at `011812EF`, and is published as `entity+28` at `0117BDDE`. `0117B9F0.c:464–508,627–632` joins drawable selection from the existing store families to that factory. This is a real reachable construction chain, not a proof of exclusive membership for every pool/entity type.

Two distinct publications must not be added as active callback witnesses: `01180DBA` clears RSI before factory call/publication `01180DC4`; `02C27F72` likewise clears RSI before call/publication `02C27F93` on entity A2852C0. On the composite constructor path `011812CD` forwards that null, leaving proxy+8 null. Ingress test `01EB3567` skips all +48/+60 callbacks for such a publication until an actual later drawable writer is proved. A constructed entity with a non-default bounds slot does not automatically exercise the picker callback path.

Original drawable placement/construction stores retained by the collector include:

| Address point | Producer store | Original +48 relocation target |
|---|---|---|
| `A3DBD88` | `00AA67B0` after base placement | `A3DBDD0 → 0197CD80` |
| `A3DBE88` | `00AA80D3`; temporary base `0117D5EA` | `A3DBED0 → 0197CD80` |
| `A3DBF08` | `00AA2FE3` to adjusted object base | `A3DBF50 → 0197CD80` |
| `A3DBE08` | `0117D64E`, replacing the temporary base | `A3DBE50 → 000DB310` |

`0197CD80` is a leaf: with ESI=0 it finds the first nonzero u32 among drawable `+80,+84,+88,+8C`, then returns it AND `FFFEFFFF`; all-zero returns0. General entry uses signed `jg` for ESI>3, not an unsigned arbitrary-index API. It has no call, wait, allocation, mutation or recursive ingress. `000DB310` returns1, whose high byte is zero; that alternate drawable therefore **does not enter** proxy+60 through these tests. `A3DBF88+48` is `044960C0` (`INT41; RET`), an abstract/trap base, not another success getter. Constructor and final-vptr publication matter; do not treat a base-destructor vptr rewrite as a newly admitted live class.

## 2. Proxy +60 and the actual picker phase

`evidence.json:tables` resolves +60 on the 33 previously mapped proxy address points, rather than treating every RELA-minus60 candidate as a class. This is a useful candidate family map, **not an independent exhaustive proof of all entity+28 publications**. Eleven have no constructor reference retained in this receipt and are inherited from the earlier proxy map: A1B81E8,A1B8388,A1B86D8,A1B8878,A1B8A18,A1B8BB8,A1B93F8,A34D778,A38B988,A38C068,A38C3E8. The rest have original references retained, which still require following the actual destination stores:

| +60 body | Address points |
|---|---|
| `02B94AF0` | A1B81E8,A1B86D8,A1B8A18,A1B8D58 |
| `029A39F0` | A1B8878,A1B8BB8,A38B988,A38BEA8,A38C068,A38C3E8,A38C5A8,A38C928 |
| `014A8D40` | A1B8F18 |
| `01624D90` | A1B9258 |
| `02D43450` | A1B93F8 |
| `01625D10` | A34C720,A34C8C0,A34CC00 |
| `014AC270` | A34CA60 |
| `01455860` | A34D1F0 |
| `003DBF20` | A34D3D0 |
| `00346C80` | A34D778 |
| `0634BB10` | A34D958 |
| `06351610` | A34DB18 |
| `004F6F50` | A38BB28,A38C768 |
| `00DC7900` | A38BCE8 |
| `01625B40` | A38C228 |
| `000012D0` | A1B90B8,A1B9C68 |
| `044960C0` | A1B8388,A1B8540,A34D5B0 |

`01455860`, `014A8D40`, `014AC270` and `003DBF20` use the table helpers `014563B0`, `014A8CF0`, `003DBED0` and numeric mask production. `01455860`'s `LOCK OR16 proxy+AB0` sites `0145618B/61FC` are single atomic updates, **not mutex acquisitions**. Their phase-ID selection excludes the actual picker ID45. It still writes the caller's u16 mask; RET cannot replace it. The other bodies contain numeric/table work and conditional entity bounds queries. `000012D0` is an actual RET; `044960C0` is an actual trap.

### BED1A50 closes a falsely generic callback frontier

The object passed in RDX is constructed by `03FB9710`: `03FB9717` loads phase ID45 for `0198FEC0`, whose `0198FEDE` stores it to phase+8. `03FB9732` installs `A1BAE00`; `03FB9A4E` publishes that same object to `BED1A50`. Original RELA `A1BAE28` and `A1BAE30` both point to `00011550` (`xor eax,eax; ret`). Consequently the phase `+28/+30` queries are zero-return leaves **for this published constructor object**, not arbitrary event callbacks. This closes the non-diagnostic outgoing calls of `0634BB10` and `06351610` for that object. The missing pseudo-C exports (`046F5890`, `0634BB10`, `0820A170`, and the camera caller bodies `06221690/06239980`) have complete original FDE decodes, not implied source reads.

`036E071F` constructs the phase on R12 and `036E072B` publishes the same R12 to `D03D868`, which ingress loads at `01EB3289` as its queue owner. Thus BED1A50 and the sealed queue owner are the same object on this construction route. A separate original store `0472C85A` changes `D03D868` during another lifecycle route; all-lifecycle identity/teardown ordering remains open. The receipt therefore distinguishes `phase_query_slots_for_published_constructor_closed=true` from `phase_queue_owner_all_lifecycle_identity_closed=false`. Known ID45 mask-body branches read phase+8/vptr; `01455860`'s phase+161C read belongs to IDs15hex/54hex, not picker2Dhex.

### Remaining transitive entity-bounds sites

Conditional `entity.vptr+240` calls are `02B95184`, `029A40B1`, `02D43ADA`, `004F7680`, `0162576E/579A`, `0034734E`, `06342450` (via `00346C80 → 06342050`), and `016260EA` in `01625D30` (shared by `01625D10/01625B40/00DC7900` and a fallback from `01624D90`). They use aggregate-result ABI **RDI=32-byte output, RSI=entity**, not this=RDI. Their actual receiver set must be joined to ingress handle/pool and final constructor publication. No decoded normal-path method or resolved helper here directly calls ingress/snapshot or waits; this excludes neither an unjoined entity getter nor its descendants.

## 3. 01EB2ED0: static objects, guard scope and unreachable child calls

`ADB71D8` is a pointer to one of two **static objects**, whose first qword is a loader-relocated vptr:

| Selector ADB71C4 | Object → vptr | +0 cell → method | +80 cell → method |
|---|---|---|---|
| 0 | A60CFD0 → A390900 | A390900 → 016E9A90 | A390980 → 016E9B20 |
| nonzero | A60CFD8 → A390A40 | A390A40 → 00011550 | A390AC0 → 046F5890 |

The original title's guard-acquire/publish/release sequences are `01EB3042 → 01EB307E → 01EB3085` and `01EB30B4 → 01EB30F0 → 01EB30F7`. Between successful acquire and release are only selector read and pointer selection/publication. No selected virtual runs under that guard. Calls are speculatively devirtualized: the code compares against `016E9A90`/`016E9B20`, inlines those matching bodies, and otherwise uses `call RAX@01EB31B4/31E8`. On the first choice +0 reads `ADB7128!=0`; the matching +80 branch reads backing+3E0 and backing+3E8 bit7 before the numeric fallback/white-scale choice. On the second choice +0 actually runs the zero leaf through `01EB31B4`, so **046F5890 is unreachable from this routine with the original vptrs**. That body's real child+18 calls at `046F58CA/5905` must not be added as active picker reentry edges merely because they occupy a neighboring slot. It remains a live method elsewhere, not certified globally harmless.

There is possible cold contention in the two `__cxa_guard_acquire` calls **inside this function**; other inlined title copies share the guard, so this is not a two-acquirer title-wide census. The title alone proves no nested title callback under this successful guard; it does not prove the executing provider's internal lock order. The existing provider census lists PLT `08F66530/540`, NIDs `3GPpjQdAMTw` / `9rAeANT2tyE`, in `libc.prx`, **missing in that Kyty census**. AnyPS5's local GuardSupport implementation is not authority for the running Kyty/guest-libc provider. The follow-up must join the actual provider instead of substituting it.

Diagnostic `sub_0` paths are not function-pointer dispatch: original direct E8-to-VA0 calls, gated by zero-in-file RELRO marker `A3E9C98`, which has no relocation in either original RELA table. Selected bytes, including `0820A2FD`, are retained. The normal branch remains numerical. This does not claim that arbitrary runtime patching of the marker was observed or impossible.

## 4. Snapshot: exact split and a dispatch correction

The seal begins before `0036E422`'s 730-hex-byte camera memcpy. Queue copies use the original u8 count for the112/96-byte rows and u16 for8-byte rows. They run in out-of-line branches `0036E794`, `0036E744`, `0036E717`, and rejoin **before** the three reset exchanges `0036E4AA/BA/CA`. The8-byte branch gates on ED4+17A4+1D54 nonzero, then can copy zero bytes if u16(1D54)==0; preserve that distinction. In particular `014A8520` calls at `0036E765/7B2` are **pre-reset**, despite their larger numerical addresses. They must not be moved into the post-reset classification just because they are cold blocks.

After `0036E4CA` completes, no normal-path source ingress queue-row read remains in this body. `0036E4D1` starts separate world-list/bounds work: update bank `E6B6FE8`, `D4B61A8`, phase slot+0C, world header, entity/backing bounds and output array `phase+3490`. The ingress seal can end after the last reset; **the world source-read admission cannot end there**. It must already protect the bank/list lookup and continue through growth/free, getter calls and the final output row. One shared domain can use separate operation scopes; two independent competing world locks are not required or authorized.

**Dispatch correction from original instructions (do not invert these):**

- `0036E56D` loads **entity+240**, compares with `00365050`, and branches at `0036E577 → 0036E804 → call RAX@0036E80B` for a non-default world-bounds getter.
- If +240 is default, `0036E57D` loads **entity+238**. `003651F0` is inlined; `0154EE00` is also inlined. Otherwise `0036E6B8 → 0036E843 → call RAX@0036E84A` invokes the local-bounds getter, then the stock numeric transform continues.

Both called ABIs are `(RDI=&stack_bounds32, RSI=entity)`. An initial pseudo-C-based site pairing had these reversed; the authoritative TSV and reproducer use the original load/branch pairing above.

`003651F0 → 00365190` resolves `E76F6F0`'s 568-byte rows and bounds pointer or falls back to `[entity+20]+30/+40`; `0154EE00` is that latter copy directly. `00365050` selects local bounds then applies entity transform. They have no intrinsic lock or wait; its unjoined +238 arm remains an indirect frontier unless selected-table membership is proved.

Nineteen entity table candidates are pinned in `evidence.json:tables`: 18 have constructor references in this receipt and A1C3AC0 is inherited only. Seventeen use default+240 and A284FB0/A2852C0 use distinct bodies. Their common +238 values are `003651F0`/`0154EE00`. The two non-default +240 bodies are `0820A170` (A284FB0, store `02ADC7A1`) and `08217AE0` (A2852C0, store `02C27F74`). The latter copies `[entity+E0]+390/+3A0`; the former uses E77DFA0/E77DFB8's generation/liveness and numeric bounds, with no normal call. Its `call0@0820A2FD` is the diagnostic marker branch described above, not a wait. These candidate getters introduce no selected reentry themselves. **Nineteen known tables are not proof that the dynamic ingress/list can contain only those tables**. Constructor-reference receipts label mere LEA references honestly; shared constructor arms must be followed to their final store before claiming a live receiver.

### Allocation/lock classification

- **014A8520, inside copy/reset:** arguments `(112*u8count or96*u8count,align-table-index0,align1,class0)`; index0 selects `09EA29B0[0]`, combined with align1 by LCM. Fast path is an atomic bump-cursor CAS over class0, with no callback or sleeping lock. Capacity exhaustion initializes `E639FD0` under guard `E639FF0` (`014A86A5/86E9`), calls recursive lock `00001050`, then INT41, unlock `00001000`, and retries if the trap resumes. `00001050` can spin and calls `0847E1B0` on contention; its `00E8C1F0` counting-semaphore slow path is an actual wait, not a gameplay callback. It is **not safe to call this an unconditional nonblocking allocator merely because INT41 follows**. No rendering kick can free capacity under a held seal as an invented recovery condition.
- **Semaphore provider underneath that lock:** `00E8C1F0` also acquires/releases a libc guard (`00E8C5E9/6CC`), creates semaphores via `08F675D0`, and waits via `08F675F0` at `00E8C2F8/39A`. The existing boundary census marks these libkernel semaphore imports real, unlike the libc guard imports. Therefore both the guest-libc guard and the actual libkernel wait/lock-holder order need a provider join. A semaphore being implemented is not proof its holder can progress while source admission is closed.
- **0385A1C0, after reset:** grows `phase+3490` to32*n, copies the requested existing prefix (snapshot supplies0), initializes new rows, frees old storage, writes u16 capacity+349A and new pointer. It calls TLS allocation `005D0100` and free `003A4CA0`. Those select foreign allocator vtables; free may enumerate allocator ownership under `E0EEF38`. Allocation failure with allocator policy byte+18==1 also takes `E0EDBF0` through `00001050`, invokes allocator+30, hits INT41, and can return null; the original growth body does not add a null-success check before publication. Preserve this failure behavior rather than fabricating a valid capture. The exact selected allocator+0/+30/+D0/+10 and their waits are not closed by this report. Releasing the ingress seal before this operation removes an unnecessary queue-seal→allocator inversion, but does not discharge world read/write exclusion.

## 5. Request-queue protocol: precise required cooperation, not a full ingress epoch

The usable protocol is a **closed-admission epoch with completed outer transactions**, not a recursive mutex around original bodies:

1. At shared ingress, before01EB3235/source/ref/pool reads, obtain a source-domain ingress ticket and count its outermost transaction as active. Keep original request/handle/result behavior synchronous. Nested ingress inherits the current native ticket; it must finish its own writes before the enclosing completion can retire. This is native call-scope bookkeeping, not a renderer TLS/context mirror.
2. Do not hold the protocol's bookkeeping mutex while executing original/natively recovered callbacks, guard providers, allocators, or while waiting. The native source-protection ticket remains active through those calls. A callback that transfers work must transfer a real active transaction and actual invoke/drop completion, not a copied raw pointer or future-render fence.
3. Snapshot closes admission before its first read; entrants after the close wait **before any source read/reservation** and belong to the next epoch. Wait for already admitted **completed** ingress, without holding locks its callbacks need and without waiting for any un-kicked renderer record. A count reservation or nested callback return is not outer completion.
4. Copy in original branch order/widths, then reset all three counters, then reopen next queue-epoch ingress. Publish only a shallow request-copy receipt at this step, not a referent lifetime capability. **Do not reset or advance the independent camera-max epoch here.** Keep post-reset world-bounds access in its independent source-read operation within the same domain.
5. Same-thread ingress→ingress is ticket inheritance, not reacquisition. Same-thread ingress→snapshot is **not** permitted to wait for itself, recursively copy incomplete work, return a synthetic success, or defer a synchronous original return. Production therefore requires a source proof that the selected callback graph cannot invoke snapshot during ingress, or an exact semantic callback cooperation split. The known leaves above support the exclusion for those selected types; unknown receiver/provider branches do not.

This specifies request-queue completion/order and removes the alleged generic phase/child callback recursion. It **does not certify steps2–3 deadlock-free on unjoined types or slow providers**, nor close the separate camera consumer below. In particular a closed-admission wait can cycle if an active ingress blocks on a source writer/allocator lock held by the snapshot thread. Nor can snapshot inherit an unfinished ingress as though it were a completed row. Do not implement/issue the production protocol from only this partial certificate. Whole-world source lifetime, writer locks, queued record identity and S1/S2 equivalence remain parent/sibling scope.

### Camera-max consumer: a second real ingress output and seal seam

The ingress has another publication independent of request rows: `01EB33A3` reads float bits at `A91990C`, compares them with the request's sampled+74 value, and takes `01EB384D`'s `LOCK CMPXCHG` update loop. The exact `VUCOMISS/JNE/JP` retry paths `01EB3859..3867` matter, including unordered handling; do not replace them with a guessed integer max or assume one successful reservation/row proves this global is consumed. Original initial bits are `41F00000`. Snapshot `0036E3F0` has no read/reset of this global.

The **actual consumer** is phase vslot+B8: original RELA `A1BAEB8 → 06457910`. ABI is `(RDI=phase, RSI=output viewport)`. It has no call, wait, allocation or recursive ingress. It reads `A91990C@06457944`, performs original `VMAXSS` against `09C7B794` (also bits41F00000), writes the selected camera/frustum fields into the caller's viewport (including+570/+5B0 and+720), then **plain-stores** bits41F00000 at `064579BF`. This is30.0f, not a bitwise zero reset. A concurrent ingress update between that read and reset could be erased; request-counter quiescence at phase+90 alone does not exclude it.

The callback is issued at `0196336C` inside `01963020`, using the actual phase R14 and viewport RBX. There are exactly two original decoded direct CALLs into that activation helper in the selected image: `062217FE` (owner06221690) and `0623AAA4` (owner06239980); no decoded E8/E9 direct edge to06457910 exists. This does not exclude arbitrary computed activation entries.

- `06221690` traverses `C167780` phases. It tests enabled byte+752 and excludes `vptr+B0==00011550` at `062217C4/CB` before activation. **Picker A1BAE00+B0 is exactly00011550**, so this route cannot issue its camera-max hook while that final vptr is installed. Do not count both activation callers as picker consumers.
- `06239980` traverses the same phase list. At `0623AA53..7C` it recognizes the true+58 leaf01914620, checks enabled+752, and the zero+B0 arm falls through to activation `0623AAA4`; picker satisfies the method-identity tests. Activation's phase+50 is064579D0 (returns309Ahex, nonzero), so its initial mask check does not exclude the picker. The conditional phase-list/enabled lifecycle and surrounding native scheduling still need a dominance/exclusion proof against all ingress.
- Exact callback-address references are `042AC8CE → 06221690` and `042C2E69 → 06239980` in original FDE042A38A0. The latter constructs a registration with key0692AC8F and calls0283DB90 at042C2EBB. Only those selected original spans are used; this is not a repeated walk of that large graph builder or proof of the complete configured dependency order.

Consequently one shared source domain must cooperate with **both** the request-copy/reset seam and this camera read/reset operation. The camera operation must see completed contributing ingress and preserve which later ingress contributes to the next camera observation; a queue reset must not clear its max. Do not hold its plain read/reset open to a ticketed concurrent ingress, wait on one's own unfinished ingress, defer the synchronous hook return, or infer a camera epoch from the row-count reset. Enter source protection before06457944 while retaining the surrounding original activation/viewport continuation. The leaf itself introduces no callback lock inversion; waiting for active ingress there is still conditional on the U1/U2 receiver/provider proof and the configured scheduling order. This receipt deliberately sets `request_queue_linearization_specified=true`, **`completed_ingress_linearization_specified=false` and `picker_camera_epoch_closed=false`**.

## 6. Autonomous remaining work and reproduction

The follow-up must close these **new exact** questions, without repeating the 22 callers or large scheduler builders:

- Join all actual ingress resolved entity and snapshot world-header+20 entity producers to final constructor/pool vptrs; validate those address points before enumerating +238/+240. Follow any extra getter through its terminal reads/calls. Account for the exact conditional bounds sites in section2. Merely subtracting238/240 from every relocation cell is not closure.
- Join the running `libc.prx` guard NIDs and `014A8520 → 00001050 → 0847E1B0` contention path to their actual provider/lock owner; classify whether any holder can require closed source admission. Join post-reset TLS/fallback allocator targets independently, not under the ingress seal. Preserve exhaustion/failure branches; no invented progress from a future kick.
- Close queue-owner `D03D868` publication/reset `0472C85A` against constructor alias BED1A50, including teardown and later reconstruction, before treating the phase getter constructor match as an all-lifecycle identity certificate.
- Join the selected06239980 activation registration/dependency and enabled/list lifecycle to the A91990C contributor interval and phase+90 snapshot order. The exact new camera consumer is above; this cannot be silently delegated back to request-count reset. Existing receiver/phase closure follow-up receives this additional U5 frontier, not a duplicate scheduler-census task.
- Then either certify the no-snapshot-reentry/no-cycle selected closure for the completed-ingress protocol above, or report a concrete offending chain and required callback cooperation. If unknowns remain, keep the production flags false rather than declaring the proposed protocol implemented.

Run only static extraction:

```bash
unset PYTHONPATH PYTHONHOME
py -3.12 docs/engine/native-picker-seal-callbacks/reproduce.py
```

Receipt counts and missing sources are in `evidence.json:counts/missing_sources`. The57 table rows are **address-point rows**, not57 relocations: each has its exact original slot RELA records. Binary function/span hashes are original ELF bytes; exported C hashes are raw checkout bytes; extractor/document hashes are normalized LF (canonical Git-byte form), separate scopes. All selected FDEs decoded through their actual ends in the executed receipt. The collector asserts the snapshot slot-load/branch pairing, six getter call slots, +60 slot, no intervening call inside the two successful guard windows, selected table targets, marker bytes/relocation absence and TSV widths. It does not assert arbitrary receiver membership or the full ID45 CFG exclusion.

Independent Reviewer-Claude checked the original branches/ABIs and found the null-drawable constructor exclusion, phase/queue-owner lifecycle gap and provider distinctions now joined into the authoritative README/TSV/collector. Review of the prior checkpoint is not a production synchronization certificate. No arbitrary byte-start decode, shallow-graph lease, installed hook, observed type, successful nonempty native draw or production source token is claimed.
