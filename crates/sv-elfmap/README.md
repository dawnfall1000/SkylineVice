# sv-elfmap

Maps any PS5 retail eboot ELF without IDA (`elfmap scan`), exports the 1.0 knowledge as VA-free named
entries (`elfmap carry`) and resolves them on another build (`elfmap resolve`) with verification and
by-name refusal. Formats: [SCHEMA.md](SCHEMA.md). Pipeline, self-test and update procedure:
[tools/port/README.md](../../tools/port/README.md).

Standalone workspace (own `Cargo.lock`), so the root `--locked` build is unaffected:

    CARGO_TARGET_DIR=D:/SkylineVice/target/wk-r73-port/cargo cargo build --release --locked --manifest-path crates/sv-elfmap/Cargo.toml
