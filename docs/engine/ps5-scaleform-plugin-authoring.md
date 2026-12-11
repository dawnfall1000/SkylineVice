# Custom UI: retail Scaleform display-list boundary

The working boot menu and loading screens exercise presentation. To author UI, target the movie's display list **before** its capture, not the HAL end-flush queue. Stock ELF SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`; all addresses below are ELF VAs. These are static findings from a disposable copy of the canonical IDA database, not observations of plugin execution.

## A stock example a plugin can model

`02403130` builds a HUD meter decoration. At `02403170` it calls `02413EF0` with the parent wrapper in RDI, an output pair at owner+0x40 in RSI, `flash.display.Sprite` in RDX and `MeterItemPreviewOverpowerEffectContainer` in RCX. R8D=2, R9D=0 and the stack argument is zero. It reuses that output as the parent of two `flash.display.Shape` children, with separate destinations at owner+0x50 and +0x60. The stroke creation call is `024031C6`. Neither child is a GPU object or an external movie file.

`02413EF0` checks the parent's backing owner, takes/releases references, copies class and instance names into bounded buffers and handles replacement of an existing output. The lower `01D51120` path checks an AS3 movie state, creates a value, sets `name`, then invokes `addChild` via `01D516D0`; it has a distinct lookup/fallback path. At `01D50FC0` destruction queries `parent`, invokes `removeChild` only for an appropriate parent value and releases the managed value. The latter is not a generic destructor for the two-word output passed to `02413EF0`.

`01C83C40` provides a separate text example: it calls `BeginRetailUiNamedMethodOnWrapper` (`01D2D160`) with `setTextFormat`, including branches setting `underline`. It is not proof of an API that creates arbitrary text fields.

## Capture and ownership

The movie-definition factory is `02635DB0`; `01C8EDC1` publishes the resulting view at controller+0xC0. `018E48C0` advances/submits an existing movie; it takes a reference to the capture at movie+0x98 before submission to `018E4A50` and releases it afterwards. That capture is **not** the parent wrapper expected by `02413EF0`. A valid render capture or a UIAPP handle is not sufficient authority to mutate the display list.

## Live plugin result

The Windows sample in `examples/plugin-ui/scaleform_badge.c` ran through normal retail startup with the native renderer. `target/ps5-kyty-plugin-ui-present.log.err` records plugin init returning 0 and ticket 1 completing all 16 GFx commands. The present capture `target/plugin-ui-re/badge-present.png` is 1920×1080 at epoch 827. The non-background bounding box in its upper-left region is exactly `[32,32,288,80)` as requested by the plugin. This verifies plugin-authored geometry through the real display list. The fill is a cyan gradient rather than the requested flat blue, and the glyphs are not readable white text. Neither color/text fidelity nor update/removal across movie transitions is verified. The attachment parent is borrowed, not a persistent stage handle.

## Ownership and remaining integration gates

Use `tools/kyty/trace/probes-plugin-ui-authoring.txt` separately from r99 (overlapping sites). The child-request probe records both wrapper addresses and the requested class/name; the attach/release probes record the managed wrapper. These are different identities: do not join output-pair addresses directly to managed wrapper addresses. Verify publication of the inner wrapper, UI-thread ownership, which movie is active across narration/loading transitions, the output-pair constructor/destructor, and teardown order before exposing create/destroy. The plugin ABI supports named AS3 method calls on scoped objects; it does not expose raw guest pointers. Acceptance is a plugin-owned shape appearing, updating and disappearing through the stock display list without disturbing the surrounding retail UI.
