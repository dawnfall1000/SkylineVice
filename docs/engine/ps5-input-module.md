# PS5 retail: the engine input module

Static map of the input module in the PS5 retail eboot (1.0, ELF sha256 `8864ed04…`), written so an
SDL3 backend can be attached to it. Addresses are ELF VAs (PE RVA = VA + 0x10000). Nothing was built
or booted for this report.

Evidence tags: **V** = read directly in pseudo-C, ELF bytes, or the relocation table. **I** = inferred.
**?** = not established. The binary is stripped; every name here is ours. RAGE-style analogies
(pad device, mapper, control) are inferences.

Companion files:

- `ps5-input-module-names.tsv`: name queue for the next canonical IDA batch (not yet applied).
- `tools/census/input_module/check_tables.py`: re-derives the vtables, the key table and the constants
  quoted below from the ELF.
- [PC input presence](ps5-pc-input-presence.md): the sibling
  report on the keyboard-and-mouse layer and the 204-entry source enum with recovered names.
- [SDL3 attachment](ps5-input-sdl3-attachment.md): the implementation and verification.

## 1. Summary

The module has four layers. Only the lowest one touches the console.

| Layer | What it is | Where |
|---|---|---|
| Platform backend | 11 `scePad*` imports, 3 `sceIme*` keyboard imports, 4 `sceUserService*` imports | call sites listed in section 2 |
| Devices | 4 physical pad objects, 4 placeholder pads, 1 keyboard-and-mouse object, one 32-slot device registry | `0E063630…`, `0E064D68…`, `0E063540`, `0E63AFA8` |
| Event plumbing | per-device listener list, 16-byte events `{device \| code<<8, flags, 0, float}` | `0840FA30`, `028E6EC0`, queue `0D7B5790` |
| Control layer | two input contexts with action records and timestamped value entries; game and script read these | `0D7B2DE0`, `0D7B66F0`, readers in section 6 |

The boundary between platform code and the engine abstraction is the pad object's virtual interface
(vtable `0A3B2B20`) plus the keyboard handler `0840FB40`. Everything above reads device objects
through virtual calls, the pointer table `0E064D48`, or events. Nothing above the device layer calls
a console import, except `sceUserService*` (user identity) and three leaf output calls listed in
section 2.

The tree already replaces the platform backend: `tools/title-startup/installers/input/attach_ps5_input.py`
retargets the 28 `scePad*`/`sceUserService*` call sites to `crates/sv-input` (SDL3). The keyboard
implementation also retargets the four `sceIme*` calls to that owner while preserving the original
engine handler. Section 8 compares these cuts with deeper ones this map makes possible.

## 2. Platform backend (V)

Every site is a plain `call rel32` to the import stub.

| Import (stub) | Call sites | Containing function |
|---|---|---|
| `scePadInit` (`08F67370`) | `06F52773` | input init, inside `06F525F0` |
| `scePadOpen` (`08F67380`) | `06F527E9` | same; the only open in the image |
| `scePadReadState` (`08F67390`) | `06F52802`, `084123FD` | init; pad poll `084123B0` |
| `scePadGetControllerInformation` (`08F673A0`) | `06F5285C`, `084125F5` | init; pad poll |
| `scePadIsRemoteController` (`08F673B0`) | `06F5286B`, `0841260B` | init; pad poll |
| `scePadGetTriggerEffectState` (`08F67410`) | `08412885`, `08412893` | pad poll |
| `scePadSetLightBar` (`08F673F0`) | `08412EE0` | pad poll |
| `scePadSetTriggerEffect` (`08F673D0`) | `08412F02` | pad poll |
| `scePadSetVibration` (`08F673E0`) | `08412FF8`, `008B8356` | pad poll; stop-vibration virtual `008B8330` |
| `scePadResetLightBar` (`08F67400`) | `01685FB1` | output-command virtual `01685C30` |
| `scePadClose` (`08F673C0`) | `06F545D1`, `06F545E8`, `06F545FF`, `06F54616` | input shutdown `06F54410` |
| `sceImeKeyboardOpen` (`08F67340`) | `0840F951` | frame poll `0840F780` |
| `sceImeKeyboardClose` (`08F67350`) | `0840F9CF`, `06F54F5C` | frame poll; shutdown |
| `sceImeUpdate` (`08F67360`) | `0840F7DB` | frame poll |
| `sceUserServiceInitialize`, `GetInitialUser`, `GetLoginUserIdList` | `0419892E`, `0419893A`, `0419894F` | engine entry `041987F0` |
| `sceUserServiceGetEvent` | `085AEFD2` | user event thread `085AEF50` |

