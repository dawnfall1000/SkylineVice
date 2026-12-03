"""Wave 4 retail ELF annotations. Use idat -A -S"...py probe|apply|verify DB RECEIPT".

Wave 3 protocol: pin both inputs, plan on a private copy, append evidence without
renaming existing analyst symbols or splitting items, save once, verify in a
separate DBFL_KILL session. Probe writes the byte-pin plan (wave4-plan.json beside
this session's receipts); apply and verify independently rederive and compare it.
"""
from collections import defaultdict
import csv
import hashlib
import json
import mmap
from pathlib import Path
import struct

ROOT = Path(__file__).resolve().parents[2]
CANON = ROOT / '_decomp/ps5-retail/retail.i64'
ELF = CANON.with_name('eboot.elf')
PRIVATE = Path('C:/Users/n1ght/AppData/Local/hermes/cache/scratch/ida-ro/wave4/retail.i64').resolve()
DB_PIN = '8e48223dd770f42294a08075cf9e950a513b83983cbba7b563974b396bdcdd9c'
ELF_PIN = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
ROWS = {}
OMISSIONS = {}


def rows(source, lines):
    for line in lines.strip().splitlines():
        token, role, note = line.split(' ', 2)
        ea, kind, *extra = token.split(':')
        ea = int(ea, 16)
        if ea in ROWS:
            raise ValueError(f'duplicate candidate {ea:x}')
        ROWS[ea] = [kind, role, f'{note} [{source}]', *extra]


rows('r13-1a; r14-1a corrects aux variations', '''
0252F350:c BuildRetailPostDrainWeatheringRecipe Static row-180 recipe producer; 128 bank passes and aux graphics variations 1/2 only. r13 null-object AVs were post-skip fallout, unlike the r14 registry replay.
0252F389:c DeclarePostDrainWeatheringEffect Static CALL to 03948FC0; stock pointer store at 0252F38E. r14 registry replay returned a nonnull object after range admission falsely required graphics aux variation 0 (compute).
0252F803:c InitPostDrainWeatheringVertexBuffer r13 seq 1 stopped at the native guard on this cut. Stock 02C1F370 seeds 11 x 16 bytes from an unwritten live stack span; no defined first contents.
0252F993:c ReadWeatheringPassRecipeTables Static 128+2 graphics recipe expansion; two bank bands i/i+64 and aux variations 1/2. Neither r13 fallout nor the offline gate proves a clean traversal.
03160A1F:c UpdateWeatheringVertexBufferFull Static call to 026A900 copies a full 0xB0 type-1 source from frame stack; first defined seed identified.
0633A1FE:c DestroyWeatheringVertexBuffer Static call to 0330C590; stock destructor tolerates null console +0x18.
0633A1F0:c ShutdownWeatheringBufferAndTargets Inferred role: stock weathering shell teardown and reset; native release precedes stock destructor in proposed owner.
0633D990:c BindWeatheringVariantRenderConfig Inferred shared recorder/bind producer; reads effect at 0633D99A before recipe bank at 0633D9AE. GPU recording not demonstrated.
0B3F4EB8:d:ptr g_postDrainWeatheringEffect Static effect pointer (writer 0252F38E); readers use retail stage/pass rows. r13 rax=0 after guard skip; r14 replay did serve a CPU effect.
0B3F4F20:d g_postDrainWeatheringVertexShell Static row-180 vertex shell used by 0252F803, 03160A1F and teardown; not a native buffer pointer.
0B3F4F32:d:u16 g_postDrainWeatheringLegacyVertexId Static shell+0x12 legacy ID; zero bypasses stock bind/cache paths, not evidence of native recording.
0B3F4FA0:d g_postDrainWeatheringRecipeBank Static 128 pointer slots in bands i/i+64; selector at 0B3F4EC1; no clean r13 loop witness.
0B3F4EC0:d:u8 g_weatheringSelector0 Static selector byte from stock technique scan.
0B3F4EC1:d:u8 g_weatheringSelector1 Static selector byte for 128-pass bank.
0B3F54B8:d:u8 g_weatheringSelector2 Static selector byte from second stock technique scan.
0B3F54B9:d:u8 g_weatheringSelector3 Static selector byte from second stock technique scan.
019174A0:c RunRetailBillboardFrameJobCandidate Inferred billboard frame job root; not an observed weathering reader execution.
01917530:c RunRetailBillboardCompanionFrameJobCandidate Inferred billboard companion frame root; no observed execution.
0191884B:c CallBillboardWeatheringFrameProducer Static frame-job edge to 0315CB70; not a witnessed reader.
019122F0:c RunRetailWeatheringRecorderFamilyCandidate Inferred frame root feeding 0369E590 and weathering recorder family; exact dynamic variants unproved.
''')
for addr in '0134F1F6 0134F3F4 0315DCFC 0633AF55 0633BFE2 0633C3E5 0633C8E8 0633D99A'.split():
    rows('r13-1a', f'{addr}:c LoadPostDrainWeatheringEffect_{addr} Static load of 0B3F4EB8; owner guard is not a native reader lowering. Retail readers use stage/pass bindings; no frame execution claimed.')

