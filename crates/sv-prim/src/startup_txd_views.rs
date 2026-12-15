//! Native ownership for the view creation at retail ELF 0x00AC428B.
//!
//! The caller preserves stock dictionary relocation and view normalization.
//! It supplies the normalized recipe and creates a real image and view using
//! the active renderer. It stores the returned native record address at
//! auxiliary +0x18 only on success. That address is opaque to the title.
//! Binding and teardown must resolve it through this registry before any
//! stock code interprets it as a console view.

use sv_stream_bridge::stream_upload::{
    EagerDerivedView, EagerTexture, EagerTextureDesc, EagerTextureKind, EagerTextureMip,
};
use std::sync::OnceLock;

type EagerRealizer = fn(EagerTextureDesc, &[EagerTextureMip<'_>]) -> Result<EagerTexture>;
static EAGER_REALIZER: OnceLock<EagerRealizer> = OnceLock::new();

/// Install the arena's renderer upload adapter before title texture realization.
pub fn register_eager_realizer(realize: EagerRealizer) {
    EAGER_REALIZER.get_or_init(|| realize);
}
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::{Arc, LazyLock, Mutex};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TxdDictionaryIdentity {
    pub object: NonZeroUsize,
    pub stream_id: u32,
    pub order: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TxdViewIdentity {
    pub dictionary: TxdDictionaryIdentity,
    pub texture: NonZeroUsize,
    pub auxiliary: NonZeroUsize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TxdViewToken(pub NonZeroUsize);

#[derive(Clone, Copy, Debug)]
pub struct TxdViewDescription {
    pub format: vk::Format,
    pub components: vk::ComponentMapping,
    pub extent: vk::Extent3D,
    pub mip_levels: u32,
    pub array_layers: u32,
    pub view_type: vk::ImageViewType,
    pub range: vk::ImageSubresourceRange,
}

/// Why a published view cannot back a `sampler2D`.
#[derive(Debug, Eq, PartialEq)]
pub enum Sampled2dRefusal {
    NotColor,
    Volume,
}

impl TxdViewDescription {
    /// True when the published view can be bound to a `sampler2D` as is.
    pub fn is_2d(&self) -> bool {
        self.view_type == vk::ImageViewType::TYPE_2D
    }

    /// The description of a `TYPE_2D` view over this view's image for a `sampler2D` reader.
    /// A `TYPE_2D` view is returned unchanged (any mip range, any base layer). Array, cube
    /// and cube-array views select `range.base_array_layer`, one layer, same mips and format.
    /// A 3D image has no 2D view without VK_IMAGE_CREATE_2D_VIEW_COMPATIBLE (the image is not
    /// created with it); non-COLOR aspects are not sampled as colour.
    pub fn sampled_2d(self) -> std::result::Result<Self, Sampled2dRefusal> {
        if self.range.aspect_mask != vk::ImageAspectFlags::COLOR {
            return Err(Sampled2dRefusal::NotColor);
        }
        if self.view_type == vk::ImageViewType::TYPE_3D || self.extent.depth != 1 {
            return Err(Sampled2dRefusal::Volume);
        }
        if self.is_2d() {
            return Ok(self);
        }
        let mut derived = self;
        derived.view_type = vk::ImageViewType::TYPE_2D;
        derived.range.layer_count = 1;
        Ok(derived)
    }

    fn validate(self) -> Result<()> {
        let extent = self.extent;
        let range = self.range;
        ensure!(
            self.format != vk::Format::UNDEFINED,
            "undefined TXD view format"
        );
        ensure!(
            extent.width != 0 && extent.height != 0 && extent.depth != 0,
            "empty TXD image extent"
        );
        ensure!(
            self.mip_levels <= extent.width.max(extent.height).max(extent.depth).ilog2() + 1,
            "TXD mip count exceeds the image extent"
        );
        ensure!(
            range.aspect_mask == vk::ImageAspectFlags::COLOR
                && range.level_count != 0
                && range.layer_count != 0
                && range
                    .base_mip_level
                    .checked_add(range.level_count)
                    .is_some_and(|end| end <= self.mip_levels)
                && range
                    .base_array_layer
                    .checked_add(range.layer_count)
                    .is_some_and(|end| end <= self.array_layers),
            "TXD view range is outside its image"
        );
        let compatible = match self.view_type {
            vk::ImageViewType::TYPE_1D => {
                extent.height == 1 && extent.depth == 1 && range.layer_count == 1
            }
            vk::ImageViewType::TYPE_1D_ARRAY => extent.height == 1 && extent.depth == 1,
            vk::ImageViewType::TYPE_2D => extent.depth == 1 && range.layer_count == 1,
            vk::ImageViewType::TYPE_2D_ARRAY => extent.depth == 1,
            vk::ImageViewType::CUBE => {
                extent.width == extent.height && extent.depth == 1 && range.layer_count == 6
            }
            vk::ImageViewType::CUBE_ARRAY => {
                extent.width == extent.height
                    && extent.depth == 1
                    && range.layer_count.is_multiple_of(6)
            }
            vk::ImageViewType::TYPE_3D => self.array_layers == 1 && range.layer_count == 1,
            _ => false,
        };
        ensure!(compatible, "TXD view type is incompatible with its image");
        Ok(())
    }
}

struct NativeView<V> {
    description: TxdViewDescription,
    view: vk::ImageView,
    // Derived views die with the dictionary's view. Declared before `resource`
    // so they drop (and destroy their Vulkan views) before the image's owner.
    derived: Mutex<HashMap<DerivedKey, Arc<EagerDerivedView>>>,
    // Drop the tracker before destroying the image, even after dictionary retirement.
    volume: Mutex<Option<TrackedVolume>>,
    resource: V,
}

struct TrackedVolume {
    image_base: usize,
    image: vk::Image,
}

impl Drop for TrackedVolume {
    fn drop(&mut self) {
        crate::startup_reader_chokes::release_lease_image(self.image);
    }
}

impl<V> NativeView<V> {
    fn track_volume(&self, image_base: usize, image: vk::Image, usage: vk::ImageUsageFlags) -> Result<()> {
        use crate::startup_reader_chokes as tracking;
        let desc = self.description;
        desc.validate()?;
        ensure!(image_base != 0 && image != vk::Image::null(), "missing TXD volume identity");
        ensure!(
            desc.view_type == vk::ImageViewType::TYPE_3D
                && desc.range.base_mip_level == 0
                && desc.range.level_count == desc.mip_levels
                && usage == (vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED),
            "expected complete immutable sampled TXD volume"
        );
        let mut guard = self.volume.lock().map_err(|_| registry_poisoned())?;
        if let Some(owner) = guard.as_ref() {
            ensure!(owner.image_base == image_base && owner.image == image, "TXD volume owner changed");
            return Ok(());
        }
        tracking::adopt_completed_sampled_if_absent(image_base, image)?;
        tracking::mark_lease_owned(image);
        *guard = Some(TrackedVolume { image_base, image });
        Ok(())
    }
}

/// One cached derived view per (view type, mip range, layer range) of a native view; the
/// registry entry already carries (identity, token).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct DerivedKey {
    pub view_type: i32,
    pub base_mip_level: u32,
    pub level_count: u32,
    pub base_array_layer: u32,
    pub layer_count: u32,
}

impl DerivedKey {
    fn of(description: &TxdViewDescription) -> Self {
        Self {
            view_type: description.view_type.as_raw(),
            base_mip_level: description.range.base_mip_level,
            level_count: description.range.level_count,
            base_array_layer: description.range.base_array_layer,
            layer_count: description.range.layer_count,
        }
    }
}

/// A `sampler2D`-compatible view of a mounted TXD texture. Holds the base lease (image and
/// upload dependency) and any derived view alive.
pub struct TxdSampledLease<V> {
    base: TxdViewLease<V>,
    derived: Option<Arc<EagerDerivedView>>,
    description: TxdViewDescription,
}

impl<V> TxdSampledLease<V> {
    pub fn view(&self) -> vk::ImageView {
        self.derived.as_ref().map_or_else(|| self.base.view(), |derived| derived.view())
    }

    /// The description of the view returned by [`Self::view`].
    pub fn description(&self) -> TxdViewDescription {
        self.description
    }

    /// The description the title published (before any derivation).
    pub fn published(&self) -> TxdViewDescription {
        self.base.description()
    }

    pub fn is_derived(&self) -> bool {
        self.derived.is_some()
    }

    pub fn resource(&self) -> &V {
        self.base.resource()
    }
}

/// Keep this lease through the last GPU submission that uses the view. The
/// resource owns both Vulkan objects and carries the upload dependency.
pub struct TxdViewLease<V>(Arc<NativeView<V>>);

impl TxdViewLease<EagerTexture> {
    /// Call after verifying completion of this resource's exact upload point.
    /// Eager realization transitions every mip to shader read-only. Further
    /// consumers must observe the live tracker instead of replaying the upload.
    pub fn track_completed_volume(&self, image_base: usize) -> Result<()> {
        ensure!(self.view() == self.resource().view(), "TXD default view changed");
        self.0.track_volume(image_base, self.resource().image(), self.resource().usage())
    }
}

impl<V> TxdViewLease<V> {
    pub fn view(&self) -> vk::ImageView {
        self.0.view
    }

    pub fn description(&self) -> TxdViewDescription {
        self.0.description
    }

    pub fn resource(&self) -> &V {
        &self.0.resource
    }
}

enum State<V> {
    Creating(Arc<()>),
    Created(TxdViewToken, Arc<NativeView<V>>),
}

struct Entry<V> {
    identity: TxdViewIdentity,
    state: State<V>,
}

pub struct TxdViewRegistry<V> {
    entries: Mutex<RegistryEntries<V>>,
}

struct RegistryEntries<V> {
    slots: HashMap<NonZeroUsize, Entry<V>>,
    // Keep only the small allocation naming each issued token. Retaining it
    // prevents ABA and allows raw readers to recognize retired native tokens.
    // The corresponding image and view may retire independently.
    issued: HashMap<NonZeroUsize, (TxdViewIdentity, Arc<()>)>,
}

impl<V> Default for TxdViewRegistry<V> {
    fn default() -> Self {
        Self {
            entries: Mutex::new(RegistryEntries {
                slots: HashMap::new(),
                issued: HashMap::new(),
            }),
        }
    }
}

impl<V> TxdViewRegistry<V> {
    /// Reserve one stock auxiliary slot and create before returning success.
    /// The caller orders this call and its stock pointer store against title
    /// teardown. The callback runs without the registry lock. It must own the
    /// successful view, its backing, and pending upload until completion.
    pub fn create_eager(
        &self,
        identity: TxdViewIdentity,
        description: TxdViewDescription,
        create: impl FnOnce() -> Result<(vk::ImageView, V)>,
    ) -> Result<TxdViewToken> {
        description.validate()?;
        let reservation = Arc::new(());
        {
            let mut entries = self.entries.lock().map_err(|_| registry_poisoned())?;
            ensure!(
                !entries.slots.contains_key(&identity.auxiliary),
                "TXD auxiliary slot already owned"
            );
            entries
                .slots
                .try_reserve(1)
                .context("reserve TXD auxiliary slot")?;
            entries.slots.insert(
                identity.auxiliary,
                Entry {
                    identity,
                    state: State::Creating(Arc::clone(&reservation)),
                },
            );
        }

        let created = create().and_then(|(view, resource)| {
            ensure!(
                view != vk::ImageView::null(),
                "native TXD backend returned a null view"
            );
            Ok(Arc::new(NativeView {
                description,
                view,
                derived: Mutex::new(HashMap::new()),
                volume: Mutex::new(None),
                resource,
            }))
        });

        let mut entries = self.entries.lock().map_err(|_| registry_poisoned())?;
        let Some(entry) = entries.slots.get(&identity.auxiliary) else {
            bail!("TXD creation was retired before publication");
        };
        ensure!(
            matches!(&entry.state, State::Creating(current) if Arc::ptr_eq(current, &reservation)),
            "TXD auxiliary slot changed during creation"
        );
        match created {
            Ok(view) => {
                if let Err(error) = entries.issued.try_reserve(1) {
                    entries.slots.remove(&identity.auxiliary);
                    return Err(error).context("retain native TXD token");
                }
                let token = TxdViewToken(
                    NonZeroUsize::new(Arc::as_ptr(&reservation).addr()).expect("Arc is nonzero"),
                );
                entries.issued.insert(token.0, (identity, reservation));
                entries.slots.get_mut(&identity.auxiliary).unwrap().state =
                    State::Created(token, view);
                Ok(token)
            }
            Err(error) => {
                entries.slots.remove(&identity.auxiliary);
                Err(error)
            }
        }
    }

    pub fn acquire(
        &self,
        identity: TxdViewIdentity,
        token: TxdViewToken,
    ) -> Option<TxdViewLease<V>> {
        let entries = self.entries.lock().ok()?;
        let entry = entries.slots.get(&identity.auxiliary)?;
        resolve(entry, identity, token).map(|view| TxdViewLease(Arc::clone(view)))
    }

    /// Resolve a title-published tuple without reconstructing the dictionary's
    /// generation from guest memory. Issued tokens are never reused; a stale
    /// token, occupied mismatched auxiliary, or foreign tuple cannot bind.
    pub fn acquire_published(
        &self,
        texture: usize,
        auxiliary: usize,
        token: usize,
    ) -> Option<(TxdViewIdentity, TxdViewLease<V>)> {
        self.acquire_issued(Some(texture), auxiliary, token)
    }

    /// 0854A19F consumes a direct auxiliary record. Recover its texture and
    /// dictionary generation from the issued token and the same live slot.
    pub fn acquire_auxiliary(
        &self,
        auxiliary: usize,
        token: usize,
    ) -> Option<(TxdViewIdentity, TxdViewLease<V>)> {
        self.acquire_issued(None, auxiliary, token)
    }

    fn acquire_issued(
        &self,
        texture: Option<usize>,
        auxiliary: usize,
        token: usize,
    ) -> Option<(TxdViewIdentity, TxdViewLease<V>)> {
        let token = NonZeroUsize::new(token)?;
        let entries = self.entries.lock().ok()?;
        let &(identity, _) = entries.issued.get(&token)?;
        if identity.auxiliary.get() != auxiliary
            || texture.is_some_and(|expected| identity.texture.get() != expected)
        {
            return None;
        }
        let view = resolve(entries.slots.get(&identity.auxiliary)?, identity, TxdViewToken(token))?;
        Some((identity, TxdViewLease(Arc::clone(view))))
    }

    /// Resolve a title-published tuple to a view usable by a `sampler2D`: the published view
    /// when it is `TYPE_2D`, else a `TYPE_2D` view over the same image created once per
    /// (identity, token, layer, mips) and retired with the dictionary entry.
    pub fn acquire_published_sampled_2d(
        &self,
        texture: usize,
        auxiliary: usize,
        token: usize,
        derive: impl FnOnce(&V, &TxdViewDescription) -> Result<EagerDerivedView>,
    ) -> Result<Option<(TxdViewIdentity, TxdSampledLease<V>)>> {
        let Some((identity, base)) = self.acquire_published(texture, auxiliary, token) else {
            return Ok(None);
        };
        let published = base.description();
        let wanted = published.sampled_2d().map_err(|why| match why {
            Sampled2dRefusal::NotColor => {
                anyhow::anyhow!("mounted TXD sampled plane is not a colour view: {published:?}")
            }
            Sampled2dRefusal::Volume => anyhow::anyhow!(
                "mounted TXD sampled plane is a 3D image; a 3D image has no 2D view without \
                 VK_IMAGE_CREATE_2D_VIEW_COMPATIBLE: {published:?}"
            ),
        })?;
        if published.is_2d() {
            return Ok(Some((identity, TxdSampledLease { base, derived: None, description: wanted })));
        }
        wanted.validate()?;
        let key = DerivedKey::of(&wanted);
        let derived = {
            let mut cache = base.0.derived.lock().map_err(|_| registry_poisoned())?;
            match cache.get(&key) {
                Some(derived) => Arc::clone(derived),
                None => {
                    let derived = Arc::new(derive(&base.0.resource, &wanted)?);
                    cache.insert(key, Arc::clone(&derived));
                    derived
                }
            }
        };
        Ok(Some((identity, TxdSampledLease { base, derived: Some(derived), description: wanted })))
    }

    /// Call on the last title reference or a verified owner replacement.
    /// Existing recording/submission leases keep the old resource alive.
    pub fn retire(&self, identity: TxdViewIdentity, token: TxdViewToken) -> bool {
        let retired = {
            let Ok(mut entries) = self.entries.lock() else {
                return false;
            };
            if entries
                .slots
                .get(&identity.auxiliary)
                .and_then(|entry| resolve(entry, identity, token))
                .is_none()
            {
                return false;
            }
            entries.slots.remove(&identity.auxiliary)
        };
        retired.is_some()
    }

    /// Withdraw a partially created dictionary or a fully unreferenced
    /// generation. The caller clears the corresponding title slots first
    /// and preserves any title references that outlive the dictionary.
    pub fn retire_dictionary(&self, identity: TxdDictionaryIdentity) -> Result<usize> {
        let retired: Vec<_> = {
            let mut entries = self.entries.lock().map_err(|_| registry_poisoned())?;
            entries
                .slots
                .extract_if(|_, entry| entry.identity.dictionary == identity)
                .collect()
        };
        Ok(retired.len())
    }
}

fn resolve<V>(
    entry: &Entry<V>,
    identity: TxdViewIdentity,
    token: TxdViewToken,
) -> Option<&Arc<NativeView<V>>> {
    match &entry.state {
        State::Created(current, view) if entry.identity == identity && *current == token => {
            Some(view)
        }
        _ => None,
    }
}

fn registry_poisoned() -> anyhow::Error {
    anyhow::anyhow!("native TXD registry lock is poisoned")
}

pub static STARTUP_TXD_VIEWS: LazyLock<TxdViewRegistry<EagerTexture>> =
    LazyLock::new(TxdViewRegistry::default);

/// Create the `TYPE_2D` view `wanted` (from [`TxdViewDescription::sampled_2d`]) over a
/// startup TXD texture's image.
fn derive_startup_view(
    texture: &EagerTexture,
    wanted: &TxdViewDescription,
) -> Result<EagerDerivedView> {
    texture.create_derived_view(
        vk::ImageViewCreateInfo::default()
            .view_type(wanted.view_type)
            .format(wanted.format)
            .components(wanted.components)
            .subresource_range(wanted.range),
    )
}

/// [`TxdViewRegistry::acquire_published_sampled_2d`] on the startup registry.
pub fn acquire_startup_sampled_2d(
    texture: usize,
    auxiliary: usize,
    token: usize,
) -> Result<Option<(TxdViewIdentity, TxdSampledLease<EagerTexture>)>> {
    STARTUP_TXD_VIEWS.acquire_published_sampled_2d(texture, auxiliary, token, derive_startup_view)
}

/// Create the full default view selected by the stock range normalizer.
/// The upload helper owns its staging and dependency once it submits.
pub fn create_startup_txd_view(
    identity: TxdViewIdentity,
    description: EagerTextureDesc,
    range: vk::ImageSubresourceRange,
    mips: &[EagerTextureMip<'_>],
) -> Result<TxdViewToken> {
    ensure!(
        range.base_mip_level == 0
            && range.base_array_layer == 0
            && range.level_count == description.mip_levels
            && range.layer_count == description.array_layers,
        "partial default TXD view"
    );
    let view_type = match description.kind {
        EagerTextureKind::D1 => vk::ImageViewType::TYPE_1D,
        EagerTextureKind::D1Array => vk::ImageViewType::TYPE_1D_ARRAY,
        EagerTextureKind::D2 => vk::ImageViewType::TYPE_2D,
        EagerTextureKind::D2Array => vk::ImageViewType::TYPE_2D_ARRAY,
        EagerTextureKind::Cube => vk::ImageViewType::CUBE,
        EagerTextureKind::CubeArray => vk::ImageViewType::CUBE_ARRAY,
        EagerTextureKind::D3 => vk::ImageViewType::TYPE_3D,
    };
    let view = TxdViewDescription {
        format: description.format,
        components: description.components,
        extent: description.extent,
        mip_levels: description.mip_levels,
        array_layers: description.array_layers,
        view_type,
        range,
    };
    STARTUP_TXD_VIEWS.create_eager(identity, view, || {
        let realize = EAGER_REALIZER.get().context("missing eager texture renderer")?;
        let resource = realize(description, mips)?;
        Ok((resource.view(), resource))
    })
}

/// Return 0 for an unowned stock edge, 1 for a matching native edge, and
/// -1 for inconsistent or stale native state. Read (0) supports token-only
/// guards. Retire (1) withdraws a matching record at its stock last use.
/// Replacement (2) checks the previous record without modifying it.
pub extern "sysv64" fn skylinevice_txd_view_edge(
    texture: usize,
    auxiliary: usize,
    token: usize,
    operation: u32,
) -> i32 {
    STARTUP_TXD_VIEWS.edge(texture, auxiliary, token, operation)
}

impl<V> TxdViewRegistry<V> {
    pub fn edge(
        &self,
        texture: usize,
        auxiliary: usize,
        token: usize,
        operation: u32,
    ) -> i32 {
        let token_only = texture == 0 && auxiliary == 0 && operation == 0;
        // texfamily tokens (tag "TXF1") are owned by startup_prim_texfamily, not by this registry.
        if operation <= 2 {
            if let Some(r) = crate::startup_prim_texfamily::txd_guard(texture, auxiliary, token, operation) {
                return r;
            }
        }
        if operation > 2 || (!token_only && (texture == 0 || auxiliary == 0)) {
            return -1;
        }
        let mut entries = match self.entries.lock() {
            Ok(entries) => entries,
            Err(_) => return -1,
        };
        let token = NonZeroUsize::new(token);
        let issued = token.and_then(|token| entries.issued.get_key_value(&token));
        let Some((&token, &(identity, _))) = issued else {
            let slot = NonZeroUsize::new(auxiliary);
            return if slot.is_some_and(|slot| entries.slots.contains_key(&slot)) {
                -1
            } else {
                0
            };
        };
        if !token_only
            && (texture != identity.texture.get() || auxiliary != identity.auxiliary.get())
        {
            return -1;
        }
        let view = entries
            .slots
            .get(&identity.auxiliary)
            .and_then(|entry| resolve(entry, identity, TxdViewToken(token)));
        if view.is_none() {
            return -1;
        }
        let retired = if operation == 1 {
            entries.slots.remove(&identity.auxiliary)
        } else {
            None
        };
        drop(entries);
        drop(retired);
        1
    }
}

#[cfg(test)]
mod sampled_2d_tests {
    use super::*;

    fn desc(view_type: vk::ImageViewType, depth: u32, layers: u32, range: vk::ImageSubresourceRange)
        -> TxdViewDescription
    {
        TxdViewDescription {
            format: vk::Format::R8G8B8A8_UNORM,
            components: vk::ComponentMapping::default(),
            extent: vk::Extent3D { width: 64, height: 64, depth },
            mip_levels: 7,
            array_layers: layers,
            view_type,
            range,
        }
    }

    fn range(mip: u32, levels: u32, layer: u32, count: u32) -> vk::ImageSubresourceRange {
        vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR)
            .base_mip_level(mip).level_count(levels).base_array_layer(layer).layer_count(count)
    }

    fn test_view(description: TxdViewDescription) -> Arc<NativeView<()>> {
        Arc::new(NativeView {
            description,
            view: vk::Handle::from_raw(0x9_7561),
            derived: Mutex::new(HashMap::new()),
            volume: Mutex::new(None),
            resource: (),
        })
    }

    #[test]
    fn completed_volume_tracks_once_until_last_view_lease() -> Result<()> {
        use crate::startup_reader_chokes as tracking;
        let base = 0x7_7700_fc00;
        let image: vk::Image = vk::Handle::from_raw(0x9_7562);
        let usage = vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED;
        let owner = test_view(desc(vk::ImageViewType::TYPE_3D, 64, 1, range(0, 7, 0, 1)));
        let lease = TxdViewLease(Arc::clone(&owner));
        owner.track_volume(base, image, usage)?;
        assert!(tracking::is_lease_owned(image));
        assert_eq!(tracking::tracked_upload_layout(base, image)?, Some(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL));
        assert!(owner.track_volume(base + 1, image, usage).is_err());
        tracking::adopt_layout(base, image, vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            vk::PipelineStageFlags2::COPY, vk::AccessFlags2::TRANSFER_WRITE)?;
        owner.track_volume(base, image, usage)?;
        drop(owner);
        tracking::forget_vk_image(base, image)?;
        assert_eq!(tracking::tracked_upload_layout(base, image)?, Some(vk::ImageLayout::TRANSFER_DST_OPTIMAL));
        drop(lease);
        assert!(!tracking::is_lease_owned(image));
        assert_eq!(tracking::tracked_upload_layout(base, image)?, None);
        Ok(())
    }

    #[test]
    fn completed_volume_rejects_partial_or_mutable_resources() {
        let image: vk::Image = vk::Handle::from_raw(0x9_7563);
        let usage = vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED;
        let partial = test_view(desc(vk::ImageViewType::TYPE_3D, 64, 1, range(1, 6, 0, 1)));
        let flat = test_view(desc(vk::ImageViewType::TYPE_2D, 1, 1, range(0, 7, 0, 1)));
        let full = test_view(desc(vk::ImageViewType::TYPE_3D, 64, 1, range(0, 7, 0, 1)));
        assert!(partial.track_volume(1, image, usage).is_err());
        assert!(flat.track_volume(1, image, usage).is_err());
        assert!(full.track_volume(1, image, usage | vk::ImageUsageFlags::STORAGE).is_err());
        assert!(!crate::startup_reader_chokes::is_lease_owned(image));
    }

    #[test]
    fn a_2d_view_with_a_mip_sub_range_is_accepted_unchanged() {
        let d = desc(vk::ImageViewType::TYPE_2D, 1, 1, range(2, 3, 0, 1));
        let out = d.sampled_2d().unwrap();
        assert!(out.is_2d());
        assert_eq!((out.range.base_mip_level, out.range.level_count), (2, 3));
        assert_eq!(DerivedKey::of(&out), DerivedKey::of(&d));
    }

    #[test]
    fn a_2d_view_on_a_later_layer_is_accepted_unchanged() {
        let d = desc(vk::ImageViewType::TYPE_2D, 1, 4, range(0, 7, 3, 1));
        assert_eq!(d.sampled_2d().unwrap().range.base_array_layer, 3);
    }

    #[test]
    fn array_and_cube_descriptions_derive_a_single_layer_2d_description() {
        let array = desc(vk::ImageViewType::TYPE_2D_ARRAY, 1, 4, range(1, 5, 2, 2));
        let out = array.sampled_2d().unwrap();
        assert_eq!(out.view_type, vk::ImageViewType::TYPE_2D);
        assert_eq!(
            (out.range.base_mip_level, out.range.level_count, out.range.base_array_layer, out.range.layer_count),
            (1, 5, 2, 1)
        );
        assert_eq!((out.format, out.extent.width, out.mip_levels), (array.format, 64, 7));
        out.validate().unwrap();
        assert_ne!(DerivedKey::of(&out), DerivedKey::of(&array));
        let cube = desc(vk::ImageViewType::CUBE, 1, 6, range(0, 7, 0, 6));
        let out = cube.sampled_2d().unwrap();
        assert_eq!((out.view_type, out.range.layer_count), (vk::ImageViewType::TYPE_2D, 1));
        out.validate().unwrap();
        let cube_array = desc(vk::ImageViewType::CUBE_ARRAY, 1, 12, range(0, 7, 6, 6));
        let out = cube_array.sampled_2d().unwrap();
        assert_eq!(out.range.base_array_layer, 6);
        out.validate().unwrap();
    }

    #[test]
    fn volumes_and_non_colour_aspects_are_refused() {
        let volume = desc(vk::ImageViewType::TYPE_3D, 8, 1, range(0, 7, 0, 1));
        assert_eq!(volume.sampled_2d().unwrap_err(), Sampled2dRefusal::Volume);
        let mut depth = desc(vk::ImageViewType::TYPE_2D, 1, 1, range(0, 7, 0, 1));
        depth.range.aspect_mask = vk::ImageAspectFlags::DEPTH;
        assert_eq!(depth.sampled_2d().unwrap_err(), Sampled2dRefusal::NotColor);
    }

    #[test]
    fn a_published_2d_view_with_a_sub_range_is_leased_without_deriving() {
        use ash::vk::Handle;
        let d = desc(vk::ImageViewType::TYPE_2D, 1, 1, range(1, 4, 0, 1));
        let nz = |value| NonZeroUsize::new(value).unwrap();
        let identity = TxdViewIdentity {
            dictionary: TxdDictionaryIdentity { object: nz(1), stream_id: 2, order: 3 },
            texture: nz(4),
            auxiliary: nz(5),
        };
        let registry = TxdViewRegistry::default();
        let token = registry
            .create_eager(identity, d, || Ok((vk::ImageView::from_raw(6), Arc::new(()))))
            .unwrap();
        let (_, lease) = registry
            .acquire_published_sampled_2d(4, 5, token.0.get(), |_, _| panic!("no derivation for a 2D view"))
            .unwrap()
            .unwrap();
        assert!(!lease.is_derived());
        assert_eq!(lease.view(), vk::ImageView::from_raw(6));
        assert_eq!(lease.description().range.base_mip_level, 1);
    }
}

#[cfg(test)]
mod published_tests {
    use super::*;

    #[test]
    fn acquire_published_txd_rejects_mismatches_and_preserves_a_retained_generation() {
        let nz = |value| NonZeroUsize::new(value).unwrap();
        let mut identity = TxdViewIdentity {
            dictionary: TxdDictionaryIdentity { object: nz(1), stream_id: 2, order: 3 },
            texture: nz(4),
            auxiliary: nz(5),
        };
        let desc = TxdViewDescription {
            format: vk::Format::R8G8B8A8_UNORM,
            components: vk::ComponentMapping::default(),
            extent: vk::Extent3D { width: 8, height: 8, depth: 1 },
            mip_levels: 1,
            array_layers: 1,
            view_type: vk::ImageViewType::TYPE_2D,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1),
        };
        let create = || {
            use ash::vk::Handle;
            Ok((vk::ImageView::from_raw(6), Arc::new(())))
        };
        let registry = TxdViewRegistry::default();
        let token = registry.create_eager(identity, desc, create).unwrap();
        let (actual, retained) = registry.acquire_published(4, 5, token.0.get()).unwrap();
        assert_eq!(actual, identity);
        let (direct, lease) = registry.acquire_auxiliary(5, token.0.get()).unwrap();
        assert_eq!(direct, identity);
        assert!(Arc::ptr_eq(lease.resource(), retained.resource()));
        let original = Arc::downgrade(lease.resource());
        assert!(registry.acquire_auxiliary(5, 0).is_none());
        assert!(registry.acquire_auxiliary(5, 1).is_none());
        assert!(registry.acquire_auxiliary(0, token.0.get()).is_none());
        assert!(registry.acquire_auxiliary(7, token.0.get()).is_none());
        assert!(registry.acquire_published(7, 5, token.0.get()).is_none());
        assert!(registry.acquire_published(4, 7, token.0.get()).is_none());
        assert!(registry.retire(identity, token));
        assert!(registry.acquire_auxiliary(5, token.0.get()).is_none());
        identity.dictionary.order += 1;
        let replacement = registry.create_eager(identity, desc, create).unwrap();
        assert_ne!(replacement, token);
        assert!(registry.acquire_published(4, 5, token.0.get()).is_none());
        assert_eq!(registry.acquire_published(4, 5, replacement.0.get()).unwrap().0, identity);
        assert!(registry.acquire_auxiliary(5, token.0.get()).is_none());
        let (current, new_lease) = registry.acquire_auxiliary(5, replacement.0.get()).unwrap();
        assert_eq!(current, identity);
        assert!(!Arc::ptr_eq(lease.resource(), new_lease.resource()));
        assert_ne!(retained.view(), vk::ImageView::null());
        drop(retained);
        assert!(original.upgrade().is_some());
        drop(lease);
        assert!(original.upgrade().is_none());
    }
}
