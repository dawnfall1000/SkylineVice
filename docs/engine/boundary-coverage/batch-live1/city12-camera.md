# Selected mesh records and alternate camera restoration

## City11

The thread block reported zero for A4 but the actual job or context selected an inline exposure record. The two unresolved records were the exact MV-15 publications for ring slots 1 and 0, with native generations 18 and 17. B168, B249 and B26 reported stock views. The corrected draw report reads the error after the complete material dump.

At epoch 1329 the alternate K7 compositor retained TLS camera 1004DBEB20h in prepared slot 0. The regular index was 1. The next temporary activation at 019593C4 selected 1004DBF260h, but the native bridge expected slot 1 as both the prior and temporary camera. The title and native owners both disagreed with that prior-slot assumption.

The original 01959330 code reads TLS[-20h] and uses its non-null bit plus the selector bytes at -3F8h and -144h for the temporary slot. Zword verified the original bytes at 01959396 through the call. Its partial decompilation shows the return value passed back on the restore paths at lines 33, 44 and 105. The existing canonical comment at 019593C4 already records retention of the previous camera. The bridge must return the actual prior pointer and accept the caller's saved camera on restore. This leaves the regular 1 to 1 path and startup operations intact.

## City12

The selected entry and its classification now come from one lookup. B168 resolved an R16_UNORM 32-layer view, B249 a BC1_RGBA_UNORM single-layer texture and B26 a BC1_RGBA_UNORM texture with eight mips. Each selected record matched the publication before native lookup. A4 still failed with 101716C740h and 101716C7A0h. MV-15 identified these records as inline views of 101716C700h and 101716C760h. The run did not establish the ring index at each failed draw or whether a uniform alias failed the storage-only test.

For an explicitly selected job view, check each alias is read-only and has no element stride. Require the exact inline address, its backing's +28h publication and a leased 16-byte root. Never switch to the opposite buffer just because the ring rotated. The empty slot and MV-15 retain their current-only lookup.

Sampled presentation reached generation 1284. The acquired output at epoch 1304, frame generation 435, showed full-color loading artwork. The local 3840×2160 capture `target/city12-frame.png` has SHA-256 `9dd9a7779a59c5e5cebf03778755ad8544c0cfe681b6e1510030399372946e4d`. This does not establish a visible 3D world.
