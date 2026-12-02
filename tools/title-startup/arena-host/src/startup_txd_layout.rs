//! Layout of the SW_4KB_S payloads in the first two mounted startup TXDs.
//! This reorders opaque storage elements. Format interpretation and image view
//! swizzles remain with the native texture owner.

const TILE_BYTES: usize = 0x1000;

// Source coordinate bit i goes to byte-address bit entry[i]. These are the
// standard thin and thick equations from the pinned AnyPS5 TextureDetile
// shader and TextureSwizzleEquations SW_4KB_S (0x105) table.
type Axes = [&'static [u8]; 3];
const THIN: [Axes; 5] = [
    [&[0, 1, 2, 3, 9, 11], &[4, 5, 6, 7, 8, 10], &[]],
    [&[1, 2, 3, 7, 9, 11], &[4, 5, 6, 8, 10], &[]],
    [&[2, 3, 7, 9, 11], &[4, 5, 6, 8, 10], &[]],
    [&[3, 6, 7, 9, 11], &[4, 5, 8, 10], &[]],
    [&[6, 7, 9, 11], &[4, 5, 8, 10], &[]],
];
const THICK: [Axes; 5] = [
    [&[0, 1, 6, 9], &[3, 5, 8, 11], &[2, 4, 7, 10]],
    [&[1, 6, 9], &[3, 5, 8, 11], &[2, 4, 7, 10]],
    [&[2, 6, 9], &[3, 5, 8, 11], &[4, 7, 10]],
    [&[3, 6, 9], &[5, 8, 11], &[4, 7, 10]],
    [&[6, 9], &[5, 8, 11], &[4, 7, 10]],
];

const THIN_TAILS: [[[usize; 2]; 8]; 5] = [
    [
        [32, 0],
        [16, 32],
        [0, 48],
        [0, 32],
        [16, 16],
        [16, 0],
        [0, 16],
        [0, 0],
    ],
    [
        [32, 0],
        [16, 16],
        [0, 24],
        [0, 16],
        [16, 8],
        [16, 0],
        [0, 8],
        [0, 0],
    ],
    [
        [16, 0],
        [8, 16],
        [0, 24],
        [0, 16],
        [8, 8],
        [8, 0],
        [0, 8],
        [0, 0],
    ],
    [
        [16, 0],
        [8, 8],
        [0, 12],
        [0, 8],
        [8, 4],
        [8, 0],
        [0, 4],
        [0, 0],
    ],
    [
        [8, 0],
        [4, 8],
        [0, 12],
        [0, 8],
        [4, 4],
        [4, 0],
        [0, 4],
        [0, 0],
    ],
];

// The five S3 tail offsets from the pinned 4 KiB thick layout. Coordinates
// are in microtiles of the particular storage element size.
const THICK_TAILS: [[usize; 2]; 5] = [[0, 2], [1, 1], [1, 0], [0, 1], [0, 0]];
const THICK_MICROTILES: [[usize; 2]; 5] = [[8, 4], [4, 4], [4, 4], [4, 2], [2, 2]];

pub(crate) struct TxdSourceDesc {
    pub kind: u8,
    /// AGC data format before view routing, from the original base texture.
    pub hw_format: u8,
    pub tile_mode: u8,
    pub width: u32,
    pub height: u32,
    /// Depth for kind 3. Layer or face count for kinds 1 and 2.
    pub depth_or_layers: u32,
    pub mip_levels: u32,
    /// Exact size of this texture's stock tiled footprint within its segment.
    pub footprint: usize,
}

pub(crate) struct TxdMipLayout {
    pub extent: [u32; 3],
    /// Offset in the first layer or slab. Tail levels share offset zero.
    pub source_offset: usize,
    /// Complete swizzle blocks in a source row.
    pub source_tiles_per_row: usize,
    pub source_pitch_bytes: usize,
    /// Span of this mip in one source layer or slab, including tile padding.
    pub source_bytes: usize,
    pub tail_origin: Option<[usize; 2]>,
    pub tight_row_bytes: usize,
    /// One array layer, or the whole volume mip when this texture is 3D.
    pub tight_layer_bytes: usize,
    elements: [usize; 2],
}

pub(crate) struct TxdLayout {
    pub(crate) mips: Vec<TxdMipLayout>,
    pub(crate) array_layers: u32,
    /// A complete per-layer mip chain for kind 1/2, or a full Z slab for kind 3.
    pub(crate) source_layer_or_slab_stride: usize,
    pub(crate) source_bytes: usize,
    element_bytes: usize,
    tile: [usize; 3],
    axes: Axes,
}

/// Admit only storage geometries present in the two verified TXDs. The base
/// format table identifies the block encoding. The title's +0x40 selects the
/// already-resolved mode 5. The size check keeps other packing modes cold.
pub(crate) fn plan_txd_layout(desc: TxdSourceDesc) -> Result<TxdLayout, &'static str> {
    let volume = desc.kind == 3;
    if desc.tile_mode != 5 || !matches!(desc.kind, 1..=3) {
        return Err("unsupported startup TXD tile mode or kind");
    }
    let depth = if volume { desc.depth_or_layers } else { 1 };
    let array_layers = if volume { 1 } else { desc.depth_or_layers };
    if [desc.width, desc.height, desc.depth_or_layers]
        .into_iter()
        .any(|value| !(1..=16384).contains(&value))
        || (desc.kind == 2 && (desc.width != desc.height || array_layers % 6 != 0))
        || !(1..=desc.width.max(desc.height).max(depth).ilog2() + 1).contains(&desc.mip_levels)
    {
        return Err("invalid startup TXD extent, layer count, or mip count");
    }
    let (element_bytes, block_span): (usize, u32) = match desc.hw_format {
        0x01 => (1, 1),
        0x07 | 0x0d | 0x0e => (2, 1),
        0x16 | 0x1d | 0x32 | 0x38 | 0x82 => (4, 1),
        0x47 => (8, 1),
        0xa9 | 0xaa | 0xaf => (8, 4),
        0xab | 0xad | 0xae | 0xb1 | 0xb3 | 0xb5 | 0xb6 => (16, 4),
        _ => return Err("unsupported startup TXD storage format"),
    };
    let format_idx = element_bytes.ilog2() as usize;
    let axes = if volume {
        THICK[format_idx]
    } else {
        THIN[format_idx]
    };
    let tile = axes.map(|axis| 1 << axis.len());
    let base_elements = [
        desc.width.div_ceil(block_span),
        desc.height.div_ceil(block_span),
    ];
    let allocation_elements = |level| base_elements.map(|extent| extent.div_ceil(1u32 << level));
    let tail_limit = if volume {
        [tile[0], tile[1] / 2]
    } else {
        [tile[0] / 2, tile[1]]
    };
    let tail_levels = if volume { 5 } else { 8 };
    let first_tail = (0..desc.mip_levels)
        .find(|&level| {
            let [columns, rows] = allocation_elements(level);
            desc.mip_levels > 1
                && desc.mip_levels - level <= tail_levels
                && columns as usize <= tail_limit[0]
                && rows as usize <= tail_limit[1]
        })
        .unwrap_or(desc.mip_levels);

    // Non-tail mips are laid out in reverse order after the shared tail tile.
    let mut mips = Vec::with_capacity(desc.mip_levels as usize);
    let mut stride = if first_tail < desc.mip_levels {
        TILE_BYTES
    } else {
        0
    };
    for level in (0..desc.mip_levels).rev() {
        let extent = [desc.width, desc.height, depth].map(|size| (size >> level).max(1));
        let elements = [extent[0], extent[1]].map(|size| size.div_ceil(block_span) as usize);
        let tight_row_bytes = elements[0] * element_bytes;
        let tight_layer_bytes = tight_row_bytes * elements[1] * extent[2] as usize;
        let (source_offset, tiles_per_row, source_bytes, tail_origin) = if level >= first_tail {
            let index = (level - first_tail) as usize;
            let origin = if volume {
                let [x, y] = THICK_TAILS[index];
                let [micro_x, micro_y] = THICK_MICROTILES[format_idx];
                [x * micro_x, y * micro_y]
            } else {
                THIN_TAILS[format_idx][index]
            };
            if origin[0] + elements[0] > tile[0] || origin[1] + elements[1] > tile[1] {
                return Err("startup TXD mip tail overruns its swizzle tile");
            }
            (0, 1, TILE_BYTES, Some(origin))
        } else {
            let [columns, rows] = allocation_elements(level);
            let across = (columns as usize).div_ceil(tile[0]);
            let down = (rows as usize).div_ceil(tile[1]);
            let size = across * down * TILE_BYTES;
            let offset = stride;
            stride += size;
            (offset, across, size, None)
        };
        mips.push(TxdMipLayout {
            extent,
            source_offset,
            source_tiles_per_row: tiles_per_row,
            source_pitch_bytes: tiles_per_row * tile[0] * element_bytes,
            source_bytes,
            tail_origin,
            tight_row_bytes,
            tight_layer_bytes,
            elements,
        });
    }
    mips.reverse();
    let source_units = if volume {
        (depth as usize).div_ceil(tile[2])
    } else {
        array_layers as usize
    };
    let source_bytes = stride
        .checked_mul(source_units)
        .ok_or("startup TXD footprint overflow")?;
    if source_bytes != desc.footprint {
        return Err("startup TXD tiled footprint differs from original record");
    }

    Ok(TxdLayout {
        mips,
        array_layers,
        source_layer_or_slab_stride: stride,
        source_bytes,
        element_bytes,
        tile,
        axes,
    })
}

