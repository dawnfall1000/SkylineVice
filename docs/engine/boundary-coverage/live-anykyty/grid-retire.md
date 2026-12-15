# Default typed-grid retirement

The PS5 destructor at 002F0BE0 has 25 direct boundary callers. Its entry
observer drops the matching native lease and replays the destructor.
New native roots clear ownership bit 2. A record's identity alone cannot
prove that a later allocation belongs to the lease.

The original vtable write at 002F0C07 precedes the storage gate. Null
storage or clear ownership continues at 002F0C4E. Otherwise 002F0C1C
receives the record in RBX and the allocation in RSI. The unsigned
pool check can reach 002F0DD1, which manipulates a command segment and
its owner's release list. Outside that pool, bit 1 selects the allocator
whose virtual free occurs at 002F0C4B.

The [installer](../../../../tools/title-startup/installers/prim/attach_ps5_prim_texfamily.py)
routes the owned arm through selector 13 of the existing storage bridge.
The [decision](../../../../crates/sv-prim/src/startup_lifetime.rs)
refuses pool access and a missing bucket allocator. A valid bucket
replays the relocated instructions and original virtual free. No new
return replaces registration retirement at 002F2630 or the subsequent
CPU destructor. An unavailable pool implementation remains a refusal.

City88 staged PE SHA-256
`276761eb6ac83eec645df480f2be9cc7dc5a83185c7ec341d1cecffe30e787c9`.
The census requires three installed jumps into backed .svtext at
002F0BE0, 002F0C1C and 002F2630, the original ownership gate, and
the untouched rejoin. City87 had the observer and retirement alone.
This proves isolation of the console arm. A successful GPU retirement
still requires observing the actual allocation through its last use.
