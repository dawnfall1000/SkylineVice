"""Parent-only exact-filter CPU fixtures. Never invoked by implementation worker."""
import argparse
import json
from pathlib import Path
import re
import subprocess

def main():
    p=argparse.ArgumentParser()
    p.add_argument('--binary',type=Path,required=True)
    p.add_argument('--module-prefix',default='')
    a=p.parse_args()
    manifest=json.loads(Path(__file__).with_name('cpu-parent-fixtures.json').read_text())
    fixtures=manifest['fixtures']
    assert len(fixtures)==manifest['fixture_count']
    assert len({x['filter'] for x in fixtures})==len(fixtures)
    executable=a.binary.resolve(strict=True)
    for case in fixtures:
        name=a.module_prefix+case['filter']
        r=subprocess.run([str(executable),'--exact',name,'--test-threads=1','--nocapture'],text=True,capture_output=True)
        output=r.stdout+r.stderr
        print(output,end='')
        if r.returncode or not re.search(r'running 1 test\b',output) or not re.search(r'1 passed; 0 failed; 0 ignored',output):
            raise SystemExit('Fixture failed or did not run exactly once: '+name)
    print(json.dumps({'fixtures_passed':len(fixtures),'binary':str(executable)}))
if __name__=='__main__':main()
