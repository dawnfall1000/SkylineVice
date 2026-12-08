//! Native realizations of the seven existing A9–AA transient backing records.

use sv_vkcore::vk_device::with_startup_device;
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_transient_transition::TransientViews;
use crate::startup_output::startup_transient_transition::publish_transient_texture;
use crate::startup_output::startup_transient_transition::retire_transient_texture;
use sv_vkcore::startup_targets::{SceneAttachment, TitleAttachmentDesc};
use sv_vkcore::vk_targets::StartupClear;
use crate::startup_prim_keyedtarget::{TextureRecipe, create_texture};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

static BANK_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TransientA9AaBankRva") + 0x10000);
const FIRST_PASS: u16 = 0xa9;
const LAST_PASS: u16 = 0xaa;
#[cfg(test)]
const FIRST_ID: u16 = 0x0c;
const COUNT: usize = 7;

struct Bank {
    image: usize,
    published: [Option<usize>; COUNT],
}

static BANK: Mutex<Option<Bank>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_transient_a9_aa_native: AtomicU8 = AtomicU8::new(0);

unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { (base as *const u8).add(offset).cast::<T>().read_unaligned() }
}

struct StockTexture {
    backing: usize,
    description: TitleAttachmentDesc,
}

/// # Safety
/// The byte-checked bridge lends this bank after the complete original build.
/// The bank and all published wrapper, backing and planner-node spans must
/// remain readable until this synchronous bridge returns.
unsafe fn inspect_bank(bank: usize) -> Result<[StockTexture; COUNT]> {
    let state = unsafe { read::<u32>(bank, 0) };
    if state != 0xff {
        sv_core::startup_guard_log::observe_once("A9–AA bank state", u64::from(state), || {
            format!("A9–AA bank state word {state:#x} (retail 0xFF); published from its live members")
        });
    }
    let mut stocks = Vec::with_capacity(COUNT);
    for (index, slot) in (0x08..=0x38).step_by(8).enumerate() {
        let wrapper = unsafe { read::<usize>(bank, slot) };
        ensure!(
            wrapper != 0,
            "missing original A9–AA attachment at +{slot:#x}"
        );
        let backing = unsafe { read::<usize>(wrapper, 8) };
        // The registry ID is a free-list index (01BCB3A0), not a fixed slot:
        // require a real nonzero ID that no earlier bank member carries.
        let id = if backing == 0 { 0 } else { unsafe { read::<u16>(backing, 0x12) } };
        ensure!(
            backing != 0
                && unsafe { read::<u16>(backing, 0x10) } == 0x0981
                && id != 0
                && stocks
                    .iter()
                    .all(|known: &StockTexture| unsafe { read::<u16>(known.backing, 0x12) } != id),
            "unexpected original A9–AA backing for ID {id:#x}"
        );
        let link = unsafe { read::<usize>(backing, 0x30) };
        ensure!(link & 7 == 0, "unexpected A9–AA planner link");
        let node = link
            .checked_sub(0x18)
            .context("missing A9–AA planner node")?;
        ensure!(
            unsafe { read::<usize>(node, 0x10) } == backing
                && unsafe { read::<u32>(node, 0x20) } == u32::from(FIRST_PASS)
                && unsafe { read::<u32>(node, 0x24) } == u32::from(LAST_PASS),
            "A9–AA planner node does not own the original backing"
        );

        let derived = index >= 2;
        if derived {
            let sampled = unsafe { read::<usize>(bank, 0x40 + 8 * (index - 2)) };
            if sampled == 0 || unsafe { read::<usize>(sampled, 8) } != backing {
                sv_core::startup_guard_log::observe_once("A9–AA sampled view", index as u64, || {
                    format!("A9–AA record {index} sampled view {sampled:#x} does not share backing {id:#x}; native views follow the backing")
                });
            }
        }
        let extent = vk::Extent2D {
            width: u32::from(unsafe { read::<u16>(backing, 0x38) }),
            height: u32::from(unsafe { read::<u16>(backing, 0x3a) }),
        };
        let description = TitleAttachmentDesc {
            extent,
            layers: unsafe { read::<u16>(backing, 0x3c) },
            kind: unsafe { read::<u8>(backing, 0x3e) },
            format: unsafe { read::<u8>(backing, 0x3f) },
            layout_request: 0xff,
            sample_mode: unsafe { read::<u8>(backing, 0x41) },
            mip_levels: unsafe { read::<u8>(backing, 0x42) },
            options: unsafe { read::<u16>(backing, 0x43) },
            option_byte: unsafe { read::<u8>(backing, 0x45) },
            usage_flags: if derived { 0xa8 } else { 0x28 },
            clear: StartupClear::Color([0.0; 4]),
        };
        // The native texture is realized from this live description (TextureRecipe below).
        ensure!(extent.width != 0 && extent.height != 0, "empty A9–AA attachment at record {index}");
        if !(description.layers == 1
            && description.kind == 1
            && description.format == 0x1a
            && description.sample_mode == 0
            && description.mip_levels == 1
            && description.options == 0
            && description.option_byte == if derived { 0x10 } else { 0 })
        {
            sv_core::startup_guard_log::observe_once("A9–AA attachment description", index as u64, || {
                format!("A9–AA record {index} description {description:?} differs from the retail recipe; realized as described")
            });
        }
        stocks.push(StockTexture {
            backing,
            description,
        });
    }
    let source = stocks[0].description.extent;
    for (index, stock) in stocks.iter().enumerate() {
        let shift = index.saturating_sub(1);
        let expected = vk::Extent2D { width: source.width >> shift, height: source.height >> shift };
        if stock.description.extent != expected {
            let actual = stock.description.extent;
            sv_core::startup_guard_log::observe_once("A9–AA geometry", index as u64, || {
                format!("A9–AA record {index} is {actual:?}, the pyramid step is {expected:?}; realized as described")
            });
        }
    }
    stocks
        .try_into()
        .map_err(|_| anyhow::anyhow!("incomplete A9–AA bank"))
}

