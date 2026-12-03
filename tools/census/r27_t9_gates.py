"""r27-t9 gate table generator: keyed roots / views witnessed in the r26 boot.
Reads target/ps5-menu-r26-witness.log.err (R25W lines) and writes target/census/r27-gates-t9.tsv."""
import re, sys, pathlib
ROOT = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else 'D:/SkylineVice')
log = (ROOT / 'target/ps5-menu-r26-witness.log.err').read_text(errors='replace')
HDR = 'pkg root site_elf function kind owner condition stock_evidence observed_or_static fix_status note'.split()
rows = []
def row(*a): rows.append(list(a))
RP = 'crates/skylinevice-arena-host/src/prim/startup_prim_keyedtarget.rs'
TF = 'crates/skylinevice-arena-host/src/prim/startup_prim_texfamily.rs'
pub = {}
for m in re.finditer(r'R25W pkg=g9 site=(\w+) tag=keyedroot_publish src=native ret=\w+ backing=(\w+) prior=(\w+) (\S+)', log):
    pub[m.group(1)] = (m.group(2), m.group(4))
keys = {m.group(1): m.group(2) for m in re.finditer(r'tag=texfamily_stock_return src=native ret=(\w+) which=0 caller_admitted=1 key=(\w+)', log)}
for s, (b, st) in sorted(pub.items()):
    row('t9', '01BC6540 keyed root', s, '01BC6540 CreateTextureRootRecord (key!=0 transient arm)',
        'native' if st == 'published' else 'owner-refusal', RP + ':root_publish_bridge (installer attach_ps5_prim_keyedroot.py @01BC6691)',
        'node_key + TextureRecipe::from_backing + vk_recipe accept the recipe', 'r26-witness log.err keyedroot_publish backing=%s key=%s %s' % (b, keys.get(s, '?'), st),
        'observed', 'closed' if st == 'published' else 'open', 'native image under the stock tag-2 backing; stock views resolve through the planner drain')
# views with deferred backings (reason lines) and the rest of backing_native=0 views
views = [(m.group(1), int(m.group(2)), m.group(3)) for m in re.finditer(r'tag=texfamily_stock_return src=native ret=(\w+) which=([124]) caller_admitted=(\d) backing_native=0', log)]
reason = {m.group(1): m.group(2) for m in re.finditer(r'tag=texfamily_view_stock_reason src=native ret=(\w+) which=\d reason=(\S+)', log)}
OWN = {
 '0532D915': ('0532D8E0 DEPTH_FACTORY of 0532D630 (B2-B5 transient 03/08)', 'post/startup_output/startup_transient_b2_b5.rs publish_record', 'log.err "retained B2-B5 transient 0N" x9 (lines 142-170): native image + attachment views published under the same backing', 'closed'),
 '01BC70E4': ('03868860 keyed sampled/color creator via 0649AA30 decoration worker', 'prim/startup_prim_keyedextra.rs publish_texture (SAMPLED_RETURNS 0649ABFF/AC45/AC8C)', 'no "keyedextra sampled .. left stock" line in log.err (0 refusals); success line was not traced: r27-t9 adds keyedextra_publish', 'closed'),
 '01BC86A9': ('03868860 keyed sampled/color creator via 0649AA30 decoration worker (01BC6FD0 -> 01BC84A0 view-set)', 'prim/startup_prim_keyedextra.rs publish_texture', 'same 03868860 backing as 01BC70E4 (01BC6FD0 builds aux views at 01BC70DF and the sampled set at 01BC712A from one rsi backing)', 'closed'),
 '041FDD5D': ('041FDD03 0386A690 key 00550046 flags C8 (depth + readable)', 'keyedtarget.rs vk_recipe (r27-t9 depth+0x80 lowering)', 'log.err line 1598 refusal in r26; lowered by r27-t9', 'closed'),
 '041FDD9A': ('041FDD03 0386A690 key 00550046 flags C8 (depth + readable)', 'keyedtarget.rs vk_recipe (r27-t9 depth+0x80 lowering)', 'reason=deferred-backing backing=0x1004170200 (gap between published 0x170180 and 0x170280 = this root)', 'closed'),
}
for ret, which, adm in views:
    fn = {1: '01BCA490 sampled view', 2: '01BCA250 depth view', 4: '01BC71C0 aux colour view'}[int(which)]
    if ret in OWN:
        creator, owner, ev, fs = OWN[ret]
        kind = 'stock-safe'
        note = 'deferred (transient) backing: stock queue arm; creator %s' % creator
    else:
        kind, owner, fs = 'stock-safe', TF + ' WHICH_SAMPLED_VIEW/WHICH_DEPTH_VIEW (deferred-backing -> STOCK)', 'closed'
        ev = 'log.err texfamily_stock_return which=%s backing_native=0 caller_admitted=%s%s' % (which, adm, (' reason=' + reason[ret]) if ret in reason else '')
        note = 'queue arm of a transient backing; creator is a keyed/bank owner covered in the r26-s3 table'
        if adm == '0':
            note = 'caller outside admitted set (existing arm / host replay)'
    row('t9', 'texfamily views', ret, fn, kind, owner, 'view of a deferred backing is queued, resolved by the planner drain from the native image', ev, 'observed', fs, note)
