r43 j2 offline helpers (no title, no GPU). Run with `py -3.12 -s -E` from this directory.
- `elfdis.py VA [len]`: capstone listing of _decomp/ps5-retail/eboot.elf at an ELF VA.
- `ripscan/` (standalone crate): candidate rip-relative disp32 positions targeting [lo,hi). Build with
  `cargo build --release --manifest-path tools/census/r43_j2/ripscan/Cargo.toml` (own [workspace]).
- `ripconfirm.py VA [width]`: confirm ripscan candidates as real instructions (env RIPSCAN = ripscan.exe path).
- `bytewrites.py VA`: `mov byte [rip+d], imm8/reg8` writers of a byte global.
- `nextword.py code.bin...`: first word the sv-shader general decoder stops at, with its encoding/opcode
  (env DUMP_PROG = sv-shader dump_prog.exe).
