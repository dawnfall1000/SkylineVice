"""r40-g1: re-judge the open pkg v3 rows of the master gate census.

GPU-free and title-free. Reads target/census/r24-gates-master.tsv, keeps the open v3 rows
(map_gate semantics), drops the per-frame terrain / compression rows owned by r39-f2
(0354xxxx, 03745xxx/03746xxx, 02BB7577), and writes one row per remaining input row with
the same merge key (root, site_elf, function, condition) to target/census/r40-gates-g1.tsv.

Evidence (static unless stated; details in target/handoff-r40-g1.md):
  * stock ELF _decomp/ps5-retail/eboot.elf, RIP-relative writer scans and E8/E9 caller scans
    (target/wk-r40-g1/{xrefs,writers,callers,ptrrefs}.py);
  * installer patch windows of the restructure/r21 stage (census_join.Stage, wk-r40-g1/win.py);
  * forward walks to depth 8 with tools/census/r36_c1_row181_walk.py plus a sink reach over
    AGC imports 08F68D80..08F69300, direct memory 08F669F0/08F66A10 and the legacy descriptor
    pool 0011FFF0 / 025D1FC0 / 025D21D0 (wk-r40-g1/sinkpath.py, walk181.tsv, walk189.tsv);
  * the r34-witness-b boot (189 regular frames; ps5-menu-r34-witness-b.log.err and
    census/r25-witness-values-r34-witness-b.tsv);
  * sibling tables r37-gates-d1/d3/d4/d5 and r39-gates-f3 for shared sites.

Usage: py -3.12 -I tools/census/r40_g1_gates.py [master.tsv] [out.tsv]
"""
import csv
import re
import sys
from pathlib import Path

MASTER = Path(sys.argv[1] if len(sys.argv) > 1 else 'D:/SkylineVice/target/census/r24-gates-master.tsv')
OUT = Path(sys.argv[2] if len(sys.argv) > 2 else 'D:/SkylineVice/target/census/r40-gates-g1.tsv')
COLS = ['pkg', 'root', 'site_elf', 'function', 'kind', 'owner', 'condition', 'stock_evidence',
        'observed_or_static', 'fix_status', 'note', 'reached_on_menu']

R34B = 'r34-witness-b (189 regular frames, no typed refusal line in .log.err)'
SHADER_BANK = ('every AGC import it reaches goes through the CPU shader bank 0851E830 -> 08514DC0 '
               '(sceAgc shader/state helpers, closed stock-safe in r37-d3)')


def walk(n_fn, n_ind, extra=''):
    return (f'static depth-8 walk (wk-r40-g1/walk181|189.tsv): {n_fn} functions, no unowned AGC, '
            f'direct-memory or legacy-pool sink{extra}; {n_ind} unhooked indirect frontiers remain')