There is no `sceMouse*` import, no motion-controller import and no second pad API
(`target/wk-r71-kytybound/boundary.tsv`).

## 3. Lifecycle

### 3.1 Init (V)

`RunRetailModeTwoStartupStreaming` `06F525F0`, branch `a1 == 2`, reached from scheduler job
`06F54FD0`:

1. Registers the keyboard-and-mouse device `0E063540` (vtable `0A3B2D18`) in the device registry
   through `03E91DF0`.
2. `sceSysmoduleLoadModule(149)`; sets `byte_E063435 = 1` (keyboard open requested).
3. Registers the four placeholder pads `0E064D68`, `0E065200`, `0E065698`, `0E065B30` and publishes
   them in the pad pointer table `0E064D48[4]`.
4. `scePadInit`, then for each of the four user IDs in `0AB211C0`: skip IDs `<= 0`; `scePadOpen(id,0,0,0)`
   into `pad+0x5B0`; first `scePadReadState`; controller information; remote flag; stick dead-zone
   seeds.
5. Puts each opened pad into the first free slot of `0E064D48` (`032FF990(pad, slot)` swaps it in for
   the placeholder and migrates listeners; `pad+0x2C` holds the slot).
6. First call of the frame poll `0840F780`; `dword_AAE8FC0 = -1` (no main pad yet); clears the four
   per-player snapshots.

Static construction of the pad objects is in `0840DA10` (physical constructor `03EABD00` → base
initializer `03EABDA0`).

### 3.2 Per-frame update (V)

`0113DC80`, called from `RenderRetailRegularCallback` `0113C130` at `0113C287` (also `06F55004`,
`06F5579B`):

| Order | Call | Role |
|---|---|---|
| 1 | `0840F780` frame poll | keyboard open/close/update, key double buffer, keyboard device update `08411390`, four `084123B0` pad polls, `008B95A0` edge emitter per connected pad |
| 2 | `008B8430` | per-player snapshots (`008B8C80` ×4), main-pad latch, input disable gates |
| 3 | `06F50320` | context tick: drains the event queue through `08B37B80` into the action records |
| 4 | `021DA0F0(&0D7B69B0)` | per-frame reset of the second context's binding manager |
| 5 | `00A24410`, `06F55060` | device-change notification and the controller-reconnect UI |

A second pair `06A10640` (poll only) and `06A106A0` (`008B8430`) is registered as callbacks from
`069AF0E0` (data refs `069CF884`, `069CFE33`); which state uses them is **?**.

### 3.3 Shutdown (V)

`06F54410`, registered with key `0x1CE84E75` by `037D4110`/`037D5980` through `037D5130`. With
`a1 == 1` it detaches each pad (`0840F430`: swap the placeholder back, clear the registry slot),
calls `scePadClose` four times without checking the handle, clears `0E064D48`, sets
`dword_AAE8FC0 = -1`, closes the keyboard. The dispatcher that invokes the registered entry is **?**.

### 3.4 Hotplug (V)

The pad poll owns it. On a successful read with the connected byte set and `pad+0x28` clear it calls
the connect callback with `1` and sets `pad+0x28`. On a failed or unconnected read with `pad+0x28`
set it calls it with `0` and clears the latch. The callback is a member-function triple at
`0E064D30` (adjust) / `0E064D38` (target) / `0E064D40` (base). `030271D0` installs the default
`08317040`, which sends hash `0x50614C79` (connect) or `0x6624FB2C` (disconnect) through `04139310`.
The poll never calls `scePadOpen`; pads are opened once at init. Whether a login event reopens a pad
is **?**.

## 4. Device layer

### 4.1 Globals (V)

