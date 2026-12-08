# PS5 app settings listeners at renderer startup

The normal renderer-worker B8 call used the genuine app receiver `0x10040A8010`, native primary dimensions 3840×2160 and EDX=0 at ELF `0x06F78188`. The settings updater copied the new settings before calling the notification list at `0x03F73CF2`. The earlier EDX=1 call saw an empty list. The later B8 call saw four registrations and hit the staged empty-list guard before any listener executed. Separate captures recorded all four nodes and the inputs that determine their effects. [Normal B8 run](../../target/ps5-native-app-settings-mode.log) · [Four-node snapshot](../../target/ps5-app-listeners-four.log) · [Listener input snapshot](../../target/ps5-app-listener-values.log)

## Live identities and list layout

The settings notification receives RDI=`app+0x22B8`, RSI=the updater's saved old settings and RDX=`app+0x808` after the original copy at `0x03F73CE0`. The B8 return held at `[RBP+8]` is ELF `0x06F7818D`. The earlier caller uses `0x03F72D3C`.

| Slot in app list | Value at B8 | Role |
|---|---|---|
| `+0x00` | `0x0B392318` | Head node |
| `+0x08` | `0x0B3A9020` | Tail node |
| `+0x10` | `4` | Registered-node count, qword |
| `+0x18` | `0` | Active traversal cursor chain, cold at entry |

The live pointers contain gaps because the nodes are embedded in their owners. The difference between head and tail gives neither a count nor a capacity. The genuine app vtable `0x0A3D8378` slot `+0xE0` resolves to registration entry `0x02BAE2D0`. ELF relative relocation at file offset `0x0B8A84F8` targets `0x0A3D8458` with that addend. The pinned PE stores `0x02FAE2D0` at the same slot after address translation. Registration claims node `+0x28` with a locked compare/exchange, appends through the previous tail's `+0x18`, sets the new node's previous link at `+0x20`, updates the tail and increments the count. It separately invokes the registration-time callback with the same current app settings as both old and new. The first three registration calls occur at `0x02BAE639/68D/6E1`, the fourth at `0x02BAF25C`.

| Order | Node process VA | Raw receiver process VA | Raw callable process VA | Callable ELF VA | Next node process VA |
|---|---|---|---|---|---|
| 1 | `0x0B392318` | `0x0B3922A0` | `0x02FAE030` | `0x02BAE030` | `0x0B3923C0` |
| 2 | `0x0B3923C0` | `0x0B392348` | `0x02FAE030` | `0x02BAE030` | `0x0B392468` |
| 3 | `0x0B392468` | `0x0B3923F0` | `0x02FAE030` | `0x02BAE030` | `0x0B3A9020` |
| 4 | `0x0B3A9020` | `0x0B308880` | `0x02FADDE0` | `0x02BADDE0` | null |

All four records have nonnull receivers, callable low bit clear and signed adjustment qword `+0x10` equal to zero. Dispatch is direct in all four cases. For the live image the process VAs in the table equal ELF VAs plus `0x400000`. The first three ELF owner addresses are `0x0AF922A0/2348/23F0` with each embedded node at receiver `+0x78`. The fourth ELF owner is `0x0AF08880` with its node at `+0xA07A0`.

### Notification traversal

`0x02BADF30` takes the initial node from `[list]`, installs a stack traversal cursor in `[list+0x18]` and walks `[node+0x18]` until the cursor reaches its null sentinel. The hot traversal never reads the tail or count. The cursor carries the previous cursor, current node, list, termination and advance state. The body reloads the cursor and conditionally advances after a callback, allowing for cursor changes during dispatch. It restores the prior cursor at `0x02BADFC8` and verifies its stack cookie before returning. Preserve the stock traversal, including its cursor and cleanup behavior.

For a nonnull receiver it adds the node's `+0x10` adjustment, reads the encoded callable at `+8`, and calls at `0x02BADFA1`. Low bit one means it resolves the target from `[vptr + encoded - 1]` at `0x02BAE003`. A null receiver uses the function pointer at `+8` directly, with old and new in RDI/RSI at `0x02BADFF0`. The captured four nodes never take either alternate ABI. Registration uses the same member encoding, but that is a distinct call site.

## Effects and admission

For the captured B8 call both old and new settings have dwords `[2,2,2,1,0]` at offsets `+0x3D8,+0x3DC,+0x3E0,+0x3E4,+0x3E8`, and `[1,0,0,10,0x01010101,1]` at `+0x2C0..+0x2D4`. The fourth receiver byte `+8` was 0. These inputs establish the following normal path from the retail bytes.

