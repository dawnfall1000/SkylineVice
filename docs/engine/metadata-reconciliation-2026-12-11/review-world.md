# World name queues – semantic review (read-only, t_772cce38)
ELF authority for all 11 inspected files: retail 1.0 `8864ed04…679a` (README/evidence.json at pinned tips state original-ELF VAs; list-contract README: "Addresses throughout are ELF VAs"). No row text in these files claims 1.002 or Scarlett VAs; no row needs remapping. (`Verified 1.002` rows exist only in boundary-coverage/r440a, outside this scope.) Compared against `_decomp-text/ps5-retail/names.tsv` at main 47c2cad8 (268,232 names); pools/canonical DB not touched. Unique VAs: 304 / 527 rows; kinds: {'function': 266, 'table': 39, 'global': 52, 'code': 52, 'loc': 16, 'data': 19, 'func': 68, 'site': 8, 'instruction': 7} (normalize func/function, site/code/instruction on apply).

## Sources (git blob / sha256 of blob bytes / data rows)
| path | blob | sha256 | rows |
|---|---|---|---|
| native-world-resource-contract/names.tsv | `4e26724606684ffda340ca95b116c16766db3ff9` | `70ba7c99ec99e1e1…` | 122 |
| native-world-list-contract/lists-names.tsv | `0a20c805f40adaf4505a7f51a69d9f751b0eb05f` | `54e17cdb0991dcd4…` | 10 |
| native-world-list-contract/names-queue.tsv | `2fadb776dac73f1acf5a24da86e9b89ca96c1181` | `d91336d88272acc9…` | 76 |
| native-world-list-contract/proxies-names.tsv | `f0028e064de222f50aa7415ad0cd612d7661e15f` | `b39572d88082a971…` | 34 |
| native-world-list-contract/techniques-names.tsv | `18bf2fe645f0a066c49808e91e5578724163498e` | `fd1c6b9d1b7be087…` | 32 |
| native-world-lifetime-contract/names.tsv | `0ffc24d71dd972c7762b3e5d23b0a880f3d29a05` | `fe7a6e1e96985561…` | 49 |
| native-world-list-contract/constructor-names.tsv | `758fb28221d43a09e1c77fd3c8aba65ed08fe0a4` | `31f12c1c1cfcc004…` | 21 |
| native-world-capture-seal/names.tsv | `4895b676eaa43f82575158db710db1bc720f3ed5` | `dd11df1214ca0c92…` | 9 |
| native-world-capture-seal/names.tsv | `9a0d7d4b5b1ce94f8715e81e372e1094ec678321` | `41d3cd1a574a6075…` | 8 |
| native-world-source-capture-partition/names.tsv | `5d42054e1911bbc8bdf7714555e716e1ef851e0f` | `c8d1fe38e88431d7…` | 9 |
| native-world-source-splits/names.tsv | `a470c4b20dd7aa9fc4b7005e6c987d004a8cd7a2` | `ffffa897b4591199…` | 15 |
| native-world-list-contract/names-queue.tsv | `915097f87234fe4e77f41b048f4a6aa684572739` | `7d1fd442bbff6ae3…` | 84 |
| native-world-list-contract/proxies-names.tsv | `91f25a3834850960fa35f03bc9c93decf13badba` | `e00d66fc561cf24a…` | 42 |
| native-world-list-contract/continued-names.tsv | `92d5b1b43cbc867d64ce9c61a8e338ff4cf80285` | `b8c49aa608ce8334…` | 16 |

Supersession: list-contract/names-queue 915097f872 ⊃ 2fadb776da (adds 8 rows, no changes); proxies-names 91f25a3834 ⊃ f0028e064d (same +8). Prefer the newer blobs; lists-names/techniques-names are subsets of names-queue (no conflicts). capture-seal 9a0d7d4b5b (t_554cc21e) supersedes 4895b676ea: drops 06457910 (keep existing ColorPickerRenderPhase_EvaluateCameraHook; no loss), corrects 09ED2950 (record field "mode" instead of "opaque-unused-qword8") and 064FE6AF comment (virtual+48 at 661/66A; old text had "direct66A or indirect82E"). Use new blob only. Note: explicit-name-proposals.tsv contains no capture-seal / source-splits / source-capture-partition rows (and uses only the newer list-contract blobs) – those must be taken from the pinned blobs.

