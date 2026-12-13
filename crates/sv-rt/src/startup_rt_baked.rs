//! Checked bridge from sampled PSR_BVHL BVH4 primitive references to native
//! triangle build inputs. This does not transplant console hierarchy nodes.
//!
//! The caller owns the engine join: one same-generation raster lease per baked
//! geometry, explicit primitive-to-index mapping, evaluated local/slot transforms,
//! and independently recovered winding. Counts alone never prove that join.
//! BVH8 node/primitive/instance semantics are not decoded by this module. Use
//! [`reconstruct`] explicitly if decoded engine geometry is available instead.

use crate::startup_rt_build_seam::{self as seam, BakedDecoder, Input, Joined, Primitive, Row};
use crate::startup_rt_scene::Geometry;
use anyhow::{Context, Result, ensure};
use bvh_convert::bvh4_prims;
pub use bvh_convert::raster_geometry::{decode_meshlet_page, decode_quant24_page};

/// One row per baked geometry, in its verified source ordinal order.
/// Entry p gives the leased index-triple ordinal for baked local primitive p.
/// `u32::MAX` denotes an absent/unmapped slot; referencing it is an error.
/// Even an identity mapping must be supplied explicitly by the engine adapter.
#[derive(Clone, Copy)]
pub struct PrimitiveMap<'a> {
    /// Explicit raster slice ordinal for this baked geometry. Must be a permutation.
    pub raster_geometry: u32,
    pub index_triples: &'a [u32],
}

/// Adapter for the *sampled base* layout admitted by `bvh4_prims::decode`.
/// Neither a BVHN converted-cache header nor an unknown BVH8 layout is admitted.
pub struct Bvh4Decoder<'a> {
    pub maps: &'a [PrimitiveMap<'a>],
}

