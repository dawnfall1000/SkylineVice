"""Reconcile the round-37 d4 slice; no target execution.

Inputs are the rebuilt master, r34-b witness TSV/logs, ELF and three PE images.
Addresses/classifications are for this branch and image only. A matching PE
jump proves installation, not that admission succeeded at runtime.
"""

import argparse
import csv
import hashlib
import json
import mmap
import re
from collections import Counter
from pathlib import Path
from struct import unpack_from

import pefile
from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_GRP_JUMP
from capstone.x86_const import X86_OP_IMM, X86_OP_MEM, X86_REG_RIP

MODE = 0x0E384158
HEX = re.compile(r"(?<![0-9A-Fa-f])[0-9A-F]{8}(?![0-9A-Fa-f])")
FIELDS = "pkg root site_elf function kind owner condition stock_evidence observed_or_static fix_status note".split()


def table(path):
    with path.open(encoding="utf-8-sig", newline="") as handle:
        return list(csv.DictReader(handle, delimiter="\t"))


def selected(r):
    return (r["pkg"] in {"y1", "y2", "y3", "y4", "y5", "w2"}
            or (r["pkg"] == "v3" and "0E384158" in r["root"])) and (
        r["fix_status"].strip() not in {"closed", "witness", "offmenu"}
        and r["reached_on_menu"].strip().lower() != "no")


class Images:
    def __init__(self, elf, pes):
        with elf.open("rb") as f:
            self.elf = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)
        assert self.elf[:6] == b"\x7fELF\x02\x01"
        phoff, = unpack_from("<Q", self.elf, 32)
        entsize, count = unpack_from("<HH", self.elf, 54)
        phdrs = [unpack_from("<II6Q", self.elf, phoff + j * entsize) for j in range(count)]
        self.loads = [(va, va + n, off) for t, flags, off, va, _, n, _, _ in phdrs
                      if t == 1 and flags & 1]
        self.pes = [pefile.PE(str(p), fast_load=True) for p in pes]
        self.cs = Cs(CS_ARCH_X86, CS_MODE_64)
        self.cs.detail = True

    def insns(self, va, n=96):
        for start, end, off in self.loads:
            if start <= va < end:
                offset = off + va - start
                return list(self.cs.disasm(self.elf[offset:offset + min(n, end - va)], va))
        raise ValueError(f"Not executable ELF: {va:08X}")

    def pe_windows(self, va, n):
        return tuple(p.get_data(va + 0x10000, n).hex() for p in self.pes)


def rip(i):
    return {i.address + i.size + o.mem.disp for o in i.operands
            if o.type == X86_OP_MEM and o.mem.base == X86_REG_RIP}


def instruction(i):
    return f"{i.address:08X} {i.mnemonic} {i.op_str}" + "".join(f" [{x:08X}]" for x in sorted(rip(i)))


def mode_evidence(images, va):
    ds = images.insns(va)
    assert MODE in rip(ds[0]), instruction(ds[0])
    br = next(i for i in ds[1:12] if i.group(CS_GRP_JUMP))
    assert br.operands[0].type == X86_OP_IMM
    t, f = br.operands[0].imm, br.address + br.size
    if ds[0].mnemonic == "cmp" and br.mnemonic in {"je", "jne"}:
        eq = ds[0].operands[1].imm == 1
        mode1 = t if eq == (br.mnemonic == "je") else f
    elif va in (0x0530878A, 0x05308BB9):
        assert br.mnemonic == "je" and ds[4].mnemonic == "test"
        # OR of bit zero of mode and secondary. Mode==1 forces fallthrough.
        mode1 = f
    else:
        raise ValueError(f"Unresolved first mode selection: {va:08X}")
    return (f"{instruction(ds[0])}; {br.address:08X} {br.mnemonic}; "
            f"mode=1 → {mode1:08X}, other edge {(t if mode1 == f else f):08X}")


def windows(images, va):
    i = images.insns(va)[0]
    stock, staged, r34 = images.pe_windows(va, i.size)
    assert stock == i.bytes.hex(), (hex(va), stock, i.bytes.hex())
    return f"ELF/stock {stock}, r21 attach {staged}, r34-b attach {r34}"


