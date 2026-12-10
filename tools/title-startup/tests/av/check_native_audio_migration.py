"""GPU-free migration checks: external source consumers, DLL exports, bridge preflight.
Usage: py -3.12 -B tools/title-startup/tests/av/check_native_audio_migration.py [--dll PATH]
No DLL is loaded and no title/device code is executed.
"""
from pathlib import Path
import argparse
import ast
import json
import re
import struct
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / 'tools/title-startup'))
from installers.av.attach_ps5_native_audio import EXPORTS


def pe_exports(path):
    data = path.read_bytes()
    pe, = struct.unpack_from('<I', data, 0x3c)
    assert data[pe:pe+4] == b'PE\0\0'
    machine, count = struct.unpack_from('<HH', data, pe+4)
    assert machine == 0x8664
    optional_size, = struct.unpack_from('<H', data, pe+20)
    optional = pe+24
    assert struct.unpack_from('<H', data, optional)[0] == 0x20b
    export_rva, = struct.unpack_from('<I', data, optional+112)
    sections = []
    for i in range(count):
        start = optional+optional_size+40*i
        virtual_size, va, raw_size, raw = struct.unpack_from('<IIII', data, start+8)
        sections.append((va, max(virtual_size, raw_size), raw))
    def off(rva):
        for va, size, raw in sections:
            if va <= rva < va+size:
                return raw+rva-va
        raise AssertionError(f'RVA not in PE section: {rva:#x}')
    directory = off(export_rva)
    n, = struct.unpack_from('<I', data, directory+24)
    names, = struct.unpack_from('<I', data, directory+32)
    result = set()
    for i in range(n):
        name, = struct.unpack_from('<I', data, off(names)+4*i)
        start = off(name)
        result.add(data[start:data.index(b'\0', start)].decode('ascii'))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--dll', type=Path)
    args = parser.parse_args()
    vendor = ROOT/'third_party/KytyPS5'
    pattern = re.compile(r'Libs::Audio|\bInitAudio_1\w*|\bInitVoice_1\b|#include\s+["<]libs/(?:audio|ajm|acm|spatialRenderer|ngs2|dualSenseHaptics)')
    hits = []
    for scope in (vendor/'src', vendor/'tests'):
        for path in scope.rglob('*'):
            if path.suffix not in {'.cpp','.h','.hpp','.c','.cc'} or path.is_relative_to(vendor/'src/libs'):
                continue
            for number, line in enumerate(path.read_text(encoding='utf8').splitlines(), 1):
                if pattern.search(line):
                    hits.append(f'{path.relative_to(ROOT)}:{number}:{line.strip()}')
    assert not hits, '\n'.join(hits)
    bridge = (ROOT/'tools/kyty/bridge/sv_kyty_bridge.cpp').read_text(encoding='utf8')
    preflight = bridge.split('kNativeAudioExports[] = {',1)[1].split('};',1)[0]
    names = re.findall(r'"(skylinevice_native_\w+)"', preflight)
    assert names == [e.decode() for e in EXPORTS]
    assert len(names) == len(set(names)) == 61
    for name in ('spawn','join','resolve'):
        assert f'skylinevice_kyty_audio_{name}' in bridge
    lifecycle = (ROOT/'crates/skylinevice-arena-host/src/av/sv_audio_lifecycle.rs').read_text(encoding='utf8')
    assert 'set_worker_host' in lifecycle and 'set_path_resolver' in lifecycle
    assert 'guest::shutdown()' in lifecycle and 'guest::initialize()' in lifecycle
    emu = (vendor/'src/emulator.cpp').read_text(encoding='utf8')
    assert emu.index('ShutdownNativeAudio()') < emu.index('rt->Clear()')
    result = {'external_legacy_source_references':0,'audited_imports':len(names),
              'bridge_preflight':'matches installer exactly','device_code_executed':False}
    if args.dll:
        exports = pe_exports(args.dll)
        expected = set(names) | {'skylinevice_native_audio_initialize','skylinevice_native_audio_shutdown'}
        assert expected <= exports, sorted(expected-exports)
        result['dll'] = str(args.dll.resolve())
        result['native_exports_verified'] = len(expected)
    print(json.dumps(result, indent=2))

if __name__ == '__main__':
    main()
