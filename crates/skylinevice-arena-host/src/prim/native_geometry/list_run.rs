//! Native render-list runner `000AF2A0` for opaque world jobs and cascade prepasses.

use anyhow::Result;

use super::title_mem::{TitleMemory, tls};

const TLS_FLAGS: usize = 4496;
const TLS_INIT: usize = 4289;
const TLS_SELECTOR: usize = 4816;
const TLS_ACCESS_COUNT: usize = 4312;
const TLS_FLUSH_LATCH: usize = 4308;
const TLS_CAPTURE: usize = 4307;
const TLS_DEFERRED: usize = 4304;
const TLS_DEFERRED_ACTIVE: usize = 4296;
const REQUIRED_PASS: usize = 0x48;
pub(crate) const RECORD_BYTES: usize = 0x50;

#[derive(Clone, Copy)]
struct Args {
    kind: u32,
    view: u32,
    index: u32,
    pass: u32,
    slice: u32,
    extra: u32,
}

impl Args {
    fn opaque(index: u32) -> Self {
        Self {
            kind: 0,
            view: 1,
            index,
            pass: 1,
            slice: u32::MAX,
            extra: 0,
        }
    }

    fn cascade(index: u32, slice: u32) -> Self {
        Self {
            kind: 1,
            view: 2,
            index,
            pass: 1,
            slice,
            extra: 0,
        }
    }
}

/// The stock caller's local record image; `+0x19` has no source for its two uninitialized
/// stack bits, so those bits start at zero. The runner preserves them on subsequent entries.
pub(crate) fn init_record(
    mem: &mut dyn TitleMemory,
    rec: usize,
    batch: usize,
    seed: [u8; 16],
) -> Result<()> {
    let mut bytes = [0; RECORD_BYTES];
    bytes[8..16].copy_from_slice(&batch.to_le_bytes());
    bytes[0x10..0x14].copy_from_slice(&u32::MAX.to_le_bytes());
    bytes[0x18..0x1C].copy_from_slice(&[0xFF, 8, 0xFF, 0xFF]);
    bytes[0x1C..0x2C].copy_from_slice(&seed);
    bytes[0x30..0x38].fill(0xFF);
    bytes[0x39..0x3B].fill(1);
    mem.write(rec, &bytes)
}

#[derive(Clone, Copy)]
struct Entry {
    obj: usize,
    keys: u16,
    pass: u16,
    class: u32,
    depth: f32,
    batch: u16,
    lanes: u16,
}

impl Entry {
    fn read(mem: &dyn TitleMemory, addr: usize) -> Result<Self> {
        Ok(Self {
            obj: mem.u64_at(addr + 8)? as usize,
            keys: mem.u16_at(addr + 16)?,
            pass: mem.u16_at(addr + 18)?,
            class: mem.u32_at(addr + 20)?,
            depth: mem.f32_at(addr + 24)?,
            batch: mem.u16_at(addr + 28)?,
            lanes: mem.u16_at(addr + 30)?,
        })
    }

    fn write_params(self, mem: &mut dyn TitleMemory, rec: usize) -> Result<()> {
        let flags = (mem.u8_at(rec + 0x19)? & 0xC0)
            | (self.lanes & 31) as u8
            | ((self.lanes >> 9) & 0x20) as u8;
        let lane = if self.lanes & 0x2000 == 0 {
            u16::MAX
        } else {
            (self.lanes >> 5) & 255
        };
        let (lo, hi) = (self.keys & 31, self.keys >> 5);
        mem.put_u8(rec + 0x19, flags)?;
        mem.write(rec + 0x1A, &lane.to_le_bytes())?;
        mem.put_u32(rec + 0x30, if lo == 31 { u32::MAX } else { u32::from(lo) })?;
        mem.put_u32(
            rec + 0x34,
            if hi == 2047 { u32::MAX } else { u32::from(hi) },
        )?;
        mem.write(
            rec + 0x3C,
            &[
                (self.batch >> 10 & 1) as u8,
                (self.batch >> 11 & 1) as u8,
                u8::from(self.batch & 12 != 0),
            ],
        )
    }
}

