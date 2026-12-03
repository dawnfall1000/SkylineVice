//! Immutable pipeline bank for `ambient_map/AmbientMapTechnique` (02D75910
//! arm). Mount-time inputs are the seven verified FXDB programs and their
//! fixed interfaces. The engine's runtime pass/shape gates still select a
//! variant and populate fresh descriptor sets; this is not arm admission.

use super::{
    ComputeExecutable, EffectReadiness, LowerOptions, SKY_SPECS, compile_classify, compile_clear,
    resolve, sky,
};
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::{Arc, Mutex};

pub(super) struct Bank {
    image: usize,
    device: vk::Device,
    pub(super) clear: Arc<ComputeExecutable>,
    pub(super) classify: [Arc<ComputeExecutable>; 2],
    sky: [Arc<sky::SkyExecutable>; 4],
}

static PREPARED: Mutex<Option<Arc<Bank>>> = Mutex::new(None);

fn sky_slot(pass: u8) -> Result<usize> {
    usize::from(pass)
        .checked_sub(10)
        .filter(|&slot| slot < SKY_SPECS.len())
        .with_context(|| format!("no SkyClassified lowering for pass {pass}"))
}

impl Bank {
    pub(super) fn sky_pass(&self, pass: u8) -> Result<Arc<sky::SkyExecutable>> {
        Ok(Arc::clone(&self.sky[sky_slot(pass)?]))
    }

    unsafe fn build(image: usize, device: &Device, readiness: &EffectReadiness) -> Result<Self> {
        let programs = resolve(readiness)?;
        let sky_programs = sky::resolve_sky(readiness)?;
        let clear = unsafe { compile_clear(device, &programs)? };
        let classify = [
            unsafe { compile_classify(device, &programs, 1)? },
            unsafe { compile_classify(device, &programs, 2)? },
        ];
        let mut built = Vec::with_capacity(SKY_SPECS.len());
        for (spec, code) in SKY_SPECS.iter().zip(sky_programs.code) {
            built.push(unsafe {
                sky::SkyExecutable::new(device, spec, code, LowerOptions::default(), false)?
            });
        }
        Ok(Self {
            image,
            device: device.handle(),
            clear,
            classify,
            sky: built.try_into().ok().context("incomplete SkyClassified bank")?,
        })
    }
}

/// The mount caller must not hold its archive lock here. Retire under the
/// same device lifetime guard after the recordings are idle.
pub(crate) fn prepare(image: usize, readiness: &EffectReadiness) -> Result<()> {
    crate::vk_device::with_startup_device(|_, _, device| {
        let bank = Arc::new(unsafe { Bank::build(image, device, readiness)? });
        let mut slot = PREPARED.lock().ok().context("ambient pipeline bank poisoned")?;
        ensure!(slot.is_none(), "ambient pipeline bank already prebuilt");
        *slot = Some(bank);
        Ok(())
    })
}

/// `device` is from the caller's current renderer-pool guard. A cold bank is
/// an explicit failure for an admitted native recorder, never a lazy compile.
pub(super) fn lookup(image: usize, device: &Device) -> Result<Arc<Bank>> {
    let bank = PREPARED.lock().ok().context("ambient pipeline bank poisoned")?;
    let bank = bank.as_ref().context("ambient pipeline bank was not prebuilt")?;
    ensure!(bank.image == image && bank.device == device.handle(), "ambient pipeline bank has another owner");
    Ok(Arc::clone(bank))
}

pub(crate) fn retire_device() -> bool {
    let previous = PREPARED.lock().unwrap_or_else(|error| error.into_inner()).take();
    previous.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sky_pass_selection_does_not_alias_unlowered_programs() {
        for (slot, spec) in SKY_SPECS.iter().enumerate() {
            assert_eq!(sky_slot(spec.pass as u8).unwrap(), slot);
        }
        for pass in [0, 7, 9, 14, u8::MAX] {
            assert!(sky_slot(pass).is_err());
        }
    }
}
