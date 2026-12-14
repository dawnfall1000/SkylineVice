//! VS5146 PC 015C reads the four-layer shadow record from USER[2]+3A0h.
//! The caller verifies the mounted code hash and resolves the six D2 views.
use super::*;

const IMAGES: usize = 6;

#[derive(Debug)]
pub(in crate::native_geometry) struct Layout(Material<1>);

pub(in crate::native_geometry) fn claim(
    plan: &mut BindPlan,
    program: &binder::StageProgram<'_>,
    semantic: u16,
) -> Result<Layout> {
    let mesh = program.lowered;
    ensure!(
        program.flags == MESH
            && mesh.stage == sv_shader::Stage::Mesh
            && (mesh.key.family, mesh.key.ordinal) == (0, 5146)
            && plan.stages.len() == 1
            && plan.stages[0].flags == MESH,
        "expected the mesh-only VS5146 shadow pass"
    );
    let original = record_binding(&mesh.descriptors, 0x3a0)?;
    let (array, count) = typed_bindings(&mesh.descriptors, ImageDim::D2, false)?;
    ensure!(
        (original, array, count) == (7, 9, 25),
        "unexpected VS5146 material bindings {original}/{array}/{count}"
    );
    let record = mapped(plan, MESH, original)?;
    let key = claim_record(plan, record, 116, MESH)?;
    ensure!(
        semantic != 0 && key.slot == semantic >> 2,
        "VS5146 class 0 semantic 7B09BD38 id={semantic:#x} does not match {key:?}"
    );
    let (array, count) = claim_bank(plan, MESH, array, count, ImageDim::D2, false)?;
    // VS5146 indexes six local views directly. MS5142 and MS5160 use
    // a separate seeded table with at least seventeen entries.
    plan.bindings.iter_mut().find(|b| b.binding == array)
        .context("missing VS5146 material array")?.source = Source::ShadowMeshImages;
    Ok(Layout(Material {
        record,
        arrays: [array],
        counts: [count],
    }))
}

impl Layout {
    pub(in crate::native_geometry) fn destinations(&self) -> [u32; 3] {
        [self.0.record, self.0.arrays[0], self.0.counts[0]]
    }

    pub(in crate::native_geometry) fn writes(
        &self,
        image: usize,
        plan: &mut BindPlan,
        limits: &vk::PhysicalDeviceLimits,
        record: &[u8],
        images: Vec<NativeBinding>,
    ) -> Result<Vec<DescriptorWrite>> {
        ensure!(
            record.len() >= IMAGES * 4 && images.len() == IMAGES,
            "VS5146 needs six image indices and six views, got {} bytes and {} views",
            record.len(),
            images.len()
        );
        let array = plan
            .bindings
            .iter()
            .find(|b| b.binding == self.0.arrays[0])
            .context("missing VS5146 material array")?;
        for view in &images {
            binder::check_native(array, view)?;
        }
        ensure!(array.source == Source::ShadowMeshImages && plan.descriptor_count(array) == IMAGES as u32,
            "VS5146 image layout changed");
        self.0.writes(image, plan, limits, record, [images])
    }
}
