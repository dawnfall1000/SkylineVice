# PS5 main-menu content: ordered UI layers, movie load and owners

Static walk (r55-n5) on a private copy of the retail database with the ELF `R_X86_64_RELATIVE` relocations applied in memory. Addresses are ELF VAs (PE RVA = ELF + 0x10000). Gate rows: `target/census/r55-gates-n5.tsv`. Witness profile: `target/census/r55-n5-witness.cdb`.

## What the ordered UI bank draws

`PublishRetailOrderedUiRecordBank` (`0x01751090`) does not create menu content. Each frame it walks one list of **UI layers**, `[0x0AFAA0B0]` (capacity, count `+4`, array `+8`, lock `0x0AFAA090`), and calls each layer's vtable `+0xC8` to write one record into the next bank. `DrawOrderedUiRecordBanks` (`0x018E4600`) calls record vtable `+0x30` for visible records. Records with order `<= 9999` draw before the HDR UI composite and records with order `>= 10000` draw after it.

- **Insert:** `0x03828040` (sorted by order `layer+0x48`).
- **Remove:** `0x02752AF0`.
- **Re-sort:** `0x0527B8A0`.
- **Callers of the insert:** the layer activate methods (vtable `+0xA8`) `0x051D8530`, `0x051DD240` and `0x051E4270`, plus the base-layer message handler `0x01C86AA0` for message `0x7B6BB44F`.

| Layer family | Vtable | Ctor / parser type | Record builder (+0xC8) | Record vptr | Record draw (+0x30) | What it draws |
| --- | --- | --- | --- | --- | --- | --- |
| Movie base | `0A318638` | `02F9E9A0`, hash `0xB66DD46B` | `051DB0B0` (also inlined in `01751090`) | `0A31D7A8` | `018E48C0` | Scaleform movie instance |
| Movie M | `0A318878` | `02F9E8B0` (registration `03B11ED0`) | `051E2B80` | `0A31D808` / `0A31D8E8` | `051E23C0` → `018E48C0` | Scaleform movie instance |
| Movie N (M subclass) | `0A3189D8` | `02F9E840` | `051E2B80` | same | same | Scaleform movie. The name comes from a hash: `03937F20` → `01AA5B10` |
| Video | `0A318338`, `0A318438` | `051BCF90`, `051BCEB0`/`051BCF20`, hashes `0xC6CD0B56`/`0x3333105F` | `051D80E0` | `0A31D888` | `05210900` | Bink frame `089E0AB0` or fallback rectangle `051D8D30` |
| im Y | `0A318538` | `051BC710` | `051DD060` | `0A31D968` | `051DD760` | im rectangles |
| im W | `0A318B38` | `051BB110` | `051E40B0` | `0A31D9C8` | `051E4710` | im rectangles. Also called directly from `0x0113D987` |

The stock reference capture (`menu-x1`, branch `rendermap/r21-p16`) recorded these draws:

- **Video record:** `018E4698 → 05210900` in 145 samples, on the fallback-rectangle branch → `02D20AC0` → `00074A50`.
- **Movie record:** `018E48C0` in 4 samples.
- **Scaleform batch submit:** `01A21276` in 131,863 samples.
- **Direct im W draw:** from `0113D98C`.

## Which movie is the main menu

The menu is defined by data, not by code.

- **Movie layers:** a movie layer's name is the C string at `layer+0xB8`.
- **Owner-created layers:** this string is copied from the owner component's `+0x1C0` by `02F9EDC0`, called through owner methods `02F9ED20` and `02F9ED70`. Those methods also set the UI context mode `+0x1344` to 9 or 8. The owners are parser types (`03B09EB0`, `03B09E40`) loaded from `platform:/data/ui` data.
- **Class N:** the name comes from a hash lookup instead.
- **Creation:** in `01C8E250` state 0 the name is loaded at `01C8E4DF` and hashed at `01C8E512`. Then `02637F90` creates the controller and resolves the definition from the ScaleformStore by that hash.

The RPF9 TOCs of `data.rpf` and `common.rpf` are encrypted on disk, so the owner records cannot be read statically. A string scan of the ELF finds no movie names except `gamepad_icons.gfx`, `font_lib_efigs.swf` and `gfxfontlib.swf`. **The main-menu movie name is therefore a witness row:** one cold reading of `bp5550` (name at creation), `bp5551` (layer set) and `bp5552` (owner) on the integrated build identifies it.

Plaintext data in `common.rpf` does identify the **landing-page background video**:

- **XML:** `LandingPageVideos`, at file offset `0x600688`.
- **Video:** `default` and `bigvalley` both select `common:/movies/landingPage/bigValley01_crop`.
- **Sound:** `BigValley01_Mountain`.

If the menu draws this video through a UI layer, the layer is the video family. That is an inference; `bp5553` and `bp5554` confirm it.

## Movie load path and owners

| Step | Site | Kind | Native owner / status |
| --- | --- | --- | --- |
| Layer create request (name hash) | `01C8E250`, `01C8E512` | CPU | keep stock |
| Controller (0x1100 bytes) + definition lookup | `02637F90` → `02638450` | CPU | keep stock |
| Store definition load | `08CF3FF0` (r52-u6) | CPU | keep stock |
| Instance | `01C8ED51` → `02635DB0`, publish `01C8EDC1` | CPU | keep stock |
| Movie bitmaps: shell and backing | `01A1AFD0` (`01A1B2F9`/`01A1B271`/`01A1B334`) | GPU resource | existing (r52-u6) |
| Bitmap / glyph-cache update | `01A1B580` (vtable `+0xA0`), fallback `01A1BE06` | GPU upload | **open** (D3 cut 1) |
| Mounted TXD textures | `00AC3A23`, `01A204F2` | GPU resource / reader | **open** (D3 cuts 2–3) |
| Fonts | `font_lib_efigs.swf` (`02635B60`), `gfxfontlib.swf` (`026390A0`, `03402B80`) | font library movies + glyph cache | glyph texture updates converge on `01A1B580` (inference) |
| Scaleform draw | `018E48C0` → … → `01A1FFA0` | draw | existing installers; pass routing n6; shaders r50-q1/g7 |
| Video layer frame | `05210900` → `089E0AB0` | draw | **open**: `startup_bink.rs` `slot()` is dead code |
| Video fallback rectangle | `051D8D30` → `02D20AC0` → `00074A50` | draw | **open**: provider for the selected pass |
| im layers W/Y | `051E4710`, `051DD760` | draw | W **open** (observed); Y witness |

## Next cuts

1. **Name the menu movie.** Boot once with `target/census/r55-n5-witness.cdb`. The lines `R55N5 movie_name` / `layer_movie` / `owner_movie` give the name, and `video_activate` / `bink_frame_draw` show whether a video layer is on.
2. **Upload bitmaps and glyphs.** Write the native upload at `01A1BE06` from engine ImageData. Every movie bitmap and every glyph-cache update passes through `01A1B580`.
3. **Add draw providers.** Cover the video fallback rectangle (`02D20AC0` pass), the im W rectangle, and the Bink frame draw (rage_bink techniques 0–3 through `startup_bink.rs`).
