// Standalone fixtures and the launcher link common/assert.cpp but own no trace
// session. This archive satisfies only otherwise-unresolved sinks; a target
// that supplies real trace support (or its own sink) keeps that implementation.
// Never link it to kyty_emulator or kyty_emulator_core: production fatal paths
// must flush the real session before termination.
namespace SvTrace {
void Flush() {}
} // namespace SvTrace
