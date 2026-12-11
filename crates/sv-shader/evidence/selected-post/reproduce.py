"""CPU-only lowering receipt; deliberately exits 2 while a required selected stage fails.
No test/interpreter/GPU/window/title entry point is called. Raw shaders/SPIR-V stay private.
First extract with post/native_post/diagnosis/extract_stages.py against the authorized archive.
"""
import argparse
import csv
import hashlib
import io
import json
import os
from pathlib import Path
import struct
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[4]
p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--manifest', type=Path, required=True)
p.add_argument('--out', type=Path, required=True)
p.add_argument('--build-dir', type=Path, required=True)
p.add_argument('--spirv-val', type=Path, required=True)
a = p.parse_args()
os.chdir(ROOT)
for path in [a.out, a.build_dir]:
    if not path.resolve().is_relative_to((ROOT / 'target').resolve()):
        p.error('output and build directory must be in THIS worktree target directory')
a.out = a.out.resolve(); a.build_dir = a.build_dir.resolve()
a.manifest = a.manifest.resolve(); a.spirv_val = a.spirv_val.resolve()
a.out.mkdir(parents=True, exist_ok=True)
env = dict(os.environ, CARGO_TARGET_DIR=str(a.build_dir), CARGO_INCREMENTAL='0')
commands = []

def sha(data): return hashlib.sha256(data).hexdigest()
def run(cmd, label, check=True):
    result = subprocess.run([str(x) for x in cmd], cwd=ROOT, env=env, capture_output=True, text=True)
    (a.out / (label + '.log')).write_text(result.stdout + result.stderr, encoding='utf-8')
    commands.append(dict(label=label, command=[str(x) for x in cmd], exit=result.returncode))
    if check and result.returncode:
        raise RuntimeError(f'{label} failed; see {a.out / (label + ".log")}')
    return result

def table(path):
    return list(csv.DictReader(path.open(encoding='utf-8'), delimiter='\t'))
def emit_table(path, rows):
    assert rows
    with path.open('w', newline='', encoding='utf-8') as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0]), delimiter='\t', lineterminator='\n')
        w.writeheader(); w.writerows(rows)

run(['cargo','build','-p','sv-shader','--features','fxdb','--bin','lower_all','--bin','post_probe','--bin','exec_probe'], 'build')
run(['cargo','check','-p','sv-shader','--features','fxdb','--lib','--tests'], 'check-test-compilation')
exe = a.build_dir / 'debug'
manifest = table(a.manifest)
source_rows = []
for row in manifest:
    blob = (a.manifest.parent / row['blob']).read_bytes()
    assert blob[:8] == b'sgaProg\0'
    hl, cl = struct.unpack_from('<II', blob, 8)
    source_rows.append(dict(archive_offset=row['archive_offset'], effect=row['effect'], family=row['family'],
        ordinal=row['ordinal'], stage_key=row['key'], sga_sha256=sha(blob), header_sha256=sha(blob[16:16+hl]),
        code_sha256=sha(blob[16+hl:16+hl+cl]), code_bytes=cl))
emit_table(a.out / 'source-identities.tsv', source_rows)
run([exe/'lower_all.exe','--manifest',a.manifest,'--out',a.out/'lower','--report',a.out/'lower-report.tsv',
     '--jobs','3','--spirv-val',a.spirv_val,'--target-env','vulkan1.3','--fragment-quad-control','--single-sample-adjust'], 'lower-all')
report = table(a.out / 'lower-report.tsv')
assert len(report) == len(manifest)
selected = [r for r in report if (r['effect']=='BlurFilters' and r['stage']=='PS' and int(r['ordinal']) in (26,27,30,31,44,46))
    or (r['effect']=='postfx_footage' and (r['stage'], r['ordinal']) in [('VS','322'),('PS','423')])]
