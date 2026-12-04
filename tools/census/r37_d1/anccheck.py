exec(open(r"D:/SkylineVice/target/wk-r37-d1/decide2.py").read().split("\n# MAIN\n")[0])
import subprocess
seen = collections.Counter()
info = {}
for x in R:
    d = decide(x)
    if d and d[1] == 'unreachable' and 'path ancestor' in d[3]:
        e = re.search(r'path ancestor (\w+) \(stock call -> (\w+)', d[3])
        seen[(e.group(1), e.group(2), d[2])] += 1
for (e, t, o), n in seen.items():
    pat = t.lstrip('0').lower()
    hits = subprocess.run(['rg', '-il', '--no-messages', f'0x0?{pat[:-4]}_?{pat[-4:]}|{t}', 'crates', 'tools/title-startup/installers'],
                          cwd='D:/SkylineVice-wt/r37-d1', capture_output=True, text=True).stdout.split()
    print(n, e, '->', t, o, '| refs to callee:', hits[:6])
