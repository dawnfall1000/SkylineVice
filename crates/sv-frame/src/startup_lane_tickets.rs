//! Native logical receipts for the 0158DA20 aggregate engine boundary.
//! No PM4 or guest ring structures are manufactured. The engine entry stays
//! closed unless its caller owns the typed recording AND aggregate group path.

use crate::startup_cmd_recorders::BinarySync;
use crate::startup_frame_completion::{
    join, frame_completion_wait, split, with_ledger,
};
use crate::startup_sync_owner::WAIT_SLICE;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::cell::Cell;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

static LABELS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ReaderDeferredSkylineviceReaderDeferredRangesImageOperand1") + 0x10000);
static STOCK_RING: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("LaneTicketsStockRing") + 0x10000);
static LAST_STAMP: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("LaneTicketsLastStamp") + 0x10000);
const MASK: u64 = (1 << 56) - 1;
const HALF: u64 = 1 << 55;
const CAPACITY: usize = 64;

pub fn logical_lane(lane: usize) -> bool {
    (8..=12).contains(&lane)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Receipt {
    Pending,
    Submitted(u64),
    Failed,
}

#[derive(Default)]
struct Lane {
    // Absolute generations prevent slot aliasing at both modulo 64 and 56-bit wrap.
    next: u64,
    live: VecDeque<Receipt>,
}

impl Lane {
    fn first(&self) -> u64 {
        self.next - self.live.len() as u64
    }

    fn resolve(&self, ticket: u64) -> Result<u64> {
        // Stock ring ctor 08519B21..08519DE7: retired cursor +200 = ~0, issue
        // cursor +208 = 0, all 64 slots 0xFF00..00 (unsubmitted sentinel).
        // 0158DA5D..76 hands out the pre-increment cursor, so the first ticket
        // is serial 0, equal to the initial E3BED00 cell join(lane, 0)
        // (0851A0E9/0851A0F9). Readers see it unretired: sub_70 000000FD ->
        // 0000013D returns 0; sub_255CC0 00255D67 -> 00255DA8 blocks on the
        // event flag until it is submitted and complete.
        let Some(last) = self.next.checked_sub(1) else {
            ensure!(ticket & MASK == 0, "unknown logical ticket {ticket:#x} before first issue");
            return Ok(0);
        };
        let age = last.wrapping_sub(ticket) & MASK;
        ensure!(age < HALF, "future or ambiguous logical ticket {ticket:#x}");
        last.checked_sub(age)
            .context("unknown logical ticket before bootstrap")
    }

    fn pending_in_issue_order(&self, serial: u64) -> Result<usize> {
        let i = serial
            .checked_sub(self.first())
            .and_then(|i| usize::try_from(i).ok())
            .context("aggregate issue serial already retired")?;
        let previous = self.live.get(i).context("unknown aggregate issue serial")?;
        ensure!(*previous == Receipt::Pending, "ticket is not pending");
        // Queuing the handler may precede actual issue. Never let a younger
        // ticket publish (*LAST_STAMP) while an older one in this lane is pending
        // or failed: the older issue could regress the guest's latest stamp
        // and the ordered retirement cursor would hide the younger work.
        ensure!(
            self.live.iter().take(i).all(|r| matches!(r, Receipt::Submitted(_))),
            "aggregate issue out of order or prior receipt failed"
        );
        Ok(i)
    }
}

struct TicketBook {
    image: usize,
    lanes: Mutex<[Lane; 5]>,
    changed: Condvar,
}

static BOOK: Mutex<Option<Arc<TicketBook>>> = Mutex::new(None);

fn book(image: usize, create: bool) -> Result<Arc<TicketBook>> {
    let mut slot = BOOK.lock().unwrap_or_else(|e| e.into_inner());
    if create && slot.is_none() {
        *slot = Some(Arc::new(TicketBook {
            image,
            lanes: Mutex::default(),
            changed: Condvar::new(),
        }));
    }
    let book = slot.as_ref().context("native aggregate path not armed")?;
    ensure!(book.image == image, "logical ticket image mismatch");
    Ok(book.clone())
}

// Quiesce engine entry admission, all ticket readers and the submission queue
// before clearing. A future device generation starts with its own cold guest cells.
pub fn reset_quiescent() -> Result<()> {
    let mut slot = BOOK.lock().unwrap_or_else(|e| e.into_inner());
    ensure!(
        slot.as_ref().is_none_or(|b| Arc::strong_count(b) == 1),
        "live aggregate owners"
    );
    *slot = None;
    Ok(())
}

impl TicketBook {
    fn advance(&self, lane: usize, target: u64, block: bool) -> Result<Option<u64>> {
        let index = lane - 8;
        loop {
            let (first, stamp) = {
                let mut lanes = self.lanes.lock().unwrap_or_else(|e| e.into_inner());
                let started = Instant::now();
                let mut logged = 0u64;
                loop {
                    let l = &lanes[index];
                    let first = l.first();
                    if target < first {
                        // Aggregate sub_255CC0 returns the untagged retired cursor,
                        // not physical label minus stamp.
                        return Ok(Some((first - 1) & MASK));
                    }
                    // Empty FIFO with target == next: only the pre-issue initial
                    // cell (Lane::resolve); stock sentinel slot, not retired.
                    let front = match l.live.front() {
                        Some(front) => *front,
                        None if target == l.next => Receipt::Pending,
                        None => bail!("missing logical mapping"),
                    };
                    match front {
                        Receipt::Submitted(stamp) => break (first, stamp),
                        Receipt::Failed => {
                            bail!("aggregate ticket {}:{} failed", lane, first & MASK)
                        }
                        Receipt::Pending if !block => return Ok(None),
                        Receipt::Pending => {
                            // Stock waits on the event flag (00255DA8 / 0158DB86)
                            // with no E0E75CC bracket: the engine watchdog stays
                            // armed while the issuing CPU thread is late, so no
                            // PauseGuard here. Slice only to leave a diagnostic.
                            lanes = self
                                .changed
                                .wait_timeout(lanes, WAIT_SLICE)
                                .unwrap_or_else(|e| e.into_inner())
                                .0;
                            let secs = started.elapsed().as_secs();
                            if secs >= 2 && secs / 5 >= logged {
                                logged = secs / 5 + 1;
                                eprintln!(
                                    "SkylineVice aggregate wait on unsubmitted {}:{:#x} for {secs}s",
                                    lane,
                                    first & MASK
                                );
                            }
                        }
                    }
                }
            };
            // Do not hold the ticket mutex across the physical ledger or GPU wait.
            if block {
                let mut ignored = 0;
                let status = unsafe {
                    frame_completion_wait(self.image as *const u8, stamp, &mut ignored)
                };
                ensure!(status == 1, "physical wait rejected stamp {stamp:#x}");
            } else if !with_ledger(|ledger| ledger.is_complete(stamp))?
                .context("unknown physical submit stamp")?
            {
                return Ok(None);
            }
            let mut lanes = self.lanes.lock().unwrap_or_else(|e| e.into_inner());
            let l = &mut lanes[index];
            if l.first() == first {
                l.live.pop_front();
            }
        }
    }

    fn reserve(self: Arc<Self>, lane: usize) -> Result<PendingTicket> {
        loop {
            let first = {
                let mut lanes = self.lanes.lock().unwrap_or_else(|e| e.into_inner());
                let l = &mut lanes[lane - 8];
                ensure!(
                    !l.live.contains(&Receipt::Failed),
                    "failed logical lane {lane}"
                );
                if l.live.len() < CAPACITY {
                    let serial = l.next;
                    let next = serial.checked_add(1).context("logical serial exhausted")?;
                    l.live.try_reserve(1)?;
                    l.live.push_back(Receipt::Pending);
                    l.next = next;
                    drop(lanes);
                    return Ok(PendingTicket {
                        book: self,
                        lane,
                        serial,
                    });
                }
                l.first()
            };
            self.advance(lane, first, true)?;
        }
    }
}

pub fn resolve(image: *const u8, stamp: u64, block: bool) -> Result<Option<u64>> {
    let (lane, raw) = split(stamp);
    ensure!(logical_lane(lane), "not an aggregate stamp");
    let book = book(image as usize, false)?;
    let target = book.lanes.lock().unwrap_or_else(|e| e.into_inner())[lane - 8].resolve(raw)?;
    book.advance(lane, target, block)
}

/// Engine `sub_70` (`00000070`, aggregate branch `000000BF`) and `sub_255CC0`
/// (`00255CE2`) answer lanes 8–12 from the aggregate retired cursor (ring
/// lane record `+0x200`, FIFO over 64 physical stamps), never a physical label.
/// Once this book owns a lane, a logical stamp is retired only through
/// `advance`: in order, and only after its own physical receipt completes.
/// `Ok(None)`: not an aggregate lane or no native book; the caller keeps its
/// existing answer. Otherwise `Some(None)` means not retired (non-blocking)
/// and `Some(Some(cursor))` is the stock untagged retired cursor.
pub fn engine_reader(image: *const u8, stamp: u64, block: bool) -> Result<Option<Option<u64>>> {
    if !logical_lane(split(stamp).0) {
        return Ok(None);
    }
    let armed = BOOK
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|b| b.image);
    match armed {
        None => Ok(None),
        Some(owner) => {
            ensure!(owner == image as usize, "logical ticket image mismatch");
            resolve(image, stamp, block).map(Some)
        }
    }
}

