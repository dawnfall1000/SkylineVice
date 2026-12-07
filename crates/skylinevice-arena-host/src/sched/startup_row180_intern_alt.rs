//! CPU owner for the shared retail render-configuration namespace. No AGC
//! objects, cache mutations, Vulkan allocation or draw publication occur here.
use crate::startup_title_memory::read_title_memory;
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use anyhow::{Context, Result, ensure};
use std::alloc::{Layout, alloc};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

const SHIFT: usize = 0x10000;
const SALT: u64 = 0x651e95c4d06fbfb1;
const START: u64 = 0x9ae16a3b2f90404f;
const MIX: u64 = 0x9ddfea08eb382d69;
const FORMATS: u64 = 0x9ae16a3b2f904061;
const NO_LAYOUT: u64 = 1 << 52;
const REPLAY: usize = 0;
const REJECT: usize = 1;
const RETAIL_ASSERT: usize = 2;

fn mix(a: u64, b: u64, m: u64) -> u64 {
    let x = (a ^ b).wrapping_mul(m);
    let y = (b ^ x ^ (x >> 47)).wrapping_mul(m);
    (y ^ (y >> 47)).wrapping_mul(m)
}

fn salted(n: u64) -> u64 {
    n.wrapping_add(SALT)
}
fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes(b[i..i + 2].try_into().unwrap())
}
fn u64_at(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().unwrap())
}
fn at(image: usize, elf: usize) -> Option<usize> {
    image.checked_add(SHIFT + elf)
}
fn read<const N: usize>(address: usize) -> Option<[u8; N]> {
    let mut b = [0; N];
    read_title_memory(address as *const u8, &mut b).ok()?;
    Some(b)
}

#[derive(Clone, Copy)]
struct Graphics {
    pair_hash: u64,
    layout_free: bool,
    vertex_inputs: [u8; 52],
}

#[derive(Clone, Copy)]
enum Pass {
    Graphics(Graphics),
    Unsupported,
}

fn describe(
    ready: &EffectReadiness,
    local: &crate::startup_effect_readiness::EffectReadinessEntry,
    pass: &crate::startup_effect_readiness::PassReadiness,
) -> Option<Graphics> {
    if !matches!(pass.stages, PassStages::Graphics { .. }) {
        return None;
    }
    let bytes = ready.catalog().bytes();
    let row = bytes.get(pass.record.clone())?;
    let mut pair_hash = if row[3] != 0 && row[4] != 0 { 0x23 } else { 4 };
    let mut vertex = None;
    for (family, &selector) in row[..5].iter().enumerate() {
        if selector == 0 {
            continue;
        }
        let id = *local.local_stages[family].get(usize::from(selector) - 1)?;
        let stage = ready.stage(id)?;
        // A missing materialization or a computed (rather than prepackaged)
        // stage hash cannot be silently replaced with a pointer/ordinal.
        if stage.key == 0 || stage.program.is_none() {
            return None;
        }
        pair_hash = mix(salted(pair_hash), stage.key, MIX);
        if family == 0 {
            // 08505D3C copies 0x90 bytes from the FXDB metadata to stage+30.
            let metadata = bytes.get(stage.metadata.clone())?;
            vertex = Some((
                u64_at(metadata, 8) & NO_LAYOUT != 0,
                metadata.get(0x10..0x44)?.try_into().ok()?,
            ));
        }
    }
    let (layout_free, vertex_inputs) = vertex.unwrap_or((true, [0; 52]));
    Some(Graphics {
        pair_hash,
        layout_free,
        vertex_inputs,
    })
}

#[repr(C, align(16))]
struct Record {
    // Deliberately not a console vtable. Only guarded consumers may see this.
    no_vtable: u64,
    payload: [u8; 32],
    hash: u64,
}

#[derive(Default)]
struct Registry {
    effects: HashMap<(usize, usize), Arc<EffectReadiness>>,
    passes: HashMap<(usize, usize), Pass>,
    by_hash: HashMap<(usize, u64), Box<Record>>,
    addresses: HashMap<(usize, usize), [u8; 32]>,
}
static OWNER: LazyLock<Mutex<Registry>> = LazyLock::new(|| Mutex::new(Registry::default()));

