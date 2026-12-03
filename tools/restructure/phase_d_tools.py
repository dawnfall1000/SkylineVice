#!/usr/bin/env python3
"""Move flat Wave 4 tooling, update references, and track the menu runner.

Run in the destination checkout. Before merging the Wave 4 commit into an
older branch, copy this script there and use --local-target to read the old
runner and optional profiles from an existing checkout's target directory.
"""

import argparse
import posixpath
import re
import subprocess
from collections import Counter
from pathlib import Path, PurePosixPath as P

REPO = Path(__file__).resolve().parents[2]
START = P('tools/title-startup')
BOOT = P('tools/boot')
CENSUS = P('tools/census')
QUALITY = P('tools/quality')
PROVIDERS = P('tools/providers')
COVERAGE = START / 'coverage'
ATTACH = START / 'installers/abi/attach_ps5_arena.py'
RUNNER = BOOT / 'run-menu-batch.ps1'
SHIM = P('target') / RUNNER.name
SHIM_TEXT = ("# Compatibility entry point; the boot runner is tracked under tools/boot.\n"
             "& (Get-Process -Id $PID).Path -NoProfile -File (Join-Path $PSScriptRoot '../tools/boot/run-menu-batch.ps1') @args\n"
             "exit $LASTEXITCODE\n")
LOCAL_BOOT = ('run-scene-final.ps1', 'ps5-retail-ui-bank-publication.cdb',
              'ps5-retail-ui-content-identity.cdb', 'ps5-ordered-ui-movie-witness.cdb',
              'ps5-ordered-distinct-movie.js')
TEXT = {'.md', '.py', '.ps1', '.cdb', '.js', '.cmake', '.patch', '.cpp', '.rs',
        '.toml', '.json', '.tsv', '.yml', '.yaml', '.sh'}


def git(*args, capture_output=False):
    return subprocess.run(['git', *args], cwd=REPO, check=True, capture_output=capture_output)


def owner(path):
    if path.parent == P('tools') and path.match('ps5-*.py'):
        return CENSUS / path.name
    if path.parent != START:
        return None
    if path.name == 'test_ps5_row180_smh_bridge.rs':
        return START / 'fixtures' / path.name
    if path.suffix in {'.cdb', '.js', '.ps1'}:
        return BOOT / path.name
    if path.suffix in {'.patch', '.cmake', '.cpp'}:
        return PROVIDERS / path.name
    if path.name in {'gen_quality_knob_table.py', 'merge_ps5_quality_knobs.py'}:
        return QUALITY / path.name
    if path.suffix == '.py' and not path.name.startswith(('attach_', 'test_')):
        return CENSUS / path.name
    return None


def replace(text, old, new):
    return text.replace(old, new)


