#![cfg(all(windows, target_arch = "x86_64"))]
// Compile the exact parent-registration module without changing the shared host lib.rs.
#[path = "../src/sched/native_rt_scene.rs"]
mod native_rt_scene;

#[test]
fn native_rt_capability_refuses_before_producer_read() {
    let answer = native_rt_scene::collect_selected(
        sv_vkcore::vk_device::EnabledShaderFeatures::default(), true,
        |_| -> anyhow::Result<()> { panic!("unsupported capability invoked producer") },
    );
    assert!(answer.is_err());
}
