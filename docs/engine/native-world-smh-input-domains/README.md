# Mounted mode-7 input domains: placement is not validation

## Authority and result

Read-only prerequisite `t_4f57f9c8` INTO `t_fd631219` (then `t_e2274ffd`). Evidence base **c513dead5ad5571f053de9349394cbf8a81a6e4d**, merged exactly into this private worktree. Runtime references remain **ad41f54 / 0eacbdde / 7cefa165**; this report changes no runtime or renderer boundary. Original ELF SHA-256 **8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a**. Hexadecimal addresses and field offsets; decimal element counts unless prefixed. `evidence.json` contains complete original FDE bytes, complete linear instruction decodes, direct and indirect edges, exact relocation cells and canonical-LF document seals. These are static observations, not execution evidence or installer windows.

**Result: the constructor-matched W+D4 domain closes; universal mounted-data safety and null-comparison exclusion do not.** The actual class-2 loader preserves authored counts and only relocates pointer starts. The actual metadata ingest copies arbitrary property payloads. Neither supplies the missing extent/termination proof. This report supplies explicit safety obligations and malformed-input witnesses instead of claiming all retail data satisfies them. Native admission remains closed until actual source owners issue those receipts. No numerical SIMD implementation, live generation, CPU exclusion or native GPU content readiness is manufactured here.

Companion authority: `native-world-smh-source-recipe/{README.md,contracts.tsv,evidence.json,reproduce.py}`. The source-recipe byte/SIMD semantics are unchanged. In particular P is a **1D0-stride packer row**, D is the class-2 SecMotion definition, A is P+1B0's optional secondary state, and the class-3 **218-byte I** is another object.

## 1. Actual mounted definition → instance → consumer

`02620440` installs SecMotion store vptr `0A2B8388` at `0E63EEA8`; relocation cell `0A2B83A8` (+20) is **08BB9AB0**. The store registration path is `038D8AA0`. `08BB9AB0` obtains the descriptor's root, tests byte D+1A at **08BB9B22**, and class 2 reaches **08BB9D68**; **08BB9D95** installs `0A3B7C80`.

Placement calls `02D291B0(D+28, descriptor)` at **08BB9D98**, and separately on **D+2C8** at **08BB9DA7**. The helper relocates index roots at inline +148/+158/+168/+178 (D+170/+180/+190/+1A0, and D+410/+420/+430/+440 for the second inline block), and the plane root inline+260 (D+288). `08BBA11F` relocates **D+580**, the pointer paired with **u32 D+57C remap count**; do not call +57C the pointer. `08BBA131 → 02D29BD0(D+588, descriptor)` places the secondary inline block. Explicit outer stores **08BBAB31 / 08BBAB4F / 08BBAB13** place D+6D0 / D+6E0 / D+748.

For a nonnull serialized pointer the fixup searches resource chunks for `start <= pointer < start+chunk_size`, then adds `mapped_base-serialized_base`. A miss issues INT41 and, if resumed, uses zero delta. A null pointer bypasses relocation. The pointer's **starting byte**, not `pointer+consumer_span`, is checked. No index scan, n/m reconciliation, K/L multiple check, or end-span validation occurs in those placement paths. `01CB15A0` and `01CB0EB0` separately corroborate count/backing pairs through destruction; their zeroing is not initial mounted-data validation. n=D+30, m=D+590, K=D+284 and L=D+744 survive as serialized values.

A concrete mounted lookup consumer is `011BF330`: E63EF30/38 key lookup and E63EF20 chain select the mounted slot under E63EEE0; **011BF474 → 0423A150(W,D,...)** attaches that D. The class-2 row association is copied into the per-kind P array: **08BA32A1 stores [P]=D**, **08BA32DB stores P+80=C**, in actual containing FDE **08B9CE30..08BA4C82**. The latter is missing from the bulk pseudo-C dump (size limit), so this report retains its original full FDE decode rather than pretending to have read a C file. **08B48B70 → 0899F500(P,&request)** is the consumer already pinned by the source-recipe checkpoint.

### Secondary byte-stream producer (additional resolved join)

Fresh P setup clears A at **08BA3761**, tests nonzero u16 D+590 at **08BA377C**, then constructs optional F0-byte A. This is only an allocation gate, not a byte-count equality invariant.

