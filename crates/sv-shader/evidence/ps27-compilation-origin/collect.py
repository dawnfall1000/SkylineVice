"""Read the pinned retail archive and loader evidence; emit metadata only (stdlib)."""

import argparse
from collections import Counter
from hashlib import sha256
import json
import mmap
from pathlib import Path
import struct
import subprocess
import sys
from typing import Any
import zlib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
LOCAL = Path('D:/SkylineVice')
ARCHIVE = 'c580dff0b45d139e147196f571cb6c103cc824c9320b5f154a774d14e7f0e788'
ELF = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
BASELINE = '461e7a9d'
PS27_FAMILY, PS27_ORDINAL = 1, 27
PS27_KEY = 0x734c34ed9656097d
PS27_CODE = 'ee7d61823a0780a126fb44f085dac11a54ab73cd3a8ffdfe5c8eb3c2e667a34c'
MEMBERS = (
    (0x40000, 0x0e900dbf, 'sga_ps5_final.fxdb', 'mode_one_logical_size_and_offline_physical_candidate',
     'e2d6d8bb53391c4c4586fd51072db59d0a9f10f4cee0b7931429d1073d7d2ce9'),
    (0x0e980000, 0x1a433c, 'sga_ps5_final_init.fxdb', 'mode_zero_witnessed_physical_raw_read',
     '2cbabb1cee0633ca449482a635dc8c4a902b293a3dcf90f7ca4c1a9a3095e0f1'),
)
PSEUDOC = {
    'pseudoc/08/08547EE0.c': '74fdd1573a4d4e68b34185c585417a8d983857d6b2856b645f6483a8b93a46f5',
    'pseudoc/08/0850EF30.c': '03e68d7c1b480255b83f34733a081fa1d5b2cc5bf77dea92292bfa6e4bc90562',
    'pseudoc/08/085058A0.c': '825359628326cd51c328d99a58902e267e1c4894f5ab03241c406d8a0aa0898b',
    'pseudoc/08/08508600.c': '3a92439ce6ff6cd0f40e978071a559dedf08502b9e178c76e3c95d077f745af1',
    'rmap/shader/dec/0851E830.c': 'fdf207608f97398a08a0be490bff845cd8a9710ef9aa724df79c13629fcdbb7e',
}
SOURCES = (
    'aead884f:crates/sv-shader/evidence/ps27-derivative/README.md',
    'aead884f:crates/sv-shader/evidence/ps27-derivative/INTEGRATION.md',
    'b6f3054e:crates/sv-shader/evidence/ps27-mask-producers/README.md',
    'b6f3054e:crates/sv-shader/evidence/ps27-mask-producers/contract.json',
    'ecff1b54:crates/sv-shader/evidence/ps27-local-toolchain/README.md',
    *(f'{BASELINE}:{p}' for p in (
        'tools/shader/extract_inventory.py', 'tools/census/r30_w4_programs.py',
        'crates/sv-shader/src/io.rs', 'crates/sv-effects/src/startup_effect_readiness.rs',
        'crates/sv-shader/src/mem/model.rs', 'docs/engine/ps5-shaders.md',
        'crates/sv-effects/src/startup_effect_db.rs',
        'crates/skylinevice-bvh-convert/src/container_rpf9.rs',
        'third_party/KytyPS5/src/graphics/shader/shader.cpp',
        'docs/history/ps5-full-fxdb-mounted-io.md', 'docs/history/ps5-full-fxdb-catalog.md',
        'docs/history/ps5-native-streaming-fxdb.md', 'docs/history/ps5-native-effect-db.md',
    )),
)


def require(condition, error):
    if not condition:
        raise ValueError(error)


def value(data, at, fmt='I'):
    return struct.unpack_from('<' + fmt, data, at)[0]


def span(data, lo, hi):
    require(0 <= lo <= hi <= len(data), f'invalid extent {lo:#x}..{hi:#x}')
    return {'range': [hex(lo), hex(hi)], 'bytes': hi - lo,
            'sha256': sha256(memoryview(data)[lo:hi]).hexdigest()}


def pad(data, lo, hi):
    return {**span(data, lo, hi), 'all_zero': data[lo:hi].count(0) == hi - lo}


