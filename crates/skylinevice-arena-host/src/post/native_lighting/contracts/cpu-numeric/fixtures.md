# Source-backed regression vectors (author; integrator executes)

Nothing in this card executes original code, the native numerical recipe, a
unit test or GPU/title. The following expected values follow directly from the
listed source stores/predicates. They are **partial-field assertions**, not a
fabricated512-byte capture. The CPU implementation worker must author the actual
fixtures, and the parent executes them after integration.

## Numeric and SIMD vectors

| Case | Controlled input | Source-backed expectation |
|---|---|---|
| Q bounds | Each independent scalar source: -1,-0,+0,0.5,1,2,qNaN | Unshifted N1 scalar0,0,0,128,255,255,0 respectively; Q implementation uses FMA255*x+0.5, CVTT i32 and low8. Repeat for both presence states of each resource; numerical bytes identical |
| Alternate +30 store | Make XMM0 at C91104 ordered>1 through nonzero source fade/multiplier; give L324=0.5 | Both C91135 and C928E5 output **0x00000080** at+30. A+20 previous slot stays packed in+34; CF from C928E1 controls flags128bit30 colour path, unchanged by N1 store adaptation |
| Signed zeros | L plane firstfour all +0/-0; flags128bit4 toggled | Count0. Sentinel block is stored, including every zero sign and all last16 source bytes; inactive later blocks are initial +0. Never collapse -0 bit patterns |
| First plane sentinel tail | Plane0 firstfour0, lastfour {1,2,3,4}; plane1 nonzero | Output+90 contains first32 source bytes (or signXOR equivalent); +B0..18F remainszero; byte3F=0. Stopping before storing sentinel is wrong |
| Full eight-plane prefix | Every plane's firstfour {1,0,0,0}, distinct lastfour | Byte3F=8; all256 plane bytes match source/signXOR; no capacity or resource-presence shortcut |
| Prefix stop | Plane0..2 firstfour nonzero; plane3 firstfour0; plane4..7nonzero | Count3; planes0..3 stored; planes4..7 stayzero |
| NaN sentinel | Firstfour {qNaN,0,0,0}, or NaN in each firstfour lane | Active, because CMPNEQ/unordered branch is taken. Do not use ordered Rust `>` as nonzero check |
| No source planes | flags124bit18clear; flags128bit4clear/set | Count0. Plane0 stores +0 bits when clear, -0 bits when signXOR selected; suffix+0. Source bytesD0..1CF are not read |
| Axes | L20/24/28={1,2,4}, L30/34/38={0.5,-1,0} | +14=0x40003C00; +20=0xBC003800; +24 low16=0; +18 low16=0x4400, independent high flags/type. F16 exact representable values, no rounding oracle assumption |
| Previous slot | A20=-1,0,383 | +34 bits16..24 =0x01FF0000,0,0x017F0000. Do not treat it as descriptor word |
| Current slot | A04=-1,0,383 | +54 low9 =511,0,383; higher independent scalar/half fields preserved |
| Kind mode | kind1/2/4/32, all other flags controlled | +18 typeword high2bits=0/1/2/3 respectively; repeat both shape-extent predicate arms and NaN comparisons |
| Dimensions | source dims1/1 vs16/64, mode1/0/2 | +10 modebits18..21=(mode+15)&15; dimension-dependent74/78 and inverse/matrix path follow actual CVTDQ2PS signed conversion and JA smaller-dimension selection, not width/height interchanged |
| Frame half | L3BC=0x1234,L3BE=0xABCD, args2F=0/1 | +68 high16 exactly0x1234/0xABCD; +6C bits25.. reflect actual index, no loading0 substitution |
| Optional tail off | L3C2bit2clear | +1C0..1FF allzero regardless source volume/aux inputs |
| Optional tail on | L3C2bit2set; args24=-1,0,383 | +1FC=1,2,385 (wrapping u32+2), independently of other tail coordinates |
| Direct radius | args30=1 vs0, nontrivial timecycle radius inputs | args30==1 bypasses initial scaling only; it does not skip plane, colour, resource or other numeric packing |
| Timecycle sign | L78=-1,+1,-0,+0,qNaN; distinct row values | Negative nonzero selects row1; +1,±0,qNaN selectrow0, using ordered(-x)>x |
| Thread bank | cpu flags0,2,4,6,0x20 | Numeric banks main,worker,worker,worker,main; **resource2** scheduler bank uses0x26 so0x20 choosesother field even though numerical bank staysmain |
| FP controls | Each admitted MXCSR rounding/DAZ/FTZ mode | Routine preserves controls, instruction effects match reference; no fastmath or pre-canonicalization. RTZ F16C remains immediate3 regardless ordinary rounding mode |