rows('r14-1a', '''
025242C0:c WarmRetailSmhDrawRecipeTechniques Static warm helper for smh_draw_%d; kinds 5 selectors 2/3 fail on a null stock find result (separate from weathering).
025244F0:c FindRetailSmhDrawEffectEntry Static SwissTable find (capacity/control +0x10/+0x18 of 0E6766A8); returns slot+8 or null; value effect +0, selector +0xC.
03946DA0:c RehashRetailSmhDrawEffectMap Inferred stock rehash helper for InitializeRetailSmhRegistry; native cold registry does not populate this map.
03947E20:c InitializeRetailSmhRegistry Static population of smh_draw_%d key j+1 with effect and two technique selectors; distinct from native cold publication.
0E6766A8:d:base10 g_retailSmhDrawEffectMap Static map record; capacity +0x10, control +0x18, group 16 ctrl bytes + 16 x 24-byte slots. Direct reference may identify its capacity member.
0E6766B8:d:u32 g_retailSmhDrawEffectCapacity Static stock SwissTable capacity; warm helpers take the ordinary skip arm only after getting a readable value.
0E6766C0:d:ptr g_retailSmhDrawEffectCtrl Static stock SwissTable control pointer.
02524448:c FindSmhDrawEntryForWarmSelector2 Static warm-only call to 025244F0; stock null return dereferenced at +5.
025244A3:c FindSmhDrawEntryForWarmSelector3 Static second warm-only call to 025244F0; stock null return dereferenced at +5.
0252444D:c ReadSmhDrawWarmEffectSelector2 r14 seq 1 observed null AV here, stock capacity/control zero; warm-only path.
025244A8:c ReadSmhDrawWarmEffectSelector3 r14 seq 2 null AV was prior-skip fallout, not independent reachability evidence.
02524347:c ReadSmhDrawEffectForKindZeroOrThree Static unguarded reader needs a real effect, not the warm-only sentinel.
064D6EC8:c CallRow180SmhDrawWarmHelper Static row-180 call of 025242C0; r14 stack for actual seq 1.
''')
rows('effect-params; r14-1b', '''
0851FE00:c BuildEffectParameterLayout Static stock FXDB builder, differential-tested on 912 mounted effects per handoff. Allocates CPU layout (0x70 B) used by effect+0; reads +C70 rows/lists, +C88 primary semantic decls, +CFA pass count and +CFD side count. Default-publish tail excluded from native proof.
0851E830:c DeserializeFxdbEffect Static effect deserializer fills +C38..+CFD before parameter-layout build; not the wrapper constructor.
08549359:c CallBuildEffectParameterLayout Static stock call 0851FE00(new,effect) after deserialization.
08549373:c PublishEffectParameterLayoutAtOffsetZero Static effect+0 store of the 0x70-byte layout pointer (not vtable, not +C98).
03949320:c InitializeEffectParameterWrapper Static wrapper ctor reads the effect+0 layout header (+0/+1/+4/+6/+18/+20/+50); uses +C98 separately. Downstream constant/binding behavior not covered by a nonnull header.
03949343:c LoadEffectParameterLayoutAtOffsetZero Static effect+0 load into RDX; wrapper uses layout, not +C98 annotations.
0394934D:c ReadEffectParameterBackingExtent Reads u16 [layout+6]. r14 seq 3 read AV with nonnull effect and null layout after earlier survey skips; not a registry miss.
03948E30:c BuildEffectParameterWrapperByName Static allocates aligned 0x40 engine wrapper for nonnull registry effect, then calls ctor; stock lifetime retained.
03948E3F:c RequireEffectForParameterWrapper Static 03948FC0 call, return 03948E44; r14 trailmapRender registry success reported here.
03948ED5:c InitializeNameResolvedEffectParameterWrapper Static exact call to 03949320(wrapper,effect,0); diagnostically probed, not a native wrapper.
0299ADE0:c LookupClassedFxdbSemanticId Static stock classed semantic registry lookup used by 0851FE00; native full-FXDB semantic IDs have separate ownership.
03948FC0:c RequireRetailRegisteredShaderEffect Static declaration/miss primitive; success is not proof of a consumer-compatible layout or populated inline lookup.
0637DDB0:c BuildRow180TrailmapTargetsAndRecipes Inferred C15 producer: trailmap literal probes, trailmapRender wrapper, authored target/pass recipes. No end-to-end recording proof.
0637E3B8:c PublishTrailmapEffectFromInlineProbe Static inline registry publication; generic call-based miss owner does not see it.
0637E43F:c PublishTrailmapComputeEffectFromInlineProbe Static inline registry publication distinct from following wrapper call.
0637E446:c BuildTrailmapRenderEffectParameterWrapper Static call to 03948E30; r14 seq 3 stack after prior skips.
0637E459:c LoadTrailmapTechniqueCount Static unconditional +CF8 load through separate trailmap cell; predicted null hazard, not observed in r14.
0B422E10:d:ptr g_trailmapEffect Static inline trailmap effect publication, distinct from trailmapRender wrapper.
0B422E18:d:ptr g_trailmapComputeEffect Static inline trailmapCompute effect publication.
0CDE70B8:d:ptr g_trailmapRenderParameterWrapper Static 0x40 wrapper pointer; cached by 01361760/01367FE0, stock free at 064DAC7F..064DACA0.
064D68BD:c CallRow180PostDrainWeatheringRecipe Static call to 0252F350; stack return 064D68C2 is not itself an observed completed return.
064D740A:c CallRow180TrailmapRecipeBuilder Static C15 call to 0637DDB0, separate from SMH warm and weathering paths.
''')
rows('post-weather', '''
064D68C2:c CallRow180ImEffectAfterWeathering Static first suffix CALL to 02992DC0; r13 stacked return only, not a witnessed continuation.
064D68ED:c CallRow180BuildCpuShell570 Inferred 0x570 stock shell allocation/publication; indirect allocator target unresolved.
064D68F2:c CallRow180InitializeCpuCellTable Inferred stock global table grown/reset up to eight 0x80-byte cells.
064D69D0:c CallRow180C11KeyedTargetFamily Static 15 G4 keyed sites under 03869510; owner admissions and downstream readers are conditional.
038695D3:c CreateC11MutableSrgbUnormAlias Static explicit sampled UNORM alias over mutable-sRGB G4 root; detached owner remains unarmed.
03869635:c CreateC11DefaultAlias1 Static default sampled alias over G4 root 0BF1FAC8; detached owner remains unarmed.
03869695:c CreateC11DefaultAlias2 Static default sampled alias over G4 root 0BF1FAD0; detached owner remains unarmed.
038696F5:c CreateC11DefaultAlias3 Static default sampled alias over G4 root 0BF1FAD8; detached owner remains unarmed.
0BF1FB00:d:ptr g_row180C11MutableSrgbUnormAlias Static first alias publication; 0650872B reader and 064E0495 teardown; stock list provenance still needed.
0BF1FB08:d:ptr g_row180C11DefaultAlias1 Static second alias publication; paired teardown/access required before native admission.
0BF1FB10:d:ptr g_row180C11DefaultAlias2 Static third alias publication; distinct from root reads 064D6D5D/64/6B.
0BF1FB18:d:ptr g_row180C11DefaultAlias3 Static fourth alias publication; retain actual in-flight view lease before retirement.
0650872B:c LoadFirstC11AliasForTrackedAccess Static start of four alias access loads behind pass selector 0x3D, not placement interval 0x32.
064E0495:c LoadFirstC11AliasForScopedTeardown Static four aliases must retire before roots; not a submission-completion receipt.
064D6A16:c CallRow180PairedTargetDescBuilder Static stock paired stack outputs for 512x512 targets; no independent GPU owner proved.
064D6A82:c CallRow180TlsAllocatorIndirect Static indirect allocator frontier; no resolved runtime target assumed.
064D6F7A:c InternRow180PostWeatherRenderConfiguration Static engine topology/attachment keys flow to shared 0252DC90; stock failure still conditional.
064D74B0:c DeclareRow180LateEffects Static start of exact late-effect declarations; owner admission is effect-specific.
064D7DCE:c CallRow180ResolveStreamCategory26 Static conditional CPU stream wait behind slot-1 dictionary state, not GPU completion.
064D7DD3:c CallRow180CascadeProcessingRecipes Static cascade effect recipes; admitted registry lookup does not prove stock stage readers safe.
064D7DDD:c CallRow180ColorPickerResourceInit Static compute rows ColorPicker hash 9E33354B; not a graphics configuration; guarded reader unfinished.
064D7FC1:c CallRow180InstanceCullingInit Static narrow InstanceCulling declaration before stock file/CPU handle table.
064D812B:c CreateRow180C23StructuredRoot Static first of four r13 exact G1 detours; presence does not prove shape admission.
064D8299:c CallRow180EntityCoarseVoxelizationInit Static C24 descriptor and G5 triple; original failure remains on rejected shape.
064D864B:c CreateRow180C25VehicleRawRoot Static start of C25 descriptor family; authored optional seed branch, not observed.
064D8979:c CallRow180Next4TwoLaneBufferInit Static Next4 0394FFAC byte-stock in r13; downstream view guards do not replace allocator.
0394FFAC:c BuildRow180Next4TwoLaneBuffer Static call for two 0x5DC0 x 0x40 lanes, mode 0, flags 0x108; legacy fallback possible.
064D8988:c CallRow180C26CascadeTargetPlanner Static mode 2 to 03863E50; C26 planner remains unarmed with unlowered reader contracts.
03864662:c CallRow180C26CascadePlannerBody Static call into 03864800; receiver, quality and level gates; not an observed stop.
064D8992:c CallRow180C27TypedRawInit Static C27 G5 shape-gated modes with uncovered auxiliary calls.
064D8997:c CallRow180BillboardBankInit Static C28 03507B50, downstream authored N+1 x 80 live seed publication still open.
064D89A1:c CallRow180C29SelectedImageInit Static C29 selected parsed image descriptor and seed; keep optional semantic gates.
064D89A6:c CallRow180ShadowZcmWarmup Static 0642E6F0 reads real wrapper then layout/recipe expansion; separate from unlit/DLL arm.
064D8A69:c AppendRow180UnlitWarmupRecipes Static unlit im warm-cut in r13; success rejoins 064D8A8A, retaining CPU cleanup.
064E8D00:c RunRetailWeatheringStartupWorker Static caller of row-180 geometry init, scope counter tail; not counted scheduler retirement.
064E8D35:c DecrementRow180RendererScope Static decrement under scope mutex, not a GPU fence or scheduler receipt.
069A1160:c RunRetailTerrainAndRiverStartupWorker Inferred row 181 role; stock wrapper calls 0699BEA0 and returns AL=1. Snapshot process callback 06DA1160; descendant coverage partial, no execution inferred.
07D99180:c RunRetailCpuPoolStartupWorker Inferred row 182 role; zeroes 0xA8C0 and initializes default 0x60 x 0xD0 CPU pool. Snapshot callback 08199180 not ELF VA.
0449DA40:c RunRetailModeTwoCameraListStartupWorker Static row 183 builds 3 CPU camera shells; active-TLS/old-ring gates determine possible wait. Snapshot callback 0489DA40, not ELF VA.
01914620:c RunRetailDependentStartupAcknowledgment Static row 184 is B0 01 C3; dependency on 183, no GPU operation. Snapshot callback 01D14620.
05EA1C00:c RunRetailRow186ClearPublishedCpuStorage Inferred row 186 clears 0x9600 bytes at [0CB25F88]+0x20; requires publisher 059AB778. Snapshot callback 062A1C00.
081E76D0:c RunRetailProjectedDecalStartupWorker Inferred row 188 decal effect setup and renderer scope decrement; optional draws separate. Snapshot callback 085E76D0.
081E7720:c RunRetailVisibilityAndVehicleStartupWorker Inferred row 189 mode-2 visibility/vehicle setup; selected vehicle cuts conditionally inactive, no executed arm claimed. Snapshot callback 085E7720.
0449D8C0:c QueueRetailTransientPlacementStartupJob Static row 252 enqueues separate 0472CCC0 job unless 0E384158 set; callback return is not placement completion. Snapshot callback 0489D8C0.
0472CCC0:c RunRetailTransientPlacementJob Static async row-252 job, not counted callback retirement; planner readiness requires real placed roots.
08ABEFBD:c InvokeRetailCountedStartupRowCallback Static indirect call through row+0x50; true drives counted retirement, false does not.
08ABF0A2:c DecrementRetailCountedStartupRemaining Static counted S+0xB0 retirement; not a Vulkan receipt.
0449C70B:c ObserveRetailCountedStartupJoinReturn Static lifecycle witness; no menu or phase progress claimed.
041E4C7F:c SetRetailStartupLifecycleStageThree Static stock stage+0x12=3; r13 witness observes and replays.
04498849:c ObserveRetailPhaseEntryReturn Static witness after phase entry; no executed menu path claimed.
01848C99:c CheckRetailPostJoinEventHandshakeFirstGate Static wait requires both stock enable predicates and real event; independent of counted group join.
''')
rows('sr-proof-backward; sr-proof-gating; bvh4/8-format; bvh-stream', '''
036E01B0:c BuildRetailFrameStageList Inferred CPU stage-list producer; constructor/vtable analysis only, dispatch not witnessed.
011E6B30:c RunRetailFrameRendererJob Inferred stage-queued frame callback feeding 032325E0; static chain.
032325E0:c RunRetailRendererFrameWithRtUpdate Inferred per-frame RT cadence and double-buffer flip; no runtime RT execution claimed.
063F6350:c UpdateRetailRtSceneInstances Inferred per-scene instance/LOD traversal and PSR compacted size reader at 06401B0D.
064060F0:c RegisterRetailRtGeometrySet Inferred engine geometry seam, input stride 0x30; accepted baked branch still builds a 0x28 descriptor-record pointer, while +0x18/+0x20 retain baked PSR.
01366FC0:c BuildRetailBlasConfigurationAndCompaction Inferred stock size/budget/reuse/compaction owner; two-frame retirement, no Vulkan execution claimed.
0148DDF0:c DecodePsrBvhHeader Static PSR_BVHL section view; flag 0x10 controls nested pointers, 0x40 size ready, 0x40000 Trinity. Incomplete payload layout.
063F4480:c RecordRendererAccelerationStructureBuilds Static ordering: skinning, build +2E8, finalize +2F8, second build, compact +2F0. No title RT execution witnessed.
0286E8C0:c RecordPsrComputeContextBuildBatch Inferred PSR compute-context vslot 93 (+2E8), builds from console-prepared records; not the native engine seam.
024635B0:c RecordPsrComputeContextCompactCopy Inferred PSR compute-context vslot 94 (+2F0), compact copy using row addresses and packed size.
02B90360:c FinalizePsrComputeContextHeaders Inferred PSR compute-context vslot 95 (+2F8), header decode and descriptor forwarding.
08553540:c RecordPsrGraphicsContextBuildBatch Inferred PSR graphics-context vslot 93 (+2E8), gate selects stock BVH variant.
085535E0:c RecordPsrGraphicsContextCompactCopy Inferred PSR graphics-context vslot 94 (+2F0), compact copy.
08553600:c FinalizePsrGraphicsContextHeaders Inferred PSR graphics-context vslot 95 (+2F8), header decode and descriptor forwarding.
0A3DC5B0:r:0286E8C0 vtbl_RetailComputeContext_slot93_PsrBuild Static relocated vtable slot 93; inferred build batch role from callers and args.
0A3DC5B8:r:024635B0 vtbl_RetailComputeContext_slot94_PsrCompact Static relocated vtable slot 94; inferred compact copy role.
0A3DC5C0:r:02B90360 vtbl_RetailComputeContext_slot95_PsrFinalize Static relocated vtable slot 95; inferred header finalize role.
0A3DC8D0:r:08553540 vtbl_RetailGraphicsContext_slot93_PsrBuild Static relocated vtable slot 93; inferred build batch role.
0A3DC8D8:r:085535E0 vtbl_RetailGraphicsContext_slot94_PsrCompact Static relocated vtable slot 94; inferred compact copy role.
0A3DC8E0:r:08553600 vtbl_RetailGraphicsContext_slot95_PsrFinalize Static relocated vtable slot 95; inferred header finalize role.
08F36F90:c BuildPsrTrinityTopLevel Inferred PSR Trinity top-level builder; console library path, no observed runtime.
08F3AC10:c BuildPsrClassicTopLevel Inferred classic PSR top-level builder.
08F44F50:c BuildPsrClassicBottomLevelVariantA Inferred classic PSR bottom-level builder; exact variant semantics open.
08F515B0:c BuildPsrClassicBottomLevelVariantB Inferred classic PSR bottom-level builder; exact variant semantics open.
08F59F20:c BuildPsrTrinityBottomLevelVariantA Inferred Trinity PSR bottom-level builder; exact variant semantics open.
08F5BCA0:c BuildPsrTrinityBottomLevelVariantB Inferred Trinity PSR bottom-level builder; exact variant semantics open.
08F2A1B0:c InitializePsrBvhHeader Inferred PSR header setup, not evidence of runtime producer dispatch.
0BDB4710:d g_rtSceneList Inferred camera RT scene list (stride 0x460); static writer 063E3860, unresolved dynamic caller.
0BDB0580:d g_rtPendingBuildList Inferred stock pending-build records, separate from compaction.
0BDB0590:d g_rtPendingCompactionList Inferred stock pending compaction copy records.
0BDB7D18:d g_rtCompactedBytesUsed Inferred stock compaction budget accumulator.
0E3BF160:d g_psrCpuWorkArena Inferred 3 MiB CPU work arena allocated by AGC device init, not GPU-owned AS storage.
06325480:c DeclareRetailSrDenoisingEffects Static PSR stochastic reflections FXDB declarations; observed declaration is not RT execution.
063254E6:p:063254DF:66c705ece80c050101 SrStockMasterEnableImmediate Stock low byte 01 in mov word [0B3F3DD4],0101. Proposed 01->00 disables SR master branch without changing high byte; annotation only, not a byte patch.
0B3F3DD4:d:u8 g_retailSrMasterEnable Static low byte of paired enable store 063254DF; distinct from Trinity BVH8 selector and runtime gate 0B3F3E90.
06333453:c TestRetailSrMasterEnable Static conditional SR trace gating also checks 0B3F3E90; no witnessed RT execution.
00351970:c ResolveRetailEntityStreamingRequirementsAndBvhObject Inferred entity/model streaming and baked BVH resolver; magic/format checks at 003536F8/00353711. Format gate does not decode payload.
003536F8:c CheckRetailBakedBvhPsrMagic Static compare of [blob] against PSR_BVHL loaded by the 003536EE movabs. The handoff's 003536F0 is inside that immediate.
08427C90:c ParseContentDefSubplatformSelection Inferred content-def subplatform-filter parser, matches three attribute hash arms; content tier is distinct from the RT library stage variant.
0E0E7650:d:u8 g_hasTrinityMode Static sceKernelHasTrinityMode cached result; independent of FXDB and AGC descriptor flags.
0E0E7658:d g_hasTrinityModeInitializationGuard Static guard for the inlined static cache; not the selected preset or descriptor gate.
0E7C2180:d:u8 RetailFxdbExtendedStageGate Static FXDB/RT BVH8 selector, published by AGC device initialization when cached hardware tier is true; not SR master.
0E7C20A0:d:u8 g_agcTrinityDescriptorEncodingGate Static AGC output flag used for console descriptors, not platform tier or runtime RT on/off.
''')
rows('ps5-knobs-a/b; trinity-tier', '''
038E6AB0:c GetRetailTrinityHardwareTier Static tier getter returns 2 | cached bool (2 Base/3 Pro); not a renderer feature bit.
03F72570:c InitializeRetailHardwareProfileSettings Static boot settings sequence: CPU baseline then keyed profile merge; user settings may override.
03F71D00:c ApplyRetailConsoleAndOsGamePreset Static baseline and conditional OS/user preset branches; not a witnessed override.
03F71440:c ApplyRetailConsoleSettingsBaseline Static pre-profile CPU defaults; not shipped Base/Pro effective values.
03F72CF5:c ReadRetailHardwareTierForSettingsProfile Static caller selects Base CAFED00D or Pro CAFEBABE; file records independently recovered (knobs-a), live application not observed.
03F72D10:c StoreRetailHardwareSettingsProfileKey Static write to collection+0x288 (app settings +0x698); key is not a GPU capability.
03F72D18:c CallRetailKeyedSettingsProfileMerge Static call to 03F72DB0; record may be missing, no guarantee of later user overrides.
03F72DB0:c MergeRetailKeyedSettingsProfile Static app+22D8/+22E0 map then schema merge; exact insertion path unresolved.
03F73070:c CopyRetailAppSettingsCollection Static stock copy before apply listeners; collection starts app+0xC18.
03F73560:c ApplyRetailSystemSettings Static CPU/renderer settings publication, including streamer, volumetric, particle and hair state; not just extent.
03E51B60:c ConstructRetailSystemSettingsCollection Static stock collection ctor; app ctor at 03E51A50, not Scarlett offsets.
03E51C90:c ConstructRetailSettingsChild03E51C90 Static settings child ctor; exact class identity not assigned.
03E51D10:c ConstructRetailSettingsChild03E51D10 Static settings child ctor; exact class identity not assigned.
03F71680:c ReconcileRetailWaterQualitySettings Static water summary/children reconciliation, table 09E2FE30; not renderer setter.
09E2FE30:d g_retailWaterQualityPresetTable Static water summary/children reconciliation table at 03F71680.
0AB74CB0:d g_retailSettingsPresetsSchemaRegistrySlot Static registry slot for preset-collection schema, not loaded profile record contents.
0AB74CB8:d g_retailSettingsPresetsCollectionDescriptor Static decoded schema rage__fwSettingsPresetsCollection, hash 319D4485, matches recovered archive RBF.
0AB77E30:d g_retailSystemSettingsSchemaRegistrySlot Static schema slot at inlined temporary collection parse.
0AB77E38:d g_retailSystemSettingsCollectionDescriptor Static decoded rage__fwSystemSettingsCollection schema size 0x290, hash BBADE83D; RELA needed for raw pointers.
0AB77B28:d g_retailSystemSettingsMemberTable Static decoded settings member table; offsets relative to collection, not Scarlett or app base.
0AB75BE0:d g_retailGraphicsSettingsDescriptor Static child schema at collection+0x10.
0AB77150:d g_retailAdvancedGraphicsSettingsDescriptor Static child schema at collection+0x90.
0AB776E0:d g_retailVideoBaseSettingsDescriptor Static video-base schema backing collection+0x1D0.
0AB77730:d g_retailVideoDerivedSettingsDescriptor Static video-derived descriptor adds no fields in handoff decode.
0AB77338:d g_retailNestedResolutionSettingsDescriptor Static decoded nested resolution descriptor.
0AB773E8:d g_retailNestedRateSettingsDescriptor Static decoded nested rate descriptor.
0AB70E50:d g_retailAiSettingsDescriptor Static AI schema at +0x220.
0AB710D8:d g_retailAudioSettingsDescriptor Static audio schema at +0x240.
0AB70F20:d g_retailPopulationSettingsDescriptor Static population schema at +0x260.
0AB777A8:d g_retailPhysicsSettingsDescriptor Static physics schema at +0x278.
0C38CE00:d g_retailTextureLodScaleLanes Static 13 lane publications (Global through SLOD4), SIMD shuffle 03F7413B..41B8; no 14th field proven.
0BF1A638:d RetailScalingMode Static writer 03F73E4B, scale ratio consumer 064FE0A0; not reconstruction mode 5/6.
064FE0A0:c ApplyRetailScalingModeExtents Static numerator/denominator LUT for selectors 1..15, else 1/1; forwards both size pairs.
09EA2818:d g_retailScalingModeNumerators Static extent ratio numerator table indexed by 064FE0A0.
09EA2854:d g_retailScalingModeDenominators Static extent ratio denominator table indexed by 064FE0A0.
029932E0:c ApplyRetailAntiAliasingSettings Static writes TAA/sharpen/post-FX off flags; not mode-5/6 provider selection.
0BF0E54C:d:u8 RetailUpscalerOffPostFxFlag Static fsrQuality-related post-effect flag read at 062B79F8; not provider selection or proof of FSR.
0BF0E53F:d:u8 RetailSharpenEnabled Static sharpen control published from settings; separate frame branch at 0384C3D7.
0BF0E388:d:u8 RetailTaaEnabled Static TAA quality >0 flag.
0BF0E55E:d:u8 RetailTaaIsMedium Static TAA quality ==1 flag.
0A919914:d:u32 RetailBvhQuality Static settings mirror; quality number does not select specific backend.
063F0C40:c InitRetailRtBvhFromSettings Static reads settings getter+4B4 then chooses allocation/tuning state.
063EF5E0:c InitRetailRtBvhForQuality Static alloc/tuning producer; tier affects pool budget, independently of profile choice.
02F2F9A0:c ConfigureRetailCascadeLightingFromSettings Static writes pointed cascade config for RT/local shadow and GI knobs; individual open consumers remain open.
09AB8C20:d g_retailPsmlRenderScaleFactors Static quality 1..4 factors for PSML extent method, not mode-6 extents.
''')
rows('upscaler; ps5-knobs-a', '''
0384295B:c RecordRetailSelectedTemporalOwner Static frame vslot +68, mode 5 PSML / 6 TAA2 family; not all mode-6 extents are unequal.
062EAE60:c RecordTaa2Reconstruction Static mode-6 owner producer, equal TAA2 or unequal TAA2U; no witnessed unequal frame.
062E813A:c SelectTaa2ForEqualExtents Static equal input/output condition.
062E8143:c SelectTaa2uForUnequalExtents Static unequal input/output condition, not proven executed.
062EB924:c SelectTaa2ComputeResolveVariation Static TAA2-family variation selector.
062EBA61:c DispatchTaa2ComputeResolve Static CS_TAA2_Resolve dispatch shared by equal/unequal mode-6; not an engine-input seam.
062EC649:c DispatchTaa2FollowupComputeFirst Static separate compute dispatch; do not identify as PS_TAA2_SpatialUpscale.
062ECA4E:c DispatchTaa2FollowupComputeSecond Static separate compute dispatch; do not identify as PS_TAA2_SpatialUpscale.
062ECB84:c ForwardRetailTaa2OutputBacking Static first output lease/backing handoff, not GPU completion witness.
03842D56:c InstallRetailTemporalResolvedOutput Static selected output publication prior to later engine reads; live lease not witnessed.
062B6CFE:c LookupRetailTemporalAaEffect Static legacy TemporalAA lookup; packaged CS_ApplyTemporalAA dispatch unresolved.
062B7B60:c BuildRetailLegacyTemporalAaRecipes Static legacy TemporalAA recipe, not confirmed executable site for CS_ApplyTemporalAA.
029A20F2:c LookupRetailTaaUtilitiesEffect Static taa_utilities effect lookup; packaged CS_SceneColorTemporalResolve, exact active stage equivalence unproved.
0383A2C1:c SelectRetailTaaUtilitiesVariant Static precursor variant, actual output and active stage unproved.
0383A412:c DispatchRetailTaaUtilitiesCompute Static TAA utilities dispatch before mode-6 path; do not equate exact stage to archive name without a witness.
062EAB90:c ComputeRetailTaa2TemporalJitter Static mode-6 selector-3 R2 additive jitter, phase zero (-1,-1), normalized signed projection pair; distinct from mode-5 Halton.
062E92DE:c SetupRetailTaa2Uniforms Static uniform setup; preserve engine current/previous bookkeeping.
062E93A4:c SelectRetailTaa2HistoryResources Static history setup; not dispatch or witnessed epoch transition.
062EB06F:c StoreRetailTaa2RawJitterConstants Static raw jitter pair store [r14+0xF8] in the mode-6 constants setup; not itself the history reset.
064B4AA8:c LocateRetailTemporalResetCandidate Inferred reset lead; direct relationship to 062EB0A2 and cut/resize behavior not proved.
062EB0A2:c LocateRetailTaa2HistoryResetCandidate Inferred mode-6 reset lead; not a proven title history discontinuity.
''')
OMISSIONS.update({
    '003536F0': 'Interior of the 003536EE movabs immediate; actual PSR magic compare at 003536F8 annotated instead.',
    'r12 C08 triple REGISTRY/STAGED': 'Native DLL/Rust only; 0135DB40 stock entry is not the mutex owner.',
    'PS_TAA2_SpatialUpscale': 'Packaged stage; no verified executable draw site. Archive offsets are not ELF VAs.',
    'CS_ApplyTemporalAA / CS_SceneColorTemporalResolve precise stage identity': 'Lookup/dispatch leads annotated only; active executable shader identity unproven.',
    'row 181/182/183/184/186/188/189/252 raw snapshot callback words': 'Process VAs; subtract 0x400000, then map only the resulting ELF addresses.',
    'effect+0 layout as IDA structure': '0x70-byte layout documented at builder, store and wrapper; no complete type installed over partial/context-relative observations.',
    'remaining settings members and continuation callees': 'Unresolved or supplementary TSV-only operations with no independently queued exact semantic site; no speculative labels.',
})