pub struct PendingTicket {
    book: Arc<TicketBook>,
    lane: usize,
    serial: u64,
}

impl PendingTicket {
    pub fn logical_stamp(&self) -> u64 {
        join(self.lane, self.serial & MASK)
    }

    /// Run only at the group's actual issue point (immediate or FIFO drain).
    /// Call under the renderer queue lock. `submit` must queue the previously
    /// recorded typed work with the supplied timeline, propagating VkResult.
    /// Keep frame resources and group chains alive through actual completion.
    pub(crate) fn submit<T>(
        self,
        physical_lane: usize,
        sync: BinarySync<'_>,
        submit: impl FnOnce(vk::SubmitInfo<'_>) -> Result<T>,
    ) -> Result<T> {
        ensure!(
            (1..=7).contains(&physical_lane),
            "not an aggregate physical lane"
        );
        ensure!(
            sync.waits.len() == sync.stages.len(),
            "binary wait/stage mismatch"
        );
        let image = self.book.image as *mut u8;
        let physical = unsafe { cell(image, (*LAST_STAMP) + 8 * physical_lane) };
        let logical = unsafe { cell(image, (*LAST_STAMP) + 8 * self.lane) };
        with_ledger(|ledger| {
            let previous = physical.load(Ordering::Acquire);
            ensure!(
                split(previous).0 == physical_lane,
                "physical stamp lane mismatch"
            );
            // No lock path from TicketBook to the ledger. Commit all three
            // publications after acceptance; readers reenter the ledger later.
            let mut lanes = self.book.lanes.lock().unwrap_or_else(|e| e.into_inner());
            let l = &mut lanes[self.lane - 8];
            let i = l.pending_in_issue_order(self.serial)?;
            let (stamp, result) =
                ledger.submit_gpu_after(previous, |stamp| sync.with_timeline(stamp, submit))?;
            physical.store(stamp.stamp, Ordering::Release);
            logical.store(self.logical_stamp(), Ordering::Release);
            l.live[i] = Receipt::Submitted(stamp.stamp);
            self.book.changed.notify_all();
            Ok(result)
        })
    }
}

impl Drop for PendingTicket {
    fn drop(&mut self) {
        let mut lanes = self.book.lanes.lock().unwrap_or_else(|e| e.into_inner());
        let l = &mut lanes[self.lane - 8];
        if let Some(i) = self.serial.checked_sub(l.first()) {
            if let Some(receipt @ Receipt::Pending) = l.live.get_mut(i as usize) {
                *receipt = Receipt::Failed;
                self.book.changed.notify_all();
            }
        }
    }
}

// Guest PE globals are naturally aligned, stable for the device lifetime.
unsafe fn cell<'a>(image: *mut u8, offset: usize) -> &'a AtomicU64 {
    unsafe { AtomicU64::from_ptr(image.add(offset).cast()) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub image: usize,
    pub return_rva: usize,
    pub group: u32,
    pub lane: u32,
    pub record: usize,
    pub destination: usize,
    pub chain_40: usize,
    pub chain_38: usize,
}

pub type Handler = unsafe fn(Entry, PendingTicket) -> Result<()>;
thread_local! {
    static ADMISSION: Cell<Option<(Entry, Handler)>> = const { Cell::new(None) };
}

/// Bind an already-lowered group/command owner to exactly one actual retail
/// call. Handler can enqueue its ticket (still pending) or submit immediately.
///
/// Safety: `call` enters the installed 0158DA20 via the specified retail edge.
/// The handler owns the typed commands, both chains, group opening/closing and
/// record lifetime; stock group drain must never consume the native record.
/// The handler must leave the original CPU continuation safe. Do not enroll a
/// raw console record, route `12DADD0` to a fake close, or bypass earlier gates.
pub unsafe fn with_entry<T>(
    entry: Entry,
    handler: Handler,
    call: impl FnOnce() -> T,
) -> Result<T> {
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            ADMISSION.with(|a| a.set(None));
        }
    }
    ensure!(
        ADMISSION.with(|a| a.get().is_none()),
        "nested aggregate entry"
    );
    ADMISSION.with(|a| a.set(Some((entry, handler))));
    let _clear = Clear;
    let result = call();
    ensure!(
        ADMISSION.with(|a| a.get().is_none()),
        "aggregate entry was not consumed"
    );
    Ok(result)
}