fn retire_bank(bank: &mut Bank) -> Result<()> {
    for slot in &mut bank.published {
        if let Some(backing) = *slot {
            retire_transient_texture(bank.image as *const u8, backing)?;
            *slot = None;
        }
    }
    Ok(())
}

/// # Safety
/// Checked common builder exit at ELF 040C3EF8, after seven stock outputs.
/// Returns 0 for an unrelated bank, 1 to replay the original cookie load, and
/// 2 to guard. The original guest pointers are left entirely stock-owned.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_transient_a9_aa(
    image: *const u8,
    bank: usize,
) -> u32 {
    effect_bridge_result("publish A9–AA transient bank", || {
        ensure!(!image.is_null(), "missing A9–AA mapped image");
        if image.addr().checked_add((*BANK_RVA)) != Some(bank) {
            return Ok(0);
        }
        let mut current = BANK.lock().ok().context("A9–AA bank lock poisoned")?;
        let stocks = unsafe { inspect_bank(bank)? };
        if let Some(mut previous) = current.take() {
            // A rebuild before the reset edge: drop the previous lookups; recordings keep their leases.
            sv_core::startup_guard_log::observe_once("A9–AA replacement before retirement", 0, || {
                "A9–AA bank rebuilt before retirement; previous native bank retired".into()
            });
            skylinevice_transient_a9_aa_native.store(0, Ordering::Release);
            retire_bank(&mut previous)?;
        }
        let mode = unsafe { image.add((sv_core::sym!("RetailTransientRendererMode") + 0x10000)).read() };
        if mode != 0 {
            // Mode-one rebuilds publish fresh native textures; previous contents are not carried over.
            sv_core::startup_guard_log::observe_once("A9–AA alternate-mode rebuild", u64::from(mode), || {
                format!("A9–AA bank built in transient mode {mode}; native textures published")
            });
        }
        // Keep the bank's all-or-nothing publication and stock aliases. Both
        // it and the generic entry owner now realize the same keyed recipe;
        // the five 0xA8 pyramid members also expose their storage views.
        let resources = with_startup_device(|instance, physical, device| {
            stocks
                .iter()
                .map(|stock| {
                    let desc = stock.description;
                    let recipe = TextureRecipe {
                        width: desc.extent.width,
                        height: desc.extent.height,
                        depth_or_layers: desc.layers.into(),
                        dimension: desc.kind,
                        engine_format: desc.format,
                        mips: desc.mip_levels.into(),
                        usage: u16::try_from(desc.usage_flags)?,
                    };
                    unsafe { create_texture(instance, physical, device, &recipe) }.map(Arc::new)
                })
                .collect::<Result<Vec<_>>>()
        })?;
        let mut publication = Bank {
            image: image.addr(),
            published: [None; COUNT],
        };
        for (index, (stock, owner)) in stocks.iter().zip(resources).enumerate() {
            let (handle, binding) = owner.binding();
            let views = TransientViews {
                sampled: binding.sampled,
                storage: binding.storage,
                attachment: binding.attachment,
            };
            let registration = unsafe {
                publish_transient_texture(
                    image,
                    stock.backing,
                    FIRST_PASS,
                    LAST_PASS,
                    handle,
                    views,
                    owner,
                )
            };
            if let Err(error) = registration {
                if let Err(retirement) = retire_bank(&mut publication) {
                    *current = Some(publication);
                    return Err(
                        error.context(format!("A9–AA publication rollback failed: {retirement:#}"))
                    );
                }
                return Err(error);
            }
            publication.published[index] = Some(stock.backing);
        }
        *current = Some(publication);
        skylinevice_transient_a9_aa_native.store(1, Ordering::Release);
        let extent = stocks[0].description.extent;
        eprintln!(
            "SkylineVice retained A9–AA transient 0C–12 at {}x{}",
            extent.width, extent.height
        );
        Ok(1)
    })
    .unwrap_or(2)
}