# site_elf -> (fix_status, kind or None, observed_or_static, note)
D = {
    # ---------------------------------------------------------------- frame begin / scheduler
    '0x06F684EA': ('witness', None, 'static+observed',
        '06F684C0 has no direct caller and no data pointer; its only reference is the address store '
        'lea 0627E027 (task node {+0=0, +8=fn} in 0627DE50). Any caller of 0318C870 other than the two '
        'admitted returns (0114C928 regular, 06F74C55 startup) takes the inner_dispatch UD2 '
        '(attach_ps5_arena.py frame_begin). r34-b: alternate_frame_setup_caller armed-silent for 189 '
        'frames. Witness: first R25W g2 alternate_frame_setup_caller (06F684EA) and the queue that '
        'scheduled 0627E027.'),
    '0x01988913': ('closed', 'native', 'static+observed',
        'Unreachable under the native device owner. The prior-marker arm needs a nonnull GPU timer '
        'record [E7BB960+0x268+8*idx]; that table (E7BBBC8..E7BBBE0) is written only at 0851AACE/'
        '0851AC6C/0851AE08/0851AFA4 inside InitializeAgcDeviceState 08517CA0, whose sole call 0854399C '
        'is rerouted (attach_ps5_arena.py DEVICE_STAGE_CALL). begin_owned_frame re-checks the table and '
        'E7BBBBC..E7BBC08 every frame (unexpected legacy frame publication); the stage also stamps a '
        'UD2 at 01988913. ' + R34B + '.'),
    '0x01988A1C': ('witness', None, 'static+observed',
        'E384150 is a packed console submission ledger: producers add through the context pointer '
        'ctx+0x12118 (=&E384150, stored by the replaced device init at 0851BEE2), drains are the '
        'CAS loops 0009CFB0/000A8C28/000B38D6/002F9152/011F78FD/01316B1F/01317165/01988A1C. '
        'begin_owned_frame refuses bits 8..23 with the packed value and E6B6668. ' + R34B + '. '
        'Witness: the first "unported frame submission accounting: E384150=..." line and the producer '
        'context (ctx+0x12118) that added to it.'),
    '0x08521D23': ('closed', 'native', 'static+observed',
        'Unreachable under the native device owner: the profiling arm needs E3BEB40 bit 0, whose only '
        'code writer is 0851C3A6 inside the rerouted InitializeAgcDeviceState 08517CA0. Both '
        'begin_owned_frame and finish_written_primary ensure E3BEB40==0 each frame. r34-b '
        'regular_begin_result samples: w3BEB40=0 on all 32 lines.'),
    '0x019893E3': ('closed', 'native', 'static+observed',
        'Native: startup_output.rs sweep_transient_pool_locks reproduces 019893B6..019893FD exactly '
        '(lock/unlock each 0x50-byte pool header 0..[E3D1F28] with the title lock 1050/1000) when '
        'E384158==1. E384158 has two code writers only: 0852FAC6 (0) and 08530BEA (1), so the >1 '
        'refusal cannot be met. ' + R34B + '.'),
    '0x0198873E': ('closed', None, 'static+observed',
        'Unreachable: the arm needs mode [E7BBB13] in mask 0x3FB9E; its only writer 040D2AFD stores 0 '
        '(eax cleared at 040D2AE3) and bit 0 of 0x3FB9E is clear, so 01988728 always jumps to '
        '0198885E. begin_owned_frame also refuses E7BBB13!=0 each frame; the stage UD2 at 0198873E '
        'stays as the trap. ' + R34B + '.'),
    '0x0318CA69': ('witness', None, 'static+observed',
        'Validator (skylinevice_validate_frame_scheduler) refuses A3E9CC0!=0 or E3F5374==29A5EE15. '
        'A3E9CC0 has no code writer (7766 compare/load references only) and no RELA entry. E3F5374 '
        'has one code writer, 08BD2DD7 in thread entry 08BD10E0 (created at 08BD0FF0 under byte '
        '[0E0EDB90]). ' + R34B + '. Witness: R25W g1 frame_marker_magic_store (08BD2DD7) eax, or '
        'the first "unported frame marker or weak callback is enabled" line.'),
    '0x0318D74E': ('witness', None, 'static+observed',
        'Transition requests: E7BB610 is written by 08D57AD0 (request 4; registered at 037D4862 with '
        'hash 52AE9CFF) and 08D52DC0 (vtable slot RELA A3EB780); E7BB5B0 by the scheduler itself '
        '(0318D703/0318D757) and 08D55EB0 (called 0318D766/0318D99D). The validator refuses '
        'E7BB5B0!=0 with "unported scheduler transition or epoch resource is pending"; stage UD2 at '
        '0318D74E/0318D712. ' + R34B + '. Witness: R25W g1 scheduler_transition_request (08D57AD0: '
        'mode, caller, E7BB5B0/E7BB610/E7BB7A0..B8) or the refusal line.'),
    '0x08D57CC0': ('witness', None, 'static+observed',
        'Epoch pair E7BB7A0+16*(epoch&1) is written only by 08D52DC0 (vmovups init), 08D57AD0 '
        '(transition request), 08D57CC0 (this release) and 08D57F31. Validator refuses a nonnull '
        'pair word each frame. ' + R34B + '. Witness: R25W g1 scheduler_transition_request (pair '
        'words) and the first validator refusal.'),
    '0x0318D693': ('witness', None, 'static+observed',
        'Queue C376C20+1F48*j: writer 014CCE49 (014CCE00 <- row 180 064D7FC6) plus enqueuer leas '
        '003B4A9D/0653F06A/0653FC5E; native bind_roots refuses E6B6FEC!=0 and the stage UD2 at '
        '0318D693 stays. r34-b: pending_frame_compute armed-silent for 189 frames. Witness: first '
        'R25W g2 pending_frame_compute with the queue count.'),
    '0x0318D908': ('witness', None, 'static+observed',
        'Selector BF02F8C is written by 017526B0 (called from the regular callback at 0113BDA1) and '
        '01750E10 (tail from 0627A1A3); native bind_roots refuses BF02F8C>1, stage UD2 at 0318D908. '
        'r34-b: selected_late_frame_copy armed-silent for 189 frames. Witness: first R25W g2 '
        'selected_late_frame_copy (BF02F8C, byte at BF01080+(1-index)*F5C, size +F58).'),
    '0x0318D8D9': ('witness', None, 'static+observed',
        'Pop arm needs E3F5374==29A5EE15; same single writer 08BD2DD7 as 0318CA69 and the same '
        'validator refusal. Stage UD2 at 0318D8D9. ' + R34B + '. Witness: R25W g1 '
        'frame_marker_magic_store (08BD2DD7).'),
    '0x02DE7CD6': ('witness', None, 'static+observed',
        'Native pump DeferredReleases::run (abi/startup_frame_end_deferred.rs) drains the ring and '
        'calls slot 2 of each object after the previous recording fence; it only checks the slot '
        'enters retail text. r34-b: deferred_release_run released=0 for runs 1..128 (189 frames). '
        'Witness: first R25W g1 deferred_release_object (vtable/slot2) and R25W g1 '
        'deferred_release_enqueue (02235900 caller/object).'),
    # ---------------------------------------------------------------- row 181 conditional paths
    '00573507': ('witness', None, 'static',
        '00573500 is a 3-instruction member-pointer trampoline (rax=[rdi]; edi=esi; esi=edx; jmp rax); '
        'the target is data and cannot be resolved statically. Row 181 was not reached in r34-b (stop '
        'at the vertex owner, fixed by r36-c1). Witness: first R25W v3 index_member_dispatch target.'),
    '0299DC8F': ('closed', 'native', 'static',
        'Call 0299DC8F -> 01BCBCD0, whose texfamily primitive cut at 01BCBCD8 (attach_ps5_arena) '
        'claims by engine shape and replays stock otherwise (same disposition as the 01BCBCD0 '
        'callers closed native in r37-d1). The 0x80808080 seed is CPU data the owner uploads.'),
    '059AD9B5': ('witness', None, 'static',
        'Tail jmp to 00A6BE20: ' + walk(1948, 2196) + '. Witness: first R25W v3 '
        'optional_mode0_worker (059AD9B5).'),
    '05B9A335': ('witness', None, 'static',
        'Call -> 029A3630: ' + walk(41, 24, '; its only console-facing callee is the texfamily '
        'primitive 01BCBCD0 (native cut)') + '. r39-f3: return-word admissions of this caller not '
        'cross-checked. Witness: first R25W v3 ped_late_setup (+_ret).'),
    '0608ACE8': ('witness', None, 'static',
        'Call -> 02D616B0: ' + walk(344, 584, '; ' + SHADER_BANK) + '. Witness: first R25W v3 '
        'config_seeded_buffers (+_ret).'),
    '0608B345': ('closed', None, 'static',
        'Call -> 021D14A0, the row-180 streaming drain: r37-d1 proved every console use under it '
        '(01963F50 r14 uses) sits behind gate 01964807..01964822, which needs the TLS renderer-context '
        'owner to equal a fresh local stack copy (false). ' + walk(2136, 2507) + '.'),
    '0650CC2D': ('closed', 'native', 'static',
        'Call -> 041CC8A0 (water view/image bank): r39-f3 served-static (startup_row181_river.rs / '
        'startup_row181_rest.rs water_* + texfamily claim the water tiles); ' + SHADER_BANK + '.'),
    '0650CF76': ('witness', None, 'static',
        'Call -> 062E5710: ' + walk(233, 378, '; ' + SHADER_BANK + ' via the effect lookup 03948FC0 '
        '(native cut)') + '. r39-f3: closed iff every water effect name is mounted. Witness: effect '
        'names requested at 03948FC0 from 062E586D (effect registry refusal names them).'),
    '0650DA4B': ('witness', None, 'static',
        'Call -> 062C7830: ' + walk(114, 217, '; ' + SHADER_BANK + ' via 03948FC0 (native cut)') +
        '. Witness: effect names requested at 03948FC0 from 062C78E9.'),
    '0699CB1C': ('witness', None, 'static',
        'Call -> 03708090: ' + walk(184, 290) + '. Witness: first R25W v3 shared_asset_init (+_ret).'),
    '080F9CEB': ('witness', None, 'static',
        'Call -> 07CF92B0: ' + walk(198, 294) + '. Witness: first R25W v3 '
        'config_resource_materialization (+_ret).'),
    '01183C1C': ('witness', None, 'static',
        'Getter: mov rax,[BF1B038]; ret (01183C1C..01183C23). CPU pointer only; the gate is the first '
        'sampled-record consumer of +0x28. Witness: immediate caller/return chain of 01183C1C.'),
    '0643DBAE': ('witness', None, 'static',
        'Call -> 0252DC90 (render-configuration intern, entry cut 0252DC90 -> startup_row180_intern_alt). '
        'r36-c1 closed the terrain warmup scalar guard 0643DB84 (matches stock). The interner refuses '
        'an unregistered key[0] pass. Witness: R25W v3 terrain_interner_key (+_ret) key qwords.'),
    # ---------------------------------------------------------------- frame end / output
    '0x0852232E': ('closed', 'native', 'static+observed',
        'Native changed-rate owner: finish_written_primary -> RegularPacing::after_present -> '
        'RendererOutput::set_flip_rate admits any decoded rate 0..=4 with an 8..140 ms period on the '
        'logical 60 Hz basis (r28-u9); the stock call 0852232E is stamped UD2 as unreachable. r34-b: '
        '"armed Vulkan FIFO relative presentation timing ... rate 2, interval 33333 us". A changed '
        'rate logs R25W c1 regular_flip_rate with the host result.'),
    'renderer_output.rs:526': ('closed', 'native', 'static',
        'Superseded: abandon_primary (renderer_output.rs:550) now discards the recording and recycles '
        'the unsubmitted acquire through FrameOutput::recycle_unsubmitted (WSI-only submit); the '
        'output generation is no longer retired, and begin polls poll_abandoned_primary before the '
        'next frame. Failure path only (after another typed refusal, each its own row).'),
    '0x02235915': ('witness', None, 'static',
        'Inside the generic enqueue 02235900 (13 direct callers). Objects reach the ring drained '
        'natively at 02DE7CB0; r34-b released=0. Witness: R25W g1 deferred_release_enqueue (caller, '
        'object, vtable) then deferred_release_object (slot 2).'),
    '0x02236186': ('witness', None, 'static',
        'Inline enqueue in 02235BC0 (single caller 0627A179). Same ring and witness as 02235915: '
        'deferred_release_object (vtable/slot2) at the first nonnull entry.'),
    '0x0530ACE5': ('witness', None, 'static',
        'Inline enqueue in 0530ACA0 (callers 04117649, 06F66435). Same ring; witness '
        'deferred_release_object at the first nonnull entry.'),
    '0x0113D5B5': ('witness', None, 'static+observed',
        'Stock drain 02DE7C10 runs the same CPU ring callbacks the native pump runs; finish_written_'
        'primary refuses an outstanding stock submit stamp (stamp_ring_is_native). r34-b released=0. '
        'Witness: deferred_release_object at the first nonnull entry.'),
    '0x0113E135': ('witness', None, 'static+observed',
        'As 0113D5B5 (stock drain 02DE7C10, same ring). Witness: deferred_release_object.'),
    '0x064DAAD3': ('witness', None, 'static+observed',
        'As 0113D5B5 (stock drain 02DE7C10, same ring). Witness: deferred_release_object.'),
    '0x0852FA75': ('witness', None, 'static+observed',
        'As 0113D5B5 (stock drain 02DE7C10, same ring). Witness: deferred_release_object.'),
    '0x08522217': ('witness', None, 'static+observed',
        'Native host label gate (sv-frame startup_sync_owner.rs) waits for the guest label with a 10 s '
        'watchdog. ' + R34B + ': no host gate timeout or bypass line. Witness: first host-gate timeout '
        'line (site, context, address, compare/reference/current).'),
    '0x000B46E5': ('witness', None, 'static',
        'Patched (attach_ps5_cmd_recorders window 000B46E5); raw DCB span is guarded when reached via an '
        'unclaimed caller. r39-f3: one rollover/submit gate (000B44E0 family). Witness: '
        'unclaimed caller and nonzero span at the guard.'),
    '0x00253BA5': ('witness', None, 'static',
        'ACB call site patched (attach_ps5_acb_sites / sync_primitives window); stock replay until '
        'sv_frame acb_native is on. r37-d2 named the capture (03C5E14E key / 0022D871 context). '
        'Witness: first ACB site hit with lane, span and context.'),
    '0x00253BC0': ('witness', None, 'static', 'As 00253BA5 (ACB acquire-memory site, patched window).'),
    '0x00265D2C': ('witness', None, 'static', 'ACB label wait site (patched window): witness ctx, [job+0x50], '
                   'compare/reference/current and the writer PC at the first hit.'),
    '0x024A01BA': ('witness', None, 'static', 'As 00265D2C (ACB label wait, patched window).'),
    '0x0315F053': ('witness', None, 'static', 'As 00265D2C (ACB label wait, patched window).'),
    '0x032366E1': ('witness', None, 'static', 'As 00265D2C (ACB label wait, patched window).'),
    '0x08BC0FF7': ('witness', None, 'static', 'As 00253BA5 (mode-0 child ACB submit, patched window).'),
    '0x0634E710': ('witness', None, 'static',
        'Encoder entry hooked (ENCODER_ENTRY, attach_ps5_acb_sites); fail-closed when the native ACB '
        'stream is armed. Witness: scheduled pass table and pipeline index at the first hit.'),
    # ---------------------------------------------------------------- regular begin tail
    '0113CC76': ('witness', None, 'static+observed',
        'Alternate arm still UD2 (attach_ps5_arena guard). Same disposition as r37-d4 0113CC76/0113CCEE: '
        'read [E7BBAAC]/[E7BBBB4]/[A3E9CC0] and R13/R14 at the first branch into this arm.'),
    '0113CCEE': ('witness', None, 'static+observed', 'As 0113CC76 (r37-d4).'),
    '0113D49E/D4BE': ('closed', 'native', 'static+observed',
        'r37-d4: the null-UI rebind is an explicit installed cut (0113D49E and 0113D4B7 patch windows), '
        'not a guard; r34-b regular frames passed the tail.'),
    '0113D77D/D797': ('closed', 'native', 'static+observed',
        'r37-d4: 0113D77B now calls the primary-token bridge and rejoins 0113D782 (native SDR primary '
        'fallback); 0113D797 keeps its UD2 only for the HDR/secondary inputs that r37-d4 tracks as '
        'separate witnesses.'),
    # ---------------------------------------------------------------- C25 post admission
    '000B5631': ('witness', None, 'static+observed',
        'Native owner skylinevice_c25_post_admission bails with a typed message when the active '
        'emitter count is nonzero. r34-b: c25_post_admission src=native bank=0 active=0 pending=0 '
        'armed=0 (one class line in 189 frames); stock menu-x1 has no CbDispatch return into 000B55E0. '
        'Witness: the first "C25 active emitter simulation not lowered" line.'),
    '000B561C': ('witness', None, 'static+observed', 'Same gate as 000B5631 (owner cut at 000B561C).'),
}
for s in ('000B563F', '000B5657/56A5/56E5', '000B5767..57E5', '000B5888', '000B5897..590B',
          '000B5921..5A88', '000B5A98..5B23', '000B5C06', '000B5CD0', '000B5D42/5D9B/5FEE', '000B5E2C',
          '000B6598/6663/66DC/67A2 (+6C18..6E35, 70CA..7224)', '000B75EE/7645',
          '000B76CB/77A9/77CA/783D/7851', '000B7988..8037', '000B80EF..81CC'):
    D[s] = ('closed', None, 'static',
            'Unreachable natively: the C25 owner cut at 000B561C has no stock continuation '
            '(attach_ps5_c25_post_admission.py) and resumes only at the cookie epilogue 000B83A8; the '
            'active arm is the single typed refusal of row 000B5631.')