| Address | Size | Content |
|---|---|---|
| `0E063630`, `0E063BF0`, `0E0641B0`, `0E064770` | 0x5C0 each | physical pad objects, vtable `0A3B2B20` |
| `0E064D68`, `0E065200`, `0E065698`, `0E065B30` | 0x498 each | placeholder pads (base class), vtable `0A3B2C20` |
| `0E064D48` | 4 × ptr | active pad per slot; readers fall back to the placeholder when null |
| `0E064D30` / `38` / `40` | 3 × 8 | connect/disconnect callback |
| `0AAE8FC0` | i32 | main pad slot, `-1` until a pad shows a new button press (`pad+0x30 & ~pad+0x34`) |
| `0E63AFA8` | 32 × ptr | device registry, lock `0E062EC0`; index is the low byte of every event id |
| `0E063540` | 0x40 | keyboard-and-mouse device, vtable `0A3B2D18` |
| `0E063308` | 256 B | live key array, index = Windows VK code, `0x80` down / `0` up |
| `0E063108`, `0E063408` | 2 × 256 B, u32 | key double buffer and its newest-copy selector |
| `0E063434`, `0E063435` | u8, u8 | keyboard lost / open-requested flags |
| `0AB211C0` | 4 × i32 | logged-in user IDs (`-1` empty); source of `scePadOpen` |
| `0E065FC8` | u8 | set by the pad poll when the sample's button word has bit 31 set; wipes keys and stops vibration (**I**: "input intercepted by the system") |

### 4.2 Pad object layout

Base class is 0x498 bytes, the physical pad 0x5C0 (deleting destructors `084136D0` and `084137B0`
free exactly these sizes, **V**). Offsets not listed are unknown.

| Offset | Type | Field | Evidence |
|---|---|---|---|
| `+0x000` | ptr | vtable | constructors |
| `+0x008`, `+0x010`, `+0x018`, `+0x020` | ptr, ptr, u64, ptr | listener list head, tail, count, live-iterator stack | `03E9CB90`, `0840FA30` |
| `+0x028` | u8 | connect callback fired | pad poll |
| `+0x02C` | i32 | slot in `0E064D48`, `-1` if none | `032FF990` |
| `+0x030`, `+0x034` | u32, u32 | buttons now, buttons previous frame (engine bit order, section 4.3) | `0841265D` |
| `+0x038`, `+0x03C` | f32, f32 | left stick X, Y after dead zone, −1…1 | pad poll |
| `+0x040`, `+0x044` | f32, f32 | right stick X, Y | pad poll |
| `+0x048`, `+0x04C` | f32, f32 | L2, R2 analog 0…1 | pad poll |
| `+0x050…+0x068`, `+0x078…+0x084` | f32 each | per-button 0.0/1.0 (section 4.3) | `08412E04…08412E63` |
| `+0x088`, `+0x08C`, `+0x090`, `+0x094` | u32 each | trigger-effect state for two triggers, now and previous | pad poll, table `09E633C4` |
| `+0x098`, `+0x12C`, `+0x1E8`, `+0x27C`, `+0x310`, `+0x3A4` | 0x94 each | adaptive calibration trackers (10-sample rings) for L stick, R stick, L2, R2, 1−L2, 1−R2 | `0840EF70` |
| `+0x1C0`, `+0x1D4` | f32[4] each | running stick extrema | pad poll |
| `+0x438`, `+0x43C…+0x450` | u32, f32[6] | shadow copies used by the edge emitter (buttons, sticks, triggers) | `008B95A0` |
| `+0x45C`, `+0x45D` | u8, u8 | connected now, previous | pad poll; getter `08413730` |
| `+0x45F`, `+0x460` | u8, u8 | vibration compare latch, vibration dirty | pad poll, `01685C30` |
| `+0x470`, `+0x474` | f32, f32 | stick inner dead zone L, R (negative = use adaptive value; seed 0.25) | pad poll |
| `+0x478`, `+0x47C` | f32, f32 | stick outer dead zone L, R | pad poll |
| `+0x480…+0x48C` | f32[4] | trigger inner L, R and outer L, R | pad poll |
| `+0x490`, `+0x494` | f32, f32 | vibration levels 0…1 for the two motors | `01685C30`, `008B8C80` |
| — physical pad only — | | | |
| `+0x498…+0x50F` | bytes | trigger-effect request passed to `scePadSetTriggerEffect` (mask at `+0x498`, two 0x38-byte entries from `+0x4A0`) | `01685C30`, `08412EEE` |
| `+0x510` | u32 | light-bar colour, `-1` = none | `01685C30` |
| `+0x520`, `+0x530`, `+0x540` | f32[4] each | acceleration, angular velocity, orientation quaternion | pad poll |
| `+0x550`, `+0x560`, `+0x570` | f32[4] each | previous-frame copies of the three | pad poll |
| `+0x58C`, `+0x590` | f32, f32 | accumulated touch swipe X, Y, 0…1 | pad poll |
| `+0x594`, `+0x596` | u16, u16 | touchpad resolution | controller information |
| `+0x598` | u8 | touch count | pad poll |
| `+0x59A…+0x5AD` | packed | two touch contacts: position now, previous, id now, previous | pad poll |
| `+0x5B0` | i32 | console pad handle, `-1` closed | init |
| `+0x5B4`, `+0x5B5` | u8, u8 | trigger effect pending, light bar active | `01685C30` |
| `+0x5B6` | u8 | remote-play controller | `scePadIsRemoteController` |