def codec_probe(data, lo, hi):
    # Test only structurally motivated starts, not arbitrary offsets. Keep no decoded bytes.
    chunk = data[lo:hi]
    complete_streams = []
    cap = 64 * 1024
    for label, window in (('raw_deflate', -15), ('zlib', 15), ('gzip', 31)):
        decoder = zlib.decompressobj(window)
        try:
            decoded = decoder.decompress(chunk, cap)
        except zlib.error:
            continue
        if decoder.eof and not decoder.unused_data and not decoder.unconsumed_tail:
            complete_streams.append({'candidate': label, 'decoded_length': len(decoded)})
    return {'bounded_input': [hex(lo), hex(hi)], 'output_cap': cap,
            'complete_stream_candidates': complete_streams,
            'lz4_frame_or_legacy_magic_at_start': chunk[:4] in (b'\x04\x22\x4d\x18', b'\x02\x21\x4c\x18')}


class Cursor:
    def __init__(self, lo, hi, data):
        self.at, self.end, self.data = lo, hi, data

    def take(self, n):
        lo = self.at
        require(0 <= n <= self.end - lo, f'out of member at {lo:#x}, size {n:#x}')
        self.at += n
        return lo, self.at

    def word(self, fmt='I'):
        return value(self.data, self.take(struct.calcsize('<' + fmt))[0], fmt)

    def name(self):
        lo, hi = self.take(self.word('B'))
        require(lo < hi and self.data[hi - 1] == 0, 'not a counted NUL name')
        return self.data[lo:hi - 1].decode('ascii')

    def sized(self):
        return self.take(self.word())

    def array(self, stride):
        return self.take(self.word() * stride)


def program(data, lo, hi, focused) -> tuple[tuple, int, dict[str, Any] | None]:
    require(data[lo:lo + 8] == b'sgaProg\0', f'unknown wrapper at {lo:#x}')
    h = lo + 16
    hl, cl = struct.unpack_from('<II', data, lo + 8)
    c = h + hl
    require(hl >= 0x60 and cl >= 48 and cl % 4 == 0 and c + cl == hi, 'wrapper extent mismatch')
    require(data[h:h + 4] == b'1234' and struct.unpack_from('<II', data, h + 0x40) == (hl, cl),
            'AGC stamp or duplicate extent mismatch')
    header_ver, target, binary_type = value(data, h + 4), value(data, h + 0x4c), data[h + 0x5a]
    f = hi - 0x30
    require(data[f:f + 8] == b'barefoot', 'missing barefoot footer at declared end')
    raw08, raw0c, ver, isa_len, lit_len, meta_len, raw20, revision, raw28, raw2c = struct.unpack_from('<10I', data, f + 8)
    literal = c + ((isa_len + 15) & ~15)
    meta = literal + lit_len
    require(ver == 1 and isa_len and c + isa_len <= literal <= meta <= f, 'bad footer lengths')
    tag = data[meta:meta + 4] if meta + 4 <= f else b''
    inner04 = inner_extent = reserved = None
    if tag == b'sl00':
        require(meta + 16 <= f, 'short sl00 header')
        inner04, inner_extent, reserved = struct.unpack_from('<III', data, meta + 4)
        aligned_extent = (inner_extent + 15) & ~15
        require(16 <= inner_extent == meta_len and aligned_extent == f - meta,
                'sl00 extent disagrees with footer or alignment')
        require(data[meta + inner_extent - 1] != 0 and not any(data[meta + inner_extent:f]),
                'unexpected sl00 terminal byte or alignment suffix')
        require(16 <= inner04 < inner_extent, 'sl00 +4 word cannot be followed as a local locator')
        status = 'sl00_matched_physical_extent'
    else:
        status = 'opaque_or_empty_post_literal_span'
    profile = (header_ver, target, binary_type, ver, hex(revision), status)
    if not focused:
        return profile, c, None
    details = {
        'wrapper': span(data, lo, hi), 'wrapper_prefix': span(data, lo, h),
        'agc_header': reflect(data, h, c), 'code_field': span(data, c, hi),
        'isa': span(data, c, c + isa_len), 'isa_alignment': pad(data, c + isa_len, literal),
        'literal_buffer': span(data, literal, meta), 'post_literal_before_footer': span(data, meta, f),
        'footer': {**span(data, f, hi), 'tag': 'barefoot', 'fields_at_offsets': {
            '+0x08_raw': hex(raw08), '+0x0c_raw': hex(raw0c), '+0x10_format_version': ver,
            '+0x14_isa_length': isa_len, '+0x18_literal_length': lit_len,
            '+0x1c_matches_sl00_physical_extent': meta_len,
            '+0x20_raw': hex(raw20), '+0x24_revision_candidate': hex(revision),
            '+0x28_raw': hex(raw28), '+0x2c_raw': hex(raw2c),
        }},
    }
    if inner04 is not None and inner_extent is not None and reserved is not None:
        body = meta + 16
        details['sl00'] = {
            'record': span(data, meta, meta + inner_extent), 'header': span(data, meta, body),
            'unassigned_word_at_0x04': inner04, 'same_origin_candidate_locator': hex(meta + inner04),
            'candidate_locator_suffix': span(data, meta + inner04, meta + inner_extent),
            'opaque_body': span(data, body, meta + inner_extent), 'decoded_bounds': None,
            'unassigned_word_at_0x0c': hex(reserved), 'alignment_before_footer': pad(data, meta + inner_extent, f),
            'codec_probes': {'body': codec_probe(data, body, meta + inner_extent),
                             'candidate_suffix': codec_probe(data, meta + inner04, meta + inner_extent)},
        }
    return profile, c, details


