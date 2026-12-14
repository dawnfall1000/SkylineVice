//! Mode-two particle deferred renderer completion labels.
//!
//! The 0x200 x 0x10 particle bank (02F38ACA) is no longer cut: stock
//! 02F3FB60 builds its lanes through the shared bank-ring owners
//! (`startup_bank_ring` -> `startup_prim_misc`), and the 0133E600 maps and
//! readers run stock over them.

use crate::startup_guard_log::effect_bridge_result;
use crate::startup_lod_resources::LodMarkerRecipe as CompletionRecipe;
use crate::startup_reader_chokes::{Lease, Recording};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use sv_frame::FrameGeneration;

const PAIR_RVAS: [usize; 2] = [0x0cdd_79d0, 0x0cdd_79d8];
const MARKERS: [(u32, u32, u32); 4] = [
    (0x749a_dac4, 1, 2),
    (0xd91c_3cb8, 2, 1),
    (0xf8dc_d913, 1, 2),
    (0x510b_174e, 2, 1),
];

// 08212225 publishes the second marker in the first pair. It establishes
// command order for 0821259A within one primary, before queue submission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Receipt {
    key: FrameGeneration,
    command: vk::CommandBuffer,
}

impl Receipt {
    fn new(key: Option<FrameGeneration>, command: vk::CommandBuffer) -> Result<Self> {
        ensure!(
            command != vk::CommandBuffer::null(),
            "missing particle primary"
        );
        Ok(Self {
            key: key.context("missing particle frame generation")?,
            command,
        })
    }
}

struct Particles {
    image: usize,
    pairs: [Option<usize>; 2],
    markers: [Option<Arc<CompletionRecipe>>; MARKERS.len()],
    prerender: Option<Receipt>,
}

impl Particles {
    fn new(image: usize) -> Self {
        Self {
            image,
            pairs: [None, None],
            markers: std::array::from_fn(|_| None),
            prerender: None,
        }
    }

    fn marker(&self, image: usize, pair: usize) -> Result<&Arc<CompletionRecipe>> {
        ensure!(
            self.image == image && self.pairs[0] == Some(pair),
            "particle prerender marker owner changed for {image:#x} pair {pair:#x}"
        );
        let marker = self.markers[1]
            .as_ref()
            .context("missing particle prerender marker")?;
        ensure!(
            (
                marker.name_hash,
                u32::from(marker.kind),
                u32::from(marker.policy)
            ) == MARKERS[1],
            "unexpected particle prerender marker recipe"
        );
        Ok(marker)
    }

    fn publish(
        &mut self,
        image: usize,
        pair: usize,
        receipt: Receipt,
        retain: &mut dyn FnMut(Lease) -> Result<()>,
    ) -> Result<()> {
        retain(self.marker(image, pair)?.clone())?;
        self.prerender = Some(receipt);
        Ok(())
    }

    fn require(&self, image: usize, pair: usize, receipt: Receipt) -> Result<()> {
        self.marker(image, pair)?;
        ensure!(
            self.prerender == Some(receipt),
            "particle prerender dependency D91C3CB8 expected {receipt:?}, recorded {:?}",
            self.prerender
        );
        Ok(())
    }
}

static PARTICLES: Mutex<Option<Particles>> = Mutex::new(None);

pub(crate) fn publish(image: usize, pair: usize, rec: &mut Recording<'_>) -> Result<()> {
    let receipt = Receipt::new(rec.key, rec.command)?;
    PARTICLES
        .lock()
        .ok()
        .context("particle resource lock poisoned")?
        .as_mut()
        .context("missing particle marker owner")?
        .publish(image, pair, receipt, rec.retain)
}

pub(crate) fn require(image: usize, pair: usize, rec: &mut Recording<'_>) -> Result<()> {
    let receipt = Receipt::new(rec.key, rec.command)?;
    PARTICLES
        .lock()
        .ok()
        .context("particle resource lock poisoned")?
        .as_ref()
        .context("missing particle marker owner")?
        .require(image, pair, receipt)
}

/// Bits 0 through 3 identify the four independently registered labels.
#[unsafe(no_mangle)]
pub static skylinevice_startup_mode_two_particle_marker_mask: AtomicU8 = AtomicU8::new(0);

