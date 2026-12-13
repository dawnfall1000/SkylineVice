"""Source candidates independent of log visibility, cfg and reachability."""
import csv
import hashlib
from collections import Counter

MACROS = set("bail ensure panic todo unimplemented unreachable assert assert_eq assert_ne anyhow".split())
CALLS = set("Err context with_context ok_or ok_or_else expect unwrap abort".split())


def sources(repo):
    files = sorted((repo / "crates").glob("*/src/**/*.rs"))
    if not files:
        raise ValueError("empty Rust source inventory")
    return files


def candidates(parser, query, data):
    from tree_sitter import QueryCursor
    tree = parser.parse(data)
    if tree.root_node.has_error:
        # Keep every parser recovery visible, even outside a matched function.
        stack = [tree.root_node]
        while stack:
            node = stack.pop()
            if node.is_error or node.is_missing:
                yield node, "syntax_gap"
            stack.extend(child for child in node.children if child.has_error or child.is_missing)
    for node in QueryCursor(query).captures(tree.root_node).get("candidate", []):
        if node.type == "try_expression":
            yield node, "propagate"
            continue
        macro = node.type == "macro_invocation"
        name = node.child_by_field_name("macro" if macro else "function")
        while name is not None and name.type == "generic_function":
            name = name.child_by_field_name("function")
        if name is None:
            continue
        if name.type in ("field_expression", "scoped_identifier"):
            name = name.child_by_field_name("field" if name.type == "field_expression" else "name")
        if name is not None and name.text.decode() in (MACROS if macro else CALLS):
            yield node, name.text.decode()


def owner(node):
    while node:
        if node.type == "function_item":
            return node.child_by_field_name("name").text.decode()
        node = node.parent
    return "-"


def audit(root, repo, files):
    from tree_sitter import Language, Parser, Query
    import tree_sitter_rust
    lang = Language(tree_sitter_rust.language())
    parser = Parser(lang)
    query = Query(lang, "[(macro_invocation) (call_expression) (try_expression)] @candidate")
    counts = Counter()
    with (root / "native_failures.tsv").open("w", encoding="utf-8", newline="") as out, (
            root / "native_sources.tsv").open("w", encoding="utf-8", newline="") as index:
        sites = csv.writer(out, delimiter="\t", lineterminator="\n", quoting=csv.QUOTE_NONE, quotechar=None)
        inventory = csv.writer(index, delimiter="\t", lineterminator="\n")
        sites.writerow("path line start end function kind preview execution".split())
        inventory.writerow("path sha256 bytes candidates".split())
        for path in files:
            rel = path.relative_to(repo).as_posix()
            data = path.read_bytes()
            hits = sorted(candidates(parser, query, data),
                          key=lambda hit: (hit[0].start_byte, hit[0].end_byte, hit[1]))
            inventory.writerow([rel, hashlib.sha256(data).hexdigest(), len(data), len(hits)])
            for node, kind in hits:
                counts[kind] += 1
                preview = " ".join(node.text.decode().split())[:240]
                sites.writerow([rel, node.start_point.row + 1, node.start_byte, node.end_byte,
                                owner(node), kind, preview, "unknown"])
    return dict(files=len(files), sites=counts.total(), kinds=dict(counts), execution_verified=False)