D['000B83A3 (pre)'] = ('witness', None, 'static+observed',
    'Native zero-arm upload refuses a nonzero ctx+1E690 deferred count (u2 owns the drain). r34-b: '
    'upload never armed (pending=0 armed=0). Witness: first "C25 constant upload with N pending '
    'deferred renderer operations" line.')
for s in ('002572B1', '0091D17A', '0092C760', '0092EFD9', '0167081B', '0211812F', '0571ABAE/0571BE27'):
    D[s] = ('witness', None, 'static',
            'Consumer of the C25 roots; the G5 owner keeps the guest cells null and its status guards '
            'trap if reached (attach_ps5_row180_ph_g5). Witness: first G5 status refusal naming this '
            'reader, with the root cell.')
# ---------------------------------------------------------------- mip generation (same as r37-d5)
for s in ('01985A41/01986435', '02D745F2', '0198800E/01988389', 'mipgen filter'):
    D[s] = ('witness', None, 'static', 'Same disposition as r37-d5: witness the first mip call fields '
            '(usage, extent, type, mips, kernel hash) and the tracked producer of the base image.')
# ---------------------------------------------------------------- rows 188/189/252
D['03180380: 031827B3/0318283A/03182887'] = ('witness', None, 'static',
    'Hit-detection block runs only with a nonzero item count [CDA4394]; producers are gameplay. '
    'Witness: R25W v3 decal_hit_pass_gate (gate cell, item count, roots).')
