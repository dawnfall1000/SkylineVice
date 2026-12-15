# Command span submission and PSVI

The combined city-flo4 run used both `--psvi` and `--log-imports`. See the [observer instructions](../../../../tools/anykyty/README.md#flo-psvi-observer). The local inputs were `G:/gta6-run/city-flo4.log`, the corresponding calls.sites and calls.args.tsv, and the decoded `target/city-flo4-samples.tsv`. Keep raw register samples local.

## What the engine does

At ELF 000B482F in SubmitRendererCommandSpan (000B44E0), the engine zero-extends the word DcbRewindPacketSize at 0E3F5814 and adds the pending rewind address in R14. At 000B4841 it patches the jump target at that sum, with ESI=2. At 000B484E it passes the original R14 with ESI=1 to release the rewind. The jump at 000B4853 lands at 000B4916, immediately after the alternative DriverSubmitDcb call. Capture span handoffs on both branches. A tracer watching fresh DCB submissions alone misses the release path.

| Original call | Import | Last site snapshot | First register sample |
|---|---|---:|---|
| 000B4841 | JumpPatchSetTarget_0300 | 8,391 | RDI was 8 bytes above the sampled rewind, RSI=2, RCX=0x36 |
| 000B484E | RewindPatchSetRewindState | 8,253 | RSI=1 |
| 000B4911 | DriverSubmitDcb | 2,816 | Descriptor passed by pointer |

The first samples agree with a two-dword rewind followed by the four-dword indirect buffer packet. Flo's ReleaseRewind forwards six exposed dwords. The ELF proves the pointer relationship and call order. The samples alone are independent and do not identify a common invocation. The periodic writer reads sites at different times. The 138-count difference between the two patches does not establish missing releases.

## What PSVI saw

The observer drained 36,748 events with zero drops, 3,009 frames, 8,805 releases, 3,051 segments, 47,503 draws and 3,201 dispatches. It reported zero unmatched releases, segment errors, unsupported operations, unknown opcodes and resyncs. Some five-second windows had command-tail mismatches. The shutdown counters include later work than the periodic import file. There is no event-level producer join. This capture mainly covered startup. The separate city-flo2 heavy interval at 75 s recorded 56 compute submissions over seven frames.

The PSVI field `absent` counts packet kinds marked expected_absent by the scan tables. It does not measure missing shader registrations. Scan counts alone cannot prove GPU completion, visible output or a performance gain.

## Per-event verification

City-span1 used [patch 0011](../../../../tools/anykyty/README.md#per-event-command-spans) with the observer enabled and import logging off. The decoded caller was 000B44E0 for every event. The final file contained exactly the 16,967 rows reported by the writer. PSVI drained 44,535 total events with zero drops, 12,640 releases and no unmatched releases. No row relied on an inferred caller.

| Forwarded event | Return RVA | ELF call | Count | Dwords |
|---|---|---|---:|---:|
| Fresh graphics submission | 0xC4916 | 000B4911 | 4,327 | 20 |
| Rewind release | 0xC4853 | 000B484E | 12,640 | 6 exposed |

Of 4,326 intervals between consecutive submissions, 4,156 contained three releases, 169 contained one and one contained none. The six words are the observer's exposed rewind and jump window, not the size of the linked work. These are front-end observations. No compute submission was captured. A return address proves the immediate submitter, leaving the renderer pass that populated each linked buffer to be traced upstream.
