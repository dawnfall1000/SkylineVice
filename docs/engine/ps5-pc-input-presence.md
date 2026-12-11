# Does the PS5 retail eboot ship the PC input system?

Static analysis of `_decomp/ps5-retail/eboot.elf` (1.0, sha256 `8864ed04…4a679a`, the canonical IDA
build) with a cross-check on `_decomp/ps5-retail-v1002/eboot.elf` (1.002, sha256 `da8f6412…608ef2`).
Addresses are ELF VAs of 1.0. Nothing was booted. Scripts: `tools/census/pc_input/`.

## Verdict: partial

- **No PC platform backend.** No Windows, XInput, DirectInput, Raw Input, GameInput, Steam Input or
  SDL code or import. The binary is a PS5 ELF whose only input imports are Sony libraries.
- **The engine's keyboard and mouse layer is compiled in and runs.** The input-source vocabulary
  (`KEY_*`, `MOUSE_*`, `PAD_*`), a combined keyboard-and-mouse device object, and a 256-entry key
  state keyed by Windows virtual-key codes are all present. The device is registered at startup and
  polled every frame.
- **Keyboard: live.** Fed by Sony's USB keyboard API (`sceImeKeyboardOpen` / `sceImeUpdate`).
- **Mouse: skeleton only.** The device emits mouse position, delta and wheel events, but every value
  is a compile-time zero and no mouse button is ever emitted. `libSceMouse` is linked with zero
  imported functions.
- **Not established:** whether the shipped control data binds any game action to a key or mouse
  source, and whether a PC controls menu (rebinding, mouse sensitivity) exists. See "Open points".

## Evidence

### 1. Imports

`imports.py` lists every imported NID with its library (736 imports in 1.0, same set for input in 1.002).

| Library | Imports | Functions (call sites) |
|---|---|---|
| libScePad | 11 | Init `06F52773`, Open `06F527E9`, ReadState `06F52802` `084123FD`, GetControllerInformation `06F5285C` `084125F5`, IsRemoteController, Close ×4 `06F545D1…`, SetVibration `008B8356` `08412FF8`, SetLightBar, SetTriggerEffect, GetTriggerEffectState |
| libSceIme | 3 | KeyboardOpen `0840F951`, KeyboardClose `0840F9CF` `06F54F5C`, Update `0840F7DB` |
| libSceMouse | **0** | module and library are in the needed list (`0ABE8555`), no symbol imported |
| libSceUserService | 13 | user identity, not device input |

Strings (`strings.py`, 659k strings): zero hits for xinput, dinput, DirectInput, RawInput, GameInput,
SDL_, steam, user32, WM_. The `MouseEvent`, `KeyboardEvent`, `MOUSE_DOWN`, `KEY_DOWN` strings at
`09C5xxxx`–`09C7xxxx` are ActionScript class and event names of the Scaleform GFx runtime, not engine
input code.

### 2. Input-source enum (`source_enum.py`, full dump in `ps5-pc-input-source-enum.txt`)

Parser enum descriptor at `0AB9AA10`, value table at `09E61360` (pointer `0AB9AA20`, count word
`0AB9AA3C`), 204 entries of `{u32 name hash, i64 value}`. Names are stored as case-sensitive Jenkins
one-at-a-time hashes; 162 of 204 were recovered by hashing candidate names.

| Value range | Entries | Recovered names |
|---|---|---|
| `0x0008`–`0x00FF` | 135 | all: `KEY_BACK` … `KEY_F24`, `KEY_OEM_*`, `KEY_RAGE_EXTRA1..4`, `KEY_CHATPAD_*`. Values are Windows VK codes |
| `0x1000`–`0x100B` | 12 | `MOUSE_LEFT`, `MOUSE_RIGHT`, `MOUSE_MIDDLE`, 5 unnamed (`0x1003`–`0x1007`, presumably extra buttons), `MOUSE_WHEEL_UP`, `MOUSE_WHEEL_DOWN`, `MOUSE_X`, `MOUSE_Y` |
| `0x2000`–`0x2003` | 4 | unnamed; `0x2000`/`0x2001` are emitted as mouse absolute X/Y (section 4) |
| `0x3000`–`0x3013` | 20 | all: `PAD_LUP` … `PAD_START`, `PAD_LX/LY/RX/RY` |
| `0x4000`, `0x6000`, `0xE000`, `0xF000` | 33 | unnamed (inferred: further pad classes such as touch, motion, triggers) |

Seven parser member descriptors point at this enum (relocations at `0A6DF1E3`, `0A7401F1`,
`0A740294`, `0A97A08D`, `0AAEEB5B`, `0AB99901`…`0AB9A752`), so binding structures in data files are
typed with it. Code that walks the whole table per device: `008B7B20`, `028E6AB0`, `0840FFB0`,
`08411BF0`.

### 3. Keyboard path (live)

- Per-frame poll `0840F780` (`PollRetailInputAndEmitPadEdges`), called from `0113DCD0`, `06A10685`
  and the input init `06F52CCE`.
- It opens the keyboard with `sceImeKeyboardOpen(254, {handler 0840FB40, arg 0E063434})` while
  `byte_E063435` is set (set by init at `06F525F0`), retries until it succeeds, and calls
  `sceImeUpdate(0840FB40)` every frame.
