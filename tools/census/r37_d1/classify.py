exec(open(r"D:/SkylineVice/target/wk-r37-d1/prelude.py").read())
import sys


def norm(s):
    s = s.strip().upper().replace('0X', '')
    m = re.match(r'([0-9A-F]{5,8})', s)
    return m.group(1).zfill(8) if m else None


later = collections.defaultdict(list)
for f in glob.glob(r"D:/SkylineVice/target/census/r*-gates-*.tsv"):
    b = os.path.basename(f)
    if 'master' in b or b == 'r24-gates-g3.tsv' or 'package-report' in b or b.startswith('r37-'):
        continue
    for r in csv.DictReader(open(f, encoding='utf-8-sig'), delimiter='\t'):
        k = norm(r.get('site_elf') or '')
        if k:
            later[k].append(dict(r, _file=b))
for x in R:
    k = norm(x['site_elf'])
    L = later.get(k, [])
    x['later_closed'] = [l for l in L if (l.get('fix_status') or '').strip() == 'closed']
    x['later_open'] = [l for l in L if (l.get('fix_status') or '').strip() != 'closed']


def cat(x):
    if x['site']:
        return 'site-patched'
    if x['later_closed']:
        return 'later-closed'
    if x['sinkd']:
        return 'sink-native'
    if x['anc']:
        return 'anc-patched'
    if x['fnd']:
        return 'fn-patched'
    return 'sink:' + str(x['sink'])


for x in R:
    x['cat'] = cat(x)
# MAIN
if __name__ == "__main__":
    print(C(x['cat'] for x in R).most_common(80))
    if len(sys.argv) > 1:
        for x in R:
            if re.fullmatch(sys.argv[1], x['cat']):
                r = x['r']
                print(r['site_elf'], r['function'][:40], '|', r['condition'][:60], '|', r['stock_evidence'][-90:], '|', r['note'][:80], '| site', x['site'], '| anc', x['anc'], '| fn', x['fnd'], '| later', [(l['_file'], l.get('fix_status'), (l.get('note') or '')[:60]) for l in x['later_closed'] + x['later_open']][:3])
