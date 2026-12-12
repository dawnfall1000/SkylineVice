/* Partial manual pseudo-C, retail ELF 0131FD30. Hex-Rays returned no body.
   Only the normal mapped write spans and verified scene width path are shown. Ellipses omit CPU producers,
   diagnostic branches and alternate paths. Names match the world62 IDA batches. */
void RunRetailPostDefaultRootWriters(void) {
    // ... initialize mapping records, handle diagnostic gates ...
    if (SelectRotatingRootChildByLiveSerial(firstRoot, &map560)) { // 0131FDAA
        map560.length = map560.capacity =
            firstRoot[0]->count * (firstRoot[0]->strideFlags & 0xFFF);
    }
    writeActive = 1;
    selectedMapping = map560.data; // 0131FDE9, global 0C036978
    // ... per-frame field writes, extent 0x800, padding coverage unknown ...
CheckFirstRootChildAfterFrameWrites: // 01333A9B
    // RDX = firstRoot[selectIndex(firstRoot)] at 01333A97.
    // ... non-null child range check ...
    selectedMapping = NULL;
    writeActive = 0;
    // ... refresh source, including optional source+0x1D8 copy ...
    if (SelectRotatingRootChildByLiveSerial(secondRoot, &map560)) { // 01333C28
        map560.length = map560.capacity =
            secondRoot[0]->count * (secondRoot[0]->strideFlags & 0xFFF);
    }
    memcpy(map560.data, secondSource, 0x140); // 01333C64
CheckSecondRootChildAfterFrameCopy: // 01333C9C
    // ... selected child check, gather third-root fields ...
    SelectRotatingRootChildByLiveSerial(thirdRoot, &map5A0); // 01334099
    // ... pack three 0xB4 records, last eight bytes at +0x214 (0133451C) ...
CheckThirdRootChildAfterFramePack: // 0133454F
    // ... selected child check, including out-of-range branch to 0133628D ...
CallFrameColorPickerPreparation: // 01334567
    PrepareFrameColorPickerGraphicsTable(); // tail at 01336FFE binds graphics
    // 0133456C checks the stack cookie before the epilogue.
    return;
    // ... other blocks omitted. This is a separate fragment, not fallthrough.
LoadSceneColorForFrameWidth: // 01325C95
    view = RetailSceneColorAttachment;
    backing = load_ptr(view + 8);                      // 01325CA2
    mip = (load_u8(view + 0x12) >> 1) & 15;          // 01325CA6
    width = max(1u, load_u16(backing + 0x38) >> mip); // 01325CA9..01325CB9
    // CVTTSS2SI converts to signed 64 bits, then stock stores the low dword.
    g_ScaledFrameSceneWidth1 = low32(trunc_i64(width * g_FrameSceneWidthScale1));
    g_ScaledFrameSceneWidth0 = low32(trunc_i64(width * g_FrameSceneWidthScale0));
    g_ScaledFrameSceneWidth3 = low32(trunc_i64(width * g_FrameSceneWidthScale3));
    g_ScaledFrameSceneWidth2 = low32(trunc_i64(width * g_FrameSceneWidthScale2));
    // Additional register inputs omitted. The call consumes the unscaled width.
    PackSubsurfaceFrameConstants(&Row180NestedSubsurfaceOwner, width, load_u32(0x0BF6DFB8),
                load_u32(0x0BF6DFBC)); // 01325D12
    // ... remaining code omitted ...
    return;
}
