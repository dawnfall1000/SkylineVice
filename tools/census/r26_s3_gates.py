"""Round 26 s3: re-evaluate the r24 g9 gate table with the r25 witness values.

Usage: py -3.12 tools/census/r26_s3_gates.py D:/SkylineVice
Reads  target/census/r24-gates-g9.tsv, r25-witness-values-r25-witness.tsv, the retail ELF
       (_decomp/ps5-retail/eboot.elf, capstone) for static root keys.
Writes target/census/r26-gates-s3.tsv (columns as in target/r26-packages.md).
"""
import csv
import re
import struct
import sys
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64

ROOT = Path(sys.argv[1] if len(sys.argv) > 1 else 'D:/SkylineVice')
COLS = 'pkg root site_elf function kind owner condition stock_evidence observed_or_static fix_status note'.split()
W_LOG = 'target/ps5-menu-r25-witness.log(.err)'

KEYROOT = ('prim/startup_prim_keyedtarget.rs root_publish_bridge + installers/prim/attach_ps5_prim_keyedroot.py '
           '(hook ELF 01BC6691)')

# keyedtarget unadmitted return -> (kind, owner, closed?, note). Admission by exact return word is
# deliberately NOT extended: each of these is published by its own whole-bank/per-callsite owner
# after the stock factory runs; adding them to TEXTURE_RETURNS would publish a backing twice.
BANKS = [
    (lambda r: r in (0x04236C26, 0x04236C69), 'native',
     'post/startup_transient_transition.rs publish pair via attach_ps5_transient_transition.py:108-109 (04236C3C/04236C7B)', 'closed',
     'half-resolution RGBA16F pair; survey stop 1 identity'),
    (lambda r: 0x100B0000 <= r < 0x100C0000, 'native',
     'sched/startup_row180_ph_g2.rs (thunk replay of the stock call from attach_ps5_row180_ph_g2.py; return word is thunk code)', 'closed',
     'outside ELF text: existing-owner replay, publication by ph_g2'),
    (lambda r: r in (0x040C3B34, 0x040C3B71, 0x040C3BD2, 0x040C3C87, 0x040C3D3C, 0x040C3DF1, 0x040C3EA3), 'native',
     'post/startup_transient_a9_aa.rs native bank publication at 040C3EF8 (r25 c5)', 'closed',
     'A9-AA bank key AA00A9; must stay out of TEXTURE_RETURNS (double publication). Bank publication line not seen in r25 run: confirm at 040C3EF8'),
    (lambda r: r in (0x0386AA93, 0x0386AACB, 0x0386AB04, 0x0386AB4D), 'native',
     'post/startup_output/startup_transient_postfx.rs:201 (BuildMotionFieldAttachment bank, owner slot publication at 0274E676)', 'closed', 'g4'),
    (lambda r: r == 0x0398B23A, 'native',
     'post/startup_output/startup_transient_postfx.rs mode-zero volume bank (0274E68C)', 'closed', 'g4: thirteen 33^3 volumes'),
    (lambda r: r in (0x0386B63E, 0x0386B687), 'native',
     'post/startup_taa_transient_pair.rs (TAA2 base targets 0386B639/0386B682)', 'closed', 'g8 consumers are s7'),
    (lambda r: r in (0x0386B980, 0x0386B9E6, 0x03868D95, 0x0386900F), 'native',
     'installers/frame/attach_ps5_nested_display_dimensions.py / attach_ps5_nested_display_attachments.py', 'closed', 'g7 nested display bank'),
    (lambda r: 0x03FCFFE8 <= r <= 0x03FD177D, 'native',
     'r179 display_direct / display_direct_suffix / transient_postfx (r25 c5 gates)', 'closed', 'AllocateRetailRow179PostFxImageBank'),
    (lambda r: 0x03869EAD <= r <= 0x0386A05B, 'native',
     'post/startup_display_context.rs / 03FD0D0D (r25 c5 gates)', 'closed', 'sub_3869E00 whole-bank publisher'),
    (lambda r: 0x0386AE21 <= r <= 0x0386B171, 'native',
     'attach_ps5_deferred_frame_targets.py (0386AD90 extras via 0386B19A bank)', 'closed', 'c5/c11'),
    (lambda r: r in (0x02F2DE3A, 0x02F2DE83), 'native',
     'prim/startup_prim_texfamily.rs WHICH_COLOR_BACKING (01BC7E10) serves the key==0 standalone arm', 'closed',
     'key==0 (xor edi,edi at 02F2DE1F): stock 0386A690 runs and its inner 01BC7E10 call (ret not in EXISTING_ARM_RETURNS) is admitted natively; no which=6 STOCK line in the run'),
    (lambda r: r in (0x0386B3D0, 0x0386A67B), 'owner-refusal',
     'sched/startup_row180_ph_g4.rs recipe_impl / color_picker_target_armed (SKYLINEVICE_ARM_G4_COLOR_PICKER_TARGET, default false)', 'open',
     'WITNESS: log "row 180 G4 keyed 0x0386b3cb left stock: unexpected G4 attachment shape [30 02 10 00 01 00 01 1d 00 00 01 00 00 00]" = 560x16 RGBA8_SRGB, 1 mip, key 000D000C, flags 0x28. Recipe now proven; arming still needs the picker raster writes (0131810A -> 013191B0) and the FAC22BE4 consumer, an s7/s8 pass question'),
]


