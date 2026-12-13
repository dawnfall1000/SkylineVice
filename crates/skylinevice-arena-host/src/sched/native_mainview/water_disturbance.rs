//! 0135E4B0 retains the stock scene lock, packing and unlock. Its three
//! renderer calls describe the two CPU scratch spans consumed by the draw.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const COUNT: u32 = 0x0B17_7610;
const ROWS: u32 = 0x0B17_7640;
const BOUNDS: u32 = 0x0B17_7642;

#[derive(Debug)]
pub(super) struct Packed {
    pub(super) rows: Vec<u8>,
    pub(super) bounds: Vec<u8>,
}

#[repr(C)]
struct Table {
    before_count: [usize; 23],
    count: unsafe extern "sysv64" fn(*mut Sink, u16, *const i32, u32),
    before_span: [usize; 11],
    span: unsafe extern "sysv64" fn(*mut Sink, u16, usize, u32, u32),
}

const _: () = {
    assert!(std::mem::offset_of!(Table, count) == 0xB8);
    assert!(std::mem::offset_of!(Table, span) == 0x118);
};

static TABLE: Table = Table {
    before_count: [0; 23],
    count,
    before_span: [0; 11],
    span,
};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Call {
    Count(u16, Option<i32>, u32),
    Span(u16, usize, u32, u32),
}

#[repr(C)]
struct Sink {
    table: &'static Table,
    calls: [Option<Call>; 3],
    used: usize,
}

impl Sink {
    fn new() -> Self {
        Self {
            table: &TABLE,
            calls: [None; 3],
            used: 0,
        }
    }

    fn push(&mut self, call: Call) {
        if let Some(slot) = self.calls.get_mut(self.used) {
            *slot = Some(call);
        }
        self.used = self.used.saturating_add(1);
    }

    fn finish(self, m: &dyn TitleMemory, scene: usize) -> Result<Packed> {
        let [
            Some(Call::Count(id, Some(n), size)),
            Some(rows),
            Some(bounds),
        ] = self.calls
        else {
            anyhow::bail!("incomplete disturbance publications {:?}", self.calls);
        };
        ensure!(
            self.used == 3
                && id == m.u16_at(m.global(COUNT))?
                && size == 16
                && (0..=1024).contains(&n),
            "disturbance count publication {:?}, {} calls",
            self.calls,
            self.used
        );
        let rows_at = scene
            .checked_add(0xB1A0)
            .context("disturbance rows overflow")?;
        let bounds_at = scene
            .checked_add(0x271A0)
            .context("disturbance bounds overflow")?;
        let rows_len = n as u32 * 0x70;
        let bounds_len = n as u32 * 16;
        ensure!(
            rows == Call::Span(m.u16_at(m.global(ROWS))?, rows_at, rows_len, 0x70)
                && bounds == Call::Span(m.u16_at(m.global(BOUNDS))?, bounds_at, bounds_len, 16),
            "disturbance span mismatch scene={scene:#x} count={n} rows={rows:x?} bounds={bounds:x?}"
        );
        bounds_at
            .checked_add(bounds_len as usize)
            .context("disturbance bounds end overflow")?;
        let mut packed = Packed {
            rows: vec![0; rows_len as usize],
            bounds: vec![0; bounds_len as usize],
        };
        if n != 0 {
            m.read(rows_at, &mut packed.rows)?;
            m.read(bounds_at, &mut packed.bounds)?;
        }
        Ok(packed)
    }
}

// 0135E543 passes a stack constant with only the first word initialized.
// Neither callback allocates, calls into the title, or unwinds through it.
unsafe extern "sysv64" fn count(this: *mut Sink, id: u16, value: *const i32, size: u32) {
    let n = if !value.is_null() && size >= 4 {
        Some(unsafe { value.read_unaligned() })
    } else {
        None
    };
    unsafe { (*this).push(Call::Count(id, n, size)) };
}

// 0135E56A and 0135E594 pass pointers to persistent scene scratch.
unsafe extern "sysv64" fn span(this: *mut Sink, id: u16, data: usize, len: u32, stride: u32) {
    unsafe { (*this).push(Call::Span(id, data, len, stride)) };
}

/// # Safety
/// The caller owns the live scene's packing phase through the scratch copy.
/// The mapped SysV64 producer must use only the verified synchronous slots.
pub(super) unsafe fn capture(m: &dyn TitleMemory, scene: usize) -> Result<Packed> {
    let pack: unsafe extern "sysv64" fn(usize, *mut Sink) =
        unsafe { std::mem::transmute(m.global(0x0135_E4B0)) };
    let mut sink = Sink::new();
    unsafe { pack(scene, &mut sink) };
    sink.finish(m, scene)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const SCENE: usize = 0x2_0000_0000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        for (cell, id) in [(COUNT, 0x311u16), (ROWS, 0x323), (BOUNDS, 0x324)] {
            m.write(m.global(cell), &id.to_le_bytes())?;
        }
        Ok(m)
    }

    fn publish(n: i32) -> Sink {
        let mut sink = Sink::new();
        let table = sink.table;
        let mut bytes = [0u8; 5];
        bytes[1..].copy_from_slice(&n.to_le_bytes());
        unsafe {
            (table.count)(&mut sink, 0x311, bytes.as_ptr().add(1).cast(), 16);
            (table.span)(
                &mut sink,
                0x323,
                SCENE + 0xB1A0,
                (n as u32).wrapping_mul(0x70),
                0x70,
            );
            (table.span)(
                &mut sink,
                0x324,
                SCENE + 0x271A0,
                (n as u32).wrapping_mul(16),
                16,
            );
        }
        sink
    }

    #[test]
    fn copies_exact_published_spans_including_empty() -> Result<()> {
        let mut m = fixture()?;
        let empty = publish(0).finish(&m, SCENE)?;
        assert!(empty.rows.is_empty() && empty.bounds.is_empty());
        let rows: Vec<u8> = (0..0xe0).collect();
        let bounds = [0xab; 32];
        m.write(SCENE + 0xB1A0, &rows)?;
        m.write(SCENE + 0x271A0, &bounds)?;
        let packed = publish(2).finish(&m, SCENE)?;
        assert_eq!(packed.rows, rows);
        assert_eq!(packed.bounds, bounds);
        assert_eq!(publish(1024).finish(&m, SCENE)?.rows.len(), 0x1c000);
        Ok(())
    }

    #[test]
    fn rejects_bad_count_order_shape_and_extra_calls() -> Result<()> {
        let m = fixture()?;
        for n in [-1, 1025] {
            assert!(publish(n).finish(&m, SCENE).is_err());
        }
        for bad in [
            Call::Span(0x324, SCENE + 0xB1A0, 0x70, 0x70),
            Call::Span(0x323, SCENE + 0xB1A1, 0x70, 0x70),
            Call::Span(0x323, SCENE + 0xB1A0, 0x71, 0x70),
            Call::Span(0x323, SCENE + 0xB1A0, 0x70, 16),
        ] {
            let mut s = publish(1);
            s.calls[1] = Some(bad);
            assert!(s.finish(&m, SCENE).is_err());
        }
        let mut s = publish(1);
        s.calls.swap(1, 2);
        assert!(s.finish(&m, SCENE).is_err());
        let mut s = publish(1);
        unsafe { (s.table.span)(&mut s, 0, 0, 0, 0) };
        assert!(s.finish(&m, SCENE).is_err());
        let mut s = Sink::new();
        unsafe { (s.table.count)(&mut s, 0x311, std::ptr::null(), 16) };
        assert!(s.finish(&m, SCENE).is_err());
        Ok(())
    }
}
