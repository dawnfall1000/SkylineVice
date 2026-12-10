from pathlib import Path
import ast
import argparse
import json
import os
import re
import subprocess
import tempfile

work = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser(description='Compile modified Kyty audio consumers using a configured reference build, into temporary private objects. No tests/devices/title are run.')
parser.add_argument('--reference-build', type=Path, required=True)
args = parser.parse_args()
source = args.reference_build.resolve().parents[2]
kyty = 'third_party/KytyPS5'
bridge = 'tools/kyty/bridge'
installer = work / 'tools/title-startup/installers/av/attach_ps5_native_audio.py'
cpp = (work / f'{bridge}/sv_kyty_bridge.cpp').read_text(encoding='utf-8')
plan = ast.parse(installer.read_text(encoding='utf-8'))
rows = next(ast.literal_eval(node.value) for node in plan.body if isinstance(node, ast.Assign) and any(isinstance(t, ast.Name) and t.id == 'PLT' for t in node.targets))
names = re.findall(r'"(skylinevice_native_[a-z0-9_]+)"', cpp.split('kNativeAudioExports[] = {', 1)[1].split('};', 1)[0])
assert names == [row[2].decode() for row in rows] and len(set(names)) == len(names) == 61
for path in ('src/emulator.cpp', 'src/libs/libs.cpp'):
    data = (work / kyty / path).read_bytes()
    assert b'\n' not in data.replace(b'\r\n', b'')
    assert all(s not in data for s in (b'libs/audio.h', b'Libs::Audio::Lifecycle', b'InitAudio_1', b'InitVoice_1'))
print('Source inspection: exact ordered 61-entry installer/preflight match; removed legacy calls and preserved vendored CRLF.', flush=True)

build = args.reference_build.resolve()
cache = (build / 'CMakeCache.txt').read_text(encoding='utf-8').splitlines()
ninja = next(row.split('=', 1)[1] for row in cache if row.startswith('CMAKE_MAKE_PROGRAM:'))
commands = json.loads(subprocess.check_output([ninja, '-C', str(build), '-t', 'compdb', '-x'], text=True))
vs = Path(ninja).parents[6]
vcvars = vs / 'VC/Auxiliary/Build/vcvars64.bat'
assert vcvars.exists(), vcvars
with tempfile.TemporaryDirectory(prefix='sv-kyty-audio-', dir=Path(os.environ['TMPDIR'])) as tmp:
    tmp_path = Path(tmp)
    env_batch = tmp_path / 'vcvars.cmd'
    env_batch.write_text(f'@echo off\ncall "{vcvars}" >nul\nif errorlevel 1 exit /b 1\nset\n', encoding='ascii')
    env = dict(row.split('=', 1) for row in subprocess.check_output(['cmd.exe', '/d', '/c', str(env_batch)], text=True, errors='replace').splitlines() if row and row[0] != '=' and '=' in row)
    env.update(TMP=str(tmp_path), TEMP=str(tmp_path), TMPDIR=str(tmp_path))
    for suffix in (f'{bridge}/sv_kyty_bridge.cpp', f'{kyty}/src/emulator.cpp', f'{kyty}/src/libs/libs.cpp', f'{kyty}/src/libs/controller.cpp'):
        generated = next(row for row in commands if 'kyty_emulator_core.dir/' in row['output'] and row['file'].endswith('/' + suffix))
        command = generated['command']
        command = command.replace(f'-I{source.as_posix()}/{kyty}/src ', f'-I{work.as_posix()}/{kyty}/src ')
        command = command.replace(f'-I{source.as_posix()}/{bridge} ', f'-I{work.as_posix()}/{bridge} ')
        command = command.replace(generated['file'], (work / suffix).as_posix())
        command = re.sub(r' -clang:-M(?:D|[TF]\S+)| /F[od]\S+', '', command)
        obj = tmp_path / (Path(suffix).stem + '.obj')
        command = command.replace(' -c -- ', f' /Fo"{obj}" -c -- ')
        subprocess.run(command, env=env, cwd=tmp_path, check=True)
        assert obj.stat().st_size > 0
        print(f'clang-cl compiled {suffix} to a private object.', flush=True)
        if obj.stem == 'sv_kyty_bridge':
            readobj = Path(generated['command'].split('"')[1]).with_name('llvm-readobj.exe')
            if readobj.exists():
                directives = subprocess.check_output([str(readobj), '--coff-directives', str(obj)], text=True)
                for name in ('spawn', 'join', 'resolve'):
                    assert f'/EXPORT:skylinevice_kyty_audio_{name}' in directives, directives
                print('COFF export directives: exact spawn, join, and resolve names.', flush=True)