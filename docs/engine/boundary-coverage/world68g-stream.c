/* PS5 retail, manual excerpts. Zword analyses are partial.
 * 0x3004da0 graph 674b21d4a159ec3d15a77720dde1b84624d0f45ac90df5d73f3be2b5ea1c69e8
 *           C 6732fbc784751e807bb761f2fb1b921ca593207edeb699a4b1c5f856bf28a37f
 * 0x133fee0 graph d9f092eff5b770bc5d74ad385895f143aa1c43fa914ef2fba80c2bb1d391905c
 *           C 01f78c1450d1ab273c063abdd524072baef6af56533d16191b5faed9ba2c3312
 * 0x3819340 graph de1fd9f44ff134c0957c79f325d23421678b00933a971cf39de66e3d3b35ce72
 *           C 570d767007011bc253fdff2eacc81d3fa1b3d4cd846293cc667e75883fe8d7a3
 * The allocator's capacity, stored record size and readable prefix differ.
 * The view rebuild observes the backing chosen by the engine.
 */
static const unsigned char RetailSmallStreamingAllocationPageClasses[25] = {
    1,1,2,4,4,8,8,8,8,12,12,12,12,16,16,16,16,24,24,24,24,24,24,24,24
}; /* ELF 09E7FDF0 */

/* CreateRetailStreamingTextureBacking, ELF 03004DA0. Local expression
 * for the page count from the streaming entry, separate from the
 * CalculateRetailSurfaceSpanAndAlignment call on the fresh descriptor. */
unsigned streaming_allocation_bytes(unsigned short pages)
{
    if (pages < 25)
        return (unsigned)RetailSmallStreamingAllocationPageClasses[pages] << 12;
    return (((unsigned)pages << 12) + 65535) & 0x1fff0000;
}

/* RebuildRetailStreamedTextureView, ELF 0133FEE0. Inputs at the native
 * handoff. The source layout is inferred in startup_streamed_texture.rs.
 * This excerpt does not reconstruct the consumer's GPU instructions. */
void observe_streamed_view(const void *backing, const void *request)
{
    uint64_t bytes = (uint64_t)read32(backing, 8) * (read16(backing, 12) & 0xfff);
    uint64_t data = read64(backing, 24);
    unsigned dropped = read32(request, 0x14);
    observe_record(bytes, data, description_at(backing, 56), dropped);
}

/* 01342938..01342A35, stock cube descriptor branch. The data address
 * stays fixed. The native view instead selects the original mip range. */
void apply_cube_base(const void *backing, const void *request, Surface *surface)
{
    unsigned base = max(read32(request, 4), read32(request, 0x14));
    if (read8(backing, 0x3e) == 2 && base != 15 &&
        !(read16(backing, 0x43) & 0x1000)) {
        surface->base_mip = 0;
        surface->width = read16(backing, 0x38) >> base;
        surface->height = read16(backing, 0x3a) >> base;
        surface->last_mip = read8(backing, 0x42) - base - 1;
    } else {
        /* Original non-rebased descriptor and sentinel path at 01342943. */
        set_view_base_and_limits(surface, base, request);
    }
}

/* ScaleformHalComplexEmitFilterPop (01A1DD50), inline transitions after
 * stock removes the mask and releases captured resources. The native
 * setter and the inline paths compare identical mode colour classes.
 * The retained target query at 01A1DEA9 also rejoins stock at 01A1DEB7.
 */
void restore_popped_mask_state(Hal *hal, unsigned remaining)
{
    unsigned mode = remaining ? 6 : 1;
    if (hal->mode == mode && hal->reference == remaining)
        return;
    if (hal->console_context)
        original_inline_mask_state(hal, mode, remaining);
    else
        ordered_mask_mode(hal, mode, remaining);
}
