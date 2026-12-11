//! Context-free geometry for the retail world item's classic Path B.
//!
//! The list producer owns the group/index; the shader producer owns pass and
//! fixed-function vertex input. This service owns neither and records no work.

use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_prim::native_raster::DrawSpec;
use sv_prim::startup_prim_rawview::{RootBacking, resolve_root};
use sv_prim::startup_reader_draws::{BufferSlice, DrawCall};

use super::title_mem::TitleMemory;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Pass {
    /// Producer has identified the classic indexed, fixed-function input pass.
    Classic,
    RawVertexPulling,
    Ngg,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Selection {
    /// A nonnull item+0x38 may enter Path A; never substitute Path B for it.
    RequireAbsent,
    /// The caller has proved the Path A selection gate is unreachable for this item.
    ProvenPathAUnreachable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum UnsupportedRoute {
    PathAMeshletSelection,
    RawVertexPulling,
    Ngg,
}

impl std::fmt::Display for UnsupportedRoute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::PathAMeshletSelection => "world item: Path A meshlet selection is unsupported",
            Self::RawVertexPulling => "world item: raw vertex pulling is unsupported",
            Self::Ngg => "world item: NGG/fast launch is unsupported",
        })
    }
}

impl std::error::Error for UnsupportedRoute {}

/// Inputs to the declaration/layout join, not a decoded Vulkan layout. The
/// shader producer must apply the pass input mask, semantic remap and the
/// source format/offset/presence fields, not just reuse the root stride.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct VertexSource {
    pub root: usize,
    /// Native allocation identity used by the declaration/layout join.
    pub generation: u64,
    pub declaration: usize,
    pub layout: usize,
    pub count: u32,
    pub stride: u16,
}

/// One coherent publication. The slice offset is the root base in the buffer,
/// not a descriptor or a title memory address.
#[derive(Clone)]
pub(crate) struct LeasedRoot {
    pub root: usize,
    pub generation: u64,
    pub slice: BufferSlice,
}

#[derive(Clone)]
pub(crate) struct GeometryPacket {
    pub group: usize,
    pub item_index: u32,
    pub item: usize,
    pub meshlet_selection: Option<usize>,
    pub meshlet_wrapper: Option<usize>,
    pub vertex_source: VertexSource,
    vertex: LeasedRoot,
    index: LeasedRoot,
    pub index_type: vk::IndexType,
    pub index_count: u32,
}

/// One binding proved by the shader/declaration join to read the item's VB.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VertexBinding {
    pub description: vk::VertexInputBindingDescription,
    pub root_offset: u64,
    pub range: u64,
}

/// Complete fixed-function input from the shader producer for this acquisition.
/// The pipeline must use these same descriptions and attributes and the packet's
/// topology without primitive restart. A dummy or other-root stream cannot be
/// represented here and must not be relabelled as a stream of this VB. The
/// producer guarantees that index values fetch within every supplied slice.
pub(crate) struct ClassicVertexInput<'a> {
    pub source: VertexSource,
    pub bindings: &'a [VertexBinding],
    pub attributes: &'a [vk::VertexInputAttributeDescription],
}

impl GeometryPacket {
    pub(crate) const TOPOLOGY: vk::PrimitiveTopology = vk::PrimitiveTopology::TRIANGLE_LIST;

    pub(crate) fn vertex(&self) -> &LeasedRoot {
        &self.vertex
    }

    pub(crate) fn index(&self) -> &LeasedRoot {
        &self.index
    }

