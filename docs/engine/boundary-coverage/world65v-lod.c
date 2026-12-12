/* Hand-recovered PS5 ELF excerpt, RunRetailPostDefaultRootWriters.
 * Hex-Rays failed on 0131FD30. Scope is the ordinary map, record
 * boundaries and publication. Interior scalar math stays in the ELF.
 * See common-frame-writer.asm under post/native_post/scalar_buffer_evidence.
 */
void WriteLodFrameExcerpt(MapRequest *request /* RSP + 5A0h */)
{
    Ring *ring = LodFrameRingPointer;                      // 01320C4D
    if (SelectRotatingRootChildByLiveSerial(ring, request)) {
        Root *layout = ring->entries[0];
        uint32_t bytes = u32(layout, 8) * (u16(layout, 12) & 4095);
        request->lengthAt12 = request->lengthAt8 = bytes;
    }
    // Both branches reach 01320C8D. No new null branch at the map.
    uint32_t *dst = request->mapped;
    dst[0] = byte_at(0x0A942C30);
    dst[1] = u32_bits_at(0x09AAF5F0);
    dst[2] = u32_bits_at(0x09AAF5F4);
    dst[3] = 0;
    dst[4] = u32_bits_at(0x0A942C34);
    original_scalar_writes_01320CB5_through_013210BF(dst);
    dst[61] = 0x3ECCCCCD;                                 // 013210C0
    dst[0] |= (byte_at(0x0BF8F3B8) << 3) | 4;
    if (qword_0A3E9CC0)
        original_optional_calls_at_0132835A();
    ring = LodFrameRingPointer;                           // 013210F2
    Context *ctx = tls_context();
    Root *child = ring->entries[select_slot_0021EC00(ring)];
    // Native close at 0132110E refreshes this child from request->mapped.
    if (child && (uint16_t)(u16(child, 0x12) - 1) < RendererResourceRegistryCapacity) {
        byte(ctx, 0x12124) = 1;
        RecordResourceAccessBookkeeping(ctx, 0, child, 0xFFFFFFFFFFFF, 0x81);
    }
    continue_at_01321126();
}
