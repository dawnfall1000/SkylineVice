---
name: ps5-fih-pkgfs
description: Use when reading PS5 FIH packages. Probe outer PFS first.
---

- Open packages read-only. Distinguish the LE FIH envelope from the BE nested CNT metadata before applying PFS offsets. Check the actual outer superblock's mode and plaintext seed: debug header flags and readable CNT metadata alone do not prove an unencrypted PFS.
- Refuse opaque PFS if the required EKPFS/passcode is unavailable. Do not treat the public seed or an encrypted key record as a usable key.
- Use the outer inode block map and NAPS for header-stripped Kraken random access. Validate cached mappings against package size, mtime and header hash; keep sidecars and any requested outputs outside the dump directory.
- Compare raw file signatures and exact differing offsets before interpreting mismatched hashes of equal-length SELF/PRX files. Preserve raw package members separately from any converted or patched runtime inputs.
- Before claiming a codec gap, run `pkgfs verify` (decodes every Kraken block) and `pkgfs layout` (raw/Kraken/sparse per member); use `extents`/`range` (svpkg_extents/svpkg_package_range) for in-place reads at absolute .pkg offsets, which only raw contiguous members support.
- Point every consumer (Kyty, sv_core::dump, dump_path.py) at one explicit sidecar via SKYLINEVICE_PKGFS_INDEX; never default it next to the package.
- See SkylineVice `docs/ps5-pkg-format.md` and `crates/sv-pkgfs/include/sv_pkgfs.h` for layout, scope and ABI.