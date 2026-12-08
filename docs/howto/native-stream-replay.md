# Windows native streaming replay

`stream_replay` is an opt-in comparison of a sequential buffered file reader and the production bounded IOCP reader. Both read the same physical ranges from local archives. Keep the archives immutable through the run. The replay verifies every output byte in a separate pass and fails on a short read or mismatch.

## Manifest and invocation

Use a UTF-8 TSV without a header. Each row has an archive path, a `u64` byte offset, a positive stored size in bytes, and optional release and deadline columns in microseconds from the start of each pass. Paths may be absolute or relative to the manifest. Numbers accept decimal or `0x` hexadecimal. Blank lines and lines beginning with `#` are ignored. An empty release means zero. An empty deadline omits that row from the miss count. Keep rows in nondecreasing release order. Row order is preserved for equal releases.

Once a verified world trace exists, export its physical archive paths, offsets, stored sizes and observed release and first-use deadlines into this format. From the project root, run:

```powershell
cargo run --release --manifest-path crates/skylinevice-native-streaming/Cargo.toml --bin stream_replay -- D:/captures/world-ranges.tsv world-trace 8 file-first
cargo run --release --manifest-path crates/skylinevice-native-streaming/Cargo.toml --bin stream_replay -- D:/captures/world-ranges.tsv world-trace 8 iocp-first
```

IOCP depth defaults to 8 and the file reader runs one request at a time. The replay preallocates one buffer per IOCP slot plus one for the file reader, each sized to the largest range. Their combined payload capacity is limited to 256 MiB. The order defaults to `file-first`. Record the order and cache conditions with any results. The replay leaves the Windows file cache in place, so the first pass may warm the second. Use alternating orders for comparisons and report first-read and warm runs separately.

## Interpreting results

Each pass reports the range sample count, stored bytes, elapsed milliseconds from replay start to last receipt, nearest-rank p95 and p99 scheduled-release-to-reader-receipt latency in microseconds, and missed deadlines over rows with a deadline. The replay yields between empty polls while IOCP requests are outstanding. Latency includes queueing and the delay before the replay harvests the completion. The elapsed time includes intentional gaps between releases. Timing covers reads into RAM. Engine FIFO publication, decode, upload, GPU visibility, and gameplay first use require their own measurements.

## Local startup control

The known raw FXDB startup span can serve as a one-range control. Use the local dump path for `shaders.rpf` and label the run as startup replay. One sample exercises the path and byte check. A world trace is needed for latency distributions and deadline comparisons. [Startup range provenance](../engine/ps5-world-streaming-evidence.md)

```powershell
$replayManifest = Join-Path $env:TEMP 'skylinevice-startup-fxdb-replay.tsv'
"$env:SKYLINEVICE_DUMP/shaders.rpf`t0x0E980000`t0x1A433C" | Set-Content -Encoding ascii $replayManifest
cargo run --release --manifest-path crates/skylinevice-native-streaming/Cargo.toml --bin stream_replay -- $replayManifest startup-fxdb-raw 8
```

A local release build reported byte-identical output for the 1,721,148-byte startup span. A separate two-archive synthetic fixture verified five ranges, including scheduled releases, with two misses over four deadlines for each reader. The filesystem cache state was uncontrolled in both runs.
