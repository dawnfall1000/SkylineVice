//! Source-pinned single-image adapter for CS137..154. Edited ISA is ONLY input
//! to the shared lowerer, never a guest executable or descriptor-heap mirror.
use super::*;
#[path = "../stage_sha256.rs"]
mod digest;
#[path = "reveal_pins.rs"]
mod pins;

pub const VERSION: u32 = 1;
pub fn sampled_path() -> ResourcePath {
    ResourcePath::user(2, 0x10100)
}
struct Edit {
    pc: usize,
    before: &'static [u32],
    after: &'static [u32],
}
struct StagePin {
    ordinal: u32,
    code_len: usize,
    archive_offset: u64,
    header_sha: [u8; 32],
    code_sha: [u8; 32],
    transformed_sha: [u8; 32],
    edits: &'static [Edit],
}
/// Immutable pipeline identity includes both originals, version and actual edited
/// code. Descriptor numbers/push layout always come from fresh reflection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PipelineIdentity {
    pub ordinal: u32,
    pub version: u32,
    pub header_sha: [u8; 32],
    pub code_sha: [u8; 32],
    pub transformed_sha: [u8; 32],
}
pub(super) fn transform(
    ordinal: u32,
    header: &[u8],
    code: &[u8],
) -> Result<(Vec<u8>, PipelineIdentity)> {
    let pin = pins::PINS
        .iter()
        .find(|p| p.ordinal == ordinal)
        .context("not a closed reveal stage")?;
    ensure!(
        header.len() == 304
            && code.len() == pin.code_len
            && digest::sha256(header) == pin.header_sha
            && digest::sha256(code) == pin.code_sha,
        "reveal adapter requires exact original selected code/header CS{ordinal}"
    );
    let mut out = code.to_vec();
    apply_edits(&mut out, pin.edits)?;
    ensure!(
        digest::sha256(&out) == pin.transformed_sha,
        "reveal adapter output differs from closed source recipe"
    );
    Ok((
        out,
        PipelineIdentity {
            ordinal,
            version: VERSION,
            header_sha: pin.header_sha,
            code_sha: pin.code_sha,
            transformed_sha: pin.transformed_sha,
        },
    ))
}
fn apply_edits(code: &mut [u8], edits: &[Edit]) -> Result<()> {
    let mut previous_end = 0;
    for e in edits {
        let end =
            e.pc.checked_add(
                e.before
                    .len()
                    .checked_mul(4)
                    .context("edit length overflow")?,
            )
            .context("edit end overflow")?;
        ensure!(
            e.pc % 4 == 0
                && e.pc >= previous_end
                && !e.before.is_empty()
                && e.before.len() == e.after.len()
                && end <= code.len(),
            "overlapping/unaligned/short reveal edit"
        );
        for (i, w) in e.before.iter().enumerate() {
            ensure!(
                code[e.pc + i * 4..e.pc + i * 4 + 4] == w.to_le_bytes(),
                "reveal edit original word mismatch at {:x}",
                e.pc + i * 4
            );
        }
        for (i, w) in e.after.iter().enumerate() {
            code[e.pc + i * 4..e.pc + i * 4 + 4].copy_from_slice(&w.to_le_bytes());
        }
        previous_end = end;
    }
    Ok(())
}
pub(super) fn sampled_descriptor(lowered: &Lowered) -> Result<&sv_shader::Descriptor> {
    sampled_descriptor_list(&lowered.descriptors)
}
fn sampled_descriptor_list(
    descriptors: &[sv_shader::Descriptor],
) -> Result<&sv_shader::Descriptor> {
    require_original_descriptors_without_arrays(descriptors)?;
    let mut found = descriptors.iter().filter(|d| d.source == sampled_path());
    let d = found
        .next()
        .context("direct reveal sampled binding missing after reflection")?;
    ensure!(
        found.next().is_none()
            && d.set == 0
            && !d.writable
            && d.kind
                == (DescKind::SampledImage {
                    dim: sv_shader::ImageDim::D2,
                    arrayed: false,
                    ms: false,
                    comp: Comp::Float
                })
            && d.detail == sv_shader::BindingDetail::Single,
        "direct reveal descriptor is not one read-only float2D image"
    );
    Ok(d)
}