impl TxdLayout {
    /// Copy the selected mip into a tight ImageTarget payload. The caller
    /// provides the verified texture range beginning at its original relative
    /// source offset. 3D mips use layer range (0, 1) and pack the whole volume.
    pub(crate) fn detile_mip(
        &self,
        source: &[u8],
        level: u32,
        first_layer: u32,
        layer_count: u32,
        destination: &mut [u8],
    ) -> Result<(), &'static str> {
        let mip = self
            .mips
            .get(level as usize)
            .ok_or("startup TXD mip index out of range")?;
        let source = source
            .get(..self.source_bytes)
            .ok_or("short startup TXD source")?;
        if layer_count == 0
            || first_layer
                .checked_add(layer_count)
                .is_none_or(|end| end > self.array_layers)
        {
            return Err("startup TXD layer range is out of bounds");
        }
        let bytes = mip
            .tight_layer_bytes
            .checked_mul(layer_count as usize)
            .ok_or("startup TXD tight output size overflow")?;
        if destination.len() != bytes {
            return Err("startup TXD destination must be one exact tight mip span");
        }

        let [tile_w, tile_h, tile_depth] = self.tile;
        let [x_bits, y_bits, z_bits] = self.axes;
        let [x_origin, y_origin] = mip.tail_origin.unwrap_or([0, 0]);
        let [columns, rows] = mip.elements;
        let depth = mip.extent[2] as usize;
        let stride = self.source_layer_or_slab_stride;
        let x_offsets: Vec<_> = (0..columns)
            .map(|column| {
                let x = column + x_origin;
                (x / tile_w) * TILE_BYTES + axis_offset(x, x_bits)
            })
            .collect();

