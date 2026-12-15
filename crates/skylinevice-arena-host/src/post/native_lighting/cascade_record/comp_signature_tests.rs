//! AA3c: cascade dispatch component signatures follow the resolved native views
//! (live1x CS121 USER[2]+0x30 R16_UINT storage/sampled views declared Float).
use super::*;

fn image(path: ResourcePath, binding: u32, format: vk::Format, comp: Comp, storage: bool) -> Binding {
    let lease: Lease = Arc::new(binding);
    Binding {
        source: path,
        binding,
        resource: Resource::Image {
            info: vk::DescriptorImageInfo::default()
                .image_view(vk::ImageView::from_raw(u64::from(binding) + 1))
                .image_layout(if storage {
                    vk::ImageLayout::GENERAL
                } else {
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                }),
            format,
            comp,
            dim: sv_shader::ImageDim::D2,
            arrayed: false,
            multisampled: false,
            storage,
            mip_count: 1,
        },
        lease,
    }
}

fn texel(path: ResourcePath, binding: u32, format: vk::Format, comp: Comp) -> Binding {
    let lease: Lease = Arc::new(binding);
    Binding {
        source: path,
        binding,
        resource: Resource::Texel {
            view: vk::BufferView::from_raw(u64::from(binding) + 100),
            format,
            comp,
            components: 1,
            storage: true,
        },
        lease,
    }
}

#[test]
fn cs121_r16_uint_views_enter_the_signature_with_typed_storage() {
    let aux = ResourcePath::user(2, 0x30);
    let bindings = [
        image(aux.clone(), 7, vk::Format::R16_UINT, Comp::Float, true),
        image(aux.clone(), 11, vk::Format::R16_UINT, Comp::Float, false),
        image(ResourcePath::user(0, 0x660), 3, vk::Format::R8_UNORM, Comp::Float, true),
        texel(ResourcePath::user(2, 0x20), 4, vk::Format::R32_UINT, Comp::Uint),
    ];
    // Storage and sampled views of one path share the numeric class; the typed
    // storage format is dropped because the sampled view keeps its own contract.
    let shared = dispatch_signature(&bindings).unwrap();
    let hint = shared.0.iter().find(|h| h.path == aux.key()).unwrap();
    assert_eq!((hint.comp, hint.storage), (Comp::Uint, None));
    // Different numeric classes on one path are a named refusal.
    let mixed = [
        image(aux.clone(), 7, vk::Format::R16_UINT, Comp::Float, true),
        image(aux.clone(), 11, vk::Format::R16_UNORM, Comp::Float, false),
    ];
    let error = dispatch_signature(&mixed).unwrap_err().to_string();
    assert!(error.contains(&aux.key()), "{error}");

    let bindings = [
        image(aux.clone(), 7, vk::Format::R16_UINT, Comp::Float, true),
        image(ResourcePath::user(0, 0x660), 3, vk::Format::R8_UNORM, Comp::Float, true),
        texel(ResourcePath::user(2, 0x20), 4, vk::Format::R32_UINT, Comp::Uint),
    ];
    let comps = dispatch_signature(&bindings).unwrap();
    let compute = vk::ShaderStageFlags::COMPUTE.as_raw();
    assert_eq!(
        comps.0,
        vec![
            binder::CompHint { stage: compute, path: ResourcePath::user(2, 0x20).key(), comp: Comp::Uint, storage: None },
            binder::CompHint { stage: compute, path: aux.key(), comp: Comp::Uint, storage: Some(vk::Format::R16_UINT) },
        ]
    );
    let hints = signature_hints(&Default::default(), &bindings, &comps);
    assert_eq!(hints.comp_hints.get(&aux.key()), Some(&Comp::Uint));
    assert_eq!(
        hints.storage_formats.get(&aux.key()),
        Some(&sv_shader::reflect::StorageImageFormat::R16Uint)
    );
    // Before adoption the Float declarations are refused, all together.
    let refused = component_refusals(&bindings);
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(refused[0].contains("binding 7") && refused[0].contains("R16_UINT"));
}

#[test]
fn bound_float_view_drops_a_hard_coded_integer_hint_and_others_survive() {
    let float = ResourcePath::user(0, 0x620);
    let buffer = ResourcePath::user(2, 0x10);
    let mut base = sv_shader::reflect::ReflectOptions::default();
    base.comp_hints.insert(float.key(), Comp::Uint);
    base.comp_hints.insert(buffer.key(), Comp::Uint);
    let bindings = [image(float.clone(), 0, vk::Format::R16G16_UNORM, Comp::Uint, false)];
    let comps = dispatch_signature(&bindings).unwrap();
    assert!(comps.is_empty());
    let hints = signature_hints(&base, &bindings, &comps);
    assert!(!hints.comp_hints.contains_key(&float.key()));
    // No typed view covers the buffer path: the owner hint stays.
    assert_eq!(hints.comp_hints.get(&buffer.key()), Some(&Comp::Uint));
    assert_eq!(component_refusals(&bindings).len(), 1);
}

#[test]
fn matching_and_aspect_dependent_views_are_not_refused() {
    let bindings = [
        image(ResourcePath::user(0, 0x340), 0, vk::Format::D32_SFLOAT_S8_UINT, Comp::Float, false),
        image(ResourcePath::user(0, 0x350), 1, vk::Format::R16_UNORM, Comp::Float, true),
        texel(ResourcePath::user(2, 0x20), 2, vk::Format::R32_UINT, Comp::Uint),
    ];
    assert!(component_refusals(&bindings).is_empty());
    let comps = dispatch_signature(&bindings).unwrap();
    assert_eq!(comps.0.len(), 1);
}