/// Validate a caller's unchecked BEXTR/variation range before publishing it.
/// A valid FXDB effect can still have compute, absent or unlowered rows.
pub(crate) fn validate_graphics_ranges(
    ready: &EffectReadiness,
    name: &str,
    ranges: &[(u32, std::ops::Range<usize>)],
) -> Result<()> {
    let effect = ready.effect(name).context("unknown native effect")?;
    let bytes = ready.catalog().bytes();
    for (hash, rows) in ranges {
        let selector = effect
            .techniques
            .iter()
            .position(|t| crate::startup_effect_db::name_hash(&bytes[t.name.clone()]) == *hash)
            .with_context(|| format!("missing {name} technique {hash:08x}"))?;
        ensure!(
            selector < 255 && !rows.is_empty(),
            "invalid {name} selector or range"
        );
        for variation in rows.clone() {
            ensure!(
                effect
                    .pass(selector, variation)
                    .and_then(|p| describe(ready, effect, p))
                    .is_some(),
                "unsupported {name} technique {hash:08x} variation {variation}"
            );
        }
    }
    Ok(())
}

/// Must be called by the effect owner before returning/publishing +C78. The
/// effect object and the readiness must remain alive while the title uses them.
/// Keep compute handles from older CPU table owners classified but ineligible.
pub(crate) fn register_effect(
    image: usize,
    object: usize,
    ready: Arc<EffectReadiness>,
    name: &str,
) -> Result<()> {
    ensure!(
        image != 0 && object > RETAIL_ASSERT,
        "bad native effect identity"
    );
    let effect = ready.effect(name).context("unknown native effect")?;
    let mut owner = OWNER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(old) = owner.effects.get(&(image, object)) {
        ensure!(Arc::ptr_eq(old, &ready), "native effect identity rebound");
        return Ok(());
    }
    // The stock interner keys on the `+C78` entry the reader copied into key `+0`.
    // Owners publish either the `PassReadiness` address itself (late `im`, recipe
    // effects) or a typed `PassHandle` (passtables, since r23). Register both
    // identities of every pass so the shared entry serves every owner; a
    // handle-only key otherwise fell through to REPLAY (status 0) and the stock
    // routine walked the native handle (r23d `weathering3 ... bank slot 0`).
    let published = published_pass_entries(object, effect.passes.len());
    owner.effects.try_reserve(1)?;
    owner.passes.try_reserve(2 * effect.passes.len())?;
    for (ordinal, pass) in effect.passes.iter().enumerate() {
        let kind = describe(&ready, effect, pass).map_or(Pass::Unsupported, Pass::Graphics);
        owner.passes.insert((image, std::ptr::from_ref(pass).addr()), kind);
        if let Some(&entry) = published.as_ref().and_then(|table| table.get(ordinal))
            && entry > RETAIL_ASSERT
        {
            owner.passes.insert((image, entry), kind);
        }
    }
    owner.effects.insert((image, object), ready);
    // From now on a native pass identity can reach `ctx+121D8` (011DE090 or the
    // shared bind 0197A7F0): the stock shader-resource builder must stop on it.
    crate::startup_state_flush::register_native_pass_probe(crate::startup_config_bind::pass_is_native);
    Ok(())
}

/// The owner's published `+C78` table (one entry per dense pass ordinal), read
/// from the host CPU object. `None` when the object is not readable (synthetic
/// identities in fixtures) or has no table; compute entries stay null.
fn published_pass_entries(object: usize, passes: usize) -> Option<Vec<usize>> {
    let table = usize::from_le_bytes(read::<8>(object.checked_add(0xC78)?)?);
    if table == 0 || passes == 0 {
        return None;
    }
    let mut bytes = vec![0u8; passes.checked_mul(8)?];
    read_title_memory(table as *const u8, &mut bytes).ok()?;
    Some(
        bytes
            .chunks_exact(8)
            .map(|c| usize::from_le_bytes(c.try_into().unwrap()))
            .collect(),
    )
}

#[derive(Debug, PartialEq, Eq)]
enum Failure {
    Unresolved,
    StockAssertion,
}

