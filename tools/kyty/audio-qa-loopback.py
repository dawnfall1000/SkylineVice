"""Run the opt-in native audio fixture with output-loopback and process soak evidence.

Use the QA venv with soundcard/numpy/psutil, and pass the built device_regression
executable. Records only the default playback endpoint's loopback, never a mic.
Raw loopback stays local; the JSON is the durable report. Other applications can
contribute to system loopback, so this is not an acoustic or title-audio oracle.
"""
import argparse
import json
from pathlib import Path
import subprocess
import threading
import time
import os
import numpy as np
import psutil
import soundcard as sc

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("binary", type=Path)
parser.add_argument("--output", type=Path, required=True)
parser.add_argument("--grains", type=int, default=33750)  # 180 s at 256/48000
args = parser.parse_args()
args.output.mkdir(parents=True, exist_ok=True)
speaker = sc.default_speaker()
loopback = sc.get_microphone(id=speaker.id, include_loopback=True)
assert loopback.isloopback, "must not record a physical microphone"
# Calibrate against the same endpoint's independent WASAPI implementation. Some
# digital endpoints expose very low loopback levels even for a normal test tone;
# compare relative to measured control output, not an arbitrary absolute gain.
control_tone = np.repeat((0.05*np.sin(np.arange(96000)*2*np.pi*997/48000))[:, None], 2, axis=1)
control_worker = threading.Thread(target=lambda: (time.sleep(0.5), speaker.play(control_tone, samplerate=48000)))
control_worker.start()
control_pcm = loopback.record(samplerate=48000, numframes=192000, channels=[0, 1])
control_worker.join(timeout=10)
assert not control_worker.is_alive(), "control playback did not finish"
control_window = np.hanning(48000)
control_amplitude = max(float((np.abs(np.fft.rfft(control_pcm[i:i+48000].mean(axis=1)*control_window))*2/control_window.sum())[991:1004].max()) for i in range(0, 192000, 48000))
# A nonzero floating-point FFT bin can be recorder noise. Keep the independent
# soak running even on an unobservable endpoint, but fail loopback certification
# below unless the calibration and native tone exceed a meaningful noise floor.
minimum_signal = 1e-5
ready = threading.Event()
errors = []
blocks = []

def capture():
    try:
        with loopback.recorder(samplerate=48000, channels=[0, 1]) as recorder:
            ready.set()
            for _ in range(35):
                blocks.append(recorder.record(numframes=48000))
    except BaseException as e:
        errors.append(repr(e))
        ready.set()

thread = threading.Thread(target=capture)
thread.start()
assert ready.wait(15), "loopback recorder failed to initialize"
assert not errors, errors
time.sleep(2)  # baseline loopback before fixture starts
with (args.output / "device-soak.log").open("w", encoding="utf-8") as log:
    env = dict(os.environ, SV_AUDIO_SOAK_GRAINS=str(args.grains))
    child = subprocess.Popen([str(args.binary.resolve()), "--ignored", "--nocapture"], stdout=log, stderr=subprocess.STDOUT, env=env)
    process = psutil.Process(child.pid)
    samples = []
    start = time.monotonic()
    timeout = args.grains * 256 / 48000 + 60
    while child.poll() is None:
        if time.monotonic() - start > timeout:
            child.kill()
            child.wait()
            raise TimeoutError("audio fixture deadline exceeded")
        try:
            mem = process.memory_info()
            samples.append({"seconds":time.monotonic()-start,"private":mem.private,"handles":process.num_handles()})
        except psutil.NoSuchProcess:
            break
        time.sleep(1)
    result = child.wait()
thread.join(timeout=45)
assert not thread.is_alive(), "loopback recorder failed to stop"
assert not errors, errors
pcm = np.concatenate(blocks, axis=0)
assert np.isfinite(pcm).all()
mono = pcm.mean(axis=1)
# Per-second tone-bin amplitude; a generated tone is expected during legacy cases.
window = np.hanning(48000)
tone_amplitudes=[]
for block in blocks:
    spectrum=np.abs(np.fft.rfft(block.mean(axis=1)*window))*2/window.sum()
    tone_amplitudes.append(float(spectrum[991:1004].max()))
warm=[s for s in samples if 45 <= s['seconds'] <= 60]
tail=samples[-20:]
private_growth=max((s['private'] for s in tail),default=0)-min((s['private'] for s in warm),default=0)
handle_growth=max((s['handles'] for s in tail),default=0)-min((s['handles'] for s in warm),default=0)
loopback_signal_certified = control_amplitude >= minimum_signal and max(tone_amplitudes) >= max(minimum_signal, control_amplitude * 0.005, tone_amplitudes[0] * 2)
report={"fixture_exit":result,"grains":args.grains,"loopback_endpoint":speaker.name,"recorded_seconds":len(pcm)/48000,"peak":float(np.abs(pcm).max()),"rms":float(np.sqrt(np.mean(pcm*pcm))),"baseline_997_amplitude":tone_amplitudes[0],"maximum_997_amplitude":max(tone_amplitudes),"control_997_amplitude":control_amplitude,"native_to_control_997_ratio":max(tone_amplitudes)/control_amplitude if control_amplitude > 0 else None,"loopback_signal_certified":loopback_signal_certified,"minimum_signal":minimum_signal,"tone_amplitudes":tone_amplitudes,"private_growth_after_warmup_bytes":private_growth,"handle_growth_after_warmup":handle_growth,"process_samples":samples,"acoustic_audibility_certified":False,"title_integration_certified":False}
(args.output/'measurements.json').write_text(json.dumps(report,indent=2)+'\n')
# Preserve the actual low-amplitude floating-point capture; do not quantize it
# into an all-zero s16 WAV or normalize it and imply that gain was measured.
np.save(args.output/'loopback-f32.npy', pcm.astype('<f4'))
print(json.dumps({k:v for k,v in report.items() if k not in ('process_samples','tone_amplitudes')},indent=2))
assert result == 0, 'physical fixture failed; see device-soak.log'
assert loopback_signal_certified, 'loopback inconclusive: calibration/native tone below the signal floor; no output, attenuation or audibility certificate'
assert len(warm)>0, 'soak too short for post-warmup leak observation'
assert private_growth < 16*1024*1024, 'private bytes grew after warmup'
assert handle_growth < 10, 'handles grew after warmup'
