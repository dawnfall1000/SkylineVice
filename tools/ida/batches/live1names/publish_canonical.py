"""Single-writer live1names publication. Requires an already verified private rehearsal."""
from pathlib import Path
import hashlib
import json
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[4]
D = ROOT/'target/ida-live1names'
DB = ROOT/'_decomp/ps5-retail/retail.i64'
BACKUP = Path('C:/Users/n1ght/AppData/Local/Temp/SkylineVice-live1names')/(DB.name+'.bak-20261215-pre-live1names')
PIN = 'a67dc8c78d1facdd389de748613ff461c950eef59b806f7707e3750bf903e009'
IDA = Path('C:/Program Files/IDA Professional 9.3/idat.exe')

def sha(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()

def writer_check(label):
    script = '''$ErrorActionPreference = 'Stop'; ConvertTo-Json -InputObject @(Get-CimInstance Win32_Process -Filter "name='idat.exe'" | Select-Object ProcessId,CommandLine) -Compress'''
    raw = subprocess.check_output(['powershell.exe','-NoProfile','-Command',script], text=True).strip()
    records = json.loads(raw) if raw else []
    assert all(r['CommandLine'] for r in records), records
    conflicts = [r for r in records if '_decomp/ps5-retail/retail.i64' in r['CommandLine'].replace('\\','/').lower()]
    (D/(label+'-writer-check.json')).write_text(json.dumps(records,indent=2)+'\n',encoding='utf-8')
    assert not conflicts, conflicts
    sidecars = [p for p in DB.parent.glob('retail.*') if p.suffix.lower() in ('.id0','.id1','.id2','.nam','.til','.dmp','.lock')]
    assert not sidecars, sidecars

def run(mode):
    log = D/(mode+'.log')
    assert not log.exists(), log
    subprocess.run([str(IDA), '-A', '-L'+log.as_posix(), '-S'+Path(__file__).with_name('batch.py').as_posix()+' '+mode, DB.as_posix()], check=True)
    assert ('['+mode+']') in log.read_text(encoding='utf-8', errors='replace'), log

if __name__ == '__main__':
    lock = DB.with_name('retail.canonical-writer.lockdir')
    lock.mkdir()
    try:
        writer_check('apply')
        rows = (D/'verify-trial.tsv').read_text(encoding='utf-8').splitlines()[1:]
        manifest = json.loads((D/'manifest.json').read_text(encoding='utf-8'))
        assert len(rows) == len(manifest['rows']) and all(r.endswith('\tPASS') for r in rows)
        assert sha(BACKUP) == PIN
        if len(sys.argv) == 1:
            assert sha(DB) == PIN
            run('apply')
            after = sha(DB)
        else:
            mode, after = sys.argv[1:]
            assert mode == '--resume-verify' and sha(DB) == after
            assert (D/'apply-result.json').read_bytes() == (D/'trial-result.json').read_bytes()
            if (D/'verify.log').exists():
                (D/'verify.log').rename(D/'verify-invocation-failed.log')
        assert after != PIN
        same_as_trial = after == sha(Path('C:/Users/n1ght/AppData/Local/Temp/SkylineVice-live1names/trial.i64'))
        writer_check('verify')
        run('verify')
        assert (D/'verify.tsv').read_bytes() == (D/'verify-trial.tsv').read_bytes()
        pins = dict(pre=PIN, post_apply=after, post_verify=sha(DB), backup=BACKUP.as_posix(), same_as_trial=same_as_trial)
        (D/'pins.json').write_text(json.dumps(pins,indent=2)+'\n',encoding='utf-8')
        print(json.dumps(pins,indent=2))
    finally:
        lock.rmdir()