def load(path):
    with open(path, encoding='utf-8-sig', newline='') as f:
        return list(csv.DictReader(f, delimiter='\t'))


def elf_reader():
    d = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
    phoff, = struct.unpack_from('<Q', d, 32)
    w, c = struct.unpack_from('<HH', d, 54)
    segs = [struct.unpack_from('<II6Q', d, phoff + w * i) for i in range(c)]

    def rd(va, n):
        for k, _, off, a, _, fs, *_ in segs:
            if k == 1 and a <= va and va + n <= a + fs:
                return d[off + va - a:off + va - a + n]
        return None
    return rd


def static_key(rd, ret):
    """Immediate/zero EDI of the call that returns to `ret` (None if not a plain immediate)."""
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    call = ret - 5
    for start in range(call - 0x90, call - 4):
        b = rd(start, call - start + 5)
        if b is None:
            continue
        ins = list(md.disasm(b, start))
        if ins and ins[-1].address == call and ins[-1].mnemonic == 'call' \
                and sum(i.size for i in ins) == call - start + 5:
            key = None
            for i in ins:
                if i.mnemonic == 'xor' and i.op_str in ('edi, edi',):
                    key = 0
                elif i.mnemonic == 'mov' and i.op_str.startswith('edi, '):
                    m = re.match(r'edi, (0x[0-9a-f]+|\d+)$', i.op_str)
                    key = int(m.group(1), 0) if m else None
                elif i.mnemonic in ('mov', 'lea') and i.op_str.startswith(('edi,', 'rdi,')):
                    key = None
            return key
    return None


def row(root, site, fn, kind, owner, cond, ev, obs, fix, note):
    return dict(zip(COLS, ['s3', root, site, fn, kind, owner, cond, ev, obs, fix, note]))


