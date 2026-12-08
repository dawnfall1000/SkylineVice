// Golden-vector oracle for crates/sv-stream-bridge/src/startup_txd_layout.rs.
//
// Built from the vendored KytyPS5 tiler (third_party/KytyPS5/src/graphics/guest_gpu/tile.cpp,
// gpu_format.cpp) outside the Kyty build; see build.sh. For each description it prints
//  (a) TileGetTiledTextureLayout: per-mip offset/size/pitch/height/tail, block slice size, total;
//  (b) the detiled buffer of a synthetic tiled input whose every storage element holds its own
//      linear element index, as FNV-1a 64 over the u32 LE indices in tight order
//      (layer, z, y, x) per mip. `--dump DIR` additionally writes each mip's index stream.
// Detile address composition is Kyty's gpu_tiler_common.inc main() (TILE == 0):
//   tiled = mip.offset + block.z * block_slice + (block.y * blocks_per_row + block.x) * BLOCK
//           + block_offset(p + tail), block = p / block extent.
// Linear (mode 0) has no TileGetTiledTextureLayout arm. Its reference is TileGetTextureSize
// (kLinear: per-level pitch aligned to 256 bytes, reverse mip order, slice aligned to 256),
// TileGetTextureTotalSize (volumes: slice * depth) and ImageInfo::UpdateSize/LinearLayout
// (arrays: slice * layers; slice stride = the aligned slice): address = unit * slice + mip
// offset + y * pitch * bpe + x * bpe, unit = layer or z. Kyty has no 1D surface dimension:
// a 1D texture (TXD kind 0) is the 2D surface of height 1.
#include "graphics/guest_gpu/tile.h"

#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

using namespace Libs::Graphics;

struct Case {
	const char* name;
	uint32_t    kind; // TXD kind: 0 = 1D(array), 1 = 2D/array, 2 = cube(array), 3 = volume
	uint32_t    hw;   // Prospero BufferFormat (== TXD base-format byte)
	uint32_t    mode; // Prospero TileMode: 0 = linear, 5 = Standard4KB, 9 = Standard64KB
	uint32_t    width, height, depth_or_layers, levels;
};