# Dispositions are paired by (pkg, site) except where the v3 and y4 rows
# describe the same instruction and have the same owning seam.
MODE_GROUPS = [
    ("011EC13D", "witness", "Mode=1 selects BF1A5B0 at 011EC170 only if TLS[-0x418] is nonzero (else stock primary bank via 011EC05B). At 011EC13D capture caller, TLS[-0x418], [A3E9DB8]/[A3E9CC0], chosen color/depth and first context bind. The 011EC4B9 visibility-attachment cut is a different consumer."),
    ("011F5ADE", "witness", "Mode=1 + TLS[-0x418] selects 011E6BB0(camera=view+0x770), then 064FDA40 at 011F5B22 region; otherwise legacy 011F5788 path. Capture caller, TLS gate and actual arguments before that terminal helper; 0113DA4D is a separate guarded caller."),
    ("018E4582 018E50C1 018E51DC", "witness", "Mode=1 loads BF1A5C0, mode!=1 supplies zero: not intrinsically mode-invariant. Before first ordered record after ready sample BF1A5B8/BF1A5C0, chosen value (R13/R15/RCX respectively), 018E45CC engine bind request, then same-thread 01A1FFA0 ingress (count/slot and first draw). The r34-b root viewport receipt is not a draw or colorless rebind."),
    ("018E48A1", "witness", "Mode=1 takes BF1A5C0 into RDI and rejoins 018E484C; OP 6 at installed 018E484E is conditional, not a proof of admission. Capture HDR flags, RDI/RSI/TLS and selected source/destination at 018E484E when [0E384158]=1."),
    ("018E61A5", "witness", "HDR arm from 018E504F; mode=1 selects BF1A5B0 via 018E61BD instead of stock primary bank. Capture [E7BBBB4]/[A3E9DB8], selected R13 at 018E5080 and first actual draw target; 018E507C is before dereference."),
    ("02DA526A 02DA812F", "witness", "02DA526A loads BF1A5C0 and branches on null at 02DA5284; 02DA812F picks BF1A5B0 or falls back to E7BBB58 according to TLS[-0x418]. At 02DA5356 capture actual selected cell, TLS gate, and BF1A5C8/BF1A428; map first context bind in this caller, not the regular callback."),
    ("02DA7545", "witness", "Not CPU-only: mode=1 loads [BF1A5C0] at 02DA754E; 02DA7570 dereferences [R15+8] before testing the child. Sample caller + [BF1A5C0]/[A3E9CC0] and R15 at 02DA7570 only; do not dereference R15 in the witness. Nonempty branch needs target identity at engine bind (not an AV bypass)."),
    ("02F5FB18", "witness", "018E484E native alternative does not establish all callers of 02F5F0C0. Mode=1 takes BF1A5B0 only when TLS[-0x418] is nonzero; otherwise E7BBB58 path. Capture 02F5F0C0 return word, RDI/RSI attached producer inputs and gate [E7BBBB4], TLS[-0x418]."),
    ("038584D7 038598CC", "witness", "Temporal setup mode=1 selects BF1A5B0 only under TLS[-0x418]; zero TLS falls back to E7BBB58, with a legacy [target+8] load at 0384BF83. Capture caller, TLS[-0x418], selected target at 0384BF80/03858509 and first bind; no regular-frame receipt covers TAA."),
    ("03ECEC19 03ECEC55 03ECEC6A", "closed", "CPU readiness only: mode=1 returns at 03ECEC5E; waiting loop 03ECEC60 sleeps and rechecks, with no attachment access. Keep original wait."),
    ("051DDED9 051DE0AB 051DE10C 051DE1CF 051DE9CF", "witness", "051DD family: 051DDEEE optionally borrows AFAEE00 (+0x20 stamp, +8 payload), other mode arms select the scene cells incl. BF1A5C0 instead of E7BBB58. At first [mode=1] hit capture return word at containing entry, AFAEE00, selected view/ctx and 011EBD40/011EB9D0/011EC970 call args; classify each binder's real caller."),
    ("051E4AEB 051E4B47 051E4C03 051E528B", "witness", "051E4 family selects scene attachments vs legacy bank before 011EBD40/011EB9D0/011EC970 and 02BDA8A0. At this reader collect caller, TLS[-0x418], selected cell/root, actual bind count, and first drawable producer. Do not copy the mode-0 target selection."),
    ("0523EAB5", "witness", "Mode=1 picks BF1A5B0 at 0523EAC6; a nonnull target dereferences [target+8] then +28 (no child-null test). Witness caller and BF1A5B0 native owner/backing identity before 0523EAA2; zero takes 0523EAAC safely."),
    ("0525205F 05252148 05252202 05252254", "witness", "Mode=1 selection reads BF1A5C0; fade bind cuts 05252171/0525227D are installed, not proof of mode-1/direct-primary admission. Capture first such cut RDI/RSI/RDX/RCX, color count/slot and subsequent fade pass output; include [E7BBAAC] for secondary arm."),
    ("05307B20 05307CFD 05307E68", "witness", "05307AC0 mode!=0 path: 05307C05 evaluates 03F71360 before 05307C76 (which is still UD2); 05307CFD/7E68 go to 05307F4D lock transition 5→0, not to the mode-0 factories. Collect first post-ready 05307AC0 caller, 03F71360 AL at 05307C0A, [AFAEDF0] on 05307F4D and whether 5 is published. r34-b 7B20/7E68 are mode 0 only."),
    ("053085AB", "closed", "Mode!=0 follows AFAEE00, not AFAEE08. AFAEE00's stock nonzero producer 05307CB2 follows factory guard 05307C76; other xchg 0530AD24 is zeroing teardown. With no native publisher this getter's supported path returns zero at 053085DD; creation kept separately open at 05307B20."),
    ("0530878A 053087D6 053087FF 05308867", "witness", "This bind helper chooses BF1A5C0/scene depth under mode 1 vs AFAEDF8/AFAEE10, with legacy bind calls downstream. Capture caller and selected R12/RBX at 05308808/05308894, TLS ctx, E7BBAAC/E7BBBB3 and actual bind arguments; the regular tail's state owner is not this helper."),
    ("05308BB9", "witness", "Mode=1/secondary=0 is pointer-only BF1A5C0 -> return 05308BF2. Secondary=1 still indexes [E7BBB68], so capture caller, E7BBAAC, both cells and first consumer after ready; no proof secondary arm is impossible."),
    ("05308BFE", "closed", "Mode!=0 at the second test jumps to xor eax,ret at 05308C24, not stamped legacy read 05308C07. This closes only the mode-1 edge of the second test; the first selector and alternate bank remain separate."),
    ("05308C8B 05308E5D 05308ECD 053090EE 0530957D 053095CC 05309660 053096CB", "witness", "Alternate 05308 frame body, not the 0113 regular tail. Sample caller and [E7BBBB4]/[E7BBAAC], TLS[-0x418], BF1A5B0/BF1A5C0, AFAEDF0 and selected R15/RBX/RDI; record first 011EBD40 caller and attachment args. Existing 05308C07/05308EDA-family guards or descendants do not implement mode 1."),
    ("0530AB80", "witness", "Startup frame mode=1 may choose scene bank rather than primary bank at 05309D7B. Capture startup callback caller, TLS[-0x418], BF1A5B0, E7BBB58 and first consumer after 0530AB87. Do not infer this callback is retired simply because regular frames were presented."),
    ("064AA3F4", "witness", "The specific 0113D77B caller is closed by the installed native fallback; the stock getter has a distinct mode-1 HDR branch BF1A5B0 or legacy bank (TLS[-0x418], flag). Capture any direct entry to 064AA3C0 after ready: return word, EDI, [E7BBBB4], TLS and selected cell; don't infer all callers are the regular one."),
    ("064FDE53", "witness", "0113DA4D still traps before this helper; 011F5ADE family has a separate route. At first 064FDA40 caller after ready capture EDI, TLS[-0x418], selected BF1A5B0/E7BBB58 color and E7BBBB4/E7BBAAC; HDR terminal image/consumer not native by virtue of the stamp."),
]
MODE_ROWS = {int(s, 16): (status, note) for sites, status, note in MODE_GROUPS for s in sites.split()}

