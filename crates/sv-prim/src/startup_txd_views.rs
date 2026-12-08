//! Native ownership for the view creation at retail ELF 0x00AC428B.
//!
//! The caller preserves stock dictionary relocation and view normalization.
//! It supplies the normalized recipe and creates a real image and view using
//! the active renderer. It stores the returned native record address at
//! auxiliary +0x18 only on success. That address is opaque to the title.
//! Binding and teardown must resolve it through this registry before any
//! stock code interprets it as a console view.

use sv_stream_bridge::stream_upload::{
    EagerTexture, EagerTextureDesc, EagerTextureKind, EagerTextureMip,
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

impl TxdViewDescription {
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
    resource: V,
}

/// Keep this lease through the last GPU submission that uses the view. The
/// resource owns both Vulkan objects and carries the upload dependency.
pub struct TxdViewLease<V>(Arc<NativeView<V>>);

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
        let token = NonZeroUsize::new(token)?;
        let entries = self.entries.lock().ok()?;
        let &(identity, _) = entries.issued.get(&token)?;
        if identity.texture.get() != texture || identity.auxiliary.get() != auxiliary {
            return None;
        }
        let view = resolve(entries.slots.get(&identity.auxiliary)?, identity, TxdViewToken(token))?;
        Some((identity, TxdViewLease(Arc::clone(view))))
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
        assert!(registry.acquire_published(7, 5, token.0.get()).is_none());
        assert!(registry.acquire_published(4, 7, token.0.get()).is_none());
        assert!(registry.retire(identity, token));
        identity.dictionary.order += 1;
        let replacement = registry.create_eager(identity, desc, create).unwrap();
        assert_ne!(replacement, token);
        assert!(registry.acquire_published(4, 5, token.0.get()).is_none());
        assert_eq!(registry.acquire_published(4, 5, replacement.0.get()).unwrap().0, identity);
        assert_ne!(retained.view(), vk::ImageView::null());
    }
}