fn layout_hash(image: usize, pass: Graphics, p: usize) -> Result<u64, Failure> {
    if p == 0 || pass.layout_free {
        return Ok(0);
    }
    let flag = p
        .checked_add(0x55)
        .and_then(read::<1>)
        .ok_or(Failure::Unresolved)?[0];
    if flag & 0x80 == 0 {
        let identity = p
            .checked_add(0x60)
            .and_then(read::<8>)
            .ok_or(Failure::Unresolved)?;
        return Ok(salted(u64::from_le_bytes(identity)));
    }
    // 0252ED43 already established that bit 52 was clear. The remap case
    // below EE5A is only reachable after the retail debug assertion resumes
    // and reloads mutable stage data; the native stage is immutable.
    let mut h = START;
    for (i, attr) in pass
        .vertex_inputs
        .into_iter()
        .enumerate()
        .filter(|&(_, v)| v != 0)
    {
        if (0x000f_fff0_08cc_c0ee_u64 >> i) & 1 != 0 {
            return Err(Failure::StockAssertion);
        }
        let row = at(image, sv_core::sym!("Row180InternAltTable09E806C0") + 4 * i)
            .and_then(read::<4>)
            .ok_or(Failure::Unresolved)?;
        let semantic = u32::from_le_bytes(row).wrapping_add(1);
        let a = 0x651f304e6ed7b637_u64.wrapping_add(0xe6c4aa * i as u64);
        let b = 0x1ee185d447628_u64.wrapping_add(0x596c76c * u64::from(attr));
        h = mix(
            salted(h),
            mix(salted(semantic.into()), mix(a, b, MIX), MIX),
            MIX,
        );
    }
    Ok(salted(h))
}

fn state_read(image: usize, table: usize, max: u16, id: u16) -> Option<u64> {
    // These are inline pointer arrays, ending at their parallel u16
    // refcount arrays (+1010/+880/+280), not at the next global.
    if id >= max {
        return None;
    }
    let slot = at(image, table + 0x10 + usize::from(id) * 8)?;
    let state = usize::from_le_bytes(read(slot)?);
    if state == 0 {
        return None;
    }
    Some(u64::from_le_bytes(read(state.checked_add(8)?)?))
}

fn configuration_hash(
    pair: u64,
    optional: u64,
    color: u64,
    depth: u64,
    raster: u64,
    tokens: [u64; 2],
    raw: &[u8; 32],
) -> u64 {
    let a = u64_at(raw, 0x18);
    let b = salted(0).wrapping_neg().wrapping_add(u64_at(raw, 0x17));
    let af = mix(
        a.rotate_right(37).wrapping_mul(FORMATS).wrapping_add(b),
        a.wrapping_add(b.rotate_right(25)).wrapping_mul(FORMATS),
        FORMATS,
    );
    let mut h = mix(salted(af), mix(salted(tokens[0]), tokens[1], MIX), MIX);
    for n in [
        salted(raster),
        salted(depth),
        salted(color),
        optional,
        salted(pair),
    ] {
        h = mix(n, h, MIX);
    }
    h
}

fn normalize(image: usize, pass: Graphics, raw: &[u8; 32]) -> Result<u64, Failure> {
    let optional = layout_hash(image, pass, u64_at(raw, 8) as usize)?;
    let depth_id = if raw[31] != 0 {
        u16_at(raw, 18)
    } else {
        at(image, sv_core::sym!("WitnessR25WitnessGenG174"))
            .and_then(read::<2>)
            .map(u16::from_le_bytes)
            .ok_or(Failure::Unresolved)?
    };
    let state = |table, max, id| state_read(image, table, max, id).ok_or(Failure::Unresolved);
    let token = |id| {
        at(
            image,
            sv_core::sym!("RenderConfigurationStateTokens") + 8 * usize::from(id),
        )
        .and_then(read::<8>)
        .map(u64::from_le_bytes)
        .ok_or(Failure::Unresolved)
    };
    Ok(configuration_hash(
        pass.pair_hash,
        optional,
        state(
            sv_core::sym!("WitnessR51S11ProbesG86"),
            512,
            u16_at(raw, 16),
        )?,
        state(
            sv_core::sym!("Row180InternAltGlobal0E3851E0"),
            270,
            depth_id,
        )?,
        state(
            sv_core::sym!("Row180InternAltGlobal0E384990"),
            78,
            raw[20].into(),
        )?,
        [token(raw[21] & 0x7f)?, token(raw[22])?],
        raw,
    ))
}

