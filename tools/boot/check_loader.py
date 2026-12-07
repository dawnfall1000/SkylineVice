"""Offline loader gate for a staged PE: non-arena imports equal the stock PE, every arena import is a DLL export.

usage: py -3.12 check_loader.py <stage-dir> [--stock-pe P]
Needs <stage>/pe-armed-imports.txt and <stage>/dll-exports.txt (llvm-readobj --coff-imports / --coff-exports),
and llvm-readobj on PATH (stage-gate.sh sets this up).
"""
import argparse
from pathlib import Path
import re
import subprocess


def imports(text):
    result = {}
    for block in re.findall(r'(?m)^Import \{\n(.*?)^\}', text, re.S):
        dll, = re.findall(r'(?m)^  Name: (\S+)$', block)
        assert dll not in result, dll
        result[dll] = re.findall(r'(?m)^  Symbol: (.*?) \((\d+)\)$', block)
    assert result and all(result.values()), 'missing or malformed COFF imports'
    return result


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('stage', type=Path)
    ap.add_argument('--stock-pe', type=Path, default=Path('D:/SkylineVice/target/ps5-boot-current/retail.exe'))
    a = ap.parse_args()
    stock_imports = imports(subprocess.check_output(
        ['llvm-readobj', '--coff-imports', str(a.stock_pe)], encoding='utf-8'))
    armed = imports((a.stage / 'pe-armed-imports.txt').read_text(encoding='utf-8-sig'))
    symbols = armed.pop('skylinevice_arena.dll')
    assert all(n for n, _ in symbols), 'unnamed arena import'
    assert armed == stock_imports, 'non-arena PE imports differ from the pinned stock PE'
    text = (a.stage / 'dll-exports.txt').read_text(encoding='utf-8-sig')
    exports = re.findall(r'(?m)^  Name: (\S+)$', text)
    assert exports and len(exports) == len(set(exports)), 'missing or duplicate DLL exports'
    missing = sorted({n for n, _ in symbols} - set(exports))
    print('Non-arena PE imports match stock:', sum(map(len, armed.values())), 'entries')
    print('Arena PE imports:', len(symbols), 'DLL exports:', len(exports))
    print('unresolved armed:', missing)
    if missing:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
