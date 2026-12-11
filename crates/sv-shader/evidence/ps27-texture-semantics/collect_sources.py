#!/usr/bin/env python3
"""CPU-only public-primary-source pinning, not shader/hardware execution.

Cache is local/ignored. Retains source hashes and extracted line/page locators,
not third-party payloads in the committed evidence. Uses pypdf==6.5.0 for PDFs.
"""
from pathlib import Path
import concurrent.futures
import hashlib
import html
import importlib
import json
import re
import subprocess
import sys
import urllib.request

ROOT = Path(__file__).resolve().parent
CACHE = ROOT / '_cache'
CACHE.mkdir(exist_ok=True)
sys.path.insert(0, str(CACHE / 'python'))
pypdf = importlib.import_module('pypdf')

BASELINE = '7e9e7b931de5099160537e1f0b61fc58fedc67d0'
LLVM = '3b5b5c1ec4a3095ab096dd780e84d7ab81f3d7ff'
LLPC = '40cb8d95ad8d6f7f1652e3fd47d39667594cce08'
PAL = 'c5e800072a32f68b6ccc4422936d96167c6e0728'
SOURCES: list[tuple[str, str, str]] = [
    ('sony-nonorthogonal', 'https://patents.google.com/patent/US11238639B2/en', 'patent'),
    ('sony-per-pixel-scale', 'https://patents.google.com/patent/US9652882B2/en', 'patent'),
    ('amd-angular-lod', 'https://patents.google.com/patent/US8330767B2/en', 'patent'),
    ('amd-vrs', 'https://patents.google.com/patent/US10510185B2/en', 'patent'),
    ('llvm-wqm', f'https://raw.githubusercontent.com/llvm/llvm-project/{LLVM}/llvm/lib/Target/AMDGPU/SIWholeQuadMode.cpp', 'text'),
    ('llpc-misc', f'https://raw.githubusercontent.com/GPUOpen-Drivers/llpc/{LLPC}/lgc/builder/MiscBuilder.cpp', 'text'),
    ('llpc-image', f'https://raw.githubusercontent.com/GPUOpen-Drivers/llpc/{LLPC}/lgc/builder/ImageBuilder.cpp', 'text'),
    ('llpc-discard', f'https://raw.githubusercontent.com/GPUOpen-Drivers/llpc/{LLPC}/lgc/lowering/LowerImageDerivatives.cpp', 'text'),
    ('pal-gfx10-sampler', f'https://raw.githubusercontent.com/GPUOpen-Drivers/pal/{PAL}/src/core/hw/gfxip/gfx9/chip/gfx10_sq_ko_reg.h', 'text'),
    ('rdna2-isa', 'https://gpuopen.com/download/rdna2-shader-instruction-set-architecture.pdf', 'pdf'),
    ('r600-isa', 'https://docs.amd.com/api/khub/documents/_8iTi6Mi8l0HpFCy7MHNEA/content', 'pdf'),
]

def sha(b):
    return hashlib.sha256(b).hexdigest()

def fetch(url, dest):
    if dest.exists():
        return dest.read_bytes()
    req = urllib.request.Request(url, headers={'User-Agent': 'PrimarySourceEvidenceCollector/1.0'})
    with urllib.request.urlopen(req, timeout=100) as response:
        data = response.read()
    dest.write_bytes(data)
    return data

def collect(item):
    key, url, kind = item
    raw = fetch(url, CACHE / (key + ('.html' if kind == 'patent' else '.pdf' if kind == 'pdf' else '.txt')))
    receipt = {'id': key, 'url': url, 'sha256': sha(raw), 'bytes': len(raw), 'kind': kind}
    if kind == 'patent':
        markup = raw.decode('utf-8')
        match = re.search(r'https://patentimages[^"<> ]+\.pdf', markup)
        if match is None:
            raise RuntimeError('No published PDF found: ' + key)
        pdf_url = match.group(0)
        pdf = fetch(pdf_url, CACHE / (key + '.pdf'))
        receipt['html_sha256'] = receipt.pop('sha256')
        receipt['pdf_url'] = pdf_url
        receipt['sha256'] = sha(pdf)
        receipt['pdf_bytes'] = len(pdf)
        raw = pdf
        kind = 'pdf'
        # Preserve stable paragraph ids in a local searchable text extraction.
        descriptions = re.findall(r'<div[^>]*class="description-paragraph"[^>]*>.*?</div>', markup, re.S)
        cleaned = [html.unescape(re.sub('<[^>]+>', ' ', s)) for s in descriptions]
        (CACHE / (key + '-paragraphs.txt')).write_text('\n'.join(re.sub(r'\s+', ' ', s).strip() for s in cleaned), encoding='utf-8', newline='\n')
    if kind == 'pdf':
        reader = pypdf.PdfReader(CACHE / (key + '.pdf'))
        text = '\n\n'.join(f'=== PDF PAGE {i + 1} ===\n{page.extract_text()}' for i, page in enumerate(reader.pages))
        receipt['pdf_pages'] = len(reader.pages)
        receipt['text_sha256'] = sha(text.encode())
        (CACHE / (key + '-pages.txt')).write_text(text, encoding='utf-8', newline='\n')
    else:
        text = raw.decode('utf-8')
        receipt['lines'] = len(text.splitlines())
    return receipt

def main():
    receipts: list[dict] = []
    with concurrent.futures.ThreadPoolExecutor(5) as pool:
        for item, future in zip(SOURCES, [pool.submit(collect, item) for item in SOURCES]):
            try:
                receipt = future.result()
            except Exception as exc:
                receipt = {'id': item[0], 'url': item[1], 'error': str(exc)}
            receipts.append(receipt)
    failures = [row for row in receipts if 'error' in row]
    if failures:
        raise RuntimeError('Primary source collection failed: ' + json.dumps(failures))
    for name in ['README.md', 'provenance.json', 'primary-xml-audit.json']:
        path = 'crates/sv-shader/evidence/ps27-derivative/' + name
        raw = subprocess.check_output(['git', 'show', BASELINE + ':' + path], cwd=ROOT)
        receipts.append({'id': 'baseline-' + name, 'url': f'git:{BASELINE}:{path}', 'sha256': sha(raw), 'bytes': len(raw)})
    result = {'schema_version': 1, 'baseline_git': BASELINE, 'extractor': {'pypdf': pypdf.__version__, 'text_pages_are_one_based': True}, 'sources': receipts, 'tests_executed': False, 'gpu_executed': False, 'shader_acceptance': False}
    previous = ROOT / 'sources.json'
    if previous.exists():
        old = json.loads(previous.read_text(encoding='utf-8'))
        expected = {s['id']: s.get('sha256') for s in old['sources']}
        for row in receipts:
            if expected.get(row['id']) and expected[row['id']] != row.get('sha256'):
                raise RuntimeError('Source hash mismatch: ' + str(row['id']))
    previous.write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8', newline='\n')
    print(json.dumps(result, indent=2))

if __name__ == '__main__':
    main()
