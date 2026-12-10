# Debug view (`SKYLINEVICE_DEBUG_VIEW`)

Opt-in, off by default. When the variable is unset the frame is untouched. When set, the
frame's primary image is replaced by one scene target right before presentation, so the window
and the title PNG capture (`SKYLINEVICE_CAPTURE_TITLE_PNG`) both show it. Use it to judge native
world-geometry draws before lighting and the post chain exist. The overlay still draws on top.

| value | title cell (ELF VA) | shows |
| --- | --- | --- |
| `gbuffer0` | `0D6FABC0` | first opaque G-buffer colour view |
| `gbuffer1` | `0D6FABC8` | second G-buffer view |
| `gbuffer2` | `0D6FABD0` | third G-buffer view |
| `gbuffer3` | `0D6FABD8` | fourth G-buffer view |
| `motion0` | `0D6FABE0` | first view of the motion pair |
| `motion1` | `0D6FABE8` | second view of the motion pair |

Mapping: the live view record address is read from the cell (`*(u64*)(image + 0x10000 + VA)`),
resolved with `startup_reader_chokes::resolve_attachment`, and the selected mip/layer is blitted
(NEAREST) to the full primary extent. Values are raw target contents (not lit, not tone-mapped).

Log lines (once each): `SkylineVice debug view <name>: record ... -> primary ...` when first
shown; `... frame left unchanged` with the reason when the cell is null, the record does not
resolve, the format pair cannot be blitted (needs BLIT_SRC/BLIT_DST, no integer/non-integer
mix; integer G-buffer formats cannot be shown) or recording fails. An unknown value is logged and
treated as unset. The variable also adds TRANSFER_DST to the primary's usage, so it must be set
before the output is created (process start).
