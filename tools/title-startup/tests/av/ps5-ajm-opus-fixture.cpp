// Exercise the real NID exports with the Win64 process / SysV guest ABI.
#include <windows.h>
#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <fstream>
#include <iterator>
#include <vector>

#define GUEST __attribute__((sysv_abi))
struct BatchInfo { void* buffer; size_t used, size; };
struct Buffer { void* data; size_t size; };
struct Result { int32_t status, codec; };
struct DecodeResult { Result result; int32_t consumed, produced; uint64_t samples; };
static_assert(sizeof(BatchInfo) == 24 && sizeof(Buffer) == 16 && sizeof(DecodeResult) == 24);

static void require(bool ok, const char* message) {
    if (!ok) { std::fprintf(stderr, "%s (Win32 %lu)\n", message, GetLastError()); std::exit(1); }
}

template <class T> T lookup(HMODULE provider, const char* nid) {
    auto symbol = GetProcAddress(provider, nid);
    require(symbol != nullptr, nid);
    return reinterpret_cast<T>(symbol);
}

int main(int argc, char** argv) {
    require(argc == 4, "usage: fixture <absolute provider PRX> <dependency directory> <framed Opus>");
    require(SetDllDirectoryA(argv[2]), "dependency directory");
    auto provider = LoadLibraryExA(argv[1], nullptr, LOAD_WITH_ALTERED_SEARCH_PATH);
    require(provider != nullptr, "load pinned AJM provider");
    const auto init = lookup<int (GUEST *)(int64_t,uint32_t*)>(provider,"dl+4eHSzUu4");
    const auto reg = lookup<int (GUEST *)(uint32_t,uint32_t,int64_t)>(provider,"Q3dyFuwGn64");
    const auto create = lookup<int (GUEST *)(uint32_t,uint32_t,uint64_t,uint32_t*)>(provider,"AxoDrINp4J8");
    const auto destroy = lookup<int (GUEST *)(uint32_t,uint32_t)>(provider,"RbLbuKv8zho");
    const auto begin = lookup<int (GUEST *)(void*,size_t,BatchInfo*)>(provider,"MmpF1XsQiHw");
    const auto configure = lookup<int (GUEST *)(BatchInfo*,uint32_t,const void*,size_t,void*)>(provider,"ezM2OhNxzck");
    const auto clear = lookup<int (GUEST *)(BatchInfo*,uint32_t,void*)>(provider,"uJ3m8INuikg");
    const auto split = lookup<int (GUEST *)(BatchInfo*,uint32_t,const Buffer*,size_t,const Buffer*,size_t,void*)>(provider,"SJ3i0DXP8vg");
    const auto start = lookup<int (GUEST *)(uint32_t,const BatchInfo*,int,void*,uint32_t*)>(provider,"5tOfnaClcqM");
    const auto wait = lookup<int (GUEST *)(uint32_t,uint32_t,uint32_t,void*)>(provider,"-qLsfDAywIY");
    std::ifstream stream(argv[3], std::ios::binary);
    std::vector<uint8_t> framed((std::istreambuf_iterator<char>(stream)), {});
    require(framed.size() > 8, "four length-prefixed Opus packets");
    uint32_t context = 0, instance = 0, batch = 0;
    require(init(4, &context) == 0 && context != 0, "initialize");
    require(reg(context, 0, 0) == 0 && reg(context, 24, 0) == 0, "register MP3 and Opus");
    require(create(context, 24, 1, &instance) == 0 && (instance >> 14) == 24, "create mono Opus instance");
    alignas(8) std::array<uint8_t, 0x5000> scratch{};
    alignas(8) std::array<uint8_t, 64> batchError{};
    BatchInfo info{};
    const auto reset = [&] { require(begin(scratch.data(), scratch.size(), &info) == 0, "batch initialize"); };
    const auto submit = [&] {
        require(start(context, &info, 0x28, nullptr, &batch) == 0 && batch != 0, "batch start");
        require(wait(context, batch, 0, batchError.data()) == 0, "batch wait");
        require(wait(context, batch, 0, nullptr) != 0, "batch receipt retired");
    };
    reset();
    const std::array<uint32_t, 3> params{1, 48000, 0};
    Result initResult{-1,-1};
    require(configure(&info, instance, params.data(), sizeof(params), &initResult) == 0, "queue init");
    require(initResult.status == -1, "queue does not publish");
    submit();
    require(initResult.status == 0 && initResult.codec == 0, "init sideband published");

    const auto decode = [&] {
        reset();
        std::array<int16_t, 513> first{};
        std::array<int16_t, 4 * 960 - first.size()> second{};
        Buffer input{framed.data(), framed.size()};
        const Buffer outputs[]{{first.data(), sizeof(first)}, {second.data(), sizeof(second)}};
        struct { DecodeResult data; uint64_t guard; } publication{{{-1,-1}, -1, -1, 0}, UINT64_MAX};
        auto& decoded = publication.data;
        require(split(&info, instance, &input, 1, outputs, 2, &decoded) == 0, "queue split");
        require(decoded.result.status == -1, "split does not publish before start");
        submit();
        std::printf("status=0x%x consumed=%d/%zu pcm=%d/%zu samples=%llu\n",
            static_cast<unsigned>(decoded.result.status), decoded.consumed, framed.size(), decoded.produced,
            sizeof(first) + sizeof(second), static_cast<unsigned long long>(decoded.samples));
        require(decoded.result.status == 0 && decoded.consumed == static_cast<int32_t>(framed.size()) &&
            decoded.produced == sizeof(first) + sizeof(second) && decoded.samples == 4 * 960, "complete four-packet group");
        require(publication.guard == UINT64_MAX, "no multiple-frame sideband written");
        const auto nonzero = [](auto x) { return x != 0; };
        require(std::any_of(first.begin(), first.end(), nonzero) && std::any_of(second.begin(), second.end(), nonzero), "nonzero PCM in both output spans");
    };
    decode();
    reset();
    Result clearResult{-1,-1};
    require(clear(&info, instance, &clearResult) == 0, "queue clear");
    submit();
    require(clearResult.status == 0, "clear sideband published");
    decode();
    reset();
    std::array<uint8_t, 3> truncated{5, 0, 0};
    auto input = Buffer{truncated.data(), truncated.size()};
    std::array<int16_t, 960> untouched;
    untouched.fill(1234);
    const auto output = Buffer{untouched.data(), sizeof(untouched)};
    DecodeResult rejected{{-1,-1}, -1, -1, 0};
    require(split(&info, instance, &input, 1, &output, 1, &rejected) == 0, "queue truncated input");
    submit();
    require(rejected.result.status == 8 && rejected.consumed == 0 && rejected.produced == 0 &&
        std::all_of(untouched.begin(), untouched.end(), [](auto x) { return x == 1234; }), "truncated record publishes error without PCM writes");
    require(destroy(context, instance) == 0 && destroy(context, instance) != 0, "destroy instance once");
    return 0;
}