// Live descriptions from target/r167.out (mkbk/view lines; engine fmt mapped to the base format by
// crates/sv-prim/src/startup_txd_view.rs), then synthetic coverage.
static const Case CASES[] = {
    {"live_bc7_512x512x32_m9", 1, 0xb5, 9, 512, 512, 32, 10},
    {"live_bc5_256x256x32_m9", 1, 0xb1, 9, 256, 256, 32, 9},
    {"live_bc7_256x256x48_m9", 1, 0xb5, 9, 256, 256, 48, 9},
    {"live_bc5_256x256x8_m9", 1, 0xb1, 9, 256, 256, 8, 9},
    {"live_bc7_256x256x16_m9", 1, 0xb5, 9, 256, 256, 16, 9},
    {"live_bc5_256x256x64_m9", 1, 0xb1, 9, 256, 256, 64, 9},
    {"live_bc5_256x256x48_m9", 1, 0xb1, 9, 256, 256, 48, 9},
    {"live_bc1_256x256x64_m9", 1, 0xa9, 9, 256, 256, 64, 9},
    {"live_bc7_1024_m9", 1, 0xb5, 9, 1024, 1024, 1, 9},
    {"live_bc7srgb_1024_m9", 1, 0xb6, 9, 1024, 1024, 1, 9},
    {"live_bc7srgb_512_m5", 1, 0xb6, 5, 512, 512, 1, 8},
    {"live_bc7_256_m5", 1, 0xb5, 5, 256, 256, 1, 7},
    {"live_bc1_512_m5", 1, 0xa9, 5, 512, 512, 1, 8},
    {"live_bc1_4_m5", 1, 0xa9, 5, 4, 4, 1, 1},
    {"live_bc1_1024_m5", 1, 0xa9, 5, 1024, 1024, 1, 9},
    {"live_bc3srgb_1024x512_m5", 1, 0xae, 5, 1024, 512, 1, 8},
    {"live_bc1_1024x512_m5", 1, 0xa9, 5, 1024, 512, 1, 8},
    {"live_bc1srgb_512_m5", 1, 0xaa, 5, 512, 512, 1, 8},
    {"live_bc1_256_m5", 1, 0xa9, 5, 256, 256, 1, 7},
    {"live_rgba8_32x16_m5", 1, 0x38, 5, 32, 16, 1, 1},
    // Synthetic: every element size, non-square, non-power-of-two, arrays, cubes, partial and full
    // chains, volumes. Each geometry in both modes.
#define BOTH(name, kind, hw, w, h, dl, lv)                                                         \
	{name "_m5", kind, hw, 5, w, h, dl, lv}, { name "_m9", kind, hw, 9, w, h, dl, lv }
    BOTH("r8_512x256", 1, 0x01, 512, 256, 1, 10),
    BOTH("r8_37x300x3", 1, 0x01, 37, 300, 3, 9),
    BOTH("r16_130x70", 1, 0x07, 130, 70, 1, 8),
    BOTH("r16_2048x8", 1, 0x07, 2048, 8, 1, 12),
    BOTH("rgba8_257x129", 1, 0x38, 257, 129, 1, 9),
    BOTH("rgba8_1000x3_x2", 1, 0x38, 1000, 3, 2, 10),
    BOTH("rgba8_cube64", 2, 0x38, 64, 64, 6, 7),
    BOTH("rgba16f_200x100", 1, 0x47, 200, 100, 1, 5),
    BOTH("rgba16f_600x600", 1, 0x47, 600, 600, 1, 10),
    BOTH("bc1_300x200", 1, 0xa9, 300, 200, 1, 9),
    BOTH("bc1_2048x1024", 1, 0xa9, 2048, 1024, 1, 12),
    BOTH("bc1_4096_part3", 1, 0xa9, 4096, 4096, 1, 3),
    BOTH("bc4_96x4000", 1, 0xaf, 96, 4000, 1, 12),
    BOTH("bc7_1000x600x3", 1, 0xb5, 1000, 600, 3, 10),
    BOTH("bc7_1024_one", 1, 0xb5, 1024, 1024, 1, 1),
    BOTH("bc7_cube128x2", 2, 0xb5, 128, 128, 12, 8),
    BOTH("bc3_4x4", 1, 0xad, 4, 4, 1, 1),
    BOTH("bc6_2048x512", 1, 0xb3, 2048, 512, 1, 12),
    BOTH("vol_r8_100x50x40", 3, 0x01, 100, 50, 40, 3),
    BOTH("vol_r16_64x64x64", 3, 0x07, 64, 64, 64, 7),
    BOTH("vol_rgba8_64x64x64", 3, 0x38, 64, 64, 64, 7),
    BOTH("vol_rgba8_128x64x40", 3, 0x38, 128, 64, 40, 8),
    BOTH("vol_rgba16f_70x33x20", 3, 0x47, 70, 33, 20, 7),
    BOTH("vol_bc1_128x128x16", 3, 0xa9, 128, 128, 16, 8),
    BOTH("vol_bc7_256x256x8", 3, 0xb5, 256, 256, 8, 9),
    BOTH("vol_bc7_32x32x32", 3, 0xb5, 32, 32, 32, 6),
#undef BOTH
    // Linear (mode 0). First: the r171a stop, a 1D RGBA8 sRGB texture of 133 texels.
    {"live_1d_rgba8srgb_133_m0", 0, 0x82, 0, 133, 1, 1, 1},
    {"lin_1d_rgba8_133_mips8", 0, 0x82, 0, 133, 1, 1, 8},
    {"lin_1d_r8_1000_mips10", 0, 0x01, 0, 1000, 1, 1, 10},
    {"lin_1d_r16_70", 0, 0x07, 0, 70, 1, 1, 1},
    {"lin_1d_rgba8_64x4_mips7", 0, 0x38, 0, 64, 1, 4, 7},
    {"lin_1d_rgba16f_3x2", 0, 0x47, 0, 3, 1, 2, 2},
    {"lin_r8_512x256", 1, 0x01, 0, 512, 256, 1, 10},
    {"lin_r8_37x300x3", 1, 0x01, 0, 37, 300, 3, 9},
    {"lin_r16_130x70", 1, 0x07, 0, 130, 70, 1, 8},
    {"lin_rgba8_257x129", 1, 0x38, 0, 257, 129, 1, 9},
    {"lin_rgba8_1000x3_x2", 1, 0x38, 0, 1000, 3, 2, 10},
    {"lin_rgba8_cube64", 2, 0x38, 0, 64, 64, 6, 7},
    {"lin_rgba16f_200x100", 1, 0x47, 0, 200, 100, 1, 5},
    {"lin_bc1_300x200", 1, 0xa9, 0, 300, 200, 1, 9},
    {"lin_bc7_1000x600x3", 1, 0xb5, 0, 1000, 600, 3, 10},
    {"lin_bc3_4x4", 1, 0xad, 0, 4, 4, 1, 1},
    {"lin_vol_r8_100x50x40", 3, 0x01, 0, 100, 50, 40, 3},
    {"lin_vol_rgba8_64x64x64", 3, 0x38, 0, 64, 64, 64, 7},
    {"lin_vol_bc1_128x128x16", 3, 0xa9, 0, 128, 128, 16, 8},
};

