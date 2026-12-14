"""Reconcile per-variation prewarm evidence with the main mounted FXDB."""
import re


_MARKER = "SkylineVice shallow-coverage"
_ROW = re.compile(
    r" v1 variation=([0-9]+) stage=(5-[0-9]+|-) hash=([0-9a-f]{16}|-) state=(built|indexed|failed)"
)
_SUMMARY = "SkylineVice ShallowWaterSim prewarm:"
BINK_HEADER = re.compile(
    r"bink_frame_(?:draw|upload) movie=0x[0-9a-fA-F]+ hbink=0x[0-9a-fA-F]+ "
    r"decode_generation=[0-9]+ decoded_frame=[0-9]+(?= |$)"
)
_DRAW = re.compile(r" SkylineVice sf-hal draw #[0-9]+: scaleform_shaders_base2 .+")
_TOTALS = re.compile(r"([0-9]+)/([0-9]+) Vulkan compute pipelines built")


def read_shallow(logs, stages, passes, require_current=False):
    """Keep pass identity and source location. An aggregate alone earns no credit."""
    expected = {}
    for key, row in passes.items():
        if key[0].casefold() != "shallowwatersim" or int(row["technique_id"]) != 0:
            continue
        stage = row["stages"]
        if row["kind"] != "compute" and not stage.startswith("5-"):
            continue
        variation = int(row["variation"])
        if (variation in expected or not re.fullmatch(r"5-[0-9]+", stage)
                or stage not in stages):
            raise ValueError(f"invalid shallow compute selector {variation} at {key}")
        expected[variation] = key, stage

    if require_current and not logs:
        raise ValueError('missing current boot log')
    evidence = {}
    for log in logs:
        strict = require_current and log == logs[-1]
        batches = 0
        seen = set()
        built = 0
        with log.open(encoding="utf-8", errors="replace") as src:
            lines = enumerate(src, 1)
            for n, line in lines:
                if _MARKER not in line:
                    if (seen or strict) and _SUMMARY in line:
                        tail = line.partition(_SUMMARY)[2].rstrip()
                        # The draw writer can insert a full diagnostic after
                        # the prewarm prefix and before the first total digit.
                        if line.count(_SUMMARY) == 1 and _DRAW.fullmatch(tail):
                            n, continuation = next(lines, (n, ""))
                            totals = _TOTALS.fullmatch(continuation.rstrip())
                        else:
                            totals = _TOTALS.fullmatch(tail, 1) if tail.startswith(" ") else None
                        if (seen != expected.keys() or not totals
                                or (int(totals[1]), int(totals[2])) != (built, len(expected))):
                            raise ValueError(f"inconsistent shallow prewarm at {log}:{n}")
                        batches += 1
                        seen.clear()
                        built = 0
                    continue
                # Concurrent writers can place another diagnostic before
                # the newline. Preserve the full source line in runtime_gaps.
                if line.count(_MARKER) != 1 or _SUMMARY in line:
                    raise ValueError(f"multiple shallow events at {log}:{n}")
                event = line.partition(_MARKER)[2].partition("SkylineVice ")[0]
                event = BINK_HEADER.split(event, maxsplit=1)[0]
                match = _ROW.fullmatch(event.rstrip())
                if not match:
                    raise ValueError(f"malformed shallow receipt at {log}:{n}")
                variation = int(match[1])
                if variation not in expected or variation in seen:
                    raise ValueError(f"unknown or duplicate shallow variation {variation} at {log}:{n}")
                stage, digest, state = match.groups()[1:]
                key, mounted = expected[variation]
                missing = (stage, digest) == ("-", "-") and state == "failed"
                if not missing and (stage != mounted or digest == "-"
                                    or digest != stages[mounted]["code_hash"]):
                    raise ValueError(f"wrong shallow stage or hash for {key} at {log}:{n}")
                if state != "failed" and passes[key]["kind"] != "compute":
                    raise ValueError(f"unavailable shallow compute pass {key} at {log}:{n}")
                seen.add(variation)
                built += state == "built"
                evidence.setdefault(key, []).append((state, log.name, n))
        if strict and (seen or not batches or not expected):
            raise ValueError(f'missing complete shallow receipt batch in {log}')
        if seen and seen != expected.keys():
            raise ValueError(f"incomplete shallow prewarm in {log}, missing {sorted(expected.keys() - seen)}")
    return evidence