    /// Overwrite only geometry fields once the layout and slices are checked.
    /// The draw retains the exact leases even if the packet is dropped and the
    /// root addresses are reused before recording.
    pub(crate) fn fill_draw_spec(
        &self,
        input: &ClassicVertexInput<'_>,
        spec: &mut DrawSpec,
    ) -> Result<()> {
        ensure!(
            input.source == self.vertex_source,
            "world item: vertex input does not match the acquired source"
        );
        let mut vertex = Vec::with_capacity(input.bindings.len());
        for binding in input.bindings {
            let number = binding.description.binding;
            ensure!(
                !vertex.iter().any(|(n, _)| *n == number),
                "world item: duplicate vertex binding {number}"
            );
            vertex.push((
                number,
                sub_slice(&self.vertex.slice, binding.root_offset, binding.range)
                    .with_context(|| format!("world item: vertex binding {number}"))?,
            ));
        }
        for attribute in input.attributes {
            ensure!(
                vertex.iter().any(|(n, _)| *n == attribute.binding),
                "world item: vertex attribute {} has no supplied binding {}",
                attribute.location,
                attribute.binding
            );
        }

        spec.vertex = vertex;
        spec.index = Some((self.index.slice.clone(), self.index_type));
        spec.call = DrawCall::Indexed {
            index_count: self.index_count,
            first_index: 0,
            vertex_offset: 0,
            instances: 1,
        };
        Ok(())
    }
}

/// The list caller must supply an in-bounds index and keep the title group,
/// item and roots live/stable for the read on their owning thread. The live
/// `TitleMemory` is not a guard against dangling title pointers. The root
/// producers must publish storage suitable for vertex/index use respectively;
/// `RootBacking` does not expose usage flags.
pub(crate) fn acquire(
    mem: &dyn TitleMemory,
    image: usize,
    group: usize,
    index: u32,
    pass: Pass,
    selection: Selection,
) -> Result<GeometryPacket> {
    acquire_with(mem, image, group, index, pass, selection, resolve_root)
}

fn acquire_with(
    mem: &dyn TitleMemory,
    image: usize,
    group: usize,
    index: u32,
    pass: Pass,
    selection: Selection,
    mut resolve: impl FnMut(usize, usize) -> Result<Option<RootBacking>>,
) -> Result<GeometryPacket> {
    // Retail item_entry: group+8 points to the array of item pointers.
    let array = required_ptr(mem, group, 8, "item array")?;
    let slot = usize::try_from(index)?
        .checked_mul(8)
        .context("world item: array index overflows")?;
    let item = required_ptr(mem, array, slot, "item")?;
    let meshlet_selection = optional_ptr(mem, item, 0x38)?;
    if meshlet_selection.is_some() && selection == Selection::RequireAbsent {
        return Err(UnsupportedRoute::PathAMeshletSelection.into());
    }
    match pass {
        Pass::Classic => {}
        Pass::RawVertexPulling => return Err(UnsupportedRoute::RawVertexPulling.into()),
        Pass::Ngg => return Err(UnsupportedRoute::Ngg.into()),
    }

    let vertex_root = required_ptr(mem, item, 8, "vertex root")?;
    let index_root = required_ptr(mem, item, 0x10, "index root")?;
    // Never use the wrapper as a pass classifier or a classic buffer source.
    let meshlet_wrapper = optional_ptr(mem, item, 0x40)?;
    let mut vertex_source = VertexSource {
        root: vertex_root,
        generation: 0, // filled from the single coherent acquisition below
        declaration: required_ptr(mem, item, 0x20, "vertex declaration")?,
        layout: required_ptr(mem, vertex_root, 0x40, "vertex layout")?,
        count: count(mem, vertex_root)?,
        stride: stride(mem, vertex_root)?,
    };

    // Native storage contract accepts the proved two- and four-byte index widths.
    // Stock treats other widths as 16-bit; that does not prove their native storage.
    let index_stride = stride(mem, index_root)?;
    let index_type = match index_stride {
        2 => vk::IndexType::UINT16,
        4 => vk::IndexType::UINT32,
        other => anyhow::bail!("world item: unsupported index element width {other}"),
    };
    let index_count = count(mem, index_root)?;
    // DrawSpec's recorder refuses an empty indexed draw; don't hand it one.
    ensure!(index_count != 0, "world item: empty indexed draw");
    let index_bytes = u64::from(index_count)
        .checked_mul(u64::from(index_stride))
        .context("world item: index byte count overflows")?;

    let vertex = acquire_root(image, vertex_root, "vertex", &mut resolve)?;
    vertex_source.generation = vertex.generation;
    let vertex_bytes = u64::from(vertex_source.count)
        .checked_mul(u64::from(vertex_source.stride))
        .context("world item: vertex byte count overflows")?;
    ensure!(
        vertex_bytes <= vertex.slice.range,
        "world item: vertex count exceeds leased range"
    );
    let mut index_backing = if index_root == vertex_root {
        vertex.clone()
    } else {
        acquire_root(image, index_root, "index", &mut resolve)?
    };
    ensure!(
        index_backing.slice.offset % u64::from(index_stride) == 0,
        "world item: index root base is not aligned to its element width"
    );
    index_backing.slice = sub_slice(&index_backing.slice, 0, index_bytes)
        .context("world item: index count exceeds leased range")?;

    Ok(GeometryPacket {
        group,
        item_index: index,
        item,
        meshlet_selection,
        meshlet_wrapper,
        vertex_source,
        vertex,
        index: index_backing,
        index_type,
        index_count,
    })
}

