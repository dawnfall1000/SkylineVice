#!/usr/bin/env python3
"""Wave 0 physical layout only. Run from a checkout with the two census TSVs."""
import argparse
import ast
import csv
import os
import posixpath
import re
import subprocess
import tomllib
from pathlib import Path, PurePosixPath as P

REPO = Path(__file__).resolve().parents[2]
START = P('tools/title-startup')
OLD = START / 'arena-host'
ARENA = P('crates/skylinevice-arena-host')
CRATES = {OLD: ARENA, **{P('tools') / name: P('crates') / f'skylinevice-{name}'
          for name in ('render-capture', 'native-streaming', 'bvh-convert')},
          **{P('tools') / name: P('crates') / name for name in (
              'overlay-fixture', 'ps5-shader-input', 'ps5-wave-lowering',
              'sdk-fingerprints', 'sdk-index')}}
MEMBERS = [ARENA, CRATES[P('tools/render-capture')], CRATES[P('tools/native-streaming')]]
SYSTEMS = set('abi core vkcore effects stream av frame prim ui post rt quality sched survey'.split())
LOCK = OLD / 'Cargo.lock'
STREAM_LOCK = P('tools/native-streaming/Cargo.lock')
TEXT = {'.py', '.ps1', '.md', '.cdb', '.js', '.toml', '.cmake', '.yml', '.yaml', '.sh'}


def run(*args, **kw):
    return subprocess.run(args, cwd=REPO, check=True, **kw)


def git_paths(*args):
    return {P(path) for path in run('git', 'ls-files', '-z', *args,
                                    capture_output=True).stdout.decode().split('\0') if path}


def read(path):
    return (REPO / path).read_bytes().decode('utf-8')


def relative(path, start):
    return posixpath.relpath(path.as_posix(), start.as_posix())


def rows(path):
    with path.open(encoding='utf-8-sig', newline='') as file:
        return list(csv.reader(file, delimiter='\t'))


# Exact owners for modules split out after the census snapshot (Wave 0 hubs),
# following target/handoff-arch-rust.md. These win over the prefix rules,
# which would misplace arena adapters such as the row-180 effect hooks.
EXACT = {
    # H1 startup_output data owners
    'title_memory': 'core', 'guard_log': 'core',
    'archive_mount': 'abi', 'output_state': 'abi', 'worker_context': 'abi',
    'catalog_access': 'abi', 'scene_registry': 'frame',
    'fixed_state_presets': 'vkcore', 'transient_access': 'post',
    # H2 renderer hub
    'renderer_output': 'abi', 'renderer_resources': 'abi',
    'vk_device': 'vkcore', 'vk_formats': 'vkcore', 'vk_targets': 'vkcore',
    'vk_buffers': 'vkcore', 'vk_upload': 'vkcore', 'vk_upload_ring': 'vkcore',
    # H3 effects: archive composition and producer slots stay above effects
    'full_effect_mount': 'abi', 'row180_effect_hooks': 'abi',
    'effect_producers_slots': 'sched',
    # H4 frame / AV
    'vk_map_state_keys': 'vkcore', 'core_win32': 'core',
    # H5 leaf
    'eager_texture_host': 'abi',
    # H6 prim / sched
    'core_backing': 'core', 'frame_agcdirect_shim': 'abi',
    'sched_ambient_upload': 'sched', 'sched_claim_uimap': 'sched',
    'sched_reader_hooks': 'sched',
}


def classify(name):
    if name in EXACT:
        return EXACT[name]
    if re.match(r'(row\d|postgroup)', name):
        return 'sched'
    for prefix, system in [('arena', 'abi'), ('crenderer', 'abi'), ('effect', 'effects'),
                           ('prim', 'prim'), ('reader', 'prim'), ('rawview', 'prim'), ('ui', 'ui'),
                           ('rt_', 'rt'), ('bvh', 'rt'), ('frame', 'frame'), ('audio', 'av'),
                           ('quality', 'quality'), ('survey', 'survey'), ('stream', 'stream')]:
        if name.startswith(prefix):
            return system
    return None