        for (layer, dst) in destination
            .chunks_exact_mut(mip.tight_layer_bytes)
            .enumerate()
        {
            let layer_base = mip.source_offset + (first_layer as usize + layer) * stride;
            for z in 0..depth {
                let slab_base = layer_base + (z / tile_depth) * stride + axis_offset(z, z_bits);
                for row in 0..rows {
                    let y = row + y_origin;
                    let tile_row = y / tile_h * mip.source_tiles_per_row * TILE_BYTES;
                    let row_base = slab_base + tile_row + axis_offset(y, y_bits);
                    let dst_start = (z * rows + row) * mip.tight_row_bytes;
                    let dst_row = &mut dst[dst_start..dst_start + mip.tight_row_bytes];
                    for (dst_element, &x_offset) in
                        dst_row.chunks_exact_mut(self.element_bytes).zip(&x_offsets)
                    {
                        let offset = row_base + x_offset;
                        dst_element.copy_from_slice(&source[offset..offset + self.element_bytes]);
                    }
                }
            }
        }
        Ok(())
    }
}

fn axis_offset(coordinate: usize, bits: &[u8]) -> usize {
    bits.iter()
        .enumerate()
        .fold(0, |address, (index, position)| {
            address | (((coordinate >> index) & 1) << position)
        })
}
