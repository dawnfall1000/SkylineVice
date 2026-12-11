"""Rerun sibling-affected checks on the combined audio revision.

Uses completed parent lanes' private Cargo caches, never the live boot DLL.
No title boot, default-endpoint changes or fabricated fixture inputs.
"""
from pathlib import Path
import argparse
import importlib.util
import json
import os
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
PARENTS = ROOT.parent
OUT = ROOT / 'target/audio-consolidated'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('lane', choices=['rust', 'audio', 'source'])
    args = parser.parse_args()
    spec = importlib.util.spec_from_file_location('recorder', ROOT/'tools/kyty/verify-build-matrix.py')
    recorder = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(recorder)
    recorder.OUT = OUT / args.lane
    env = os.environ.copy()
    for key in list(env):
        if key.startswith(('PYTHON', 'SKYLINEVICE_', 'SV_', 'SDL_')):
            env.pop(key)
    env['CARGO_BUILD_JOBS'] = env['CMAKE_BUILD_PARALLEL_LEVEL'] = '1'
    env['GLSLANG_VALIDATOR'] = 'D:/SkylineVice/target/kyty/tools/glslang/bin/glslang.exe'
    if env.get('TMPDIR'):
        env['TMP'] = env['TEMP'] = env['TMPDIR']
    cache = PARENTS/'t_c5f540f6/target/build-verification'
    env['CARGO_TARGET_DIR'] = str(cache/'cargo')
    env['SKYLINEVICE_RUNTIME_SYMBOLS'] = str(cache/'retail-1.0.svsym')
    env['SKYLINEVICE_FORMAT_CENSUS'] = 'D:/SkylineVice/target/census/row252-formats.tsv'
    env['SKYLINEVICE_SHADERS_RPF'] = 'F:/GTAVIPS5/shaders.rpf'
    # Deliberately retain the absent required inventory as a failing contract.
    env['SKYLINEVICE_TXD_INVENTORY'] = 'D:/SkylineVice/target/ps5-txd-frontier-inventory.tsv'
    run = recorder.run
    if args.lane == 'rust':
        for profile in ([], ['--release']):
            tag = 'release' if profile else 'debug'
            run('combined-build-'+tag, ['cargo', 'build', '--locked', '--workspace', '--all-targets', '--all-features', *profile], env)
            run('combined-suite-'+tag, ['cargo', 'test', '--locked', '--workspace', '--all-features', '--no-fail-fast', *profile, '--', '--test-threads=1'], env, timeout=1800)
            run('combined-exports-'+tag, ['py', '-3.12', '-B', 'tools/title-startup/tests/av/check_native_audio_migration.py', '--dll', str(cache/'cargo'/tag/'skylinevice_arena.dll')], env)
    elif args.lane == 'audio':
        run('combined-audio-harness', [sys.executable, 'tools/kyty/audio-regression-run.py',
            '--target', str(PARENTS/'t_775454b6/target/audio-regression/cargo'),
            '--codecs', str(PARENTS/'t_69241f05/target/debug/audio-codecs'),
            '--media', str(PARENTS/'t_03397fcb/target/audio-qa'),
            '--output', str(OUT/'audio/final')], env, timeout=900)
    else:
        for name, script in [
            ('boundary', 'tools/title-startup/tests/av/test_ps5_native_audio.py'),
            ('migration', 'tools/title-startup/tests/av/check_native_audio_migration.py'),
            ('removal', 'tools/kyty/check-native-audio-removal.py')]:
            run(name, ['py', '-3.12', '-B', script], env)
        run('vendor', ['py', '-3.12', '-B', 'tools/kyty/vendor_kyty.py', 'check'], env)
        run('whitespace', ['git', 'diff', '--check'], env)
    recorder.OUT.mkdir(parents=True, exist_ok=True)
    (recorder.OUT/'executions.json').write_text(json.dumps(recorder.RESULTS, indent=2)+'\n')
    return int(any(r['status'] != 'PASS' for r in recorder.RESULTS))


if __name__ == '__main__':
    raise SystemExit(main())