def reflect(data, h, end):
    occupied = [(h, h + 0x60)]
    pointers = {}

    def table(name, field, size):
        offset = value(data, field, 'q')
        entry = pointers[name] = {'field': hex(field), 'signed_relative': offset, 'target': None}
        if offset == 0:
            require(not size, f'missing {name}')
            return None
        target = field + offset
        require(h + 0x60 <= target <= target + size <= end, f'out of header: {name}')
        entry['target'] = span(data, target, target + size)
        if size:
            occupied.append((target, target + size))
        return target

    fixed_fields = ((4, 'I', 'format_version'), (0x10, 'Q', 'embedded_code_pointer'),
                    (0x40, 'I', 'header_length'), (0x44, 'I', 'code_field_length'),
                    (0x48, 'I', 'embedded_literal_dqw'), (0x4c, 'I', 'agc_target'),
                    (0x50, 'I', 'input_count'), (0x54, 'H', 'scratch_dw_per_thread'),
                    (0x56, 'H', 'output_count'), (0x58, 'H', 'special_length'),
                    (0x5a, 'B', 'stage_type'), (0x5b, 'B', 'context_count'), (0x5c, 'B', 'shader_count'))
    fields = {n: value(data, h + offset, fmt) for offset, fmt, n in fixed_fields}
    require(fields['embedded_code_pointer'] == 0, 'unexpected serialized code pointer')
    user = table('user_data', h + 8, 0x38)
    cx = table('context_registers', h + 0x18, fields['context_count'] * 8)
    table('shader_registers', h + 0x20, fields['shader_count'] * 8)
    sp = table('special_registers', h + 0x28, fields['special_length'])
    table('input_semantics', h + 0x30, fields['input_count'] * 4)
    table('output_semantics', h + 0x38, fields['output_count'] * 4)
    eud, srt, direct, *sharps = struct.unpack_from('<7H', data, user + 0x28)
    direct_at = table('direct_resources', user, direct * 2)
    for i, count in enumerate(sharps):
        table(f'sharp_bank_{i}', user + 8 + i * 8, count * 2)
    start_user, end_user = struct.unpack_from('<HH', data, sp + 0x14)
    require(start_user <= end_user <= 16, 'invalid user-data span')
    refs = {str(i): value(data, direct_at + i * 2, 'H') for i in range(direct)
            if value(data, direct_at + i * 2, 'H') != 0xffff}
    if fields['stage_type'] == 1:
        keys = {0x1b3: 'SPI_PS_INPUT_ENA', 0x1b4: 'SPI_PS_INPUT_ADDR', 0x1b6: 'SPI_PS_IN_CONTROL'}
        cx_regs = {keys[k]: hex(v) for k, v in struct.iter_unpack('<II', data[cx:cx + 8 * fields['context_count']]) if k in keys}
    else:
        cx_regs = {}
    gaps = []
    cur = h
    for a, b in sorted(occupied):
        if cur < a:
            gaps.append(pad(data, cur, a))
        cur = max(cur, b)
    if cur < end:
        gaps.append(pad(data, cur, end))
    return {**span(data, h, end), 'stamp_range': [hex(h), hex(h + 4)], 'fields': fields,
            'fixed_tail_0x5d': pad(data, h + 0x5d, h + 0x60), 'relative_tables': pointers,
            'user_data_counts': {'eud_dwords': eud, 'srt_dwords': srt, 'direct': direct, 'sharp_banks': sharps},
            'direct_resource_slots': refs, 'user_sgpr_half_open_range': [start_user, end_user],
            'unassigned_user_struct_tail': pad(data, user + 0x36, user + 0x38),
            'pixel_launch_registers': cx_regs, 'header_inter_table_gaps': gaps}