- Calls 1–3 compare old and new dwords at `+0x3E4` at `0x02BAE04B..57`. With equality they return through `0x02BAE06C` after the cookie check. On a change they use the receiver's two references at `+0x68` then `+0x60` and the real owner at `0x0E76F540` in calls to `0x02203170`. That helper requires owner byte `+0x82AF0` equal to 1 before it applies on the owner thread through `0x02203F00` or enters its synchronized enqueue path. Guard the change branch pending verification of its live owner and downstream consumer.
- Call 4 compares the receiver's byte `+8` with 1 and returns at `0x02BADDE6` on mismatch. In its enabled path the old/new `+0x3E8` change has priority and can request a keyed lookup through `0x0847D7F0` with a resulting signal at `0x0E6B68C0`. If that setting is equal, a changed nonzero `+0x2C0` that differs from receiver `+0x85D4C` updates that field and writes `0x0101` at `+0x85D84`. An equal `+0x2C0` with changed `+0x2D4` writes `0x0001` there. The enabled common path publishes settings `+0x3D8/+0x3E0/+0x3DC/+0x3E4` to `0x0E6B68C4/C8/CC` and `0x0ABA42FC`. It also sets bits 6–9 at `0x0E76B370` according to each value's equality to 2. It calls `0x03CE7870/7E30/7D50` in order, which perform keyed owner/resource reference acquisition and replacement. Replacement can release old refs and call a virtual destructor. Equality of settings alone leaves these effects active if receiver byte `+8` equals 1. Guard that enabled branch until its ownership and dependent work are covered.

For B8 admission, verify the live app receiver, the genuine call frame and the complete direct node chain above, including the tail, exact count, zero captured cursor, zero adjustments and null final link. Before dispatch require old/new `+0x3E4` equality and fourth receiver byte `+8 != 1`. Preserve the original early-caller route. Tail-transfer with all three original arguments to `0x02BADF30` so it performs all four real calls, then returns to `0x03F73CF7`. The stock third-argument-zero branch would continue at `0x03F73D5C`. The live PE patches the mode-validation continuation thereabouts, so confirm the actual destination with the current integration's byte guard. Unrecognized nodes or inputs need a separate bounded admission path. The captures supporting this cut end before the four callbacks execute.

## Original and live PE guards

Retail ELF SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. Live `target/ps5-boot-native-app-settings-mode/retail.exe` SHA-256 `b15726b59ac5cb7f82471cca2acc1df387a3cdd646a501d9b0ba4e59da4be319`. ELF text file offsets use VA plus `0x4000`, PE uses RVA VA plus `0x10000` with offsets resolved by section. The process module was based at `0x003F0000`.

| ELF VA | Original bytes | Live PE |
|---|---|---|
| `03F73CF2` | `e8 39 a2 c3 fe` | `e8 c1 10 c5 fd`, calls staged cave at `01BC4DB8` |
| `03F73CF7` | `45 84 f6 74 60` | `e9 74 37 5d 02` |
| `02BADF30` | `55 48 89 e5 41 57 41 56` | Match |
| `02BADFA1` | `ff d1` | Match |
| `02BADFF0` | `ff 50 08` | Match |
| `02BAE003` | `48 8b 4c 08 ff` | Match |
| `02BAE04B` | `8b 86 e4 03 00 00 3b 82 e4 03 00 00 75 1b` | Match |
| `02BADDE0` | `80 7f 08 01 74 01 c3` | Match |
| `02BAE639 / 02BAF25C` | `ff 90 e0 00 00 00` | Match |
| `01BC4DE8` | Interior bytes `0d 03` in retail `01BC4DE6` | `cd 41`, staged refusal |

The live cave passes the verified early caller directly to the stock walker. For the B8 caller it compares the head against zero at `0x01BC4DD6` and branches to `0x01BC4DE8` when occupied. The cursor check would run only after the head check passes. The four live nodes explain the observed `int 41h` at process VA `0x01FC4DE8`.

## Integrated rejoin

The later listener-enabled PE has SHA-256 `fe2d60e020854b39f445af292ca7755d677610f49272afdb79d509504accef08`. Its call at `0x03F73CF2` is `e8 61 c9 9d ff` to the new scoped guard at `0x03950658`. The admitted B8 branch restores RDI, RSI and RDX and tail-jumps at `0x03950696` to the unchanged stock walker. The return still reaches `0x03F73CF7`, whose `e9 74 37 5d 02` jumps to the mode continuation at `0x06547470`. A normal replay of that PE passed the four-node guard, retained title mode `[0,0]`, returned from B8 at `0x06F64C50`, and stopped at the independent pre-frame guard `0x0318C899`. Its log confirms rejoin through the verified stock traversal path and records no per-callback breakpoints. [Listener-enabled replay](../../target/ps5-native-app-settings-listeners.log)
