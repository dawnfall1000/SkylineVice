//! Detached row 180 post-drain weathering producers. Do not enable the two
//! preview routes until the frame readers and vertex seed provenance close.
use crate::startup_title_memory::read_title_memory;
use crate::sched::effect_services::retain_effect;
use super::{startup_row180_passtables::selected_pass, startup_row180_passtables::skylinevice_row180_passtables_intern};
use crate::{
    vk_device::with_startup_device,
    startup_effect_db::name_hash,
    startup_effect_readiness::{EffectReadiness, PassReadiness, PassStages},
    vk_buffers::OwnedBuffer,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

const SHIFT: usize = 0x10_000;
static PARENT_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("Row180Weathering2ParentReturn064D68C2")
    });
static EFFECT_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180Weathering3BuildGlobal44"));
static SELECTOR_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180Weathering3BuildGlobal45"));
static VERTEX_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180Weathering2VertexCell0B3F4F20"));
static BANK_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180Weathering2BankCell0B3F4FA0"));
const NAME: &str = "weathering";
const COUNT: u32 = 11;
const STRIDE: u16 = 16;
const SEED_SIZE: usize = COUNT as usize * STRIDE as usize;
const RECIPE_COUNT: usize = 128;
const AUX_COUNT: usize = 2;
const DONE: u32 = 1;
const STOP: u32 = 2;
const FAILED: u32 = 3;

pub(crate) struct WeatheringVertices(OwnedBuffer);
impl WeatheringVertices {
    pub(crate) fn handle(&self) -> vk::Buffer {
        self.0.handle()
    }
}
static VERTICES: Mutex<BTreeMap<usize, Arc<WeatheringVertices>>> = Mutex::new(BTreeMap::new());

pub(crate) fn acquire_vertices(image: usize) -> Result<Option<Arc<WeatheringVertices>>> {
    Ok(VERTICES
        .lock()
        .map_err(|_| anyhow::anyhow!("weathering vertex owner poisoned"))?
        .get(&image)
        .cloned())
}

/// Only call on the verified shell retirement path. A future recorder must
/// retain its Arc past queue completion; removing this entry is not a fence.
pub(crate) fn retire_vertices(image: usize) -> Result<Option<Arc<WeatheringVertices>>> {
    Ok(VERTICES
        .lock()
        .map_err(|_| anyhow::anyhow!("weathering vertex owner poisoned"))?
        .remove(&image))
}

fn allocate(
    device: &ash::Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    seed: &[u8; SEED_SIZE],
) -> Result<WeatheringVertices> {
    // Kind 1 / 16-byte stride at 0252F803 is vertex input; no index
    // declaration reaches this seam. Do not synthesize an index buffer.
    let mut buffer = unsafe {
        OwnedBuffer::allocate(
            device,
            memory,
            SEED_SIZE as u64,
            vk::BufferUsageFlags::VERTEX_BUFFER,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?
    };
    unsafe {
        buffer.write_full(seed)?;
    }
    Ok(WeatheringVertices(buffer))
}

fn read<const N: usize>(address: usize) -> Result<[u8; N]> {
    let mut bytes = [0; N];
    read_title_memory(address as *const u8, &mut bytes)?;
    Ok(bytes)
}
fn word(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
}
fn qword(bytes: &[u8], at: usize) -> usize {
    usize::from_le_bytes(bytes[at..at + 8].try_into().unwrap())
}
fn admitted(image: usize, snapshot: usize, rbp: usize) -> Result<()> {
    ensure!(
        image != 0 && snapshot != 0 && rbp != 0,
        "missing weathering lane identity"
    );
    ensure!(
        qword(&read::<8>(rbp + 8)?, 0) == image + SHIFT + *PARENT_RETURN,
        "weathering parent changed"
    );
    ensure!(
        read::<8>(image + SHIFT + *EFFECT_CELL)? == [0; 8],
        "stock weathering effect already published"
    );
    Ok(())
}
fn bridge(f: impl FnOnce() -> Result<u32>) -> u32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(status)) => status,
        Ok(Err(err)) => {
            eprintln!("SkylineVice weathering2: {err:#}");
            STOP
        }
        Err(_) => STOP,
    }
}

/// ABI at call *site* (not entry): the frozen spill +D0 contains stack mode,
/// and the 32-byte-aligned live seed starts at +E0 (no pushed return word).
/// Not installed by the production attacher.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_weathering2_seed(
    image: usize,
    snapshot: usize,
    spill: usize,
    rbp: usize,
) -> u32 {
    bridge(|| unsafe {
        prepare_seed(image, snapshot, spill, rbp, |seed| {
            with_startup_device(|instance, physical, device| {
                allocate(
                    device,
                    &instance.get_physical_device_memory_properties(physical),
                    seed,
                )
            })
        })
    })
}

