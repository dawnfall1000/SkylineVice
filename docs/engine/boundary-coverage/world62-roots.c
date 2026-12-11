/* Partial manual pseudo-C, retail ELF 0131FD30. Hex-Rays returned no body.
   Only the normal mapped write spans are shown. Ellipses omit CPU producers,
   diagnostic branches and alternate paths. Names match the world62 IDA batch. */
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
    // ... selected child check, 013363E0, cookie and return ...
    return;
}
