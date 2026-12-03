"""Build standalone probe DLLs against the real sv-prim crate."""

import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile


def build_probe(root, out, name, source, *, append=""):
    source = source.resolve()
    code = source.read_text(encoding='utf-8')
    # Only the probe root moves into scratch; resolve its local support modules
    # at their original locations. Primitive code is a Cargo dependency.
    code = re.sub(r'#\[path = "([^"]+)"\]',
                  lambda m: '#[path = ' + json.dumps((source.parent / m[1]).resolve().as_posix()) + ']', code)
    return build_code(root, out, name, code + '\n' + append)


def build_code(root, out, name, code, *, kind='dll'):
    out = Path(out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    crates = root / 'crates'
    manifest = f'''[workspace]
[package]
name = "{name}"
version = "0.0.0"
edition = "2024"
[dependencies]
anyhow = "1"
ash = "0.38"
'''
    for dep in ('sv-prim', 'sv-core', 'sv-vkcore', 'sv-frame', 'sv-effects'):
        features = (', features = ["fixture-support"]' if dep == 'sv-prim' else '')
        manifest += f'{dep} = {{path = {json.dumps((crates / dep).as_posix())}{features}}}\n'
    args = ['build']
    if kind == 'dll':
        manifest += '\n[lib]\ncrate-type = ["cdylib"]\npath = "probe.rs"\n'
    elif kind == 'bin':
        manifest += f'\n[[bin]]\nname = "{name}"\npath = "probe.rs"\n'
    elif kind == 'test':
        manifest += f'\n[[test]]\nname = "{name}"\npath = "probe.rs"\n'
        args = ['test', '--no-run', '--test', name, '--message-format=json']
    else:
        raise ValueError(f'unknown probe kind: {kind}')
    with tempfile.TemporaryDirectory(prefix='probe-', dir=out) as scratch:
        scratch = Path(scratch)
        (scratch / 'probe.rs').write_text(code, encoding='utf-8')
        (scratch / 'Cargo.toml').write_text(manifest, encoding='utf-8')
        shutil.copyfile(root / 'Cargo.lock', scratch / 'Cargo.lock')
        target = Path(os.environ.get('CARGO_TARGET_DIR', out / 'cargo-target')).resolve()
        result = subprocess.run(['cargo', *args, '--offline', '--release', '--target-dir', str(target),
                                 '--manifest-path', str(scratch / 'Cargo.toml')], cwd=root, check=True,
                                stdout=subprocess.PIPE if kind == 'test' else None, text=True)
        artifact = out / (name + ('.dll' if kind == 'dll' else '.exe'))
        if kind == 'test':
            outputs = [json.loads(line) for line in result.stdout.splitlines()]
            built = [row['executable'] for row in outputs if row['reason'] == 'compiler-artifact'
                     and row.get('executable') and row['target']['name'] == name]
            only, = built
            shutil.copyfile(only, artifact)
        else:
            shutil.copyfile(target / 'release' / artifact.name, artifact)
    return artifact


def arena_fixture(root, name):
    return root / 'crates/skylinevice-arena-host/tests' / f'startup_{name}_fixture.rs'