def load_trinity():
    path = ROOT / 'target/census/trinity-uses.tsv'
    with path.open(encoding='utf-8-sig', newline='') as f:
        for row in csv.DictReader(f, delimiter='\t'):
            ident = row['id']
            ea = int(row['elf_va'], 16)
            if not ea or ident == 'I02':
                OMISSIONS[ident] = ('No resolved ELF use address (zero sentinel).' if not ea else
                                    'sceKernelIsTrinityMode not imported; do not alias HasTrinityMode PLT.')
                continue
            if int(row['pe_rva'], 16) != ea + 0x10000:
                raise ValueError(f'Bad Trinity PE mapping: {ident}')
            note = f"Trinity {ident}: {row['what_it_does']} Evidence: {row['evidence']}."
            if ea in ROWS:
                ROWS[ea][2] += f' [{note}]'
                continue
            kind = 'd' if ident == 'S01' else 'c'
            group = ''.join(c.title() for c in row['use_class'].split('_'))
            rows('census/trinity-uses.tsv', f'{ea:X}:{kind} RetailTrinity{group}_{ident} {note}')


def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def dump(path, payload):
    path.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + '\n', encoding='utf-8')


def load(path):
    return json.loads(path.read_text(encoding='utf-8'))


def key(ea):
    return f'{ea:08X}'


