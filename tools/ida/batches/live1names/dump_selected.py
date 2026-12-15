"""Run the stock pseudo-C dumper on a selected VA list into an empty staging directory.

Usage inside IDA: dump_selected.py STAGE --only HEX_VA_LIST
The selection adapter leaves the full, shared dump and repository tool untouched.
"""
from pathlib import Path
import json
import idc

out, flag, selection = idc.ARGV[1:]
assert flag == '--only'
starts = [int(s, 16) for s in Path(selection).read_text(encoding='ascii').splitlines()]
assert starts and starts == sorted(set(starts))
base = Path(__file__).resolve().parents[4] / 'tools/ida/export-db/dump_pseudoc.py'
script = base.read_text(encoding='utf-8')

def replace(old, new):
    global script
    assert script.count(old) == 1, old
    script = script.replace(old, new)

replace('out, shard, shards = idc.ARGV[1], int(idc.ARGV[2]), int(idc.ARGV[3])', 'out, shard, shards = out, 0, 1')
replace('enumerate(idautils.Functions())', 'enumerate(starts)')
replace('MAX_BYTES = 0x18000', 'MAX_BYTES = 0x23000')
# Existing files are kept only in the private staging directory (resume). A new
# dump is atomically installed there so an interrupted call cannot leave half a C file.
replace("    with open(path, 'w', encoding='utf-8', errors='replace', newline='\\n') as handle:\n        handle.write('\\n'.join(lines) + '\\n' + body + '\\n')", "    with open(path+'.tmp', 'w', encoding='utf-8', errors='replace', newline='\\n') as handle:\n        handle.write('\\n'.join(lines) + '\\n' + body + '\\n')\n    os.replace(path+'.tmp', path)")
replace("    comment = idc.get_func_cmt(start, 1) or idc.get_func_cmt(start, 0) or ''", "    comment = ' | '.join(c for rpt in (1, 0) if (c := idc.get_func_cmt(start, rpt)))")
replace("comment.replace('\\n', ' | ')[:1500]", "comment.replace('\\n', ' | ')")
replace('    if count % 2000 == 0:', '    if count % 100 == 0:')
timeouts_path = Path(__file__).resolve().parents[4] / 'target/ida-live1names/pseudoc-timeout-fallbacks.json'
timeouts = {int(k,16):v for k,v in json.loads(timeouts_path.read_text()).items()} if timeouts_path.exists() else {}
replace('    if size > MAX_BYTES:', "    if start in timeouts:\n        reason = timeouts[start]\n    elif size > MAX_BYTES:")
exec(compile(script, str(base), 'exec'))
