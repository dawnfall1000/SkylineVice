// Translate host arena exceptions into status codes at the C++ boundary.
#include "prx/libc/include/GuestArena.hpp"

#include <windows.h>

namespace {
constexpr std::size_t granule = 0x10000;
constexpr std::uint32_t success = 0;
constexpr std::uint32_t invalid_range = 1;
constexpr std::uint32_t claim_failed = 2;
constexpr std::uint32_t commit_failed = 3;
constexpr std::uint32_t reset_failed = 4;
}

// The engine owner serializes this call and validates that a release names
// its exact committed range. Keeping the loader's range tracker in the
// transaction prevents other title allocations from reusing these pages.
extern "C" __declspec(dllexport) std::uint32_t skylinevice_fixed_host_arena_nid_no_patch(
    void* base, std::size_t bytes, bool release) noexcept {
    using namespace GuestArena;
    if (base == nullptr || bytes == 0
        || (reinterpret_cast<std::uintptr_t>(base) & (granule - 1)) != 0
        || (bytes & (granule - 1)) != 0
        || !GuestArenaContains_nid_postfix(base, bytes)) {
        return invalid_range;
    }

    if (!release) {
        try {
            GuestArenaMarkUsed_nid_postfix(base, bytes);
        } catch (...) {
            return claim_failed;
        }
        try {
            GuestArenaCommit_nid_postfix(base, bytes, PAGE_READWRITE, granule);
            return success;
        } catch (...) {
            // A failed commit can have replaced part of the placeholder.
            // Keep the claim if rollback cannot restore the complete range.
        }
    }

    try {
        GuestArenaReset_nid_postfix(base, bytes);
        GuestArenaRelease_nid_postfix(base, bytes);
    } catch (...) {
        return reset_failed;
    }
    return release ? success : commit_failed;
}
