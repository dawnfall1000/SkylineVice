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
) -> u32 {
    unsafe { sv_prim::startup_prim_texfamily::skylinevice_prim_texfamily(image, frame, which) }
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
) -> u32 {
    unsafe {
        sv_prim::startup_reader_chokes::startup_reader_deferred::skylinevice_reader_deferred_ranges(
            image, dcb, records, count,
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
    depth: f32,
) -> u32 {
    unsafe { sv_prim::startup_toolkit_ops::skylinevice_toolkit_default_clear(image, saved, depth) }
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