Actual later refresh **0899F31A..F32E** calls **0899B6A0(A,D+588,D+730,...)**. The callee selects C's table entry via A+0A, requires **class 10** (vptr[-14] dword A), and nonnull selected object+28 and +48; otherwise it returns without refreshing these fields. On the active path it reads the count at `(D+588)+134 = D+6BC`, ensures/grows A's byte backing, and stores **A+DC=count** at **0899B863** or **0899BF6F**. A+E0 is the corresponding backing; A+D8 is capacity. Thus the active producer's count is **D+6BC, not m=D+590**. Skipped refresh retains the previous value. The later packer copies exactly A+DC at **089A0346/0359**. Neither its active refresh nor P construction proves `A+DC <= round8(m)`; native admission must use the actual retained A publication and byte extent.

## 2. Destination-domain receipt, with units kept separate

For request `Q`, let:

```
an = (n+7) & 0xFFF8
am = (m+7) & 0xFFF8
U = an + am
H = ((((U+15)>>4)+1) & ~1)
C_units = U + H             # R+80, not Q+8
Rp = 8*floor(K/72)
Rs = A ? 8*floor(L/56) : 0
O = u32 Q+C                # normally R+20 = U
B = actual owned destination byte length
b = A ? u32 A+DC : 0
```

Q+8 carries the actual range's **end-begin** in units: **08B48B3E/48** subtract and store it. Q+C receives **U** at **08B48B4F**; do not confuse these fields. The packer never tests Q+8. C_units is the allocator's requested size, which must be joined to the actual returned interval. The recipe must join actual R lane/full handle, selected range begin/end, owned backing length and actual Q+0; a request scalar alone authorizes no memory.

A layout-preserving native receipt requires **O=U**, checked wide arithmetic, `B >= 16*C_units`, and:

1. `Rp+Rs <= U` (packed 16-byte rows stay in their prefix, not merely somewhere in B).
2. `16*O+n <= B` and, with A, `16*O+an+b <= B`.
3. For nonoverlapping byte streams when A and b are nonzero: `n <= an`. A conservative normal-layout receipt rejects n or m in **FFF9..FFFF**, rather than silently widening the mask to 10000. Rejecting wrapped m is conservative even on paths with no secondary work; do not mislabel it a source-proved exclusion.
4. Exact source extents for n primary bytes and b secondary bytes, with preserved original source selection/recompute branch. Padding is not initialized by either memcpy.

The integer collector enumerates every u16 n: **exactly FFF9..FFFF** satisfy `an<n`. It also enumerates every possible U (multiples of 8 through 131056): **16H>=U** always. Consequently a sufficient suffix proof is `n<=an`, `b<=am`; it is **not** necessary to assert `b=m`. This sufficient condition gives both `n<=16H` and `an+b<=16H`. A tighter receipt may accept b>am if actual suffix endpoints and nonoverlap are proved; never reject valid data solely because an invented equality fails.

Constructed counterexamples, **not observed assets**:

- n=m=0, K=72, A absent: U=H=0 but Rp=8, i.e. 128 packed bytes with zero planned range. Placement does not inspect this count relation.
- n=FFF9, m=K=L=0: U=H=0 but primary memcpy requests 65529 bytes. The field width admits this bit pattern; actual mounted reachability is unverified.
- n=m=1, K=72, L=56, A present, b=1000: U=16, H=2, B=288; secondary end is 1264. Nothing in the loader or the packer compares b to m.
- A valid-class V with V+28=0 and J+1C=1 reaches a 16-byte load from zero at **0899F68F**, before any distance abort can protect it.
- One selected metadata root property with 33 dwords exceeds the 32-dword scratch; a root whose next key resolves back to itself repeats indefinitely (zero-length property still permits a cycle). These are semantic malformed-input witnesses, not universal claims about stock assets.

A pre-admission refusal must be named by the violated obligation (`mode7-destination-prefix`, `mode7-byte-span`, `mode7-wrapped-count`, `mode7-comparison-span`, `metadata-chain-cycle`, `metadata-scratch-span`, etc.). No clamping, truncation, dedupe, forced success or descriptor-shaped padding is authorized. This is a proposed native-boundary admission contract, **not an installed runtime check**. Preserve already committed CPU work outside that boundary. Original distance failure precedes all copies; later nonfinite failure preserves earlier copies, groups and side-plane writes. Input refusal is not permission to pretend either original outcome occurred.

## 3. Source planes, tables, indices and initialized ranges