impl BakedDecoder for Bvh4Decoder<'_> {
    fn decode(&self, packed: &[u8], live: &mut dyn FnMut(Primitive) -> Result<()>) -> Result<()> {
        let (capacity, _) = seam::baked_header(packed, u64::MAX)?;
        let packed = packed
            .get(..usize::try_from(capacity)?)
            .context("PSR_BVHL capacity exceeds the leased byte range")?;
        ensure!(
            packed.len() <= 32 << 20,
            "PSR_BVHL exceeds 32 MiB reference-decode budget; chunk or use explicit engine-geometry reconstruction"
        );
        let decoded = bvh4_prims::decode(packed).map_err(|why| {
            anyhow::anyhow!(
                "PSR_BVHL sampled BVH4 reference decode failed: {why:?}; unknown layouts (including BVH8) require semantic decoding or explicit engine-geometry reconstruction"
            )
        })?;
        let declared = u32::from_le_bytes(
            packed
                .get(0x6c..0x70)
                .context("missing PSR geometry count")?
                .try_into()?,
        );
        ensure!(
            self.maps.len() == declared as usize,
            "baked geometry count {declared} differs from verified mapping count {}",
            self.maps.len()
        );
        let mut raster_ordinals = std::collections::HashSet::new();
        ensure!(
            self.maps
                .iter()
                .all(|map| map.raster_geometry < declared
                    && raster_ordinals.insert(map.raster_geometry)),
            "baked geometry mapping is not a one-to-one raster permutation"
        );
        for reference in decoded.references.into_iter().flatten() {
            let geometry = reference.geometry;
            let primitive = reference.primitive_id;
            let map = self
                .maps
                .get(geometry as usize)
                .context("missing baked geometry mapping")?;
            let index_triple = *map.index_triples.get(primitive as usize).with_context(|| {
                format!("baked geometry {geometry} primitive {primitive} lacks a verified index-triple mapping")
            })?;
            // Spatial aliases survive decoding but seam::join deduplicates source
            // IDs. Bit31 is deliberately NOT used as winding or material alpha.
            live(Primitive {
                geometry: map.raster_geometry,
                source_geometry: geometry,
                primitive,
                index_triple,
                opaque: reference.opaque(),
            })?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConversionMode {
    /// BVH4 source primitive identity/opacity recovered; hierarchy rebuilt by Vulkan.
    Bvh4ReferencesRebuilt,
    /// Decoded raster/scene triangles, not a decoded packed BVH (including Pro/BVH8).
    EngineGeometryReconstructed,
}

pub struct Prepared {
    joined: Joined,
    pub mode: ConversionMode,
}

impl Prepared {
    /// Borrow through Registry::record; the registry copies staging data and
    /// owns its AS/input/scratch resources through its existing completion leases.
    /// Hit remaps and per-triangle opacity are part of this geometry.
    pub fn geometry(&self) -> Geometry<'_> {
        self.joined.geometry()
    }
}

/// No guest reads, alternate loader, geometry registry, or console context.
/// `row.key.generation` and `revision` must describe the leased raster content
/// and mapping, not just its allocation shape. Transform/material changes must
/// also change `revision` before registry reuse. The engine adapter retains its
/// input leases until this synchronous copy returns.
pub fn prepare_bvh4(row: &Row<'_>, maps: &[PrimitiveMap<'_>]) -> Result<Prepared> {
    ensure!(
        matches!(row.input, Input::Baked { .. }),
        "BVH4 conversion requires Input::Baked"
    );
    ensure!(
        maps.len() == row.raster.len(),
        "baked-to-raster geometry mapping is incomplete"
    );
    let mut ordinals = std::collections::HashSet::new();
    for (ordinal, map) in maps.iter().enumerate() {
        let raster = row
            .raster
            .get(map.raster_geometry as usize)
            .context("baked geometry mapping refers to an absent raster geometry")?;
        ensure!(
            ordinals.insert(map.raster_geometry),
            "baked geometry mapping is not a one-to-one permutation"
        );
        ensure!(
            map.index_triples.len() == raster.primitive_count as usize,
            "geometry {ordinal}: mapping length does not match source primitive domain"
        );
    }
    let joined = seam::join(row, &Bvh4Decoder { maps }).with_context(|| {
        format!(
            "BVH4 conversion object={:#x} generation={} revision={}",
            row.key.object, row.key.generation, row.revision
        )
    })?;
    Ok(Prepared {
        joined,
        mode: ConversionMode::Bvh4ReferencesRebuilt,
    })
}

struct NoBaked;
impl BakedDecoder for NoBaked {
    fn decode(&self, _: &[u8], _: &mut dyn FnMut(Primitive) -> Result<()>) -> Result<()> {
        anyhow::bail!("reconstruction must not invoke a packed decoder")
    }
}

/// Explicit fallback: preserve actual decoded engine geometry and transforms,
/// not guessed BVH8 references. Source primitive IDs on this path are the
/// decoded raster-triangle ordinals, NOT asserted to be packed BVH primitive IDs. A malformed baked input never silently becomes
/// successful conversion. The caller deliberately supplies Reconstructed input.
pub fn reconstruct(row: &Row<'_>) -> Result<Prepared> {
    ensure!(
        matches!(row.input, Input::Reconstructed { .. }),
        "engine-geometry reconstruction requires explicit Input::Reconstructed"
    );
    ensure!(
        matches!(
            row.input,
            Input::Reconstructed {
                mutability: crate::startup_rt_scene::Mutability::Static,
                ..
            }
        ),
        "deformed reconstruction needs a shared skinning output and stable per-geometry hit remaps; not implemented"
    );
    let joined = seam::join(row, &NoBaked).with_context(|| {
        format!(
            "RT reconstruction object={:#x} generation={} revision={}",
            row.key.object, row.key.generation, row.revision
        )
    })?;
    Ok(Prepared {
        joined,
        mode: ConversionMode::EngineGeometryReconstructed,
    })
}

#[cfg(test)]
#[path = "startup_rt_baked_tests.rs"]
pub(crate) mod tests;