fn acquire_root(
    image: usize,
    root: usize,
    role: &str,
    resolve: &mut impl FnMut(usize, usize) -> Result<Option<RootBacking>>,
) -> Result<LeasedRoot> {
    let RootBacking {
        buffer,
        base,
        size,
        generation,
        lease,
    } = resolve(image, root)
        .with_context(|| format!("world item: resolve {role} root {root:#x}"))?
        .with_context(|| format!("world item: no native backing for {role} root {root:#x}"))?;
    ensure!(
        buffer != vk::Buffer::null() && size != 0 && base.checked_add(size).is_some(),
        "world item: invalid native backing for {role} root {root:#x}"
    );
    Ok(LeasedRoot {
        root,
        generation,
        slice: BufferSlice {
            buffer,
            offset: base,
            range: size,
            lease,
        },
    })
}

fn sub_slice(root: &BufferSlice, relative: u64, range: u64) -> Result<BufferSlice> {
    ensure!(
        range != 0
            && relative
                .checked_add(range)
                .is_some_and(|end| end <= root.range),
        "slice at root offset {relative} with length {range} exceeds {} bytes or is empty",
        root.range
    );
    let offset = root
        .offset
        .checked_add(relative)
        .context("world item: native slice offset overflows")?;
    Ok(BufferSlice {
        buffer: root.buffer,
        offset,
        range,
        lease: root.lease.clone(),
    })
}

fn field(base: usize, offset: usize, size: usize) -> Result<usize> {
    ensure!(base != 0, "world item: null title field base");
    let address = base
        .checked_add(offset)
        .context("world item: title field address overflows")?;
    address
        .checked_add(size)
        .context("world item: title field span overflows")?;
    Ok(address)
}

fn optional_ptr(mem: &dyn TitleMemory, base: usize, offset: usize) -> Result<Option<usize>> {
    let value = usize::try_from(mem.u64_at(field(base, offset, 8)?)?)?;
    Ok((value != 0).then_some(value))
}

fn required_ptr(mem: &dyn TitleMemory, base: usize, offset: usize, name: &str) -> Result<usize> {
    optional_ptr(mem, base, offset)?.with_context(|| format!("world item: missing {name}"))
}

fn count(mem: &dyn TitleMemory, root: usize) -> Result<u32> {
    mem.u32_at(field(root, 8, 4)?)
}

fn stride(mem: &dyn TitleMemory, root: usize) -> Result<u16> {
    Ok(mem.u16_at(field(root, 0xC, 2)?)? & 0xFFF)
}

#[cfg(test)]
mod tests;