## Conflicts at the same VA (decision)
| VA | candidates | decision |
|---|---|---|
| 064C2BF0 | lifetime `BeginWorldListPublication` vs capture-seal `DispatchWorldPhaseSourceFill` | Prefer capture-seal (later, README: 12 jump-table filler arms + raw3C; "not universal filler ownership"). Lifetime name is narrower-sounding ("List Publication") but the same README treats it as the early source boundary. Comment-only alias; do NOT rename. |
| 064C2D20 | lifetime `FillType35WorldLists` vs capture-seal `FillType35WorldSourceLists` | Prefer capture-seal (reads source `[slot+10]`/proxy before publishing rows). Comment alias only. |
| 03F66D10 | lifetime `PostRenderDrainCpuAndRetire` vs list-contract/continued `ResetFrameCountersAndUpdatePtfxIfNeeded` | Prefer continued (installed vptr 0A3B7F98+50 RELA 0A3B7FE8; "NOT RET"). Lifetime README §6 says post-drain +50 does counters + conditional 03F66DD0; lifetime name over-claims retirement ("full lifetime side-path pending"). Use continued as comment; drop `Retire` wording. |
| 032E6050 | lifetime `RebindProxyDependencyHandle` vs source-splits `RebindProxySourceHandle` | Prefer source-splits (newer t_e2274ffd; it is the +E4 exchange with LOCK INC +AA, handle record). Alias only; both say "proposed, not recovered symbol". |
| 05C707C0 | lifetime `BuildCompositeSourceRecordArrays` vs source-splits `BuildSourceEffectAndMaterialResources` | Prefer source-splits (builds three effect records + five materials; arrays part only for entity+30==3). Lifetime name describes one branch only → unsafe as the primary label. |
| 06733030 | resource/constructor `FindOrCreateWorldType30Extension` vs names-queue/proxies `CreateProxyResourceIdentityExtension` | Prefer `…WorldType30Extension` family (constructor-names wt/t_b41a619e is the correction: receiver 0A1C60E0 "not proxy's vptr"; the "Proxy…" names' own comment says "No proxy slot6 identity implied"). "Proxy" labels are wrong-domain. |
| 06738BD0 | `AssignWorldType30ExtensionKey` vs `PublishProxyResourceExtensionIdentity` | Same: prefer Type30 name; "Proxy…Identity" mislabels a pure qword copy. Note constructor says "no implicit retain" – avoid 'Publish'. |
| 0673A640 | resource `GetWorldRegistryExtensionType30` vs constructor `GetWorldType30ExtensionId` vs `GetProxyResourceExtensionTypeId` | Prefer resource-contract (consistent with the 43-getter naming scheme GetWorldRegistryExtensionTypeNN); drop Proxy variant. |
| 0A1C60E0 | resource `WorldRegistryExtensionType30Vtable` vs `WorldType30ExtensionVtable` | Prefer resource-contract (scheme-consistent). Address-point (constructor store @067330F2), not table base: comment must say so. |
| 0C1501D4 | `WorldRegistryExtensionType30Id` vs `WorldType30ExtensionTypeId` | Prefer resource-contract; value 0x30 (u32), not pointer. |
| 0CC65B20/38/40/58 | resource `WorldBillboardCurveImage*` vs continued `BillboardImage*` | Prefer continued comments (later "review correction"): 0CC65B40 explicitly "do not alias sibling CC65B50"; 0CC65B38 count vs sibling CC65B30; resource rows are tagged "static evidence; queue only". Names equivalent; keep resource names but use continued text; 0CC65B20 closure pending. 0CC65B38/40 are fields of a group table (0x190-byte groups, 0x18 entries), kinds `global` in resource → label as table fields, not independent arrays. |

## Rows whose proposed name differs from an existing meaningful export name (preserve existing; alias in comment only)
000AF2A0 `EmitRetailComputeDispatchStateFlush_AF2A0` vs `RunFilteredProxyDrawList` (UNSAFE: existing name concerns DCB/ACB emit, and its comment says compute dispatch flush; proposed role is proxy-list traversal at pseudoc :680-855 – plausibly an inlined body; keep export name, comment only); 00C88D30 `ReleaseRecordDescriptorWordByPool_Candidate` vs `DeleteShaderGroupInstanceIncludingResourceRows` (candidate-name; export comment says 00C890C3 pool test; source-splits says it is the tag2/borrowed-vs-owned tail of delete – partly compatible, comment only); 011F9F10 `RunVisibilityComputePhaseA_Job` vs `RunWorldDeferredJob67` (phase id 67 per r340; fine as alias); 011FC350/011FD3C0/01200FF0 `RunVisibilityComputePhaseJob_71/_69/_70` vs `RunWorldListJob71/69/70` (phase ids 71/69/70 consistent; alias only); 011FE0F0 `BeginRetailVisibilityPhaseTwo` vs `BeginLaneVisibilityPhaseTwo`; 011FEB10 `PrepareRenderPhaseComputeInputs` vs `PrepareCpuLightSamplerRows` (existing is generic, proposed is evidence-backed – candidate for upgrade only if the writer accepts rename; default alias); 044960C0 `ReturnZeroForRetailAuxiliaryVirtual` vs `RetailInt41VirtualTrap` (bytes `CD 41 C3`; existing export name misleading but queue says preserve as historical alias – the comment must warn "never invoke stock/CPU-safe"; preferred label arguably the trap name, writer decision); 06454820 `BillboardDepthRenderPhase_Slot24` vs `AppendAlternateWorldPhaseRecords` (alias OK; lifetime README: zero arm of B3F4EB0 still falls through to 01917610 – do not describe as alternative).

## Table-vs-reader / misuse risks
- 43 resource getters `GetWorldRegistryExtensionTypeNN` (functions at 00172700…0673A640) are ABSENT from export (no existing name) – safe new names, but function-start must be verified; they are leaf `mov eax,[global];ret`. Their receivers 0A1C…Vtable are address points (+10 slot → getter), not vtable bases.
- 04090E10, 04091160, 064D9620, 064D9830, 064D9EB0, 064E8860 (billboard curve image functions) are absent from export and tagged "queue only"; 11 rows total. Lower confidence; 04091160 says source spans exceed initialized footprint (evidence contradiction pending).
- 06354370/0636E880/063A7970 (`ProxyDraw…` rows) comment says "candidate" – apply as comment, not rename.
- 064FE6AF, 07D0F150 (`Candidate` seams/instructions): comment-only, no function names. 0627AC30 `RunDeferredWorldGraphDependent` Candidate.
- 00328CD7 (`PublishSelectedLaneDrawableLod`, partition) is an instruction site within 00328B00; apply as inline/repeatable comment only; "no installer window authorized".
- 09ED2950 AlternateWorldQueueSourceSelectors is a data table; use 9a0d7d4b5b text.
- All lifetime/names.tsv rows are "Static role/alias … not certified" and capture-seal/partition/source-splits are "proposed role alias, not recovered symbol" – none overrides an existing meaningful name; zero export-name collisions with proposed names (checked all 527 rows), zero duplicate names across different VAs.
- 274 of 304 VAs have no export name (new); 53 rows equal existing names; 25 rows differ (listed above).
