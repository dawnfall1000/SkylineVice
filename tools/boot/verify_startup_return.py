"""Check one complete CDB run; never accept post-skip progress as normal execution."""
import argparse
import json
from pathlib import Path


def inspect(lines):
    start = exit_line = drained = cutoff = None
    ready = False
    for n, line in enumerate(lines, 1):
        if line.startswith('SURVEY_READY'):
            if ready:
                raise ValueError('multiple sessions in input')
            ready = True
        if not ready:
            continue
        if line.startswith('SURVEY '):
            event = json.loads(line.removeprefix('SURVEY '))
            if event.get('action') in ('skip', 'stop') or event.get('priorSkip'):
                cutoff = n
                break
        if line.startswith('SURVEY_STOP '):
            cutoff = n
            break
        if not line.startswith('R25W '):
            continue
        f = dict(word.split('=', 1) for word in line.split() if '=' in word)
        key = f.get('pkg'), f.get('site'), f.get('tag')
        if f.get('unreadable') or not f.get('tid'):
            continue
        if key == ('w1', '0449C6EE', 'startup_group_main_enter'):
            if start:
                raise ValueError('multiple startup groups: require separate attribution')
            if f.get('sched') and int(f['sched'], 16):
                start = (f['tid'], int(f['sched'], 16), n)
        elif start and key == ('a3', '081E776B', 'row189_cpu_exit') and int(f.get('al', '0'), 16) == 1:
            exit_line = n
        elif start and exit_line and key == ('w1', '0449C70B', 'startup_group_main_return'):
            if (f['tid'], int(f.get('sched', '0'), 16)) == start[:2] and int(f.get('pending_b0', '1'), 16) == 0:
                drained = n
    return {'group_entry': start and start[2], 'row189_success': exit_line, 'group_drained': drained, 'first_survey_cutoff': cutoff}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('log', type=Path)
    args = parser.parse_args()
    with args.log.open(encoding='utf-8', errors='replace') as stream:
        result = inspect(stream)
    print(json.dumps(result))
    raise SystemExit(0 if result['group_drained'] else 1)
