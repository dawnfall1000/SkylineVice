# ColorPicker ISA tools (development only)

* `rdna_dis.py <stage.code> [end]` - small RDNA2 (gfx10.1) disassembler (opcode names from
  `external/AnyPS5/tools/gfx1013_isa_forms.txt`; SDWA, literals, VOP3, SMEM, MUBUF, DS, MIMG).
* `isa_sim.py` - single-lane simulator of `CS_Reduction` phase 3 (ISA `0x4B8..0x7F8`): executes the
  original instruction words. `gen_golden.py` runs it on synthetic sums and writes
  `crates/skylinevice-color-picker/tests/golden_isa.txt`, which the CPU reference test replays.
* The stage code bytes come from the local mounted dump: run
  `SKYLINEVICE_DUMP_DIR=<dir> cargo test -p sv-effects --test color_picker_dump -- --ignored` and
  pass `<dir>/stage0.code` (set `STAGE0_CODE`). Nothing from the dump is committed.