/// Returns 1 on publication or 2 for an invalid producer. The original CPU
/// allocation owns each pair. A label's actual GPU completion state is
/// created by the recording producer when that label is finally used.
///
/// # Safety
/// Only the four opcode-checked callers 02F38B63/B7E/B9C/BB7 may invoke this
/// with the mapped image and the original readable RDI pair cell.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_mode_two_particle_marker(
    image: *const u8,
    cell: *const *const u8,
    hash: u32,
    kind: u32,
    policy: u32,
) -> u32 {
    effect_bridge_result("startup particle completion label", || {
        ensure!(
            !image.is_null() && !cell.is_null(),
            "missing particle completion label owner"
        );
        let index = MARKERS
            .iter()
            .position(|&recipe| recipe == (hash, kind, policy))
            .context("unexpected particle completion label recipe")?;
        let pair_index = index / 2;
        let pair = unsafe {
            image
                .add(PAIR_RVAS[pair_index])
                .cast::<*const *const u8>()
                .read_unaligned()
        };
        ensure!(
            !pair.is_null(),
            "original particle completion label pair is missing"
        );
        ensure!(
            unsafe { pair.add(index % 2) } == cell,
            "particle completion label cell lacks original ownership"
        );
        ensure!(
            unsafe { pair.read_unaligned().is_null() && pair.add(1).read_unaligned().is_null() },
            "particle completion label pair has legacy children"
        );

        let mut active = PARTICLES
            .lock()
            .ok()
            .context("particle resource lock poisoned")?;
        let owner = active.get_or_insert_with(|| Particles::new(image.addr()));
        ensure!(
            owner.image == image.addr()
                && owner.markers[index].is_none()
                && (index == 0 || owner.markers[index - 1].is_some()),
            "particle completion labels arrived out of order or with a different image"
        );
        ensure!(
            owner.pairs[pair_index].is_none_or(|address| address == pair.addr())
                && owner.pairs[1 - pair_index] != Some(pair.addr()),
            "particle completion label pair identity changed"
        );
        owner.pairs[pair_index] = Some(pair.addr());
        owner.markers[index] = Some(Arc::new(CompletionRecipe {
            name_hash: hash,
            kind: kind as u8,
            policy: policy as u8,
        }));
        skylinevice_startup_mode_two_particle_marker_mask.fetch_or(1 << index, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// At 081E3C1B, before stock bank and pair cleanup (labels only). Returns 0 (stock), 1
/// (retired), or 2 (identity mismatch). Outstanding work retains its leases.
///
/// # Safety
/// The owner's mapped image and its original pointer cells must remain valid.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_mode_two_particles(
    image: *const u8,
) -> u32 {
    effect_bridge_result("startup particle resource retirement", || {
        let mut active = PARTICLES
            .lock()
            .ok()
            .context("particle resource lock poisoned")?;
        let Some(owner) = active.as_ref() else {
            return Ok(0);
        };
        ensure!(
            image.addr() == owner.image,
            "particle retirement image changed"
        );
        let read_root = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        ensure!(
            owner
                .pairs
                .iter()
                .zip(PAIR_RVAS)
                .all(|(pair, rva)| pair.is_none_or(|address| read_root(rva) == address)),
            "particle retirement shell identity changed"
        );
        skylinevice_startup_mode_two_particle_marker_mask.store(0, Ordering::Release);
        let retired = active.take();
        drop(active);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    const IMAGE: usize = 0x900000000;
    const PAIR: usize = 0x12340000;

    fn owner() -> Particles {
        let mut owner = Particles::new(IMAGE);
        owner.pairs = [Some(PAIR), Some(PAIR + 16)];
        owner.markers[1] = Some(Arc::new(CompletionRecipe {
            name_hash: 0xd91c_3cb8,
            kind: 2,
            policy: 1,
        }));
        owner
    }

    #[test]
    fn prerender_receipt_matches_full_generation_primary_and_pair() -> Result<()> {
        let mut owner = owner();
        let command = vk::CommandBuffer::from_raw(1);
        let key = FrameGeneration::synthetic(2, 3);
        assert!(Receipt::new(None, command).is_err());
        assert!(Receipt::new(Some(key), vk::CommandBuffer::null()).is_err());
        let receipt = Receipt::new(Some(key), command)?;
        assert!(owner.require(IMAGE, PAIR, receipt).is_err());
        let marker = Arc::downgrade(owner.markers[1].as_ref().unwrap());
        let mut leases = Vec::new();
        owner.publish(IMAGE, PAIR, receipt, &mut |lease| {
            leases.push(lease);
            Ok(())
        })?;
        owner.require(IMAGE, PAIR, receipt)?;
        owner.require(IMAGE, PAIR, receipt)?;
        assert!(owner.require(IMAGE + 1, PAIR, receipt).is_err());
        assert!(owner.require(IMAGE, PAIR + 16, receipt).is_err());
        for other in [
            Receipt {
                key: FrameGeneration::synthetic(1, 3),
                command,
            },
            Receipt {
                key: FrameGeneration::synthetic(2, 4),
                command,
            },
            Receipt {
                key,
                command: vk::CommandBuffer::from_raw(2),
            },
        ] {
            assert!(owner.require(IMAGE, PAIR, other).is_err());
        }
        drop(owner);
        assert!(marker.upgrade().is_some());
        drop(leases);
        assert!(marker.upgrade().is_none());
        Ok(())
    }

    #[test]
    fn prerender_publication_requires_registered_marker_and_retention() -> Result<()> {
        let mut owner = owner();
        let receipt = Receipt::new(
            Some(FrameGeneration::synthetic(1, 1)),
            vk::CommandBuffer::from_raw(1),
        )?;
        assert!(
            owner
                .publish(IMAGE, PAIR, receipt, &mut |_| anyhow::bail!(
                    "retention failed"
                ))
                .is_err()
        );
        assert!(owner.require(IMAGE, PAIR, receipt).is_err());
        let mut retain = |_: Lease| Ok(());
        owner.publish(IMAGE, PAIR, receipt, &mut retain)?;
        let next = Receipt {
            key: FrameGeneration::synthetic(1, 2),
            ..receipt
        };
        owner.publish(IMAGE, PAIR, next, &mut retain)?;
        assert!(owner.require(IMAGE, PAIR, receipt).is_err());
        owner.require(IMAGE, PAIR, next)?;
        owner.markers[1] = None;
        assert!(owner.require(IMAGE, PAIR, next).is_err());
        assert!(owner.publish(IMAGE, PAIR, next, &mut retain).is_err());
        Ok(())
    }
}