def runner_paths(text):
    # Avoid staging anything until all required inputs have resolved. Keep the
    # caller's working directory for its local target, but anchor source paths
    # to this checkout even when the working directory is another checkout.
    start = text.index('$stage = ')
    end = text.index('New-Item -ItemType Directory $stage', start)
    text = text[:start] + f'''$bootTools = $PSScriptRoot
$attachScript = (Resolve-Path -LiteralPath (Join-Path $bootTools '../../{ATTACH}')).Path
$stage = Join-Path (Get-Location) "target/ps5-boot-native-menu-$Batch"
$base = (Resolve-Path -LiteralPath target/ps5-boot-native-startup-regular-companion).Path
$dllSource = if ($PrebuiltDll) {{ $PrebuiltDll }} else {{ 'target/arena-host/release/skylinevice_arena.dll' }}
$inputs = @((Join-Path $base 'app0'), (Join-Path $base 'libs'), (Join-Path $base 'ps5-boundary-guards.cdb'), $dllSource)
$inputs += @('ps5-menu.cdb', 'ps5-survey-run.ps1', 'ps5-survey.cdb', 'ps5-survey.js' | ForEach-Object {{ Join-Path $bootTools $_ }})
if ($TraceStartupJoin) {{ $inputs += Join-Path $bootTools 'ps5-startup-stall.js' }}
if ($RegularUi) {{ $inputs += Join-Path $bootTools 'ps5-retail-ui-bank-publication.cdb' }}
if ($TraceStartupJoin) {{ $inputs += Join-Path $bootTools 'ps5-ordered-ui-movie-witness.cdb' }}
if ($TraceDistinctMovie) {{ $inputs += Join-Path $bootTools 'ps5-ordered-distinct-movie.js' }}
$inputs += @($KernelProvider, $LibcProvider) | Where-Object {{ $_ }}
foreach ($path in $inputs) {{ $null = Resolve-Path -LiteralPath $path }}
$titleSource = if ($PrebuiltPe) {{ $PrebuiltPe }} else {{ 'target/ps5-boot-current/retail.exe' }}
$null = Get-Item -LiteralPath $titleSource
''' + text[end:]
    text = text.replace("$dllSource = if ($PrebuiltDll) { $PrebuiltDll } else { 'target/arena-host/release/skylinevice_arena.dll' }\nCopy-Item", 'Copy-Item')
    text = text.replace('Get-Content tools/boot/ps5-menu.cdb -Raw', "Get-Content -LiteralPath (Join-Path $bootTools 'ps5-menu.cdb') -Raw")
    text = text.replace('(Resolve-Path tools/boot/ps5-survey-run.ps1).Path', "Join-Path $bootTools 'ps5-survey-run.ps1'")
    text = text.replace('Copy-Item tools/boot/ps5-survey.cdb,tools/boot/ps5-survey.js',
                        "Copy-Item -LiteralPath (Join-Path $bootTools 'ps5-survey.cdb'), (Join-Path $bootTools 'ps5-survey.js')")
    text = text.replace(f'py -3.12 {ATTACH} target/ps5-boot-current/retail.exe', 'py -3.12 $attachScript $titleSource')
    # CDB resolves these from the stage, not the caller or PowerShell source.
    text = re.sub(r"'((?:\$\$><|\.scriptload ))D:/SkylineVice/(?:target|tools/boot)/([^';]+)(;?)'",
                  lambda m: "('" + m[1] + "' + ((Join-Path $bootTools '" + m[2] + "').Replace('\\', '/'))"
                  + (" + ';'" if m[3] else '') + ')', text)
    text = text.replace('Copy-Item -LiteralPath $PrebuiltPe -Destination', 'Copy-Item -LiteralPath $titleSource -Destination')
    return text


