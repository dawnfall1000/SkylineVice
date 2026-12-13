//! 00939FE0 -> 0093C190. Only the two texture publications leave the
//! original CPU routine. Both constant calculations stay in the title.
use super::{DEPTH_ID, FILTERED_ID, Input, Pair, TitleMemory, resolve_input};
use crate::native_geometry::title_mem::ImageMemory;
use anyhow::{Context, Result, ensure};
use std::cell::RefCell;
use std::sync::Arc;
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

type Publications = [(u16, Bound); 2];

struct Request {
    image: usize,
    output: Option<Result<Publications>>,
}

thread_local! {
    static REQUEST: RefCell<Option<Request>> = const { RefCell::new(None) };
}

fn capture(image: usize, depth: usize) -> Result<Publications> {
    let mem = ImageMemory::live()?;
    let pair = Pair::from_depth(&mem, depth)?;
    let select = |semantic, input| -> Result<_> {
        let id = mem.u16_at(mem.global(semantic))?;
        if id == 0 || pair.source(&mem, input)?.1 == 0 {
            return Ok((id, Bound::Null));
        }
        let binding = resolve_input(&mem, image, id >> 2, pair, input)?;
        Ok((id, Bound::NativeSampledImage(Arc::new(move || Ok(binding.clone())))))
    };
    let comparison = select(DEPTH_ID, Input::Comparison);
    let filtered = select(FILTERED_ID, Input::Filtered);
    if let (Err(a), Err(b)) = (&comparison, &filtered) {
        anyhow::bail!("top-down depth {a:#}, filtered {b:#}");
    }
    Ok([comparison?, filtered?])
}

// The thunk passes RAX only when the original test DIL,CL selected
// the depth wrapper. No active request means exact stock replay.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_top_down_pair(image: usize, depth: usize) -> u32 {
    sv_core::startup_guard_log::effect_bridge_result("0093C1CC top-down pair", || {
        REQUEST.with(|cell| {
            let mut active = cell.borrow_mut();
            let Some(request) = active.as_mut() else { return Ok(0) };
            ensure!(request.image == image && request.output.is_none(), "top-down publication scope mismatch");
            request.output = Some(capture(image, depth));
            Ok(if depth == 0 { 1 } else { 2 })
        })
    }).unwrap_or(3)
}

pub(crate) fn publish_top_down_frame(mem: &ImageMemory, image: usize, tables: &mut BindTables) -> Result<()> {
    REQUEST.with(|cell| -> Result<()> {
        ensure!(cell.borrow().is_none(), "nested frame-row producer");
        cell.replace(Some(Request { image, output: None }));
        Ok(())
    })?;
    // SAFETY: staged 02349DCC invokes this no-argument CPU writer in
    // main-view worker TLS. Its tail reaches the checked pair installer.
    unsafe {
        let update: unsafe extern "sysv64" fn() = std::mem::transmute(mem.global(0x0093_9FE0));
        update();
    }
    let request = REQUEST.with(RefCell::take).context("lost frame-row scope")?;
    tables.mark_frame_dirty();
    for (id, value) in request.output.context("no top-down publication from 00939FE0")?? {
        tables.bind(Route::Graphics, SlotClass::C0, id, value)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unrelated_callers_replay_both_branches() {
        assert_eq!(skylinevice_top_down_pair(0, 0), 0);
        assert_eq!(skylinevice_top_down_pair(0, 0x10000), 0);
    }
}