Console sample offsets consumed by the poll (stack buffer at `rbp-0xA0`, **V**): buttons `+0x00`,
sticks `+0x04…+0x07`, L2/R2 `+0x08/+0x09`, orientation `+0x0C`, acceleration `+0x1C`, angular
velocity `+0x28`, touch count `+0x34`, contacts `+0x3C…+0x48`, connected `+0x4C`.

### 4.3 Button word (V)

`0841262B…0841265D`:

```
new = (old & 0xFFFF0000) | rol16(raw & 0xFFFC, 8) | ((raw & 2) << 8) | ((raw >> 12) & 0x100)
```

Console button names in the middle column are the SDK's (**I**); the numeric mapping, float slots and
event codes are **V**. Code names come from the source enum recovered by hash in the sibling report.

| Engine bit | Console bit | Button | Float slot | Event code |
|---|---|---|---|---|
| `0x0001` | `0x0100` | L2 digital | — (analog `+0x48`) | `0x3009` `PAD_L2` (analog) |
| `0x0002` | `0x0200` | R2 digital | — (analog `+0x4C`) | `0x300C` `PAD_R2` (analog) |
| `0x0004` | `0x0400` | L1 | `+0x50` | `0x3008` `PAD_L1` |
| `0x0008` | `0x0800` | R1 | `+0x54` | `0x300B` `PAD_R1` |
| `0x0010` | `0x1000` | Triangle | `+0x58` | `0x3004` `PAD_RUP` |
| `0x0020` | `0x2000` | Circle | `+0x5C` | `0x3005` `PAD_RRIGHT` |
| `0x0040` | `0x4000` | Cross | `+0x60` | `0x3006` `PAD_RDOWN` |
| `0x0080` | `0x8000` | Square | `+0x64` | `0x3007` `PAD_RLEFT` |
| `0x0100` | `0x100000` | Touchpad click | `+0x68` | `0x300E` `PAD_SELECT` |
| `0x0200` | `0x0002` | L3 | — | `0x300A` `PAD_L3` |
| `0x0400` | `0x0004` | R3 | — | `0x300D` `PAD_R3` |
| `0x0800` | `0x0008` | Options | — | `0x300F` `PAD_START` |
| `0x1000` | `0x0010` | D-pad up | `+0x78` | `0x3000` `PAD_LUP` |
| `0x2000` | `0x0020` | D-pad right | `+0x7C` | `0x3001` `PAD_LRIGHT` |
| `0x4000` | `0x0040` | D-pad down | `+0x80` | `0x3002` `PAD_LDOWN` |
| `0x8000` | `0x0080` | D-pad left | `+0x84` | `0x3003` `PAD_LLEFT` |

Sticks emit `0x3010…0x3013` (`PAD_LX`, `PAD_LY`, `PAD_RX`, `PAD_RY`). Motion uses `0x4000…0x4009`
(3 + 3 + 4 lanes) and touch `0x6000…`; which lane is which sensor is **I**.

### 4.4 Analog conditioning (V)

- Stick component: `clamp(byte * 0.0078740157 − 1.0039370, −1, 1)` (`09C7AE6C`, `09C7E6C0`).
- Stick dead zone is radial: `dir * clamp((|v| − inner) / (1 − inner − outer), 0, 1)`. `inner` and
  `outer` come from `+0x470…+0x47C` when non-negative, otherwise from the adaptive trackers.
- Trigger: `byte / 255` (`09C7CBC8`), then the same inner/outer remap with `+0x480…+0x48C`.
- Vibration out: `clamp(level, 0, 1) * 65535 / 257` per motor, sent when either level exceeds `1e-6`
  or the dirty flag is set; both levels are cleared after each poll.
- The per-player snapshot applies a second, fixed 0.13 dead zone and scales by 127.5
  (`008B8C80`); the event emitter sends the floats unmodified.

### 4.5 Pad virtual interface (V, slots from the ELF relocation table)

