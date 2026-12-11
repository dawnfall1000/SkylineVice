#include "loader/symbolDatabase.h"

#include <cstdio>
#include <cstdlib>

namespace Libs::LibAudioPropagation {
void InitAudio_1_AudioPropagation(Loader::SymbolDatabase *symbols);
}

int main() {
  Loader::SymbolDatabase symbols;
  Libs::LibAudioPropagation::InitAudio_1_AudioPropagation(&symbols);
  const auto* symbol = symbols.Find(
      {"wkseM3LWPuc", "AudioPropagation", "AudioPropagation", Loader::SymbolType::Func});
  if (symbol == nullptr) {
    std::fprintf(stderr, "AudioPropagationTests: source destroy export does not resolve\n");
    return EXIT_FAILURE;
  }
  const auto destroy =
      reinterpret_cast<int32_t (KYTY_SYSV_ABI *)(uint64_t)>(symbol->vaddr);
  if (destroy(1) != 0) {
    std::fprintf(stderr, "AudioPropagationTests: source destroy rejected a source handle\n");
    return EXIT_FAILURE;
  }
  std::puts("AudioPropagationTests: passed");
  return EXIT_SUCCESS;
}