impl Registry {
    fn intern(&mut self, image: usize, hash: u64, raw: [u8; 32]) -> usize {
        if hash == 0 {
            return REJECT;
        } // the retail bucket uses zero as empty
        if let Some(old) = self.by_hash.get(&(image, hash)) {
            return std::ptr::from_ref(old.as_ref()).addr();
        }
        if self.by_hash.try_reserve(1).is_err() || self.addresses.try_reserve(1).is_err() {
            return RETAIL_ASSERT;
        }
        let record = unsafe { alloc(Layout::new::<Record>()).cast::<Record>() };
        if record.is_null() {
            return RETAIL_ASSERT;
        }
        let mut payload = raw;
        payload[0x15] |= 0x80;
        // Publication under one lock: unlike retail there is no reader between
        // insert and setting the publication bit, or separate promotion pass.
        unsafe {
            record.write(Record {
                no_vtable: 0,
                payload,
                hash,
            })
        };
        let address = record.addr();
        self.by_hash
            .insert((image, hash), unsafe { Box::from_raw(record) });
        self.addresses.insert((image, address), payload);
        address
    }
}

pub(crate) fn configuration_inputs(image: usize, address: usize) -> Option<[u8; 32]> {
    OWNER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .addresses
        .get(&(image, address))
        .copied()
}

