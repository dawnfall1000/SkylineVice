# Main heap slab allocator (retail 1.0 ELF addresses)

Read from the pseudo-C dump on 2026-12-09 while chasing the heap assertion `003A4E36`
(`RetailTlsAllocatorFree`: no allocator claims the pointer). Static reading unless marked observed.

## Objects

- Main heap object `0E0EFB40`, vtable `0A3D90C8`: allocate `0078B340`, free `00121560`, owns `00892C00`.
- Size classes are 192-byte records inside the heap object (`class = heap + 192 * index`).
- Small blocks live in 16 KiB slab pages. A page is a slab page when its bit is set in the page bitmap
  (`heap[595]`, bit `(p - heap[594]) >> 14`).

## Slab page header (first 0x28 bytes of the page)

| Offset | Content |
| --- | --- |
| +0x00 | u64: low 32 = offset of the first free block, bits 32..47 = free count, top 16 = change counter |
| +0x08 / +0x10 | list links (class partial list, or retire list through +0x08) |
| +0x18 | owning size class |
| +0x20 | u16 block size; +0x22 flag "on the full list" |

A free block stores the offset of the next free block in its first 4 bytes.

## Size class record

| Offset | Content |
| --- | --- |
| +0x00 | u64: low byte = bitmask of free hazard slots (8), upper bits = waiter count |
| +0x08 | semaphore handle + 1 (`sceKernelWaitSema` / `SignalSema` when all 8 slots are taken) |
| +0x10..+0x48 | 8 hazard slots: the page a thread is currently popping from |
| +0x50 | recursive spinlock (`00001050` lock, `00001000` unlock) |
| +0x68..+0x88 | partial and full page lists |
| +0x90 | current page |
| +0x98 | retire list (fully free pages waiting until no hazard slot names them) |
| +0xA0 | parent allocator (pages come from and return to it, 16368 bytes aligned 0x4000) |
| +0xA8 | bitmap owner |
| +0xB0 / +0xB2 | u16 blocks per page / block size |

## Paths

- **Allocate** `0004FA10(heap, class)`: take a hazard slot (CAS on the mask, wait on the semaphore when
  none is free), publish the current page in the slot, re-check it is still current, pop a block with a
  CAS on the page header. Without a usable page: under the class lock walk the partial list or get a new
  page from the parent, set its bitmap bit and build its free chain.
- **Free** `00121560(heap, p)`: if the page bit is set, push the block with a CAS on the page header;
  when the free count reaches blocks-per-page the page goes to `00121380`. Otherwise the big-block path
  (16-byte header before the block, `int 41h` on a bad header).
- **Retire** `00121380(class, page)`: under the class lock unlink the page, clear `current` if it is this
  page, push it on the retire list, then release every retired page no hazard slot names: clear the
  bitmap bit and return the page to the parent.
- **Lock** `00001050`: recursive spinlock keyed by the caller's thread identity, cached per thread at
  `fs:-0x10` (flag at `fs:-0x08`, value from `scePthreadSelf`). Two threads with the same cached identity
  would both enter.

## What the failing boots showed (observed, svtrace probes)

- The grow at `021A18DE` asks the main heap (it is the thread's current allocator in every sample) for
  128 bytes and gets a pointer inside a 16 KiB page that is not a slab page: the page holds archive
  directory records and a live mounted-archive device (vtable `0A3DCA50`). The same pointer was returned
  twice without a free in between; once an odd, unaligned pointer came back.
- The later free of that pointer is refused by every allocator: the assertion.
- It happens as early as intro-movie frame 6, and at this site in roughly one boot in three.
- Valid frees of mounted-archive devices sit in proper slab pages.

## Open

The allocator is consistent by itself: a page cannot be popped from after it is retired unless one of
its inputs is wrong. Candidates, none proven:

1. A block in a slab page freed twice (count reaches blocks-per-page while a block is still in use, the
   page is retired and its memory reused). Native owners that call the title's free on objects stock
   also frees are the first place to look.
2. A foreign write over a slab page header or a free block's link (a file read that completes into
   memory the title already released, or one larger than its destination).
3. The parent allocator handing out a 16 KiB page that is still in use (slab memory provider at
   `0847EC30`, replaced natively).
4. Two threads sharing a cached thread identity, which defeats the class lock.
