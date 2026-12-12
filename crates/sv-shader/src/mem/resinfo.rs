//! Resource queries on native views. A storage descriptor exposes one selected mip;
//! it cannot answer queries about the backing image's full sampled mip chain.
use super::local_literal::vgpr_literal;
use super::{AddrComp, ApiDim, Cmp, Emit, Emitter, ImageReq, ImgVar, op};
use anyhow::{Result, ensure};

pub(super) fn lower(
    em: &mut Emitter<'_, '_>,
    req: &ImageReq<u32>,
    img: &ImgVar,
) -> Result<Vec<u32>> {
    let mask = req.inst.dmask;
    let width_only = img.dim == ApiDim::D1 && !img.arrayed && !img.storage && mask == 1;
    ensure!(
        width_only || (matches!(img.dim, ApiDim::D2 | ApiDim::D3) && mask != 0 && mask & !0xb == 0),
        "image_get_resinfo requires sampled 1D width or 2D/3D width/height/level-count channels"
    );
    if img.storage {
        ensure!(
            mask & 8 == 0 && vgpr_literal(em.cx.prog, em.cx.cur, req.inst.addr_vgpr(0)) == Some(0),
            "storage image_get_resinfo requires a proven zero-relative mip and width/height only"
        );
    }
    let (image, live) = em.image_operand(req, img)?;
    let t = em.cx.b.t_u32;
    let zero = em.cx.b.ku(0);
    let size_components = if img.arrayed || img.dim == ApiDim::D3 {
        3
    } else {
        2
    };
    let (size, valid_size, levels) = if img.storage {
        let ty = em.cx.b.vec(t, size_components);
        (
            Some(em.cx.b.emit(op::IMAGE_QUERY_SIZE, ty, &[image])),
            live,
            None,
        )
    } else {
        let levels = em.cx.b.emit(op::IMAGE_QUERY_LEVELS, t, &[image]);
        let mip = Emitter::addr_of(req, AddrComp::Lod)?;
        let valid_mip = em.cmp(Cmp::Ult, mip, levels);
        let valid_size = em.and_bool(live, valid_mip);
        let size = if mask & 3 != 0 {
            let safe_mip = em.sel(valid_mip, mip, zero);
            // OpImageQuerySizeLod on a non-array 1D view returns a scalar.
            let ty = if width_only { t } else { em.cx.b.vec(t, size_components) };
            Some(
                em.cx
                    .b
                    .emit(op::IMAGE_QUERY_SIZE_LOD, ty, &[image, safe_mip]),
            )
        } else {
            None
        };
        (size, valid_size, Some(levels))
    };
    let mut result = Vec::new();
    if let Some(size) = size {
        for i in 0..2 {
            if mask & (1 << i) != 0 {
                let extent = if width_only { size } else { em.cx.b.emit(op::COMPOSITE_EXTRACT, t, &[size, i]) };
                result.push(em.sel(valid_size, extent, zero));
            }
        }
    }
    if mask & 8 != 0 {
        let levels = levels.expect("level-count mask only admitted for sampled views");
        result.push(em.sel(live, levels, zero));
    }
    Ok(result)
}
