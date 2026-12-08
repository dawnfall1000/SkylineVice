"""Resolve merge conflicts in files where both sides only REMOVED lines from a list:
keep the lines present on both sides of each conflict hunk (the union of the removals).
  py -3.12 tools/restructure/resolve_removal_conflicts.py <file> [...]
A hunk containing a line that looks like a size assertion tuple is left for manual repair and reported."""
import re, sys
for path in sys.argv[1:]:
    raw = open(path, 'rb').read().decode('utf8')
    nl = '\r\n' if '\r\n' in raw else '\n'
    out, ours, theirs, state, manual = [], [], [], 0, 0
    for line in raw.split(nl):
        if line.startswith('<<<<<<< '): state, ours, theirs = 1, [], []; continue
        if line.startswith('=======') and state == 1: state = 2; continue
        if line.startswith('>>>>>>> ') and state == 2:
            if any(re.fullmatch(r'\s*\(\d+(, \d+)+\),?', l) for l in ours + theirs):
                out += ['<<<<<<< MANUAL'] + ours + ['======='] + theirs + ['>>>>>>> MANUAL']; manual += 1
            else:
                keep = set(theirs); out += [l for l in ours if l in keep]
            state = 0; continue
        (out if state == 0 else ours if state == 1 else theirs).append(line)
    open(path, 'wb').write(nl.join(out).encode('utf8'))
    print(path, 'manual hunks:', manual)