def plan(census, paths, untracked=()):
    mappings = {}
    ownership = {}
    known = set()
    for row in rows(census / 'arch-renames.tsv') + rows(census / 'arch-files.tsv'):
        src = P(row[0])
        known.add(src)
        proposed = P(row[1] if len(row) == 3 else row[3])
        if src.is_relative_to(OLD / 'src') and proposed.is_relative_to(OLD):
            parts = proposed.relative_to(OLD).parts
            if parts[0] == 'crates' and parts[2] == 'src':
                system = {'stream-bridge': 'stream', 'arena': 'abi'}.get(parts[1], parts[1])
                assert system in SYSTEMS, row
                mappings[src] = ARENA / 'src' / system / P(*parts[3:])
            else:
                mappings[src] = ARENA / proposed.relative_to(OLD)
        elif src.is_relative_to(START / 'rt-trace-shaders'):
            mappings[src] = ARENA / 'shaders/rt' / src.name
        elif src.parent == START and (src.name.startswith(('attach_ps5_', 'test_ps5_'))) and src.suffix == '.py':
            ownership[src] = {'arena': 'abi', 'survey-tests': 'survey'}.get(row[2], row[2])
    unknown = []
    for src in sorted(paths):
        if src.is_relative_to(START / 'installers') or src.is_relative_to(START / 'tests'):
            if src.name.startswith(('attach_ps5_', 'test_ps5_')) and src.suffix == '.py':
                mappings.setdefault(START / src.name, src)
        if src in mappings:
            continue
        if src.is_relative_to(OLD / 'src'):
            sub = src.relative_to(OLD / 'src')
            stem = sub.parts[0].removeprefix('startup_').split('.')[0]
            system = classify(stem)
            if system:
                mappings[src] = ARENA / 'src' / system / sub
            else:
                unknown.append(src)
        elif src.parent == START and src.name.startswith(('attach_ps5_', 'test_ps5_')) and src.suffix == '.py':
            stem = src.stem.split('_ps5_', 1)[1]
            system = ownership.get(src) or ownership.get(START / f'attach_ps5_{stem}.py') or classify(stem)
            if system in SYSTEMS:
                group = 'installers' if src.name.startswith('attach_') else 'tests'
                mappings[src] = START / group / system / src.name
            else:
                unknown.append(src)
        elif src.is_relative_to(START / 'rt-trace-shaders'):
            mappings[src] = ARENA / 'shaders/rt' / src.name
        elif src.parent == START and src in untracked and src not in known:
            unknown.append(src)
        else:
            for old, new in CRATES.items():
                if src.is_relative_to(old):
                    if src not in (LOCK, STREAM_LOCK):
                        mappings[src] = new / src.relative_to(old)
                    break
    return mappings, unknown


def rust_paths(text, old, new, mapping, available):
    def move_literal(match):
        prefix, literal = match.groups()
        original = P(posixpath.normpath((old.parent / literal).as_posix()))
        return prefix + relative(mapping.get(original, original), new.parent) if original in available else match[0]

    if old.is_relative_to(OLD / 'src') and 'CARGO_MANIFEST_DIR' in text:
        text = re.sub(r'("/?)\.\./\.\./\.\./(?=target/|_decomp/)', r'\1../../', text)
    text = re.sub(r'(\bpath\s*=\s*"|\binclude(?:_bytes|_str)?!\(\s*")([^"\n]+)', move_literal, text)
    if not old.is_relative_to(OLD / 'src'):
        return text
    lines = text.splitlines(keepends=True)
    for i, line in enumerate(lines):
        mod = re.fullmatch(r'((?:pub(?:\([^)]*\))? )?mod (\w+);)\s*', line)
        if not mod:
            continue
        j = i - 1
        while j >= 0 and re.fullmatch(r'#\[(?!path\s*=).*\](?:\s*//[^\n]*)?\n?', lines[j]):
            j -= 1
        if j >= 0 and re.fullmatch(r'#\[path\s*=.*\](?:\s*//[^\n]*)?\n?', lines[j]):
            continue
        name = mod[2]
        # For a conventional out-of-line module, Rust looks under its stem.
        # For a module declared by #[path] it first looks next to the file.
        dirs = [old.parent] if old.name in ('lib.rs', 'mod.rs') else [old.parent / old.stem, old.parent]
        candidates = [folder / leaf for folder in dirs for leaf in (f'{name}.rs', f'{name}/mod.rs')]
        original = next((p for p in candidates if p in available), None)
        if original is not None:
            dest = mapping.get(original, original)
            conventional = new.parent / original.relative_to(old.parent)
            # Moving a parent and its conventional child together preserves lookup,
            # except if the parent is now declared by an explicit path.
            if dest != conventional or (original.parent.is_relative_to(old.parent / old.stem)
                                        and new.parent != old.parent and old.parent == OLD / 'src'
                                        and new.parent != ARENA / 'src'):
                lines[i] = f'#[path = "{relative(dest, new.parent)}"]\n' + line
    return ''.join(lines)


