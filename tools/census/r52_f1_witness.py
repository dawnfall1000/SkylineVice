#!/usr/bin/env python3
"""Emit bounded f1 witness breakpoints from verified ELF instruction heads."""

import argparse
import csv
from pathlib import Path


# ELF VA, tag, optional safe-load conditions, fields, expressions.
# Use one-shot heads; absence on a stopped boot is not an off-menu proof.
PROBES = (
    (0x062F6D30, 'tiled_entry', '', 'caller=%p profile_cell=%p profile_aux=%p light_effect=%p',
     'poi(@rsp), poi(retail+0xa3f9cc0), poi(retail+0xa3f9cc8), poi(retail+0xb3ffa88)'),
    (0x062F6DDF, 'first_lighting_root', '', 'ctx=%p root=%p', '@r13, poi(retail+0xb5f8ed0)'),
    (0x062F8B7C, 'laser_admission', '$vvalid(@rbx,4)', 'lights=%x manager=%p trinity=%x',
     'dwo(@rbx), poi(retail+0xbee1bf8), by(retail+0xe7d2180)'),
    (0x062F8BB0, 'laser_live_manager', '$vvalid(@rdi+0x9c,0x14)', 'n_ac=%x n_9c=%x',
     'dwo(@rdi+0xac), dwo(@rdi+0x9c)'),
    (0x062FB88A, 'laser_secondary_route', '$vvalid(@rdi+0xd8,8)', 'secondary=%p', 'poi(@rdi+0xd8)'),
    (0x062FB896, 'laser_secondary_count', '$vvalid(@rax+0x114,4)', 'n_114=%x', 'dwo(@rax+0x114)'),
    (0x062F8BD6, 'laser_rt_selected', '', 'trinity=%x ctx=%p', 'by(retail+0xe7d2180), @r13'),
    (0x062FB8A3, 'laser_fallback_selected', '', 'ctx=%p', '@r13'),
    (0x062F8E55, 'tile_reset_selection', '$vvalid(@rbx+0x110,8)', 'ctx=%p root=%p', '@r13, poi(@rbx+0x110)'),
    (0x062F91B4, 'portal_pso_selection', '', 'ctx=%p colors=%p depth=%p', '@r15, @r13, @r12'),
    (0x062F92FA, 'portal_flag', '$vvalid(@rax+@rcx,1)', 'buffer=%x enabled=%x', '@eax, by(@rax+@rcx)'),
    (0x062F931C, 'portal_candidate_count', '$vvalid(@rbx,4)', 'candidates=%x lights=%x', '@r11, dwo(@rbx)'),
    (0x062FB4BA, 'portal_actual_draw', '', 'ctx=%p vertices=%x instances=%x', '@rdi, @esi, @edx'),
    (0x062F9B83, 'shadow_bounds_selection', '$vvalid(@rbx+0x28,4)', 'ctx=%p gate=%x count=%x',
     '@r13, dwo(@rbx+0x28), @r14d'),
    (0x062FA3B4, 'point', '', 'record=%p instances=%x data=%p state=%x variation=%x index_slot=%p',
     '@rdi, @esi, @rdx, @ecx, @r8d, @r9'),
    (0x062FA3D8, 'capsule', '', 'record=%p instances=%x variation=%x', '@rdi, @esi, @r8d'),
    (0x062FA3FC, 'quad', '', 'record=%p instances=%x variation=%x', '@rdi, @esi, @r8d'),
    (0x062FA424, 'spot', '', 'record=%p instances=%x variation=%x index_slot=%p', '@rdi, @esi, @r8d, @r9'),
    (0x062FCE71, 'mode_two_semantic', '$vvalid(@r12+0x10,2)', 'ctx=%p sem=%x root=%p',
     '@r15, wo(@r12+0x10), poi(retail+0xb9bab20)'),
    (0x062FCE7C, 'mode_two_live_gate', '$vvalid(@r15+0xe780+8*(@eax>>2),8)', 'sem=%x old_temp=%p',
     '@eax, poi(@r15+0xe780+8*(@eax>>2))'),
    (0x062FCF77, 'proxy_pso_selection', '', 'pso_slot=%x variation=%x ctx=%p', '@eax, dwo(@rbp-0x2c), @r15'),
    (0x062FD152, 'proxy_draw', '', 'ctx=%p indices=%x instances=%x first=%x uc=%x', '@rdi, @esi, @edx, @ecx, @r8d'),
    (0x062FA67D, 'derived_clusters_selection', '$vvalid(@rbx+0x20,8)', 'ctx=%p light_list=%p',
     '@r13, poi(@rbx+0x20)'),
    (0x062FA9A4, 'vtable_offsets_selection', '$vvalid(@rbx+8,8)', 'ctx=%p index=%x',
     'poi(@rbx+8), dwo(retail+0xb9bae58)'),
    (0x062FAB7E, 'vtable_offsets_constants', '$vvalid(@rbx+0x28,8)', 'key=%p', 'poi(@rbx+0x28)'),
)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('audit_dir', type=Path)
    parser.add_argument('cdb', type=Path)
    args = parser.parse_args()
    known = set()
    with (args.audit_dir / 'f1-cfg.tsv').open(newline='', encoding='utf-8') as f:
        known.update(int(row['site_elf'], 16) for row in csv.DictReader(f, delimiter='\t'))
    lines = ['$$ f1 one-shot deferred tiled witnesses', '.echo R52_U2_ARMED']
    emitted = set()
    for va, tag, condition, fields, exprs in PROBES:
        if va in emitted or va not in known:
            raise ValueError(f'not a unique CFG instruction head: {va:08X}')
        emitted.add(va)
        escaped_quote = r'\"'
        command = f'.printf {escaped_quote}R25W pkg=u2 site={va:08X} tag={tag} tid=%x {fields}\\\\n{escaped_quote}, @$tid, {exprs}'
        if condition:
            command = '.if (' + condition + ') { ' + command + ' }'
        lines.append(f'bp /1 retail+0x{va + 0x10000:08x} "{command}; gc"')
    args.cdb.write_text('\n'.join(lines) + '\n', encoding='ascii', newline='\n')
    print(f'{len(emitted)} one-shot heads')


if __name__ == '__main__':
    main()
