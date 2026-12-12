/* Manual partial pseudo-C, PS5 ELF 0009B250..000AEFFD.
 * Only the output item and direct meshlet decision are shown. Omitted
 * state, descriptor writes and continuations are not safe to skip.
 * See world64w-names.tsv for the verified sites. */
void RunRetailPassDrawIndirectAndDispatch_9B250_partial(
    Context *ctx, int kind, Model *model, unsigned outputOrdinal)
{
    // 0031299B can advance the ordinal after selecting the material.
    int tier = kind <= 7 ? kind + 8 : kind;
    byte(ctx, 0x125D3) = (uint8_t)tier;                 // 0009B3FE
    if ((byte(model, 0x31) & 0x80) && qword_0E381C58)
        goto loc_AA639;                                // callback
    Geometry *item = ptrArray(model, 8)[outputOrdinal]; // 0009BB34
    tlsPtr(-0xA80) = item;
    if (ptr(item, 0x38) && tlsPtr(-0xA78) && byte_0E383C98 == 1)
        goto alternateSet;

    // Normal selection excerpt. linkedVS and pass come from omitted setup.
    if ((byte(linkedVS, 15) & 3) != 3 || !ptr(item, 0x40))
        goto otherGeometry;
    // 000A5122..000A51A8, reached on the mesh path
    Root *vertices = ptr(item, 8);
    unsigned vertexBytes = dword(vertices, 8) * (word(vertices, 12) & 0xFFF);
    Wrapper *wrapper = ptr(item, 0x40);
    View *meshlets = ptr(ptr(wrapper, 0), 0x28);
    unsigned semantic = VisibilityBufferSemanticCell2;  // 000A51A1, u16
    bool meshSelected = true;
    if (!semantic) goto loc_AD7D2;
    unsigned slot = semantic >> 2;                     // 000A51BC
    if (ptr(ctx, 0x40 + 8 * slot) != meshlets) {
        ptr(ctx, 0x40 + 8 * slot) = meshlets;           // 000A51D2
        qword(ctx, 0x20) |= 1u << (semantic & 3);
        if (ptr(ctx, 0xE780 + 8 * slot)) {
            // Pool indexing omitted. Last release takes a separate path.
            if (--poolEntryFor(ptr(ctx, 0xE780 + 8 * slot))->refs == 0)
                goto loc_A7146;
        }
        ptr(ctx, 0xE780 + 8 * slot) = 0;
        word(ctx, 0x6200 + 2 * slot) = 0;
    }

    unsigned lane = tlsByte(-0x144);                    // 0009D218
    if (dword_0E3D1D30[lane] != 0) goto visibilityPath;
    if (!tlsByte(-0xA70)) goto loc_AB1DD;
    if (tlsPtr(-0xAA8) || tlsPtr(-0xAA0) || tlsPtr(-0xA90) || tlsDword(-0xA88))
        call_002CDFE0(tlsAddress(-0xAA8), 0);
    if (!meshSelected) goto loc_A610F;                  // indexed sibling joins here
    if (!qword_0A3E9CC0) goto loc_A7283;
    if (byte(ctx, 0x125D3) >= 12) goto otherTier;
    if (!ptr(pass, 0x20) && !ptr(pass, 0x28)) goto loc_A7B10;
    byte(ctx, 0x12124) = 1;
    unsigned blocks = ((dword(wrapper, 8) & 0x7FFF) + 31) >> 5;
    DrawRetailDirectIndexAuto(ctx, blocks);             // 000A6EB0, not Vulkan groups
    // 0009C2F3 is a separate sibling site. No live edge inferred here.
}
