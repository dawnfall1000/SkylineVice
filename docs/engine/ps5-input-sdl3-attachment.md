# SDL3 attachment to the engine input module

How SDL3 is attached to the retail engine's input module, what each SDL input becomes on the engine
side, and what has and has not been verified. Addresses are ELF VAs of the 1.0 eboot (PE RVA = VA +
0x10000); hooks are bound by name through `tools/title-startup/installers/retail-1.0-symbols.tsv`.

Based on two static reports:

- [Engine input module](ps5-input-module.md): module map, pad object
  layout, attachment points A to E.
- [PC input presence](ps5-pc-input-presence.md): the engine's keyboard-and-mouse layer is compiled
  in; keyboard is live and mouse is a constant-zero skeleton.

## Decision

The eboot has no PC platform backend to swap out (no XInput, DirectInput, Raw Input or GameInput).
What it has is the engine's device layer with a console backend underneath. SDL3 is attached at
that backend, once per device class:

| Device | Attachment point | State |
|---|---|---|
| Gamepad | The 28 `scePad*` / `sceUserService*` call sites (report cut A) | In tree before this task, unchanged |
| Keyboard | The 4 `sceIme*` keyboard call sites of the frame poll and shutdown (report cut C, import-site variant) | Added by this task |
| Mouse | None | Not attached, see Limitations |

Everything above those calls runs stock: the pad poll `084123B0` (dead zones, adaptive calibration,
connect callback, edge detection), the keyboard handler `0840FB40`, the keyboard-and-mouse device
`0E063540`, listeners, the event queue and the control layer.

Why not the deeper pad-object cut (report cut B: replace `084123B0`, `01685C30`, `008B8330`): the
report lists unknowns it depends on (virtual callers of the output slot, two descriptor slots), and
the console sample layout is not yet a limit. Cut A stays until it is.

Why the import sites for the keyboard and not a direct write into the key array `0E063308`: the
title's own handler already does the HID-to-VK translation and the modifier handling, the native
side needs no title address, and the write happens on the title thread at the point in the frame
poll where the console delivers it (`0840F7DB`, before the copy at `0840F7FA`).

## Code

| Piece | Where |
|---|---|
| SDL3 owner: init, hotplug, sampling, rumble, key feed | `crates/sv-input/src/owner.rs` |
| Pad and user console adapter | `crates/sv-input/src/guest.rs` |
| Keyboard lane (new) | `crates/sv-input/src/ime.rs` |
| DLL exports | `crates/skylinevice-arena-host/src/abi/input.rs` (`sv_input_*`) |
| Call-site installer | `tools/title-startup/installers/input/attach_ps5_input.py` (armed by default, `--arm-input`) |
| Installer check | `tools/title-startup/tests/input/test_ps5_input.py` |

SDL3 is the workspace's existing dependency (`sdl3 = "=0.23.0"`, features `ash`,
`build-from-source-static`, `hidapi`); nothing was added. `InputOwner` runs on the SDL window
thread and is fed by the existing window event pump; the title threads only read lock-free
snapshots and drain queues.

## Gamepad

Lifecycle: `sdl.gamepad()` initialises the SDL gamepad subsystem with HIDAPI and background events
forced on. `GamepadAdded` opens the device and binds it to the first free of four ports, preferring
the port the same unit had before (serial, then path, then GUID and name). `GamepadRemoved` frees
the port. Each bind bumps the port's connect generation; the engine sees the change through the
connected byte and connection count of the sample and runs its own connect or disconnect callback.

### Buttons

The sample carries the console button word; the stock poll rotates it into the engine word
(`new = (old & 0xFFFF0000) | rol16(raw & 0xFFFC, 8) | ((raw & 2) << 8) | ((raw >> 12) & 0x100)`).

| SDL3 input | Console bit | Engine bit | Engine source |
|---|---|---|---|
| `SDL_GAMEPAD_BUTTON_SOUTH` | `0x4000` | `0x0040` | `PAD_RDOWN` |
| `SDL_GAMEPAD_BUTTON_EAST` | `0x2000` | `0x0020` | `PAD_RRIGHT` |
| `SDL_GAMEPAD_BUTTON_WEST` | `0x8000` | `0x0080` | `PAD_RLEFT` |
| `SDL_GAMEPAD_BUTTON_NORTH` | `0x1000` | `0x0010` | `PAD_RUP` |
| `SDL_GAMEPAD_BUTTON_LEFT_SHOULDER` | `0x0400` | `0x0004` | `PAD_L1` |
| `SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER` | `0x0800` | `0x0008` | `PAD_R1` |
| `SDL_GAMEPAD_AXIS_LEFT_TRIGGER` non-zero | `0x0100` | `0x0001` | `PAD_L2` (digital) |
| `SDL_GAMEPAD_AXIS_RIGHT_TRIGGER` non-zero | `0x0200` | `0x0002` | `PAD_R2` (digital) |
| `SDL_GAMEPAD_BUTTON_LEFT_STICK` | `0x0002` | `0x0200` | `PAD_L3` |
| `SDL_GAMEPAD_BUTTON_RIGHT_STICK` | `0x0004` | `0x0400` | `PAD_R3` |
| `SDL_GAMEPAD_BUTTON_START` | `0x0008` | `0x0800` | `PAD_START` |
| `SDL_GAMEPAD_BUTTON_DPAD_UP` / `RIGHT` / `DOWN` / `LEFT` | `0x0010` / `0x0020` / `0x0040` / `0x0080` | `0x1000` / `0x2000` / `0x4000` / `0x8000` | `PAD_LUP` / `PAD_LRIGHT` / `PAD_LDOWN` / `PAD_LLEFT` |
| `SDL_GAMEPAD_BUTTON_TOUCHPAD`; `SDL_GAMEPAD_BUTTON_BACK` on Xbox-class and generic pads | `0x100000` | `0x0100` | `PAD_SELECT` |