A mounted publication receipt must identify archive/member/root, class, exact post-placement object identity and source backing extents. A chunk containing a pointer start proves none of the following. All byte additions/multiplications use checked wide arithmetic before conversion to host addresses. A numerical translation must consume retained bytes/owned spans, not make raw reads first and validate afterward.

| Source | Required domain before numerical execution |
|---|---|
| Ordinary C/T/J/V tuple | C covers +2F8/+108/+150/+230; T owner and +8 table live; table8 rows cover both u16 selectors P+8A and P+152; selected u16 J/V indices fit their independent pointer arrays; selected J covers +1C/+30; actual C+150 backing covers the J+30 offset plus every base read |
| Comparison stream | For c=u32 J+1C >0, V must exist, pass the **actual class9 check**, and V+28 must be nonnull. Original offset is **u32(64*i)&FFFFFFC0**; exact maximum required comparison span is **64*min(c-1,03FFFFFF)+16**, not unbounded linear64*i. Base distance span is 16*c. A conservative no-wrap receipt may require c<=04000000. With c=0 there is no comparison load; this does not exempt later base gathers |
| Prebuilt branch | P+1C0 bit1, P+74!=0 and P+78!=0 choose it. Prove P+78 base reads and secondary region starting at 16*n from the original selected indices; P+74 is only an admission gate, not proof it equals n or covers every read |
| Primary planes | K is a float-element count. Conservative initialized D+288 span **4*K**; plane stride floor(K/9); Rp=8 floor(K/72) <= floor(K/9). For nine planes this covers vector reads through row Rp-1, including eight-lane tails, provided the actual backing really has K initialized floats |
| Secondary planes | With A and L>=56, conservative initialized D+748 span **4*L**, seven planes stride floor(L/7), Rs<=floor(L/7). Do not execute this branch against absent/short backing |
| Primary/secondary index arrays | Four primary u16 arrays D+170/180/190/1A0 each cover all Rp elements; two secondary arrays D+6D0/6E0 cover Rs. Independently validate **every selected index** against the corresponding base or delta initialized row extent. No relation follows merely from matching serialized array counts |
| Recompute index arrays | D+410/420/430/440 extents derive from the selected P+C8 row's actual count and component/stride calculation, not Rp. Enumerate the original eight-wide loop's accesses (including padded lanes) before execution; source-recipe exact instructions remain authority |
| Remap | D+57C count and D+580 stride20 rows must fit owned initialized bytes. Validate all three u32 indices at +10/+14/+18 against the selected temporary position/normal domains; a count-only check is insufficient |
| P C0 parameter rows | Every non-FF selector C8..CD must fit P+BC and P+C0's stride28 extent; selected data at +8 must cover actual component/stride and gather reads. FF is the original null arm, not a made-up replacement input |
| Delta / anchors / writeback | Retain separate P+E8 primary and A+40 secondary publications. Validate all actual 16-byte gather spans and clamped anchors; if work executes, n/m=0 cannot justify `count-1` as an in-bounds index. Validate A+0A table selection, A+18 stride20 rows, and A+20..22 writeback selectors independently. A pointer-vector copy proves no source lifetime |

These are conservative **required receipt fields and exact local span obligations**, not a claim that the full original SIMD recipe has been translated or that all branch-local access enumeration is finished. In particular this directory does not replace the parent numerical work or its ownership proof. It pins the count/plane/index producers and distinguishes missing authored byte extents from source-code branch facts.

### Null comparison exclusion: what the producer actually does

The fresh P producer writes C and clears P+88/+150; later selector publications and C's selected class objects are mutable inputs. The packer independently samples J from P+8A and V from P+152. Its cold tails **089A276A..2776** turn a null/other-class V into comparison=0, then rejoin the ordinary path at **0899F64D**. The J+1C test occurs **after** this and is the only loop-count gate. There is no `comparison!=0` test before **0899F68F**.

The related byte refresh `08997F90` does require both selected class9 object+28 and +48 before updating its byte buffer. That helper can simply skip; its success is neither a fresh tuple publication nor an invariant coupling P's two selectors. Secondary refresh uses class10 and A+0A, not this class9 V. Thus neither helper is a null-comparison exclusion proof. The actual mounted member contents, final selector writers and live coherent tuple ownership are **unverified**. Native admission may refuse a missing comparison span when c>0; it may not fabricate a zero stream or claim that all stock inputs exclude it.

