"""Byte-guarded ELF-VA batch consumed by ps5_boot_arena.py."""

_CODE = (
    (0x02F38D04, 'RegisterHairNamedScope825C49F7', '488d3d5d73fc08bef7495c82ba01000000b902000000e8a1000000', 'Cell 0x0BF00068, hash 825C49F7, kind 1, policy 2; return 0x02F38D1F.'),
    (0x02F38D1F, 'RegisterHairNamedScopeB3EECA53', '488d3d4a73fc08be53caeeb3ba02000000b901000000e886000000', 'Previous constructor return and second input: cell 0x0BF00070, hash B3EECA53, kind 2, policy 1; return 0x02F38D3A.'),
    (0x02F38D3A, 'RegisterHairNamedScopeB5534D20', '488d3d3773fc08be204d53b5ba02000000b902000000e86b000000', 'Previous constructor return and third input: cell 0x0BF00078, hash B5534D20, kind 2, policy 2; return 0x02F38D55.'),
    (0x02F38D55, 'ResetHairNamedScopeFlags', '66c7052273fc080000', 'Original third constructor continuation clears both scalar bytes at 0x0BF00080/81 with one word store.'),
    (0x02F38DC0, 'ConstructRetailNamedRecordRegistryShell', '554889e5415741564155', 'Shared stock CPU shell constructor, not hair-exclusive (LOD16 also calls it). The native hair cut matches five return-PC/output-cell pairs at 0x02F38E5A.'),
    (0x02F38E5A, 'SelectHairNamedScopeOwnership', '488b15af62480b', 'Stock freelist-head load after 0x58-byte shell initialization. Native cut admits only exact hair ret-PC and cell pairs, writes the hash, leaves guest completion address null, and rejoins 0x02F38EC5. Unrelated callers remain stock. Projection and retirement fixture coverage is not GPU use.'),
    (0x02F38EC5, 'CommitHairNamedScopeKindPolicy', '4488794888594949890e', 'Native hair path rejoins stock stores of kind at shell+0x48 and policy at +0x49, then stock publishes the shell and returns.'),
    (0x02F38ECC, 'PublishRetailNamedScopeShell', '49890e', 'Stock publication through the original output cell in R14.'),
    (0x0647CEB7, 'RegisterHairNamedScope082D9447', '488d3dca31a805be47942d08ba01000000b902000000e8eebeabfc', 'Cell 0x0BF00088, hash 082D9447, kind 1, policy 2; return 0x0647CED2.'),
    (0x0647CED2, 'RegisterHairNamedScopeE6338380', '488d3db731a805be808333e6ba02000000b901000000e8d3beabfc', 'Previous constructor return and fifth input: cell 0x0BF00090, hash E6338380, kind 2, policy 1; return 0x0647CEED.'),
    (0x0647CEED, 'ContinueAfterHairNamedScopes', 'bfc66d06b831f6', 'Executed fifth original return at PE RVA 0x0648CEED, target/ps5-menu-regular-ui-smh-empty.log:1454. This verifies startup passed the five registrations, not GPU consumption.'),
    (0x0647D258, 'ContinueAfterHairResolveRecipe', 'c5fb1205806a8103', 'Executed after hair_resolve CPU recipe publication (11 selectors, nine bindings), smh-empty.log:1467-1476. No draw or dispatch implied.'),
    (0x0647DEA8, 'ContinueHairRecipeStartup', '488d3d26587e03', 'Executed original recipe-path site, smh-empty.log:1481-1489; no GPU consumption established.'),
    (0x0647E175, 'PrepareHairRecipeBeforeSmhRegistry', 'bff98b2283be03000000', 'Executed hash 83228BF9 recipe setup, smh-empty.log:1494-1507, before the separate SMH registry producer.'),
    (0x0647E19C, 'CallInitializeRow180SmhRegistry', 'e87f9c4cfd', 'Stock calls 0x03947E20. Earlier patched stage rejected missing table with wrong PE offset; corrected stage published native empty registry (capacity 4000, wave=true) in target/ps5-menu-regular-ui-smh-pe.log:1489-1498. No nonempty dispatch or maintenance witnessed.'),
    (0x0647E1A1, 'ContinueAfterRow180SmhRegistry', '8b1de95dc904', 'Original continuation executed after native registry publication, smh-pe.log:1490-1498. No observation of stock registry execution.'),
    (0x041EBAE1, 'AllocateRetailSharedConfigOwner', 'bf28000000e815fce7fb', 'Static 0x28-byte object allocation, then base initializer 0x038E6B00 before the store at 0x041EBAFD. This upstream producer is not SMH-exclusive.'),
    (0x038E6B00, 'InitializeRetailSharedConfigOwnerBase', '554889e5488d057d3cad06', 'Static initializer clears buckets pointer +0x08, count +0x10 and geometry pointer +0x20 before upstream publication. Not proof of who inserts a particular key.'),
    (0x041EBAFD, 'PublishRetailSharedConfigOwner', '48891d04db5a0a', 'Static direct writer of 0x0E799608: publishes RBX after base initialization, before derived vptr store and later +0x20 assignment. SMH reads the table on the owner itself.'),
    (0x06F67830, 'ClearRetailSharedConfigOwner', '488905d11d8307', 'Static clear of 0x0E799608 after conditional virtual release at 0x06F67819 and XOR EAX,EAX. Not the absent-key route.'),
    (0x03947E20, 'InitializeRetailSmhRegistry', '554889e5415741564155', 'Stock SMH registry initializer; builds sized instance pool then reads its capacity and sizes alias bank. Only the replacement was witnessed in the repaired Windows run.'),
    (0x03947E4A, 'CallBuildRetailSmhSizedPool', 'e811f7ffff', 'Static call from registry initializer into pool producer 0x03947560.'),
    (0x03947560, 'BuildRetailSmhSizedInstancePool', '554889e5415741564154', 'Stock producer reads configuration key EC72813F with initial/default count 1 (valid table missing key or value -1) and publishes an instance pool. Null owner is not a default and this stock path was not executed in the native witness.'),
    (0x0394756B, 'LoadRetailSmhSizingConfigOwner', '488b059620e50a', 'Stock RIP read of 0x0E799608, not its +0x20 geometry subobject. PE bridge must use its own VA-to-RVA conversion (+0x10000 here).'),
    (0x03947577, 'ReadRetailSmhSizingConfigBucketCount', '8b481085c97432', 'Stock immediately dereferences owner+0x10 (u32 bucket count) without testing the owner for null. A valid count of zero goes to default capacity one.'),
    (0x0394757E, 'LoadRetailSmhSizingConfigBuckets', '488b7008b83f8172ec31d2f7f1', 'A nonzero count selects owner+8 bucket vector and EC72813F modulo count. Null selected node means no key; null vector with positive count is not legitimate input.'),
    (0x03947594, 'MatchRetailSmhSizingConfigKey', '81383f8172ec7406488b4008', 'Stock node u32 key at +0, i32 value at +4, next pointer at +8. Follows the bucket chain on mismatch.'),
    (0x039475A2, 'ReadRetailSmhSizingConfigValue', '8b4004bb0100000083f8ff0f45d8', 'Stock uses configured i32 except sentinel -1, which retains initial capacity 1. Capacity 4000 was reported by the repaired native bridge, not by executing this instruction.'),
    (0x039475F6, 'ScaleRetailSmhPoolStorage', '69f318020000ba400000', 'Static stock request: capacity times 0x218 bytes, 0x40 alignment; not the active instance count.'),
    (0x0394762C, 'PublishRetailSmhStockInstancePool', '4c893d55edd20a', 'Static stock pool-object publication at 0x0E676388. Native registry does not manufacture this guest pointer.'),
    (0x03947E4F, 'ReadRetailSmhStockPoolForAliasSizing', '488b0532e5d20a', 'Static stock reader uses pool capacity at +0x0C plus 1000 for alias sizing.'),
    (0x0626E6F1, 'ReadSmhPoolCapacityEvenWhenEmpty', '8b400c3d002000000f42c8', 'Static maintenance reads +0x0C capacity even with zero active instances; caps it at 0x2000 for scratch sizing. Not reached in smh-pe.log.'),
    (0x0647E376, 'CallBuildHairExtentResourceBank', 'e875b5c3fd', 'Executed first tail call in smh-pe.log:1503-1511; entered stock 0x040B98F0 and hit 0x0135E49C, with 0x040B9A9F and 0x0647E37B on stack.'),
    (0x0647E37B, 'ContinueAfterHairExtentResourceBank', '4889df', 'Stacked stock return in smh-pe.log:1536, not executed; first tail stopped on the raw-view descriptor assertion.'),
    (0x0647E37E, 'CallBuildHairKeyBanksAndGlobalBuffers', 'e85db27002', 'Static second tail to 0x08B895E0; not hit in smh-pe.log.'),
    (0x040B98F0, 'BuildHairExtentResourceBank', '554889e5415741564155', 'Shared producer entered from row 180 at 0x0647E376; fault during +0x28 raw-view creation before publication. Shared mode-zero caller is separate; see docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x040B9A9A, 'CallBuildHairExtentSmallRawAlias', 'e8a1402afd', 'Stock call to shared 0x0135DB40 for the 64-element x 4-byte root full-range raw alias. Reached via first tail in smh-pe.log:1523-1536.'),
    (0x040B9A9F, 'ContinueAfterHairExtentSmallRawAlias', '488b7d98', 'Stacked return (PE RVA 0x040C9A9F) in smh-pe.log:1534; not executed. Alias publication at 0x040B9AAF likewise not witnessed.'),
    (0x0135E49C, 'AssertRetailRawViewDescriptorFailure', 'cd414531e4', 'Also observed from the hair first tail in smh-pe.log:1523-1536. Stacked 0x040B9A9F ties this shared raw-view failure to the active hair call, not a completed tail or null-root inference.'),
    (0x08B895E0, 'BuildHairKeyBanksAndGlobalBuffers', '554889e5415741564155', 'Static second tail builds three key banks and two global buffer/view pairs. Not reached in repaired SMH trace.'),
)
HAIR_SMH_FINDINGS = {ea: (name, bytes.fromhex(raw), note) for ea, name, raw, note in _CODE}

_DATA = (
    (0x0BF00068, 0x02F38D04, 7, 'g_hairNamedScope825C49F7', 'Published named shell, kind 1 policy 2.'),
    (0x0BF00070, 0x02F38D1F, 7, 'g_hairNamedScopeB3EECA53', 'Published named shell, kind 2 policy 1.'),
    (0x0BF00078, 0x02F38D3A, 7, 'g_hairNamedScopeB5534D20', 'Published named shell, kind 2 policy 2.'),
    (0x0BF00080, 0x02F38D55, 9, 'g_hairNamedScopeFlags', 'Adjacent scalar bytes 0x0BF00080/81, cleared together after the first three scope constructors.'),
    (0x0BF00088, 0x0647CEB7, 7, 'g_hairNamedScope082D9447', 'Published named shell, kind 1 policy 2.'),
    (0x0BF00090, 0x0647CED2, 7, 'g_hairNamedScopeE6338380', 'Published named shell, kind 2 policy 1.'),
    (0x0E799608, 0x0394756B, 7, 'RetailSharedConfigOwnerForSmhSizing', 'Preserve existing geometry-owner name. Stock upstream publish at 0x041EBAFD, clear at 0x06F67830. SMH uses same owner bucket vector +0x08 and count +0x10; does not follow geometry pointer +0x20.'),
    (0x0E676388, 0x0394762C, 7, 'g_retailSmhStockInstancePool', 'Original stock pool object, whose +0x0C is capacity, separate from active count. No guest pool pointer fabricated by native registry.'),
)
HAIR_SMH_DATA_FINDINGS = {
    ea: (ref, HAIR_SMH_FINDINGS[ref][1][:size], 3, name, note)
    for ea, ref, size, name, note in _DATA
}