- Handler `0840FB40`: event 257/258 (key down/up) translates the USB HID usage through the 256-byte
  table at `09E632C4` into a Windows VK code and writes `0x80`/`0` into the staging array
  `0E063308[256]`; modifier bits go to `VK_LSHIFT…VK_RMENU` slots (`0E0633A8…`). Event 262 sets the
  reopen flag.
- The poll copies staging into the double buffer `0E063108[2][256]` and flips `dword_E063408`.
- Flag `byte_E065FC8` (set by the pad poll at `084123B0` line 89 when the pad sample is intercepted by
  system UI) clears the staging array. It is not a platform switch.
- Only one function outside the input library reads the key array directly: `00A24410` ("any key
  down" scan). Everything else goes through device events (section 4).
- The handler also counts character events into `dword_E063430` (cap 30) but stores no character and
  the count has no reader other than the per-frame reset: typed-text delivery looks vestigial
  (inferred from the reference scan, not traced further).

### 4. Keyboard-and-mouse device object

- Singleton at `0E063540`, vtable `0A3B2D18`, built under guard `0E063580` (`05269E30`, also inline
  in init and poll). Init registers it first via `03E91DF0` into the device table `0E63AFA8`
  (32 slots), before the four pads, so it is device index 0. Lookup by id: `0840F360`.
- Vtable: update `08411390`, supports-class `084118A0` (accepts class `0x0000`, `0x1000`, `0x2000`),
  active-sources `08411BF0`.
- Update `08411390` emits one event per changed key (`08411700`, id = `VK << 8 | device`, type 7
  down / 11 up, value 1.0/0.0) to the listener list at device+8 through `0840FA30`.
- The same function emits six mouse events: `0x2000`, `0x2001` (absolute X, Y scaled by the
  reciprocal output extent), `0x100A`, `0x100B` (`MOUSE_X`, `MOUSE_Y`), `0x1008`, `0x1009` (wheel).
  Disassembly `084114DD`–`084116EE` shows each value is `0.0` (xor-zeroed register, or immediate 0 /
  `0x80000000`), compared against the cached field at device `+0x28…+0x3C`. They fire at most once.
  No event with id `0x1000`–`0x1007` (buttons) exists in the function.

### 5. Platform switch

None found for input. There is no runtime enum that selects a console or PC path: the device set is
fixed at compile time (one keyboard-and-mouse device plus four `scePad` records `0E063630`,
`0E063BF0`, `0E0641B0`, `0E064770`). The mouse being constant-folded is the compile-time remnant.

### 6. 1.002

Same input imports (libSceMouse still empty); the HID table, enum table and keyboard handler bytes
are found at identical file offsets, so the addresses above hold for 1.002 in this region.

## Open points (flagged, not verified)

1. **Bindings.** Whether any action is bound to `KEY_*`/`MOUSE_*` in shipped data. The control data
   lives inside `common.rpf`/`data.rpf` in packed form (no plain `KEY_`/`control/` text found by raw
   scan); only `common:/data/control/prompts.meta` (`09C57A2E`) is named in the eboot.
2. **Listeners.** Which game systems subscribe to device 0's listener list was not enumerated.
3. **PC options UI.** No rebinding, key-name or mouse-sensitivity text exists in the eboot, but UI
   text is hashed and stored in data files, so absence here proves nothing about the menus.
4. 42 enum names are unrecovered; the class meaning of `0x4000`/`0x6000`/`0xE000`/`0xF000` is inferred.

## What this means for the SDL3 attachment

- **Keyboard** can be fed at the engine's own layer with no new engine code: write `0x80`/`0` per
  Windows VK code into `0E063308[256]` before the poll runs (or replace handler `0840FB40` and the
  three `sceIme*` calls in `0840F780`). The engine then produces key events itself.
- **Mouse** has no data input to feed. Position, delta and wheel need the constant operands in
  `08411390` replaced by real values (or native code dispatching the same events to device+8 via
  `0840FA30`); buttons `0x1000`–`0x1007` need emission added, since the function has none.
- **Gamepad** stays the `scePad` path already owned by `crates/sv-input`.
- Whether keyboard or mouse input then does anything in game depends on open point 1.

## Reproduce

```
cd tools/census/pc_input
py -3.12 -I imports.py <eboot.elf> imports.tsv            # section 1
py -3.12 -I plt_callers.py <eboot.elf> ImeKeyboardOpen=0x8F67340 ImeUpdate=0x8F67360 PadReadState=0x8F67390
py -3.12 source_enum.py <eboot.elf> .                      # section 2
py -3.12 rip_refs.py <eboot.elf> E063108 E063410           # run from repo root; needs numpy, target/pseudoc
py -3.12 -I strings.py <eboot.elf> strings.tsv
```

Pseudo-C used: `target/pseudoc/08/{0840FB40,08411390,08411700,08411BF0,084118A0}.c`,
`05/05269E30.c`, `03/03E91DF0.c`, `00/00A24410.c`; `0840F780` via `tools/ida/query/qpool.sh`.
