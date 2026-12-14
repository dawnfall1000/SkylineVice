//! Mirror the successful stores of 0899F500 while the request is live.
//! A reservation is not a write. Repacking invalidates the entire old interval,
//! including on partial failure, and a new map starts with no proven bytes.
use super::*;
use std::ops::Range;
use std::sync::Once;

const SIZE: usize = 0x280000;
const MAP: usize = PE_SHIFT + 0x0e63_efd0;

#[derive(Default)]
pub(super) struct Lane {
    generation: u64,
    backing: usize,
    spans: Vec<Range<usize>>,
}

impl Lane {
    pub(super) fn summary(&self) -> (u64, usize, usize) {
        (
            self.generation,
            self.spans.len(),
            self.spans.iter().map(Range::len).sum(),
        )
    }

    fn invalidate(&mut self, changed: &Range<usize>) {
        // Drop the whole prior publication if even part of it was reused.
        self.spans
            .retain(|r| r.end <= changed.start || r.start >= changed.end);
    }
}

fn window(base: usize, dest: usize, capacity: u32) -> Result<Range<usize>> {
    let start = dest
        .checked_sub(base)
        .context("destination precedes lane")?;
    let end = start
        .checked_add(capacity as usize * 16)
        .context("capacity overflow")?;
    ensure!(
        start % 16 == 0 && end <= SIZE,
        "invalid mode7 window {start:x}..{end:x}"
    );
    Ok(start..end)
}

unsafe fn field<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { ((base + offset) as *const T).read_unaligned() }
}

// SAFETY: only called on the successful return path, while the packer's P,
// primary D and optional secondary A are still owned by the caller.
unsafe fn payload(p: usize, request: usize, capacity: u32) -> Result<Vec<Range<usize>>> {
    unsafe {
        let d = field::<usize>(p, 0);
        let a = field::<usize>(p, 0x1b0);
        ensure!(d != 0, "missing mode7 primary");
        let secondary = (a != 0).then(|| (field(d, 0x744), field(a, 0xdc)));
        super::mode7_ranges::written_ranges(
            capacity,
            field(request, 12),
            field(d, 0x30),
            field(d, 0x284),
            secondary,
        )
    }
}

/// # Safety
/// Called after either successful map or at 08B48B75 before the stack request
/// expires. Stock owns the selected lane and the packer's destination interval.
pub unsafe fn publish(image: usize, instance: usize, request: usize) {
    static ERROR: Once = Once::new();
    static OPEN: Once = Once::new();
    static WRITE: Once = Once::new();
    static FAILED: Once = Once::new();
    let result = with_owner(image, |owner| unsafe {
        let base = field::<usize>(image, MAP);
        let child = field::<usize>(image, MAP + 0x30);
        let Some(root) = owner.roots.get_mut(&child) else {
            return Ok(());
        };
        let Some(buffer_backing) = (base != 0
            && root.size == SIZE as u64
            && root.count_store.is_none()
            && root.rotating_prefix.is_none())
        .then(|| field::<usize>(child, 0x18)) else {
            return Ok(());
        };
        ensure!(buffer_backing == base, "mode7 backing mismatch");
        if request == 0 {
            root.mode7 = Some(Lane {
                generation: root.generation,
                backing: base,
                spans: Vec::new(),
            });
            root.initialized_bytes = 0;
            OPEN.call_once(|| {
                eprintln!(
                    "SkylineVice mode7 map child={child:x} base={base:x} generation={}",
                    root.generation
                )
            });
            return Ok(());
        }
        let lane = root.mode7.as_mut().context("missing mode7 map")?;
        ensure!(
            lane.backing == base && lane.generation == root.generation,
            "mode7 lane changed"
        );
        let dest = field::<usize>(request, 0);
        let capacity = field::<u32>(request, 8);
        let changed = window(base, dest, capacity)?;
        lane.invalidate(&changed);
        root.content_revision = READ_GENERATION.fetch_add(1, Ordering::Relaxed);
        if field::<u8>(request, 0x10) == 0 {
            FAILED.call_once(|| {
                eprintln!("SkylineVice mode7 pack failed child={child:x} window={changed:x?}")
            });
            return Ok(());
        }
        let mut spans = payload(instance, request, capacity)?;
        // A retained allocation must remain immutable until its last GPU use.
        let buffer = Arc::get_mut(&mut root.buffer).context("mode7 allocation retained")?;
        for span in &mut spans {
            let bytes = std::slice::from_raw_parts((dest + span.start) as *const u8, span.len());
            span.start += changed.start;
            span.end += changed.start;
            buffer.write_range(span.start as u64, bytes)?;
        }
        WRITE.call_once(|| {
            eprintln!(
                "SkylineVice mode7 upload child={child:x} window={changed:x?} spans={spans:x?}"
            )
        });
        lane.spans.extend(spans);
        Ok(())
    });
    if let Err(e) = result {
        ERROR.call_once(|| eprintln!("SkylineVice mode7 upload unavailable: {e:#}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remap_and_repack_do_not_inherit_stale_bytes() {
        let mut lane = Lane::default();
        lane.spans.extend([0..128, 128..132, 144..150, 160..288]);
        lane.invalidate(&(128..160));
        assert_eq!(lane.spans, [0..128, 160..288]);
        lane.invalidate(&(16..32));
        assert_eq!(lane.summary().2, 128);
        assert!(Lane::default().spans.is_empty());
    }
    #[test]
    fn offsets_stay_inside_the_selected_child() {
        assert_eq!(window(32, SIZE + 16, 1).unwrap(), SIZE - 16..SIZE);
        assert!(window(32, 16, 1).is_err());
        assert!(window(32, 33, 1).is_err());
        assert!(window(32, SIZE + 16, 2).is_err());
        assert!(window(0, usize::MAX - 15, 2).is_err());
    }
}