| Slot | Physical `0A3B2B20` | Base `0A3B2C20` | Role |
|---|---|---|---|
| `+0x00`, `+0x08` | `08413690`, `084137B0` | `08413690`, `084136D0` | destructors |
| `+0x10` | `00A24980` | `08413720` | class descriptor |
| `+0x18` | `084123B0` | no-op | poll (the frame poll calls it directly, not through the slot) |
| `+0x20` | `00A02290` | `084135D0` | supports code class (base: `0x3000` only) |
| `+0x38` | `01685C30` | no-op | output commands: vibration, light bar, trigger effect |
| `+0x40` | `08413730` | same | is connected (`+0x45C`) |
| `+0x48` | `03E9CD80` | same | list active codes (used for listener replay) |
| `+0x50` | `08413040` | stub | get value and edge flags for a code |
| `+0x58…+0x80` | `008B9580`, `008BAED0`, `03E9D270`, `008BAEB0`, `008B9590`, `008BAEC0` | stubs | acceleration, angular velocity, orientation: current and previous |
| `+0x88` | `008B8330` | no-op | stop vibration now |
| `+0xA8`, `+0xB0` | `008B9520`, `008B9530` | stubs | touch count, touch records |
| `+0xB8`, `+0xC0` | `0840FB20`, `0840FB30` | stubs | touchpad resolution |
| `+0xC8`, `+0xD0` | `08413020`, `08413030` | stubs | touch swipe accumulators |
| `+0xD8` | `084135E0` | same | reset inputs |

The output slot `+0x38` takes a batch of command objects (target selector at `cmd+8`). Opcode 0 and
10 raise a vibration level (selector 0 → `+0x494`, 1 → `+0x490`), opcode 1 sets the light-bar colour,
opcode 2 clears, selectors 2 and 3 address the two trigger effects. Its callers are virtual and were
not enumerated (**?**).

### 4.6 Keyboard-and-mouse device (V unless marked)

- The IME handler `0840FB40` receives key-down (257) and key-up (258) events, translates the HID usage
  at `event+8` through `09E632C4` (HID → Windows VK, 96 non-zero entries) and writes `0x80` or `0`
  into `0E063308[vk]`. Modifiers bypass the table: they are written from the status dword at
  `event+12` into VK slots `A0…A5`, `5B`, `5C`. Event 262 marks the keyboard lost.
- `0840F780` copies the live array into the double buffer each frame; `08411390` diffs the two
  copies and emits one event per changed key (`08411700`): code = VK, flags 7 down / 11 up.
- Device fields `+0x28…+0x3C` carry codes `0x2000`, `0x2001`, `0x100A`, `0x100B`, `0x1008`, `0x1009`
  (mouse X/Y and wheel in the source enum). The update compares them with constant zero, so they
  never fire on this build. Mouse button codes `0x1000…0x1007` are never emitted.
- `qword_A3E9C40`, tested around these blocks, is a null hook pointer used in about 300 unrelated
  functions (**I**: instrumentation); it is not a mouse API.

## 5. Event plumbing (V)

- Event record, 16 bytes: `+0` id = registry slot | `code << 8`; `+4` flags (3 analog, 7 pressed,
  11 released; touch uses 1 or 3); `+8` zero or auxiliary (trigger-effect state for L2/R2); `+0xC` float value.
- `008B95A0` diffs each connected pad against its shadow fields and dispatches through
  `0840FA30(pad+8, &event)`.
- Listeners are added by `03E9CB90(device, node)`, which also replays the current state through
  virtual slots `+0x48`/`+0x50`, and removed by `0840FEB0`.
- `008B7B20(slot)` binds the main pad: it fills one of eight 0x38-byte nodes at `0D7B2DE0 + 0x27F0`
  with callback `028E6EC0` and context `0D7B30A0`, after unbinding the old device and queueing
  release events for it.
- `028E6EC0` appends the event to the queue at `0D7B5790` (count `0D7B5798`) unless the event's code
  class is in the context's suppress set.
- `08B37B80` (100 KB, called from `06F50320` at `06F503E0`) drains the queue into the action
  records. **How an event code selects an action value entry was not mapped (?)**; the bindings are
  loaded from packed control data.

## 6. Control layer and consumers

### 6.1 Objects (V)