def merged_lock(locks):
    # Cargo v4 lock entries are TOML blocks. Retain the incumbent pins and
    # qualify names that become ambiguous only after unifying the packages.
    packages = {}
    for path in locks:
        text = read(path)
        blocks = re.split(r'^\[\[package\]\]\s*$', text, flags=re.M)[1:]
        entries = [(block.strip(), tomllib.loads(block)['name'], tomllib.loads(block)) for block in blocks]
        for block, name, data in entries:
            key = (name, data['version'], data.get('source', ''))
            packages.setdefault(key, (block, data, [d for _, _, d in entries]))
    output = read(locks[0]).split('[[package]]', 1)[0].rstrip() + '\n'
    for key, (block, data, old_scope) in sorted(packages.items()):
        def qualify(match):
            name = match[1]
            choices = [p for p in packages if p[0] == name]
            if len(choices) <= 1:
                return match[0]
            options = [d for d in old_scope if d['name'] == name]
            if len(options) != 1:
                raise ValueError(f'ambiguous lock dependency {key}: {name}')
            version = options[0]['version']
            same = [p for p in choices if p[1] == version]
            extension = f' ({options[0]["source"]})' if len(same) > 1 else ''
            return f' "{name} {version}{extension}",'
        output += '\n[[package]]\n' + re.sub(r'^ "([^" ]+)",$', qualify, block, flags=re.M) + '\n'
    return output


