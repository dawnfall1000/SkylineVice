"""Extract one local shader payload after checking its sealed census and archive."""
import argparse
import csv
import hashlib
import io
import json
from pathlib import Path

if __package__:
    from .archive_raw import MEMBERS
    from .coverage_receipt import _seal, _unique
else:
    from archive_raw import MEMBERS
    from coverage_receipt import _seal, _unique


def extract(batch, member, stage, archive, output):
    """Verify the extraction inputs independently of unrelated boot logs."""
    base, size = MEMBERS[member]
    receipt = batch / "archive" / "verified.json"
    summary = json.loads(receipt.read_text(encoding="utf-8"), object_pairs_hook=_unique)
    if not isinstance(summary, dict) or summary.pop("summary_sha256", None) != _seal(summary):
        raise ValueError("coverage summary changed or unsealed")
    key = f"archive/{member}/isa.tsv"
    index = (batch / key).read_bytes()
    if hashlib.sha256(index).hexdigest() != summary["report_sha256"][key]:
        raise ValueError(f"stale shader index {key}")
    rows = csv.DictReader(io.StringIO(index.decode("utf-8")), delimiter="\t", strict=True)
    if rows.fieldnames != ["stage", "archive_code_start", "length", "sha256"]:
        raise ValueError("unexpected shader index columns")
    matches = [r for r in rows if r["stage"] == stage]
    if len(matches) != 1:
        raise ValueError(f"expected exactly one entry for {member}/{stage}, got {len(matches)}")
    row = matches[0]
    start, length = int(row["archive_code_start"]), int(row["length"])
    if not base <= start < start + length <= base + size:
        raise ValueError(f"invalid shader range for {member}/{stage}")
    with archive.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != summary["sha256"]:
            raise ValueError("archive SHA-256 mismatch")
        stream.seek(start)
        payload = stream.read(length)
    if len(payload) != length or hashlib.sha256(payload).hexdigest() != row["sha256"]:
        raise ValueError("truncated or mismatched shader payload")
    with output.open("xb") as stream:
        stream.write(payload)
    return row["sha256"]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("batch", type=Path)
    parser.add_argument("member", choices=MEMBERS)
    parser.add_argument("stage", help="Stage ID from isa.tsv, e.g. 1-299")
    parser.add_argument("--archive", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path, help="New local file in an existing directory")
    args = parser.parse_args()
    try:
        digest = extract(args.batch, args.member, args.stage, args.archive, args.output)
    except (OSError, ValueError, TypeError, KeyError, csv.Error) as error:
        parser.error(str(error))
    print(f"{args.member}/{args.stage} {digest} {args.output}")