# Side rows whose source labels were stale or whose conditions duplicate earlier rounds.
SIDE_GROUPS = [
    ("w2 y3", "06349DF5", "witness", "Tail-B guard remains installed. Capture technique byte [rbp-0xC0], effect identity and current VS/PS + attachments before 06349DF5. r34-b C28 return 064D899C proves startup recipe, not this frame consumer."),
    ("w2 y3 y5", "0634A296", "witness", "Installed native-shell guard remains. At 0650A58A read selected mode and raw item/shell/ctx; at 028C6E80 record item publication, live stage/pass and final writer of indirect argument count. C28 return is not the material draw."),
    ("w2 y3", "0650A662 0650A7CC", "witness", "These are indirect ARGUMENT rows, not executable command segments (r33-z4). At the selected leaf capture the 16-byte mode-2 row from [batch+38] or 24-byte mode-1 row from [item+58], the selected ordinal, and pass/attachments; correlate producer 028C6E80 publication and final GPU-visible count writer."),
    ("y3", "0650A585", "closed", "002F4EF0 is the CPU selector for mode 0/1/2 from ctx+121D8; no command is emitted here. Leaves 0650A662/0650A7CC remain open separately."),
    ("w2 y3", "0634A2AA 002FF418 002FF437 02FF437", "witness", "Native identity guard (0634A2AA) and legacy leaves are not a recorder. Match producer 002FF7E6 to 002FF437 by raw/remapped lane, per-primitive ordinal, item, generation; capture [r14+18], 32-byte argument slot, 49068 draw mask and stage/attachments after 011FE0F0 phase transition."),
    ("y3", "002FF2ED", "witness", "00920E20 sets draw scalar, not the indirect argument buffer. At 002FF2ED capture item and local [rsp+0x7C], the stage/pass and post-call dirty-state word; preserve setter until native packet state uses that value."),
    ("w2 y3", "02FF392 002FF392", "witness", "At 002FF392 capture R8 callback target and live context/dirty word/argument; distinguish empty dirty mask and native-owned callback from legacy replay. No C28 startup receipt reaches it."),
    ("y3", "002FF3EF", "witness", "At 002FF3EF capture ctx dirty mask and bound native identities/legacy slots before 00129BB0 to distinguish clean skip, supported native flush and descriptor fallback. Current descriptor-copy guards are not a successful bind."),
    ("y3", "002FF4C1", "witness", "002FBA00 has real console fallback paths (r33-z4); not CPU-only. Witness [rsp+0x40], selected phase/dirty mask and the first branch in 002FBA00 to distinguish plain bookkeeping from emission."),
    ("w2 y3", "06401496 064019E5 064021D0", "witness", "At 06401496 record shell identity, authored slot-0 format and BB32 generations; record budget 0BDB7AEC/0BDCA9C0, paired geometry identities + transforms on selected 064019E5/064021D0, actual instance publication and trace last-use. CPU BLAS decode exists; sv-rt not wired to these producers."),
    ("w2", "06F6A2CA", "witness", "At the 0133E600 path capture weathering bank [0BF2B150], map receiver, lane/offset/range/access, native generation and first writer/consumer. C28 initialization return is not evidence this weathering map consumed its backing."),
    ("w2", "06405DFC", "witness", "At 06405DFC capture [rbx] discriminator, [rbx+8] argument, resolved indirect target, lane from 0021EC00 and first consuming instruction. Both callback ABIs are still possible."),
    ("y3", "064015FD-06401624", "closed", "CPU transform arithmetic writes the original 3x4 rows; no descriptor encoding here. Native BLAS hand-off at build/instance remains open."),
    ("y3", "decoder", "witness", "At 06401496 sample retained vertex declaration [layout+0x104], position stream stride/offset, vertex/logical index counts, first failing decode value and generation. Successful C28 startup does not exercise consumer-side decode/admission."),
    ("y1", "036B7DE5", "witness", "Existing FRAME_BIND guard remains. At 036B7B6C/036B7D2E capture [BDAF814] and pool [BDAF7F8]+0x10; if nonzero capture first record shape/query-slot and target state, including conditional restore from 036B8D8B. r34-b did not sample this count."),
    ("y1", "019826E7", "closed", "01982240 builds the CPU proxy records from visible 0x50-byte pool items and maintains count. 06F66B38 only zeros count on shutdown. No GPU work at this store; the guarded consumer remains separate."),
    ("y2", "089E1661 089E16F2 089E1B90", "closed", "Stock request/latch bookkeeping (retain existing branches). r34-b 089E16F2 then 089E17CF/089E1854 shows the resolved-source metadata open/close only; neither inline existing-source branch nor state-10 playback wrapper is claimed observed. Decoder planes remain separately open."),
    ("y2", "03FB04DA 081A2498", "witness", "Shared borrowed_texture_status still refuses decoder-owned mutable backing. Capture first retained playback request (type, flag23e, state1c4), then decoder plane ptr/stride/format/extent and per-frame backing lifetime at this producer with texture/consume generation. r34-b metadata close is not playback."),
    ("y2", "089E0B6F", "witness", "Installed native-owner trap remains. At first retained video frame read [r13+201] plane flag, decoder and plane generations, selected technique and output target; correlate with plane uploads and close. r34-b site armed-silent."),
    ("y2", "0837CF49", "closed", "CPU AWC header validation (kept stock); r34-b armed-silent, not a passed decode. Audio cue→AWC→voice, AJM result and PCM remain separate integration work."),
    ("y2", "044DAF34", "closed", "Pinned provider handles port state; MAIN output cannot enter the bit-4 secondary-status arm. This closes the provider condition, not menu audio. No r34-b live secondary-status claim."),
    ("y5", "064D8A69", "closed", "The stale hardcoded [2,3] header refusal was replaced by the interned declaration check; staged cut installed; r34-b stderr 7220 ENGINE_ROW180_UNLIT_WARM selector=5c configurations=1."),
    ("y5", "100D4688(PE) 011DE0A5", "closed", "Superseded r30 skip fallout, not a new engine gate. Unlit owner succeeded and the first r34-b stop is the row-181 02C1719A return; do not claim independent coverage of all invocations of 011DE0A5."),
    ("y5", "064D8A8A", "closed", "Original CPU cleanup 064D8A8A onward, cf. r34-b unlit warm receipt and completed row 180 before the row-181 stop. Cleanup calls remain stock."),
    ("y5", "089E1854", "closed", "r34-b values 089E17CF -> 089E1854 show same movie/decoder with flag23e=1; CPU closes metadata decoder as authored. Does not characterize playback type 4."),
    ("y5", "08387C71", "closed", "Stock idle mixer zero path valid; r34-b audio counters report SDL callbacks/grains but zero nonzero PCM (do not equate this path with audio acceptance). Supplying an active voice is a separate producer gate."),
    ("y5", "0369F58B", "witness", "Weathering common body/writer probes were armed-silent. At first 0369F58B/0633B210 record caller, active tile count, buffer generations, classifier and accumulate shader keys, then indirect/tiled recipes and output consumer; do not infer empty from initial effect publication."),
    ("y5 y4", "0852FEF2", "witness", "Row 252 was armed-silent in r34-b, after the row-181 stop. At 0852FEF2 save slot, physical/view rows and engine widths; at linked thunk report EAX=1/2/3, retain continuation 08530BC3 and confirm post-store [E384158] at 08530BF1 (r36-c2 generator)."),
    ("y5", "000227E0", "witness", "Sample first nonempty deferred count at 000227E0/011F7180 with queue/item kinds and owned resources, and emitter/cursor/generation at C25 000B561C and G5 0134EF90. Zero receipts can close empty edges only."),
    ("y5", "01A1FFA0", "witness", "First nonempty Scaleform ingress missing in r34-b. At 01A1FFA0 record row codes/strides/count and selected bound color count/slot/depth with same-frame/TID first draw 01A2043B and vertex ingress 01A21276; correlate direct-primary vs offscreen."),
    ("y4", "0113D77D", "closed", "Replaced old guard: 0113D77B calls primary-token bridge and rejoins 0113D782. Native SDR primary fallback is installed; HDR/secondary/nonzero scene inputs remain separate admission witnesses."),
    ("y4", "0113D4BE", "closed", "Old guard overwritten by phase-3 rebind thunk at 0113D4B7; 0113D4BE is now padding, no breakpoint there. Native colorless phase 3 rejoins 0113CF44; subsequent ordered draw has separate open requirements."),
    ("y4", "0113CC76/0113CCEE", "witness", "Both alternate arms remain UD2. Read gate [E7BBAAC]/[E7BBBB4]/[A3E9CC0], R13/R14 attachment pair and actual branch to this exact arm; do not infer SDR receipt covers post-clear camera or legacy alternate bind."),
    ("y4", "031827B3 03182954", "witness", "r34-b row188 rejoin zeros are not row189 hit inputs. Capture [CDA4394] at 0318283A, item flags at 03182887 and [CD80628] at 03182954; if any marked item, recover pass/program/native outputs before guarded hit selection."),
]
SIDE_ROWS = {(p, s): (status, note) for packages, sites, status, note in SIDE_GROUPS
             for p in packages.split() for s in sites.split()}