def byte_plan():
    import ida_bytes as b
    import ida_loader as l
    import ida_segment as s
    import ida_ua as u
    import idautils

    guards = {}
    excluded = {}
    with ELF.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        hdr = struct.unpack_from('<16sHHIQQQIHHHHHH', elf)
        ph = [struct.unpack_from('<IIQQQQQQ', elf, hdr[5] + i*hdr[9]) for i in range(hdr[10])]
        segments = [p for p in ph if p[0] == 1]
        wanted_rel = {ea for ea, (k, *_rest) in ROWS.items() if k == 'r'}

        def offset(ea, n, exec_only=False):
            for _, flags, off, va, _, size, _, _ in segments:
                if va <= ea and ea+n <= va+size and (not exec_only or flags & 1):
                    return ea-va+off
            raise ValueError(f'{ea:08X} not in file-backed PT_LOAD ({n} bytes)')

        rels = {}
        for p in ph:
            if p[0] != 2:
                continue
            tags = {}
            for tag, val in struct.iter_unpack('<QQ', elf[p[2]:p[2]+p[5]]):
                if not tag:
                    break
                tags[tag] = val
            if 7 in tags and 8 in tags and tags.get(9, 24) == 24:
                try:
                    start = offset(tags[7], tags[8])
                except ValueError:
                    start = tags[7]  # PS5 dynamic entries can be relative to PT_SCE_DYNLIBDATA.
                for where, info, addend in struct.iter_unpack('<QQq', elf[start:start+tags[8]]):
                    if where in wanted_rel and info == 8:
                        rels[where] = (addend, start)
            if 0x6100002F in tags and 0x61000031 in tags:
                sce_data = next(x for x in ph if x[0] == 0x61000000)
                start = sce_data[2] + tags[0x6100002F]
                for where, info, addend in struct.iter_unpack('<QQq', elf[start:start+tags[0x61000031]]):
                    if where in wanted_rel and info == 8:
                        rels[where] = (addend, start)
        # ELF section fallback for dumps with ordinary SHT_RELA.
        if wanted_rel - rels.keys():
            for i in range(hdr[12]):
                sh = struct.unpack_from('<IIQQQQIIQQ', elf, hdr[6]+i*hdr[11])
                if sh[1] == 4 and sh[9] == 24:
                    for where, info, addend in struct.iter_unpack('<QQq', elf[sh[4]:sh[4]+sh[5]]):
                        if where in wanted_rel and info == 8:
                            rels[where] = (addend, sh[4])

        def compare(ea, n, exec_only=False):
            off = offset(ea, n, exec_only)
            if (l.get_fileregion_offset(ea) != off or l.get_fileregion_ea(off) != ea or
                    l.get_fileregion_offset(ea+n-1) != off+n-1):
                raise ValueError(f'IDA file mapping mismatch at {ea:08X}/{off:X}')
            raw = elf[off:off+n]
            if b.get_bytes(ea, n) != raw:
                raise ValueError(f'IDA bytes differ from ELF at {ea:08X}')
            return {'ea': key(ea), 'off': f'{off:X}', 'bytes': raw.hex()}

        def insn(ea):
            flags = b.get_flags(ea)
            i = u.insn_t()
            if not b.is_code(flags) or b.get_item_head(ea) != ea or not u.decode_insn(i, ea):
                raise ValueError(f'Not a decoded IDA instruction head: {ea:08X}')
            return i

        def ref_guard(targets):
            for target in targets:
                for ref in sorted(set(idautils.DataRefsTo(target))):
                    try:
                        i = insn(ref)
                        proof = compare(ref, i.size, True)
                        raw = bytes.fromhex(proof['bytes'])
                        disp = target - (ref+i.size)
                        if not -(1<<31) <= disp < 1<<31:
                            continue
                        # IDA data xref + operand address + original signed disp32.
                        if (not any(op.type == u.o_mem and op.addr == target for op in i.ops) or
                                struct.pack('<i', disp) not in raw[1:]):
                            continue
                        return {**proof, 'references': key(target)}
                    except ValueError:
                        continue
            raise ValueError('No verified original RIP-relative data reference')

        for ea, (kind, role, note, *extra) in sorted(ROWS.items()):
            try:
                if not s.getseg(ea):
                    raise ValueError('No IDA segment')
                if kind == 'c':
                    proof = compare(ea, insn(ea).size, True)
                elif kind == 'p':
                    head, raw = int(extra[0], 16), extra[1]
                    proof = compare(head, insn(head).size, True)
                    if b.get_item_head(ea) != head or proof['bytes'] != raw:
                        raise ValueError('Patch-byte parent instruction mismatch')
                elif kind == 'r':
                    dest = int(extra[0], 16)
                    proof = compare(ea, 8)
                    if ea not in rels or rels[ea][0] != dest:
                        raise ValueError(f'Relocation does not resolve to expected {dest:08X}')
                    proof.update(reloc_target=key(dest), target_code=compare(dest, insn(dest).size, True))
                elif kind == 'd':
                    width = {'ptr': 8, 'u32': 4, 'u16': 2, 'u8': 1}.get(extra[0], 1) if extra else 1
                    if any(va+size <= ea and ea+width <= va+mem for _,_,_,va,_,size,mem,_ in segments):
                        if l.get_fileregion_offset(ea) not in (-1, 0xffffffffffffffff):
                            raise ValueError('IDA zero-fill unexpectedly file-backed')
                        targets = [ea]+[ea+int(x[4:], 16) for x in extra if x.startswith('base')]
                        proof = {'zero_fill': True, 'ref': ref_guard(targets)}
                    else:
                        proof = compare(ea, 12 if ea == 0x09C69D4D else max(4, width))
                else:
                    raise ValueError(f'Unknown candidate kind {kind}')
                # Preserve IDA head choices, including the intentional patch immediate tail.
                guards[key(ea)] = {'kind': kind, 'role': role, 'note': note, 'proof': proof}
            except ValueError as exc:
                excluded[key(ea)] = {'role': role, 'reason': str(exc)}
    return {'guards': guards, 'excluded': excluded, 'omissions': OMISSIONS}