## 4. Metadata ingestion and collection

`0411D7C0` initializes E55FB00 to inline bank storage E55FB08; `05C4FE30` resets the bank family. `05C330F0` derives B+184 from `u8 input[8] >> 4` at **05C338C5**, a **0..15** value on this path. This is not a proof of allocated bank count for arbitrary B.

`05C45A90` inserts input stride58 roots into the selected stride30 bank at **05C46214 → 021991F0 → 005D0760**. Independent ingestion includes **02F14190 → 02F14630**, whose **02F14663** calls the same insertion helper; direct calls also exist at **08B07E3A / 08B07F00**. `005D0760` copies key+nextkey together, deep-copies root properties and children, and **02073F10 → 02074190** copies child property rows and their dword payloads. The copies preserve incoming sequence and counts; they do not cap property payloads at32, reject self/long chains, or dedupe. The `065AFE20` merge path does sort root properties; that does not prove every independent ingress sorts every child.

`0042DEB0` checks bank+28 byte1 and exact-key lookup. Collector lower_bound assumes unsigned-sorted stride18 property rows. The first exact property **2C9C1F84** contributes its **u32 +C** dword count and +10 pointer. Root property-array count is u16 root+38 at pointer+30; child property-array count is u16 child+B0 at pointer+A8. Do not confuse those array counts with the payload count.

**05C640C5..DD** reserves exactly **80 hex bytes =128 bytes =32 dwords**. Root copy **05C64D0E** appends first; only if root nextkey+4 is nonzero does it visit every matching B8 child and then requery the next key. Child copy **05C64DD4** appends too. Count is cumulative over all source rows, repeated keys and matching children; there is no per-row scratch reset. No dedupe, length cap, cycle guard or destination check exists.

A native semantic receipt must validate the exact selected bank root and extent, all source-row keys and child comparison fields, each property array's initialized extent and ordering, every selected payload's `4*count` extent, and a **terminating chain for every walk**. Use visited keys/identities only to detect/refuse cycles, never to silently suppress repeated payloads. Preserve root-before-children and duplicate visitation; sum with checked arithmetic before each append and require cumulative count<=32 to reproduce the original scratch domain. At33 refuse before copying into scratch. A dynamically sized native implementation could define a broader safe semantic domain, but it must explicitly prove compatibility and preserve order; this report does not quietly broaden the original recipe. No mounted validation establishing these facts was verified.

## 5. Constructor-matched owner selector closure

`01903810` writes vptr **0A2B54F8** at **019038F4**, samples the owner's source type at **01903AE6**, and sets W+D4 at **01903CD3/CF6**: type4→1, type2→2, otherwise0. It ends in **019049D0**, which publishes W into the catalogue used by the source rebuild. `0423A2FC/317` later loads the full unsigned dword and indexes **09EA5F6C** without a bound check. The three reached dwords are **3DCCCCCD / 3E4CCCCD / 3E4CCCCD**, binary32 0.1/0.2/0.2.

This establishes a three-value domain for that **constructor-matched owner publication**, not for arbitrary W, 218-byte I, or 1D0 P. A native constructor can carry this semantic selector explicitly with that provenance. If an unknown receiver lacks it, refuse `mode7-owner-selector`; do not index an alleged eight-element table inferred from neighboring bytes. No universal writer-exhaustion claim is made for unrelated owner classes or foreign stores.

## Gate and reproduction

The original worktree supplied this note but not its `reproduce.py` script. The following describes the intended extraction, not a reproducible check on the consolidated tree.

This is a read-only source evidence extraction and integer-domain calculation, **not a test/build/boot**. It checks ELF identity, FDE boundaries, complete instruction decoding, concrete relocation targets, scalar constants, exact call sites and constructed witness arithmetic. It writes only the five permitted files in this directory (the JSON evidence output). Pseudo-C hashes are recorded separately and missing files stay explicit. Names are a queue, not canonical IDA edits.

Closed: loader/instance/consumer chains; exact mask-wrap domain and suffix sizing; separate secondary byte-count producer; metadata scratch/ingest failure mechanisms; constructor-matched owner selector domain. Open: actual authored mounted members and extents/index values, full final selector-writer/liveness closure, generic null-comparison exclusion and source/native lifetime receipts. No runtime, GPU/window, build, test, source-runtime change, IDA write or final renderer closure is claimed.
