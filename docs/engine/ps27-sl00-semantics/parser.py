"""Bounded numeric sl00 graph hypothesis; no shader semantic authority."""
from hashlib import sha256


def need(ok, message):
    if not ok:
        raise ValueError(message)


def number(data, p, end):
    start = p
    value = 0
    for i in range(10):
        need(p < end, 'truncated number')
        byte = data[p]
        p += 1
        need(i < 9 or byte < 2, 'number exceeds u64')
        value |= (byte & 127) << (7 * i)
        if not byte & 128:
            return {'span': [start, p], 'value': value,
                    'padded': p - start > max(1, (value.bit_length() + 6) // 7)}, p
    raise ValueError('number too long')


def parse(data, a, b, root):
    """All offsets relative to the first sl00 byte; parse every nonpacked byte.

    a/b/root are independently recovered by the pinned predecessor's framing.
    Type names remain numeric. Low tag bits select zero/one/two prefix links.
    Forms10/20/40 take one base128 token; form60 takes two. Graph link and
    form40 target validations are separate from mere numeric parsing.
    """
    need(16 <= a <= a + b <= root < len(data) <= 4 * 1024 * 1024, 'section bounds')
    schemas = {}
    p = 16
    while p < a:
        start = p
        tag, p = number(data, p, a)
        fields = []
        while True:
            need(p + 2 <= a, 'dictionary pair truncated')
            field, form = data[p:p + 2]
            pair_span = [p, p + 2]
            p += 2
            if field == form == 0:
                break
            need(field != 0 and form in (0x10, 0x20, 0x30, 0x40, 0x50, 0x60), 'unsupported dictionary production')
            fields.append({'id': field, 'form': form, 'span': pair_span})
            need(len(fields) <= 1024, 'dictionary field cap')
        schemas[start] = {'span': [start, p], 'tag': tag, 'fields': fields}
        need(len(schemas) <= 4096, 'dictionary cap')
    need(p == a, 'dictionary endpoint')
    nodes = {}
    def node_at(p):
        start = p
        abbreviation, p = number(data, p, len(data))
        need(abbreviation['value'] in schemas, f"node abbreviation {abbreviation['value']} at {start} is not dictionary start")
        schema = schemas[abbreviation['value']]
        links = []
        for bit in (1, 2):
            if schema['tag']['value'] & bit:
                token, p = number(data, p, len(data))
                links.append({'bit': bit, **token})
        fields = []
        for field in schema['fields']:
            values = []
            for _ in range(2 if field['form'] == 0x60 else 0 if field['form'] == 0x50 else 1):
                token, p = number(data, p, len(data))
                values.append(token)
            fields.append({'id': field['id'], 'form': field['form'],
                           'dictionary_span': field['span'], 'values': values})
        return {'span': [start, p], 'abbreviation': abbreviation,
                'tag': schema['tag']['value'], 'links': links, 'fields': fields}
    pending = [root]
    while pending:
        offset = pending.pop()
        need(offset not in nodes, 'prefix graph shares a nonnull target')
        need(a + b <= offset <= root, 'prefix target bounds')
        node = node_at(offset)
        nodes[offset] = node
        for token in node['links']:
            target = token['value']
            need(target == 0 or a + b <= target < offset, 'prefix target not backward')
            if target:
                pending.append(target)
        need(len(nodes) <= 65536, 'node cap')
    nodes = dict(sorted(nodes.items()))
    spans = [n['span'] for n in nodes.values()]
    need(all(x[1] == y[0] for x, y in zip(spans, spans[1:])), 'numeric nodes not contiguous')
    first = spans[0][0]
    opaque = [(a, a + b)] if b else []
    auxiliary = None
    if first > a + b:
        opaque.append((a + b, first))
        auxiliary = [a + b, first]
    root_fields = {f['id']: f for f in nodes[root]['fields']}
    need([v['value'] for v in root_fields[111]['values']] == [a, b], 'root111 primary extent mismatch')
    if 125 in root_fields:
        pair = [v['value'] for v in root_fields[125]['values']]
        need(pair[0] == a + b and auxiliary is not None, 'root125 auxiliary start mismatch')
    else:
        need(auxiliary is None, 'unclaimed auxiliary gap')
    need(root in nodes and nodes[root]['span'][1] == len(data), 'root is not last complete node')
    need(all(n['span'][1] <= root for k, n in nodes.items() if k != root), 'node overlaps root')
    links = []
    references = []
    packed_ranges = []
    for offset, node in nodes.items():
        for token in node['links']:
            target = token['value']
            need(target == 0 or target in nodes and target < offset, 'prefix link is not null or previous node')
            links.append({'source': offset, 'target': target, 'bit': token['bit'], 'span': token['span']})
        for field in node['fields']:
            if field['form'] == 0x40:
                token = field['values'][0]
                target = token['value']
                need(target == 0 or target in nodes, 'form40 is not null or node target')
                references.append({'source': offset, 'field': field['id'], 'target': target,
                                   'span': token['span'], 'padded': token['padded']})
            if field['form'] == 0x60:
                lo, size = [t['value'] for t in field['values']]
                need(offset == root and field['id'] in (111, 125), 'unsupported form60 owner')
                extent = [a, a + b] if field['id'] == 111 else auxiliary
                need(extent is not None, 'missing form60 opaque region')
                packed_ranges.append({'source': offset, 'field': field['id'], 'range': extent,
                                      'pair': [lo, size], 'second_token_is_byte_length': field['id'] == 111,
                                      'spans': [t['span'] for t in field['values']]})
    # Iterative ordered postorder; explicit limits also reject aliasing/cycles.
    visited = set()
    order = []
    stack = [(root, False)]
    while stack:
        offset, emitted = stack.pop()
        if emitted:
            order.append(offset)
            continue
        need(offset not in visited, 'prefix graph shares a nonnull target')
        visited.add(offset)
        stack.append((offset, True))
        children = [t['value'] for t in nodes[offset]['links'] if t['value']]
        for child in reversed(children):
            stack.append((child, False))
    need(order == list(nodes), 'prefix postorder does not reproduce every serialized node exactly')
    # Packed bytes are intentionally opaque. Ranges account for their storage,
    # but do not claim a bit grammar or semantic decode.
    covered = set()
    for item in packed_ranges:
        covered.update(range(max(a, item['range'][0]), min(a + b, item['range'][1])))
    return {'schemas': schemas, 'nodes': nodes, 'prefix_links': links,
            'form40_references': references, 'form60_ranges': packed_ranges,
            'packed': {'span': [a, a + b], 'sha256': sha256(data[a:a + b]).hexdigest(),
                       'range_covered_bytes': len(covered), 'undecoded_bytes': b},
            'opaque_ranges': [{'span': [lo, hi], 'sha256': sha256(data[lo:hi]).hexdigest()} for lo, hi in opaque],
            'prefix_postorder': order, 'numeric_residual_bytes': 0,
            'semantic_status': 'numeric_graph_hypothesis_not_identified_reader'}
