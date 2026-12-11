# Independent review receipt

Scope: static temporal/exposure lifecycle diagnosis, no code execution acceptance.

Initial independent Claude review: FAIL. It found an omitted normal opposite-index exposure read, an omitted full teardown route, missing title-mode5 auxiliary resources and incomplete slow selector citations. These were corrected using the original ELF, pooled IDA and selected local shader ISA. The initial reviewer’s suggestion that the full teardown callback was queued/on mode change was itself corrected: pooled IDA identifies064B1C60 as renderer shutdown and062B4570 immediately calls its callback at its tail.

Final independent Claude review: **PASS**, subagent sa-0-b736aaa5. It verified the normalTAA previous/current exposure descriptor/data-load paths, common side record and semantic identities, conservative read retention, immediate shutdown chain, mode5 resource requests, independent exposure index and gated TAA rotation. No material factual or unsafe seam issue remained. Two nonblocking notes: add a reader-frontier row for equal-extent CS2640 currentj (done; same already-reviewed facts), and mention direct03865400 shutdown clear (does not touch the exposure pair or change teardown reachability; existing chain retained).

Final reviewer did not edit files or execute tests/builds/GPU/title. One read-only pooled IDA query timed out; its remaining small body was checked against original ELF instead. Final review covers SEAM and evidence; the subsequently added companion-interface ownership cross-reference and the tabular currentj row contain no new runtime implementation.

Validation here: isolated `cargo build -j2 -p sv-shader --bin disasm`, source decoding and SGD5 parsing only. No tests, GPU/window workload or title boot. No production recorder was installed. Canonical IDA names were queued as text, not applied.
