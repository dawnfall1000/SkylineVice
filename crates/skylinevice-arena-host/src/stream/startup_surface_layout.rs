//! Source-byte geometry, not Vulkan optimal-image memory layout. A texture's
//! archived offsets must never be replaced with VkMemoryRequirements or with
//! the offsets of the tight upload buffer.
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SourceDesc {
    pub extent: [u32; 2],
    pub layers: u32,
    pub levels: u32,
    pub mode: u8,
    /// Storage block, not a component swizzle or shader view reinterpretation.
    pub block_texels: [u32; 2],
    pub block_bytes: u32,
    /// Already shifted into the byte address. Not a raw T# or GPU address.
    pub base_xor_bytes: u32,
    pub expected_bytes: u64,
}

/// Modes emitted by the static scalar branch at ELF 002198DE, plus the
/// explicit byte override. This does not imply the recipe is stream-backed.
pub(crate) fn engine_mode(kind: u8, explicit: u8, flags: u16, usage: u8) -> u8 {
    match (flags & 0x1000 != 0, explicit, kind) {
        (true, _, _) => 9,
        (false, mode, _) if mode != 255 => mode,
        (_, _, 0) => 0,
        _ if usage & 0x40 != 0 => 24,
        _ if usage & 0x20 != 0 || flags & 0x0800 != 0 => 27,
        (_, _, 3) => 5,
        _ if usage & 0x80 != 0 => 1,
        _ => 5,
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Mip {
    pub extent: [u32; 2],
    pub elements: [u32; 2],
    pub source_offset: u64,
    pub source_bytes: u64,
    pub source_row_pitch: u64,
    pub tight_row_pitch: u64,
    pub tight_bytes: u64,
    pub tail_origin: Option<[u32; 2]>,
    tiles_per_row: u32,
}

#[derive(Debug)]
pub(crate) struct SurfaceLayout {
    pub desc: SourceDesc,
    pub levels: Vec<Mip>,
    pub size: u64,
    pub alignment: u32,
    pub layer_stride: u64,
    tile: [u32; 2],
    log_tile_bytes: u32,
    rows: [u32; 16],
}

fn tiled_extent(bytes_log: u32, elem_log: u32) -> [u32; 2] {
    let bits = bytes_log - elem_log;
    [1 << bits.div_ceil(2), 1 << (bits / 2)]
}

fn tail_origin(slot: u32, micro: [u32; 2]) -> [u32; 2] {
    let offset = if slot > 6 { 16 << slot } else { slot << 8 };
    let axis = |shift: u32| {
        (0..6).fold(0u32, |v, bit| {
            v | (((offset >> (shift + 2 * bit)) & 1u32) << bit)
        })
    };
    [axis(9) * micro[0], axis(8) * micro[1]]
}

impl SurfaceLayout {
    /// Thin 2D and arrays, one fragment, archive's reverse mip order. Refuse
    /// unknown footprints even when width/height/mode look valid. Footprint
    /// equality is necessary, not proof of the offset/pipe-XOR convention.
    pub(crate) fn plan(desc: SourceDesc) -> Result<Self> {
        if !matches!(desc.block_bytes, 1 | 2 | 4 | 8 | 16)
            || !matches!(desc.block_texels, [1, 1] | [4, 4])
            || desc.extent.iter().any(|&v| !(1..=16384).contains(&v))
            || !(1..=8192).contains(&desc.layers)
            || !(1..=desc.extent[0].max(desc.extent[1]).ilog2() + 1).contains(&desc.levels)
        {
            return Err("unsupported source geometry");
        }
        let element_log = desc.block_bytes.ilog2();
        let log_tile_bytes = match desc.mode {
            0 => 0,
            1 | 2 => 8,
            5 | 6 | 21 | 22 => 12,
            9 | 10 | 17 | 18 | 24..=27 => 16,
            _ => return Err("unsupported source swizzle"),
        };
        let linear = desc.mode == 0;
        let alignment = 1 << log_tile_bytes.max(8);
        let xor_mode = matches!(desc.mode, 21 | 22 | 24..=27);
        if desc.base_xor_bytes >= alignment
            || desc.base_xor_bytes & 255 != 0
            || (!xor_mode && desc.base_xor_bytes != 0)
        {
            return Err("invalid shifted pipe/bank XOR");
        }
        let rows = if linear {
            [0; 16]
        } else {
            EQUATIONS.iter().find(|row| row.0 == desc.mode).unwrap().1[element_log as usize]
        };
        let tile = if linear {
            [alignment / desc.block_bytes, 1]
        } else {
            tiled_extent(log_tile_bytes, element_log)
        };
        let micro = tiled_extent(8, element_log);
        let base =
            std::array::from_fn::<_, 2, _>(|i| desc.extent[i].div_ceil(desc.block_texels[i]));
        let alloc = |m| base.map(|v| v.div_ceil(1u32 << m));
        let tail_levels = if log_tile_bytes >= 12 {
            log_tile_bytes - 4
        } else {
            0
        };
        let mut tail_bounds = [tile[0] / 2, tile[1]];
        if desc.mode == 24 && desc.block_bytes <= 2 {
            tail_bounds[0] /= 2;
            if desc.block_bytes == 1 {
                tail_bounds[1] /= 2;
            }
        }
        let first_tail = (0..desc.levels)
            .find(|&level| {
                desc.levels > 1
                    && desc.levels - level <= tail_levels
                    && alloc(level).iter().zip(tail_bounds).all(|(&x, y)| x <= y)
            })
            .unwrap_or(desc.levels);
        let mut stride = if first_tail < desc.levels {
            u64::from(alignment)
        } else {
            0
        };
        let mut levels = Vec::with_capacity(desc.levels as usize);
        for level in (0..desc.levels).rev() {
            let extent = desc.extent.map(|v| (v >> level).max(1));
            let elements = std::array::from_fn(|i| extent[i].div_ceil(desc.block_texels[i]));
            let tight_row_pitch = u64::from(elements[0]) * u64::from(desc.block_bytes);
            let (source_offset, source_bytes, tiles_per_row, tail_origin) = if level >= first_tail {
                let origin = tail_origin(tail_levels - 1 - (level - first_tail), micro);
                if (0..2).any(|i| origin[i] + elements[i] > tile[i]) {
                    return Err("mip tail exceeds its macro tile");
                }
                (0, u64::from(alignment), 1, Some(origin))
            } else {
                let [w, h] = alloc(level);
                let across = w.div_ceil(tile[0]);
                let source_bytes =
                    u64::from(across) * u64::from(h.div_ceil(tile[1])) * u64::from(alignment);
                let offset = stride;
                stride += source_bytes;
                (offset, source_bytes, across, None)
            };
            levels.push(Mip {
                extent,
                elements,
                source_offset,
                source_bytes,
                tiles_per_row,
                tail_origin,
                source_row_pitch: u64::from(tiles_per_row * tile[0] * desc.block_bytes),
                tight_row_pitch,
                tight_bytes: tight_row_pitch * u64::from(elements[1]),
            });
        }
        levels.reverse();
        let size = stride * u64::from(desc.layers);
        if size != desc.expected_bytes {
            return Err("source footprint mismatch");
        }
        Ok(Self {
            desc,
            levels,
            size,
            alignment,
            layer_stride: stride,
            tile,
            log_tile_bytes,
            rows,
        })
    }

    fn address(&self, mip: &Mip, layer: u32, x: u32, y: u32) -> u64 {
        let base = u64::from(layer) * self.layer_stride + mip.source_offset;
        let bytes = u64::from(self.desc.block_bytes);
        if self.log_tile_bytes == 0 {
            return base + u64::from(y) * mip.source_row_pitch + u64::from(x) * bytes;
        }
        let [ox, oy] = mip.tail_origin.unwrap_or([0, 0]);
        let vector = ((x + ox) & 4095) | (((y + oy) & 4095) << 12) | ((layer & 255) << 24);
        let mut inner = self.desc.base_xor_bytes;
        for bit in 0..self.log_tile_bytes as usize {
            inner ^= ((self.rows[bit] & vector).count_ones() & 1) << bit;
        }
        let block = u64::from(y / self.tile[1] * mip.tiles_per_row + x / self.tile[0]);
        base + (block << self.log_tile_bytes) + u64::from(inner)
    }

    pub(crate) fn detile(
        &self,
        level: u32,
        layer: u32,
        source: &[u8],
        output: &mut [u8],
    ) -> Result<()> {
        let mip = self
            .levels
            .get(level as usize)
            .ok_or("invalid source mip")?;
        if layer >= self.desc.layers
            || source.len() as u64 != self.size
            || output.len() as u64 != mip.tight_bytes
        {
            return Err("source layer or byte span mismatch");
        }
        let bytes = self.desc.block_bytes as usize;
        for (i, dst) in output.chunks_exact_mut(bytes).enumerate() {
            let x = i % mip.elements[0] as usize;
            let y = i / mip.elements[0] as usize;
            let begin = self.address(mip, layer, x as u32, y as u32) as usize;
            let src = source
                .get(begin..begin + bytes)
                .ok_or("swizzle address outside source")?;
            dst.copy_from_slice(src);
        }
        Ok(())
    }

    pub(crate) fn detile_layers(
        &self,
        level: u32,
        first: u32,
        layers: u32,
        source: &[u8],
        output: &mut [u8],
    ) -> Result<()> {
        let mip = self
            .levels
            .get(level as usize)
            .ok_or("invalid source mip")?;
        let layer_bytes = usize::try_from(mip.tight_bytes).map_err(|_| "output overflow")?;
        if layers == 0
            || first
                .checked_add(layers)
                .is_none_or(|end| end > self.desc.layers)
            || layer_bytes.checked_mul(layers as usize) != Some(output.len())
        {
            return Err("destination layer range or size mismatch");
        }
        for (i, dst) in output.chunks_exact_mut(layer_bytes).enumerate() {
            self.detile(level, first + i as u32, source, dst)?;
        }
        Ok(())
    }

    /// 32 dwords / 128 bytes, matching the companion compute shader. The
    /// fixture and upload caller bind a whole footprint and a 4-byte-rounded
    /// destination for ONE mip and layer. Words beyond tight_bytes are zero.
    pub(crate) fn gpu_push(&self, level: u32, layer: u32) -> Result<[u32; 32]> {
        let mip = self
            .levels
            .get(level as usize)
            .ok_or("invalid source mip")?;
        if layer >= self.desc.layers
            || self.size > u32::MAX as u64 - 3
            || mip.tight_bytes > u32::MAX as u64 - 3
        {
            return Err("detile compute range exceeds u32");
        }
        let [ox, oy] = mip.tail_origin.unwrap_or([0, 0]);
        let mut out = [0; 32];
        out[..16].copy_from_slice(&self.rows);
        out[16..29].copy_from_slice(&[
            mip.elements[0],
            mip.tight_bytes as u32,
            self.desc.block_bytes,
            (u64::from(layer) * self.layer_stride + mip.source_offset) as u32,
            mip.source_row_pitch as u32,
            self.tile[0],
            self.tile[1],
            mip.tiles_per_row,
            self.log_tile_bytes,
            ox,
            oy,
            (layer & 255) << 24,
            self.desc.base_xor_bytes,
        ]);
        Ok(out)
    }
}

/// Caller supplies the native backing owner's identity and its generation.
/// Scratch description pointers from 00219770 are not stable keys.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct SurfaceKey {
    pub image: usize,
    pub backing: usize,
    pub generation: u64,
}
type Registry = HashMap<(usize, usize), (u64, Arc<SurfaceLayout>)>;
static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();
fn registry() -> &'static Mutex<Registry> {
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn publish(key: SurfaceKey, layout: SurfaceLayout) -> Result<Arc<SurfaceLayout>> {
    if key.image == 0 || key.backing == 0 {
        return Err("invalid surface identity");
    }
    let mut store = registry().lock().map_err(|_| "poisoned surface registry")?;
    let slot = (key.image, key.backing);
    if store.contains_key(&slot) {
        return Err("retire the previous surface layout before rebinding");
    }
    let layout = Arc::new(layout);
    store.insert(slot, (key.generation, layout.clone()));
    Ok(layout)
}

pub(crate) fn resolve(key: SurfaceKey) -> Option<Arc<SurfaceLayout>> {
    let store = registry().lock().ok()?;
    let (generation, layout) = store.get(&(key.image, key.backing))?;
    (*generation == key.generation).then(|| layout.clone())
}

pub(crate) fn retire(key: SurfaceKey) -> bool {
    let Ok(mut store) = registry().lock() else {
        return false;
    };
    let slot = (key.image, key.backing);
    if !store
        .get(&slot)
        .is_some_and(|(generation, _)| *generation == key.generation)
    {
        return false;
    }
    store.remove(&slot);
    true
}

/// Verified source block geometry for startup TXD base format codes, before
/// any view routing. This does not select or reinterpret a Vulkan format.
pub(crate) fn txd_storage_geometry(hw_format: u8) -> Option<(u32, [u32; 2])> {
    Some(match hw_format {
        0x01 => (1, [1, 1]),
        0x07 | 0x0d | 0x0e => (2, [1, 1]),
        0x16 | 0x1d | 0x32 | 0x38 | 0x82 => (4, [1, 1]),
        0x47 => (8, [1, 1]),
        0xa9 | 0xaa | 0xaf => (8, [4, 4]),
        0xab | 0xad | 0xae | 0xb1 | 0xb3 | 0xb5 | 0xb6 => (16, [4, 4]),
        _ => return None,
    })
}

/// The scoped ingress owner uses this guard only until it has packed source
/// bytes into an independently owned staging payload (or returned an error).
pub(crate) struct SourceLease {
    key: SurfaceKey,
    pub(crate) plan: Arc<SurfaceLayout>,
}

impl SourceLease {
    pub(crate) fn new(key: SurfaceKey, plan: SurfaceLayout) -> Result<Self> {
        Ok(Self {
            key,
            plan: publish(key, plan)?,
        })
    }
}

impl Drop for SourceLease {
    fn drop(&mut self) {
        retire(self.key);
    }
}

/// SysV bridge at ELF 002198C1. The stock builder has already read the
/// same 14-byte record; the continuation publishes ECX at description +0x30.
#[cfg(all(windows, target_arch = "x86_64"))]
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_surface_select_mode(record: *const u8, usage: u8) -> u32 {
    unsafe {
        u32::from(engine_mode(
            *record.add(6),
            *record.add(8),
            record.add(11).cast::<u16>().read_unaligned(),
            usage,
        ))
    }
}

pub(crate) const DETILE_SPIRV: &[u8] = include_bytes!("startup_surface_detile.spv");

/// Record the data-parallel kernel against the caller's already-bound pipeline
/// and source/destination descriptor ranges. The caller must enforce storage
/// range limits, layout/layer validity, and publish the compute-to-transfer
/// barrier before using the destination as a Vulkan image upload source.
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) unsafe fn record_detile(
    device: &ash::Device,
    cmd: ash::vk::CommandBuffer,
    pipeline_layout: ash::vk::PipelineLayout,
    mut params: [u32; 32],
    max_workgroups_x: u32,
) -> Result<()> {
    if max_workgroups_x == 0 {
        return Err("missing compute workgroup capacity");
    }
    let mut groups = params[17].div_ceil(256);
    while groups > 0 {
        let count = groups.min(max_workgroups_x);
        unsafe {
            let bytes = std::slice::from_raw_parts(params.as_ptr().cast::<u8>(), 128);
            device.cmd_push_constants(
                cmd,
                pipeline_layout,
                ash::vk::ShaderStageFlags::COMPUTE,
                0,
                bytes,
            );
            device.cmd_dispatch(cmd, count, 1, 1);
        }
        groups -= count;
        params[29] += count * 64;
    }
    Ok(())
}
include!("startup_surface_equations.inc.rs");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_tile_is_bijective() {
        for (mode, _) in EQUATIONS {
            for log in 0..5 {
                let size: u32 = match *mode {
                    1 | 2 => 256,
                    5 | 6 | 21 | 22 => 4096,
                    _ => 65536,
                };
                let b = 1 << log;
                let extent = tiled_extent(size.ilog2(), log);
                let layout = SurfaceLayout::plan(SourceDesc {
                    extent,
                    layers: 2,
                    levels: 1,
                    mode: *mode,
                    block_texels: [1, 1],
                    block_bytes: b,
                    base_xor_bytes: 0,
                    expected_bytes: u64::from(size) * 2,
                })
                .unwrap();
                for layer in 0..2 {
                    let mip = &layout.levels[0];
                    let mut seen = vec![false; (size / b) as usize];
                    for y in 0..extent[1] {
                        for x in 0..extent[0] {
                            let offset = layout.address(mip, layer, x, y);
                            assert!(
                                offset >= layout.layer_stride * u64::from(layer),
                                "mode {mode} bpe {b}"
                            );
                            assert_eq!(offset % u64::from(b), 0);
                            let elem = ((offset % u64::from(size)) / u64::from(b)) as usize;
                            assert!(
                                !std::mem::replace(&mut seen[elem], true),
                                "mode {mode} bpe {b}"
                            );
                        }
                    }
                    assert!(seen.into_iter().all(|v| v));
                }
            }
        }
    }

    #[test]
    fn known_offsets_and_receipts() {
        let tiled = |mode, b, xor, w, h, footprint| {
            SurfaceLayout::plan(SourceDesc {
                extent: [w, h],
                layers: 1,
                levels: 1,
                mode,
                block_texels: [1, 1],
                block_bytes: b,
                base_xor_bytes: xor,
                expected_bytes: footprint,
            })
        };
        let micro = tiled(1, 1, 0, 17, 17, 1024).unwrap();
        let mip = &micro.levels[0];
        assert_eq!(micro.address(mip, 0, 1, 0), 1);
        assert_eq!(micro.address(mip, 0, 0, 1), 16);
        assert_eq!(micro.address(mip, 0, 16, 16), 768);
        let macro_s = tiled(9, 4, 0, 129, 129, 4 * 65536).unwrap();
        assert_eq!(macro_s.address(&macro_s.levels[0], 0, 128, 128), 3 * 65536);
        let macro_r = tiled(27, 4, 0x5600, 128, 128, 65536).unwrap();
        let mip = &macro_r.levels[0];
        assert_eq!(macro_r.address(mip, 0, 0, 0), 0x5600);
        assert_eq!(macro_r.address(mip, 0, 8, 0), 0x5700);
        assert_eq!(macro_r.address(mip, 0, 0, 16), 0x5400);
        assert!(tiled(27, 4, 0x5601, 128, 128, 65536).is_err());
        assert!(tiled(1, 1, 0, 17, 17, 512).is_err());
        let key = SurfaceKey {
            image: 1,
            backing: 2,
            generation: 3,
        };
        let stale = SurfaceKey {
            generation: 4,
            ..key
        };
        let held = publish(key, micro).unwrap();
        assert!(Arc::ptr_eq(&held, &resolve(key).unwrap()));
        assert!(publish(stale, macro_r).is_err());
        assert!(resolve(stale).is_none());
        assert!(!retire(stale));
        assert!(retire(key));
        assert!(resolve(key).is_none());
        assert_eq!(held.size, 1024);
    }
}