REGULAR = {"0113C94A", "0113CA72", "0113CABF", "0113CE58", "0113CE9B", "0113D3DA",
           "0113D41B", "0113D45C", "0113D7F0", "0113D839", "0113DA65", "0113CB41"}


def decide(r):
    pkg, site, role = r["pkg"], r["site_elf"], r["function"]
    if pkg in {"v3", "y4"} and len(site) == 8 and HEX.fullmatch(site) and int(site, 16) in MODE_ROWS:
        return MODE_ROWS[int(site, 16)]
    if pkg == "y4" and site == "0113CB41":
        return ("witness", "Mode-1 primary-token admission exists, but an independent nonnull BF1A5C0 is not proved supported. At CB33/CB41 after 08530BF1 sample [rbp-A0], RBX, R14, BF1A5B8/BF1A5C0/BF1A5C8/BF1A428, E7BBBB4/E7BBAAC, and native bridge result. Do not equate the r34-b mode-0 receipt with either mode-1 arm.")
    if pkg == "y4" and site in REGULAR:
        return ("closed", "Supersedes historical blanket mode!=0 refusal, not full mode-1 menu execution. Installed CB41 now reads actual [rbp-A0] selected color and resolves primary token + scene depth; D77B/D4B7/D1FC are explicit selected-primary/rebind/direct cuts. Actual r34-b CB33 sample mode=0; verify BF1A5C0 and depth 3/5 after ready and retain alternate/ordered-UI witnesses.")
    if pkg == "y4" and site.startswith("crate "):
        if "postfx" in site:
            return ("witness", "Mode=0 replays the 06492439 stock recipe and publishes at 06492441. Nonzero mode still takes the native guard/refusal (g4 postfx_transient_guard), not stock replay. Reset 0852FAC6 forces mode zero; capture any post-ready 06492439 hit with mode, RBX receiver, extent and scratch/LUT identity before lowering recreation.")
        cut = ("040A7890" if "B2-B5" in role else "040C3AA0" if "A9-AA" in role
               else "064B0F40 via 03FCFE60")
        return ("witness", f"Reset callback list via 0852FD9B forced mode 0 by 0852FAC6; alternate path {cut} not covered. Record caller and mode byte after 08530BEA; if mode=1 capture old/new native root, extent/format and consumers before changing the refusal.")
    if (pkg, site) in SIDE_ROWS:
        return SIDE_ROWS[pkg, site]
    first = site.split("/")[0]
    if (pkg, first) in SIDE_ROWS:
        return SIDE_ROWS[pkg, first]
    raise ValueError(f"Unreviewed row: {pkg}/{site}: {role}")