D['03182954'] = ('witness', None, 'static', 'Dominated by the item-count gate above; named UD2 '
                 '(decals_native). Witness: nonzero decal_hit_pass_gate count.')
D['02F9224F'] = ('witness', None, 'static', 'Named UD2 (decals_native); closing the selector moves the '
                 'stop to 02F9266D. Witness: first hit (r39-f3).')
D['0852FEF2'] = ('witness', None, 'static', 'As r36-c2/r37-d4: typed STATUS_REJECT names the failing row; '
                 'witness R25W y4 row252_first_drain slot/rows/count.')
D['0113C94A|0113CA72|0113CABF|0113CE58|0113CE9B|0113D3DA|0113D41B|0113D45C|0113D7F0|0113D839|0113DA65'] = (
    'closed', 'native', 'static+observed',
    'Each site closed individually in r37-d4 (installed CB41 reads the selected color and resolves the '
    'primary token plus scene depth; D77B/D4B7/D1FC are explicit cuts). r34-b mode1_reader samples at '
    '0113CABF/CE58/CE9B/D3DA/D41B/D45C/DA65 observed (mode 0).')
for s in ('00090804', '000908C4', '0009091D', '000909C5', '00090B38', '00090B42', '0196DAF4'):
    D[s] = ('witness', None, 'static+observed',
            'Raw packet sites inside 00090520 (268 direct callers, entry not cut). r34-b: '
            'transient_shader_constant_record armed-silent at all seven sites for 189 frames, so the '
            'regular-frame callers are already native. Witness: first hit with caller return and ctx.')
