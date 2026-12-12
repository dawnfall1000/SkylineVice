/* Manual partial pseudo-C, PS5 ELF 0009B250..000AEFFD.
 * Inline material scalar, output item and meshlet decision excerpts. Omitted
 * state, descriptor writes and continuations are not safe to skip.
 * See world64w-names.tsv, world66l-names.tsv, world67s-names.tsv, world67t-names.tsv and world67z-names.tsv for verified sites. */
void RunRetailPassDrawIndirectAndDispatch_9B250_partial(
    Context *ctx, int kind, Model *model, unsigned outputOrdinal)
{
    // 0031299B can advance the ordinal after selecting the material.
    int tier = kind <= 7 ? kind + 8 : kind;
    byte(ctx, 0x125D3) = (uint8_t)tier;                 // 0009B3FE
    uint32_t *words = ptr(effect, 0xC68);             // 0009B44A
    Pass **passes = ptr(effect, 0xC78);               // 0009B456
    unsigned technique = byte(threadBase, -0x944);    // 0009B45D ReadInlineModelTechniqueSelector
    unsigned base = (words[technique] >> 15) & 511;  // 0009B464 ExtractInlineModelPassBase
    unsigned ordinal = base + variation;             // 0009B471 AddInlineModelPassVariation
    Pass *next = passes[ordinal];                     // 0009B474
    if (ptr(ctx, 0x121D8) != next) goto loc_9D051;    // 0009B47B
    // Fixed-state selection omitted. Only the prebuilt graphics scalar
    // branch is shown. Keep alternate constant, compute, release and dirty
    // handling in the original function. See also 002EBB00.
    Record *prebuilt = ptr(bindingSet, 0x30);           // 0009B4F9
    if (!prebuilt) goto loc_A83F9;
    unsigned id = bindList[0];                        // 0009B52D
    if (id == 0xFF) goto loc_A6B4F;
    unsigned recordIndex = byte(layout,0); // 0009B544 LoadInlineModelTrailingRecordIndex
    Record *trailing = &prebuilt[recordIndex]; // stride 16, points at a variable payload
    uint32_t relative = (uint32_t)trailing->ptr
                      - (uint32_t)RendererLegacyStorageBaseInput; // 0009B559
    if (id & 0x80) goto loc_AAC3A;
    unsigned scalar = id & 0x7F; // 0009B549 ExtractInlineModelMaterialScalarIndex
    link = ptr(ctx,0x121D8); // 0009B56A LoadInlineModelGraphicsScalarPass
    unsigned at = byte(link,0x56) + scalar;           // 0009B576
    // Standard 20/21 mesh 2670/2671 reads word 2 as D1. Pixel word 3
    // selects a D2 array. PS5024/5025 adds word 6 to flat words 0,1,4,5.
    if (qword(ctx,0x1E6E8+8*(at>>1))) goto loc_A9822;
    dword(ctx,0x1E6A8+4*at) = relative;              // 0009B5AA
    // Dirty low-water updates omitted. The two recipients have independent
    // exclusive limits. With index 11 the 6304..6306 mesh ends at 11 and
    // only PS6063/6064 consumes the four D2 words. Structure 6257..6259
    // reads word 3 as D1 and PS5996/5997 reads words 0,1,2,4 as D2.
    Stage *first = ptr(link,0x168); // 0009B5EA LoadInlineModelFirstGraphicsStage
    if (first && at < byte(first,7)) { // 0009B5FD skips to 0009B620
        SetShRegisterRangeDirect(ctx+0x12610,dword(first,8)+byte(first,6)+at,
                                 &dword(ctx,0x1E6A8+4*at),1);
    }
    Stage *second = ptr(link,0x178); // 0009B620 LoadInlineModelSecondGraphicsStage
    if (second && at < byte(second,7)) { // 0009B633 skips to 0009B658
        SetShRegisterRangeDirect(ctx+0x12610,dword(second,8)+byte(second,6)+at,
                                 &dword(ctx,0x1E6A8+4*at),1);
    }
    trailing->epoch = (uint32_t)RendererFrameEpoch;   // 0009B69B
    // Remaining original operations omitted.
}