TYPES = {'ptr': (8, 'void *value;'), 'u32': (4, 'unsigned int value;'),
         'u16': (2, 'unsigned short value;'), 'u8': (1, 'unsigned char value;')}


def annotate(plan, prior=None):
    import ida_bytes as b
    import ida_idaapi as api
    import ida_name as n
    import ida_nalt as na
    import ida_typeinf as t

    def get_type(ea):
        tif = t.tinfo_t()
        return str(tif) if na.get_tinfo(tif, ea) else None

    def snapshot():
        result = {}
        for k, row in plan['guards'].items():
            ea = int(k, 16)
            head = b.get_item_head(ea) if b.is_tail(b.get_flags(ea)) else ea
            result[k] = {'head': key(head), 'name': n.get_name(head),
                         'repeatable': b.get_cmt(head, True), 'type': get_type(head),
                         'item_size': b.get_item_size(head)}
        return result

    before = snapshot()
    if prior:
        if before != prior['snapshot']:
            diff = [k for k in before if before[k] != prior['snapshot'].get(k)]
            raise ValueError(f'Fresh reopen snapshot mismatch: {diff}')
        return before

    conflicts, name_edits, type_edits, comments = {}, {}, {}, defaultdict(list)
    for k, row in plan['guards'].items():
        ea = int(k,16)
        head = int(before[k]['head'],16)
        current = before[k]['name']
        role = row['role']
        prefix = f'+{ea-head:#x} ({k}) ' if head != ea else ''
        line = f'{prefix}{role}: {row["note"]}'
        comments[head].append((k, line))
        why = []
        if head != ea:
            why.append(f'Item tail; alias at {head:08X}, no item split')
        elif current and not b.has_dummy_name(b.get_flags(ea)):
            why.append(f'Existing name kept: {current}')
        elif n.get_name_ea(api.BADADDR, role) not in (api.BADADDR, ea) or role in name_edits.values():
            why.append('Global name collision; alias only')
        else:
            name_edits[ea] = role
        extra = ROWS[ea][3:]
        if row['kind'] == 'd' and extra and extra[0] in TYPES:
            width, decl = TYPES[extra[0]]
            if head != ea or b.get_item_size(ea) not in (1, width):
                why.append('Type skipped: would split or resize established item')
            elif before[k]['type'] is not None:
                why.append(f'Type kept: {before[k]["type"]}')
            elif any(b.is_head(b.get_flags(j)) or b.is_tail(b.get_flags(j)) for j in range(ea+1,ea+width)) and b.get_item_size(ea) != width:
                why.append('Type skipped: adjacent item would be consumed')
            else:
                tif = t.tinfo_t()
                if not t.parse_decl(tif, None, decl, t.PT_SIL):
                    raise ValueError(f'Bad type declaration at {k}')
                type_edits[ea] = tif
        if why:
            conflicts[k] = why

    updates = {}
    inserted = {}
    for head, values in comments.items():
        old = b.get_cmt(head, True) or ''
        comment = old
        for k, line in values:
            if line in comment.splitlines():
                conflicts.setdefault(k, []).append('Repeatable evidence already present')
                continue
            text = '\n'.join(filter(None, (comment, line)))
            if len(text.encode('utf-8')) > 1023:
                conflicts.setdefault(k, []).append('Repeatable comment cap; preserve existing text')
                name_edits.pop(int(k,16), None)
                type_edits.pop(int(k,16), None)
                continue
            comment = text
            inserted[k] = line
        if comment != old:
            updates[head] = comment

    for ea, tif in type_edits.items():
        if not t.apply_tinfo(ea, tif, t.TINFO_DEFINITE):
            raise ValueError(f'Type edit failed at {ea:08X}')
    for ea, role in name_edits.items():
        if not n.set_name(ea, role, n.SN_NOWARN):
            raise ValueError(f'Name edit failed at {ea:08X}')
    for ea, comment in updates.items():
        if not b.set_cmt(ea, comment, True) or b.get_cmt(ea, True) != comment:
            raise ValueError(f'Comment edit failed/truncated at {ea:08X}')
    after = snapshot()
    for k, state in before.items():
        head = int(state['head'],16)
        actual = after[k]
        if state['head'] != actual['head'] or actual['name'] != name_edits.get(head, state['name']):
            raise ValueError(f'Unexpected head/name change at {k}: {state} -> {actual}')
        if head not in type_edits and actual['type'] != state['type']:
            raise ValueError(f'Unplanned type change at {k}')
        if head in type_edits and actual['type'] != str(type_edits[head]):
            raise ValueError(f'Type edit did not read back at {k}')
        if actual['repeatable'] != updates.get(int(state['head'],16), state['repeatable']):
            raise ValueError(f'Unexpected comment change at {k}')
    return {'snapshot': after, 'skipped_edits': conflicts,
            'named': {key(ea): name for ea, name in name_edits.items()},
            'typed': {key(ea): str(tif) for ea, tif in type_edits.items()},
            'comment_heads_updated': len(updates), 'inserted_evidence': inserted}