D['00120016'] = ('witness', None, 'static',
    'Inside the legacy pool pop 0011FFF0; the PC runtime never initialises 0E3BEC80 (INT 41 at '
    '00120072). Callers: 0148C511 (0148C4D0 <- 014A2AA0), 025D1FD3, 025D21F9. Witness: R25W g1 '
    'legacy_pool_pop caller (first hit) and the INT 41 return chain.')
D['025D1FD3'] = ('witness', None, 'static',
    'Pool pop inside the buffer V# encoder 025D1FC0(aux, root, &{first,count,stride}). Live caller '
    '025D1F8D (stage 03C66630 -> 0299EF10 -> 0299F25D -> 025D6CE0 -> 025D1EF0, aux vtable 0A295F50); the '
    'other caller 08530979 is inside the row-252 body that startup_row252_placement replaces. The '
    'only unowned console sink of the row-189 stages within depth 8. Witness: R25W g1 '
    'pool_buffer_view_encode (aux, root fields, recipe). Next cut: a native alias at 025D1FC0 keyed by '
    'the aux record (ViewOwner, as startup_rawview_pool 01375960) once readers of aux+0x18 are mapped.')
D['025D21F9'] = ('witness', None, 'static',
    'Pool pop inside the typed/raw V# encoder 025D21D0. Live caller 025D20ED (stage 03C59DE0 via '
    '03C5A233 -> 025D2340 -> 025D2431 and 03C5A265 -> 025D2050); 085309DC is replaced by the row-252 '
    'placement. Witness: R25W g1 pool_typed_view_encode. Next cut as 025D1FD3.')
