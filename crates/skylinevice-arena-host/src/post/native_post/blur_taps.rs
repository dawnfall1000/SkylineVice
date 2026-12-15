//! PO18 PS52/53 read B211E8EB. The stock 0394583A factory builds the
//! structured bank from receiver +1D0. 062A16DB reads the root at +1C0
//! and its sampled alias at +28. The +1C8 index bank is a separate input.
use super::{
    compute::BufferFacts,
    frame_contract::{BufferRef, PublicationKey},
};
use crate::{
    native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory},
    startup_native_pass_slots::engine_semantic_id,
    startup_output::startup_blur_effect::blur_recipe_inputs,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_prim::startup_prim_misc;

const STRIDE: u32 = 8;

#[derive(Debug, PartialEq, Eq)]
struct Bank {
    root: usize,
    alias: usize,
    bytes: u64,
}

fn select(m: &dyn TitleMemory, receiver: usize, semantic: u16) -> Result<Bank> {
    ensure!(receiver != 0, "missing BlurFilters receiver");
    receiver
        .checked_add(0x29f)
        .context("blur receiver overflow")?;
    let id = m.u16_at(receiver + 0x1b6)?;
    ensure!(
        semantic != 0 && id == semantic,
        "B211E8EB semantic {id:#x}, expected {semantic:#x}"
    );
    // 03945802 sign-extends the count before multiplying by eight.
    let count = m.u32_at(receiver + 0x29c)? as i32;
    ensure!(count > 0, "invalid blur tap count {count}");
    let root = m.u64_at(receiver + 0x1c0)? as usize;
    ensure!(root != 0, "missing BlurFilters tap root");
    root.checked_add(0x2f).context("blur root overflow")?;
    let actual = m.u32_at(root + 8)?;
    let stride = u32::from(m.u16_at(root + 0xc)? & 0xfff);
    ensure!(
        actual == count as u32 && stride == STRIDE,
        "blur tap root {actual}x{stride}, expected {count}x{STRIDE}"
    );
    let alias = m.u64_at(root + 0x28)? as usize;
    ensure!(alias != 0, "missing BlurFilters sampled alias");
    Ok(Bank {
        root,
        alias,
        bytes: u64::from(actual) * u64::from(stride),
    })
}

pub(super) fn acquire(image: usize, device_epoch: u64) -> Result<BufferRef> {
    let m = ImageMemory::live()?;
    ensure!(
        image.checked_add(PE_BIAS) == Some(m.global(0)),
        "blur title image changed"
    );
    let receiver = blur_recipe_inputs()?.receiver;
    let bank = select(&m, receiver, engine_semantic_id(image, 0, 0xb211_e8eb))?;
    let result = startup_prim_misc::with_owner(image, |owner| {
        let view = owner.lease_initialized_view(bank.root, bank.alias)?;
        let lease = owner.structured_lane(
            bank.root,
            bank.alias,
            view.alias_generation,
            STRIDE,
            bank.bytes,
        )?;
        ensure!(
            lease.usage().contains(vk::BufferUsageFlags::STORAGE_BUFFER),
            "blur tap bank lacks storage buffer usage"
        );
        let facts = BufferFacts {
            buffer: lease.handle(),
            size: lease.size(),
            usage: lease.usage(),
            allocation_generation: view.root_generation,
        };
        Ok(BufferRef {
            engine_root_identity: bank.root,
            publication: PublicationKey {
                device_epoch,
                owner_instance: receiver as u64,
                generation: view.content_revision,
            },
            // SAFETY: the owner lock covers both alias and whole-root checks.
            // The matching OwnedBuffer lease pins these exact creation facts.
            facts: unsafe { facts.attest() },
            offset: 0,
            length: bank.bytes,
            stride: STRIDE,
            lease,
        })
    })?
    .context("missing BlurFilters structured buffer owner")?;
    result.validate(device_epoch)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const RECEIVER: usize = 0x10000;
    const ROOT: usize = 0x20000;
    const ALIAS: usize = 0x30000;
    const ID: u16 = 0x55;

    fn fixture(count: u32) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(RECEIVER + 0x1b6, &ID.to_le_bytes())?;
        m.put_u32(RECEIVER + 0x29c, count)?;
        m.put_u64(RECEIVER + 0x1c0, ROOT as u64)?;
        m.put_u32(ROOT + 8, count)?;
        m.write(ROOT + 0xc, &0xf008u16.to_le_bytes())?;
        m.put_u64(ROOT + 0x28, ALIAS as u64)?;
        Ok(m)
    }

    #[test]
    fn follows_sampled_root_without_index_bank_or_initial_upload_pointer() -> Result<()> {
        for count in [1, 0x270] {
            let m = fixture(count)?;
            assert_eq!(
                select(&m, RECEIVER, ID)?,
                Bank {
                    root: ROOT,
                    alias: ALIAS,
                    bytes: u64::from(count) * 8,
                }
            );
        }
        Ok(())
    }

    #[test]
    fn rejects_invalid_count_layout_and_publication() -> Result<()> {
        for count in [0, u32::MAX] {
            assert!(select(&fixture(count)?, RECEIVER, ID).is_err());
        }
        let mut m = fixture(0x270)?;
        assert!(select(&m, RECEIVER, ID + 4).is_err());
        m.put_u32(ROOT + 8, 0x26f)?;
        assert!(select(&m, RECEIVER, ID).is_err());
        m.put_u32(ROOT + 8, 0x270)?;
        m.put_u32(ROOT + 0xc, 4)?;
        assert!(select(&m, RECEIVER, ID).is_err());
        m.put_u32(ROOT + 0xc, 8)?;
        m.put_u64(ROOT + 0x28, 0)?;
        assert!(select(&m, RECEIVER, ID).is_err());
        Ok(())
    }
}
