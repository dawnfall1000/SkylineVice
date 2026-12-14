//! Local selected-writer reservations. Preparation is not readiness: the only
//! fulfillment path is below the successful dispatch in record_processing_outputs.
use super::super::interface::{FrameIdentity, RayPath};
use super::*;
#[cfg(test)]
#[path = "receipt_join_tests.rs"]
mod tests;

pub(super) fn require_retirement(
    status: sv_frame::startup_frame_commands::GenerationStatus,
) -> Result<()> {
    ensure!(
        status == sv_frame::startup_frame_commands::GenerationStatus::Retired,
        "shadow producer has not retired (aborted/pending/recording is not completion)"
    );
    Ok(())
}

impl ClassificationSelection {
    pub fn clear_kernel(self) -> ClassifierKernel {
        if self.ray_counts {
            ClassifierKernel::UnifiedClearRay
        } else {
            ClassifierKernel::UnifiedClearRaster
        }
    }
    pub fn preflight_clear(self, kernel: ClassifierKernel) -> Result<()> {
        ensure!(
            kernel == self.clear_kernel(),
            "initialization clear/classification path mismatch"
        );
        Ok(())
    }
}
impl ArgumentsInitialized {
    pub fn frame(&self) -> FrameIdentity {
        self.frame
    }
    pub fn kernel(&self) -> ClassifierKernel {
        self.kernel
    }
}
impl PreparedInitialization {
    pub fn frame(&self) -> FrameIdentity {
        self.frame
    }
    pub fn kernel(&self) -> ClassifierKernel {
        self.kernel
    }
}
impl PreparedClassification {
    pub fn selection(&self) -> ClassificationSelection {
        self.selection
    }
    pub fn preflight_initialization(&self, init: &PreparedInitialization) -> Result<()> {
        self.preflight_clear_join(init.frame, init.kernel, &init.owner)
    }
    pub fn preflight_initialized(&self, init: &ArgumentsInitialized) -> Result<()> {
        self.preflight_clear_join(init.frame, init.kernel, &init.owner)
    }
    fn preflight_clear_join(
        &self,
        frame: FrameIdentity,
        kernel: ClassifierKernel,
        owner: &Arc<ClassifierOwner>,
    ) -> Result<()> {
        require_clear_selection(self.frame, self.selection, frame, kernel)?;
        ensure!(
            Arc::ptr_eq(&self.owner, owner),
            "classification uses another initialization generation"
        );
        Ok(())
    }
}
fn require_clear_selection(
    classification: FrameIdentity,
    selection: ClassificationSelection,
    initialized: FrameIdentity,
    kernel: ClassifierKernel,
) -> Result<()> {
    ensure!(
        classification == initialized && classification.publication != 0,
        "initialization/classification source frame mismatch"
    );
    selection.preflight_clear(kernel)
}
pub(super) fn validate_directional_path(path: RayPath) -> Result<()> {
    ensure!(
        path != RayPath::OffByTitle,
        "directional finalizer needs selected Base/Trinity path, not OffByTitle"
    );
    Ok(())
}
impl PreparedDirectional {
    pub fn frame(&self) -> FrameIdentity {
        self.frame
    }
    pub fn ray_path(&self) -> RayPath {
        self.ray_path
    }
    pub fn source_kind(&self) -> DirectionalSource {
        self.source_kind
    }
    pub fn preflight_selection(
        &self,
        frame: FrameIdentity,
        path: RayPath,
        source: DirectionalSource,
    ) -> Result<()> {
        require_directional_selection(
            self.frame,
            self.ray_path,
            self.source_kind,
            frame,
            path,
            source,
        )?;
        self.pass.preflight_frame(frame)
    }
}
fn require_directional_selection(
    actual_frame: FrameIdentity,
    actual_path: RayPath,
    actual_source: DirectionalSource,
    frame: FrameIdentity,
    path: RayPath,
    source: DirectionalSource,
) -> Result<()> {
    validate_directional_path(path)?;
    ensure!(actual_frame == frame, "directional source frame mismatch");
    ensure!(
        actual_path == path,
        "directional Base/Trinity path mismatch"
    );
    ensure!(
        actual_source == source,
        "directional selected source kind mismatch"
    );
    Ok(())
}