row('t9', '041FDD03', '041FDD08', '0386A690 keyed factory (depth+readable root)', 'owner-refusal', RP + ':vk_recipe', 'usage 0xC8: depth (0x40) with 0x80; old: ensure!(!depth) "storage depth root not lowered"',
    'log.err 1598 (r26) / r23d 941; stock rax=0x10042782f0, frames presented', 'observed', 'closed',
    'r27-t9: 0x80 on depth = readable-as-texture. Static proof: caller 041FDD03..041FDE02 builds only 01BCA490 sampled alias (0B9AABA8), 01BCA250 depth alias, two 01BC9780 plane selectors (+0x18=1,2); no 01BC71C0/storage view; consumers 009231B9/06333AF6 store the alias pointer in the +0x40 slot table. Depth now SAMPLED|DEPTH_STENCIL_ATTACHMENT, no STORAGE; shape-limited to usage subset 0xC8, 2D, 1 layer, 1 mip')
for site, fn, sem in (('009231B9', 'bind-slot installer (renderer fn containing 009231B9)', 'B3F46E8'), ('06333AF6', 'bind-slot installer (renderer fn containing 06333AF6)', 'B3F46E8')):
    row('t9', '041FDD03 alias consumer', site, fn, 'stock-safe', 'ELF only (CPU slot table)',
        'mov rcx,[0B9AABA8]; cmp/store [obj+idx*8+0x40]; or [obj+0x20],1<<(slot&3); 0092E0D0 releases the previous refcounted value',
        'static: 0B9AABA8 is the 01BCA490 sampled alias (041FDD6B). Slot value is a view-record pointer; the +0x40 table is the same one the sampled-wrapper installs (0092316E/06333A97, [wrapper+8]->+0x28) use; buffers/constants use +0x39c0', 'static', 'closed',
        'CPU bind only; read vs write of the descriptor is decided by the shader, and no UAV-kind record exists for this root. Slot word [B3F46E8] (idx<<2|sel) is runtime data: witness R25W 009231B9/06333AF6 if reached')
row('t9', '041FDD03 alias consumer', '009231B9/06333AF6', 'shader access of semantic B3F46E8', 'uncovered', 'none (GPU consumer not mapped)',
    'which technique samples/loads B3F46E8 and whether any stage stores to it', 'not reached in r26 (cdb hits 0); static only up to the slot table', 'static', 'open',
    'WITNESS: SKYLINEVICE_TRACE_WITNESS=1 cdb at 009231B9 and 06333AF6 recording [B3F46E8], rcx(alias), [alias+8], and selected technique; a shader store to it would make the depth lowering unsafe -> then twin R32_SFLOAT')
row('t9', 'borrowed page texture', '03005995', '01BCBCD0 borrowed texture backing', 'owner-refusal', TF + ':borrowed_texture_status', 'is_borrowed_texture_caller', 'r26-s3: cdb hit, no which=5 STOCK line (r26 witness log.err also none)', 'observed', 'open', 'conflict between cdb hit and trace; owner (t8 borrowed backings) decides; not a keyed root')
row('t9', 'colour picker', '0386B3CB', '0386A690 G4 key 000D000C', 'owner-refusal', 'sched/startup_row180_ph_g4.rs (unexpected G4 attachment shape)', 'log.err 2557: row 180 G4 keyed 0x0386b3cb left stock', 'log.err line 2557', 'observed', 'open', 'DELEGATED t10/s8: needs picker raster writes (0131810A->013191B0) and consumer FAC22BE4')
with open(ROOT / 'target/census/r27-gates-t9.tsv', 'w', newline='') as f:
    f.write('\t'.join(HDR) + '\n')
    for r in rows:
        f.write('\t'.join(x.replace('\t', ' ').replace('\n', ' ') for x in r) + '\n')
from collections import Counter
print(len(rows), Counter((r[4], r[9]) for r in rows))