/// `spill` is `_SAVE`'s saved-R11 base, with original rsp at spill+0xd0.
/// 0 replays the original prologue; 1 returns the saved logical RAX; 2 traps.
pub unsafe fn lane_ticket_enter(
    image: *mut u8,
    spill: *mut u64,
) -> u32 {
    let run = || -> Result<u32> {
        ensure!(
            !image.is_null() && !spill.is_null(),
            "missing aggregate entry frame"
        );
        let labels = unsafe { cell(image, (*LABELS)) }.load(Ordering::Acquire);
        let ring = unsafe { cell(image, (*STOCK_RING)) }.load(Ordering::Acquire);
        // Mirror the original guard's legacy replay. No native ownership claim.
        if labels != 0 || ring != 0 {
            return Ok(0);
        }
        let read = |offset: usize| unsafe { spill.add(offset / 8).read() as usize };
        let entry = Entry {
            image: image as usize,
            return_rva: read(0xd0).wrapping_sub(image as usize),
            group: read(0x28) as u32,
            lane: read(0x30) as u32,
            record: read(0x38),
            destination: read(0x18),
            chain_40: read(0x10),
            chain_38: read(0xd8),
        };
        ensure!(read(0x20) == 0, "unexpected stock ring argument");
        ensure!(
            [(sv_core::sym!("LaneTicketsAggregateCaller0") + 0x10000), (sv_core::sym!("LaneTicketsAggregateCaller1") + 0x10000), (sv_core::sym!("LaneTicketsAggregateCaller2") + 0x10000), (sv_core::sym!("LaneTicketsAggregateCaller3") + 0x10000)].contains(&entry.return_rva),
            "unknown aggregate caller"
        );
        let lane = entry.lane as usize;
        ensure!(
            logical_lane(lane) && entry.record != 0,
            "bad aggregate lane/record"
        );
        ensure!(
            entry.destination == entry.image + (*LAST_STAMP) + 8 * lane,
            "wrong aggregate receipt cell"
        );
        let handler = ADMISSION
            .with(|a| match a.get() {
                Some((expected, handler)) if expected == entry => {
                    a.set(None);
                    Some(handler)
                }
                _ => None,
            })
            .context("uncovered typed recorder or aggregate group owner")?;
        let book = book(entry.image, true)?;
        let ticket = book.clone().reserve(lane)?;
        let serial = ticket.serial;
        let logical = ticket.logical_stamp();
        unsafe { handler(entry, ticket)? };
        // Catch a handler that discarded the reservation while reporting success.
        let lanes = book.lanes.lock().unwrap_or_else(|e| e.into_inner());
        let l = &lanes[lane - 8];
        if let Some(i) = serial.checked_sub(l.first()) {
            ensure!(
                l.live
                    .get(i as usize)
                    .is_some_and(|r| *r != Receipt::Failed),
                "handler discarded the ticket"
            );
        }
        unsafe { spill.add(0x40 / 8).write(logical) };
        Ok(1)
    };
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(Ok(status)) => status,
        Ok(Err(err)) => {
            eprintln!("SkylineVice aggregate entry refused: {err:#}");
            2
        }
        Err(_) => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_frame_completion::{
        install_completion_timelines, frame_completion_query,
    };
    use std::{sync::mpsc, time::Duration};

    #[test]
    fn aggregate_issue_never_overtakes_pending_or_failed_ticket() -> Result<()> {
        let mut lane = Lane {
            next: 66,
            live: VecDeque::from([Receipt::Pending, Receipt::Pending]),
        };
        assert!(lane.pending_in_issue_order(63).is_err());
        assert!(lane.pending_in_issue_order(66).is_err());
        assert_eq!(lane.pending_in_issue_order(64)?, 0);
        assert!(lane.pending_in_issue_order(65).is_err());
        lane.live[0] = Receipt::Failed;
        assert!(lane.pending_in_issue_order(65).is_err());
        lane.live[0] = Receipt::Submitted(join(7, 9));
        assert!(lane.pending_in_issue_order(64).is_err());
        assert_eq!(lane.pending_in_issue_order(65)?, 1);
        lane.live.pop_front();
        assert_eq!(lane.pending_in_issue_order(65)?, 0);
        Ok(())
    }

    #[test]
    fn full_ring_blocks_reuse_and_serials_wrap() -> Result<()> {
        let mut lane = Lane {
            next: MASK + 2,
            ..Lane::default()
        };
        assert_eq!(lane.resolve(0)?, MASK + 1);
        assert_eq!(lane.resolve(MASK)?, MASK);
        assert!(lane.resolve(1).is_err());
        lane.next = 0;
        // The stock initial cell names ticket zero before issue; naming it is
        // not completion (aggregate_initial_cell_waits_for_first_ticket).
        assert_eq!(lane.resolve(0)?, 0);
        assert!(lane.resolve(1).is_err());
        let book = Arc::new(TicketBook {
            image: 0,
            lanes: Mutex::default(),
            changed: Condvar::new(),
        });
        let pending: Vec<_> = (0..CAPACITY)
            .map(|_| book.clone().reserve(8))
            .collect::<Result<_>>()?;
        let (tx, rx) = mpsc::channel();
        let other = book.clone();
        let worker = std::thread::spawn(move || {
            tx.send(other.reserve(8)).unwrap();
        });
        assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
        // Standalone ring fixture: inject an observed retirement to unblock reuse.
        book.lanes.lock().unwrap()[0].live.pop_front();
        book.changed.notify_all();
        let next = rx.recv_timeout(Duration::from_secs(5))??;
        assert_eq!(next.logical_stamp(), join(8, 64));
        worker.join().unwrap();
        drop(pending);
        Ok(())
    }

    thread_local! { static QUEUED: Cell<Option<PendingTicket>> = const { Cell::new(None) }; }

    unsafe fn queue(entry: Entry, ticket: PendingTicket) -> Result<()> {
        assert_eq!((entry.chain_40, entry.chain_38), (0x1234, 0x5678));
        QUEUED.with(|q| assert!(q.replace(Some(ticket)).is_none()));
        Ok(())
    }

    unsafe fn enter(image: *mut u8, lane: usize, group: u32) -> Result<PendingTicket> {
        let mut spill = [0u64; 28];
        let entry = Entry {
            image: image as usize,
            return_rva: (sv_core::sym!("LaneTicketsAggregateCaller0") + 0x10000),
            group,
            lane: lane as u32,
            record: 0xabcdef,
            destination: image as usize + (*LAST_STAMP) + lane * 8,
            chain_40: 0x1234,
            chain_38: 0x5678,
        };
        spill[0xd0 / 8] = (entry.image + entry.return_rva) as u64;
        spill[0xd8 / 8] = entry.chain_38 as u64;
        spill[0x38 / 8] = entry.record as u64;
        spill[0x30 / 8] = entry.lane as u64;
        spill[0x28 / 8] = entry.group as u64;
        spill[0x18 / 8] = entry.destination as u64;
        spill[0x10 / 8] = entry.chain_40 as u64;
        let guard = |spill: &mut [u64; 28]| unsafe {
            lane_ticket_enter(image, spill.as_mut_ptr())
        };
        assert_eq!(guard(&mut spill), 2);
        assert!(
            unsafe {
                with_entry(entry, queue, || {
                    spill[0xd8 / 8] ^= 1;
                    guard(&mut spill)
                })
            }
            .is_err()
        );
        spill[0xd8 / 8] ^= 1;
        assert_eq!(
            unsafe { with_entry(entry, queue, || guard(&mut spill)) }?,
            1
        );
        let ticket = QUEUED.with(Cell::take).context("no queued ticket")?;
        assert_eq!(spill[0x40 / 8], ticket.logical_stamp());
        Ok(ticket)
    }

    /// r56-a4. Child ACB lanes come only from the 0x1F bitmap (init 08504FB7,
    /// claim 03B2A28F..03B2A2C3: lowest free bit k -> lane 8+k, exhausted -> 7,
    /// release 08536ABD/08536BAD); 0131701E (return 01317023) issues them.
    /// Retail sub_70 (00000070, lanes 8–12 at 000000BF) and sub_255CC0
    /// (00255CE2) answer those stamps from the aggregate retired cursor, never
    /// a physical label. GPU-free: no ticket is submitted here.
    #[test]
    fn command_span_keeps_fifo_until_child_retires() -> Result<()> {
        reset_quiescent()?;
        let mut cells = vec![0u64; ((*LABELS) + 8) / 8];
        let image = cells.as_mut_ptr().cast::<u8>();
        for i in 0..13 {
            unsafe { cell(image, (*LAST_STAMP) + i * 8) }.store(join(i, 0), Ordering::Release);
        }
        let child = |lane: usize, group: u32, cell_lane: usize| {
            let entry = Entry {
                image: image as usize,
                return_rva: (sv_core::sym!("LaneTicketsAggregateCaller2") + 0x10000),
                group,
                lane: lane as u32,
                record: 0xc41d_0000,
                destination: image as usize + (*LAST_STAMP) + 8 * cell_lane,
                chain_40: 0x1234,
                chain_38: 0x5678,
            };
            let mut spill = [0u64; 28];
            spill[0xd0 / 8] = (entry.image + entry.return_rva) as u64;
            spill[0xd8 / 8] = entry.chain_38 as u64;
            spill[0x38 / 8] = entry.record as u64;
            spill[0x30 / 8] = entry.lane as u64;
            spill[0x28 / 8] = entry.group as u64;
            spill[0x18 / 8] = entry.destination as u64;
            spill[0x10 / 8] = entry.chain_40 as u64;
            (entry, spill)
        };
        // Wrong lane: bitmap exhaustion, an unassignable lane, and a record
        // whose receipt cell belongs to another child.
        for (lane, cell_lane) in [(7, 7), (13, 13), (9, 10)] {
            let (entry, mut spill) = child(lane, 0, cell_lane);
            let mut status = 0;
            let admitted = unsafe {
                with_entry(entry, queue, || {
                    status = lane_ticket_enter(image, spill.as_mut_ptr());
                })
            };
            assert_eq!(status, 2, "child lane {lane} with cell {cell_lane} admitted");
            assert!(admitted.is_err());
            assert!(QUEUED.with(Cell::take).is_none());
        }
        let issue = |group: u32| -> Result<PendingTicket> {
            let (entry, mut spill) = child(9, group, 9);
            let status =
                unsafe { with_entry(entry, queue, || lane_ticket_enter(image, spill.as_mut_ptr())) }?;
            assert_eq!(status, 1);
            let ticket = QUEUED.with(Cell::take).context("no queued child ticket")?;
            assert_eq!(spill[0x40 / 8], ticket.logical_stamp());
            Ok(ticket)
        };
        let first = issue(0)?;
        let second = issue(1)?;
        assert_eq!(
            (first.logical_stamp(), second.logical_stamp()),
            (join(9, 0), join(9, 1))
        );
        // Unfinished child: the engine's own completion readers must not
        // retire either receipt (012DADD0 storage / successor reuse keys on it).
        for ticket in [&first, &second] {
            let stamp = ticket.logical_stamp();
            let mut out = 0xffff;
            assert_eq!(unsafe { frame_completion_query(image, stamp, &mut out) }, 1);
            assert_eq!(out, 0, "child receipt {stamp:#x} retired before submission");
        }
        assert_eq!(resolve(image, first.logical_stamp(), false)?, None);
        // No receipt ahead of its predecessor: the younger record never reaches
        // the queue or either publication cell.
        assert!(
            second
                .submit(1, BinarySync::default(), |_| -> Result<()> {
                    panic!("younger child receipt reached the queue")
                })
                .is_err()
        );
        assert_eq!(
            unsafe { cell(image, (*LAST_STAMP) + 9 * 8) }.load(Ordering::Acquire),
            join(9, 0)
        );
        assert_eq!(
            unsafe { cell(image, (*LAST_STAMP) + 8) }.load(Ordering::Acquire),
            join(1, 0)
        );
        let mut out = 0xffff;
        assert_eq!(
            unsafe { frame_completion_query(image, first.logical_stamp(), &mut out) },
            1
        );
        assert_eq!(out, 0, "predecessor retired by a refused younger issue");
        // A failed younger record poisons the lane rather than being reused.
        let (entry, mut spill) = child(9, 2, 9);
        assert_eq!(
            unsafe { with_entry(entry, queue, || lane_ticket_enter(image, spill.as_mut_ptr())) }?,
            2
        );
        assert!(QUEUED.with(Cell::take).is_none());
        drop(first);
        reset_quiescent()?;
        drop(cells);
        Ok(())
    }

    /// Stock ring ctor 08519B21..08519DE7 (retired ~0, issue 0, sentinel
    /// slots): the initial E3BED00 cell join(lane, 0) is the lane's first
    /// ticket and reads unretired until that ticket retires; sub_255CC0 blocks
    /// for it. Natively it must neither trap nor read retired. GPU-free.
    #[test]
    fn aggregate_initial_cell_waits_for_first_ticket() -> Result<()> {
        reset_quiescent()?;
        let mut cells = vec![0u64; ((*LABELS) + 8) / 8];
        let image = cells.as_mut_ptr().cast::<u8>();
        for i in 0..13 {
            unsafe { cell(image, (*LAST_STAMP) + i * 8) }.store(join(i, 0), Ordering::Release);
        }
        // Arm the book through another lane; lane 9 has issued nothing yet.
        let armed = unsafe { enter(image, 8, 0) }?;
        let initial = unsafe { cell(image, (*LAST_STAMP) + 9 * 8) }.load(Ordering::Acquire);
        assert_eq!(initial, join(9, 0));
        let mut out = 0xffff;
        assert_eq!(unsafe { frame_completion_query(image, initial, &mut out) }, 1);
        assert_eq!(out, 0, "initial aggregate cell read retired");
        assert_eq!(resolve(image, initial, false)?, None);
        assert!(resolve(image, join(9, 1), false).is_err());
        let address = image as usize;
        let (tx, rx) = mpsc::channel();
        let waiter = std::thread::spawn(move || {
            tx.send(resolve(address as *const u8, join(9, 0), true).map_err(|e| e.to_string()))
                .unwrap();
        });
        assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
        let first = unsafe { enter(image, 9, 0) }?;
        assert_eq!(first.logical_stamp(), initial);
        assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
        // The waiter follows the first ticket: a discarded record fails it.
        drop(first);
        let woke = rx.recv_timeout(Duration::from_secs(5))?;
        assert!(woke.is_err_and(|e| e.contains("failed")));
        waiter.join().unwrap();
        drop(armed);
        reset_quiescent()?;
        drop(cells);
        Ok(())
    }

    #[test]
    fn rtx_5080_receipts_gate_real_nonempty_submit() -> Result<()> {
        unsafe {
            let mut cells = vec![0u64; ((*LABELS) + 8) / 8];
            let image = cells.as_mut_ptr().cast::<u8>();
            for i in 0..13 {
                cell(image, (*LAST_STAMP) + i * 8).store(join(i, 0), Ordering::Release);
            }
            // Stock sub_70 reads the aggregate retired cursor for lanes 8–12
            // (0xBF..0xFD), not the zero-initialized physical label array.
            // Exercise the ticket owner directly: its retail hook is not armed.
            let mut out = 0xffff;
            assert_eq!(frame_completion_query(image, join(7, 0), &mut out), 1);
            assert_eq!(out, 1);
            assert!(resolve(image, join(8, 0), false).is_err());
            let first = enter(image, 8, 0)?;
            assert_eq!(first.logical_stamp(), join(8, 0));
            assert_eq!(resolve(image, first.logical_stamp(), false)?, None);
            let second = enter(image, 8, 1)?;
            assert_eq!(second.logical_stamp(), join(8, 1));
            let host = ash::Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let instance = host.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?;
            let physical = instance
                .enumerate_physical_devices()?
                .into_iter()
                .find(|p| {
                    instance
                        .get_physical_device_properties(*p)
                        .device_name_as_c_str()
                        .unwrap()
                        .to_string_lossy()
                        .contains("RTX 5080")
                })
                .context("RTX 5080 not found")?;
            eprintln!(
                "ticket fixture device: {}",
                instance
                    .get_physical_device_properties(physical)
                    .device_name_as_c_str()?
                    .to_string_lossy()
            );
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|q| q.queue_count > 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .context("no graphics queue")? as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let mut timeline_feature =
                vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true);
            let device = instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .push_next(&mut timeline_feature),
                None,
            )?;
            let queue = device.get_device_queue(family, 0);
            install_completion_timelines(&device)?;

            let usage = vk::BufferUsageFlags::TRANSFER_DST;
            let buffer = device
                .create_buffer(&vk::BufferCreateInfo::default().size(4).usage(usage), None)?;
            let req = device.get_buffer_memory_requirements(buffer);
            let props = instance.get_physical_device_memory_properties(physical);
            let coherent =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let memory_type = (0..props.memory_type_count)
                .find(|i| {
                    req.memory_type_bits & (1 << i) != 0
                        && props.memory_types[*i as usize]
                            .property_flags
                            .contains(coherent)
                })
                .context("no coherent memory")?;
            let memory = device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(memory_type),
                None,
            )?;
            device.bind_buffer_memory(buffer, memory, 0)?;
            let mut commands =
                crate::startup_frame_commands::FrameCommands::new(&device, queue, family)?;
            let recording = commands.begin(0)?.context("fixture start")?;
            let key = recording.key();
            use crate::startup_cmd_recorders::{BufferRange, Work, record_engine_work};
            let dst = BufferRange {
                buffer,
                buffer_size: 4,
                usage,
                offset: 0,
                size: 4,
            };
            record_engine_work(
                &device,
                &mut commands,
                key,
                &[Work::ClearBuffer {
                    dst,
                    word: 0x1337cafe,
                }],
                &[],
            )?;

            device.cmd_pipeline_barrier(
                recording.command_buffer(),
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &[vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::HOST_READ)],
                &[],
                &[],
            );

            // Delay the real command completion with an earlier host-gated queue operation.
            let mut kind =
                vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);
            let gate = device.create_semaphore(
                &vk::SemaphoreCreateInfo::default().push_next(&mut kind),
                None,
            )?;
            let gates = [gate];
            let stages = [vk::PipelineStageFlags::ALL_COMMANDS];
            let vals = [1];
            let mut gate_info =
                vk::TimelineSemaphoreSubmitInfo::default().wait_semaphore_values(&vals);
            device.queue_submit(
                queue,
                &[vk::SubmitInfo::default()
                    .wait_semaphores(&gates)
                    .wait_dst_stage_mask(&stages)
                    .push_next(&mut gate_info)],
                vk::Fence::null(),
            )?;
            first.submit(7, BinarySync::default(), |sync| commands.submit(key, sync))?;
            second.submit(1, BinarySync::default(), |sync| {
                Ok(device.queue_submit(queue, &[sync], vk::Fence::null())?)
            })?;
            for lane in 9..=12 {
                let other = enter(image, lane, 1)?;
                assert_eq!(other.logical_stamp(), join(lane, 0));
                other.submit(7, BinarySync::default(), |sync| {
                    Ok(device.queue_submit(queue, &[sync], vk::Fence::null())?)
                })?;
            }
            assert_eq!(
                cell(image, (*LAST_STAMP) + 8).load(Ordering::Acquire),
                join(1, 1)
            );
            assert_eq!(
                cell(image, (*LAST_STAMP) + 7 * 8).load(Ordering::Acquire),
                join(7, 5)
            );
            assert_eq!(
                cell(image, (*LAST_STAMP) + 8 * 8).load(Ordering::Acquire),
                join(8, 1)
            );
            assert_eq!(resolve(image, join(8, 0), false)?, None);
            assert_eq!(resolve(image, join(8, 1), false)?, None);
            let address = image as usize;
            let worker = std::thread::spawn(move || {
                resolve(address as *const u8, join(8, 1), true)
            });
            device
                .signal_semaphore(&vk::SemaphoreSignalInfo::default().semaphore(gate).value(1))?;
            assert_eq!(worker.join().unwrap()?, Some(1));
            // Querying the older ticket still returns the untagged retired cursor.
            assert_eq!(resolve(image, join(8, 0), true)?, Some(1));
            let ptr = device.map_memory(memory, 0, 4, vk::MemoryMapFlags::empty())?;
            assert_eq!(ptr.cast::<u32>().read(), 0x1337cafe);
            device.unmap_memory(memory);
            let failed = enter(image, 8, 2)?;
            assert!(
                failed
                    .submit(1, BinarySync::default(), |_| -> Result<()> {
                        bail!("queue rejected")
                    })
                    .is_err()
            );
            assert_eq!(
                cell(image, (*LAST_STAMP) + 8).load(Ordering::Acquire),
                join(1, 1)
            );
            assert_eq!(
                cell(image, (*LAST_STAMP) + 8 * 8).load(Ordering::Acquire),
                join(8, 1)
            );
            assert!(resolve(image, join(8, 2), true).is_err());
            device.queue_wait_idle(queue)?;
            for lane in 9..=12 {
                assert_eq!(resolve(image, join(lane, 0), false)?, Some(0));
            }
            reset_quiescent()?;
            drop(commands);
            with_ledger(|l| l.release_timelines())?;
            device.destroy_semaphore(gate, None);
            device.destroy_buffer(buffer, None);
            device.free_memory(memory, None);
            device.destroy_device(None);
            instance.destroy_instance(None);
            Ok(())
        }
    }
}