QUEUE = {
    0x02DA7570: ("ReadSelectedCompositeColorBacking", "Mode-1 arm at 02DA7545 loads BF1A5C0 into R15; [R15+8] is read before the child test. Runtime reachability and selected native identity unknown."),
    0x05307C76: ("CreateAlternateTemporaryDisplayTarget", "05307AC0 nonzero-mode branch, gated by 03F71360. Stock 386A690 builds key BC00BB and its result is put in shell+8 before 05307CB2. Current PE stamps UD2."),
    0x05307CB2: ("PublishAlternateTemporaryDisplayOwner", "Xchg places the size-0x28 shell in AFAEE00. Alias readers 051DDEEE/053085C0 update owner+0x20 then read +8. Current native path has no publisher."),
    0x053085AB: ("SelectTemporaryDisplayOwnerByMode", "Uses AFAEE08 only when mode==0 and nonnull, otherwise AFAEE00; writes epoch+3 to shell+0x20 and returns shell+8, or returns zero."),
    0x05308BB9: ("SelectCompositeOutputColorByTransientMode", "Mode=1 and secondary=0 yields BF1A5C0; secondary=1 selects E7BBB68 bank; mode=0 ordinary reads temporary owner when state==4. Reader, not allocator."),
    0x018E51E5: ("LoadModeOneOrderedUiSceneColor", "Mode==1 loads BF1A5C0 into RCX before storing both local selected-color fields at 018E5263/5272; mode!=1 supplies zero. No r34-b post-ready observation."),
    0x0523EAA2: ("ReadSelectedSceneBackingProperty", "Nonnull selected root flows through [root+8] then [backing+28]; mode-one selector reads BF1A5B0. No child-null test; do not classify by helper size."),
}


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--project", type=Path, required=True)
    p.add_argument("--staged-pe", type=Path, required=True)
    p.add_argument("--gates", type=Path, required=True)
    p.add_argument("--ida", type=Path, required=True)
    args = p.parse_args()
    root = args.project
    t = root / "target"
    elf = root / "_decomp/ps5-retail/eboot.elf"
    stock = t / "ps5-boot-current/retail.exe"
    captured = t / "ps5-boot-native-menu-r34-witness-b/retail.exe"
    assert digest(elf) == "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"
    assert digest(stock) == "f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4"
    images = Images(elf, (stock, args.staged_pe, captured))
    rows = [r for r in table(t / "census/r24-gates-master.tsv") if selected(r)]
    counts = Counter(r["pkg"] for r in rows)
    assert counts == {"v3": 51, "y4": 73, "w2": 12, "y3": 16, "y1": 2, "y2": 8, "y5": 11}, counts
    assert {int(r["site_elf"], 16) for r in rows if r["pkg"] == "v3"} == MODE_ROWS.keys()
    manifest_file = t / "census/r25-witness-values-r34-witness-b.tsv"
    manifest = table(manifest_file)
    samples = {}
    for i, w in enumerate(manifest, 2):
        samples.setdefault(w["site_elf"], []).append((i, w))
    assert any("w384158=0" in v["first"] and v["status"] == "observed" for _, v in samples["0113CB33"])
    assert all(v["status"] == "armed-silent" for _, v in samples["08530BEA"])
    assert any("flag23e=1" in v["first"] for _, v in samples["089E1854"])
    err = (t / "ps5-menu-r34-witness-b.log.err").read_bytes()
    text = err.decode("utf-16-le" if err[1] == 0 else "utf-8-sig", errors="replace")
    assert "ENGINE_ROW180_UNLIT_WARM selector=5c configurations=1" in text
    assert "regular primary preclear and independent color/depth selection" in text
    for va, head in [(0x0113CB41, "e9"), (0x0113D77B, "e9"), (0x0113D4B7, "e9"), (0x0113D1FC, "e9"),
                     (0x05307C76, "0f0b"), (0x0113DA4D, "0f0b"), (0x0113CC76, "0f0b"), (0x0113CCEE, "0f0b")]:
        assert all(x.startswith(head) for x in images.pe_windows(va, 2)[1:]), hex(va)
    out = []
    for r in rows:
        pkg, site = r["pkg"], r["site_elf"]
        status, note = decide(r)
        evidence = []
        short_sites = {"02FF392": 0x002FF392, "02FF437": 0x002FF437}
        if HEX.fullmatch(site) or site in short_sites:
            va = short_sites.get(site, int(site, 16))
            if va in MODE_ROWS:
                evidence.append(mode_evidence(images, va))
            evidence.append(windows(images, va))
        if site in short_sites:
            note += f" Source site spelling preserved; ELF instruction is {va:08X}."
        matching = [(n, v) for n, v in samples.get(site, ()) if v["pkg"] in (pkg, "g13", "g14")]
        observed = []
        for n, v in matching:
            suffix = ": " + v["first"] if v["status"] in {"native", "observed"} else " (no execution evidence)"
            observed.append(f"r34-b values:{n} {v['tag']} {v['status']}{suffix}")
        o = {k: r[k] for k in FIELDS}
        o["stock_evidence"] = " | ".join([r["stock_evidence"], *evidence])
        o["observed_or_static"] = " | ".join(["r21 static rewalk", *observed])
        o["fix_status"], o["note"] = status, note
        out.append(o)
    with args.gates.open("w", encoding="utf-8", newline="") as f:
        w = csv.DictWriter(f, fieldnames=FIELDS, delimiter="\t", lineterminator="\n")
        w.writeheader()
        w.writerows(out)
    q = []
    for va, (name, comment) in QUEUE.items():
        i = images.insns(va)[0]
        expected = i.bytes.hex()
        assert images.pe_windows(va, i.size)[0] == expected
        q.append(dict(va=f"0x{va:08X}", name=name, kind="instruction", expected_bytes=expected, comment=comment))
    args.ida.write_text(json.dumps(q, indent=2) + "\n", encoding="utf-8")
    result = table(args.gates)
    keys = lambda rr: [(r["pkg"], r["root"], r["site_elf"], r["function"]) for r in rr]
    assert keys(result) == keys(rows)
    assert all(r["note"] for r in result)
    assert json.loads(args.ida.read_text(encoding="utf-8")) == q
    print(f"Reviewed {len(result)} census rows and {len(q)} IDA byte pins")
    print(dict(sorted(Counter((r["pkg"], r["fix_status"]) for r in result).items())))


if __name__ == "__main__":
    main()
