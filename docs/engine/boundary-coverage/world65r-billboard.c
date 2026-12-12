/* Hand-recovered PS5 ELF 013211F9..013212C9 in RunRetailPostDefaultRootWriters.
 * Hex-Rays did not produce the 0131FD30 body. This excerpt describes only
 * the 44-byte writer feeding 0092C890. It does not imply execution of job 62.
 * Preserve the original lock failure, instrumentation and access continuation. */
void RunRetailPostDefaultRootWriters_BillboardStructuredRing44_partial(
    WriteRequest *request /* original RSP + 5A0h */)
{
    Ring *ring = &BillboardStructuredRing44;                // 013211F9
    if (!SelectRotatingRootChildByLiveSerial(ring, request)) // 0132120B
        goto resume;
    Root *layout = ring->entries[0];
    uint32_t length = u32(layout, 8) * (u16(layout, 12) & 4095);
    bool instrument = qword_0A3E9CC0 != 0;                 // see ELF 0132123D
    request->lengthAt12 = request->lengthAt8 = length;
    uint32_t *dst = request->mapped;                       // 0132125D
    dst[0] = 0;
    dst[1] = 0x3C8B4396;                                  // 09AB04B0+4
    dst[2] = u32_bits_at(0x0C042D00);                       // live setting
    dst[10] = 7;
    dst[3] = 0x40400000;
    dst[4] = 0x3DB851EC;                                   // 09ABD0B0
    dst[5] = 0x3EB33333;
    dst[6] = 0xBE4CCCCD;
    dst[7] = 0x3F4CCCCD;
    dst[8] = 0x3E99999A;
    dst[9] = 2;                                            // 01321289
    if (instrument)
        original_optional_calls_at_0132839E();
    Context *ctx = tls_context();
    Root *published = ring->entries[select_slot_0021EC00(ring)];
    if (published && (uint16_t)(u16(published, 0x12) - 1) < RendererResourceRegistryCapacity) {
        byte(ctx, 0x12124) = 1;
        RecordResourceAccessBookkeeping(ctx, 0, published, 0xFFFFFFFFFFFF, 0x81);
    }
resume:
    continue_at_013212C9();
}