def semantics(data, start, end):
    # 00FA3B80: first 8 bytes frame u16 count followed by 24-byte rows.
    if start == end:
        return {'count': 0, 'extent': span(data, start, end)}
    require(end - start >= 8, 'short semantic table')
    count = value(data, start, 'H')
    stop = start + 8 + count * 24
    require(stop <= end, 'short semantic rows')
    return {'count': count, 'extent': span(data, start, end), 'prefix': span(data, start, start + 8),
            'rows': span(data, start + 8, stop), 'additional_data': span(data, stop, end)}


def member(data, lo, size, name, authority, expected):
    end = lo + size
    summary = span(data, lo, end)
    require(summary['sha256'] == expected, f'{name} hash mismatch')
    r = Cursor(lo, end, data)
    require(data[slice(*r.take(4))] == b'SGD5', 'expected SGD5')
    words = [hex(r.word()), hex(r.word())]
    sides = {}
    for _ in range(r.word()):
        a, b = r.sized()
        require(b - a >= 0x18, 'short global side record')
        key = value(data, a + 0x10)
        require(key not in sides, 'duplicate global side record key')
        sides[key] = (a, b)
    common = semantics(data, *r.sized())
    counts = []
    family_spans = []
    profiles = Counter()
    focused: dict[str, dict[str, Any]] = {}
    flags = Counter()
    matches = []
    is_base = lo == MEMBERS[0][0]
    for family in range(6):
        fstart = r.at
        count = r.word()
        counts.append(count)
        for i in range(count):
            start = r.at
            r.name()  # Counted record name, not a path or a source locator.
            stage_flags = r.word('B')
            p = r.sized()
            key_at = r.at
            key = r.word('Q')
            metadata = r.take(0x90)
            extension = r.sized()
            selected = is_base and (family, i) in ((0, 3), (PS27_FAMILY, PS27_ORDINAL))
            profile, code_at, details = program(data, *p, selected)
            code_end = p[1]
            same_key = key == PS27_KEY
            same_code = sha256(memoryview(data)[code_at:code_end]).hexdigest() == PS27_CODE
            if same_key or same_code:
                matches.append({'family': family, 'ordinal': i, 'key_location': hex(key_at),
                                'code_field': [hex(code_at), hex(code_end)],
                                'key_matches': same_key, 'code_field_sha256_matches': same_code})
            profiles[profile] += 1
            flags[stage_flags] += 1
            if selected and details is not None:
                ident = 'PS27' if family == 1 else 'VS3'
                focused[ident] = dict(details, record=span(data, start, r.at), family=family, ordinal=i,
                                      counted_name=span(data, start, p[0] - 5), flags=hex(stage_flags),
                                      flags_location=hex(p[0] - 5), wrapper_size_location=hex(p[0] - 4),
                                      key=f'{key:016x}', key_location=hex(key_at), engine_metadata=span(data, *metadata),
                                      engine_extension_size_location=hex(extension[0] - 4),
                                      engine_extension=span(data, *extension))
                ext, limit = extension
                require(limit - ext >= 8 and value(data, ext + 6, 'H') == limit - ext,
                        'unexpected stage extension size copy')
                table_counts = struct.unpack_from('<3H', data, ext)
                focused[ident]['extension_prefix_fields'] = [*table_counts, limit - ext]
                if family == 1:
                    require(table_counts == (3, 0, 0), 'unexpected PS27 extension row counts')
                    reflected = [ext + 8 + j * 24 for j in range(table_counts[0])]
                    focused[ident]['extension_semantic_rows'] = [
                        {'range': span(data, a, a + 24), 'semantic_key': hex(value(data, a + 0x10)),
                         'alternate_key': hex(value(data, a + 0x14))} for a in reflected]
                    focused[ident]['extension_other'] = span(data, reflected[-1] + 24, limit)
                elif table_counts == (0, 0, 0):
                    # Original family-0 loader reads the declaration remap from the byte after +8.
                    require(ext + 8 + 1 + 52 <= limit, 'short VS3 remap extension')
                    focused[ident]['extension_vertex_remap_source_window'] = span(data, ext + 9, ext + 61)
        family_spans.append(span(data, fstart, r.at))
    effect_start = r.at
    effects = r.word()
    joins = []
    ps27_users = []
    effect_framing = None
    for ordinal in range(effects):
        start = r.at
        effect_name = r.name()
        is_focus = effect_name.lower() == 'blurfilters' and is_base
        allocation_size_location = r.at
        allocation_size = r.word()
        ref_spans = [r.array(4) for _ in range(6)]
        refs = [tuple(x[0] for x in struct.iter_unpack('<I', data[a:b])) for a, b in ref_spans]
        require(all(all(i < n for i in group) for group, n in zip(refs, counts)), 'unresolved stage reference')
        fixed = r.take(0x50)
        state = [(stride, r.array(stride)) for stride in (0x10, 0x18, 0x44, 0x24)]
        a, b = tech = r.array(4)
        techniques = data[a:b]
        a, b = pass_span = r.array(24)
        passes = data[a:b]
        state.append((4, r.array(4)))
        shared_location = r.at
        shared_len = r.word()
        if shared_len == 0x80000000:
            secondary = {'common_reference': common['extent']}
        else:
            secondary = semantics(data, *r.take(shared_len))
        primary = semantics(data, *r.sized())
        parameters = r.sized()
        side_count_at = r.at
        tagged_count = r.word()
        side_refs = []
        for _ in range(tagged_count & 0x00ffffff):
            at = r.at
            n = r.word()
            if n == 0x80000000:
                k = r.word()
                require(k in sides, 'unresolved side-record key')
                side_refs.append((at, r.at, k, sides[k]))
            else:
                loc = r.take(n)
                side_refs.append((at, r.at, None, loc))
        a, b = names_span = r.sized()
        names = data[a:b]
        ps27_selectors = {i + 1 for i, stage in enumerate(refs[PS27_FAMILY])
                          if is_base and stage == PS27_ORDINAL}
        ps27_passes = {}
        ps27_techniques = []
        for ii in range(len(passes) // 24):
            row = passes[ii * 24:(ii + 1) * 24]
            families = (5,) if row[5] else range(5)
            require(all(row[f] <= len(refs[f]) for f in families), 'unresolved pass stage selector')
            if not row[5] and row[PS27_FAMILY] in ps27_selectors:
                ps27_passes[ii] = row[PS27_FAMILY]
        for ii, (t,) in enumerate(struct.iter_unpack('<I', techniques)):
            rel, first, count = t & 0x7fff, t >> 15 & 0x1ff, t >> 24
            require(0 <= rel < len(names) and names.find(b'\0', rel) != -1, 'unresolved technique name')
            require(count and first + count <= len(passes) // 24, 'unresolved technique pass extent')
            if not ps27_passes:
                continue
            nend = names.index(b'\0', rel) + 1
            for v in range(count):
                ix = first + v
                if ix not in ps27_passes:
                    continue
                technique_name = names[rel:nend - 1].decode('ascii')
                ps27_techniques.append({'technique': technique_name, 'technique_selector': ii,
                                        'variation': v, 'pass_ordinal': ix})
                if not is_focus:
                    continue
                row = passes[ix * 24:(ix + 1) * 24]
                require(row[0] and refs[0][row[0] - 1] == 3, 'PS27 paired with unexpected VS')
                resolved = [{'family': f, 'local_selector': sel, 'global_stage_ordinal': refs[f][sel - 1],
                             'ref_at': hex(ref_spans[f][0] + (sel - 1) * 4)}
                            for f, sel in enumerate(row[:5]) if sel]
                side_links = []
                for slot, selector in enumerate(row[18:22]):
                    if selector == 0xff:
                        continue
                    require(selector < len(side_refs), 'unresolved selected graphics side record')
                    a, b, k, loc = side_refs[selector]
                    x, y = loc
                    require(y - x >= 0x18, 'short selected side header')
                    side_links.append({'slot': slot, 'index': selector, 'reference': span(data, a, b),
                                       'global_key': None if k is None else hex(k), 'destination': span(data, *loc),
                                       'inline_link_field_at_0x10': hex(value(data, x + 0x10, 'Q')),
                                       'unassigned_header': span(data, x, x + 0x10),
                                       'opaque_body': span(data, x + 0x18, y)})
                joins.append({'effect_ordinal': ordinal, 'technique': technique_name,
                              'technique_selector': ii, 'technique_word_at': hex(tech[0] + ii * 4),
                              'name_range': span(data, names_span[0] + rel, names_span[0] + nend),
                              'variation': v, 'pass_ordinal': ix,
                              'pass_record': span(data, pass_span[0] + ix * 24, pass_span[0] + (ix + 1) * 24),
                              'stages': resolved, 'side_links': side_links})
        if ps27_selectors:
            ps27_users.append({'effect_ordinal': ordinal, 'effect_name': effect_name,
                               'local_references': [{'selector': sel, 'at': hex(ref_spans[PS27_FAMILY][0] + (sel - 1) * 4)}
                                                    for sel in sorted(ps27_selectors)],
                               'graphics_passes': [{'pass_ordinal': ix, 'local_selector': sel,
                                                    'at': hex(pass_span[0] + ix * 24)} for ix, sel in ps27_passes.items()],
                               'technique_variations': ps27_techniques})
        if is_focus:
            effect_framing = {'record': span(data, start, r.at), 'retail_allocation_budget': allocation_size,
                              'retail_budget_location': hex(allocation_size_location),
                              'references': [span(data, *x) for x in ref_spans], 'fixed_state': span(data, *fixed),
                              'other_arrays': [{'stride': stride, **span(data, *loc)} for stride, loc in state],
                              'techniques': span(data, *tech), 'passes': span(data, *pass_span),
                              'shared_len_location': hex(shared_location), 'secondary_semantics': secondary,
                              'primary_semantics': primary, 'parameters': span(data, *parameters),
                              'side_count_location': hex(side_count_at), 'side_count_word': hex(tagged_count),
                              'side_serialization': span(data, side_count_at + 4, names_span[0] - 4),
                              'technique_names': span(data, *names_span)}
    require(end - r.at == 5 and data[r.at:end] == struct.pack('<IB', 1, 0), 'unexpected SGD5 unread tail')
    summary.update(filename=name, physical_to_logical_authority=authority,
                   filename_source=(f'{BASELINE}:crates/sv-effects/src/startup_effect_db.rs:649' if is_base
                                    else f'{BASELINE}:docs/history/ps5-native-streaming-fxdb.md:6'),
                   raw_sgd5_range=summary['range'], sgd5_relative_range=['0x0', hex(size)],
                   compressed_payload_range=None, toc_stored_units_and_flags=None,
                   aligned_candidate_envelope=span(data, lo, (end + 15) & ~15), end_of_sgd5_records=hex(r.at),
                   sgd5_header_words_unassigned=words, common=common,
                   global_side_records=[{'key': hex(k), **span(data, *sides[k])} for k in sorted(sides)],
                   family_counts=counts, family_spans=family_spans, stage_flags=dict(sorted(flags.items())),
                   effect_count=effects, effect_table=span(data, effect_start, r.at),
                   ps27_key_or_code_field_matches=matches,
                   unread_tail=span(data, r.at, end),
                   header_footer_profiles=[[*p, n] for p, n in sorted(profiles.items())])
    if focused:
        require([(row['technique'], row['technique_selector'], row['variation'], row['pass_ordinal']) for row in joins]
                == [('DirectionalWithMask', 2, 0, 2)], 'unexpected PS27 effect join')
        ps = focused['PS27']
        require(int(ps['key'], 16) == PS27_KEY and focused['VS3']['key'] == 'f15d9b9502a7bc2a', 'stage key mismatch')
        require(ps['code_field']['sha256'] == PS27_CODE
                and ps['agc_header']['sha256'] == '99db6f837a0d06090917e056fc63981c9d6ec538eb2fbeaeb9cd741bfa167d36',
                'PS27 stage digest mismatch')
        pc = int(ps['isa']['range'][0], 16) + 0x1d0
        require(pc + 8 <= int(ps['isa']['range'][1], 16), 'PS27 PC outside ISA')
        a, b = struct.unpack_from('<II', data, pc)
        op = (a >> 18 & 0x7f) | (a & 1) << 7
        require(a >> 26 == 0x3c and op == 0xa0, 'not MIMG with split A0 opcode')
        ps['operation_0x1d0'] = {**span(data, pc, pc + 8), 'mimg_major': hex(a >> 26), 'split_opcode': hex(op),
                                 'a16': bool(b & (1 << 30)), 'd16': bool(b & (1 << 31)),
                                 'nsa': (a >> 1) & 3, 'semantics': 'unknown'}
        semantic_words = {}
        for stage, table in (('PS27', 'input_semantics'), ('VS3', 'output_semantics')):
            target = focused[stage]['agc_header']['relative_tables'][table]['target']
            require(target['bytes'] == 4, 'expected a single semantic word')
            semantic_words[stage] = value(data, int(target['range'][0], 16))
        summary.update(focus=focused, effect_framing=effect_framing, ps27_pass_links=joins,
                       base_global_ps27_catalog_users=ps27_users,
                       selected_semantic_words={'words': semantic_words, 'decoded_binding': None})
    return summary


def inventory(data):
    n = len(data)
    require(n == 246563760 and sha256(data).hexdigest() == ARCHIVE, 'not the pinned RPF')
    require(data[:4] == b'9FPR', 'not RPF9')
    toc_end, lookup_at, word_0c = struct.unpack_from('<III', data, 4)
    # Clear TOC framing mirrors container_rpf9.rs; table contents stay opaque.
    sub_count, extra = value(data, 0x1a, 'H'), value(data, 0x1c)
    columns, lookup_cols, rows = struct.unpack_from('<HHI', data, 0x20)
    desc_at = 0x40 + ((sub_count * 8 + 15) & ~15) + extra
    width = data[0x2c]
    require((toc_end, lookup_at, word_0c, columns, lookup_cols, rows, width) == (0x280, 0x260, 0x70, 4, 1, 2, 1),
            'unexpected RPF header fields')
    require(0x40 <= desc_at < lookup_at < toc_end, 'RPF TOC bounds mismatch')
    main_indices_at = desc_at + columns * 24
    main_data_at = (main_indices_at + rows * (columns - lookup_cols) * width + 7) & ~7
    lookup_data_at = lookup_at + ((rows * lookup_cols * width + 15) & ~15)
    require(main_data_at <= lookup_at <= lookup_data_at <= toc_end, 'unexpected RPF subtable bounds')
    members = [member(data, *m) for m in MEMBERS]
    a, b = MEMBERS
    # +0xc as EOF block size is an inference from the aligned init extent, not the TOC parser.
    tail_at = n - word_0c
    require(tail_at == ((b[0] + b[1] + 15) & ~15), 'EOF candidate not at aligned init end')
    holes = [pad(data, toc_end, a[0]), pad(data, a[0] + a[1], b[0]), pad(data, b[0] + b[1], tail_at)]
    require(all(gap['all_zero'] for gap in holes), 'unexpected nonzero bytes in checked inter-extent gaps')
    targets = Counter()
    for bank in members:
        for _, target, _, _, _, _, count in bank['header_footer_profiles']:
            targets[target] += count
    return {'archive': span(data, 0, n), 'rpf9_clear_header': span(data, 0, 0x40),
            'rpf9': {'declared_row_count': rows, 'columns': columns, 'lookup_columns': lookup_cols,
                     'toc_end': hex(toc_end), 'lookup_at': hex(lookup_at), 'stored_width_field': hex(width),
                     'word_0x0c': hex(word_0c), 'word_0x0c_interpretation': 'candidate_eof_block_length_inferred_from_alignment',
                     'word_0x10_unassigned': hex(value(data, 0x10, 'Q')),
                     'word_0x18_unassigned': hex(value(data, 0x18, 'H')),
                     'descriptor_prefix_count_0x1a': sub_count, 'descriptor_prefix_bytes_0x1c': extra,
                     'word_0x28_unassigned': hex(value(data, 0x28)),
                     'bytes_0x2d_0x40_unassigned': span(data, 0x2d, 0x40),
                     'calculated_descriptor_start': hex(desc_at),
                     'opaque_table_geometry': {'descriptors': [hex(desc_at), hex(main_indices_at)],
                                               'main_indices_with_padding': [hex(main_indices_at), hex(main_data_at)],
                                               'main_data': [hex(main_data_at), hex(lookup_at)],
                                               'lookup_indices_with_padding': [hex(lookup_at), hex(lookup_data_at)],
                                               'lookup_data': [hex(lookup_data_at), hex(toc_end)]},
                     'opaque_toc': span(data, 0x40, toc_end), 'candidate_opaque_eof_block': span(data, tail_at, n),
                     'row_count_equals_pinned_extent_count_only': rows == len(members),
                     'toc_row_binding': 'not_decoded', 'unknown_individual_toc_fields': True,
                     'unsupported_member_policy': 'unknown; do not infer extents from opaque descriptors'},
            'extent_selection': 'hardcoded_archive_and_span_pins_not_a_decoded_toc_member_census',
            'agc_target_stage_counts': dict(sorted(targets.items())),
            'members_by_physical_extent': members, 'validated_inter_extent_zero_spans': holes}


def source_pins(elf, target):
    with elf.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        info = span(data, 0, len(data))
        require(info['sha256'] == ELF, 'retail ELF hash mismatch')
        require(data[:6] == b'\x7fELF\x02\x01', 'not ELF64 LE')
        phoff, phsize, phnum = value(data, 0x20, 'Q'), value(data, 0x36, 'H'), value(data, 0x38, 'H')
        loads = [struct.unpack_from('<II6Q', data, phoff + i * phsize) for i in range(phnum)]
        anchors = {}
        # Eight-byte identity anchors, not full instruction/routine disassembly.
        for va in (0x00fa3b80, 0x85058a0, 0x8506180, 0x8508600, 0x850ef30, 0x850f595,
                   0x851e830, 0x851e936, 0x851eb42, 0x851ef11, 0x851ef41, 0x851f16e,
                   0x851f575, 0x851f5ea, 0x851f805, 0x851f933, 0x851fc05, 0x851fc66,
                   0x8547ee0, 0x85480e5, 0x8548157, 0x8548176, 0x8548274, 0x85483a9,
                   0x85483e0, 0x8548576, 0x8548c24, 0x8548eb4, 0x8548fd7, 0x8549076, 0x854926f):
            match = [(off, v) for kind, _, off, v, _, size, _, _ in loads if kind == 1 and v <= va < va + 8 <= v + size]
            require(len(match) == 1, f'cannot resolve VA {va:#x}')
            off, v = match[0]
            a = off + va - v
            anchors[hex(va)] = span(data, a, a + 8)
    pseudoc = {}
    for rel, expected in PSEUDOC.items():
        blob = (target / rel).read_bytes()
        h = sha256(blob).hexdigest()
        require(h == expected, f'pseudocode identity changed: {rel}')
        pseudoc[rel] = {'sha256': h, 'bytes': len(blob)}
    refs = {}
    for ref in SOURCES:
        commit, path = ref.split(':', 1)
        oid = subprocess.check_output(['git', 'rev-parse', '--verify', commit + '^{commit}'], cwd=ROOT, text=True).strip()
        blob = subprocess.check_output(['git', 'cat-file', 'blob', f'{oid}:{path}'], cwd=ROOT)
        refs[f'{oid}:{path}'] = {'sha256': sha256(blob).hexdigest(), 'bytes': len(blob)}
    return {'elf': info, 'elf_anchor_file_spans': anchors, 'pseudoc_target_relative': pseudoc, 'git_blobs': refs}


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--archive', type=Path, default=Path('F:/GTAVIPS5/shaders.rpf'))
    ap.add_argument('--elf', type=Path, default=LOCAL / '_decomp/ps5-retail/eboot.elf')
    ap.add_argument('--target', type=Path, default=LOCAL / 'target', help='root for immutable local decompile exports')
    modes = ap.add_mutually_exclusive_group()
    modes.add_argument('--write-receipt', action='store_true')
    modes.add_argument('--check', action='store_true')
    args = ap.parse_args()
    with args.archive.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        result = inventory(data)
    result['evidence_pins'] = source_pins(args.elf, args.target)
    result['status'] = {
        'evidence_delivery': 'bounded_structural_parse_with_opaque_spans', 'shader_acceptance': False,
        'full_quad_refusal': 'unchanged', 'compiler_origin': 'footer_tag_and_revision_candidate_observed_executable_and_release_unknown',
        'target_compiler_bridge': 'open', 'source_operation_sample_0x1d0': 'machine_encoding_pinned_source_operation_unknown',
        'source_debug_ir': 'not_established_and_not_proven_stripped',
        'sl00_body_schema': 'open_bounded_opaque',
        'elf_embedded_shader_cohort': 'not_examined',
        'undef_refinement_preserving_defined_parked_components': 'open_defined_parked_components_must_be_retained',
        'derivative_pairing': 'open', 'derivative_adjust_bypass': 'open', 'derivative_adjust_matrix_packing': 'open',
    }
    encoded = (json.dumps(result, indent=2, sort_keys=True) + '\n').encode()
    receipt = HERE / 'metadata-receipt.json'
    if args.write_receipt:
        receipt.write_bytes(encoded)
    if args.check:
        require(receipt.read_bytes() == encoded, 'receipt differs from fresh artifact replay')
    if args.write_receipt or args.check:
        print(f'{len(result["members_by_physical_extent"])} FXDB extents, '
              f'{sum(sum(r["family_counts"]) for r in result["members_by_physical_extent"])} stage records, '
              f'receipt SHA-256 {sha256(encoded).hexdigest()}, shader_acceptance=false')
    else:
        sys.stdout.buffer.write(encoded)


if __name__ == '__main__':
    main()