Not mapped: Guide, Share/Misc, paddles.

### Axes, triggers, dead zones

| SDL3 input | Sample field | Conversion | Engine side (stock) |
|---|---|---|---|
| Left/right stick X, Y (i16, −32768…32767) | 4 bytes, 0…255, centre 128 | `(v + 32768) >> 8` | `byte * 0.0078740157 − 1.0039370` clamped to −1…1, then the radial dead zone (inner 0.25 seed or adaptive, outer from pad `+0x478`); the player snapshot adds a fixed 0.13 |
| Left/right trigger (i16, 0…32767) | 2 bytes, 0…255 | `(v * 255 + 16383) / 32767` | `byte / 255`, then inner/outer remap from pad `+0x480…+0x48C` |
| Touchpad fingers (0…1) | two contacts, 1920 × 1080 | `x * 1919`, `y * 1079` | swipe accumulators, touch events |
| Accelerometer (m/s²), gyroscope (rad/s) | acceleration in g, angular velocity, orientation quaternion | divide by 9.80665; orientation integrated from the gyroscope with gravity correction | motion lanes `0x4000…` |

No dead zone is applied on the native side. The per-device remap layer (`sv-input-remap`, overlay
controls page) sits between the raw SDL sample and the published one.

### Output

| Engine call | SDL3 |
|---|---|
| `scePadSetVibration` (large, small motor, 0…255) from the pad poll and the stop-vibration slot | `SDL_RumbleGamepad(low = large * 257, high = small * 257, 500 ms)`, re-sent every 250 ms while non-zero; scaled by the remap profile |
| `scePadSetLightBar` / `scePadResetLightBar` | `SDL_SetGamepadLED` (reset restores the per-port default colour) |
| `scePadSetTriggerEffect` | `SDL_SendGamepadEffect` with the DualSense effect payload; ignored on other pads |

Output commands carry the port's connect generation and are dropped if the pad changed in between.

### Keyboard as a pad

With no gamepad on port 0, keyboard and mouse are mapped onto a virtual pad by `sv-input-remap`
(`SV_INPUT_NO_KEYBOARD=1` disables it). This is separate from the engine keyboard lane below.

## Keyboard (engine lane)

The frame poll `0840F780` opens a keyboard with `sceImeKeyboardOpen(254, {arg 0E063434, handler
0840FB40})`, calls `sceImeUpdate(handler)` every frame and closes on loss and at shutdown. Those
four call sites (`0840F951`, `0840F7DB`, `0840F9CF`, `06F54F5C`) now tail-jump to
`sv_input_ime_keyboard_open`, `sv_input_ime_update` and `sv_input_ime_keyboard_close`.

Flow: the SDL window thread queues key transitions (focused window only, not while the overlay
captures input, key repeat dropped). The update call drains the queue on the title thread and
calls the title's handler once per transition with a console key event: id 257 (down) or 258 (up),
HID usage at `+8`, status at `+12` with bit 0 set and the HID modifier byte in bits 8…15. The
handler writes `0x80` or `0` into the VK key array `0E063308`; the engine diffs the array and emits
its own key events. Focus loss, overlay capture, shutdown and a queue overflow release every held
key.

### Mapping

SDL scancodes are USB HID keyboard usages, so the native side passes them through; the VK column
is the title's own table `09E632C4`, read from the ELF.

