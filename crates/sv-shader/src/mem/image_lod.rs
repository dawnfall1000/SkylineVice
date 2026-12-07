//! Native query emission for the weathering 2D filter profile. Offline SPIR-V validation cannot prove
//! texture-unit equivalence: the caller must verify the device, driver, native view and sampler first.
use super::{ApiDim, Comp, Emitter, ImageReq, ImgVar, Stage, cap, op};
use crate::api::DescKind;
use anyhow::{Context, Result, ensure};

// Both weathering S# literals: wrap or clamp-to-edge for all axes; normalized float coordinates,
// zero LOD bias, S# min/max [0, 4095/256], bilinear min/mag and nearest-mip selection. Keep the
// original view's accessible mip range/T# clamps as well; do not query a level-zero replacement view.
fn weathering_sampler(words: [u32; 4]) -> bool {
    matches!(words, [0 | 0x92, 0x00ff_f000, 0x0650_0000, 0])
}

fn channels(dmask: u8) -> Result<impl Iterator<Item = u32>> {
    ensure!(
        matches!(dmask, 1..=3),
        "image_get_lod DMASK {dmask:#x} is outside the two-result LOD pair"
    );
    Ok((0..2).filter(move |&channel| dmask & (1 << channel) != 0))
}

impl Emitter<'_, '_> {
    pub(super) fn img_get_lod(&mut self, req: &ImageReq<u32>, img: &ImgVar) -> Result<Vec<u32>> {
        let channels = channels(req.inst.dmask)?;
        ensure!(
            !req.inst.unorm && !req.inst.d16,
            "image_get_lod requires normalized coordinates and 32-bit LOD results"
        );
        ensure!(
            !img.storage && img.dim == ApiDim::D2 && !img.arrayed && img.comp == Comp::Float,
            "image_get_lod requires a non-array sampled float 2D view"
        );
        ensure!(
            !self.state.image_counts.contains_key(&req.image),
            "image_get_lod through an indexed image has no verified uniform derivative descriptor"
        );
        let sampler = req
            .sampler
            .context("image_get_lod without a reflected sampler")?;
        ensure!(
            matches!(self.state.reflection.bindings.get(sampler).map(|b| &b.kind),
                Some(DescKind::Sampler { static_words: Some(words) }) if weathering_sampler(*words)),
            "image_get_lod sampler does not match the weathering zero-bias nearest-mip clamp profile"
        );
        ensure!(
            self.cx.input.stage == Stage::Pixel && self.cx.projected_wqm_at(self.cx.cur),
            "image_get_lod requires a fragment whole-quad projection at the query site"
        );
        ensure!(
            self.cx.native_image_query_lod,
            "image_get_lod needs a verified native query: RDNA2 mip selection/LOD precision and partial-quad derivatives are not guaranteed by Vulkan"
        );

        // The driver emits this in converged control flow, including helper invocations. Do not put
        // a per-lane EXEC/SCC branch around it or zero the coordinates of an inactive lane. The
        // generic image lowerer predicates only the compacted VGPR writes with the title EXEC/arm.
        let (sample, _) = self.sampled(req, img)?;
        let coord = self.float_coords(req)?;
        let b = &mut self.cx.b;
        b.capability(cap::IMAGE_QUERY);
        let tf = b.t_f32;
        let pair_type = b.vec(tf, 2);
        // Vulkan LOD Query: x = selected (clamped) mip relative to the view base, y = biased
        // lambda before the clamps. Neither a manual clamp of y nor two copies of x preserve it.
        let pair = b.emit(op::IMAGE_QUERY_LOD, pair_type, &[sample, coord]);
        Ok(channels
            .map(|channel| {
                let lod = b.emit(op::COMPOSITE_EXTRACT, tf, &[pair, channel]);
                b.tu(lod)
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lod_channels_compact_in_x_then_y_order() {
        for (mask, expected) in [(1, vec![0]), (2, vec![1]), (3, vec![0, 1])] {
            assert_eq!(channels(mask).unwrap().collect::<Vec<_>>(), expected);
        }
        for mask in [0, 4, 5, 8, 15] {
            assert!(channels(mask).is_err());
        }
    }

    #[test]
    fn lod_sampler_does_not_replace_bias_clamps_or_mip_filter() {
        let repeat = [0, 0x00ff_f000, 0x0650_0000, 0];
        assert!(weathering_sampler(repeat));
        assert!(weathering_sampler([0x92, repeat[1], repeat[2], 0]));
        for (i, flag) in [(0, 1 << 15), (1, 0x100), (2, 1), (2, 1 << 27)] {
            let mut other = repeat;
            other[i] ^= flag;
            assert!(!weathering_sampler(other));
        }
    }
}