unsafe fn prepare_seed(
    image: usize,
    snapshot: usize,
    spill: usize,
    rbp: usize,
    make: impl FnOnce(&[u8; SEED_SIZE]) -> Result<WeatheringVertices>,
) -> Result<u32> {
    admitted(image, snapshot, rbp)?;
    let args = read::<0xD8>(spill)?;
    let shell = image + SHIFT + *VERTEX_CELL;
    ensure!(
        qword(&args, 0x20) == shell
            && (args[0x28], args[0x30], args[0x38], args[0xD0]) == (11, 16, 1, 0)
            && qword(&args, 0x28) as u32 == COUNT
            && qword(&args, 0x30) as u32 == u32::from(STRIDE)
            && qword(&args, 0x10) as u32 == 0x104,
        "unexpected weathering vertex args"
    );
    let mut owners = VERTICES
        .lock()
        .map_err(|_| anyhow::anyhow!("weathering vertex owner poisoned"))?;
    let stock = read::<0x30>(shell)?;
    let count = u32::from_le_bytes(stock[8..12].try_into()?);
    ensure!(
        word(&stock, 0x12) == 0 && qword(&stock, 0x18) == 0 && qword(&stock, 0x28) == 0,
        "mixed stock/native weathering buffer"
    );
    if owners.contains_key(&image) {
        ensure!(
            count == COUNT
                && word(&stock, 0xC) & 0xFFF == STRIDE
                && word(&stock, 0xE) == 0x104
                && word(&stock, 0x10) & !0x8040 == 0x1601,
            "weathering shell changed without retirement"
        );
        return Ok(DONE);
    }
    ensure!(count == 0, "weathering buffer not cold");
    let descriptor = read::<0x25>(qword(&args, 0x18))?;
    let source = qword(&descriptor, 0);
    ensure!(
        source == spill + 0xE0
            && source & 31 == 0
            && qword(&descriptor, 8) == SEED_SIZE
            && descriptor[16..].iter().all(|&b| b == 0),
        "weathering seed request changed"
    );
    let seed = read::<SEED_SIZE>(source)?;
    let vertices = match make(&seed) {
        Ok(value) => value,
        Err(err)
            if matches!(
                err.downcast_ref::<vk::Result>().copied(),
                Some(
                    vk::Result::ERROR_OUT_OF_HOST_MEMORY
                        | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                        | vk::Result::ERROR_TOO_MANY_OBJECTS
                )
            ) =>
        {
            return Ok(FAILED);
        }
        Err(err) => return Err(err),
    };
    // No console ID, address, auxiliary pointer or allocation bit.
    let put16 = |at, value: u16| unsafe { ((shell + at) as *mut u16).write_unaligned(value) };
    put16(0xC, (word(&stock, 0xC) & 0xF000) | STRIDE);
    put16(0xE, 0x0104);
    put16(0x10, (word(&stock, 0x10) & 0x8040) | 0x1601);
    unsafe {
        ((shell + 0x14) as *mut u32).write_unaligned(0);
    }
    owners.insert(image, Arc::new(vertices));
    unsafe {
        ((shell + 8) as *mut u32).write_unaligned(COUNT);
    }
    Ok(DONE)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct WeatheringRecipeState {
    // Stock CPU interned state identities, not native Vulkan handles.
    pub(crate) state_10: u16,
    pub(crate) state_12: u16,
    pub(crate) state_14: u8,
    pub(crate) state_15: u16,
    pub(crate) depth_format: u8,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct WeatheringRecipe {
    pub(crate) pass_ordinal: usize,
    pub(crate) state: WeatheringRecipeState,
}
pub(crate) struct WeatheringRecipes {
    readiness: Arc<EffectReadiness>,
    bank: [WeatheringRecipe; RECIPE_COUNT],
    // Native interner identities, never written to the guest pointer bank.
    configs: [usize; RECIPE_COUNT],
    // Original loop interns two non-published configs after the bank.
    pub(crate) auxiliary: [WeatheringRecipe; AUX_COUNT],
}
impl WeatheringRecipes {
    pub(crate) fn configuration(&self, slot: usize) -> Option<usize> {
        self.configs.get(slot).copied().filter(|&value| value > 1)
    }

    pub(crate) fn recipe(&self, slot: usize) -> Option<(&WeatheringRecipe, &PassReadiness)> {
        let recipe = self.bank.get(slot)?;
        Some((
            recipe,
            self.readiness
                .effect(NAME)?
                .passes
                .get(recipe.pass_ordinal)?,
        ))
    }
}
static RECIPES: Mutex<BTreeMap<usize, Arc<WeatheringRecipes>>> = Mutex::new(BTreeMap::new());

pub(crate) fn acquire_recipes(image: usize) -> Result<Option<Arc<WeatheringRecipes>>> {
    Ok(RECIPES
        .lock()
        .map_err(|_| anyhow::anyhow!("weathering recipe owner poisoned"))?
        .get(&image)
        .cloned())
}

fn build_recipes(
    ready: Arc<EffectReadiness>,
    selectors: [u8; 2],
    state: WeatheringRecipeState,
) -> Result<WeatheringRecipes> {
    // Cross-check the selected packed technique slices against the typed
    // ordinals. Never reinterpret the shared tables as retail objects.
    let effect = ready
        .effect(NAME)
        .context("missing mounted weathering effect")?;
    let first = |selector: u8, hash: u32, required: usize| -> Result<usize> {
        let selector = usize::from(selector);
        let row = effect
            .techniques
            .get(selector)
            .context("missing weathering technique")?;
        let start = ((row.word >> 15) & 0x1FF) as usize;
        let count = (row.word >> 24) as usize;
        let bytes = ready.catalog().bytes();
        ensure!(
            selector != 255
                && row.ordinal == selector
                && name_hash(&bytes[row.name.clone()]) == hash
                && effect.techniques[..selector]
                    .iter()
                    .all(|r| name_hash(&bytes[r.name.clone()]) != hash)
                && row.passes == (start..start + count)
                && count >= required
                && effect
                    .passes
                    .get(start..start + required)
                    .is_some_and(|passes| passes
                        .iter()
                        .enumerate()
                        .all(|(offset, p)| p.ordinal == start + offset)),
            "invalid weathering pass range"
        );
        Ok(start)
    };
    let bank_start = first(selectors[1], 0xDD28_CDC9, 128)?;
    let aux_start = first(selectors[0], 0x4E39_B2C1, 3)?;
    ensure!(state.state_15 == 0x1100, "unexpected weathering bank state");
    let bank = std::array::from_fn(|slot| WeatheringRecipe {
        pass_ordinal: bank_start + slot,
        state,
    });
    let state = WeatheringRecipeState {
        state_15: 0x0400,
        depth_format: 0x14,
        ..state
    };
    let auxiliary = std::array::from_fn(|i| WeatheringRecipe {
        pass_ordinal: aux_start + i + 1,
        state,
    });
    Ok(WeatheringRecipes {
        readiness: ready,
        bank,
        configs: [0; RECIPE_COUNT],
        auxiliary,
    })
}

fn intern_recipes(
    image: usize,
    tables: usize,
    selectors: [u8; 2],
    state: WeatheringRecipeState,
) -> Result<WeatheringRecipes> {
    let (ready, effect_ordinal, _) = selected_pass(image, tables, selectors[1].into(), 0)
        .context("weathering shared bank selection unavailable")?;
    let mut recipes = build_recipes(ready.clone(), selectors, state)?;
    let effect = ready
        .effect(NAME)
        .context("weathering shared effect unavailable")?;
    ensure!(
        effect.ordinal == effect_ordinal,
        "wrong shared weathering effect ordinal"
    );
    ensure!(
        recipes
            .bank
            .iter()
            .chain(&recipes.auxiliary)
            .all(|row| matches!(
                effect.passes[row.pass_ordinal].stages,
                PassStages::Graphics { .. }
            )),
        "weathering 0252DC90 requires linked graphics pairs"
    );
    let intern = |row: WeatheringRecipe, selector: u8, variation: usize| -> Result<usize> {
        let (lease, ordinal, pass) = selected_pass(image, tables, selector.into(), variation)
            .context("weathering shared pass selection unavailable")?;
        ensure!(
            Arc::ptr_eq(&lease, &ready) && ordinal == effect_ordinal && pass == row.pass_ordinal,
            "weathering shared tables changed pass identity"
        );
        let mut key = [0; 32];
        let state = row.state;
        // Native interner classifies this exact PassReadiness by registry
        // identity; this temporary key never enters retail code.
        key[..8].copy_from_slice(
            &std::ptr::from_ref(&effect.passes[pass])
                .addr()
                .to_le_bytes(),
        );
        key[0x10..0x12].copy_from_slice(&state.state_10.to_le_bytes());
        key[0x12..0x14].copy_from_slice(&state.state_12.to_le_bytes());
        key[0x14] = state.state_14;
        key[0x15..0x17].copy_from_slice(&state.state_15.to_le_bytes());
        key[0x1F] = state.depth_format;
        let config = unsafe { skylinevice_row180_passtables_intern(image, key.as_ptr()) };
        ensure!(
            config > 1,
            "weathering shared config interner rejected slot {variation}"
        );
        Ok(config)
    };
    for i in 0..64 {
        for slot in [i, i + 64] {
            recipes.configs[slot] = intern(recipes.bank[slot], selectors[1], slot)?;
        }
    }
    for (i, row) in recipes.auxiliary.iter().enumerate() {
        let _ = intern(*row, selectors[0], i + 1)?;
    }
    Ok(recipes)
}

/// Build the native bank atomically; legacy 0B3F4FA0 slots remain null.
/// Not installed by the production attacher.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_weathering2_recipes(
    image: usize,
    snapshot: usize,
    frame: usize,
    rbp: usize,
) -> u32 {
    bridge(|| {
        prepare_recipes(image, snapshot, frame, rbp, |selectors, state| {
            let tables = retain_effect(image, NAME, &[(0xDD28_CDC9, RECIPE_COUNT)])?;
            intern_recipes(image, tables, selectors, state)
        })
    })
}

fn prepare_recipes(
    image: usize,
    snapshot: usize,
    frame: usize,
    rbp: usize,
    build: impl FnOnce([u8; 2], WeatheringRecipeState) -> Result<WeatheringRecipes>,
) -> Result<u32> {
    admitted(image, snapshot, rbp)?;
    ensure!(
        qword(&read::<8>(frame + 0x70)?, 0) == snapshot,
        "weathering snapshot is not in this frame"
    );
    // Stock ignores the seed constructor's AL, including false. Its
    // recipe metadata does not depend on vertex allocation success.
    ensure!(
        read::<{ RECIPE_COUNT * 8 }>(image + SHIFT + *BANK_CELL)? == [0; RECIPE_COUNT * 8],
        "stock weathering recipes already published"
    );
    let config = read::<0x20>(frame + 0x38)?;
    ensure!(
        config[8..16]
            .iter()
            .chain(&config[0x17..0x1F])
            .all(|&byte| byte == 0),
        "unexpected additional recipe state"
    );
    let state = WeatheringRecipeState {
        state_10: word(&config, 0x10),
        state_12: word(&config, 0x12),
        state_14: config[0x14],
        state_15: word(&config, 0x15),
        depth_format: config[0x1F],
    };
    let selectors = read::<2>(image + SHIFT + *SELECTOR_CELL)?;
    ensure!(
        read::<2>(snapshot)? == selectors,
        "weathering selector publication changed"
    );
    let value = build(selectors, state)?;
    let mut owners = RECIPES
        .lock()
        .map_err(|_| anyhow::anyhow!("weathering recipe owner poisoned"))?;
    if let Some(old) = owners.get(&image) {
        ensure!(
            Arc::ptr_eq(&old.readiness, &value.readiness)
                && old.bank == value.bank
                && old.configs == value.configs
                && old.auxiliary == value.auxiliary,
            "weathering recipe owner changed without retirement"
        );
    } else {
        owners.insert(image, Arc::new(value));
    }
    Ok(DONE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::{MountedMember, decode_mode_one};
    use std::io::{Read, Seek, SeekFrom};

    #[test]
    fn weathering2_mounted_recipes() -> Result<()> {
        let Some(archive) = sv_core::dump::shaders_rpf_for_test() else { return Ok(()) };
        let mut file = std::fs::File::open(archive)?;
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let catalog = Arc::new(decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?);
        let ready = Arc::new(EffectReadiness::build_for_effect(catalog, false, NAME)?);
        let effect = ready
            .effect(NAME)
            .context("weathering fixture missing effect")?;
        let selectors = [0x4E39_B2C1, 0xDD28_CDC9].map(|hash| {
            let index = effect
                .techniques
                .iter()
                .position(|row| name_hash(&ready.catalog().bytes()[row.name.clone()]) == hash)
                .unwrap();
            u8::try_from(index).unwrap()
        });
        let by_selector = selectors.map(|x| &effect.techniques[usize::from(x)]);
        eprintln!(
            "mounted weathering selectors {selectors:?}, ranges {:?} {:?}, passes {}",
            by_selector[0].passes,
            by_selector[1].passes,
            effect.passes.len()
        );
        let state = WeatheringRecipeState {
            state_10: 0x1234,
            state_12: 0x4567,
            state_14: 0x89,
            state_15: 0x1100,
            depth_format: 0xCD,
        };
        let bank = build_recipes(ready.clone(), selectors, state)?;
        for iv in 0..64 {
            for i in [iv, iv + 64] {
                // Exact stock store order per iteration.
                let (recipe, pass) = bank.recipe(i).unwrap();
                assert_eq!(recipe.state, state);
                assert_eq!(recipe.pass_ordinal, by_selector[1].passes.start + i);
                assert!(std::ptr::eq(
                    pass,
                    effect.pass(selectors[1] as usize, i).unwrap()
                ));
            }
        }
        assert!(bank.recipe(128).is_none());
        assert_eq!(
            bank.auxiliary.map(|r| r.pass_ordinal),
            [
                by_selector[0].passes.start + 1,
                by_selector[0].passes.start + 2
            ]
        );
        assert!(bank.auxiliary.iter().all(|r| r.state
            == WeatheringRecipeState {
                state_15: 0x400,
                depth_format: 0x14,
                ..state
            }));
        assert!(build_recipes(ready.clone(), [selectors[0], 0xFF], state).is_err());
        assert!(build_recipes(ready.clone(), [selectors[1], selectors[0]], state).is_err());
        assert!(
            build_recipes(
                ready.clone(),
                selectors,
                WeatheringRecipeState {
                    state_15: 0,
                    ..state
                }
            )
            .is_err()
        );
        // Exercise the real publisher with a cold native recipe bank and no
        // vertex owner (stock also continues if its vertex allocation fails).
        let mut guest = vec![0_u8; *BANK_CELL - *EFFECT_CELL + RECIPE_COUNT * 8];
        guest[*SELECTOR_CELL - *EFFECT_CELL..*SELECTOR_CELL - *EFFECT_CELL + 2]
            .copy_from_slice(&selectors);
        let image = guest.as_mut_ptr().expose_provenance() - SHIFT - *EFFECT_CELL;
        let snapshot = selectors.as_ptr().addr();
        let mut caller = [0_usize, image + SHIFT + *PARENT_RETURN];
        let rbp = caller.as_mut_ptr().addr();
        let mut frame = [0_u8; 0x80];
        frame[0x70..0x78].copy_from_slice(&snapshot.to_le_bytes());
        frame[0x48..0x4A].copy_from_slice(&state.state_10.to_le_bytes());
        frame[0x4A..0x4C].copy_from_slice(&state.state_12.to_le_bytes());
        frame[0x4C] = state.state_14;
        frame[0x4D..0x4F].copy_from_slice(&state.state_15.to_le_bytes());
        frame[0x57] = state.depth_format;
        let at = frame.as_mut_ptr().addr();
        assert!(prepare_recipes(image, snapshot + 1, at, rbp, |_, _| unreachable!()).is_err());
        assert!(acquire_recipes(image)?.is_none() && acquire_vertices(image)?.is_none());
        assert_eq!(
            prepare_recipes(image, snapshot, at, rbp, |selections, key| build_recipes(
                ready.clone(),
                selections,
                key
            ))?,
            DONE
        );
        let publication = acquire_recipes(image)?.unwrap();
        assert_eq!(publication.bank, bank.bank);
        assert_eq!(publication.auxiliary, bank.auxiliary);
        assert_eq!(
            prepare_recipes(image, snapshot, at, rbp, |selections, key| build_recipes(
                ready.clone(),
                selections,
                key
            ))?,
            DONE
        );
        assert!(Arc::ptr_eq(&publication, &acquire_recipes(image)?.unwrap()));
        assert!(guest[*BANK_CELL - *EFFECT_CELL..].iter().all(|&b| b == 0));
        assert_eq!(guest[..8], [0; 8]);
        RECIPES.lock().unwrap().remove(&image);
        std::hint::black_box((&mut frame, &mut caller, &mut guest));
        Ok(())
    }

    #[test]
    fn weathering2_vertex_rtx5080() -> Result<()> {
        let entry = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
        let instance = unsafe {
            entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?
        };
        let result = (|| {
            let physical = unsafe { instance.enumerate_physical_devices()? }
                .into_iter()
                .find(|&p| {
                    let props = unsafe { instance.get_physical_device_properties(p) };
                    unsafe { std::ffi::CStr::from_ptr(props.device_name.as_ptr()) }
                        .to_string_lossy()
                        .contains("RTX 5080")
                })
                .context("RTX 5080 unavailable")?;
            let family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
                .iter()
                .position(|q| q.queue_count > 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .context("graphics queue missing")?;
            let queue = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family as u32)
                .queue_priorities(&[1.])];
            let device = unsafe {
                instance.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default().queue_create_infos(&queue),
                    None,
                )?
            };
            let result = fixture_seed(&device, &unsafe {
                instance.get_physical_device_memory_properties(physical)
            });
            unsafe {
                device.destroy_device(None);
            }
            result
        })();
        unsafe {
            instance.destroy_instance(None);
        }
        result
    }

    fn fixture_seed(
        device: &ash::Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
    ) -> Result<()> {
        #[repr(align(32))]
        struct Aligned([u8; 0x190]);
        fn put(buf: &mut [u8], at: usize, value: usize) {
            buf[at..at + 8].copy_from_slice(&value.to_le_bytes());
        }
        let mut globals = Box::new([0_u8; 0x100]);
        let shell = globals.as_mut_ptr().expose_provenance() + 0x68;
        let image = shell - SHIFT - *VERTEX_CELL;
        let mut spill = Aligned([0; 0x190]);
        let mut desc = [0_u8; 0x28];
        let mut frame = [0_u8; 0x10];
        let rbp = frame.as_ptr().addr();
        put(&mut frame, 8, image + SHIFT + *PARENT_RETURN);
        let mut snap = 1u32;
        let snapshot = std::ptr::from_mut(&mut snap).addr();
        let saved = spill.0.as_ptr().addr();
        put(&mut desc, 0, saved + 0xE0);
        put(&mut desc, 8, SEED_SIZE);
        let descriptor = desc.as_ptr().addr();
        for (off, value) in [
            (0x10, 0x104),
            (0x18, descriptor),
            (0x20, shell),
            (0x28, COUNT as usize),
            (0x30, STRIDE as usize),
            (0x38, 1),
        ] {
            put(&mut spill.0, off, value);
        }
        assert_eq!(spill.0.len() - 0xE0, SEED_SIZE);
        let expected = std::array::from_fn(|i| (i * 41 + 17) as u8);
        spill.0[0xE0..].copy_from_slice(&expected);
        let invoke = |make: fn(&[u8; SEED_SIZE]) -> Result<WeatheringVertices>| unsafe {
            prepare_seed(image, snapshot, saved, rbp, make)
        };
        assert_eq!(
            invoke(|_| Err(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY.into()))?,
            FAILED
        );
        assert!(acquire_vertices(image)?.is_none() && globals.iter().all(|&b| b == 0));
        assert!(
            unsafe { prepare_seed(image, snapshot, saved, rbp + 1, |_| unreachable!()) }.is_err()
        );
        let test = (|| {
            assert_eq!(
                unsafe {
                    prepare_seed(image, snapshot, saved, rbp, |seed| {
                        assert_eq!(seed, &expected);
                        let mut gpu = allocate(device, memory, seed)?;
                        let map = unsafe { gpu.0.map_coherent()? };
                        assert_eq!(
                            unsafe { std::slice::from_raw_parts(map, SEED_SIZE) },
                            &expected
                        );
                        Ok(gpu)
                    })
                }?,
                DONE
            );
            let stock = &globals[0x68..0x98];
            assert_eq!(
                (
                    word(stock, 8),
                    word(stock, 0xC),
                    word(stock, 0xE),
                    word(stock, 0x10)
                ),
                (11, 16, 0x104, 0x1601)
            );
            assert_eq!(
                (word(stock, 0x12), qword(stock, 0x18), qword(stock, 0x28)),
                (0, 0, 0)
            );
            assert_eq!(invoke(|_| unreachable!("repeat tried to allocate"))?, DONE);
            let lease = acquire_vertices(image)?.unwrap();
            let retired = retire_vertices(image)?.unwrap();
            assert!(Arc::ptr_eq(&lease, &retired) && lease.handle() != vk::Buffer::null());
            assert!(acquire_vertices(image)?.is_none());
            Ok(())
        })();
        // Clear any retained device resource before the device is destroyed.
        drop(retire_vertices(image)?);
        std::hint::black_box((&mut globals, &spill, &desc, &frame));
        test
    }
}