assert len(selected) == 8
emit_table(a.out/'selected-lower.tsv', selected)
# The batch report truncates failures. Retain the full read-only planner refusal behind PS27's first compare.
ps27 = next(r for r in manifest if r['effect']=='BlurFilters' and r['family']=='1' and r['ordinal']=='27')
ps27_blob = (a.manifest.parent/ps27['blob']).read_bytes()
hl,cl = struct.unpack_from('<II',ps27_blob,8)
ps27_code = a.out/'ps27-code.bin'; ps27_code.write_bytes(ps27_blob[16+hl:16+hl+cl])
env['WAVE_PERINV']='1'; env['EXEC_TRACE']='1'
ps27_probe = run([exe/'exec_probe.exe','ps',ps27_code], 'ps27-exec-proof')
del env['WAVE_PERINV']; del env['EXEC_TRACE']
variants = a.out / 'variants'; variants.mkdir(exist_ok=True)
variant_rows = []
variant_desc = []
for ordinal in (44,46):
    source = next(r for r in manifest if r['effect']=='BlurFilters' and r['family']=='1' and int(r['ordinal'])==ordinal)
    for level in (0,1,4):
        # Authored specialization inputs, NOT a recorded title frame or an initialization witness.
        record = bytearray(64); struct.pack_into('<I',record,8,level)
        constant = variants/f'level-{level}.bin'; constant.write_bytes(record)
        stem = f'ps{ordinal}-level{level}'; spv = variants/(stem+'.spv')
        result = run([exe/'post_probe.exe','1',str(ordinal), a.manifest.parent/source['blob'], spv, constant,
            '--vertex',source['vertex_ordinal'], a.manifest.parent/source['vertex_blob']], stem)
        run([a.spirv_val,'--target-env','vulkan1.3',spv], stem+'-spirv-val')
        desc = [line.split('\t') for line in result.stdout.splitlines() if line.startswith('descriptor\t')]
        # Exact descriptor absence, not merely selected result use.
        assert any(d[4]=='USER[0]+0x20' for d in desc) == (level != 0)
        assert any(d[4]=='USER[0]+0x60' for d in desc)
        for d in desc:
            variant_desc.append(dict(module=stem, descriptor_set=d[1], binding=d[2], kind=d[3], resource_path=d[4], detail=d[5], writable=d[6]))
        variant_rows.append(dict(module=stem, source_ordinal=ordinal, level=level, spv_sha256=sha(spv.read_bytes()),
            transform='retail-blur-mask-pyramid-level-v1', lower='pass', spirv_val='pass'))
emit_table(a.out/'variant-descriptors.tsv', variant_desc)
emit_table(a.out/'variant-receipt.tsv', variant_rows)
access_tool = ROOT/'crates/skylinevice-arena-host/src/post/native_post/diagnosis/spirv_accesses.py'
for directory,label in [(a.out/'lower/spv','native-accesses'),(variants,'variant-accesses')]:
    run([sys.executable,access_tool,'--spv',directory,'--out',a.out/(label+'.tsv')],label)
failed = [dict(stage=r['stage'], ordinal=r['ordinal'], effect=r['effect'], lower=r['lower']) for r in selected if r['lower']!='pass' or r['spirv_val']!='pass']
summary = dict(scope='CPU static lowering/validation only; no GPU or title equivalence claimed',
    total_stages=len(report), lower_and_val_pass=sum(r['lower']=='pass' and r['spirv_val']=='pass' for r in report),
    explicit_lower_failures=sum(r['lower']!='pass' for r in report), selected=len(selected), selected_failures=failed,
    specialized_modules=len(variant_rows), emitted_base_modules=len(list((a.out/'lower/spv').glob('*.spv'))),
    ps27_projection_verdict=[line for line in ps27_probe.stdout.splitlines() if '\tREFUSED\t' in line or '\tPROVEN' in line],
    specialized_options=dict(fragment_quad_control=False,single_sample_adjust_ballot=False),
    authored_specialization_records_not_title_state=True, tests_executed=False, interpreter_executed=False,
    validator_sha256=sha(a.spirv_val.read_bytes()), manifest_sha256=sha(a.manifest.read_bytes()), commands=commands)
(a.out/'receipt.json').write_text(json.dumps(summary,indent=2)+'\n')
print(json.dumps({k:v for k,v in summary.items() if k!='commands'},indent=2))
sys.exit(2 if failed else 0)
