//! VS5146 reads the active cascade P and the ordinary 0634FD60 proxy's T pair.
use super::*;
use crate::native_mainview::job;
use sv_frame::{FrameGeneration, frame_graph::JobCtx};

const PROJECTION: SlotKey = SlotKey {
    stage: 1,
    table: Table::F,
    slot: 17,
    dword: 10,
};
const TRANSFORM: SlotKey = SlotKey {
    stage: 1,
    table: Table::A,
    slot: 282,
    dword: 8,
};

fn validate(original: u32, key: SlotKey, t_id: u16, p_id: u16) -> Result<()> {
    ensure!(
        t_id >> 2 == TRANSFORM.slot && p_id >> 2 == PROJECTION.slot,
        "VS5146 camera semantic mismatch T={t_id:#x} P={p_id:#x}"
    );
    ensure!(
        (original == 1 && key == PROJECTION) || (original == 5 && key == TRANSFORM),
        "unexpected VS5146 camera source b{original} {key:?}"
    );
    Ok(())
}

pub(super) fn resolve(
    ctx: &mut JobCtx<'_>,
    mem: &dyn TitleMemory,
    frame: FrameGeneration,
    projection: &DepthProjection,
    camera: usize,
    proxy: usize,
    original: u32,
    key: SlotKey,
) -> Result<BufferSlice> {
    ensure!(
        projection.frame == frame,
        "VS5146 cascade recording changed"
    );
    validate(original, key, projection.t_id, projection.p_id)?;
    if key == PROJECTION {
        // The camera publication checks the P range and ring generation.
        return Ok(projection.slice.buffer_slice());
    }

    ensure!(camera != 0 && proxy != 0, "missing VS5146 camera or proxy");
    let pair = super::super::depth_transform::model_transform(mem, camera, proxy)?;
    let uploads = job::upload_depth_material_rows(ctx, frame, &[pair])?;
    let [slice] = uploads.as_slice() else {
        bail!("VS5146 transform upload returned {} slices", uploads.len());
    };
    ensure!(
        slice.buffer != vk::Buffer::null()
            && slice.generation != 0
            && slice.range == 128
            && slice.offset % 16 == 0
            && slice.offset.checked_add(slice.range).is_some(),
        "invalid VS5146 transform receipt {slice:?}"
    );
    Ok(slice.buffer_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: u16 = 282 << 2;
    const P: u16 = 17 << 2;

    #[test]
    fn camera_slots_do_not_alias_other_bindings_or_tables() -> Result<()> {
        validate(1, PROJECTION, T, P)?;
        validate(5, TRANSFORM, T, P)?;
        assert!(validate(5, PROJECTION, T, P).is_err());
        assert!(validate(1, TRANSFORM, T, P).is_err());
        assert!(
            validate(
                1,
                SlotKey {
                    table: Table::A,
                    ..PROJECTION
                },
                T,
                P
            )
            .is_err()
        );
        assert!(
            validate(
                5,
                SlotKey {
                    stage: 0,
                    ..TRANSFORM
                },
                T,
                P
            )
            .is_err()
        );
        assert!(
            validate(
                5,
                SlotKey {
                    dword: 10,
                    ..TRANSFORM
                },
                T,
                P
            )
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn camera_slots_require_matching_published_semantics() {
        assert!(validate(5, TRANSFORM, 0, P).is_err());
        assert!(validate(1, PROJECTION, T, 0).is_err());
        assert!(validate(5, TRANSFORM, P, P).is_err());
        assert!(validate(1, PROJECTION, T, T).is_err());
        assert!(
            validate(
                1,
                SlotKey {
                    slot: 18,
                    ..PROJECTION
                },
                T,
                P + 4
            )
            .is_err()
        );
    }
}
