"""Playback-loopback volume QA, not title/acoustic parity. No microphone access.

Requires soundcard/numpy; optional explicit quiet endpoint adjustment requires
pycaw. Runs recorder in a separate process to isolate COM from the controller.
Raw unnormalized system loopback stays local; publish only JSON and fixture logs.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import threading
import time
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
MODES = ['control', 'full', 'master-quarter', 'port-asymmetric', 'mute']


def capture(args):
    import numpy as np
    import soundcard as sc
    speaker = sc.default_speaker()
    loopback = sc.get_microphone(id=speaker.id, include_loopback=True)
    assert loopback.isloopback, 'physical microphones forbidden'
    errors = []
    def play():
        try:
            time.sleep(0.75)
            if args.capture == 'control':
                tone = 0.02 * np.sin(np.arange(144000)*2*np.pi*997/48000)
                speaker.play(np.repeat(tone[:, None], 2, axis=1), samplerate=48000)
            else:
                env = dict(os.environ, SV_AUDIO_SIGNAL_MODE=args.capture)
                env.pop('SDL_AUDIODRIVER', None)
                with (args.output/(args.capture+'.log')).open('w', encoding='utf-8') as log:
                    result = subprocess.run([str(args.binary), 'physical_loopback_signal', '--ignored', '--exact', '--test-threads=1', '--nocapture'],
                                            cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT, timeout=15)
                assert result.returncode == 0, 'native fixture failed'
                text = (args.output/(args.capture+'.log')).read_text()
                assert '1 passed; 0 failed' in text, 'fixture did not run'
        except BaseException as exc:
            errors.append(repr(exc))
    thread = threading.Thread(target=play)
    thread.start()
    pcm = loopback.record(samplerate=48000, numframes=240000, channels=[0, 1])
    thread.join(timeout=20)
    assert not thread.is_alive(), 'playback thread deadline exceeded'
    assert not errors, errors
    assert np.isfinite(pcm).all()
    np.save(args.output/(args.capture+'-raw-f32.npy'), pcm.astype('<f4'))
    # Use a fixed stable interval, not a maximum cherry-picked across unrelated sound.
    window = np.hanning(48000)
    amplitudes = []
    for channel in range(2):
        spectrum = np.abs(np.fft.rfft(pcm[96000:144000, channel]*window))*2/window.sum()
        amplitudes.append(float(spectrum[997]))
    result = dict(endpoint=speaker.name, endpoint_id=speaker.id, amplitudes=amplitudes,
                  peak=float(np.abs(pcm).max()), frames=len(pcm), rate=48000,
                  stable_window_seconds=[2, 3], input_amplitude=0.02)
    (args.output/(args.capture+'.json')).write_text(json.dumps(result, indent=2)+'\n')
    print(json.dumps(result))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--temporary-endpoint-db', type=float)
    parser.add_argument('--capture', choices=MODES, help=argparse.SUPPRESS)
    args = parser.parse_args()
    args.binary = args.binary.resolve()
    args.output = args.output.resolve()
    args.output.mkdir(parents=True, exist_ok=True)
    if args.capture:
        capture(args)
        return 0
    assert args.binary.is_file()
    if args.temporary_endpoint_db is not None:
        assert -60 <= args.temporary_endpoint_db <= -30, 'only quiet -60..-30 dB permitted'
    from pycaw.pycaw import AudioUtilities
    device = AudioUtilities.GetSpeakers()
    volume = device.EndpointVolume
    def state():
        return dict(endpoint=device.FriendlyName, endpoint_id=device.id, db=volume.GetMasterVolumeLevel(),
                    scalar=volume.GetMasterVolumeLevelScalar(), mute=volume.GetMute())
    before = state()
    report: dict[str, Any] = dict(source_revision=subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
                  tracked_status=subprocess.check_output(['git', 'status', '--porcelain'], cwd=ROOT, text=True),
                  binary_sha256=hashlib.sha256(args.binary.read_bytes()).hexdigest(), before=before,
                  title_certified=False, physical_speaker_audibility_certified=False, tests={}, status='FAIL')
    try:
        if args.temporary_endpoint_db is not None:
            volume.SetMasterVolumeLevel(args.temporary_endpoint_db, None)
            volume.SetMute(0, None)
        report['during'] = state()
        cases = {}
        for mode in MODES:
            subprocess.run([sys.executable, str(Path(__file__).resolve()), '--binary', str(args.binary),
                            '--output', str(args.output), '--capture', mode], check=True, timeout=40)
            cases[mode] = json.loads((args.output/(mode+'.json')).read_text())
        report['cases'] = cases
        assert all(c['endpoint_id'] == cases['control']['endpoint_id'] == before['endpoint_id'] for c in cases.values())
        reference = cases['control']['amplitudes']
        full = cases['full']['amplitudes']
        report['tests']['observable_control_and_native'] = min(reference+full) >= 1e-5
        report['tests']['native_matches_control'] = all(0.8 <= f/c <= 1.2 for f,c in zip(full, reference) if c > 0) and min(reference) > 0
        for mode, expected in [('master-quarter', [.25,.25]), ('port-asymmetric', [.25,.5]), ('mute', [0,0])]:
            ratios = [a/f if f > 0 else None for a,f in zip(cases[mode]['amplitudes'], full)]
            report.setdefault('ratios', {})[mode] = ratios
            report['tests'][mode] = all(r is not None and abs(r-e) < .03 for r,e in zip(ratios, expected))
        report['status'] = 'PASS_DIGITAL_LOOPBACK' if all(report['tests'].values()) else 'FAIL'
    except BaseException as exc:
        report['error'] = repr(exc)
        raise
    finally:
        if args.temporary_endpoint_db is not None:
            volume.SetMasterVolumeLevel(before['db'], None)
            volume.SetMute(before['mute'], None)
        report['after'] = state()
        report['restored'] = report['after'] == before
        report['default_endpoint_unchanged'] = AudioUtilities.GetSpeakers().id == before['endpoint_id']
        if not report['restored'] or not report['default_endpoint_unchanged']:
            report['status'] = 'FAIL'
        (args.output/'measurement.json').write_text(json.dumps(report, indent=2)+'\n')
        print(json.dumps(report, indent=2))
    return int(report['status'] != 'PASS_DIGITAL_LOOPBACK')


if __name__ == '__main__':
    raise SystemExit(main())
