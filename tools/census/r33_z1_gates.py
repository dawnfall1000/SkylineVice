"""r33-z1 gate table: mode-1 regular tail after row 252 and the creation-time mode-0 owners.

Usage: py -3.12 -I tools/census/r33_z1_gates.py <out.tsv>
All rows are static (ELF VAs, PE RVA = VA + 0x10000) from the retail ELF disassembly at
tip 609e3db + this branch; nothing was booted.
"""
import csv
import sys

COLUMNS = ["pkg", "root", "site_elf", "function", "kind", "owner", "condition", "stock_evidence",
           "observed_or_static", "fix_status", "note"]

TAIL = "regular tail 0113C130 (mode 1 / post-drain)"
OWN = "Rust owners that demand mode 0"
HDR = "HDR arms ([0E7BBBB4])"
UIW = "ordered UI walker / hooks"
ROWS = [
    # --- regular tail selection, record, rebind, output -------------------------------------
    (TAIL, "0113CA72", "mode test of the selection tree", "native",
     "startup_output.rs record_primary_regular_attachments (via 0113CB41 cut)",
     "[0E384158]==1 -> CA7F selection; ==0 -> D3CB temporary-owner arm",
     "ELF 0113CA72 cmp byte [E384158],1; jne 0113D3CB", "static", "closed",
     "Both arms now end in a native record: mode 1 always, mode 0 after the drain (AFAEDF8 null) also takes the token arm."),
    (TAIL, "0113CA7F", "mode-1 depth selection [BF1A5C8]/[BF1A428]", "native",
     "startup_output.rs regular_tail_stock_depth + regular_tail_depth_owner; sv-frame RegularTarget::from_scene",
     "dims [C042D18]==[D6FABB0] && [CD74850]==[D6FABB4] && dword [BF1A638]==0 && [E7BBAAC]==0 -> [BF1A428] (scene attachment 5, producer 042385FF) else [BF1A5C8] (scene attachment 3, producer 042384A0)",
     "ELF 0113CA7F..CAAF, 0113DABD..DAD6; stores 042384A9 (BF1A5C8=0386A690 key BF0085 fmt14 usage48), 0423866A (BF1A428)",
     "static", "closed",
     "Native record recomputes the stock choice and requires identity; a missing native owner names the refusal. PublishedSceneAttachment.target is now Arc<SceneAttachment> with one cached RegularTarget per image."),
    (TAIL, "0113CABF", "mode-1 color selection rbx=[BF1A5C0]", "stock-safe", "none (CPU)",
     "mode 1 (or E7BBBB3==0) -> rbx=[BF1A5C0]",
     "[BF1A5C0] has only two RIP stores, both zero: 04238EAA (rax=0 from 04238E97 xor), 064E7771; lea refs only read",
     "static", "closed", "RBX stays zero, so the tail falls back to 064AA3C0(0) at 0113D77B and skips composition at 0113D1FC."),
    (TAIL, "0113D77B", "selected-color fallback 064AA3C0(0)", "native",
     "abi/startup_arena_regular_composition.rs skylinevice_regular_primary_color_token; installers/sched/attach_ps5_regular_mode1.py",
     "E7BBBB4==0, E7BBAAC==0, A3E9CC0==0, E7BBB58==0, BF1A5C0==0 -> native primary token; else UD2 (HDR/hook arms)",
     "ELF 0113D77B xor edi,edi; 0113D77D call 064AA3C0; 064AA3C6..3EA: SDR returns E7BBB58[E7BB968] (null natively)",
     "static", "closed", "Replaces the r29 guard stamp 0114D77D (removed from attach_ps5_arena.py guard list)."),
    (TAIL, "064AA3F4", "GetRetailSelectedColor HDR arm", "guarded",
     "token refusal (E7BBBB4!=0) -> UD2 in the D77B thunk",
     "E7BBBB4==1 && mode==1 -> [BF1A5B0]",
     "ELF 064AA3C6 cmp [E7BBBB4],1; 064AA3F4 cmp [E384158],1", "static", "closed",
     "Closed while E7BBBB4==0 (SDR policy, handoff-ui-hdr). Witness wE7BBBB4 in regular_mode1_select."),
    (TAIL, "0113CB41", "skylinevice_record_regular_attachments (CB41..CCD9 cut)", "native",
     "startup_output.rs:5158 + record_primary_regular_attachments; attach_ps5_arena.py 0x0114CB41 thunk now passes [rbp-0A0h]",
     "color == native primary token -> RegularPassSelection{color None, current_primary=selected=token, primary_clear None, selected_clear on primary, depth from scene/regular owner}",
     "ELF 0113CB41..CB5C compares [rbp-A0] with E7BBB58[E7BB968]; equal -> CC26 skips the preclear CB62..CC1F; CC48..CCD4 binds color+depth and clears with 09D11930",
     "static", "closed",
     "Previously refused with 'regular attachments in transient mode 1 are not lowered'. The thunk took RBX (zero in mode 1); it now takes [rbp-0A0h], which equals RBX on the ordinary arm."),
    (TAIL, "0113D49E", "phase 0 (post-clear tracking) with primary token", "native",
     "startup_output.rs skylinevice_regular_attachment_state phase 0", "validate_rebind([token, depth])",
     "ELF 0113CCFC..D49E -> CD8B", "static", "closed", "Token is never dereferenced: CD34..CD8B is skipped by the phase-0 cut."),
    (TAIL, "0113CDBD", "phase 1 (attachment save) with primary token", "native",
     "startup_output.rs skylinevice_regular_attachment_state phase 1", "validate_rebind([token, depth])",
     "ELF 0113CDBD..CE52", "static", "closed", ""),
    (TAIL, "0113CE94", "rebind color r13=[BF1A5C0]", "stock-safe", "none (CPU)",
     "mode 1 (or E7BBBB3 clear) -> r13=[BF1A5C0]=0; mode 0 post-drain -> D66D r13=0",
     "ELF 0113CE58..CE94; [BF1A5C0] zero-only stores", "static", "closed", ""),
    (TAIL, "0113CEA8", "rebind depth selection (repeat of CA7F)", "stock-safe", "none (CPU); validated by phase 3",
     "same predicate as 0113CA7F", "ELF 0113CEA8..CED8, 0113DA9F..DAB8", "static", "closed",
     "Phase 3 requires depth == the recorded selection."),
    (TAIL, "0113D4B7", "colorless rebind 11EBD40(ctx,0,..,1)", "native",
     "skylinevice_regular_attachment_state phase 3 + RecordedRegularPass::validate_colorless_rebind; attach_ps5_regular_mode1.py",
     "r13==0 -> no color bound, depth r14 kept; continuation mov r13b,[rbp-91h]; jmp 0113CF44 (same as phase 2)",
     "ELF 0113CF0B test r13; je D4B7; D4B7..D4C3; 11EBD40 with ESI 0 clears color slots (011EBDFE..EE6C)",
     "static", "closed", "Replaces the guard stamp 0114D4BE (removed from attach_ps5_arena.py guard list)."),
    (TAIL, "0113CF44", "UI prepass mode-15 rectangle", "native",
     "ui/startup_regular_ui.rs skylinevice_record_regular_ui_prepass",
     "pass.color_is_primary -> no color bound by D4B7 and depth disabled at CF82: the rectangle writes nothing; record no draw",
     "ELF 0113CF44..D107", "static", "closed", ""),
    (TAIL, "0113D113", "UI output state (white default image)", "native",
     "ui/startup_regular_ui.rs skylinevice_prepare_regular_ui_output", "no color dependency", "ELF 0113D10C..D118",
     "static", "closed", ""),
    (TAIL, "0113D122", "UI attachment restore", "native",
     "ui/startup_regular_ui.rs skylinevice_restore_regular_ui_attachments", "no color dependency", "ELF 0113D122..D175",
     "static", "closed", ""),
    (TAIL, "0113D1FC", "composition skip (RBX==0)", "native",
     "abi/startup_arena_regular_composition.rs skylinevice_record_regular_direct_primary; attach_ps5_regular_mode1.py",
     "RBX==0 -> stock skips 02F5F0C0; native publishes RegularPrimarySource::Direct + the D1EE restored camera; RBX!=0 rejoins 0113D201",
     "ELF 0113D1FC test rbx; je D218; D201 [E7BBAAC]; D20A [rbp-A0]; D213 call 02F5F0C0",
     "static", "closed",
     "Without this the finish (set_regular_finish_mode) refused: no primary write and no Restored camera."),
    (TAIL, "01A1E599", "finish and present", "native",
     "sv-frame startup_regular_finish FinishTarget::validate (Direct arm)",
     "Direct requires pass.color_is_primary && color None, primary COLOR_ATTACHMENT_OPTIMAL + COLOR_ATTACHMENT_WRITE (set by the selected clear)",
     "existing Direct arm", "static", "closed", ""),
    (TAIL, "0113D58D", "handoff drain zeroes AFAEDF8/AFAEE10", "native",
     "regular_tail_stock_depth mode-0 arm; r32-y4 owner retire", "mode 0 after the drain: rbx=0, r14=0 -> token arm, no depth",
     "ELF 0113D3CB..D407, D675", "static", "closed", ""),
    (TAIL, "0113C94A", "decoration branch (E7BBBB3==1 && mode==1)", "native",
     "install_regular_decoration_mode", "requires E7BBBB3==1", "r30 probe armed-silent", "observed", "closed", "unchanged (r32-y4)"),
    (TAIL, "0113CC76", "legacy binding guard 0114CC76", "native", "inside the CB41..CCD9 cut",
     "only reached if the cut refuses", "attach_ps5_arena.py guard list", "static", "closed", "unchanged"),
    # --- HDR -------------------------------------------------------------------------------------
    (HDR, "0113D7F0", "HDR mode reads D7F0/D839", "guarded", "none", "E7BBBB4==1 only (0113CB26/CB62)",
     "ELF 0113CB26", "static", "closed", "SDR"),
    (HDR, "0113D9D4", "alternate compositor / terminal output D9D4/DA4D", "guarded", "attach_ps5_arena.py guard list",
     "E7BBBB4 or E7BBAAC", "ELF 0113D9B8..DA52", "static", "closed", "SDR"),
    (HDR, "018E61A5", "UI walker mode-1 source [BF1A5B0]", "stock-safe", "none (CPU)",
     "reached only from 018E504F cmp [E7BBBB4],1; SDR takes 018E505C (E7BBB58 slot)", "ELF 018E504F..5056, 018E61A5..61CE",
     "static", "closed", "HDR-only; r32-y4 listed it as a mode-1 reader."),
    (HDR, "018E484E", "ordered UI alternate composite op 6", "guarded", "ui/startup_ui_composite.rs op 6",
     "E7BBBB4&1", "handoff-ui-hdr.md", "static", "closed", "SDR"),
    # --- ordered UI walker reads (mode invariant) -----------------------------------------------
    (UIW, "018E4582", "UI walker pre-range color [BF1A5C0]", "stock-safe", "none (CPU)",
     "both arms produce 0: r13=[BF1A5C0] (zero-only) or 0", "ELF 018E4570..45D9", "static", "closed", "mode-invariant"),
    (UIW, "018E50C1", "UI walker r15=[BF1A5C0]", "stock-safe", "none (CPU)", "both arms 0", "ELF 018E50AF..50D3",
     "static", "closed", "mode-invariant"),
    (UIW, "018E51DC", "UI walker rcx=[BF1A5C0]", "stock-safe", "none (CPU)", "both arms 0", "ELF 018E51CA..5254",
     "static", "closed", "mode-invariant"),
    (UIW, "0113D118", "ordered UI traversal 031B6BA0 after a colorless rebind", "owner-refusal",
     "ui/startup_ui_context.rs:389 ordered_ui_target, :615 record_attachment_scope; ui/startup_ui_ingress.rs:521 ordinary_targets; ui/startup_ui_composite.rs:557; post/startup_composition.rs:616",
     "native ordered UI requires !pass.color_is_primary (offscreen regular color)",
     "stock: D4B7 leaves no color bound in mode 1; the SDR walker at 018E505C selects E7BBB58[E7BB968] (the primary) independent of mode",
     "static", "open",
     "Needs the stock UI bind target in mode 1. Witness: at 01A1FFA0 entry and at the first 11EBD40 inside 031B6BA0 after 0113D4BE, TLS ctx [rax-28h] -> +0x1251C (color count) and +0x124D0 (slot 0), plus r13 at 018E507C. If slot 0 is the primary token path, route UiPassTargets to frame.primary (RecordedPrimary layout/access) instead of pass.color."),
    # --- Rust owners that demand mode 0 -----------------------------------------------------------
    (OWN, "064B0B68", "nested display bank/dimensions via reset callback 064B0940", "owner-refusal",
     "post/startup_nested_display_bank.rs:76/223, post/startup_nested_display_dimensions.rs:82",
     "mode zero required",
     "064B0940 (no direct callers/relocs) is registered at 041E3701 in the list [0E3BD538] (entry+0x18 = 0113C110 trampoline); the list is iterated only at 0852FD9B inside reset 0852FA50, after 0852FAC6 stored mode 0 (FAB4: mode!=1 -> FD70; ==1 -> FAC6 store 0 -> FD70)",
     "static", "closed", "Mode is 0 whenever this root runs; refusal unreachable."),
    (OWN, "064B16E9", "nested display bank/dimensions via 064B0F40 -> 03FCFE60", "owner-refusal",
     "post/startup_nested_display_bank.rs:76/223, post/startup_nested_display_dimensions.rs:82",
     "mode zero required",
     "064B0F40 is registered by hash 0x6E413D11 through 037D2CA0 (037D27D4, 037D35ED); 03FCFE60 -> 03FCFED0 -> 03864D90 -> 03868C30 -> factories 03868D90/0386900A/03868F2D/0386B97B",
     "static", "open",
     "Witness: hits of 064B0F40 (or 03FCFE60) after the first 08530BEA with byte [0E384158]; if nonzero, the mode-1 rebuild needs a contents contract."),
    (OWN, "06492439", "transient postfx recreate", "owner-refusal",
     "post/startup_output/startup_transient_postfx.rs RECREATE_SITE", "MODE_RVA read",
     "06492410 has one caller 064B0D9B in 064B0940 (reset-only list, see 064B0B68)", "static", "closed",
     "Mode is 0 whenever it runs."),
    (OWN, "05251B1E", "B2-B5 builder via 05251AD0", "owner-refusal",
     "post/startup_output/startup_transient_b2_b5.rs:44", "mode zero required",
     "0532D630 <- 0532D9B0 <- 05251AD0, registered at 041E4080 in [0E3BD538] (reset-only)", "static", "closed", ""),
    (OWN, "040A78B8", "B2-B5 builder via 040A7890", "owner-refusal",
     "post/startup_output/startup_transient_b2_b5.rs:44", "mode zero required",
     "0532D630 <- 040A7890 <- 040A7800 <- 03C72630 <- 03C725F0, stored as callback [obj+30h] at 020772C6 (object built in 020772A0)",
     "static", "open", "Witness: 040A7890 hits after the first 08530BEA with byte [0E384158]."),
    (OWN, "040C3EF8", "A9-AA bank publication", "owner-refusal",
     "post/startup_transient_a9_aa.rs:171", "A9-AA alternate-mode rebuild",
     "040C3AA0 <- 040C3600 <- 06597840 <- 06597CA0 (hash 0x27733C0D registration at 0379BB38) and <- 06528730 (relocated pointer at 0A1BC3B0)",
     "static", "open", "Witness: 040C3AA0 hits after the first 08530BEA with byte [0E384158]."),
]


def main(out):
    with open(out, "w", encoding="utf-8", newline="") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow(COLUMNS)
        for row in ROWS:
            w.writerow(("z1",) + row)
    print(f"{len(ROWS)} rows -> {out}")


if __name__ == "__main__":
    main(sys.argv[1])
