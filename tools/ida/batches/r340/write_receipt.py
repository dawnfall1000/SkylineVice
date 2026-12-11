"""Persist r340's receipt and archive applied worker queues for the next batch."""
from collections import Counter
import csv
import json
from pathlib import Path
import shutil
import subprocess

from publish_canonical import ROOT, D, DB, sha


def load(name):
    return json.loads((D/name).read_text(encoding='utf-8'))


def git(*args):
    return subprocess.check_output(['git',*args],cwd=ROOT,text=True).strip()


def main():
    pins, m = load('pins.json'), load('manifest.json')
    pin = pins['post_verify']
    assert sha(DB) == pin
    export = load('export-check.json')
    assert export['pin'] == pin
    exported = git('log','-1','--format=%H',f'--grep={pin}','--','_decomp-text/ps5-retail')
    assert exported
    verified = len((D/'verify.tsv').read_text(encoding='utf-8').splitlines()) - 1
    with (D/'apply-applied.tsv').open(encoding='utf-8',newline='') as f:
        applied = list(csv.DictReader(f, delimiter='\t'))
    assert verified == len(m['rows']) == len(applied)
    status = Counter(r['status'] for r in applied)
    anchors = Counter(r['anchor'] for r in applied)
    overflow = sorted({r['comment_head'] for r in applied if any(e['where'].startswith('regular') for e in json.loads(r['effects']))})
    pool = load('pool-done.json')
    assert pool == {str(i):pin for i in range(8)}
    audit = load('prototype-audit.json')['counts']
    scope = load('apply-pseudoc.json')
    required = sum(any(w == 'function change' or w.startswith('caller of ') for w in why) for why in scope.values())
    batch = git('log','-1','--format=%H',f'--grep={pin}','--','tools/ida/batches/r340')
    body = [
        '# r340 canonical PS5 retail IDA batch', '',
        f'- Canonical DB: `{DB.as_posix()}`; ELF SHA-256 `{m["sha256"]}`.',
        f'- Pre-state SHA-256: `{pins["pre"]}`. Backup: `{pins["backup"]}`; byte-compared against canonical and the fresh rehearsal copy before any IDA open.',
        f'- Post-apply SHA-256: `{pins["post_apply"]}`.',
        f'- **Post-verify canonical pin: `{pin}`.**',
        f'- Rehearsal and fresh canonical reopen: **{verified}/{verified}** exact names and repeatable/regular comments, with {anchors["ELF_BYTES_MATCH"]} file-backed ELF byte matches and {anchors["PT_LOAD_BSS_ZERO_OR_UNLOADED"]} checked zero-fill addresses. Canonical annotation state and pseudo-C scope matched rehearsal. Packed bytes were {"identical" if pins["same_as_trial"] else "different"} after apply.',
        f'- Applied: **{status["renamed"] + status["annotated"]} VAs** ({status["renamed"]} renamed, {status["annotated"]} annotated without changing the existing name); skipped already-present: **{status["already-present"]}** complete rows; rejected-contradicted: **{len(m["rejected"])}** new request(s).',
        f'- Regular-comment overflow: {len(overflow)} heads: `{" ".join(overflow)}`.',
        '- The verified names at `00933580` and `00936560` are aliases; their meaningful existing labels stayed in place. The exact auxiliary-flag note is on `002F2630`.',
        f'- Text export commit: `{exported}`. Verified {export["renames_verified"]} renamed symbols and {export["comments_verified"]} changed comments against the IDB, including undefined item heads the stock export iterator omits.',
        f'- Prototypes: {audit.get("definitive",0)} definitive function types out of {audit["functions"]:,} functions; {audit["has_ti"]} have stored type info but none are definitive (`AFL_USERTI`). The header-only `prototypes.tsv` is accurate; no prototype exporter change.',
        f'- Pooled query copies: {len(pool)}/8 refreshed and SHA-256 verified while holding the slot locks.',
    ]
    if batch:
        body.append(f'- Batch-script commit: `{batch}`.')
    pseudo_done = D/'pseudoc-done.json'
    if pseudo_done.exists():
        pseudo = load('pseudoc-done.json')
        assert pseudo['files'] == len(scope) and pseudo['bodies']+pseudo['fallbacks'] == pseudo['files']
        body.append(f'- Pseudo-C: **{pseudo["files"]:,}/{len(scope):,}** files regenerated and verified ({pseudo["bodies"]:,} decompiled bodies, {pseudo["fallbacks"]:,} standard Hex-Rays fallback headers). Includes {required:,} required functions/callers and {len(scope)-required:,} callees whose caller headers changed.')
    else:
        body.append(f'- Pseudo-C: **not yet published**; {len(scope):,} files scheduled ({required:,} required functions/callers and {len(scope)-required:,} caller-header dependencies).')
    body.extend(('', '## Rejections', ''))
    for va,name,other,src,why in m['rejected']:
        body.append(f'- New rejection: `{name}` at `{va}` versus `{other}` ({src}): {why}')
    for va,name,other,why in m['inherited_rejections']:
        if [va,name] not in [r[:2] for r in m['rejected']]:
            body.append(f'- Prior r108 rejection retained: `{name}` at `{va}` versus `{other}`: {why}.')
    body.extend(('', '## Queues and evidence', '', f'- {sum(m["inputs"].values())} input rows. The allocator TSV has {m["inputs"]["target/wk-allocmap/names.tsv"]} physical address rows, not 55.',
                 '- The complete input and exclusions inventory is in `manifest.json`; exact per-VA results in `apply-applied.tsv` and `verify.tsv`.',
                 '- The first canonical verify invocation hit a result-filename mismatch; a new read-only verification invocation resolved it without applying a second time.',
                 '- The pseudo-C sharded failure TSVs, when complete, are under `pseudoc-staged/*/output/failed-0.tsv`.'))
    receipt = '\n'.join(body)+'\n'
    (D/'receipt.md').write_text(receipt,encoding='utf-8')
    archive = ROOT/'target/ida-queue-applied/r340'
    archive.mkdir(exist_ok=True,parents=True)
    for src in m['inputs']:
        if src.startswith('target/'):
            p = ROOT/src
            shutil.copyfile(p, archive/p.relative_to(ROOT/'target').as_posix().replace('/','_'))
    for src in ('receipt.md','manifest.json','apply-applied.tsv','verify.tsv'):
        shutil.copyfile(D/src,archive/src)
    print(receipt)

if __name__ == '__main__':
    main()