/// Native pass identity registered by an effect owner (a `PassReadiness`
/// address or a published `+C78` handle): its stage-combination hash, `Some(0)`
/// for a native pass without a lowered graphics combination. `None` = not a
/// native identity (a stock AGC pair). Used by the shared configuration bind
/// (`startup_config_bind`, ELF `0197A7F0`) instead of the stock stage walk.
pub(crate) fn native_pass_key(image: usize, address: usize) -> Option<u64> {
    OWNER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .passes
        .get(&(image, address))
        .map(|pass| match pass {
            Pass::Graphics(graphics) => graphics.pair_hash.max(1),
            Pass::Unsupported => 0,
        })
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_intern_alt_is_config(
    image: usize,
    address: usize,
) -> u32 {
    if configuration_inputs(image, address).is_some() {
        return 1;
    }
    super::startup_row180_passtables::skylinevice_row180_passtables_is_config(image, address)
}

/// RDI enters the stock routine as a readable key. Preserve stock execution
/// for unregistered first qwords (including null and unreadable keys).
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_intern_alt(image: usize, key: usize) -> usize {
    let Some(address) = read::<8>(key).map(usize::from_le_bytes) else {
        return REPLAY;
    };
    let pass = OWNER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .passes
        .get(&(image, address))
        .copied();
    let Some(pass) = pass else {
        return REPLAY;
    };
    let Pass::Graphics(pass) = pass else {
        // Typed refusal (r48-o1): a registered native pass without a lowered graphics stage
        // pair (missing program materialization or a compute row). The thunk then UD2s.
        eprintln!(
            "SkylineVice render-config intern refused: pass {address:#x} (key {key:#x}) has no lowered graphics stage pair"
        );
        return REJECT;
    };
    let Some(raw) = read::<32>(key) else {
        return REJECT;
    };
    if u64_at(&raw, 0) as usize != address {
        return REJECT;
    }
    match normalize(image, pass, &raw) {
        Ok(hash) => OWNER
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .intern(image, hash, raw),
        Err(Failure::StockAssertion) => RETAIL_ASSERT,
        Err(Failure::Unresolved) => REJECT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::{MountedMember, decode_mode_one, decode_mode_zero, name_hash};
    use std::io::{Read, Seek, SeekFrom};

    #[test]
    fn intern_alt_matches_extracted_retail_hash() {
        let mut raw = [0; 32];
        raw[21..].copy_from_slice(&[0x80, 1, 1, 0x36, 0x59, 0xac, 0x33, 0xff, 0xbb, 0x98, 0x12]);
        let pass = Graphics {
            pair_hash: 0x123456789abcdef0,
            layout_free: false,
            vertex_inputs: [0; 52],
        };
        let hash = |optional| {
            configuration_hash(
                pass.pair_hash,
                optional,
                0x87654321,
                0x99997777,
                0x12344321,
                [0x36873, 0x9abcdef],
                &raw,
            )
        };
        assert_eq!(hash(0), 0xd9aba66f984cc34b);
        assert_eq!(hash(salted(0xcafed00d12343333)), 0x51ca79858c39e7f8);
        let mut layout = [0u8; 0x68];
        layout[0x55] = 0x80;
        let mut remapped = pass;
        remapped.vertex_inputs[0] = 7;
        let semantics = [69u32];
        let image =
            semantics.as_ptr().addr() - SHIFT - sv_core::sym!("Row180InternAltTable09E806C0");
        assert_eq!(
            hash(layout_hash(image, remapped, layout.as_ptr().addr()).unwrap()),
            0xec399d09272458b6
        );
        remapped.vertex_inputs[1] = 1;
        assert_eq!(
            layout_hash(image, remapped, layout.as_ptr().addr()),
            Err(Failure::StockAssertion)
        );
        remapped.layout_free = true;
        assert_eq!(layout_hash(image, remapped, usize::MAX), Ok(0));

        let mut registry = Registry::default();
        let first = registry.intern(image, hash(0), raw);
        assert!(first.is_multiple_of(16));
        assert_eq!(std::mem::size_of::<Record>(), 0x30);
        assert_eq!(std::mem::offset_of!(Record, hash), 0x28);
        let mut second = raw;
        second[0] = 99;
        assert_eq!(registry.intern(image, hash(0), second), first);
        assert_eq!(registry.addresses[&(image, first)][0], 0);
        assert_ne!(registry.intern(image + 1, hash(0), raw), first);
        assert_eq!(registry.intern(image, 0, raw), REJECT);
        assert_eq!(
            skylinevice_row180_intern_alt(image, raw.as_ptr().addr()),
            REPLAY
        );
    }

    #[test]
    fn intern_alt_mounted_late_im_selectors() -> Result<()> {
        use super::super::startup_row180_late_im::{SELECTOR_TECHNIQUES, selector_bytes};
        let file = std::env::var("SKYLINEVICE_UI_FIXTURE_FXDB")
            .unwrap_or_else(|_| "D:/SkylineVice/target/ps5-fxdb-mounted-input.bin".into());
        let bytes = std::fs::read(file)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
        let db = Arc::new(decode_mode_zero(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes.into(),
        )?);
        let ready = Arc::new(EffectReadiness::build_for_effect(
            Arc::clone(&db),
            false,
            "im",
        )?);
        let e = ready.effect("im").unwrap();
        let hashes: Vec<_> = e
            .techniques
            .iter()
            .map(|t| name_hash(&db.bytes()[t.name.clone()]))
            .collect();
        let selectors = selector_bytes(&hashes);
        let image = 0x140000000;
        register_effect(image, 0x4444, Arc::clone(&ready), "im")?;
        for index in [1, 9, 0x12, 0x1c, 0x1d, 0x14] {
            let t = selectors[index];
            assert_ne!(t, 255, "{:08x}", SELECTOR_TECHNIQUES[index]);
            let pass = e.pass(usize::from(t), 0).unwrap();
            let g = describe(&ready, e, pass)
                .with_context(|| format!("im selector {index:x}, pass {}", pass.ordinal))?;
            assert!(matches!(
                OWNER.lock().unwrap().passes[&(image, std::ptr::from_ref(pass).addr())],
                Pass::Graphics(_)
            ));
            eprintln!(
                "im slot={index:x} selector={t:x} pass={:x} layout-free={} pair={:016x}",
                pass.ordinal, g.layout_free, g.pair_hash
            );
        }
        Ok(())
    }

    #[test]
    fn published_entries_read_the_object_table() {
        // Handle-shaped +C78 (passtables): entry i is a distinct address, compute null.
        let handles = [[0usize, 1], [1, 1], [2, 1]];
        let table = [
            std::ptr::from_ref(&handles[0]).addr(),
            0,
            std::ptr::from_ref(&handles[2]).addr(),
        ];
        let mut object = Box::new([0u64; 0x1000 / 8]);
        object[0xC78 / 8] = table.as_ptr().addr() as u64;
        let at = object.as_ptr().addr();
        assert_eq!(published_pass_entries(at, 3), Some(table.to_vec()));
        // Unreadable synthetic identities (fixtures) and empty tables register
        // only the PassReadiness addresses.
        assert_eq!(published_pass_entries(0x4444, 3), None);
        object[0xC78 / 8] = 0;
        assert_eq!(published_pass_entries(at, 3), None);
    }

    /// r23d stop: a passtables-style object publishes `PassHandle` addresses at
    /// `+C78`; the interner must resolve those, not only `&PassReadiness`.
    #[test]
    fn intern_alt_mounted_handle_keys_are_owned() -> Result<()> {
        let file = std::env::var("SKYLINEVICE_UI_FIXTURE_FXDB")
            .unwrap_or_else(|_| "D:/SkylineVice/target/ps5-fxdb-mounted-input.bin".into());
        let bytes = std::fs::read(file)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
        let db = Arc::new(decode_mode_zero(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes.into(),
        )?);
        let ready = Arc::new(EffectReadiness::build_for_effect(Arc::clone(&db), false, "im")?);
        let e = ready.effect("im").unwrap();
        let handles: Vec<[usize; 2]> = (0..e.passes.len()).map(|i| [i, 1]).collect();
        let table: Vec<usize> = handles.iter().map(|h| std::ptr::from_ref(h).addr()).collect();
        let mut object = Box::new([0u64; 0x1000 / 8]);
        object[0xC78 / 8] = table.as_ptr().addr() as u64;
        let image = 0x150000000;
        register_effect(image, object.as_ptr().addr(), Arc::clone(&ready), "im")?;
        let owner = OWNER.lock().unwrap();
        for (ordinal, pass) in e.passes.iter().enumerate() {
            let by_ready = owner.passes.get(&(image, std::ptr::from_ref(pass).addr())).copied();
            let by_handle = owner.passes.get(&(image, table[ordinal])).copied();
            assert!(by_handle.is_some(), "handle of pass {ordinal} not registered");
            assert_eq!(
                matches!(by_ready, Some(Pass::Graphics(_))),
                matches!(by_handle, Some(Pass::Graphics(_)))
            );
        }
        Ok(())
    }

    #[test]
    fn intern_alt_mounted_startup_graphics_and_compute_split() -> Result<()> {
        let Some(file) = sv_core::dump::shaders_rpf_for_test() else { return Ok(()) };
        let mut f = std::fs::File::open(file)?;
        let mut bytes = vec![0; 0x0e900dbf];
        f.seek(SeekFrom::Start(0x40000))?;
        f.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let db = Arc::new(decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?);
        for (i, (name, ranges)) in [
            ("sr_denoising", &[(0xc849fe51, 0..8)][..]),
            ("weathering", &[(0xdd28cdc9, 0..128), (0x4e39b2c1, 1..3)]),
            ("cascadeshadows_rendering", &[]),
            ("ColorPicker", &[]),
        ]
        .into_iter()
        .enumerate()
        {
            let ready = Arc::new(EffectReadiness::build_for_effect(
                Arc::clone(&db),
                false,
                name,
            )?);
            validate_graphics_ranges(&ready, name, ranges)?;
            let effect = ready.effect(name).unwrap();
            let valid = effect
                .passes
                .iter()
                .filter(|p| describe(&ready, effect, p).is_some())
                .count();
            if name == "ColorPicker" {
                // The two actual selected passes are compute and must never
                // be given a graphics configuration, including through a
                // partial (older) table that exposed their handles.
                let selected = effect
                    .techniques
                    .iter()
                    .position(|t| name_hash(&db.bytes()[t.name.clone()]) == 0x9e33354b)
                    .unwrap();
                assert_eq!(valid, 0);
                for variation in 0..2 {
                    let p = effect.pass(selected, variation).unwrap();
                    assert!(matches!(p.stages, PassStages::Compute(_)));
                    register_effect(0x14, 0x4400 + i, Arc::clone(&ready), name)?;
                    let input = [std::ptr::from_ref(p).addr(), 0, 0, 0];
                    assert_eq!(
                        skylinevice_row180_intern_alt(0x14, input.as_ptr().addr()),
                        REJECT
                    );
                }
            } else {
                assert!(valid > 0);
            }
            eprintln!(
                "{name}: {valid}/{} native graphics rows",
                effect.passes.len()
            );
        }
        Ok(())
    }
}