D['00C959E4'] = ('closed', None, 'static',
    'Tail jmp to 08516B20: CPU-only list maintenance under the title lock (unlinks pending nodes of '
    'the object [rdi+0x28] from the 0x50-byte pool lists at [0E3D1F08] and returns them to the free '
    'list; no console write, no AGC call). The only consumer of those lists is the row-252 drain '
    'replaced by startup_row252_placement. Consistent with r37-d1 (08516B6A closed).')
D['08516B6A'] = ('closed', None, 'static', 'Inside 08516B20: CPU list walk (see 00C959E4); r37-d1 closed '
                 'the same site.')
D['08516BB1'] = ('closed', None, 'static', 'Inside 08516B20: CPU free-list return (see 00C959E4).')
D['01BCDFC7'] = ('closed', None, 'static',
    'Tail jmp to 0852E140: CPU unlink from the [0E3D1F08] lists plus 01BCBAB0 (entry cut, native '
    'texfamily/rawview release) and 003A4CA0 (free). r37-d1 closed 0852E176 on the same grounds '
    '(consumer is the native row-252 drain).')
D['0852E176'] = ('closed', None, 'static', 'Inside 0852E140 (see 01BCDFC7); r37-d1 closed this site.')
D['0852E1BD'] = ('closed', None, 'static', 'Inside 0852E140 (see 01BCDFC7).')
D['0275054C'] = ('closed', 'native', 'static',
    'Call -> 01BCBCD0 texfamily primitive (cut at 01BCBCD8); reached only from mode-8 0274FF50. Same '
    'disposition as 0299DC8F.')