/// The selected frame's coherent real owner13 acquisition plus an independent
/// actual-content writer dependency. No buffer upload, clear, ordinal, label or
/// allocation receipt is treated as image content.
pub struct RevealSamplingInput {
    frame: super::super::interface::FrameIdentity,
    source: sv_frame::startup_scene_registry::Scene13SourceLease,
    expected: sv_frame::startup_scene_registry::Scene13SourceIdentity,
    sampled: ImageInput,
    dependency: Arc<WrittenDependency>,
}
impl RevealSamplingInput {
    /// `dependency` must describe the actual selected CS280 content producer (or
    /// source-selected retained earlier content). Its unsafe constructor's write
    /// contract applies. The integrated scene13 reservation may be prepared here,
    /// but is not a write receipt: require() refuses it until exact CS280 records.
    /// The tracker and exact command completion are rechecked
    /// before recording. `frame` is the parent snapshot, not an output generation.
    pub fn from_source(
        frame: super::super::interface::FrameIdentity,
        source: sv_frame::startup_scene_registry::Scene13SourceLease,
        expected: sv_frame::startup_scene_registry::Scene13SourceIdentity,
        content_publication: NonZeroU64,
        dependency: Arc<WrittenDependency>,
    ) -> Result<Arc<Self>> {
        ensure!(
            frame.publication != 0,
            "missing reveal consuming-frame publication"
        );
        sv_frame::startup_scene_registry::validate_scene13_source(&source, expected)?;
        let p = source.primary();
        let sampled = ImageInput {
            engine_backing: p.backing_identity.get(),
            publication: content_publication,
            image: p.image,
            view: p.view,
            format: p.format,
            usage: p.effective_usage,
            range: p.range,
            total_mips: 1,
            total_layers: 1,
            backing_extent: [p.extent.width, p.extent.height],
            lease: source.lease(),
        };
        validate_source_facts(&sampled, p, source.storage(), &dependency)?;
        Ok(Arc::new(Self {
            frame,
            source,
            expected,
            sampled,
            dependency,
        }))
    }
    pub fn identity(&self) -> sv_frame::startup_scene_registry::Scene13SourceIdentity {
        self.expected
    }
    pub fn frame(&self) -> super::super::interface::FrameIdentity {
        self.frame
    }
    pub fn sampled(&self) -> &ImageInput {
        &self.sampled
    }
    /// The CS280 content dependency of `sampled`. A second descriptor of the
    /// same scene13 image (0CDE1598 `USER[2]+0x3e0`) binds it from this same
    /// lease and receipt, as a sampled read.
    pub fn dependency(&self) -> &Arc<WrittenDependency> {
        &self.dependency
    }
    fn validate(&self, frame: super::super::interface::FrameIdentity) -> Result<()> {
        require_frame(self.frame, frame)?;
        sv_frame::startup_scene_registry::validate_scene13_source(&self.source, self.expected)?;
        validate_source_facts(
            &self.sampled,
            self.source.primary(),
            self.source.storage(),
            &self.dependency,
        )
    }
    pub(super) fn bind(&self, lowered: &Lowered, packet: &mut BindingPacket) -> Result<()> {
        let d = sampled_descriptor(lowered)?;
        require_intercepted_path(packet, d.binding)?;
        packet.bindings.push(Binding {
            source: sampled_path(),
            binding: d.binding,
            resource: Resource::Image {
                info: vk::DescriptorImageInfo::default()
                    .image_view(self.sampled.view)
                    .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
                format: self.sampled.format,
                comp: Comp::Float,
                dim: sv_shader::ImageDim::D2,
                arrayed: false,
                multisampled: false,
                storage: false,
                mip_count: 1,
            },
            lease: self.sampled.lease.clone(),
        });
        packet.uses.push(InputUse::Image {
            path: sampled_path(),
            image: self.sampled.clone(),
            dependency: Some(self.dependency.clone()),
            storage: false,
            write: false,
        });
        Ok(())
    }
    pub(super) fn preflight(&self, frame: super::super::interface::FrameIdentity) -> Result<()> {
        self.validate(frame)
    }
}
fn validate_source_facts(
    sampled: &ImageInput,
    p: &sv_frame::startup_scene_registry::Scene13SourceView,
    s: &sv_frame::startup_scene_registry::Scene13SourceView,
    dependency: &WrittenDependency,
) -> Result<()> {
    validate_source_views(sampled, p, s)?;
    require_content(sampled, dependency.resource, dependency.publication)?;
    Ok(())
}
fn validate_source_views(
    sampled: &ImageInput,
    p: &sv_frame::startup_scene_registry::Scene13SourceView,
    s: &sv_frame::startup_scene_registry::Scene13SourceView,
) -> Result<()> {
    sampled.validate()?;
    ensure!(
        sampled.engine_backing == p.backing_identity.get()
            && sampled.image == p.image
            && sampled.view == p.view
            && sampled.format == vk::Format::R32_SFLOAT
            && sampled.format == p.format
            && sampled.usage == vk::ImageUsageFlags::SAMPLED
            && p.effective_usage == sampled.usage
            && p.samples == vk::SampleCountFlags::TYPE_1
            && same_range(sampled.range, p.range)
            && sampled.range.aspect_mask == vk::ImageAspectFlags::COLOR
            && sampled.range.base_mip_level == 0
            && sampled.range.level_count == 1
            && sampled.range.base_array_layer == 0
            && sampled.range.layer_count == 1
            && [sampled.total_mips, sampled.total_layers] == [1, 1]
            && sampled.backing_extent == [p.extent.width, p.extent.height]
            && p.image == s.image
            && p.backing_identity == s.backing_identity
            && same_range(p.range, s.range)
            && p.view != s.view
            && s.effective_usage == vk::ImageUsageFlags::STORAGE,
        "reveal must sample the real owner13 primary, not its storage/depth/other alias"
    );
    Ok(())
}

pub(super) fn require_frame(
    expected: super::super::interface::FrameIdentity,
    actual: super::super::interface::FrameIdentity,
) -> Result<()> {
    ensure!(
        expected.publication != 0 && expected == actual,
        "reveal source belongs to another frame/scene selection"
    );
    Ok(())
}
fn require_content(
    sampled: &ImageInput,
    resource: WrittenResource,
    publication: NonZeroU64,
) -> Result<()> {
    ensure!(
        resource == sampled.written_resource() && publication == sampled.publication,
        "reveal content receipt is not this allocation/content generation"
    );
    Ok(())
}
fn require_intercepted_path(packet: &BindingPacket, binding: u32) -> Result<()> {
    ensure!(
        !packet
            .bindings
            .iter()
            .any(|b| b.source == sampled_path() || b.binding == binding)
            && !packet.uses.iter().any(|u| u.path() == &sampled_path()),
        "native reveal sampled path must be intercepted before ordinary BindTables resolution"
    );
    Ok(())
}

#[cfg(test)]
#[path = "reveal_tests.rs"]
mod tests;
