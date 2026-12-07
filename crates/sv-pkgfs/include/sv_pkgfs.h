#ifndef SV_PKGFS_H
#define SV_PKGFS_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

typedef struct svpkg svpkg;
typedef struct svpkg_info {
    uint64_t size;
    uint32_t attributes;
    uint32_t mode;  /* PFS Unix mode, or CNT flags1. */
} svpkg_info;

enum {
    SVPKG_DIRECTORY = 1, SVPKG_CNT = 2, SVPKG_ENCRYPTED = 4,
    SVPKG_OK = 0, SVPKG_STOPPED = 1,
    SVPKG_INVALID = -1, SVPKG_NOT_FOUND = -2, SVPKG_BAD_FORMAT = -3,
    SVPKG_UNSUPPORTED = -4, SVPKG_IO = -5, SVPKG_INTERNAL = -6
};

/* Paths are NUL-terminated UTF-8. Member paths are exact, root-relative,
   slash-separated; empty string is the root. NULL cache means no writes.
   Optional cache is an explicit writable .svidx path, not the package path.
   Handle calls may run concurrently, but close must wait for all calls.
   All non-null pointers must be valid for the call and non-overlapping.
   Use DLL's allocator via svpkg_close, never free a handle directly. */
int32_t svpkg_open(const char *package_path, const char *cache_path, svpkg **out);
void svpkg_close(svpkg *pkg);
int32_t svpkg_stat(const svpkg *pkg, const char *path, svpkg_info *out);
/* Returns success with a short count at EOF (zero at/past EOF). On failure,
   count is zero and buffer contents are unspecified. NULL buffer is valid only
   when len=0. Encrypted metadata is stat/listable but read returns -4. */
int32_t svpkg_read(const svpkg *pkg, const char *path, uint64_t offset,
                   uint8_t *buffer, size_t len, size_t *out_count);
/* Immediate children in bytewise path order. Names are full member paths;
   path/info pointers expire on callback return. Nonzero callback stops list. */
typedef int32_t (*svpkg_visitor)(void *user, const char *path, const svpkg_info *info);
int32_t svpkg_list(const svpkg *pkg, const char *path, svpkg_visitor visitor, void *user);

/* Codec utility for readers using the same SVIDX001 block map. Decodes one
   header-stripped NAPS compressed block; no package handle required. */
int32_t svpkg_decode_kraken(const uint8_t *src, size_t src_len, uint32_t flags,
                           uint32_t split, uint8_t *dst, size_t dst_len);
#ifdef __cplusplus
}
#endif
#endif