D['03C5993D'] = ('witness', None, 'static', 'As r37-d2: capture cell BE44D58 / hash D1C493E9 / kind 1 / '
                 'policy 2 at the first call; 02F38DC0 registry pool base E3BEF00.')
D['03C59958'] = ('witness', None, 'static', 'As r37-d2: capture cell BE44D60 / hash 8EFB512F / kind 2 / '
                 'policy 1 at the first call.')
D['06415823'] = ('witness', None, 'static', 'As r37-d2 (CFG block 064157DF capture at 06415823/06415828).')
D['06415855'] = ('witness', None, 'static', 'As r37-d2 (capture at 06415855/0641585A).')
D['03C5E790 scheduling'] = ('witness', None, 'static',
    'Scheduling order, not a console gate: row 189 starts after rows 188 and 181 retire. Witness: '
    'R25W g8 skeleton_init_mode (03C5E790) after the first row-181 completion.')
D['0654D2A0'] = ('closed', 'native', 'observed',
    'r34-b: terrain_prebuild_mount observed (tid 68a0, rax=1 at 0654D2A5) and .log.err has no '
    '"terrain pipeline prebuild refused" line after "full FXDB mounted"; prebuild publishes the Bank '
    '(startup_row181_terrain_compute.rs prebuild) or logs that refusal.')
D['02C248AB'] = ('closed', 'native', 'static',
    'Call site patched (attach_ps5_row188_189 particle ordinal owner) with stock replay on mismatch; '
    'the replayed factory 02C1F370 has its owners inside (02C1F3B7 seeded uniform, 02C1F6AE '
    'bind_read_view; r37-d1).')
