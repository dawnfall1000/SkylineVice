//! 039505EC publishes stock two-lane shells. Capture an alias identity at
//! selection, then lease its current allocation only if a draw consumes it.

use anyhow::{Context, Result};
use sv_prim::startup_prim_misc;
use crate::startup_reader_draws::BufferSlice;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PostDefaultRoot {
    First,
    Second,
    Third,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PostDefaultRootLayout {
    pub count: u32,
    pub stride: u32,
}

impl PostDefaultRootLayout {
    pub fn byte_len(self) -> usize {
        (self.count * self.stride) as usize
    }
}

impl PostDefaultRoot {
    pub fn layout(self) -> PostDefaultRootLayout {
        let (count, stride) = match self {
            Self::First => (1, 0x800),
            Self::Second => (1, 0x140),
            Self::Third => (3, 0xb4),
        };
        PostDefaultRootLayout { count, stride }
    }
}

// Only the title's selected serial chooses a lane. The native command bank
// and the swapchain have independent rotations.
fn root_lane(engine_serial: u32) -> usize {
    (engine_serial & 1) as usize
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Selection {
    child: usize,
    aux: usize,
    generation: u64,
}

#[derive(Clone)]
pub(crate) struct PostDefaultRoots {
    image: usize,
    serial_cell: usize,
    selected: [Option<Selection>; 3],
}

impl PostDefaultRoot {
    fn slot(self) -> usize {
        match self {
            Self::First => sv_core::sym!("RetailFirstPostDefaultRootSlot"),
            Self::Second => sv_core::sym!("RetailSecondPostDefaultRootSlot"),
            Self::Third => sv_core::sym!("RetailThirdPostDefaultRootSlot"),
        }
    }
}

/// # Safety
/// The present shell and non-null children are live title objects.
unsafe fn selected_child(shell: usize, serial: u32) -> Option<(usize, usize)> {
    if shell == 0 {
        return None;
    }
    let child = unsafe { (shell as *const usize).add(root_lane(serial)).read_unaligned() };
    if child == 0 {
        return None;
    }
    let aux = unsafe { ((child + 0x28) as *const usize).read_unaligned() };
    (aux != 0).then_some((child, aux))
}

impl PostDefaultRoots {
    /// # Safety
    /// Called after the stock constructors publish their shells and before
    /// the first frame writer. The second bank already has a stock seed.
    pub(crate) unsafe fn initialize_padding(image: usize) -> Result<()> {
        startup_prim_misc::with_owner(image, |owner| {
            for root in [PostDefaultRoot::First, PostDefaultRoot::Third] {
                let slot = image + 0x10000 + root.slot();
                let shell = unsafe { (slot as *const usize).read_unaligned() };
                for serial in 0..2 {
                    if let Some((child, _)) = unsafe { selected_child(shell, serial) } {
                        unsafe { owner.initialize_lane_padding(child, root.layout().byte_len() as u64) };
                    }
                }
            }
            Ok(())
        })?;
        Ok(())
    }

    /// # Safety
    /// The frame holds the mapped image, serial cell and stock shell slots
    /// live through subsequent phase selections on this worker.
    pub(crate) unsafe fn select(image: usize, serial_cell: usize, serial: u32) -> Self {
        let mut roots = Self { image, serial_cell, selected: [None; 3] };
        for root in [PostDefaultRoot::First, PostDefaultRoot::Second, PostDefaultRoot::Third] {
            roots.selected[root as usize] = roots.capture(root, serial);
        }
        roots
    }

    fn capture(&self, root: PostDefaultRoot, serial: u32) -> Option<Selection> {
        // SAFETY: the title owns the shells for the frame. Never dereference
        // a saved child when drawing, since teardown can retire its alias.
        let slot = self.image + 0x10000 + root.slot();
        let shell = unsafe { (slot as *const usize).read_unaligned() };
        let (child, aux) = unsafe { selected_child(shell, serial) }?;
        let generation = startup_prim_misc::live_descriptor(self.image, aux).ok()??.generation;
        Some(Selection { child, aux, generation })
    }

    pub(crate) fn reselect(&mut self, root: PostDefaultRoot) {
        // SAFETY: the address is the verified serial cell from frame selection.
        let serial = unsafe { ((self.image + self.serial_cell) as *const u32).read_unaligned() };
        self.selected[root as usize] = self.capture(root, serial);
    }

    pub(crate) fn binding(&self, root: PostDefaultRoot) -> Result<BufferSlice> {
        let selection = self.selected[root as usize]
            .with_context(|| format!("{root:?} rotating root has no selected native lane"))?;
        let layout = root.layout();
        let range = layout.byte_len() as u64;
        let lease = startup_prim_misc::with_owner(self.image, |owner| {
            owner.structured_lane(selection.child, selection.aux, selection.generation, layout.stride, range)
        })?.context("rotating root owner retired")?;
        Ok(BufferSlice { buffer: lease.handle(), offset: 0, range, lease })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotating_root_lifetime_uses_selected_stock_child_and_auxiliary() {
        let mut children = [[0usize; 8]; 2];
        children[0][5] = 0x1000;
        children[1][5] = 0x2000;
        let lanes = children.each_ref().map(|lane| lane.as_ptr() as usize);
        let shell = lanes.as_ptr() as usize;
        assert_eq!(unsafe { selected_child(shell, 2) }, Some((lanes[0], 0x1000)));
        assert_eq!(unsafe { selected_child(shell, u32::MAX) }, Some((lanes[1], 0x2000)));
        assert_eq!(unsafe { selected_child(0, 0) }, None);
        let partial = [lanes[0], 0];
        assert_eq!(unsafe { selected_child(partial.as_ptr() as usize, 1) }, None);
    }

    #[test]
    fn rotating_root_lifetime_exposes_logical_ranges_only() {
        use PostDefaultRoot::*;
        assert_eq!([First, Second, Third].map(|root| root.layout().byte_len()), [0x800, 0x140, 0x21c]);
    }
}