fn accepts(mem: &dyn TitleMemory, rec: usize, required_class: u32, entry: Entry) -> Result<bool> {
    let forbidden_class = mem.u32_at(rec + 0x44)?;
    let required_pass = mem.u16_at(rec + REQUIRED_PASS)?;
    let forbidden_pass = mem.u16_at(rec + 0x4A)?;
    Ok(
        (!entry.class & required_class) | (entry.class & forbidden_class) == 0
            && (!entry.pass & required_pass) | (entry.pass & forbidden_pass) == 0
            && entry.obj != 0,
    )
}

trait Calls {
    fn predicate(&mut self, func: usize, args: Args, entry: Entry) -> bool;
    fn batch(&mut self, func: usize, args: Args, previous: u16, next: u16);
    fn draw(
        &mut self,
        mem: &mut dyn TitleMemory,
        func: usize,
        object: usize,
        params: usize,
    ) -> Result<()>;
    fn note(&mut self, reason: &'static str);
}

struct StockCalls<F>(F);

impl<F: FnMut(&'static str)> Calls for StockCalls<F> {
    fn predicate(&mut self, func: usize, a: Args, e: Entry) -> bool {
        // SAFETY: E1 §3.3; address is the non-null stock run-record callback.
        unsafe {
            let cb: extern "sysv64" fn(u32, u32, u32, u32, u32, usize, f32, u64) -> u8 =
                std::mem::transmute(func);
            cb(
                a.kind,
                a.pass,
                a.slice,
                a.extra,
                (e.lanes & 31).trailing_zeros(),
                e.obj,
                e.depth,
                u64::from(e.pass),
            ) != 0
        }
    }

    fn batch(&mut self, func: usize, a: Args, previous: u16, next: u16) {
        // SAFETY: E1 §3.3; 0648E750 consumes the two keys and writes scissor state through TLS.
        unsafe {
            let cb: extern "sysv64" fn(u32, u32, u32, u32, u32, u32) = std::mem::transmute(func);
            cb(a.kind, a.pass, a.slice, a.extra, u32::from(previous), u32::from(next));
        }
    }

    fn draw(&mut self, _: &mut dyn TitleMemory, func: usize, object: usize, params: usize) -> Result<()> {
        // SAFETY: E1 §3.3 / E2; live title proxy and title-owned record, scoped state installed.
        unsafe {
            let cb: extern "sysv64" fn(usize, usize) = std::mem::transmute(func);
            cb(object, params);
        }
        Ok(())
    }

    fn note(&mut self, reason: &'static str) {
        (self.0)(reason);
    }
}

fn run_entries(
    mem: &mut dyn TitleMemory,
    rec: usize,
    entries: usize,
    count: i32,
    a: Args,
    calls: &mut impl Calls,
) -> Result<()> {
    // Both AF4AD and AF54D select the kind-one class from the current job type.
    let required = mem.u32_at(rec + 0x40)?
        | super::world_list::kind_bit(a.kind, mem.u32_at(rec + 0x10)?);
    let predicate = mem.u64_at(rec)? as usize;
    let lod_gate = mem.u8_at(rec + 0x4C)? != 0;
    let mut first = true;
    let mut previous = 0;
    for i in 0..count {
        let entry = Entry::read(mem, entries + 32 * i as usize)?;
        if !accepts(mem, rec, required, entry)? {
            continue;
        }
        if first {
            mem.put_u32(rec + 0x28, ((a.view & 255) << 8) | ((1 << a.kind) & 255))?;
        }
        if lod_gate {
            let lod = mem.u8_at(entry.obj + 0x121)?;
            mem.put_u8(rec + 0x18, lod)?;
            first = false;
            if lod < 4 {
                continue;
            }
        }
        if predicate != 0 {
            first = false;
            if !calls.predicate(predicate, a, entry) {
                continue;
            }
        }
        let key = entry.batch & 0xFFFE;
        if key != previous {
            batch(mem, rec, a, previous, key, calls)?;
        }
        entry.write_params(mem, rec)?;
        let vtable = mem.u64_at(entry.obj)? as usize;
        let draw = if vtable == 0 {
            0
        } else {
            mem.u64_at(vtable + 0x30)? as usize
        };
        if draw == 0 {
            if a.kind == 1 {
                if key != 0 {
                    batch(mem, rec, a, key, 0, calls)?;
                }
                anyhow::bail!("AF2A0 cascade missing proxy slot-6 callback for {:#x}", entry.obj);
            }
            calls.note("AF2A0: missing proxy slot-6 callback");
            // The batch already changed; still pair it with the terminal reset.
        } else {
            calls.draw(mem, draw, entry.obj, rec + 0x10)?;
            first = false;
        }
        previous = key;
    }
    if previous != 0 {
        batch(mem, rec, a, previous, 0, calls)?;
    }
    Ok(())
}

fn batch(
    mem: &dyn TitleMemory,
    rec: usize,
    args: Args,
    previous: u16,
    key: u16,
    calls: &mut impl Calls,
) -> Result<()> {
    let callback = mem.u64_at(rec + 8)? as usize;
    if callback != 0 {
        calls.batch(callback, args, previous, key);
    } else {
        calls.note("AF2A0: missing batch callback");
    }
    Ok(())
}

/// Run the opaque list, completing any S1 material bins before S2.
pub(super) fn run_opaque(
    mem: &mut dyn TitleMemory,
    tls_base: usize,
    list: usize,
    record: usize,
    job_type: u32,
    view_index: u32,
    note: impl FnMut(&'static str),
) -> Result<()> {
    run_opaque_with(
        mem,
        tls_base,
        list,
        record,
        job_type,
        view_index,
        &mut StockCalls(note),
    )
}

fn run_opaque_with(
    mem: &mut dyn TitleMemory,
    tls_base: usize,
    list: usize,
    record: usize,
    job_type: u32,
    view_index: u32,
    calls: &mut impl Calls,
) -> Result<()> {
    let selector = mem.u32_at(tls_base - TLS_SELECTOR)?;
    run_list(
        mem,
        tls_base,
        list,
        record,
        job_type,
        Args::opaque(view_index),
        selector,
        calls,
    )
}

// The predicate is CPU-only. Proxy slot 6 reaches console state, so hand
// each selected request to the native producer while its parameters are live.
struct CascadeCalls<F>(F);

impl<F: FnMut(&mut dyn TitleMemory, usize, usize, usize) -> Result<()>> Calls for CascadeCalls<F> {
    fn predicate(&mut self, func: usize, a: Args, e: Entry) -> bool {
        StockCalls(|_: &'static str| {}).predicate(func, a, e)
    }

    fn batch(&mut self, _: usize, _: Args, _: u16, _: u16) {
        unreachable!("cascade record has no batch callback")
    }

    fn draw(&mut self, m: &mut dyn TitleMemory, func: usize, obj: usize, params: usize) -> Result<()> {
        (self.0)(m, func, obj, params)
    }

    fn note(&mut self, _: &'static str) {}
}

/// 0644FD31 selects the list mode before 0645006C. The caller owns the
/// live title record, its predicate and the scoped proxy draw state.
pub(crate) fn run_cascade(
    mem: &mut dyn TitleMemory,
    tls_base: usize,
    list: usize,
    record: usize,
    job_type: u32,
    index: u32,
    slice: u32,
    draw: impl FnMut(&mut dyn TitleMemory, usize, usize, usize) -> Result<()>,
) -> Result<()> {
    let selector = mem.u32_at(tls_base - TLS_SELECTOR)?;
    run_list(
        mem,
        tls_base,
        list,
        record,
        job_type,
        Args::cascade(index, slice),
        selector,
        &mut CascadeCalls(draw),
    )
}

fn run_list(
    mem: &mut dyn TitleMemory,
    tls_base: usize,
    list: usize,
    record: usize,
    job_type: u32,
    a: Args,
    selector: u32,
    calls: &mut impl Calls,
) -> Result<()> {
    let mem_image = mem.global(0) - super::title_mem::PE_BIAS;
    let flags = tls_base - TLS_FLAGS;
    let inside = mem.u8_at(flags)? & 2;
    if mem.u8_at(tls_base - TLS_INIT)? == 0 {
        mem.put_u8(flags, mem.u8_at(flags)? & !1)?;
        mem.put_u8(tls_base - TLS_INIT, 1)?;
    }
    let gate = tls_base - tls::MAIN_VIEW;
    let mut pass = |mem: &mut dyn TitleMemory| -> Result<()> {
        mem.or_u8(flags, 2)?;
        let saved = mem.u32_at(gate)?;
        let result = (|| {
            mem.put_u32(gate, 1)?;
            mem.put_u32(record + 0x10, job_type)?;
            mem.put_u32(record + 0x14, a.slice)?;
            mem.put_u8(record + 0x18, 255)?;
            mem.put_u32(record + 0x1C, a.pass)?;
            mem.put_u32(record + 0x20, a.kind)?;
            mem.put_u32(record + 0x24, a.view)?;
            mem.put_u32(record + 0x2C, a.index)?;
            let count = mem.u32_at(list + 28)? as i32;
            let entries = mem.u64_at(list + 32)? as usize;
            if a.kind == 1 && count > 0 && entries == 0 {
                anyhow::bail!("AF2A0 cascade list {list:#x} missing storage for {count} entries");
            }
            if count <= 0 || entries == 0 {
                calls.note("AF2A0: empty list or missing entry storage");
                return Ok(());
            }
            run_entries(mem, record, entries, count, a, calls)
        })();
        if saved != 1 || result.is_err() {
            result.and(mem.put_u32(gate, saved))
        } else {
            result
        }
    };
    let result = if matches!(selector, 2 | 3 | 6) {
        run_split(mem, tls_base, record, pass, |cursor| {
            let image = mem_image;
            crate::startup_compute_items::CaptureFlush::list_tail(image, cursor)
        })
    } else {
        pass(mem)
    };
    // Stock clears the inside bit on success; a Rust error restores the caller's bit.
    let restore_inside = if result.is_err() { inside } else { 0 };
    let cleanup = mem
        .u8_at(flags)
        .and_then(|current| mem.put_u8(flags, (current & !2) | restore_inside));
    result.and(cleanup)
}

fn run_split(
    mem: &mut dyn TitleMemory,
    tls_base: usize,
    record: usize,
    mut pass: impl FnMut(&mut dyn TitleMemory) -> Result<()>,
    finish_bins: impl FnOnce(u32) -> Result<()>,
) -> Result<()> {
    let required = record + REQUIRED_PASS;
    let original = mem.u16_at(required)?;
    let latch = tls_base - TLS_FLUSH_LATCH;
    let capture = tls_base - TLS_CAPTURE;
    mem.put_u32(tls_base - TLS_ACCESS_COUNT, 0)?;
    mem.put_u8(latch, 0)?;
    let first = (|| {
        mem.put_u8(capture, 1)?;
        mem.write(required, &(original | 8).to_le_bytes())?;
        pass(mem)
    })();
    let first = first.and(mem.write(required, &original.to_le_bytes()));
    let flush = first.and_then(|()| {
        if mem.u8_at(latch)? == 1 {
            finish_bins(mem.u32_at(tls_base - TLS_ACCESS_COUNT)?)?;
            mem.put_u8(latch, 0)?;
        }
        Ok(())
    });
    flush.and(mem.put_u8(capture, 0))?;

    let deferred = tls_base - TLS_DEFERRED;
    let active = tls_base - TLS_DEFERRED_ACTIVE;
    mem.put_u64(deferred, 0)?;
    let second = (|| {
        mem.put_u8(active, 1)?;
        pass(mem)?;
        let sum = mem.u32_at(deferred)?.wrapping_add(mem.u32_at(deferred + 4)?);
        mem.put_u32(deferred, sum)
    })();
    second.and(mem.put_u8(active, 0))
}

#[cfg(test)]
mod tests {
    use super::super::title_mem::FakeMemory;
    use super::*;

    const R: usize = 0x100;
    const E: usize = 0x200;
    const T: usize = 0x4000;
    const L: usize = 0x1000;

    #[test]
    fn filter_truth_table() {
        let mut m = FakeMemory::default();
        m.put_u32(R + 0x40, 0x40).unwrap();
        m.put_u32(R + 0x44, 0x80).unwrap();
        m.write(R + 0x48, &[0x04, 0x01, 0x08, 0x80]).unwrap();
        let required = m.u32_at(R + 0x40).unwrap() | 4;
        for (class, pass, obj, want) in [
            (0x44, 0x104, 1, true),
            (0x244, 0x105, 1, true),
            (0x40, 0x104, 1, false),
            (4, 0x104, 1, false),
            (0xC4, 0x104, 1, false),
            (0x44, 0x100, 1, false),
            (0x44, 4, 1, false),
            (0x44, 0x10C, 1, false),
            (0x44, 0x8104, 1, false),
            (0x44, 0x104, 0, false),
        ] {
            let e = Entry {
                class,
                pass,
                obj,
                keys: 0,
                lanes: 0,
                batch: 0,
                depth: 0.0,
            };
            assert_eq!(
                accepts(&m, R, required, e).unwrap(),
                want,
                "{class:x} {pass:x} {obj}"
            );
        }
    }

    #[derive(Debug, PartialEq)]
    enum Event {
        Batch(u16, u16),
        Draw,
    }

    #[derive(Default)]
    struct Trace(Vec<Event>);

    impl Calls for Trace {
        fn predicate(&mut self, _: usize, _: Args, entry: Entry) -> bool {
            entry.depth >= 0.0
        }
        fn batch(&mut self, f: usize, a: Args, from: u16, to: u16) {
            assert_eq!(
                (f, a.kind, a.pass, a.slice, a.extra),
                (7, 0, 1, u32::MAX, 0)
            );
            self.0.push(Event::Batch(from, to));
        }
        fn draw(&mut self, _: &mut dyn TitleMemory, f: usize, obj: usize, params: usize) -> Result<()> {
            assert_eq!((f, obj, params), (9, 0x600, R + 0x10));
            self.0.push(Event::Draw);
            Ok(())
        }
        fn note(&mut self, reason: &'static str) {
            panic!("unexpected note: {reason}");
        }
    }

    #[test]
    fn batch_key_changes_and_final_reset_follow_accepted_entries() {
        use Event::{Batch, Draw};
        let mut m = FakeMemory::default();
        init_record(&mut m, R, 7, [0; 16]).unwrap();
        m.put_u64(R, 5).unwrap();
        m.put_u64(0x600, 0x700).unwrap();
        m.put_u64(0x730, 9).unwrap();
        for (i, (key, class, depth)) in [
            (0, 4, 0.0),
            (9, 4, 0.0),
            (8, 4, 0.0),
            (2, 0, 0.0),
            (4, 4, -1.0),
            (5, 4, 0.0),
        ]
        .into_iter()
        .enumerate()
        {
            let e = E + 32 * i;
            m.put_u64(e + 8, 0x600).unwrap();
            m.put_u32(e + 20, class).unwrap();
            m.put_f32(e + 24, depth).unwrap();
            m.write(e + 28, &u16::to_le_bytes(key)).unwrap();
        }
        let mut trace = Trace::default();
        run_entries(&mut m, R, E, 6, Args::opaque(2), &mut trace).unwrap();
        assert_eq!(
            trace.0,
            [
                Draw,
                Batch(0, 8),
                Draw,
                Draw,
                Batch(8, 4),
                Draw,
                Batch(4, 0)
            ]
        );
        assert_eq!(m.u32_at(R + 0x28).unwrap(), 0x101);
    }

    #[test]
    fn path_n_empty_list_preserves_tls_and_initializes_record() {
        const J: usize = 0x2000;
        let mut m = FakeMemory::default();
        let flags = T - TLS_FLAGS;
        let gate = T - tls::MAIN_VIEW;
        m.put_u8(flags, 0x91).unwrap();
        m.put_u32(gate, 7).unwrap();
        m.put_u64(T - 1048, J as u64).unwrap(); // Stale stock TLS job must not win.
        m.put_u32(J + 0x1C, 71).unwrap();
        init_record(&mut m, R, 7, [0xA5; 16]).unwrap();
        let mut notes = Vec::new();
        run_opaque(&mut m, T, L, R, 69, 42, |note| notes.push(note)).unwrap();
        assert_eq!(notes, ["AF2A0: empty list or missing entry storage"]);
        assert_eq!(m.u8_at(flags).unwrap(), 0x90);
        assert_eq!(m.u8_at(T - TLS_INIT).unwrap(), 1);
        assert_eq!(m.u32_at(gate).unwrap(), 7);
        assert_eq!(m.u32_at(R + 0x10).unwrap(), 69);
        assert_eq!(m.u32_at(R + 0x14).unwrap(), u32::MAX);
        assert_eq!(m.u8_at(R + 0x18).unwrap(), 0xFF);
        assert_eq!(m.u32_at(R + 0x1C).unwrap(), 1);
        assert_eq!(m.u32_at(R + 0x20).unwrap(), 0);
        assert_eq!(m.u32_at(R + 0x24).unwrap(), 1);
        assert_eq!(m.u32_at(R + 0x28).unwrap(), 0xA5A5A5A5);
        assert_eq!(m.u32_at(R + 0x2C).unwrap(), 42);
    }

    fn split_fixture(selector: u32) -> FakeMemory {
        let mut m = FakeMemory::default();
        init_record(&mut m, R, 0, [0; 16]).unwrap();
        m.write(R + REQUIRED_PASS, &0x104u16.to_le_bytes()).unwrap();
        m.put_u32(L + 28, 3).unwrap();
        m.put_u64(L + 32, E as u64).unwrap();
        // The middle entry satisfies both filters; the last lacks the original mask.
        for (i, pass) in [0x104u16, 0x10C, 8].into_iter().enumerate() {
            let e = E + 32 * i;
            let obj = 0x600 + 8 * i;
            m.put_u64(e + 8, obj as u64).unwrap();
            m.write(e + 18, &pass.to_le_bytes()).unwrap();
            m.put_u32(e + 20, 4).unwrap();
            m.put_u64(obj, 0x700).unwrap();
        }
        m.put_u64(0x730, 9).unwrap();
        m.put_u32(T - TLS_SELECTOR, selector).unwrap();
        m.put_u32(T - tls::MAIN_VIEW, 7).unwrap();
        m.put_u8(T - TLS_INIT, 1).unwrap();
        m.put_u8(T - TLS_FLAGS, 0x90).unwrap();
        m.put_u32(T - TLS_ACCESS_COUNT, 7).unwrap();
        m.put_u8(T - TLS_FLUSH_LATCH, 1).unwrap();
        m.put_u64(T - TLS_DEFERRED, u64::MAX).unwrap();
        m
    }

    #[derive(Default)]
    struct Probe {
        draws: Vec<(usize, u8, u8)>,
        fail_at: Option<usize>,
        latch_s1: bool,
    }

    impl Calls for Probe {
        fn predicate(&mut self, _: usize, _: Args, _: Entry) -> bool {
            unreachable!()
        }
        fn batch(&mut self, _: usize, _: Args, _: u16, _: u16) {
            unreachable!()
        }
        fn draw(&mut self, m: &mut dyn TitleMemory, f: usize, obj: usize, params: usize) -> Result<()> {
            assert_eq!((f, params), (9, R + 0x10));
            assert_eq!(m.u32_at(params)?, 69);
            assert_eq!(m.u32_at(T - tls::MAIN_VIEW)?, 1);
            assert_ne!(m.u8_at(T - TLS_FLAGS)? & 2, 0);
            let capture = m.u8_at(T - TLS_CAPTURE)?;
            let active = m.u8_at(T - TLS_DEFERRED_ACTIVE)?;
            let required = if capture == 1 { 0x10C } else { 0x104 };
            assert_eq!(m.u16_at(R + REQUIRED_PASS)?, required);
            if capture == 1 {
                assert_eq!(m.u32_at(T - TLS_ACCESS_COUNT)?, 0);
                assert_eq!(m.u8_at(T - TLS_FLUSH_LATCH)?, 0);
                if self.latch_s1 {
                    m.put_u8(T - TLS_FLUSH_LATCH, 1)?;
                }
            }
            if active == 1 && obj == 0x600 {
                assert_eq!(m.u64_at(T - TLS_DEFERRED)?, 0);
                m.put_u32(T - TLS_DEFERRED, u32::MAX)?;
                m.put_u32(T - TLS_DEFERRED + 4, 3)?;
            }
            self.draws.push((obj, capture, active));
            anyhow::ensure!(self.fail_at != Some(self.draws.len()), "injected list error");
            Ok(())
        }
        fn note(&mut self, reason: &'static str) {
            panic!("unexpected note: {reason}");
        }
    }

    fn assert_restored(m: &FakeMemory, flags: u8) {
        assert_eq!(m.u16_at(R + REQUIRED_PASS).unwrap(), 0x104);
        assert_eq!(m.u32_at(T - tls::MAIN_VIEW).unwrap(), 7);
        assert_eq!(m.u8_at(T - TLS_FLAGS).unwrap(), flags);
        assert_eq!(m.u8_at(T - TLS_CAPTURE).unwrap(), 0);
        assert_eq!(m.u8_at(T - TLS_DEFERRED_ACTIVE).unwrap(), 0);
    }

    #[test]
    fn only_selectors_2_3_6_run_both_passes_with_their_own_filter() {
        for selector in (0..=7).chain([0x102, u32::MAX]) {
            let mut m = split_fixture(selector);
            let mut probe = Probe::default();
            run_opaque_with(&mut m, T, L, R, 69, 0, &mut probe).unwrap();
            if matches!(selector, 2 | 3 | 6) {
                assert_eq!(probe.draws, [(0x608, 1, 0), (0x600, 0, 1), (0x608, 0, 1)]);
                assert_eq!(m.u64_at(T - TLS_DEFERRED).unwrap(), 0x0000_0003_0000_0002);
            } else {
                assert_eq!(probe.draws, [(0x600, 0, 0), (0x608, 0, 0)]);
                assert_eq!(m.u32_at(T - TLS_ACCESS_COUNT).unwrap(), 7);
                assert_eq!(m.u8_at(T - TLS_FLUSH_LATCH).unwrap(), 1);
                assert_eq!(m.u64_at(T - TLS_DEFERRED).unwrap(), u64::MAX);
            }
            assert_restored(&m, 0x90);
        }
    }

    #[test]
    fn cascade_splits_by_pass_and_filters_by_job_class() -> Result<()> {
        let mut m = split_fixture(0);
        m.put_u32(R + 0x40, 0x40)?;
        m.put_u32(E + 20, 0x48)?;
        m.put_u32(E + 32 + 20, 0x48)?;
        let mut probe = Probe::default();
        run_list(&mut m, T, L, R, 69, Args::cascade(31, 2), 6, &mut probe)?;
        assert_eq!(probe.draws, [(0x608, 1, 0), (0x600, 0, 1), (0x608, 0, 1)]);
        assert_eq!(m.u32_at(R + 0x14)?, 2);
        assert_eq!(m.u32_at(R + 0x1C)?, 1);
        assert_eq!(m.u32_at(R + 0x20)?, 1);
        assert_eq!(m.u32_at(R + 0x24)?, 2);
        assert_eq!(m.u32_at(R + 0x28)?, 0x202);
        assert_eq!(m.u32_at(R + 0x2C)?, 31);
        assert_restored(&m, 0x90);
        Ok(())
    }

    #[test]
    fn cascade_rejects_missing_storage_and_selected_proxy_with_tls_restored() -> Result<()> {
        for job in [1, 20, 21, 28, 29, 48, 84, 85, 86] {
            let mut m = split_fixture(0);
            m.put_u64(L + 32, 0)?;
            let err = run_cascade(&mut m, T, L, R, job, 31, 2, |_, _, _, _| unreachable!()).unwrap_err();
            assert!(err.to_string().contains("missing storage"));
            assert_restored(&m, 0x90);
            m.put_u64(L + 32, E as u64)?;
            m.put_u64(0x730, 0)?;
            let bit = if matches!(job, 21..=28 | 48 | 84 | 85) {
                0x8000_0000
            } else {
                8
            };
            m.put_u32(R + 0x40, 0x40)?;
            m.put_u32(E + 32 + 20, bit)?;
            run_cascade(&mut m, T, L, R, job, 31, 2, |_, _, _, _| unreachable!())?;
            assert_restored(&m, 0x90);
            m.put_u32(E + 32 + 20, bit | 0x40)?;
            let err = run_cascade(&mut m, T, L, R, job, 31, 2, |_, _, _, _| unreachable!()).unwrap_err();
            assert!(err.to_string().contains("missing proxy"));
            assert_restored(&m, 0x90);
        }
        Ok(())
    }

    #[test]
    fn list_errors_restore_pass_gate_and_inside_bits() {
        for (selector, fail_at, flags) in [(4, 1, 0x90), (2, 1, 0x92), (6, 2, 0x90)] {
            let mut m = split_fixture(selector);
            m.put_u8(T - TLS_FLAGS, flags).unwrap();
            let mut probe = Probe {
                fail_at: Some(fail_at),
                ..Probe::default()
            };
            let err = run_opaque_with(&mut m, T, L, R, 69, 0, &mut probe).unwrap_err();
            assert_eq!(err.to_string(), "injected list error");
            assert_eq!(probe.draws.len(), fail_at);
            assert_restored(&m, flags);
        }
    }

    #[test]
    fn s1_flush_latch_clears_before_s2_for_already_complete_bins() {
        let mut m = split_fixture(3);
        let mut probe = Probe { latch_s1: true, ..Probe::default() };
        run_opaque_with(&mut m, T, L, R, 69, 0, &mut probe).unwrap();
        assert_eq!(m.u8_at(T - TLS_FLUSH_LATCH).unwrap(), 0);
        assert_eq!(probe.draws, [(0x608, 1, 0), (0x600, 0, 1), (0x608, 0, 1)]);
    }

    #[test]
    fn failed_partial_flush_preserves_latch_and_refuses_s2() {
        let mut m = split_fixture(3);
        let err = run_split(&mut m, T, R, |m| {
            assert_eq!(m.u8_at(T - TLS_CAPTURE)?, 1);
            m.put_u32(T - TLS_ACCESS_COUNT, 17)?;
            m.put_u8(T - TLS_FLUSH_LATCH, 1)
        }, |cursor| {
            assert_eq!(cursor, 17);
            anyhow::bail!("flush error")
        }).unwrap_err();
        assert_eq!(err.to_string(), "flush error");
        assert_eq!(m.u8_at(T - TLS_FLUSH_LATCH).unwrap(), 1);
        assert_eq!(m.u64_at(T - TLS_DEFERRED).unwrap(), u64::MAX);
        assert_restored(&m, 0x90);
    }

    #[test]
    fn run_record_per_entry_fields() {
        let mut m = FakeMemory::default();
        init_record(&mut m, R, 7, [0xA5; 16]).unwrap();
        m.put_u8(R + 0x19, 0xC8).unwrap();
        let mut e = Entry {
            obj: 1,
            keys: 0xFFFF,
            pass: 0,
            class: 4,
            depth: 0.0,
            batch: 0xC08,
            lanes: 0x4004,
        };
        e.write_params(&mut m, R).unwrap();
        assert_eq!(m.u8_at(R + 0x19).unwrap(), 0xE4);
        assert_eq!(m.u16_at(R + 0x1A).unwrap(), u16::MAX);
        assert_eq!(m.u64_at(R + 0x30).unwrap(), u64::MAX);
        assert_eq!(m.u32_at(R + 0x3C).unwrap(), 0x010101);
        e.lanes = 0x2000 | (0xA5 << 5) | 3;
        e.keys = (25 << 5) | 6;
        e.batch = 0x400;
        e.write_params(&mut m, R).unwrap();
        assert_eq!(m.u8_at(R + 0x19).unwrap(), 0xC3);
        assert_eq!(m.u16_at(R + 0x1A).unwrap(), 0xA5);
        assert_eq!(m.u32_at(R + 0x30).unwrap(), 6);
        assert_eq!(m.u32_at(R + 0x34).unwrap(), 25);
        assert_eq!(m.u32_at(R + 0x3C).unwrap(), 1);
        assert_eq!(m.u16_at(R + 0x38).unwrap(), 0x100);
        assert_eq!(m.u8_at(R + 0x3A).unwrap(), 1);
        assert_eq!(m.u32_at(R + 0x1C).unwrap(), 0xA5A5A5A5);
    }
}