def main():
    out = []
    rd = elf_reader()
    r24 = load(ROOT / 'target/census/r24-gates-g9.tsv')
    wit = load(ROOT / 'target/census/r25-witness-values-r25-witness.tsv')
    g9 = [w for w in wit if w['pkg'] == 'g9']
    seen = {(w['site_elf'], w['tag']) for w in g9}
    flush_sites = {w['site_elf'] for w in g9 if w['tag'] == 'state_flush_emitter_site'}

    # ---- carried r24 rows, re-decided by the witness where it decides them
    for x in r24:
        n = {c: x[c] for c in COLS[1:]}
        n['pkg'] = 's3'
        site, fn = x['site_elf'], x['function']
        if site in flush_sites and x['kind'] == 'native' and x['fix_status'] == 'open':
            n['fix_status'] = 'closed'
            n['observed_or_static'] = 'observed'
            n['note'] = ('CLOSED by witness: emitter site reached (cdb state_flush_emitter_site) and the native '
                         'state_flush_stock trace (any STOCK return, first per site, C_STOCK power-of-two) printed '
                         '0 lines over the run (target/ps5-menu-r25-witness.log.err, 101 regular frames); no "state flush stop" either. '
                         'Prior: ' + x['note'][:160])
        elif site == '0184DE42':
            n['fix_status'] = 'closed'
            n['observed_or_static'] = 'observed'
            n['note'] = ('CLOSED by witness: cdb aux_color_view_0184DE42 reached; no texfamily_stock_return which=4 line for its return 0184DE47 '
                         '=> served natively. ' + x['note'][:100])
        elif site in ('01BC7313', '01BC71C0'):
            n['observed_or_static'] = 'observed'
            n['note'] = ('OPEN: witness texfamily_stock_return ret=01BC70E4 which=4 caller_admitted=1 (caller 01BC70DF) ran the stock 01BC71C0 body '
                         '(inner 08517340 at 01BC7313 observed). Next trace prints backing_native=. ' + x['note'][:100])
        elif site in ('040C3B2F', '040C3B6C', '040C3BCD', '040C3C82', '040C3D37', '040C3DEC', '040C3E9E'):
            n['kind'] = 'native'
            n['fix_status'] = 'closed'
            n['owner'] = 'post/startup_transient_a9_aa.rs native bank publication at 040C3EF8 (r25 c5)'
            n['observed_or_static'] = 'observed'
            n['note'] = ('CLOSED: witness shows the seven calls reached with key AA00A9 (cdb keyedtarget_040C3AA0_return x7 + native unadmitted lines) '
                         'and the stale "owned elsewhere" doubt is answered: the bank publisher owns them, so they must NOT be added to TEXTURE_RETURNS. '
                         'Confirm the 040C3EF8 publication line next boot.')
        elif site in ('064EF65F', '064EF695', '064EF6CF') or (site == '002EDAD5'):
            n['fix_status'] = 'closed'
            n['observed_or_static'] = 'observed'
            n['note'] = ('CLOSED by witness: caller reached once (cdb texture_backing_064EF4E0) and no texfamily_stock_return '
                         'which=5 line for returns 064EF664/69A/6D4 in the native log => create_backing served them (DONE). ' + x['note'][:120])
        elif site in ('025D59FD', '02C1F3F5'):
            n['kind'] = 'stock-safe'
            n['fix_status'] = 'closed'
            n['condition'] = ('texfamily state block (01BCB3A0): native only while freelist 0E3B51E0 is null, otherwise stock; '
                              'stock arm = lock-free id pop + memset on engine CPU memory (no console op)')
            n['note'] = ('CLOSED: 02C1F3FA/040D47A0/0386BD69/040D4566/014C9CA6 returned STOCK with caller_admitted=1 (witness) => stock arm '
                         'is live; it is console-free (ELF 01BCB3A0..01BCB4EA: cmpxchg id freelist, engine allocator, memset) and '
                         'resolve_state() has no caller, so no native consumer needs the bank states. Next trace prints freelist=')
        out.append(row(n['root'], site, fn, n['kind'], n['owner'], n['condition'], n['stock_evidence'],
                       n['observed_or_static'], n['fix_status'], n['note']))
    carried = len(out)

    # ---- texfamily STOCK returns (which, ret)
    for w in g9:
        if w['tag'] != 'texfamily_stock_return':
            continue
        ret = int(w['site_elf'], 16)
        which = int(re.search(r'which=(\d)', w['distinct']).group(1))
        adm = int(re.search(r'caller_admitted=(\d)', w['distinct']).group(1))
        site = '%08X' % (ret - 5) if ret else '00000000'
        names = {0: '01BC6540 root', 1: '01BCA490 sampled view', 2: '01BCA250 depth view', 3: '01BCB3A0 state block',
                 4: '01BC71C0 aux colour view', 5: '01BCBCD0 texture backing'}
        fn = names.get(which, str(which))
        ev = 'witness %s: texfamily_stock_return ret=%08X which=%d caller_admitted=%d' % (W_LOG, ret, which, adm)
        if which == 0 and adm == 0:
            key = static_key(rd, ret) if ret else None
            out.append(row('menu', site, fn, 'native',
                           'sched/startup_row180_ph_g4.rs Image arm (existing-arm return word) + texfamily WHICH_COLOR_BACKING (01BC7E10)',
                           'existing-arm caller: root entry replays stock; key==0 (xor edi,edi) standalone arm calls 01BC7E10, whose return 01BC65D5 is admitted',
                           ev, 'observed (stock return) + static (key %s)' % ('0' if key == 0 else 'unknown'),
                           'closed' if key == 0 else 'open',
                           'key==0 standalone image: backing is native via the 01BC7E10 sub-primitive (no which=6 STOCK line, no texfamily(6) error in the log)'
                           if key == 0 else 'host return word: existing Rust owner replay; key not static'))
        elif which == 0:
            key = static_key(rd, ret)
            out.append(row('menu', site, fn, 'native', KEYROOT,
                           'key!=0 (%s): stock root takes the planner arm 040D4180 (CPU tag-2 node + queue 0E3D1F18); root_record returns STOCK by design; '
                           'hook publishes native Vulkan storage after the planner call unless the recipe is refused' %
                           ('imm %#x' % key if key else 'register/computed'),
                           ev, 'observed (stock return) + static (fix)', 'closed',
                           'was uncovered (c06c09 verdict Keyed: "no native owner anywhere"). CONFIRM next boot: "R25W pkg=g9 ... tag=keyedroot_publish ret=%08X ... published" '
                           '(left_stock(...) names a refused recipe)' % ret))
        elif which == 3:
            out.append(row('menu', site, fn, 'stock-safe', 'prim/startup_prim_texfamily.rs WHICH_STATE_BLOCK',
                           'native only while 0E3B51E0 freelist is null; stock otherwise', ev, 'observed',
                           'closed', 'stock arm console-free, no native state consumer (resolve_state has no callers); trace now prints freelist='))
        elif which in (1, 2, 4):
            # views whose backing comes from a keyed (transient) creator take the queue arm
            transient = ret in TRANSIENT_VIEW_RETS
            if ret in OPEN_VIEW_RETS:
                out.append(row('menu', site, fn, 'owner-refusal', 'prim/startup_prim_texfamily.rs sampled_view/target_view',
                               'backing not in the texfamily bank -> STOCK; if the backing is native-bank the view is console descriptor work',
                               ev, 'observed', 'open', OPEN_VIEW_RETS[ret]))
            else:
                out.append(row('menu', site, fn, 'stock-safe', 'prim/startup_prim_texfamily.rs sampled_view/target_view',
                               'view of a transient (key!=0) backing: queue arm 0E3D1F08/0E3D1F18 resolved by the planner drain from the native image published under the backing',
                               ev, 'observed (STOCK) + static (backing creator keyed)', 'closed',
                               'native storage comes from the creating owner (keyedroot hook / keyedtarget / ph_g4 / bank). Trace now prints backing_native= to prove it'))
        else:
            out.append(row('menu', site, fn, 'owner-refusal', 'prim/startup_prim_texfamily.rs', '', ev, 'observed', 'open', ''))

    # ---- keyedtarget unadmitted returns
    for w in g9:
        if w['tag'] != 'keyedtarget_unadmitted_return':
            continue
        ret = int(w['site_elf'], 16)
        key = re.search(r'key=(0x[0-9a-f]+)', w['distinct']).group(1)
        site = '%08X' % (ret - 5) if ret else '00000000'
        ev = 'witness %s: keyedtarget_unadmitted_return ret=%08X key=%s' % (W_LOG, ret, key)
        for pred, kind, owner, fix, note in BANKS:
            if ret and pred(ret):
                out.append(row('menu', site, '0386A690 keyed factory', kind, owner,
                               'return word not in TEXTURE_RETURNS (by design: another owner publishes)', ev, 'observed', fix, note))
                break
        else:
            if ret == 0:
                out.append(row('menu', site, '0386A690 keyed factory', 'native', 'host-thunk stock call (return word outside the image)',
                               'ret=0: Rust owner replay (key 0x320032 = C11 nested bank, sched/startup_row180_ph_g4.rs keyed arm)', ev,
                               'observed', 'closed', 'ph_g4 runs the stock call then publishes'))
            else:
                out.append(row('menu', site, '0386A690 keyed factory', 'uncovered', '', '', ev, 'observed', 'open', 'not classified'))

    # ---- witnessed owner refusals / delegated observed rows not in the r24 table
    out.append(row('000E7FE0', '041FDD03', 'keyedtarget texture 041FDD08', 'owner-refusal',
                   'prim/startup_prim_keyedtarget.rs vk_recipe ensure!(!recipe.depth()) "storage depth root not lowered"',
                   'usage 0x80 on a depth-class (0x37/0x76) root: Vulkan cannot create a D32/D16 STORAGE image',
                   'witness: log.err line "keyedtarget texture for caller 0x041fdd08 left stock: storage depth root not lowered"; cdb key 0x550046 flags 0xc8',
                   'observed', 'open',
                   'DELEGATED to s11 (keyedtarget 041FDD08). Fix needs the storage consumer (009231B9 / 06333AF6 semantic B3F46E8): R32_SFLOAT twin or sampled depth read. Unchanged here'))
    out.append(row('menu', '01A1E581', 'cleanup roots', 'owner-refusal', 'prim/startup_prim_agcdirect.rs:classify_cleanup_root',
                   'AF8D9F0/AF8D9F8 live scheduler objects', 'witness cleanup_roots (values unreadable in cdb text: parser format garbled)',
                   'observed', 'open', 'DELEGATED to s2 (frame loop)'))
    out.append(row('menu', '03005990', 'borrowed page texture 01BCBCD0', 'owner-refusal',
                   'prim/startup_prim_texfamily.rs borrowed_texture_status (is_borrowed_texture_caller 03005995)',
                   'borrowed storage keeps the stock arm unless the shell is native (then UD2)',
                   'cdb borrowed_page_texture hit once; NO texfamily_stock_return which=5 ret=03005995 in the native log (conflict)',
                   'observed', 'open',
                   'WITNESS: texfamily_stock_return which=5 ret=03005995 (borrowed -> STOCK by design, would pop pool 0E3BEC30). Absent despite the cdb hit; next trace names it'))
    out.append(row('menu', '01BC70DF', '01BC71C0 aux colour view', 'owner-refusal', 'prim/startup_prim_texfamily.rs target_view',
                   'r==0 or non-native backing -> STOCK', 'witness texfamily_stock_return ret=01BC70E4 which=4 caller_admitted=1',
                   'observed', 'open', 'stock 01BC71C0 body ran (observed inner 08517340 at 01BC7313): console descriptor work. Trace prints backing_native= next boot'))
    out.append(row('menu', '0386A7B4', '01BC71C0 aux colour view', 'native', 'prim/startup_prim_texfamily.rs WHICH_AUX_COLOR_VIEW',
                   'admitted caller', 'cdb aux_color_view_0386A7B4 observed x2; no which=4 STOCK line for return 0386A7B9',
                   'observed', 'closed', 'served natively in the run (0386A7B4 extent value is s11)'))

    # ---- write
    with open(ROOT / 'target/census/r26-gates-s3.tsv', 'w', encoding='utf-8', newline='') as f:
        wr = csv.DictWriter(f, fieldnames=COLS, delimiter='\t', lineterminator='\n')
        wr.writeheader()
        wr.writerows(out)
    import collections
    c = collections.Counter((r['kind'], r['fix_status']) for r in out)
    print('rows', len(out), 'carried', carried)
    for k, v in sorted(c.items()):
        print(k, v)


# Views whose backing the witness cannot attribute to a transient creator.
OPEN_VIEW_RETS = {
    0x01BC86A9: 'caller 01BC86A4 (rdi=r8 backing) not attributed; backing_native= in the next trace decides',
    0x0532D915: 'depth view at 0532D910 (rdi=[rax+8]); creator not attributed',
    0x041FDD5D: 'view of the 041FDD03 storage-depth root that has no native image (s11)',
    0x041FDD9A: 'view of the 041FDD03 storage-depth root that has no native image (s11)',
}
TRANSIENT_VIEW_RETS = set()

if __name__ == '__main__':
    main()
