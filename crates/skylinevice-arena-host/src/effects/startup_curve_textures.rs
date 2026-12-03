use crate::renderer_resources::upload_startup_default_texture;
use crate::startup_default_textures::{
    DefaultTexture, SampledDefaultTextureInput, SampledDefaultTextureShape,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::panic::{UnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

const CURVE_COUNT: usize = 26;
const TEXEL_COUNT: usize = 128;
const DESCRIPTION: [u8; 14] = [0x80, 0, 1, 0, 1, 0, 0, 0x41, 0xff, 0, 1, 0, 0, 0];

/// Native images for the title bank rooted at ELF 0x0D8270F0. The stock
/// 0x2D8-byte owner keeps both CPU function tables. Its former image slots
/// hold no native pointers. Render readers use the same ordinal in this bank.
struct CurveBank {
    title_owner: usize,
    curves: [Option<Arc<DefaultTexture>>; CURVE_COUNT],
    len: usize,
}

static CURVE_BANK: Mutex<Option<CurveBank>> = Mutex::new(None);

/// One bit per fence-complete native publication, for the guarded title
/// readers. Check the original bank identity and ordinal before reading a bit.
#[unsafe(no_mangle)]
pub static skylinevice_startup_curve_ready_mask: AtomicU32 = AtomicU32::new(0);

/// Resolve the original index selected by an engine consumer. Retain the
/// returned lease until the recording aborts or its GPU use completes.
pub(crate) fn startup_curve(owner: usize, index: usize) -> Result<Arc<DefaultTexture>> {
    let bank = CURVE_BANK
        .lock()
        .map_err(|_| anyhow::anyhow!("startup curve bank lock poisoned"))?;
    let bank = bank
        .as_ref()
        .filter(|bank| bank.title_owner == owner)
        .context("missing native startup curve owner")?;
    bank.curves
        .get(index)
        .and_then(Option::as_ref)
        .cloned()
        .with_context(|| format!("startup curve {index} is unavailable"))
}

/// Replaces the sampled-image operation at ELF 0x0408F826..0x0408F847.
/// The original function generates the samples with the actual callback for
/// the current slot before this cut. Successful native publication rejoins the
/// loop increment. A false result must stop at this producer.
///
/// # Safety
/// The boot hook has verified the original instruction bytes and bound the
/// calling convention to its current owner, slot and live stack arguments.
/// The descriptor and clear tuple are readable for 14 and 16 bytes. The
/// source record is readable for 0x25 bytes and points to a live 128-byte row.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_startup_curve(
    owner: usize,
    index: usize,
    description: *const u8,
    source: *const u8,
    clear: *const u8,
    previous: usize,
) -> bool {
    bridge(|| {
        ensure!(
            owner != 0 && index < CURVE_COUNT && previous == 0,
            "unsupported startup curve owner, index {index}, or replacement"
        );
        ensure!(
            !description.is_null() && !source.is_null() && !clear.is_null(),
            "missing startup curve {index} arguments"
        );
        let actual = unsafe { description.cast::<[u8; 14]>().read_unaligned() };
        ensure!(
            actual == DESCRIPTION,
            "startup curve {index} descriptor changed to {actual:02x?}"
        );
        ensure!(
            unsafe { clear.cast::<[u8; 16]>().read_unaligned() } == [0; 16],
            "unsupported startup curve {index} clear tuple"
        );
        let pixels = unsafe { source.cast::<*const [u8; TEXEL_COUNT]>().read_unaligned() };
        let byte_count = unsafe { source.add(8).cast::<u64>().read_unaligned() };
        let options = unsafe { source.add(0x10).cast::<[u8; 0x15]>().read_unaligned() };
        ensure!(
            !pixels.is_null() && byte_count == TEXEL_COUNT as u64 && options == [0; 0x15],
            "unsupported startup curve {index} source span or options"
        );

        let mut bank = CURVE_BANK
            .lock()
            .map_err(|_| anyhow::anyhow!("startup curve bank lock poisoned"))?;
        match bank.as_ref() {
            Some(bank) => ensure!(
                bank.title_owner == owner && bank.len == index,
                "unexpected startup curve publication for owner {owner:#x}, slot {index}"
            ),
            None => ensure!(
                index == 0,
                "missing startup curve publication for slot zero"
            ),
        }
        let mut uploaded = upload_startup_default_texture(SampledDefaultTextureInput {
            format: vk::Format::R8_UNORM,
            shape: SampledDefaultTextureShape::D1Alpha,
            extent: vk::Extent3D {
                width: TEXEL_COUNT as u32,
                height: 1,
                depth: 1,
            },
            pixels: unsafe { &*pixels },
        })
        .with_context(|| format!("upload startup curve {index}"))?
        .wait()?;
        ensure!(uploaded.len() == 1, "incorrect startup curve upload count");
        let texture = uploaded.pop().context("missing uploaded startup curve")?;
        let bank = bank.get_or_insert_with(|| CurveBank {
            title_owner: owner,
            len: 0,
            curves: [const { None }; CURVE_COUNT],
        });
        bank.curves[index] = Some(Arc::new(texture));
        bank.len += 1;
        skylinevice_startup_curve_ready_mask.fetch_or(1 << index, Ordering::Release);
        if bank.len == CURVE_COUNT {
            eprintln!(
                "SkylineVice published {CURVE_COUNT} native startup curve textures for title owner {owner:#x}"
            );
        }
        Ok(())
    })
}

/// Implements the image release run at ELF 0x044990B7..0x044992AF. This
/// detaches only the title's ownership; submitted consumers keep their leases.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_release_startup_curves(owner: usize) -> bool {
    bridge(|| {
        let retired = {
            let mut bank = CURVE_BANK
                .lock()
                .map_err(|_| anyhow::anyhow!("startup curve bank lock poisoned"))?;
            ensure!(
                bank.as_ref().is_some_and(|bank| bank.title_owner == owner),
                "startup curve release has unexpected title owner {owner:#x}"
            );
            skylinevice_startup_curve_ready_mask.store(0, Ordering::Release);
            bank.take()
        };
        drop(retired);
        Ok(())
    })
}

fn bridge(work: impl FnOnce() -> Result<()> + UnwindSafe) -> bool {
    match catch_unwind(work) {
        Ok(Ok(())) => true,
        Ok(Err(error)) => {
            eprintln!("SkylineVice startup curve operation refused: {error:#}");
            false
        }
        Err(_) => {
            eprintln!("SkylineVice startup curve operation panicked");
            false
        }
    }
}
