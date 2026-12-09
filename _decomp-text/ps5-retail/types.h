union __attribute__((aligned(32)))
{
float m256_f32[8];
};

union __attribute__((aligned(32)))
{
double m256d_f64[4];
};

union __attribute__((aligned(32)))
{
__int8 m256i_i8[32];
__int16 m256i_i16[16];
__int32 m256i_i32[8];
__int64 m256i_i64[4];
unsigned __int8 m256i_u8[32];
unsigned __int16 m256i_u16[16];
unsigned __int32 m256i_u32[8];
unsigned __int64 m256i_u64[4];
};

struct
{
unsigned int gp_offset;
unsigned int fp_offset;
void *overflow_arg_area;
void *reg_save_area;
};

typedef __va_list_tag[1];

union __attribute__((aligned(8)))
{
unsigned __int64 m64_u64;
float m64_f32[2];
__int8 m64_i8[8];
__int16 m64_i16[4];
__int32 m64_i32[2];
__int64 m64_i64;
unsigned __int8 m64_u8[8];
unsigned __int16 m64_u16[4];
unsigned __int32 m64_u32[2];
};

union __attribute__((aligned(16)))
{
float m128_f32[4];
unsigned __int64 m128_u64[2];
__int8 m128_i8[16];
__int16 m128_i16[8];
__int32 m128_i32[4];
__int64 m128_i64[2];
unsigned __int8 m128_u8[16];
unsigned __int16 m128_u16[8];
unsigned __int32 m128_u32[4];
};

struct
{
double m128d_f64[2];
};

union __attribute__((aligned(16)))
{
__int8 m128i_i8[16];
__int16 m128i_i16[8];
__int32 m128i_i32[4];
__int64 m128i_i64[2];
unsigned __int8 m128i_u8[16];
unsigned __int16 m128i_u16[8];
unsigned __int32 m128i_u32[4];
unsigned __int64 m128i_u64[2];
};

union __attribute__((aligned(64)))
{
float m512_f32[16];
};

union __attribute__((aligned(64)))
{
double m512d_f64[8];
};

union __attribute__((aligned(64)))
{
__int8 m512i_i8[64];
__int16 m512i_i16[32];
__int32 m512i_i32[16];
__int64 m512i_i64[8];
unsigned __int8 m512i_u8[64];
unsigned __int16 m512i_u16[32];
unsigned __int32 m512i_u32[16];
unsigned __int64 m512i_u64[8];
};

typedef int;

struct
{
unsigned __int8 unknown_000[52];
unsigned int atlas_update_count_0;
void *atlas_update_base_0;
unsigned __int8 unknown_040[4];
unsigned int atlas_update_count_1;
void *atlas_update_base_1;
unsigned __int8 unknown_050[4];
unsigned int atlas_update_count_2;
void *atlas_update_base_2;
unsigned __int8 unknown_060[4];
unsigned int atlas_update_count_3;
void *atlas_update_base_3;
unsigned __int8 unknown_070[4];
unsigned int atlas_update_count_4;
void *atlas_update_base_4;
unsigned __int8 unknown_080[52];
unsigned int paired_copy_count;
void *paired_copy_base;
unsigned __int8 unknown_0c0[1492];
unsigned __int8 update_lock;
unsigned __int8 unknown_695[11];
};

struct
{
unsigned __int8 unknown_000[40];
unsigned int view_type;
unsigned __int8 unknown_02c[4];
void *draw_resource;
};

struct
{
unsigned __int8 unknown_000[448];
float viewport_bounds[4];
unsigned __int8 unknown_1d0[176];
unsigned __int8 viewport_dirty;
};

struct
{
unsigned __int8 unknown_000[600];
void *legacy_viewport_context;
};

struct
{
unsigned __int8 unknown_000[88];
void *base_attachment_24;
void *base_sampled_24;
unsigned __int8 unknown_068[8];
void *base_attachment_25;
void *base_sampled_25;
};