| Address | Size | Content |
|---|---|---|
| `0D7B2DE0` | 0x3910 | input context 0 (gameplay; returned by `0008DE70` when input is allowed) |
| `0D7B66F0` | 0x3910 | input context 1; role **?** (script natives address both) |
| `+0x2C0` of each (`0D7B30A0`, `0D7B69B0`) | — | binding manager: lock, action-record array (`0D7B30F0`, 0x160 bytes per record), event queue |
| `0C373810`, `0C373B48`, `0C373E80`, `0C3741B8` | 0x338 each | per-player pad snapshot and vibration effect lists; lock `0C3737F0` |

Action record (0x160): value view at `+0xD0` (`+4` count, `+8` pointer to 48-byte value entries,
`+0x40` scale), enable masks at `+0x118`/`+0x120`, flags at `+0x158`. Value entry (48 bytes): three
`{u32 source id, f32 value}` pairs at `+0x00`, `+0x08`, `+0x10`, then a history ring of 12-byte
samples `{source, value, time ms}` (`+0x18` capacity, `+0x1C` count, `+0x20` pointer, `+0x28` head).
Null source id is `0x00F000FF`. Reading `+0x04` as current and `+0x0C` as previous is **I** from the
just-pressed tests.

Per-player snapshot (0x338): `+0x250` pad slot, `+0x254…+0x260` four stick axes as integers
(×127.5 after the 0.13 dead zone), `+0x264…+0x2A0` one flag per button, `+0x2B0…` previous-frame
copy, `+0x000`/`+0x208` vibration effect lists, `+0x30C` vibration scale. It writes the pad's
vibration levels `+0x490`/`+0x494`.

### 6.2 Readers the game calls (V for address, count and operation)

| Address | Shape | Returns | Direct callers |
|---|---|---|---|
| `0370FC80` | `(view, slot, flags)` | f32, comparison sample × scale | 118 |
| `00B67BE0` | `(view, flags)` | f32, first sample scaled and clamped | 60 |
| `0276B620` | `(view, slot, flags, threshold)` | bool, value past threshold | 35 |
| `08411CA0` | `(view, flags)` | f32 clamped to 0…1 | 33 |
| `030326E0` | `(view, slot, flags, threshold)` | bool, crossed threshold this frame | 27 |
| `05F73380` | `(record index, generation)` | f32 from context 0 | 14 |
| `0370E3C0` | `(view, slot, flags)` | f32, current sample × scale | 10 |
| `00B651A0` | `(view, slot, window ms, mask, state)` | bool, state held within a time window | 51 sites |
| `02DCF640` | `(out, context+0x58, key)` | action record handle (resolver, not a value) | 95 |
| `0008DE70` | `(player)` | context 0, or null when input is blocked | 6 |

The seven value readers are called from 297 sites in 157 functions; the busiest callers are
`06AAC730` (12), `075BCED0` (12), `07BEDA40` (7). The list with sites is in the worker output this
report was built from and can be regenerated with `tools/ida/query/qpool.sh … x:<reader>`.
Many consumers inline the read instead (context 0 is referenced from 369 sites, context 1 from 126),
so this is a lower bound.

Script natives: 28 handlers in `06C2F3B0…06C336A0` match the community `PAD::` labels by hash (labels
are not recovered symbols). Examples: `06C315F0` (`IS_CONTROL_PRESSED`, hash `6A8DA5B50C5DE432`),
`06C31360` (`GET_CONTROL_NORMAL`), `06C322F0` (`IS_CONTROL_JUST_PRESSED`), `06C32120`
(`DISABLE_CONTROL_ACTION`, mutates masks through `021D94F0`), `06C2F3B0` (`SET_CONTROL_SHAKE`, via
`0270F290`), `06C317F0` (`STOP_CONTROL_SHAKE`, calls `008B81A0`), `06C32D80`/`06C32E80` (trigger
effects, via `08B36ED0`). They resolve the action with `02DCF640` and read the value entry inline.

Direct pad consumers that bypass the control layer (V): `008B8C80` and `008B8430` (snapshots, main-pad
latch), and `028E4B10`/`028E5590`, a per-entity component that binds the main pad with `032FF780`
and polls it through virtual slot `+0x50` every update (**I**: gameplay state, not UI).

How the Scaleform menus receive input was not traced to a dispatch site (**?**).

### 6.3 Input gates (V)

- `008B81A0(context, 1)` flushes a context; `008B8430` calls it on both contexts when the game state
  byte selected by `0C160120` is 1, when there is no player, or when `byte_E4274F3` is set.