static uint64_t Fnv(uint64_t hash, uint32_t value);

// Linear: see the header comment. Returns false when the reference refuses the description.
static bool EmitLinear(const Case& c, const char* dump) {
	const bool               volume = c.kind == 3;
	const auto               format = static_cast<Prospero::BufferFormat>(c.hw);
	TileTextureElementLayout element {};
	if (!TileGetTextureElementLayout(format, element)) {
		return false;
	}
	TileSizeAlign  slice {};
	TileSizeOffset levels[16] {};
	TilePaddedSize padded[16] {};
	TileGetTextureSize(format, c.width, c.height, c.levels, Prospero::TileMode::kLinear, &slice,
	                   levels, padded);
	uint64_t total = 0;
	if (volume) {
		TileSizeAlign all {};
		TileGetTextureTotalSize(format, c.width, c.height, c.depth_or_layers, c.levels,
		                        Prospero::TileMode::kLinear, true, all);
		total = all.size;
	} else {
		total = uint64_t {slice.size} * c.depth_or_layers;
	}
	const auto bpe = element.bytes;
	std::printf("case\t%s\t%u\t0x%02x\t%u\t%u\t%u\t%u\t%u\t%u\t%llu\t%llu\t%u\n", c.name, c.kind,
	            c.hw, c.mode, c.width, c.height, c.depth_or_layers, c.levels, bpe,
	            (unsigned long long)total, (unsigned long long)slice.size, c.levels);
	for (uint32_t level = 0; level < c.levels; ++level) {
		const uint32_t tw = element.texel_width, th = element.texel_height;
		const uint32_t width  = ((c.width >> level ? c.width >> level : 1u) + tw - 1u) / tw;
		const uint32_t height = ((c.height >> level ? c.height >> level : 1u) + th - 1u) / th;
		const uint32_t units  = volume
		                            ? (c.depth_or_layers >> level ? c.depth_or_layers >> level : 1u)
		                            : c.depth_or_layers;
		const uint32_t pitch  = padded[level].width / tw;
		uint64_t              hash = 0xcbf29ce484222325ull;
		std::vector<uint32_t> stream;
		for (uint32_t unit = 0; unit < units; ++unit) {
			for (uint32_t y = 0; y < height; ++y) {
				for (uint32_t x = 0; x < width; ++x) {
					const uint64_t address = uint64_t {unit} * slice.size + levels[level].offset +
					                         (uint64_t {y} * pitch + x) * bpe;
					if (address + bpe > total) {
						std::fprintf(stderr, "address outside surface: %s\n", c.name);
						std::exit(1);
					}
					const auto index = static_cast<uint32_t>(address / bpe);
					hash             = Fnv(hash, index);
					if (dump != nullptr) stream.push_back(index);
				}
			}
		}
		std::printf("mip\t%u\t%u\t%u\t%u\t%u\t0\t0\t%016llx\n", level, levels[level].offset,
		            levels[level].size, pitch, padded[level].height / th, (unsigned long long)hash);
		if (dump != nullptr) {
			const std::string path =
			    std::string(dump) + "/" + c.name + "_mip" + std::to_string(level) + ".u32";
			if (FILE* f = std::fopen(path.c_str(), "wb")) {
				std::fwrite(stream.data(), 4, stream.size(), f);
				std::fclose(f);
			}
		}
	}
	return true;
}

static uint64_t Fnv(uint64_t hash, uint32_t value) {
	for (int i = 0; i < 4; ++i) {
		hash ^= (value >> (8 * i)) & 0xffu;
		hash *= 0x100000001b3ull;
	}
	return hash;
}