def rewrite(text, old, new, mapping):
    if old.suffix == '.md':
        def link(match):
            target = P(posixpath.normpath((old.parent / match[1]).as_posix()))
            if target == P('crates/ps5-shader-census.py'):  # pre-existing broken link
                target = P('tools/ps5-shader-census.py')
            if target not in mapping:
                return match[0]
            return '(' + posixpath.relpath(mapping[target].as_posix(), new.parent.as_posix())

        text = re.sub(r'(?<=\])\(([^\s:#)]+)', link, text)
    literals = {p.as_posix(): q.as_posix() for p, q in mapping.items()}
    if old.name == 'python_split_plan.tsv':
        for p, q in mapping.items():
            if p.parent == START:
                for group in ('boot-tooling', 'quality', 'sched', 'rt'):
                    literals[f'title-startup/tools/{group}/{p.name}'] = q.as_posix()
    if old == P('tools/restructure/phase_a_layout.py'):
        # The old runner default and source fixture are intentional in Phase A:
        # it works on pre-Wave-4 inputs. Let it handle the relocated fixture too.
        literals.pop(SHIM.as_posix())
        text = replace(text, "p == START / 'test_ps5_row180_smh_bridge.rs'",
                       "p.name == 'test_ps5_row180_smh_bridge.rs'")
    literals |= {p.replace('/', '\\'): q.replace('/', '\\') for p, q in literals.items()}
    matches = [p for p in literals if p in text]
    if matches:
        text = re.sub('|'.join(map(re.escape, sorted(matches, key=len, reverse=True))),
                      lambda m: literals[m[0]], text)
    if new == RUNNER:
        if '$bootTools = $PSScriptRoot' not in text:
            text = runner_paths(text)
        witness = 'ps5-retail-ui-content-identity.cdb'
        if witness not in text:
            text = replace(text, "if ($RegularUi) { $inputs += Join-Path $bootTools 'ps5-retail-ui-bank-publication.cdb' }",
                           "if ($RegularUi) {\n"
                           "    $inputs += Join-Path $bootTools 'ps5-retail-ui-bank-publication.cdb'\n"
                           f"    $inputs += Join-Path $bootTools '{witness}'\n}}")
            text = replace(text, '$profile | Set-Content',
                           f"if ($RegularUi) {{ Copy-Item -LiteralPath (Join-Path $bootTools '{witness}') -Destination $stage }}\n"
                           '$profile | Set-Content')
        text = text.rstrip() + '\n'
    if new in {BOOT / 'ps5-menu.cdb', BOOT / 'ps5-retail-ui-content-identity.cdb'}:
        # The profile is executed in the stage; the recursive witness must
        # resolve there too. The runner stages it only when the UI flag is on.
        text = replace(text, 'D:/SkylineVice/tools/boot/ps5-retail-ui-content-identity.cdb',
                       'ps5-retail-ui-content-identity.cdb')
    if new == BOOT / 'run-scene-final.ps1':
        text = replace(text, 'tools/title-startup/attach_ps5_arena.py', str(ATTACH))
        text = replace(text, f'py -3.12 {ATTACH}', f"py -3.12 (Join-Path $PSScriptRoot '../../{ATTACH}')")
        text = replace(text, 'Copy-Item tools/boot/ps5-native.cdb', "Copy-Item (Join-Path $PSScriptRoot 'ps5-native.cdb')")
    if old != new and old.parent == P('tools') and old.suffix == '.py':
        text = replace(text, 'Path(__file__).resolve().parents[1]', 'Path(__file__).resolve().parents[2]')
    if old != new and new == START / 'fixtures/test_ps5_row180_smh_bridge.rs':
        text = replace(text, '"../../crates/', '"../../../crates/')
    if new == BOOT / 'coverage-capture.ps1':
        for name in ('build.ps1', 'run-direct.ps1', 'patch-av.ps1'):
            text = replace(text, f"$PSScriptRoot 'coverage/{name}'", f"$PSScriptRoot '../title-startup/coverage/{name}'")
        text = replace(text, "$PSScriptRoot 'coverage_resolve.py'", "$PSScriptRoot '../census/coverage_resolve.py'")
        text = replace(text, "$derivedF = Join-Path (Split-Path $runnerF) ((Split-Path $runnerF -Leaf) -replace '\\.ps1$', '.coverage.ps1')",
                       "# Keep generated source in the capture directory, but preserve the original source root.\n"
                       "$runnerRoot = (Split-Path $runnerF).Replace(\"'\", \"''\")\n"
                       "$derived = $derived.Replace('$PSScriptRoot', \"'$runnerRoot'\")\n"
                       "$derivedF = Join-Path $out 'run-menu-batch.coverage.ps1'")
    if old == COVERAGE / 'test-survey.ps1':
        text = replace(text, '$tools = Split-Path $PSScriptRoot -Parent', "$tools = Join-Path $PSScriptRoot '../../boot'")
    if old.name == 'test_ps5_prim_menugaps.py':
        text = replace(text, '(HERE / fname).read_text()', "(ROOT / 'tools/boot' / fname).read_text()")
    if old.name == 'test_ps5_rt_trace_srt.py' and "_SV_ROOT / 'tools/census'" not in text:
        text = replace(text, 'import ps5_rt_srt_scan as scan',
                       "_SV_sys.path.insert(0, str(_SV_ROOT / 'tools/census'))\nimport ps5_rt_srt_scan as scan")
    if old.name == 'test_ps5_quality_knobs.py':
        text = replace(text, '"run merge_ps5_quality_knobs.py"', '"run tools/quality/merge_ps5_quality_knobs.py"')
    if old == P('README.md'):
        line = 'The stage-local profile lets normal startup continue'
        text = replace(text, line, 'The tracked [menu boot runner](tools/boot/run-menu-batch.ps1) prepares a fresh stage from the repository root.\n\n' + line) if 'The tracked [menu boot runner]' not in text else text
    return text


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--dry-run', action='store_true', help='report moves/edits without writing')
    parser.add_argument('--local-target', type=Path, default=REPO / 'target',
                        help='source of the local runner and its optional debugger profiles (read only if external)')
    args = parser.parse_args()
    paths = {P(p) for p in git('ls-files', '-z', capture_output=True).stdout.decode('utf-8').split('\0') if p}
    paths = {p for p in paths if (REPO / p).is_file() and p != P('tools/restructure/phase_d_tools.py')}
    live = {p: q for p in paths if (q := owner(p))}
    mapping = live | {P('target') / name: BOOT / name for name in (RUNNER.name, *LOCAL_BOOT)}
    for p in paths:
        if p.parent in {PROVIDERS, BOOT, QUALITY, CENSUS} and p.name not in (*LOCAL_BOOT, RUNNER.name):
            mapping.setdefault(START / p.name, p)
            if p.match('ps5-*.py'):
                mapping.setdefault(P('tools') / p.name, p)
    mapping[START / 'test_ps5_row180_smh_bridge.rs'] = START / 'fixtures/test_ps5_row180_smh_bridge.rs'
    collisions = [f'{p} -> {q}' for p, q in live.items() if (REPO / q).exists()]
    if collisions:
        parser.error('layout collisions: ' + ', '.join(sorted(collisions)))

    copies = {}
    for name in (RUNNER.name, *LOCAL_BOOT):
        dest = BOOT / name
        src = args.local_target / name
        if name == RUNNER.name:
            legacy = src.with_name('run-menu-batch.legacy.ps1')
            if legacy.is_file() and (not src.is_file() or src.read_text(encoding='utf-8-sig') == SHIM_TEXT):
                src = legacy
        if not (REPO / dest).is_file() and src.is_file():
            copies[dest] = src
    if not (REPO / RUNNER).is_file() and RUNNER not in copies:
        parser.error('local menu runner unavailable; pass --local-target')
    if RUNNER in copies and 'param(' not in copies[RUNNER].read_text(encoding='utf-8-sig'):
        parser.error('expected the original menu runner, not a shim; pass --local-target')

    edits = {}
    rewrites = Counter()
    for old in sorted(paths):
        if old.suffix not in TEXT and old.name != '.gitignore':
            continue
        source = (REPO / old).read_bytes()
        if b'\x00' in source:  # Skip binary evidence files.
            continue
        try:
            before = source.decode('utf-8')
        except UnicodeDecodeError:
            continue
        new = live.get(old, old)
        after = rewrite(before, old, new, mapping)
        # Git for Windows may check the runner out as CRLF; do not rewrite it
        # merely to normalize the newline appended by rewrite().
        comparable = after.replace('\r\n', '\n') if new == RUNNER else after
        original = before.replace('\r\n', '\n') if new == RUNNER else before
        if comparable != original:
            edits[new] = after.encode('utf-8')
            rewrites[new.suffix or new.name] += 1
    for dest, src in copies.items():
        before = src.read_text(encoding='utf-8-sig')
        edits[dest] = rewrite(before, P('target') / dest.name, dest, mapping).encode('utf-8')
    shim = REPO / SHIM
    if SHIM in paths:
        parser.error('the compatibility shim must not be tracked')
    shim_needed = not shim.is_file() or shim.read_text(encoding='utf-8-sig') != SHIM_TEXT
    for old, new in sorted(live.items()):
        print(f'MOVE {old} -> {new}')
        if not args.dry_run:
            (REPO / new).parent.mkdir(parents=True, exist_ok=True)
            git('mv', '--', str(old), str(new))
    for dest, data in edits.items():
        print(f'COPY {copies[dest]} -> {dest}' if dest in copies else f'EDIT {dest}')
        if not args.dry_run:
            (REPO / dest).parent.mkdir(parents=True, exist_ok=True)
            (REPO / dest).write_bytes(data)
    if copies and not args.dry_run:
        git('add', '--', *map(str, copies))
    if shim_needed:
        print(f'SHIM {SHIM} -> {RUNNER}')
        if not args.dry_run:
            shim.parent.mkdir(parents=True, exist_ok=True)
            shim.write_text(SHIM_TEXT, encoding='utf-8')
    print(f'{len(live)} moves; {len(copies)} copies; {sum(rewrites.values())} tracked files rewritten; '
          f'{int(shim_needed)} shim updates. Edits by suffix: {dict(sorted(rewrites.items()))}')


if __name__ == '__main__':
    main()
