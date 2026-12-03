//! Device service uses the same Vulkan owner as the arena. Standalone fixtures
//! may explicitly borrow their own device without creating an arena/WSI owner.
#[cfg(not(feature = "fixture-support"))]
pub(crate) use sv_vkcore::vk_device::with_startup_device;

#[cfg(feature = "fixture-support")]
mod testing {
    use anyhow::Result;
    use ash::{Device, Instance, vk};
    use std::sync::OnceLock;

    type FixtureDevice = fn() -> (&'static Instance, vk::PhysicalDevice, &'static Device);
    static FIXTURE: OnceLock<FixtureDevice> = OnceLock::new();

    pub fn register_fixture_device(device: FixtureDevice) {
        FIXTURE.get_or_init(|| device);
    }

    pub(crate) fn with_startup_device<T>(
        work: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> Result<T>,
    ) -> Result<T> {
        if let Some(device) = FIXTURE.get() {
            let (instance, physical, device) = device();
            work(instance, physical, device)
        } else {
            sv_vkcore::vk_device::with_startup_device(work)
        }
    }
}

#[cfg(feature = "fixture-support")]
pub use testing::register_fixture_device;
#[cfg(feature = "fixture-support")]
pub(crate) use testing::with_startup_device;
