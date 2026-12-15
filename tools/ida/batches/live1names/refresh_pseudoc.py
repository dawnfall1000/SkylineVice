"""Regenerate the verified function/caller scope using private IDA copies, then publish it.

Usage: python tools/ida/batches/live1names/refresh_pseudoc.py [jobs]
"""
from concurrent.futures import ThreadPoolExecutor
import csv
import json
from pathlib import Path
import shutil
import subprocess
import sys

from publish_canonical import DB, D, IDA, ROOT, sha


def main(jobs):
    final = json.loads((D/'pins.json').read_text(encoding='utf-8'))['post_verify']
    assert sha(DB) == final
    scope = json.loads((D/'apply-pseudoc.json').read_text(encoding='utf-8'))
    addresses = sorted(scope)
    results = json.loads((D/'apply-result.json').read_text(encoding='utf-8'))
    changes = {r['va']:r for r in results if r['kind']=='function' and r['ea']==r['head']}
    target = ROOT/'target/pseudoc'
    staged = Path(r'C:\Users\n1ght\AppData\Local\Temp\sv-live1names-ida-1215')/'retry'
    staged.mkdir(exist_ok=True)
    dumper = Path(__file__).with_name('dump_selected.py')

    def shard(i):
        expected = addresses[i::jobs]
        work = staged/str(i)
        work.mkdir(exist_ok=True)
        base = work/'output'
        control = work/'selected.txt'
        done = base/'done-0'
        failure = base/'failed-0.tsv'
        db = work/'private.i64'
        def path(va):
            return base/va[:2]/(va+'.c')
        if not done.exists():
            if control.exists():
                assert control.read_text(encoding='ascii').splitlines() == expected
            for va in expected:
                fp = path(va)
                if fp.exists() and not fp.read_bytes().endswith(b'\n'):
                    fp.unlink()
            if db.exists():
                assert sha(db) == final
            else:
                shutil.copyfile(DB, db)
                assert sha(db) == final
            control.write_text('\n'.join(expected)+'\n',encoding='ascii')
            logfile = work/'pseudoc.log'
            if logfile.exists():
                logfile.unlink()
            print(f'shard {i}: starting {len(expected)} functions',flush=True)
            subprocess.run([str(IDA), '-A', '-L'+logfile.as_posix(), '-S'+dumper.as_posix()+' '+base.as_posix()+' --only '+control.as_posix(), db.as_posix()], check=True)
        assert control.read_text(encoding='ascii').splitlines() == expected
        assert 0 <= int(done.read_text(encoding='ascii')) <= len(expected)  # count for the last invocation only
        found = {p.stem for p in base.glob('*/*.c')}
        assert found == set(expected), (i, len(found), len(expected))
        if db.exists():
            assert sha(db) == final
            db.unlink()
        failed = {r[0] for r in csv.reader(failure.open(encoding='utf-8'),delimiter='\t') if r}
        assert failed <= found
        print(f'shard {i}: {len(found)} generated, {len(failed)} Hex-Rays fallbacks',flush=True)
        return [(va,path(va),va in failed) for va in expected]

    with ThreadPoolExecutor(jobs) as threads:
        ready = sorted(p for group in threads.map(shard,range(jobs)) for p in group)
    assert [va for va, _, _ in ready] == addresses
    for va, fp, fallback in ready:
        with fp.open(encoding='utf-8') as file:
            header = next(file).strip()
            assert header.startswith(f'// function {va}..'), header
            if va in changes:
                r = changes[va]
                assert header.rsplit(' ',1)[1] == r['name'], (header,r['name'])
                for field in ('repeat','regular'):
                    if r[field]:
                        assert r[field].replace('\n',' | ') in fp.read_text(encoding='utf-8'), (va,field)
    # Publish only the validated scope and do not clear unrelated failed/done indexes.
    for va, fp, fallback in ready:
        dest = target/va[:2]/(va+'.c')
        dest.parent.mkdir(parents=True, exist_ok=True)
        if dest.exists():
            backup = D/'prior-c'/va[:2]/dest.name
            backup.parent.mkdir(exist_ok=True,parents=True)
            if not backup.exists(): shutil.copyfile(dest,backup)
            if fallback and b'// decompile failed' not in backup.read_bytes():
                print('Retained previous body, pending metadata check:',va)
                continue
        temp = dest.with_suffix('.c.live1names-tmp')
        shutil.copyfile(fp,temp)
        temp.replace(dest)
        assert dest.read_bytes() == fp.read_bytes()
    count = len(ready)
    failures = sum(fallback for _, _, fallback in ready)
    (D/'pseudoc-done.json').write_text(json.dumps(dict(files=count,bodies=count-failures,fallbacks=failures),indent=2)+'\n', encoding='utf-8')
    print(f'{count} regenerated and verified ({failures} header-only fallbacks)')

if __name__ == '__main__':
    main(int(sys.argv[1]) if len(sys.argv)>1 else 8)

