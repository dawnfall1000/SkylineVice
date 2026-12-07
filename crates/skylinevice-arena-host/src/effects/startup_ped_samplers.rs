//! Device-owned sampler cache for the four row 180 ped material selections.

use crate::startup_guard_log::effect_bridge_result;
use crate::renderer_resources::with_startup_ped_sampler_bank;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::collections::BTreeSet;

fn stock_descriptor_backing() -> usize {
    sv_core::sym!("SamplerDescriptorCpuTable") + 0x10000
}
fn ped_owner() -> usize {
    sv_core::sym!("PedSamplersPedOwner") + 0x10000
}
const FIELD_OFFSETS: [usize; 4] = [0x38, 0x3c, 0x40, 0x44];
const FIRST_KEY: [u8; 36] = [
    0, 1, 1, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0x40, 0x41,
];

pub(crate) struct PedSamplerBank {
    device: Device,
    samplers: [vk::Sampler; FIELD_OFFSETS.len()],
    receivers: BTreeSet<(usize, usize)>,
}

impl Drop for PedSamplerBank {
    fn drop(&mut self) {
        for sampler in self.samplers {
            if sampler != vk::Sampler::null() {
                unsafe { self.device.destroy_sampler(sampler, None) };
            }
        }
    }
}

impl PedSamplerBank {
    fn create(device: &Device, first: [u8; 36]) -> Result<Self> {
        let mut bank = Self {
            device: device.clone(),
            samplers: [vk::Sampler::null(); FIELD_OFFSETS.len()],
            receivers: BTreeSet::new(),
        };
        let mut variants = [first; FIELD_OFFSETS.len()];
        // 0418A77C, 0418A783, 0418A7A6 and 0418A7CC mutate this same scratch.
        variants[1][1] = 4;
        variants[1][0xa] = 0x15;
        variants[2] = variants[1];
        variants[2][1..3].copy_from_slice(&[1, 4]);
        variants[3] = variants[2];
        variants[3][1] = 4;

        for (index, key) in variants.iter().enumerate() {
            let linear = key[0xa] == 0x15;
            let filter = if linear {
                vk::Filter::LINEAR
            } else {
                vk::Filter::NEAREST
            };
            let mipmap = if linear {
                vk::SamplerMipmapMode::LINEAR
            } else {
                vk::SamplerMipmapMode::NEAREST
            };
            // Packer 0394D435 maps authored axis 1 to repeat and 4 to hardware
            // clamp-to-border (mode 6). Key W is repeat and the border is black.
            let address = |axis| {
                if axis == 4 {
                    vk::SamplerAddressMode::CLAMP_TO_BORDER
                } else {
                    vk::SamplerAddressMode::REPEAT
                }
            };
            let info = vk::SamplerCreateInfo::default()
                .min_filter(filter)
                .mag_filter(filter)
                .mipmap_mode(mipmap)
                .address_mode_u(address(key[1]))
                .address_mode_v(address(key[2]))
                .address_mode_w(address(key[3]))
                .border_color(vk::BorderColor::FLOAT_TRANSPARENT_BLACK)
                .compare_op(vk::CompareOp::NEVER)
                // The pinned decode limits point/no-mip to one fixed-point
                // unit. The authored tail float 12.0 has no effect on LOD.
                .max_lod(if linear { 4095.0 / 256.0 } else { 1.0 / 256.0 });
            bank.samplers[index] =
                unsafe { device.create_sampler(&info, None) }.with_context(|| {
                    format!("create ped sampler for owner +0x{:x}", FIELD_OFFSETS[index])
                })?;
        }
        Ok(bank)
    }
}

/// Retain the selected device sampler through the typed descriptor writer.
/// The callback must use this renderer device and avoid reentering its pool.
/// Receiver retirement leaves cached handles valid until device idle.
#[expect(
    dead_code,
    reason = "selected stock record producers are currently guarded"
)]
pub(crate) fn with_startup_ped_sampler<T>(
    image: usize,
    receiver: usize,
    field_offset: usize,
    view: vk::ImageView,
    layout: vk::ImageLayout,
    write: impl FnOnce(&Device, vk::DescriptorImageInfo) -> Result<T>,
) -> Result<T> {
    let index = FIELD_OFFSETS
        .iter()
        .position(|&offset| offset == field_offset)
        .context("unknown ped sampler field")?;
    ensure!(
        view != vk::ImageView::null(),
        "missing ped sampled image view"
    );
    with_startup_ped_sampler_bank(|device, bank| {
        let bank = bank.as_ref().context("missing ped sampler bank")?;
        ensure!(
            bank.receivers.contains(&(image, receiver)),
            "retired ped sampler receiver"
        );
        write(
            device,
            vk::DescriptorImageInfo::default()
                .sampler(bank.samplers[index])
                .image_view(view)
                .image_layout(layout),
        )
    })?
    .context("missing ped sampler device")
}

/// # Safety
/// The pinned constructor has initialized the first 36-byte key at the
/// checked call site and still owns the live receiver. No guest slot is written.
/// 0 runs the stock interner, 1 publishes all four samplers, 2 diagnoses failure.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_ped_samplers(
    image: *const u8,
    receiver: usize,
    key: *const [u8; 36],
) -> u32 {
    effect_bridge_result("row 180 ped samplers", || {
        ensure!(
            !image.is_null() && receiver != 0 && !key.is_null(),
            "missing ped sampler inputs"
        );
        let backing = unsafe {
            image
                .add(stock_descriptor_backing())
                .cast::<usize>()
                .read_unaligned()
        };
        if backing != 0 {
            return Ok(0);
        }
        let key = unsafe { key.read() };
        ensure!(key == FIRST_KEY, "unexpected first ped sampler key");
        with_startup_ped_sampler_bank(|device, bank| {
            if bank.is_none() {
                *bank = Some(PedSamplerBank::create(device, key)?);
            }
            let bank = bank.as_mut().context("missing created ped sampler bank")?;
            if bank.receivers.insert((image.addr(), receiver)) {
                eprintln!("SkylineVice retained four ped samplers for receiver {receiver:#x}");
            }
            Ok(1)
        })?
        .context("missing renderer for ped sampler publication")
    })
    .unwrap_or(2)
}

/// # Safety
/// The checked consumers pass the mapped image and the exact selected field
/// address. Return 1 only for a native receiver's four sampler slots.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_check_startup_ped_sampler_field(
    image: *const u8,
    address: usize,
) -> u32 {
    effect_bridge_result("row 180 ped sampler field", || {
        ensure!(!image.is_null(), "missing ped sampler image");
        let receiver = unsafe { image.add(ped_owner()).cast::<usize>().read_unaligned() };
        if receiver == 0
            || !address
                .checked_sub(receiver)
                .is_some_and(|offset| FIELD_OFFSETS.contains(&offset))
        {
            return Ok(0);
        }
        Ok(with_startup_ped_sampler_bank(|_, bank| {
            Ok(u32::from(bank.as_ref().is_some_and(|bank| {
                bank.receivers.contains(&(image.addr(), receiver))
            })))
        })?
        .unwrap_or(0))
    })
    .unwrap_or(2)
}

/// The stock caller still destroys all CPU contents and frees the receiver.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_ped_samplers(
    image: usize,
    receiver: usize,
) -> u32 {
    effect_bridge_result("retire row 180 ped samplers", || {
        Ok(with_startup_ped_sampler_bank(|_, bank| {
            Ok(u32::from(bank.as_mut().is_some_and(|bank| {
                bank.receivers.remove(&(image, receiver))
            })))
        })?
        .unwrap_or(0))
    })
    .unwrap_or(2)
}