int main(int argc, char** argv) {
	const char* dump = argc == 3 && std::strcmp(argv[1], "--dump") == 0 ? argv[2] : nullptr;
	std::printf("# kyty-tile-oracle: TileGetTiledTextureLayout + TileGetBlockOffset (KytyPS5 tile.cpp)\n");
	std::printf("# case name kind hw mode width height depth_or_layers levels bpe total block_slice "
	            "first_tail\n");
	std::printf("# mip level offset size pitch height tail_x tail_y fnv64(detiled u32 indices)\n");
	for (const auto& c: CASES) {
		if (c.mode == 0) {
			if (!EmitLinear(c, dump)) std::printf("unsupported\t%s\n", c.name);
			continue;
		}
		const bool             volume = c.kind == 3;
		TileSurfaceDescription desc {static_cast<Prospero::BufferFormat>(c.hw),
		                             static_cast<Prospero::TileMode>(c.mode),
		                             volume ? TileSurfaceDimension::Dim3D : TileSurfaceDimension::Dim2D,
		                             c.width,
		                             c.height,
		                             volume ? c.depth_or_layers : 1u,
		                             c.levels,
		                             volume ? 1u : c.depth_or_layers};
		TileSurfaceLayout      layout {};
		TileMipLayout          mips[16] {};
		if (!TileGetTiledTextureLayout(desc, layout, mips)) {
			std::printf("unsupported\t%s\n", c.name);
			continue;
		}
		const auto& block = layout.texture.block;
		const auto  bpe   = block.bytes_per_element;
		std::printf("case\t%s\t%u\t0x%02x\t%u\t%u\t%u\t%u\t%u\t%u\t%llu\t%llu\t%u\n", c.name, c.kind,
		            c.hw, c.mode, c.width, c.height, c.depth_or_layers, c.levels, bpe,
		            (unsigned long long)layout.total_size,
		            (unsigned long long)layout.block_slice_size, layout.first_tail_level);
		const uint32_t tw = layout.texture.texel_width, th = layout.texture.texel_height;
		for (uint32_t level = 0; level < c.levels; ++level) {
			const auto&    mip    = mips[level];
			const bool     tail   = level >= layout.first_tail_level;
			const uint32_t width  = ((c.width >> level ? c.width >> level : 1u) + tw - 1u) / tw;
			const uint32_t height = ((c.height >> level ? c.height >> level : 1u) + th - 1u) / th;
			const uint32_t depth =
			    volume ? (c.depth_or_layers >> level ? c.depth_or_layers >> level : 1u)
			           : c.depth_or_layers;
			const uint32_t blocks_per_row = (mip.pitch + block.block_width - 1u) / block.block_width;
			const uint32_t tail_x = tail ? mip.tail_x : 0u, tail_y = tail ? mip.tail_y : 0u;
			uint64_t       hash = 0xcbf29ce484222325ull;
			std::vector<uint32_t> stream;
			for (uint32_t z = 0; z < depth; ++z) {
				for (uint32_t y = 0; y < height; ++y) {
					for (uint32_t x = 0; x < width; ++x) {
						const uint32_t bx = x / block.block_width, by = y / block.block_height,
						               bz = z / block.block_depth;
						uint32_t       in_block = 0;
						if (!TileGetBlockOffset(block, (x + tail_x) % block.block_width,
						                        (y + tail_y) % block.block_height,
						                        z % block.block_depth, in_block)) {
							std::fprintf(stderr, "block offset failed: %s\n", c.name);
							return 1;
						}
						const uint64_t tiled = mip.offset + bz * layout.block_slice_size +
						                       (uint64_t {by} * blocks_per_row + bx) *
						                           block.block_size +
						                       in_block;
						if (tiled % bpe != 0 || tiled + bpe > layout.total_size) {
							std::fprintf(stderr, "address outside surface: %s\n", c.name);
							return 1;
						}
						const auto index = static_cast<uint32_t>(tiled / bpe);
						hash             = Fnv(hash, index);
						if (dump != nullptr) stream.push_back(index);
					}
				}
			}
			std::printf("mip\t%u\t%llu\t%llu\t%u\t%u\t%u\t%u\t%016llx\n", level,
			            (unsigned long long)mip.offset, (unsigned long long)mip.size, mip.pitch,
			            mip.height, tail_x, tail_y, (unsigned long long)hash);
			if (dump != nullptr) {
				const std::string path =
				    std::string(dump) + "/" + c.name + "_mip" + std::to_string(level) + ".u32";
				if (FILE* f = std::fopen(path.c_str(), "wb")) {
					std::fwrite(stream.data(), 4, stream.size(), f);
					std::fclose(f);
				}
			}
		}
	}
	return 0;
}
