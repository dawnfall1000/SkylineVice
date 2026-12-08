# R21 p2: retail structured buffer creation (`014C9990`)

## Boundary and coverage

`efa73b5` already calls `install_prim_misc` for `014C9BB4`, `014C9F40`, and shared destructor `002F272C`. The older integrated r19 PE has jumps at all three and the 23 package caller instructions still match their stock ELF bytes. The stale `uncovered` labels in `menu-x1` and the p16 tree describe the lack of *per-caller* patches, not the lack of this shared descriptor cut. Each of the 23 has an observed `014C9990@014C9BB9` chain in p16's `menu-path-tree.tsv`. That is a stock witness, not a native boot or a downstream readiness proof. No new caller patches. Any more-specific existing upstream arm retains precedence.

The viable shared primitive retains engine count (`EDI`), 12-bit stride (`ESI`), mode (`EDX`), source record (`RCX`), flags (`R8D`), submode (`R9D`), selectors and prior root (stock stack words). Before creating the shell, `014C99C6..9A1B` retires/replaces an old object, taking linked-owner/virtual alternatives where applicable. `014C9A35` allocates the shell; flags bit 3 embeds its view (`obj+0x28 = obj+0x40`), otherwise `+0x28` stays null and the view cut is not reached. The optional transient CPU publication at `014C9CA1` is unchanged. The factory stores count/stride, mode/kind, and CPU backing at `obj+0x18`; nonnull `source[2]` supplies retained bytes, otherwise it takes the owned allocator path. Only `014C9C70` seeds owned backing and only when `source[0] != 0`, for exactly `source[1]` bytes. The allocator failure/free/return-null and special allocator `INT 41` stay stock. The factory has no blanket clear.

Native `014C9BB4` replaces only pool allocation/descriptor encoding. The existing owner now sees the exact source record saved at `[rbp-0x50]`: borrowed bytes follow the existing contract; a missing source or null source pointer seeds **no bytes**; a short initializer transfers only its initialized prefix, including for large raw or structured outputs. Alias extent remains the full proven view; the suffix is undefined until the real first writer. Existing GPU allocation recipe is unchanged; neither the guest CPU allocation nor the command producer is replaced in this patch. `aux+0x18` stays null, and the engine shell and object/cache stores are unchanged. `AL=1` rejoins at `014C9BB9`. Declines replay `014CA270` with the exact original return word, including its stock pool trap and the caller's `014C9CC9` false arm. Bridge rejection traps at the thunk; no false successful alias. The sibling LUT call, direct helper export, range-view and read-view entry points keep their original ABI and routing.

## Caller witnesses

Oldest visible root is from p16; it is not necessarily the scheduler root. Inputs are observed stride/mode/flags plus static selector/source disassembly (`0x` omitted for addresses). Publication is an immediate stock instruction or cache, not a claim about a GPU consumer. Common retirement is `0330C590` or `00C95770` → `002F2630` → `002F272C`; a site-specific caller is indicated when confirmed.