STAGES = {
    '03C5E896': ('03C56960', 1455, 2095, ''),
    '03C5E89D': ('03C62300', 154, 267, ''),
    '03C5E8C0': ('03C589F0', 185, 308, ''),
    '03C5E8DC': ('03C66630', 314, 427, 'pool'),
    '03C5EEFA': ('03C5E570', 275, 477, ''),
    '03C5EF01': ('03C5F1A0', 278, 476, ''),
    '03C5EF12': ('02C15BF0', 278, 434, ''),
    '03C5EF50': ('03C5DD70', 113, 184, ''),
    '03C5EF5E': ('03C5BA00', 300, 347, ''),
    '03C5EF7A': ('03C59DE0', 129, 238, 'pool'),
    '03C5EF81': ('03C6AAA0', 270, 459, ''),
    '03C5EFA2': ('03C5E750', 193, 266, ''),
    '03C5EFCC': ('03C581A0', 55, 72, ''),
    '03C5EFD1': ('03C5C330', 214, 345, ''),
    '03C5F069': ('03950C70', 31, 62, ''),
}
for s, (stage, n_fn, n_ind, pool) in STAGES.items():
    if pool:
        reach = (f'static depth-8 walk of stage {stage}: {n_fn} functions; only unowned console sink is the '
                 f'legacy descriptor pool via ' + ('025D1FC0 (0299EF10 -> 0299F25D -> 025D6CE0)' if stage ==
                 '03C66630' else '025D21D0 (03C5A233/03C5A265 -> 025D2050)') + f'; other AGC reach is the CPU '
                 f'shader bank; {n_ind} unhooked indirect frontiers')
    else:
        reach = (f'static depth-8 walk of stage {stage}: {n_fn} functions, no unowned AGC, memory or legacy '
                 f'pool sink (AGC reach only via the CPU shader bank); {n_ind} unhooked indirect frontiers')
    D[s] = ('witness', None, 'static', reach + '. Per-site console rows of this stage are in r37-gates-d2/d3. '
            'Witness: R25W g8 skeleton_branch_taken at this site' +
            ('; R25W g1 pool_buffer_view_encode / pool_typed_view_encode.' if pool else '.'))


def is_open(row):
    if row.get('fix_status', '').strip() == 'offmenu' or row.get('reached_on_menu', '').strip().lower() == 'no':
        return False
    return row['fix_status'].strip() not in ('closed', 'witness')


def skip(row):
    s = row['site_elf']
    return bool(re.match(r'(0x)?0354|(0x)?0374[56]', s)) or s.startswith('02BB7577')


def main():
    rows = list(csv.DictReader(MASTER.open(encoding='utf-8'), delimiter='\t'))
    v3 = [r for r in rows if r['pkg'] == 'v3' and is_open(r)]
    mine = [r for r in v3 if not skip(r)]
    out, missing = [], []
    for r in mine:
        d = D.get(r['site_elf'])
        if d is None:
            missing.append(r['site_elf'])
            continue
        status, kind, obs, note = d
        out.append({
            'pkg': 'g1', 'root': r['root'], 'site_elf': r['site_elf'], 'function': r['function'],
            'kind': kind or r['kind'], 'owner': r['owner'], 'condition': r['condition'],
            'stock_evidence': r['stock_evidence'], 'observed_or_static': obs, 'fix_status': status,
            'note': 'r40-g1 re-judged vs restructure/r21 908b823 + r34-witness-b: ' + note,
            'reached_on_menu': '',
        })
    if missing:
        raise SystemExit(f'no decision for {missing}')
    with OUT.open('w', encoding='utf-8', newline='') as f:
        w = csv.DictWriter(f, fieldnames=COLS, delimiter='\t', lineterminator='\n')
        w.writeheader()
        w.writerows(out)
    from collections import Counter
    print(f'v3 open {len(v3)}, r39-f2 terrain rows skipped {len(v3) - len(mine)}, written {len(out)}:',
          dict(Counter(r['fix_status'] for r in out)))


main()