## Typed resource2 selection vectors

* Gates independently: BE77800bit0off, scene absent, base unpublished ->None.
  A published override does not bypass missing base.
* Base published; profilesoff ->Base even for flags80/100.
* C167119nonzero or C16711Alowbit1; flags100->Profile100(slot1),80->Profile80(slot2),
  0 or180->Base. Test other C16711A bits withoutbit0: profile remainsoff.
* Enabled rows with same key in positions0/4/7 ->LightOverride7 (last wins),
  even after a profile1/2 choice. Mismatchingkey or selected-bank-active0 doesn't
  override. Alternate scheduler fields must have different buffer values.
* Missing selected native owner ->error; neverNone/base fallback. Resolve one
  scene publication then retained slot; do not combine retiredscene with newslot.
* Actual BE779F8 factory variant ->AccelerationPointer16 with retained native
  AS/backing/build completion. A T32 sampled test supplies a separately proved
  sampled-view publication, not a16-byte pointer cast to image.
* Legacy arithmetic diagnostic boundary case uses inclusive T32upper bound;
  native transport has no legacy ordinal and must not allocate a spare image
  just because inclusive stock comparison admitted a boundary address.

## Full-byte differential fixture authoring

1. Pin `extraction.json` range hash and runtime source-input schema. Fixtures
   store actual `light[976]`, `NumericArgs[52]`, `NumericEnvironment[240]`, MXCSR
   controls and selected semantic resource identities, **never console heap
   addresses**. Add case tags for every original Jcc branch in numeric_recipe.S.
2. The safe numerical oracle is this new native-only reference, not a relocated
   original C90510 called with fake descriptor arguments. Link/reference it from
   an isolated CPU fixture process. Parent executes it only after implementation
   admission; no title, GPU or descriptors are needed.
3. For each kind1/2/4/32 cover both initial A30 arms, flags200/40000/400000,
   ordinary/classified-source masks, both shape tests, all eight sentinel stops,
   all scalarclamps, both +30store arms, profile correction, framehalf0/1 and
   optional-tail on/off. Include NaNs/±0/±Inf/subnormals/65504half boundaries.
4. Compare **all512bytes**, including default padding/sentinel tails. Compare
   resource identities/retained domains separately; equal numeric bytes never
   prove two different native resources equivalent. Verify args0C/10 changes
   cannot affect output (recipe contains no reads) and no copied indices appear.
5. If production uses the same native kernel, combine direct field vectors above
   with an independent intrinsic translation/differential subset of each output
   formula; comparing a function to itself isn't an independent numerical oracle.
   Static byte/CFG/ABI audits prove source translation, not executed parity.
6. Existing whole-sort original-helper oracle/permutation/max-fold fixtures remain
   parent-run and unchanged; don't substitute stable sort/total_cmp for fixture
   expectations. Verify failed resource/numeric preparation leaves history and
   uploads uncommitted; duplicate-key maps keep original last-win visitation.

## Author/compile commands; do not execute tests on this worker

From the private worktree, `P=crates/skylinevice-arena-host/src/post/native_lighting/contracts/cpu-numeric`:

```bash
python "$P/extract.py"
python "$P/inventory.py"
python "$P/make_recipe.py"
clang -c -mavx2 -mfma -mf16c -mbmi -mbmi2 "$P/numeric_recipe.S" -o "$P/numeric_recipe.obj"
rustc --edition 2024 -D warnings --crate-type lib --crate-name lighting_numeric_contract "$P/api.rs" -o "$P/numeric_contract.rlib"
python "$P/audit.py"
# CPU worker after integrating, compile only; parent executes the resulting fixture.
rustc --edition 2024 -D warnings --test --crate-name lighting_cpu \
  crates/skylinevice-arena-host/src/post/native_lighting/cpu_compile.rs \
  -o <private-output>/lighting_cpu_tests.exe
```

Full-host compiler verification remains
`CARGO_TARGET_DIR=<private-approved-cache> cargo check -p skylinevice-arena-host --lib --tests`
after the integrator registers the expanded modules. Never use wk-r57, launch a
window fixture or execute those tests from the implementation worker.