| Site | Oldest visible root | Inputs at shared factory | First publication / follow-up |
|---|---|---|---|
| `011C2FC3` | `011C26F0`; loader ancestry `011CBC38` static | variable × 28, mode 0, flags `8`, kind `2D`, source record | `011C2FD3` nested record `+8` |
| `014C6028` | `014C4B50` | variable × 4, mode 0, flags `108`, raw `27`, source record | `014C6043` owner `+1E0` |
| `014C97A0` | `014C96C0`; earlier static edge `014C8966` | variable × 16, mode 1, flags `8`, kind `2D`, borrowed `source[2]` | `014C97A9` record `+0`; key drives optional LUT scan |
| `014C98E0` | `014C96C0` | 256 × 8, mode 0, flags `8`, `FF/0A`, copied packed half-floats after matched LUT key | `014C98E9` record `+8`; `014C98ED` null gate; `014C97EA` record `+10` caches `obj+28` or null |
| `014CC721` | `064D2A90` → `014CC350` | variable × 32, mode 1, flags `8`, kind `2D`; initializer record, optional prior root | `014CC72E` indexed slot `+20`; temporary freed at `014CC73B` |
| `029A01C6` | `029A0090` | 256 × 4, mode 0, flags `8`, raw `27`, 1024-byte seed | `029A0205` → `0CD2A588` |
| `02BC008A` | `02BBFDA0` | variable × 60, mode 0, flags `108`, kind `2D`, source record | `02BC009A` → `0C37AD70` |
| `02BC0C3A` | `02BC0B20` | variable × 48, mode 0, flags `108`, kind `2D`, source record | `02BC0C4A` → `0C37AD78` |
| `03305304` | `03305250` | `12C000` × 4, mode 1, flags `108`, raw `27`, no initializer | `0B9AD9E0`; old object at `03305317` |
| `03305734` | `067166F0` → `063D7E50` → `03305680` | `6A4` × 4, mode 1, flags `108`, raw `27`, no initializer | `0B9AD758`; old object at `03305747` |
| `03305EE4` | `03305E30` | `9E200` × 4, mode 1, flags `108`, raw `27`, no initializer | `0D796510`; old object at `03305EF7` |
| `03307868` | `067166F0` → `063D7E50` → `033077C0` | `6A4` × 4, mode 1, flags `108`, raw `27`, no initializer | `0B9ADC60`; old object at `0330787B` |
| `033126E8` | `064D2A90` → `033126C0` | 256 × 36, mode 1, flags `108`, kind `2D`, no initializer | `0BF0FEE8`; base CRenderer native DMA and drain, `064DB8C8` → `00C95770` |
| `0394EDEC` | `08C01D50` → `03C5E790` → `0394FAC0` → `0394ED70` | variable × 60, mode 0, flags `8`, kind `2D`, replaces previous root | `0CD2A4F8` |
| `0394FC19` | `0449A460` → `03C5E790` → `0394FAC0` | variable × 72, mode 0, flags `8`, selector from R12, previous root | `0CD2A4E8` |
| `0394FC6F` | same | variable × 92, mode 0, flags `8`, selector from R12, previous root | `0CD2A4F0`; source temp free at `0394FC92` |
| `03950ACB` | `067166F0` → `03115840` → `03115520` → `039509A0` | variable × 64, mode 0, flags `108`, kind `2D`, source record | `0C62BA48` |
| `03951228` | `03950C70` | variable × 384, mode 0, flags `8`, kind `2D`, source record | `0CDA4008` |
| `0395142E` | `03951360` | variable × 284, mode 0, flags `8`, kind `2D`, source record | `0CDA4010`; following independent null test at `0395143E` |
| `039514E9` | `03951360` | variable × 40, mode 0, flags `8`, kind `2D`, source record | `0CDA4018`; following independent null test at `039514F9` |
| `039515C4` | `03951360` | variable × 16, mode 0, flags `8`, kind `2D`, source record | `0CDA4020` |
| `039545AE` | `039518C0` | variable × 324, mode 0, flags `8`, kind `2D`, source record | `0C37C5F0` |
| `03C58288` | `0449A460` → `03C5E790` → `03C581A0` | variable × 272, mode 1, flags `8`, kind `2D`, source record | `0D42B148`; separate continuation `03C582D0` |

## Consumers and locks

- `live_descriptor(image, aux)` resolves the descriptor and generation; bind/submit code must retain/release it via `with_owner` through the actual queue receipt. `refresh` is valid only after the actual CPU writer, with no in-flight read. `startup_reader_chokes` can identify this registry, but a reader classified as guarded is not a native draw or dispatch.
- `0BF0FEE8`: the installed CRenderer consumer lowers the relevant transfer and drains its lease before the stock destructor. For the other create/rebuild paths, publication is verified above, but first native GPU write, bind and last-use receipt are not all established. Start with the four unseeded raw publications and the LUT's `record+0x10` readers; retain stock gates and lower first writes/binds before claiming real GPU use.
- Existing lock order stays renderer pool/device → `OWNER` on bind. The source record is read before either lock; no Rust owner lock is held across title callbacks. Reader lookup takes `OWNER` only; no device lock may be acquired in a `with_owner` callback. Retirement briefly probes `OWNER` alone, releases it, and reacquires in pool → owner order only for a materialized texel view; stock frees the shell after the shared cut. Retire refuses active leases. Device-idle teardown takes pool → owner and destroys texel views before roots. No new registry lock or change to shell disposal order.
