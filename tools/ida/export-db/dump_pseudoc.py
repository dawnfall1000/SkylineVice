"""Dump Hex-Rays pseudo-C for every function of an IDA database as text files, so agents read and
grep files instead of querying a database. Run under idat on a private copy (never the canonical
file); several copies can run in parallel, one shard each:

  idat -A -L<log> -S"tools/ida/export-db/dump_pseudoc.py <out_dir> <shard> <shards>" <copy>/retail-ro.i64

Output: <out_dir>/<AA>/<AAAAAAAA>.c (AA = top byte of the address), one file per function with a
header (range, name, comment, callers). Existing files are kept, so an interrupted run resumes.
<out_dir>/failed-<shard>.tsv lists functions Hex-Rays could not decompile, <out_dir>/done-<shard>
marks a finished shard. The output is derived from the retail binary: keep it out of git.
Sets DBFL_KILL: the copy is not modified."""
import os
import ida_auto, ida_funcs, ida_hexrays, ida_loader, ida_name, ida_pro, idautils, idc

out, shard, shards = idc.ARGV[1], int(idc.ARGV[2]), int(idc.ARGV[3])
MAX_BYTES = 0x18000  # larger bodies are the ones Hex-Rays gives up on after minutes; listed as failed
ida_auto.auto_wait()
ida_hexrays.init_hexrays_plugin()
os.makedirs(out, exist_ok=True)
failed = open(os.path.join(out, 'failed-%d.tsv' % shard), 'a', encoding='utf-8', newline='\n')
count = 0
for index, start in enumerate(idautils.Functions()):
    if index % shards != shard:
        continue
    folder = os.path.join(out, '%02X' % (start >> 24))
    path = os.path.join(folder, '%08X.c' % start)
    if os.path.exists(path):
        continue
    func = ida_funcs.get_func(start)
    name = ida_name.get_name(start)
    size = func.end_ea - start
    lines = ['// function %08X..%08X %s' % (start, func.end_ea, name)]
    comment = idc.get_func_cmt(start, 1) or idc.get_func_cmt(start, 0) or ''
    if comment:
        lines.append('// comment: ' + comment.replace('\n', ' | ')[:1500])
    callers = []
    for ref in idautils.CodeRefsTo(start, 0):
        owner = ida_funcs.get_func(ref)
        callers.append('//   %08X in %s (%08X)' % (
            ref, ida_name.get_name(owner.start_ea) if owner else '?', owner.start_ea if owner else 0))
        if len(callers) >= 40:
            callers.append('//   ...')
            break
    for ref in idautils.DataRefsTo(start):
        callers.append('//   data ref %08X %s' % (ref, ida_name.get_name(idc.get_item_head(ref)) or ''))
        if len(callers) >= 60:
            break
    if callers:
        lines.append('// callers:')
        lines.extend(callers)
    body = None
    if size > MAX_BYTES:
        reason = 'skipped: %d bytes' % size
    else:
        try:
            cfunc = ida_hexrays.decompile(start)
            body = str(cfunc) if cfunc else None
            reason = 'decompile returned nothing'
        except Exception as error:  # noqa: BLE001 - Hex-Rays raises its own failure type
            reason = str(error).replace('\n', ' ')[:200]
    if body is None:
        failed.write('%08X\t%s\t%s\n' % (start, name, reason))
        failed.flush()
        lines.append('// decompile failed: ' + reason)
        body = ''
    os.makedirs(folder, exist_ok=True)
    with open(path, 'w', encoding='utf-8', errors='replace', newline='\n') as handle:
        handle.write('\n'.join(lines) + '\n' + body + '\n')
    count += 1
    if count % 2000 == 0:
        ida_hexrays.clear_cached_cfuncs()
failed.close()
open(os.path.join(out, 'done-%d' % shard), 'w').write(str(count))
ida_loader.set_database_flag(ida_loader.DBFL_KILL)
ida_pro.qexit(0)