| SDL scancode (HID usage) | Engine VK |
|---|---|
| `A`…`Z` (`04`…`1D`) | `41`…`5A` |
| `1`…`9`, `0` (`1E`…`27`) | `31`…`39`, `30` |
| `RETURN` `28`, `ESCAPE` `29`, `BACKSPACE` `2A`, `TAB` `2B`, `SPACE` `2C` | `0D`, `1B`, `08`, `09`, `20` |
| `MINUS` `2D`, `EQUALS` `2E`, `LEFTBRACKET` `2F`, `RIGHTBRACKET` `30`, `BACKSLASH` `31` | `BD`, `BB`, `DB`, `DD`, `DC` |
| `SEMICOLON` `33`, `APOSTROPHE` `34`, `GRAVE` `35`, `COMMA` `36`, `PERIOD` `37`, `SLASH` `38` | `BA`, `DE`, `C0`, `BC`, `BE`, `BF` |
| `CAPSLOCK` `39` | `14` |
| `F1`…`F12` (`3A`…`45`) | `70`…`7B` |
| `PRINTSCREEN` `46`, `SCROLLLOCK` `47`, `PAUSE` `48` | `2C`, `91`, `13` |
| `INSERT` `49`, `HOME` `4A`, `PAGEUP` `4B`, `DELETE` `4C`, `END` `4D`, `PAGEDOWN` `4E` | `2D`, `24`, `21`, `2E`, `23`, `22` |
| `RIGHT` `4F`, `LEFT` `50`, `DOWN` `51`, `UP` `52` | `27`, `25`, `28`, `26` |
| `NUMLOCKCLEAR` `53`, `KP_DIVIDE` `54`, `KP_MULTIPLY` `55`, `KP_MINUS` `56`, `KP_PLUS` `57`, `KP_ENTER` `58` | `90`, `BF`, `6A`, `6D`, `6B`, `92` |
| `KP_1`…`KP_9`, `KP_0` (`59`…`62`), `KP_PERIOD` `63` | `61`…`69`, `60`, `6E` |
| `APPLICATION` `65` | `5D` |
| `LCTRL` `E0`, `LSHIFT` `E1`, `LALT` `E2`, `LGUI` `E3` (status bits 8…11) | `A2`, `A0`, `A4`, `5B` |
| `RCTRL` `E4`, `RSHIFT` `E5`, `RALT` `E6`, `RGUI` `E7` (status bits 12…15) | `A3`, `A1`, `A5`, `5C` |

Usages with a zero table entry (`NONUSHASH` `32`, `NONUSBACKSLASH` `64`, `F13` and up, media keys)
are ignored by the handler. Scancodes above `FF` are dropped on the native side.

`SV_INPUT_ENGINE_KEYBOARD=0` keeps the lane open but silent. That equals the previous behaviour:
the executing base's keyboard service opens successfully and never delivers a key event.

## Limitations

- **Mouse is not attached.** The engine's mouse update compares against compile-time zeros and has
  no button emission, so there is no data input to feed; native code would have to dispatch events
  to the listener list at `0E063540+8` itself. Mouse reaches the game only through the
  keyboard-as-pad mapping.
- **Whether keys do anything in game is unknown.** Keys now reach the engine's key array and
  device events. Whether the shipped control data binds any action to `KEY_*` sources is not
  established (packed inside `common.rpf` / `data.rpf`).
- **Possible double input.** If such bindings exist, a key can act twice when no gamepad is
  connected: once through the keyboard-as-pad mapping and once through the engine lane. Set
  `SV_INPUT_ENGINE_KEYBOARD=0` or `SV_INPUT_NO_KEYBOARD=1` to keep one path.
- **No text input.** The event's character field is left zero; the handler only counts characters
  and no reader of that count was found.
- **Scripted input** (`SV_INPUT_SCRIPT`) drives the pad only.
- **Version binding.** The eight new symbols (three import stubs, four call sites, the handler)
  are in the carrier table. All eight resolve at the same VAs on 1.002; later builds need a rescan.
- Gamepad limits are those of cut A: four ports, the console sample layout (8-bit axes, two touch
  contacts), no Guide/Share/paddle buttons.

## Verification

Done:

- `cargo check -p sv-input --tests` and `cargo check -p skylinevice-arena-host` pass.
- `cargo test -p sv-input --lib ime::` passes (1 test, no SDL or GPU): open, busy and not-opened
  results, event layout, modifier status bits, duplicate filtering, release on focus loss, release
  after queue overflow.
- `py -3.12 tools/title-startup/tests/input/test_ps5_input.py` passes: all 32 call sites match the
  retail ELF and target their import stub, the handler anchor matches, 18 stubs execute.
- `attach_ps5_arena.py` on the stock 1.0 PE completes; the four keyboard sites call stubs that jump
  through the three new imports.
- Event layout, modifier bit positions and the open/update/close contract were read from the
  disassembly of `0840FB40` and `0840F780`; the VK table was read from the ELF.

Not done:

- No boot and no controller or keyboard test on the running title. The gamepad path is unchanged
  code; the keyboard lane has never run against the title.
- The other `sv-input` tests (they create SDL virtual joysticks) and the arena-host tests were not
  run.
- No 1.002 PE/plan or runtime was checked. On the 1.002 ELF, `sv-elfmap` resolved all eight
  keyboard symbols at their original VAs. The input fixture (`test_ps5_input.py --elf <1.002 ELF>`)
  confirmed all 32 call sites and ran all 18 redirect stubs against the recorder, just as on 1.0.

First boot check: the log line `SkylineVice sv-input engine keyboard opened: … handler=…` proves
the open site was reached; with `SV_INPUT_TRACE=1`, `SV_INPUT_TRACE sceImeUpdate key_events=N`
appears when keys are replayed. An svtrace probe on the key array is the next step to confirm the
handler's writes.