/// The stock bank reset still executes after dropping each native lookup.
/// Recorded work must retain its planner lease through GPU completion.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_transient_a9_aa(image: *const u8, bank: usize) -> u32 {
    effect_bridge_result("retire A9–AA transient bank", || {
        if image.addr().checked_add((*BANK_RVA)) != Some(bank) {
            return Ok(0);
        }
        let mut current = BANK.lock().ok().context("A9–AA bank lock poisoned")?;
        if let Some(owner) = current.as_mut() {
            retire_bank(owner)?;
            current.take();
            skylinevice_transient_a9_aa_native.store(0, Ordering::Release);
        }
        Ok(1)
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write<T>(base: *mut usize, offset: usize, value: T) {
        unsafe {
            base.cast::<u8>()
                .add(offset)
                .cast::<T>()
                .write_unaligned(value)
        };
    }

    #[test]
    fn original_bank_requires_each_view_geometry_and_lifetime() {
        let mut bank = [0_usize; 20];
        let mut attachments = [[0_usize; 2]; COUNT];
        let mut sampled = [[0_usize; 2]; COUNT - 2];
        let mut backings = [[0_usize; 16]; COUNT];
        let mut nodes = [[0_usize; 6]; COUNT];
        write(bank.as_mut_ptr(), 0, 0xff_u32);
        for index in 0..COUNT {
            let backing = backings[index].as_mut_ptr();
            let node = nodes[index].as_mut_ptr();
            let attachment = attachments[index].as_mut_ptr();
            let shift = index.saturating_sub(1);
            write(bank.as_mut_ptr(), 8 + index * 8, attachment.addr());
            write(attachment, 8, backing.addr());
            write(backing, 0x10, [0x0981_u16, FIRST_ID + index as u16]);
            write(backing, 0x30, node.addr() + 0x18);
            write(backing, 0x38, [1280_u16 >> shift, 720 >> shift, 1]);
            write(
                backing,
                0x3e,
                [1_u8, 0x1a, 5, 0, 1, 0, 0, if index < 2 { 0 } else { 0x10 }],
            );
            write(node, 0x10, backing.addr());
            write(node, 0x20, [u32::from(FIRST_PASS), u32::from(LAST_PASS)]);
            if index >= 2 {
                let view = sampled[index - 2].as_mut_ptr();
                write(bank.as_mut_ptr(), 0x40 + (index - 2) * 8, view.addr());
                write(view, 8, backing.addr());
            }
        }
        let address = bank.as_ptr().addr();
        let original = unsafe { inspect_bank(address) }.unwrap();
        assert_eq!(
            original[6].description.extent,
            vk::Extent2D {
                width: 40,
                height: 22
            }
        );
        write(nodes[0].as_mut_ptr(), 0x24, u32::from(FIRST_PASS));
        assert!(unsafe { inspect_bank(address) }.is_err());
        write(nodes[0].as_mut_ptr(), 0x24, u32::from(LAST_PASS));
        // r126: a foreign sampled view and a non-pyramid geometry are observed, not refused;
        // the native textures follow the live backing descriptions.
        write(sampled[0].as_mut_ptr(), 8, backings[3].as_ptr().addr());
        assert!(unsafe { inspect_bank(address) }.is_ok());
        write(sampled[0].as_mut_ptr(), 8, backings[2].as_ptr().addr());
        write(backings[6].as_mut_ptr(), 0x3a, 23_u16);
        let admitted = unsafe { inspect_bank(address) }.unwrap();
        assert_eq!(admitted[6].description.extent, vk::Extent2D { width: 40, height: 23 });
    }
}
