//! Offline rustc --test fixture. The archive accessor is the only substituted
//! producer; decode, semantics, selector registry, pool and FFI are real.
#![allow(dead_code)]
#[path = "../../crates/skylinevice-arena-host/src/sched/startup_row180_smh_bridge.rs"]
mod bridge;
#[path = "../../crates/skylinevice-arena-host/src/effects/startup_effect_db.rs"]
mod startup_effect_db;
#[path = "../../crates/skylinevice-arena-host/src/effects/startup_effect_semantics.rs"]
mod startup_effect_semantics;

use anyhow::{Context, Result};
use startup_effect_db::{EffectCatalog, MountedMember, decode_mode_one, decode_mode_zero};
use startup_effect_semantics::{EffectSemantics, prepare_effect_semantics};
use std::{
    io::{Read, Seek, SeekFrom},
    sync::{Arc, OnceLock},
};

struct Mounted {
    catalog: Arc<EffectCatalog>,
    semantics: EffectSemantics,
}

impl Mounted {
    fn semantics(&self) -> &EffectSemantics {
        &self.semantics
    }
}

static MOUNTED: OnceLock<Arc<Mounted>> = OnceLock::new();
fn full_effects() -> Result<Arc<Mounted>> {
    MOUNTED.get().cloned().context("missing test mount")
}

mod startup_output {
    pub(crate) fn effect_bridge_result<T>(
        stage: &str,
        work: impl FnOnce() -> anyhow::Result<T> + std::panic::UnwindSafe,
    ) -> Option<T> {
        match std::panic::catch_unwind(work) {
            Ok(Ok(value)) => Some(value),
            Ok(Err(err)) => {
                eprintln!("{stage}: {err:#}");
                None
            }
            Err(_) => None,
        }
    }
}

fn mount() -> Result<()> {
    let mut archive = std::fs::File::open(
        std::env::var_os("SKYLINE_SMHFIX_ARCHIVE")
            .context("set SKYLINE_SMHFIX_ARCHIVE to the pinned retail shaders.rpf")?,
    )?;
    let init = std::fs::read(
        std::env::var_os("SKYLINE_SMHFIX_INIT")
            .context("set SKYLINE_SMHFIX_INIT to the captured init FXDB member")?,
    )?;
    let slice = |path, logical_len| MountedMember {
        expected_path: path,
        opened_path: path,
        logical_len,
        extended_stages: false,
    };
    archive.seek(SeekFrom::Start(0x40000))?;
    let mut bytes = vec![0; 244_321_727];
    archive.read_exact(&mut bytes)?;
    let catalog = Arc::new(decode_mode_one(
        slice("platform:/shaders/v2/fxdb/sga_ps5_final.fxdb", bytes.len()),
        bytes,
    )?);
    let init = decode_mode_zero(
        slice(
            "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb",
            init.len(),
        ),
        init.into(),
    )?;
    let semantics = prepare_effect_semantics(&init, "im")?.extend_full_catalog(&catalog)?;
    assert!(
        MOUNTED
            .set(Arc::new(Mounted { catalog, semantics }))
            .is_ok()
    );
    Ok(())
}

#[test]
#[ignore = "requires user-local pinned FXDB members; see mount()"]
fn mounted_bridge() -> Result<()> {
    use bridge::{
        skylinevice_prepare_row180_smh as register,
        skylinevice_row180_smh_empty_capacity as capacity,
    };
    // Use a PE-shaped, aligned image. No title instructions run here.
    let mut storage = vec![0_u64; 0x0e7b_0000 / 8];
    let image = storage.as_mut_ptr().cast::<u8>();
    let mut item = [0xec72_813f_u64 | (19_u64 << 32), 0];
    let buckets = [item.as_ptr()];
    let config = [0_u64, buckets.as_ptr() as u64, 1];
    let at = |elf_va| unsafe { image.add(elf_va + 0x1_0000_usize) };
    let field32 = |offset| at(offset).cast::<u32>();
    unsafe {
        image.add(0x0e67_d848).write(77);
        at(0x0e79_9608)
            .cast::<usize>()
            .write(config.as_ptr().addr());
        assert_eq!(capacity(image), 0);
        assert_eq!(register(image, 7), 2); // missing mounted catalog, no publication
        assert_eq!(capacity(image), 0);
        assert_eq!(at(0x0e67_d848).read(), 0);
        mount()?;
        field32(0x0e67_6594).write(5);
        assert_eq!(register(image, 7), 2); // pre-reset count blocks, no mutation
        assert_eq!(field32(0x0e67_6594).read(), 5);
        field32(0x0e67_6594).write(0);
        item[0] = 0xec72_813f_u64 | (3_u64 << 32);
        assert_eq!(item[0] >> 32, 3);
        assert_eq!(register(image, 7), 1);
        assert_eq!(at(0x0e67_d848).read(), 1);
        assert_eq!(image.add(0x0e67_d848).read(), 77);
        assert_eq!(at(0x0e67_d849).read(), 0);
        assert_eq!(at(0x0e67_6730).read(), 1);
        assert_eq!(at(0x0e67_672a).read(), 2);
        for site in [0x0e67_6718, 0x0e67_671c, 0x0e67_6720] {
            assert_eq!(field32(site).read(), 7_u32.wrapping_sub(255));
        }
        assert_eq!(at(0x0e67_6388).cast::<usize>().read(), 0);
        let empty = (1_u64 << 32) | 3;
        assert_eq!(capacity(image), empty);
        assert_eq!(capacity(image), empty);
        assert_eq!(capacity(std::ptr::null()), u64::MAX);
        for site in [0x0e67_65b4, 0x0e67_6594, 0x0e67_65a4, 0x0e67_65f4] {
            field32(site).write(1);
            assert_eq!(capacity(image), u64::MAX);
            assert_eq!(field32(site).read(), 1);
            field32(site).write(0);
        }
        at(0x0e67_d849).write(1);
        assert_eq!(capacity(image), u64::MAX);
        at(0x0e67_d849).write(0);
        assert_eq!(register(image, 8), 2);
        assert_eq!(field32(0x0e67_6718).read(), 7_u32.wrapping_sub(255));
        assert_eq!(capacity(image), empty);
    }
    Ok(())
}
