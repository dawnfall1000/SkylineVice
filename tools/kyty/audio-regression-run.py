"""Bounded Windows audio-only QA; never starts the title or changes devices.

Run after cargo test --locked -p sv-audio --no-run. All opt-in tests are
explicit; missing codecs/media, device failure and timeout are real failures.
The report does not certify acoustic output, title integration or hotplug.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import time
from typing import Any


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--target', type=Path, required=True)
    p.add_argument('--codecs', type=Path, required=True)
    p.add_argument('--media', type=Path, required=True)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--grains', type=int, default=33750)
    args = p.parse_args()
    if not 11250 <= args.grains <= 112500:
        p.error('--grains must be 11250..112500 for post-warmup observation')
    root = Path(__file__).resolve().parents[2]
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    dirty = subprocess.check_output(['git', 'status', '--porcelain', '--', 'crates/sv-audio', 'Cargo.toml', 'Cargo.lock', 'tools/kyty/audio-regression-run.py'], cwd=root, text=True)
    if dirty.strip():
        raise RuntimeError('Commit audio source/harness changes before revision-labelled execution: ' + dirty)
    build_env = dict(os.environ, CARGO_TARGET_DIR=str(args.target.resolve()), CMAKE_BUILD_PARALLEL_LEVEL='1', CARGO_BUILD_JOBS='4')
    with (output/'build.log').open('w', encoding='utf-8') as log:
        subprocess.run(['cargo', 'test', '--locked', '-p', 'sv-audio', '--no-run'], cwd=root, env=build_env,
                       stdout=log, stderr=subprocess.STDOUT, timeout=300, check=True)
    deps = args.target.resolve() / 'debug' / 'deps'
    def binary(pattern):
        matches = list(deps.glob(pattern))
        if len(matches) != 1:
            raise RuntimeError(f'{pattern}: expected one binary after build, got {matches}')
        return matches[0]
    unit = binary('sv_audio-*.exe')
    device = binary('device_regression-*.exe')
    routes = binary('device_routes-*.exe')
    env = dict(os.environ)
    for key in ['SDL_AUDIODRIVER', 'SV_AUDIO_EXPECT_REROUTES', 'SV_AVPLAYER_TEST_MIN_SAMPLES', 'SV_AVPLAYER_TEST_MEDIA', 'SV_AUDIO_SOAK_GRAINS']:
        env.pop(key, None)
    env['SV_FFMPEG_DIR'] = str(args.codecs.resolve())
    report: dict[str, Any] = {
        'source_revision': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=root, text=True).strip(),
        'platform': platform.platform(), 'machine': platform.machine(),
        'started_local': time.strftime('%Y-%m-%dT%H:%M:%S%z'),
        'artifact_sha256': {}, 'runs': [], 'title_integration_certified': False,
        'acoustic_output_certified': False, 'physical_hotplug_certified': False,
    }
    for path in [unit, device, routes, *args.codecs.glob('*.dll'), *args.media.glob('regression.*'), args.media/'long.opus']:
        report['artifact_sha256'][str(path.resolve())] = hashlib.sha256(path.read_bytes()).hexdigest()
    def run(name, cmd, timeout=60, extra=None):
        start = time.monotonic()
        case_env = dict(env, **(extra or {}))
        path = output / (name + '.log')
        timed_out = False
        samples = []
        try:
            import psutil
        except ImportError:
            psutil = None
        with path.open('w', encoding='utf-8') as log:
            proc = subprocess.Popen([str(x) for x in cmd], cwd=root, env=case_env, stdout=log, stderr=subprocess.STDOUT)
            observed = psutil.Process(proc.pid) if psutil else None
            while proc.poll() is None:
                seconds = time.monotonic() - start
                if seconds > timeout:
                    proc.kill()
                    timed_out = True
                    break
                if observed and psutil is not None:
                    try:
                        mem = observed.memory_info()
                        samples.append({'seconds': seconds, 'private_bytes': mem.private, 'handles': observed.num_handles(), 'threads': observed.num_threads()})
                    except psutil.NoSuchProcess:
                        break
                time.sleep(0.25)
            code = proc.wait()
        text = path.read_text(encoding='utf-8', errors='replace')
        counts = re.findall(r'test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored', text)
        has_expected_tests = len(counts) == 1 and counts[0][0] == 'ok' and int(counts[0][1]) > 0 and int(counts[0][2]) == 0
        record = {'name': name, 'command': [str(x) for x in cmd], 'environment_overrides': extra or {},
                  'exit_code': code, 'timeout': timed_out, 'elapsed_seconds': time.monotonic()-start,
                  'test_counts': counts, 'log': str(path.relative_to(output)),
                  'status': 'PASS' if code == 0 and not timed_out and has_expected_tests else 'FAIL'}
        if name == 'physical-soak':
            warm = [s for s in samples if 45 <= s['seconds'] <= 60]
            tail = samples[-40:]
            observation: dict[str, Any] = {'available': bool(warm and tail), 'samples': samples, 'leak_detector_certification': False}
            if not warm or not tail:
                record['status'] = 'FAIL'
                observation['status'] = 'UNAVAILABLE'
            if warm and tail:
                private_growth = max(s['private_bytes'] for s in tail) - min(s['private_bytes'] for s in warm)
                handle_growth = max(s['handles'] for s in tail) - min(s['handles'] for s in warm)
                observation.update(private_growth_bytes=private_growth, handle_growth=handle_growth,
                                   bounded_growth_pass=private_growth < 16 * 1024 * 1024 and handle_growth < 10)
                if not observation['bounded_growth_pass']:
                    record['status'] = 'FAIL'
            (output/'process-observation.json').write_text(json.dumps(observation, indent=2)+'\n')
            record['process_observation'] = 'process-observation.json'
        report['runs'].append(record)
        (output/'execution.json').write_text(json.dumps(report, indent=2)+'\n')
        print(json.dumps(record), flush=True)
    run('units', [unit, '--test-threads=1', '--nocapture'])
    run('known-issue-AR-01', [unit, 'offrate_stream_queue_stays_bounded', '--ignored', '--test-threads=1', '--nocapture'])
    run('dummy', [unit, 'sdl_dummy', '--ignored', '--test-threads=1', '--nocapture'])
    for name in ['regression.mp4', 'regression.mp3', 'regression.opus', 'long.opus']:
        media = args.media.resolve()/name
        assert media.is_file(), media
        extra = {'SV_AVPLAYER_TEST_MEDIA': str(media)}
        if name == 'long.opus':
            extra['SV_AVPLAYER_TEST_MIN_SAMPLES'] = '8640000'
        run('media-'+name.replace('.', '-'), [unit, 'ffmpeg_end_to_end', '--ignored', '--test-threads=1', '--nocapture'], 90, extra)
    run('physical-context-formats-routes', [routes, '--ignored', '--test-threads=1', '--nocapture'])
    run('physical-soak', [device, '--ignored', '--test-threads=1', '--nocapture'], args.grains*256/48000+90,
        {'SV_AUDIO_SOAK_GRAINS': str(args.grains)})
    report['finished_local'] = time.strftime('%Y-%m-%dT%H:%M:%S%z')
    (output/'execution.json').write_text(json.dumps(report, indent=2)+'\n')
    return int(any(r['status'] != 'PASS' for r in report['runs']))


if __name__ == '__main__':
    raise SystemExit(main())