- `byte_E4274F3` (read by about 480 functions) blocks reads; it is derived from `0E0E8EB8`/`0E0E8EB9`.
- Player state `[+4176]+196` is a per-player input-lock bitfield; bit meanings **?**.

## 7. User identity feed (V)

`041987F0` fills `0AB211C0` from `sceUserServiceGetLoginUserIdList` and stores the initial user in
`0E4288C4`. Thread `085AEF50` polls `sceUserServiceGetEvent` every 30 ms and queues engine events 3
(login) and 4 (logout); `02626FC0` applies them to `0AB211C0` and notifies subscribers through
`0261F0A0`. Neither path opens or closes a pad. A pad's slot in `0E064D48` follows open order, not
the user ID; the main pad is whichever pad is pressed first.

## 8. Attachment points for an SDL3 backend

| # | Cut | What the native side supplies | What stays stock | Notes |
|---|---|---|---|---|
| A | The 28 `scePad*`/`sceUserService*` call sites (in tree today) | console-layout samples, handles, user IDs | everything from the pad poll up | Engine dead zones, adaptive calibration, hotplug and edge logic all run. SDL data is packed into the console sample layout first. |
| B | Pad object: replace poll `084123B0` (4 direct calls at `0840F844/52/60/6E`), output slot `01685C30` (`0A3B2B58`) and stop slot `008B8330` (`0A3B2BA8`) | pad fields of section 4.2 written from SDL3; rumble, light bar and trigger effects taken from the command batch | pointer table, edge emitter, listeners, control layer | Removes the console sample format. The native poll must also do the connect callback, the previous-frame copies, the per-button floats and the vibration clear. Init (`06F525F0`) and shutdown (`06F54410`) still call the imports, so cut A's init/close sites remain or are replaced with it. |
| C | Keyboard: write `0E063308[vk]` before the copy at `0840F7FA`, or own the three `sceIme*` sites and call `0840FB40` | key state indexed by Windows VK; modifiers in `A0…A5`, `5B`, `5C` | diff, events, bindings | Smallest keyboard cut. Whether shipped control data binds any action to keyboard sources is **?** (packed data), so keys may produce events that no action consumes. |
| D | Mouse: dispatch events for `0x100A`/`0x100B`/`0x1008`/`0x1009`/`0x1000…0x1007` to the listener list at `0E063540+8` | relative motion, wheel, buttons | bindings | The stock update compares against constant zero, so native code has to dispatch itself. Same open question as C. |
| E | Event queue: append 16-byte events to `0D7B5790` under the context lock | events with stock device ids and codes | action records | Skips device objects entirely; breaks the direct pad consumers in section 6.2 and the vibration path. Not recommended. |

Recommendation: keep A as the working pad path and move to B when the console sample layout becomes
a limit (extra axes, per-device dead zones, gyro). B is the lowest point where the data has engine
meaning and one object serves every consumer. Add C for keyboard; D only after the bindings question
is answered. No cut above the device layer is needed.

Before implementing B, map the remaining unknowns that B depends on: the virtual callers of the
output slot, and which fields `00A02290` (slot `+0x20`) and `00A24980` report for the physical pad.

## 9. Not established

- Event code → action value entry routing inside `08B37B80`; the size of the action enum.
- Role of context 1 (`0D7B66F0`).
- Whether shipped control data binds keyboard or mouse sources.
- Menu (Scaleform) input dispatch.
- Callers of the pad output slot `+0x38`; the dispatcher that runs the shutdown entry.
- Which state uses the second pump (`06A10640`/`06A106A0`).
- Meaning of pad fields not listed in section 4.2 and of motion lane order.
- Pressed / just-pressed / held semantics of `00B651A0` (its compare is SIMD and not in the dump).
- 1.002 addresses: this map is for the 1.0 eboot; hooks must be rebound per eboot through `sv-elfmap`.

## 10. How this was produced

Read from `target/pseudoc` (per-function pseudo-C), `tools/ida/query/qpool.sh` decompiles and xrefs
on pooled read-only database copies, and the ELF itself. Four read-only agents mapped the pad device
layer, the control layer, the keyboard device and the consumers. I re-checked these against the ELF
with `check_tables.py`: the three device vtables, the button transform at `0841262B`, the HID → VK
table, the trigger-state table and the conversion constants. The remaining **V** items rest on the
agents' quoted pseudo-C and were not independently re-read.