def run(mode, db_arg, receipt_arg):
    import ida_auto
    import ida_loader as l
    import ida_nalt
    db = Path(l.get_path(l.PATH_TYPE_IDB)).resolve()
    path = Path(receipt_arg).resolve()
    private = db == PRIVATE
    if db != Path(db_arg).resolve() or db not in (PRIVATE, CANON.resolve()):
        raise ValueError(f'Wrong database {db}')
    if mode not in ('probe', 'apply', 'verify') or (mode == 'probe' and not private):
        raise ValueError(f'Invalid operation {mode} on {db}')
    prior = load(path) if mode == 'verify' else None
    if prior and prior['database'] != str(db):
        raise ValueError('Verify receipt database mismatch')
    before = digest(db)
    if before != (prior['db_sha256_after'] if prior else DB_PIN):
        raise ValueError(f'Database hash mismatch: {before}')
    ida_auto.auto_wait()
    if ida_nalt.retrieve_input_file_sha256().hex() != ELF_PIN or digest(ELF) != ELF_PIN:
        raise ValueError('ELF identity mismatch')
    load_trinity()
    plan = byte_plan()
    if mode == 'probe':
        dump(path, plan)
        print(f'Wave 4 probe: {len(plan["guards"])} verified original windows/anchors; {len(plan["excluded"])} rejected')
        return
    plan_path = path.with_name('wave4-plan.json')
    pinned = load(plan_path)
    if plan['excluded'] != pinned['excluded'] or plan['guards'] != pinned['guards'] or plan['omissions'] != pinned['omissions']:
        diff = [k for k in plan['guards'].keys() | pinned['guards'].keys() if plan['guards'].get(k) != pinned['guards'].get(k)]
        raise ValueError(f'Original-byte/mapping plan differs from private probe: {sorted(diff)}')
    if prior and prior['plan_sha256'] != digest(plan_path):
        raise ValueError('Plan digest mismatch')
    if mode == 'verify':
        s = annotate(plan, prior)
        dump(path.with_suffix('.verified.json'), {'db_sha256': before, 'database': str(db),
             'elf_sha256': ELF_PIN, 'plan_sha256': digest(plan_path), 'snapshot': s})
        print(f'Wave 4 fresh reopen: {len(s)} exact snapshots, names/comments/types/heads and ELF anchors')
    else:
        trial = None
        if not private:
            trial_path = path.with_name('wave4-trial.json')
            trial, check = load(trial_path), load(trial_path.with_suffix('.verified.json'))
            if (trial['db_sha256_before'] != before or trial['database'] != str(PRIVATE) or
                    check['database'] != str(PRIVATE) or trial['snapshot'] != check['snapshot'] or
                    trial['db_sha256_after'] != check['db_sha256'] or
                    trial['plan_sha256'] != check['plan_sha256'] or trial['plan_sha256'] != digest(plan_path)):
                raise ValueError('Canonical apply requires matching independently reopened trial')
        changes = annotate(plan)
        if trial and any(changes[k] != trial[k] for k in changes):
            raise ValueError('Canonical in-memory annotations diverged from verified private trial')
        if not l.save_database(str(db), 0):
            raise RuntimeError(f'Unable to save {db}')
        after = digest(db)
        if after == before:
            raise RuntimeError(f'IDA save did not replace packed file {db}; check .$$$ and locks')
        dump(path, {'database': str(db), 'db_sha256_before': before, 'db_sha256_after': after,
                    'elf_sha256': ELF_PIN, 'plan_sha256': digest(plan_path), **changes})
        print(f'Wave 4 applied: {len(changes["named"])} names, {len(changes["inserted_evidence"])} evidence lines, '
              f'{changes["comment_heads_updated"]} comments, {len(changes["typed"])} types; {after}')


if __name__ == '__main__':
    import traceback
    import ida_loader
    import ida_pro
    import idc
    status = 1
    try:
        run(*idc.ARGV[1:])
        status = 0
    except Exception:
        traceback.print_exc()
    finally:
        ida_loader.set_database_flag(ida_loader.DBFL_KILL)
        ida_pro.qexit(status)
