"""Join the c7 decoder CFG and g5 witnesses, distinguishing CDB listings from hits."""

import argparse
from collections import Counter
import csv
from pathlib import Path
import re

from r25_c7_gate_table import FIELDS, ROOT, read_tsv

MARKER = re.compile(r"^\s*R25W pkg=g5 site=([0-9A-Fa-f]{8}) tag=(\w+) (.*)$")
PMT = "row189:081E7720 stage 03C5E833"
NORMALIZED = ("Native deferred_normalized_native: TID, DCB-12610h, TLS and TLS ctx, "
              "ELF caller, ordered 24-byte R15 records (header, +8 selector, +10 backing). "
              "Join first raw writer and resource lifetime; do not infer operands from an endpoint.")


def log_lines(path):
    with path.open('rb') as stream:
        prefix = stream.read(4)
    encoding = ('utf-16' if prefix.startswith((b'\xff\xfe', b'\xfe\xff'))
                else 'utf-16-le' if prefix[1:2] == b'\x00' else 'utf-8-sig')
    with path.open(encoding=encoding, errors='replace') as stream:
        yield from enumerate(stream, 1)


def main(repo):
    target = repo / 'target'
    census = target / 'census'
    log = target / 'ps5-menu-r25-witness.log'
    actual = {}
    for path in (log, log.with_suffix('.log.err')):
        for number, line in log_lines(path):
            match = MARKER.match(line)
            if match:
                site, tag, body = match.groups()
                if '%' not in body:
                    actual.setdefault((site.upper(), tag), (path.name, number, body.rstrip()))
    package_witnesses = [row for row in read_tsv(census / 'r25-witness-values-r25-witness.tsv')
                         if row['pkg'] == 'g5']
    historical = read_tsv(census / 'r24-gates-g5.tsv')
    rows = read_tsv(census / 'r25-gates-c7.tsv')
    for row in rows:
        row['pkg'] = 's6'
        if 'Witness DEFERRED_NORMALIZED at 00022DF0:' in row['note']:
            _, _, tail = row['note'].partition('not to an AGC PLT site.')
            row['note'] = NORMALIZED + tail
        if row['function'] == 'Scaleform deferred recorder':
            row['note'] += ' R25 did not hit the rollover. 01A21439 uses RDI=ctx and R12=HAL; capture HAL+9BA0, ctx+1E690 and compare to native binding.'
    by_prior_site = {}
    for prior in historical:
        if prior['root'] in (ROOT, 'row189:081E7720 stage 025235B0', 'row189:081E7720 stage 03C56960'):
            for site in prior['site_elf'].split(';'):
                by_prior_site.setdefault(site, prior)

    def add(root, site, name, kind, owner, condition, evidence, status, note, observed=False):
        rows.append(dict(zip(FIELDS, ('s6', root, site, name, kind, owner, condition,
                                     evidence, 'observed' if observed else 'static', status, note), strict=True)))

    for row in package_witnesses:
        site, tag = row['site_elf'], row['tag']
        # The c7 map already represents the normalized/refusal and HAL gates.
        if (site, tag) in {('00022DF0', 'deferred_normalized'), ('01A21439', 'deferred_menu_rollover')} or tag.endswith('_ret'):
            # Return samples are evidence for their call, not separate gates.
            continue
        hit = actual.get((site, tag))
        ev = (f'{hit[0]}:{hit[1]} {hit[2]}' if hit else
              f'Original r25 {tag} breakpoint listing is not a hit; no executed witness in raw log')
        root = PMT if tag.startswith('pmt_') else ROOT
        if tag == 'deferred_frame_input':
            add(root, site, 'Regular renderer input gate', 'stock-safe', 'retail 019886AF',
                'Entry RCX is input gate; frame TLS ctx is loaded separately', ev, 'closed',
                'Same TID as first successful regular begin at line 1086; not an ownership proof.', bool(hit))
        elif tag in ('deferred_copy_entry', 'deferred_rollover_entry', 'deferred_graphics_clear'):
            add(root, site, tag, 'guarded', 'prim/attach_ps5_reader_deferred.py::DEFERRED',
                'Nonempty drain requires the shared decoder; count=0 reaches original continuation', ev,
                'open', NORMALIZED + ' Join the ingress caller and its ctx+1E690 count.')
        elif tag == 'deferred_mirror_frontier':
            old = by_prior_site['08535088']
            add(root, site, tag, 'owner-refusal', old['owner'], old['condition'], ev, 'open',
                'At 08535088 capture mirror token/root for 0645A54B, packed range, depth/stencil aspects, clear values and owner ctx; lower to the shared depth owner.')
        elif site in by_prior_site and tag.endswith('_hit'):
            old = by_prior_site[site]
            kind = 'owner-refusal' if old['kind'] == 'native' else old['kind']
            add(old['root'], site, tag, kind, old['owner'], old['condition'], ev, 'open',
                old['note'] + ' Capture live receiver/root, selected field and consumer target at the named site; do not infer a native bind from a static xref.')
        elif tag == 'pmt_entry_94':
            add(root, site, 'Preset material branch', 'uncovered', 'stock 03C64E00',
                'dword [RBX+94h] chooses CPU preset (-1) or canary-checked tail at 03C653D0', ev, 'open',
                'Cold witness at PE 03C74EC3: RBX entry, dwo(RBX+94h), actual arm; for non-sentinel capture path and loader/consumer resource identity.')
        elif tag.startswith('pmt_'):
            add(root, site, tag, 'stock-safe', 'stock CPU .pmt loader / prim_misc below',
                'Non-sentinel only; the call or tail builds/reads the CPU path, not a GPU descriptor', ev, 'closed',
                'This classifies the call boundary only. The parameter/LUT primitive and first consumer remain separate.')
        elif tag.startswith('transient_shader_constant_record'):
            add('shader constant helpers (g5 witness audit)', site, tag, 'uncovered',
                'stock 00090520 / startup_regular_context_constants.rs (other context-constant shapes)',
                'No exact cut at these raw packet sites or the 0196DAF4 ingress; no executed operands', ev, 'open',
                'Capture entry RDI/RSI/RDX/RCX/R8/R9, stack arguments and return PC/RA for each reached call plus owning ctx/epoch.')
        else:
            raise ValueError(f'Unclassified witness {site} {tag}')

    old = by_prior_site['08535088']
    add(ROOT, '08535088', old['function'], old['kind'], old['owner'], old['condition'],
        old['stock_evidence'], 'open', 'Capture mirror token/root for 0645A54B, packed range, depth/stencil aspects, clear values and owner ctx.')
    add(ROOT, '00031964', 'Original stack-canary epilogue', 'stock-safe', 'retail 000227E0',
        'Return after native drain, count-zero path, or stock decoder', 'Original ELF and both installer branch routes',
        'closed', 'Queue advance and count clearing stay with ingress callers.')
    add(PMT, '03C64ED0', 'CPU preset construction', 'stock-safe', 'stock 03C64E00',
        'entry+94h == -1; append CPU preset to D4E5EC8', 'ELF compare 03C64EC3 and stock sentinel arm', 'closed',
        'Classification of the arm, not proof it executes in r25.')
    for site, primitive in (('014C9BB4', 'structured/LUT factory'), ('014C9F40', 'embedded parameter view')):
        add(PMT, site, primitive, 'native', 'prim/attach_ps5_prim_misc.py / startup_prim_misc.rs::structured_view',
            'Recognized structured object and in-range slice; stock CPU object remains',
            'handoff-row189-rest-2.md; current installer cuts both calls before 014CA270', 'closed',
            'Matching primitive already installed. No claim on PMT live operands, allocation or consuming readers.')
    add(PMT, '014C9F40', 'Live PMT parameter and LUT admission/consumer', 'owner-refusal',
        'prim/startup_prim_misc.rs::finish_bind/structured_view', 'Branch reaches structured owner with a count/backing the owner may decline',
        'Static PMT non-sentinel path; r25 stopped in prerequisite row 180', 'open',
        'If non-sentinel: capture PMT path, parameter record+98 count, aux/object/backing/range and result at 014C9F40; LUT record+20 match/014CA090 and first triple consumer/retire target.')
    for site in ('0022AA90', '00240EF0'):
        add(ROOT, site, 'Candidate deferred record producer', 'uncovered', 'stock ELF record producer',
            'Candidate raw writer accesses console backing tables; not a proven operand origin',
            'r24-g5/r25-c7 static walk; r24-g7 nine registrations reach 0022AA90', 'open',
            NORMALIZED + ' At this producer capture original return PC, raw written header/+8/+10 and backing owner for the same decoded group.')

    output = census / 'r26-gates-s6.tsv'
    with output.open('w', encoding='utf-8', newline='') as stream:
        writer = csv.writer(stream, delimiter='\t', lineterminator='\n')
        writer.writerow(FIELDS)
        writer.writerows([row[field] for field in FIELDS] for row in rows)
    print(f'{len(package_witnesses)} r25 TSV witness rows; {len(actual)} actual g5 site/tag pairs')
    print(len(rows), sorted(Counter((row['kind'], row['fix_status']) for row in rows).items()))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('main_repo', type=Path)
    main(parser.parse_args().main_repo)
