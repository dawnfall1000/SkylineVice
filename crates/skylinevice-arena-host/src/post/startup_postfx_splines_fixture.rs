use super::*;
use vk::Handle;

fn key(device: u64) -> DeviceKey {
    (
        vk::Instance::from_raw(1),
        vk::PhysicalDevice::from_raw(2),
        vk::Device::from_raw(device),
    )
}

fn properties(count: u32) -> vk::PhysicalDeviceMemoryProperties {
    vk::PhysicalDeviceMemoryProperties {
        memory_type_count: count,
        ..Default::default()
    }
}

#[test]
fn spline_lut_device_properties_reuse_only_success_for_same_device() {
    let mut device = LutDeviceProperties::default();
    let initial = key(3);
    let replacement = key(4);
    assert!(
        device
            .memory(initial, || anyhow::bail!("query failed"))
            .is_err()
    );
    assert_eq!(
        device
            .memory(initial, || Ok(properties(4)))
            .unwrap()
            .memory_type_count,
        4
    );
    assert_eq!(
        device
            .memory(initial, || Ok(properties(7)))
            .unwrap()
            .memory_type_count,
        4,
        "same device should reuse the successful static properties"
    );
    assert_eq!(
        device
            .memory(replacement, || Ok(properties(7)))
            .unwrap()
            .memory_type_count,
        7
    );
    let mut next_owner = LutDeviceProperties::default();
    assert_eq!(
        next_owner
            .memory(replacement, || Ok(properties(8)))
            .unwrap()
            .memory_type_count,
        8
    );
}