/// One source invocation, including repeated calls to the same original stage.
/// The parent freezes these values from its source-site-aware selected plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProcessingSite {
    pub source_va: NonZeroU64,
    pub invocation: u32,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ImageWriteRange {
    aspect: u32,
    mip: u32,
    mips: u32,
    layer: u32,
    layers: u32,
}
impl From<vk::ImageSubresourceRange> for ImageWriteRange {
    fn from(r: vk::ImageSubresourceRange) -> Self {
        Self {
            aspect: r.aspect_mask.as_raw(),
            mip: r.base_mip_level,
            mips: r.level_count,
            layer: r.base_array_layer,
            layers: r.layer_count,
        }
    }
}
pub(super) struct ReservedProcessingWrite {
    pub(super) frame: FrameIdentity,
    key: sv_frame::FrameGeneration,
    command: vk::CommandBuffer,
    site: ProcessingSite,
    ordinal: u32,
    path: ResourcePath,
    range: ImageWriteRange,
    lease: Lease,
}

impl PreparedCompute {
    /// Also checks pending reservations, without ever treating one as ready.
    pub fn preflight_frame(&self, frame: FrameIdentity) -> Result<()> {
        ensure!(frame.publication != 0, "missing source frame publication");
        ensure!(
            self.frame.is_none_or(|f| f == frame),
            "shadow compute source frame mismatch"
        );
        for usage in &self.uses {
            match usage {
                InputUse::Image {
                    image,
                    dependency: Some(d),
                    ..
                } => {
                    d.preflight_image(frame, image)?;
                }
                InputUse::Buffer {
                    dependency: Some(d),
                    ..
                } => {
                    if let Some(r) = &d.processing {
                        ensure!(r.frame == frame, "processing input source frame mismatch");
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}
impl WrittenDependency {
    fn reserve_processing(
        frame: FrameIdentity,
        site: ProcessingSite,
        ordinal: u32,
        path: ResourcePath,
        image: &ImageInput,
        rec: &Recording<'_>,
        family: u32,
    ) -> Result<Self> {
        require_recording(rec)?;
        image.validate()?;
        ensure!(
            frame.publication != 0
                && (131..=136).contains(&ordinal)
                && family != vk::QUEUE_FAMILY_IGNORED,
            "invalid processing source/frame/family"
        );
        let key = rec.key.context("missing processing frame owner")?;
        Ok(Self {
            segment: std::sync::OnceLock::new(),
            publication: image.publication,
            retired: std::sync::atomic::AtomicBool::new(false),
            queue_family: family,
            resource: image.written_resource(),
            produced: std::sync::atomic::AtomicBool::new(false),
            processing: Some(ReservedProcessingWrite {
                frame,
                key,
                command: rec.command,
                site,
                ordinal,
                path,
                range: image.range.into(),
                lease: image.lease.clone(),
            }),
        })
    }
    pub fn require_image(
        &self,
        rec: &Recording<'_>,
        frame: FrameIdentity,
        image: &ImageInput,
        family: u32,
    ) -> Result<()> {
        self.preflight_image(frame, image)?;
        self.require(
            rec,
            image.publication.get(),
            family,
            image.written_resource(),
        )
    }
    pub(super) fn preflight_image(&self, frame: FrameIdentity, image: &ImageInput) -> Result<()> {
        self.preflight_image_identity(image)?;
        if let Some(r) = &self.processing {
            ensure!(
                r.frame == frame,
                "processing reservation source frame mismatch"
            );
        }
        Ok(())
    }
    pub(super) fn preflight_image_identity(&self, image: &ImageInput) -> Result<()> {
        ensure!(
            self.resource == image.written_resource() && self.publication == image.publication,
            "processing reservation resource/publication mismatch"
        );
        if let Some(r) = &self.processing {
            ensure!(
                r.range == image.range.into(),
                "processing reservation image range mismatch"
            );
            ensure!(
                Arc::ptr_eq(&r.lease, &image.lease),
                "processing reservation owner lease mismatch"
            );
        }
        Ok(())
    }
    fn preflight_processing_writer(
        &self,
        frame: FrameIdentity,
        site: ProcessingSite,
        ordinal: u32,
        path: &ResourcePath,
        image: &ImageInput,
        rec: &Recording<'_>,
        family: u32,
    ) -> Result<()> {
        self.preflight_image(frame, image)?;
        let r = self
            .processing
            .as_ref()
            .context("missing selected processing reservation")?;
        ensure!(
            r.site == site && r.ordinal == ordinal && &r.path == path,
            "processing writer site/stage/binding changed"
        );
        ensure!(
            rec.key == Some(r.key) && rec.command == r.command && family == self.queue_family,
            "processing reservation recording segment/family changed"
        );
        ensure!(
            !self.is_produced() && self.segment.get().is_none(),
            "processing writer already fulfilled"
        );
        Ok(())
    }
    fn fulfill_processing(&self, rec: &Recording<'_>) -> Result<()> {
        // Private: caller has checked every output before dispatch. No public
        // fulfill API accepts a label or a caller assertion that a write happened.
        let r = self
            .processing
            .as_ref()
            .context("missing processing reservation")?;
        ensure!(
            rec.key == Some(r.key) && rec.command == r.command,
            "processing writer segment changed"
        );
        self.segment
            .set((r.key, rec.command))
            .map_err(|_| anyhow::anyhow!("processing writer already fulfilled"))?;
        self.produced.store(true, Ordering::Release);
        Ok(())
    }
}

/// Real destination lease and the SAME Arc shared with prepared consumers.
/// Before dispatch, written.is_produced() is false and require() refuses it.
#[derive(Clone)]
pub struct ProcessingOutput {
    pub image: ImageInput,
    pub written: Arc<WrittenDependency>,
    pub path: ResourcePath,
}
impl ProcessingOutput {
    pub fn input(&self, path: ResourcePath, sampled: ImageInput) -> Result<InputUse> {
        // A consumer may use a sampled view, but may not broaden the written
        // range, swap the backing allocation or re-mint a readiness receipt.
        ensure!(
            sampled.written_resource() == self.image.written_resource()
                && sampled.publication == self.image.publication
                && same_range(sampled.range, self.image.range)
                && Arc::ptr_eq(&sampled.lease, &self.image.lease),
            "processing sampled output alias mismatch"
        );
        sampled.validate()?;
        Ok(InputUse::Image {
            path,
            image: sampled,
            dependency: Some(self.written.clone()),
            storage: false,
            write: false,
        })
    }
}
/// Local wrapper: no second registry, resource allocation, submission or dummy.
/// It owns the exact already-prepared original shader and real output leases.
fn processing_ranges_overlap(a: vk::ImageSubresourceRange, b: vk::ImageSubresourceRange) -> bool {
    // Inputs already passed ImageInput::validate (finite normalized ranges).
    a.aspect_mask.intersects(b.aspect_mask)
        && a.base_mip_level < b.base_mip_level + b.level_count
        && b.base_mip_level < a.base_mip_level + a.level_count
        && a.base_array_layer < b.base_array_layer + b.layer_count
        && b.base_array_layer < a.base_array_layer + a.layer_count
}
pub struct PreparedProcessing {
    pass: PreparedCompute,
    frame: FrameIdentity,
    site: ProcessingSite,
    outputs: Vec<ProcessingOutput>,
}
impl PreparedProcessing {
    pub fn prepare(
        pass: PreparedCompute,
        frame: FrameIdentity,
        site: ProcessingSite,
        rec: &Recording<'_>,
        family: u32,
    ) -> Result<Self> {
        require_recording(rec)?;
        pass.preflight_frame(frame)?;
        let ShadowProgram::Processing(ordinal) = pass.program else {
            bail!("not selected processing");
        };
        let mut outputs = Vec::new();
        for usage in &pass.uses {
            if let InputUse::Image {
                path,
                image,
                storage: true,
                write: true,
                ..
            }
            | InputUse::Tracked {
                path,
                image,
                storage: true,
                write: true,
                ..
            } = usage
            {
                ensure!(
                    pass.writable_paths.contains(path),
                    "processing output is not reflected writable binding"
                );
                ensure!(
                    !outputs
                        .iter()
                        .any(|o: &ProcessingOutput| o.image.image == image.image
                            && processing_ranges_overlap(o.image.range, image.range)),
                    "overlapping processing output ranges cannot have independent publications"
                );
                let mut output = image.clone();
                output.publication = next_output_publication(image.publication)?.value();
                let written = Arc::new(WrittenDependency::reserve_processing(
                    frame,
                    site,
                    ordinal,
                    path.clone(),
                    &output,
                    rec,
                    family,
                )?);
                outputs.push(ProcessingOutput {
                    image: output,
                    written,
                    path: path.clone(),
                });
            }
            if matches!(usage, InputUse::Buffer { write: true, .. }) {
                bail!("selected processing buffer-output frontier is not closed");
            }
        }
        ensure!(
            !outputs.is_empty(),
            "processing dispatch has no real reflected image outputs"
        );
        // No reflected writer may be omitted by marking its InputUse read-only.
        for path in &pass.writable_paths {
            ensure!(
                outputs.iter().any(|o| &o.path == path),
                "processing reflected writer omitted from output uses"
            );
        }
        Ok(Self {
            pass,
            frame,
            site,
            outputs,
        })
    }
    pub fn frame(&self) -> FrameIdentity {
        self.frame
    }
    pub fn site(&self) -> ProcessingSite {
        self.site
    }
    pub fn outputs(&self) -> &[ProcessingOutput] {
        &self.outputs
    }
    pub fn program(&self) -> ShadowProgram {
        self.pass.program
    }
    pub fn preflight_selection(&self, frame: FrameIdentity, site: ProcessingSite) -> Result<()> {
        ensure!(
            self.frame == frame && self.site == site,
            "processing selected frame/site mismatch"
        );
        self.pass.preflight_frame(frame)
    }
}
pub struct ProcessingResult {
    pub outputs: Vec<ProcessingOutput>,
    pub commands: NonZeroU32,
}
/// # Safety
/// Active frame-owned outside-rendering recording, and exact selected source
/// invocation. An error aborts the suffix; never submit or retry a partial suffix.
pub unsafe fn record_processing_outputs(
    prepared: PreparedProcessing,
    rec: &mut Recording<'_>,
    image_base: usize,
    queue_family: u32,
) -> Result<ProcessingResult> {
    require_recording(rec)?;
    let PreparedProcessing {
        pass,
        frame,
        site,
        outputs,
    } = prepared;
    pass.preflight_frame(frame)?;
    let ordinal = pass.program.ordinal()?;
    for o in &outputs {
        o.written.preflight_processing_writer(
            frame,
            site,
            ordinal,
            &o.path,
            &o.image,
            rec,
            queue_family,
        )?;
    }
    pass.bound.validate_recording(rec, false)?;
    pass.bound.validate_grid(pass.groups)?;
    preflight_dependencies(
        rec,
        image_base,
        &pass.uses,
        &pass.write_only_paths,
        None,
        queue_family,
    )?;
    retain_inputs(rec, &pass)?;
    transition_inputs(rec, image_base, &pass.uses, &pass.write_only_paths)?;
    unsafe { pass.bound.dispatch(rec, pass.groups) }?;
    // Only the actual successful dispatch fulfills these exact reservations.
    // The tracker transition above retained the destination and wrote its state;
    // subsequent consumers still record their real writer-to-reader barriers.
    for o in &outputs {
        o.written.fulfill_processing(rec)?;
    }
    Ok(ProcessingResult {
        outputs,
        commands: NonZeroU32::new(1).expect("one actual dispatch"),
    })
}
