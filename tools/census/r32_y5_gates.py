"""Write the r32-y5 gate table: r30-witness stop dispositions and ordered next stops.

Usage: py -3.12 -I tools/census/r32_y5_gates.py OUT.tsv   (no title execution)
"""
import csv
import sys

COLS = ('pkg root site_elf function kind owner condition stock_evidence '
        'observed_or_static fix_status note reached_on_menu').split()
R = 'row180 post-shadow (r30 witness)'
W = 'ps5-menu-r30-witness.log.err'
ROWS = [
 # stale r23d refusals: cleared by r30 observation
 ('y5', 'regular frame end 0113C130', 'regular-frame-end(startup_output.rs)', 'regular frame end refused: unported regular flip/instrumentation/deferred work',
  'owner-refusal', 'startup_output.rs regular frame end', 'unported flip, instrumentation or deferred work after frame 1',
  f'{W}: 0 hits of "regular frame end refused"; "regular frame ... presented image 0" at epochs through 174/175 (.err:6107-6110)',
  'observed', 'closed', 'r23d gate; r30 presented 174 frames. Stays closed unless a later frame hits instrumentation/deferred work (y4 deferred rows).', 'yes'),
 ('y5', 'regular frame begin 0113C928', '0113C928', 'regular frame begin declined: previous fence unsignalled / owner or epoch/slot changed',
  'owner-refusal', 'startup_output.rs begin', 'fence unsignalled or owner/epoch/slot changed',
  'witness r30 regular_begin_result native x18 phase=owner_return status=1 (r25-witness-values-r30-witness.tsv line 2); .err:6127 shows epoch 175 slot 1/2 begin',
  'observed', 'closed', 'r23d UD2 loop (caller 0318C89E) not reproduced.', 'yes'),
 ('y5', 'row 180 064E8D00', '064D68C2', 'weathering3 recipe gate: render-configuration interner refused bank slot 0',
  'owner-refusal', 'startup_row180_weathering3 interner', 'bank slot 0 refused (status 0)',
  f'{W}: 0 hits of "recipe gate"; row 180 reached shadowZCM, 0642EE76 and unlit warmup 064D8A69 after 064D68C2 in the straight-line order (w6)',
  'observed', 'closed', 'Passed in r30 (row 180 advanced past it); no positive interner receipt logged.', 'yes'),
 # r30 stop
 ('y5', 'row 180 -> 064D2A90 mode 2', '0642EE76', 'shadowSmartBlit configuration key reader',
  'native', 'startup_shadow_blit_readers.rs KEY_SITE (r30-w1)', 'replay stock on native effect; prebuild computeDepthCopy R16F/R32F',
  f'{W}:6124-6126 "replays stock on the native effect", "built the native computeDepthCopy pipeline for R16_SFLOAT/R32_SFLOAT"',
  'observed', 'closed', 'r29 stop closed by r30-w1; survey has no UD2 here.', 'yes'),
 ('y5', 'row 180 -> 064D2A90 mode 2', '064D8A69', 'unlit warmup owner (layout_identity)',
  'owner-refusal', 'startup_row180_unlit_warmup.rs:190-193 record[0x54..0x56]==[2,3]',
  'live unlit layout record count/count+1 words not [2,3]',
  f'{W}:6127 "unlit layout is not the authored two-word record"; stock authored by 02C1EBFD count=2 / 0252B590 stores count,count+1 (static)',
  'observed', 'open', 'CURRENT FIRST STOP. y1 owns fix; need live record bytes [0x54..0x58] and vtable word at 064D8A69 entry.', 'yes'),
 ('y5', 'row 180 -> 064D2A90 mode 2', '100D4688(PE)', 'claimed UD2 after unlit refusal (survey ud2, caller 0x5480080 return word)',
  'guarded', 'survey ps5-survey-r30-witness.tsv row 1', 'refusal returned into a trap path / skipped op',
  'survey row1 ud2 count1; elf VA reported 0x100c4688 is a trampoline-region address, caller word-0x400000 is not a retail ELF return',
  'observed', 'open', 'Consequence of the 064D8A69 refusal (y1). Re-evaluate after y1; do not treat as separate.', 'yes'),
 ('y5', 'row 180 -> 064D2A90 mode 2', '011DE0A5', 'AVs 011DE0A5/0B4/12D/15D/189 caller 03AB7DEA',
  'uncovered', 'none', 'reads through a null/skip-fallout pointer after the skipped UD2',
  'survey rows 2-6 av x1 each, instruction bytes c4c268f70480 / 498b0cc1 / 4c8b4230 / 4c8b4a38 / 4c8b4a40; rows 4-6 lowConfidence=true',
  'observed', 'open', 'Likely skip fallout (survey skips UD2); only the first AV is high confidence. y1 explains; re-survey after y1 fix.', 'yes'),
 ('y5', 'row 180 tail 064D8A8A..064D30B0', '064D8A8A', 'native rejoin after unlit warmup; frees; jmp 064D3092; return 064D30B0',
  'stock-safe', 'stock continuation', 'straight-line CPU tail',
  'w6 r30-next-stops: no independently proven unconditional renderer stop (r29-gates-v1.tsv:46-49)', 'static', 'open',
  'Closed only when 064D30B0 return is observed after y1; add a return witness there.', 'yes'),
 # audio
 ('y5', 'audio movie 089E1320', '089E1854', 'BinkClose when [shell+23E]==1',
  'stock-safe', 'stock; y2 owns writer analysis', 'decoder closed immediately after open',
  'witness r30 audio_movie_open_post flag23e=1 state1c4=4 + audio_movie_open_closed hit (decoder 10162b3b00); factory gate byte 1, factory set rax=1',
  'observed', 'open', 'Closed-by-request. Need +23E writer (y2). Not a graphics blocker; AJM never reached (stopped before menu cue).', 'yes'),
 ('y5', 'audio mixer 083870B0', '08387C71', 'ring avail / graph enabled gate',
  'stock-safe', 'AudioOut2 provider', 'mixer pulls zeros until a track publishes',
  'witness r30: avail=0 x6, graph enabled=0 slot_count=2, 39 ports, 104131 grains all zero (R25W audio-summary)', 'observed', 'open',
  'Depends on a menu cue / movie track; not a provider refusal.', 'yes'),
 # ordered next stops after row 180 returns
 ('y5', 'next-stop 1 billboard', '0634A296', 'BB32/BB4 shared draw calls and BB32 ray build 064013D0',
  'uncovered', 'r30-gates-w2.tsv (y3 closes)', 'guards stop only on native-identity shells', 'r30 values: no read hit; w2 handoff', 'static', 'open',
  'Closed by y3 table when published; witness 06349DF5 first.', 'yes'),
 ('y5', 'next-stop 2 weathering', '0369F58B', 'Weathering world recorder 0633B210 (reset, classifier 5-3146, accumulate, 128 tiled recipes)',
  'uncovered', 'r30-gates-w3.tsv (172 open)', 'traps 0633BFE2/C3E5/C8E8/D99A unported recorder',
  'menu-x1 boundary-hits.tsv:515,557-558,560-623 stock runs it; w3 handoff: needs lowerings not in tree', 'static', 'open',
  'Largest open block; no sibling r32 package owns it. Highest-value unowned work for r33.', 'yes'),
 ('y5', 'next-stop 3 worker cohort', '0852FEF2', 'rows 181/188/252 and dependent 189 (terrain 0354BD02, decal 03182954, placement 0852FEF2, mode-1 08530BEA)',
  'uncovered', 'r29-gates-v3.tsv (1046 open); y4', 'nonempty drains / mode-1 readers', 'r29 values silent', 'static', 'open', 'y4 owns 0852FEF2, 0113C94A/0113CA72, decal_hit_pass_gate.', 'yes'),
 ('y5', 'next-stop 4 deferred/C25/G5', '000227E0', 'deferred nonempty drains, rollover 011F7180, C25 000B561C, G5 0134EF90', 'uncovered',
  'r28-u*/r29-v6 tables', 'typed drains, nonzero emitters, active ring', 'producer-first-hit 32-33,250,336,342', 'static', 'open',
  'Can race the worker cohort; needs matched epoch/ctx witness.', 'yes'),
 ('y5', 'next-stop 5 scaleform', '01A1FFA0', 'first nonempty Scaleform draw 01A2043B -> 01A21276/0008DF30', 'uncovered',
  'r29 v-tables', 'row codes/strides/bytes admission', 'producer-first-hit.tsv:258-263', 'static', 'open', 'First menu-visible draw; last in order.', 'yes'),
]

with open(sys.argv[1], 'w', encoding='utf-8', newline='') as f:
    w = csv.writer(f, delimiter='\t', lineterminator='\n')
    w.writerow(COLS)
    for r in ROWS:
        assert len(r) == 12, r[2]
        w.writerow(r)