def rewrite(text, old, new, mapping, paths):
    if old.name == 'Cargo.toml':
        def dep(match):
            src = P(posixpath.normpath((old.parent / match[2]).as_posix()))
            dst = mapping.get(src / 'Cargo.toml')
            return match[1] + relative(dst.parent, new.parent) if dst else match[0]
        text = re.sub(r'(\bpath\s*=\s*")([^"]+)', dep, text)
        if old == P('Cargo.toml') and '[workspace]' not in text:
            text += '\n[workspace]\nresolver = "3"\ndefault-members = ["."]\nmembers = [\n' + ''.join(
                f'    "{path}",\n' for path in MEMBERS) + ']\nexclude = [\n' + ''.join(
                f'    "{path}",\n' for path in CRATES.values() if path not in MEMBERS) + ']\n'
        return text
    relevant = {p: q for p, q in mapping.items() if p in paths or q in paths}
    modules = {p.stem: '.'.join(q.relative_to(START).with_suffix('').parts)
               for p, q in relevant.items() if p.parent == START and q.is_relative_to(START) and p.suffix == '.py'}
    # Rewrite genuine Markdown links relative to the document as well as
    # repo-qualified paths in commands, PowerShell and prose.
    if old.suffix == '.md':
        def link(match):
            literal = match[1].replace('\\', '/')
            src = P(posixpath.normpath((old.parent / literal).as_posix()))
            return '(' + relative(relevant[src], new.parent) if src in relevant else match[0]
        text = re.sub(r'(?<=\])\(([^\s:#)]+)', link, text)
    replacements = {p.as_posix(): q.as_posix() for p, q in relevant.items()}
    replacements.update({p.as_posix(): q.as_posix() for p, q in CRATES.items()})
    replacements[LOCK.as_posix()] = 'Cargo.lock'
    replacements[STREAM_LOCK.as_posix()] = 'Cargo.lock'
    replacements.update({p.replace('/', '\\'): q.replace('/', '\\') for p, q in list(replacements.items())})
    candidates = [p for p in replacements if p in text]
    if candidates:
        text = re.sub('|'.join(map(re.escape, sorted(candidates, key=len, reverse=True))),
                      lambda m: replacements[m[0]], text)
    if old.suffix != '.py':
        return text
    moved_python = old in mapping and new.is_relative_to(START) and new != old
    if moved_python:
        # HERE was the flat tooling directory, not the script's private directory.
        text = re.sub(r'Path\(__file__\)\.with_name\(([\'\"])arena-host\1\)',
                      f'(_SV_ROOT / "{ARENA}")', text)
        text = text.replace('os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))', 'str(_SV_ROOT)')
        text = text.replace('os.path.join(ROOT, "tools", "title-startup", "arena-host")', f'str(_SV_ROOT / "{ARENA}")')
        text = text.replace('os.path.join(HERE, "arena-host", "src",', f'os.path.join(_SV_ROOT, "{ARENA}/src",')
        text = re.sub(r'([\'\"]PYTHONPATH[\'\"]\s*:\s*)str\((?:source|SOURCE|src|scratch)\.parent\)', r'\1str(_SV_START)', text)
        text = re.sub(r'\bPYTHONPATH=str\((?:source|SOURCE|src|scratch)\.parent\)', 'PYTHONPATH=str(_SV_START)', text)
        # Standalone fixture copies need the member sources; cargo will resolve
        # their custom manifest with the workspace pin set as a starting point.
        text = re.sub(r'(?:source|src) / ([\'\"])Cargo\.lock\1', '_SV_ROOT / "Cargo.lock"', text)
        text = re.sub(r'(?:HERE|_SV_START) / ([\'\"])arena-host/Cargo\.lock\1', '_SV_ROOT / "Cargo.lock"', text)
        text = re.sub(r'(?:(?:pathlib\.)?Path\(__file__\)(?:\.resolve\(\))?)\.parents\[2\]',
                      '_SV_ROOT', text)
        text = re.sub(r'(?:(?:pathlib\.)?Path\(__file__\)(?:\.resolve\(\))?)\.parent\b', '_SV_START', text)
        text = re.sub(r'os\.path\.dirname\(os\.path\.abspath\(__file__\)\)', 'str(_SV_START)', text)
        text = re.sub(r'(\b(?:HERE|TOOLS|_SV_START))\s*/\s*([\'"])arena-host(?:/([^\'"\n]*))?\2',
                      lambda m: '_SV_ROOT / "' + ARENA.as_posix() + ('/' + m[3] if m[3] else '') + '"', text)
    text = re.sub(r'\bfrom (attach_ps5_\w+|test_ps5_\w+)(?= import)',
                  lambda m: 'from ' + modules.get(m[1], m[1]), text)
    text = re.sub(r'(?<!from )\bimport (attach_ps5_\w+|test_ps5_\w+)( as \w+)?',
                  lambda m: 'import ' + modules.get(m[1], m[1]) + (m[2] or (' as ' + m[1] if m[1] in modules else '')), text)
    if moved_python or old.is_relative_to(START):
        nested_dirs = {}
        for src, dst in relevant.items():
            if src.is_relative_to(OLD / 'src'):
                sub = src.relative_to(OLD / 'src')
                dest_sub = dst.relative_to(ARENA / 'src')
                text = text.replace(f'{ARENA}/src/{sub}', dst.as_posix())
                text = text.replace(f'../src/{sub}', f'../src/{dest_sub}')
                if len(sub.parts) > 1 and len(dest_sub.parts) > len(sub.parts):
                    nested_dirs.setdefault(sub.parts[0], set()).add('/'.join(dest_sub.parts[:2]))
        for src, destinations in nested_dirs.items():
            if len(destinations) != 1:
                continue
            dst, = destinations
            text = re.sub(r'''((?:SRC|ARENA) / ['"]|"src", ")''' + re.escape(src) + r'''(?=['"])''',
                          lambda m: m[1] + dst, text)
        for src, dst in relevant.items():
            if src.is_relative_to(OLD / 'src') and len(src.relative_to(OLD / 'src').parts) == 1:
                origin = src.name
                dest = dst.relative_to(ARENA / 'src').as_posix()
                if origin != dest and origin in text:
                    text = re.sub(r'''\b\w+\.with_name\((['"])''' + re.escape(origin) + r'\1\)',
                                  f'(_SV_ROOT / "{dst}")', text)
                    text = re.sub(r'([\'"])(?:src/)?' + re.escape(origin) + r'\1',
                                  lambda m: m[1] + ('src/' if m[0][1:].startswith('src/') else '') + dest + m[1], text)
            if src.stem in modules and src.stem in text:
                rel = dst.relative_to(START).as_posix()
                text = re.sub(r'(?:Path\(__file__\)(?:\.resolve\(\))?)\.with_name\(([\'"])' + re.escape(src.name) + r'\1\)',
                              f'(_SV_START / "{rel}")', text)
                text = re.sub(r'(?<=/ )([\'"])' + re.escape(src.name) + r'\1', f'"{rel}"', text)
                text = re.sub(r'''((?:import_module|find_spec)\(['"])''' + re.escape(src.stem) + r'''(['"])''',
                              r'\g<1>' + modules[src.stem] + r'\2', text)
    if '_SV_' in text and 'import Path as _SV_Path' not in text or (
            text != '' and ('from installers.' in text or 'import installers.' in text or 'from tests.' in text or 'import tests.' in text)
            and 'import Path as _SV_Path' not in text):
        tree = ast.parse(text)
        index = 0
        for i, node in enumerate(tree.body):
            if ((i == 0 and isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant)
                 and isinstance(node.value.value, str)) or
                (isinstance(node, ast.ImportFrom) and node.module == '__future__')):
                index = node.end_lineno
            else:
                break
        lines = text.splitlines(keepends=True)
        if index == 0:
            while index < len(lines) and lines[index].lstrip().startswith('#'):
                index += 1
        block = ('\nfrom pathlib import Path as _SV_Path\nimport sys as _SV_sys\n'
                 '_SV_START = next((p / "tools/title-startup"\n'
                 '                  for p in _SV_Path(__file__).resolve().parents\n'
                 '                  if (p / "tools/title-startup/installers").is_dir()), None)\n'
                 'if _SV_START is None:  # standalone scratch copy with PYTHONPATH\n'
                 '    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path\n'
                 '                     if (_SV_Path(p) / "installers").is_dir())\n'
                 '_SV_ROOT = _SV_START.parents[1]\n'
                 'if str(_SV_START) not in _SV_sys.path:\n'
                 '    _SV_sys.path.insert(0, str(_SV_START))\n\n')
        text = ''.join(lines[:index]) + block + ''.join(lines[index:])
    return text


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--dry-run', action='store_true')
    parser.add_argument('--census', type=Path, default=REPO / 'target/census')
    parser.add_argument('--runner', type=Path, default=REPO / 'target/run-menu-batch.ps1',
                        help='local runner; pass a private copy when working in a worktree')
    args = parser.parse_args()
    tracked = git_paths('--cached')
    untracked = git_paths('--others', '--exclude-standard', '--', 'tools')
    paths = {p for p in tracked | untracked if (REPO / p).is_file()}
    mapping, unknown = plan(args.census, paths, untracked)
    for path in unknown:
        print(f'UNCLASSIFIED: {path}')
    if unknown:
        parser.error('classify these files in the census or add a system rule; no files moved')
    available = paths | {p for p, q in mapping.items() if q in paths}
    live = {p: q for p, q in mapping.items() if p in paths}
    collisions = [f'{p} -> {q}' for p, q in live.items() if (REPO / q).exists()]
    if collisions or len(set(live.values())) != len(live):
        parser.error(f'layout collisions: {collisions}')
    edits = {}
    for p in sorted(paths):
        q = live.get(p, p)
        if p.suffix == '.rs' and (p.is_relative_to(OLD) or p == START / 'test_ps5_row180_smh_bridge.rs'):
            before = read(p)
            after = rust_paths(before.replace('\r\n', '\n'), p, q, mapping, available)
        elif p.suffix in TEXT and not p.is_relative_to(P('tools/restructure')):
            before = read(p)
            after = rewrite(before.replace('\r\n', '\n'), p, q, mapping, paths)
        else:
            continue
        if after != before.replace('\r\n', '\n'):
            edits[q] = after.replace('\n', '\r\n') if '\r\n' in before else after
    for group in ('installers', 'tests'):
        package = START / group / '__init__.py'
        if package not in paths:
            edits[package] = f'"""PS5 title startup {group}, grouped by engine subsystem."""\n'
    if args.runner.is_file():
        runner = args.runner.read_bytes().decode('utf-8')
        changed_runner = rewrite(runner, P('target/run-menu-batch.ps1'), P('target/run-menu-batch.ps1'), mapping, paths)
    else:
        runner = changed_runner = None
    locks = [p for p in (LOCK, STREAM_LOCK) if p in paths]
    if locks:
        edits[P('Cargo.lock')] = merged_lock([P('Cargo.lock'), *locks])
    for p, q in sorted(live.items()):
        print(f'{"MOVE" if p in tracked else "UNTRACKED MOVE"} {p} -> {q}')
        if not args.dry_run:
            (REPO / q).parent.mkdir(parents=True, exist_ok=True)
            if p in tracked:
                run('git', 'mv', '--', str(p), str(q))
            else:
                (REPO / p).rename(REPO / q)
    for p, text in edits.items():
        print(f'EDIT {p}')
        if not args.dry_run:
            (REPO / p).write_bytes(text.encode('utf-8'))
    for p in locks:
        print(f'RETIRE {p} (merged into workspace lock)')
        if not args.dry_run:
            if p in tracked:
                run('git', 'rm', '--', str(p))
            else:
                (REPO / p).unlink()
    if changed_runner != runner:
        print(f'EDIT {args.runner}')
        if not args.dry_run:
            args.runner.write_bytes(changed_runner.encode('utf-8'))


if __name__ == '__main__':
    main()
