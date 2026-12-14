//! Retail ABI facade; the implementations and backing state live in sv-prim.

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_agcdirect_cleanup(image: *const u8, which: u32) -> bool {
    sv_prim::startup_prim_agcdirect::skylinevice_guard_agcdirect_cleanup(image, which)
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_bindreaders_retire(
    image: usize,
    site: u32,
    owner: usize,
) -> u32 {
    unsafe {
        sv_prim::startup_prim_bindreaders::skylinevice_prim_bindreaders_retire(image, site, owner)
    }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_prim_keyedtarget_retire(image: usize, backing: usize) -> bool {
    sv_prim::startup_prim_keyedtarget::skylinevice_prim_keyedtarget_retire(image, backing)
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_misc_bind_view(
    image: *const u8,
    aux: *const u8,
    obj: *const u8,
    range: *const u32,
) -> u32 {
    unsafe { sv_prim::startup_prim_misc::skylinevice_prim_misc_bind_view(image, aux, obj, range) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_misc_bind_read_view(
    image: *const u8,
    aux: *const u8,
    obj: *const u8,
) -> u32 {
    unsafe { sv_prim::startup_prim_misc::skylinevice_prim_misc_bind_read_view(image, aux, obj) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_misc_bind_range_view(
    image: *const u8,
    aux: *const u8,
    obj: *const u8,
    range: *const u32,
) -> u32 {
    unsafe {
        sv_prim::startup_prim_misc::skylinevice_prim_misc_bind_range_view(image, aux, obj, range)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_misc_retire(
    image: *const u8,
    aux: *const u8,
) -> u32 {
    unsafe { sv_prim::startup_prim_misc::skylinevice_prim_misc_retire(image, aux) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_prim_misc_is_native(image: *const u8, aux: *const u8) -> u32 {
    sv_prim::startup_prim_misc::skylinevice_prim_misc_is_native(image, aux)
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_rawview_immediate(
    image: usize,
    view: usize,
    root: usize,
    recipe_at: usize,
) -> u32 {
    unsafe {
        sv_prim::startup_prim_rawview::skylinevice_prim_rawview_immediate(
            image, view, root, recipe_at,
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_rawview_entry(image: usize, spill: usize) -> u32 {
    unsafe { sv_prim::startup_prim_rawview::skylinevice_prim_rawview_entry(image, spill) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_rawview_late(image: usize, spill: usize) -> u32 {
    unsafe { sv_prim::startup_prim_rawview::skylinevice_prim_rawview_late(image, spill) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_rawview_retire(image: usize, view: usize) -> u32 {
    unsafe { sv_prim::startup_prim_rawview::skylinevice_prim_rawview_retire(image, view) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_rawview_status(image: usize, view: usize) -> u32 {
    unsafe { sv_prim::startup_prim_rawview::skylinevice_prim_rawview_status(image, view) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_texfamily(
    image: usize,
    frame: *mut u64,
    which: u32,
    movie: usize,
    set: usize,
) -> u32 {
    use sv_prim::startup_prim_texfamily as tex;
    if let Some(plane) = which.checked_sub(9).filter(|&p| p < 5) {
        return unsafe { tex::map_decoder_plane(image, frame, movie, set, plane as usize) };
    }
    unsafe { tex::skylinevice_prim_texfamily(image, frame, which) }
}

/// r167: entry hook of RebuildRetailStreamedTextureView 0133FEE0 (`backing`, `request`,
/// `ret` = the caller's return word). Uploads the resident chain; stock always continues.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_streamed_texture_view(
    image: usize,
    backing: usize,
    request: usize,
    ret: usize,
) -> u32 {
    unsafe { sv_prim::startup_streamed_texture::skylinevice_streamed_texture_view(image, backing, request, ret) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_texfamily_retire(
    image: usize,
    backing: usize,
) -> u32 {
    unsafe { sv_prim::startup_prim_texfamily::skylinevice_prim_texfamily_retire(image, backing) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_texfamily_free(
    image: usize,
    _frame: *mut u64,
    which: u32,
    ptr: usize,
) -> u32 {
    unsafe {
        sv_prim::startup_prim_texfamily::skylinevice_prim_texfamily_free(image, _frame, which, ptr)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_textureview(
    image: usize,
    guest_backing: usize,
    request: *mut [u8; 28],
    old: usize,
    return_word: usize,
) -> usize {
    unsafe {
        sv_prim::startup_prim_textureview::skylinevice_prim_textureview(
            image,
            guest_backing,
            request,
            old,
            return_word,
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_typedgrid_lifecycle(image: usize, site: u32) -> u32 {
    unsafe { sv_prim::startup_prim_typedgrid::skylinevice_prim_typedgrid_lifecycle(image, site) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_typedgrid_entry(
    image: usize,
    site: u32,
    spill: *const u8,
) -> u32 {
    unsafe { sv_prim::startup_prim_typedgrid::skylinevice_prim_typedgrid_entry(image, site, spill) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_begin_viewlists(image: usize) -> u32 {
    sv_prim::startup_prim_viewlists::skylinevice_begin_viewlists(image)
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_rawview_pool_place(
    image: *const u8,
    obj: *const u8,
) -> u32 {
    unsafe { sv_prim::startup_rawview_pool::skylinevice_rawview_pool_place(image, obj) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_rawview_pool_array(
    image: *const u8,
    obj: *const u8,
) -> u32 {
    unsafe { sv_prim::startup_rawview_pool::skylinevice_rawview_pool_array(image, obj) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_rawview_pool_index(
    image: *const u8,
    aux: *const u8,
    obj: *const u8,
    range: *const u32,
) -> u32 {
    unsafe { sv_prim::startup_rawview_pool::skylinevice_rawview_pool_index(image, aux, obj, range) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_rawview_pool_is_native(image: *const u8, aux: *const u8) -> u32 {
    sv_prim::startup_rawview_pool::skylinevice_rawview_pool_is_native(image, aux)
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_rawview_pool_retire(
    image: *const u8,
    aux: *const u8,
) -> u32 {
    unsafe { sv_prim::startup_rawview_pool::skylinevice_rawview_pool_retire(image, aux) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_reader_choke_select(
    image: usize,
    ctx: usize,
    mask: u32,
    depth: u32,
) -> u32 {
    unsafe {
        sv_prim::startup_reader_chokes::skylinevice_reader_choke_select(image, ctx, mask, depth)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_reader_choke_target(
    image: usize,
    site: u32,
    view: usize,
    slot: u32,
    ctx: usize,
) -> u32 {
    unsafe {
        sv_prim::startup_reader_chokes::skylinevice_reader_choke_target(
            image, site, view, slot, ctx,
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_reader_choke_materialize(
    image: usize,
    site: u32,
    record: usize,
) -> u32 {
    unsafe {
        sv_prim::startup_reader_chokes::skylinevice_reader_choke_materialize(image, site, record)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_reader_choke_read(
    image: usize,
    site: u32,
    view: usize,
) -> u32 {
    unsafe { sv_prim::startup_reader_chokes::skylinevice_reader_choke_read(image, site, view) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_reader_deferred_ranges(
    image: usize,
    dcb: usize,
    records: usize,
    count: u32,
    caller_ret: usize,
    decoder_locals: usize,
) -> u32 {
    unsafe {
        sv_prim::startup_reader_chokes::startup_reader_deferred::skylinevice_reader_deferred_ranges(
            image, dcb, records, count, caller_ret, decoder_locals,
        )
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_reader_deferred_depth_clear(
    image: usize,
    ctx: usize,
    backing: usize,
    packed: u32,
) -> u32 {
    unsafe {
        sv_prim::startup_reader_chokes::startup_reader_deferred::skylinevice_reader_deferred_depth_clear(image, ctx, backing, packed)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_reader_draw(
    image: usize,
    op: u32,
    ctx: usize,
    a: usize,
    b: usize,
    c: usize,
) -> u32 {
    unsafe { sv_prim::startup_reader_draws::skylinevice_reader_draw(image, op, ctx, a, b, c) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_toolkit_default_clear(
    image: usize,
    saved: *const u64,
    color_only: u32,
    depth: f32,
) -> u32 {
    unsafe {
        sv_prim::startup_toolkit_ops::skylinevice_toolkit_default_clear(image, saved, color_only, depth)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_begin_startup_txd_views(
    image: *const u8,
    store: *const u8,
    node: *const u8,
    descriptor: *const u8,
) -> i32 {
    unsafe {
        sv_prim::startup_txd_ingress::skylinevice_begin_startup_txd_views(
            image, store, node, descriptor,
        )
    }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_finish_startup_txd_views() -> i32 {
    sv_prim::startup_txd_ingress::skylinevice_finish_startup_txd_views()
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_check_startup_txd_backing(
    image: *const u8,
    texture: *const u8,
    request: *const u8,
) -> i32 {
    unsafe {
        sv_prim::startup_txd_ingress::skylinevice_check_startup_txd_backing(image, texture, request)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_startup_txd_view(
    image: *const u8,
    texture: *const u8,
    request: *const u8,
) -> usize {
    unsafe {
        sv_prim::startup_txd_ingress::skylinevice_create_startup_txd_view(image, texture, request)
    }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_txd_view_edge(
    texture: usize,
    auxiliary: usize,
    token: usize,
    operation: u32,
) -> i32 {
    sv_prim::startup_txd_views::skylinevice_txd_view_edge(texture, auxiliary, token, operation)
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_misc_count_store(image: usize, frame: usize, saved: usize, object: usize) -> u32 {
    unsafe { sv_prim::startup_prim_misc::skylinevice_prim_misc_count_store(image, frame, saved, object) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_misc_bind_structured_factory(image: *const u8, aux: *const u8, obj: *const u8, range: *const u32, source_record: *const u64, frame: usize) -> u32 {
    unsafe { sv_prim::startup_prim_misc::skylinevice_prim_misc_bind_structured_factory(image, aux, obj, range, source_record, frame) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_misc_row189_shell_write(image: usize, lock: usize, dst: usize, src: usize, len: usize) -> u32 {
    unsafe { sv_prim::startup_prim_misc::row189_shell::skylinevice_prim_misc_row189_shell_write(image, lock, dst, src, len) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_misc_mode7_pack(image: usize, instance: usize, request: usize) {
    unsafe { sv_prim::startup_prim_misc::mode7::publish(image, instance, request) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_misc_refresh_backing(image: usize, object: usize, written: usize) -> u32 {
    unsafe { sv_prim::startup_prim_misc::backing_refresh::skylinevice_prim_misc_refresh_backing(image, object, written) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_poolview_buffer(image: usize, view: usize, root: usize, recipe: usize, ret: usize) -> u32 {
    unsafe { sv_prim::startup_prim_poolviews::skylinevice_prim_poolview_buffer(image, view, root, recipe, ret) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_poolview_typed(image: usize, view: usize, root: usize, recipe: usize, ret: usize) -> u32 {
    unsafe { sv_prim::startup_prim_poolviews::skylinevice_prim_poolview_typed(image, view, root, recipe, ret) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_reader_choke_depth_arm(image: usize, ctx: usize, depth: u32, stencil: u32) -> u32 {
    unsafe { sv_prim::startup_reader_chokes::skylinevice_reader_choke_depth_arm(image, ctx, depth, stencil) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_reader_choke_read_slot(image: usize, site: u32, view: usize) -> u32 {
    unsafe { sv_prim::startup_reader_chokes::skylinevice_reader_choke_read_slot(image, site, view) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_state_registry_intern(image: *const u8, key: *const u8, kind: u32) -> u32 {
    unsafe { sv_prim::startup_state_registry::skylinevice_state_registry_intern(image, key, kind) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_state_registry_observe_sampler(image: *const u8, key: *const u8, slot: u32) {
    unsafe { sv_prim::startup_state_registry::skylinevice_state_registry_observe_sampler(image, key, slot) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_state_registry_pack_sampler(image: *const u8, key: *const u8, slot: u32) -> u32 {
    unsafe { sv_prim::startup_state_registry::skylinevice_state_registry_pack_sampler(image, key, slot) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_state_registry_sampler_is_native(image: *const u8, slot: u32) -> u32 {
    sv_prim::startup_state_registry::skylinevice_state_registry_sampler_is_native(image, slot)
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_state_registry_record(image: *const u8, key: *const u8, record: *mut u8, kind: u32, id: u32) -> u32 {
    unsafe { sv_prim::startup_state_registry::skylinevice_state_registry_record(image, key, record, kind, id) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_state_registry_state_is_native(image: *const u8, kind: u32, id: u32) -> u32 {
    unsafe { sv_prim::startup_state_registry::skylinevice_state_registry_state_is_native(image, kind, id) }
}
