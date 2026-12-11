#include "common/assert.h"

#include "common/subsystems.h"
#include "kytyGitVersion.h"
#include "trace/svtrace.h"
#include "trace/svtraceHle.h"

#include <cstdio>
#include <cstdlib>
#include <fmt/format.h>

#ifdef _WIN32
extern "C" __declspec(dllimport) void* __stdcall GetCurrentProcess();
extern "C" __declspec(dllimport) int __stdcall   TerminateProcess(void* process, unsigned int exit_code);
#endif

namespace Common {

[[noreturn]] static void DbgReport(const char* title, std::string_view text, const char* file,
                                   int line) {
	Log::WriteToConsoleAndLog(fmt::format("--- Build ---\n{}\n{}\n{} in {}:{}\n", KYTY_BUILD_LABEL,
	                                      title, text, file, line));
	Subsystems::EmergencyShutdownActive();
	std::fflush(nullptr);
#ifdef _WIN32
	// A fatal report can come from any thread, including a renderer thread of a loaded
	// provider. std::_Exit ends in ExitProcess, which kills every other thread and then runs
	// DLL detach and thread-local destructors on this one; a destructor that calls into the
	// graphics driver then waits forever for driver threads that no longer exist, and the
	// process can neither finish nor be terminated (it keeps its whole commit). Terminate
	// without running any destructor.
	// TerminateProcess skips atexit, so the trace writer is flushed here: the probe records
	// just before a fatal stop are the ones that matter.
	// hle channel: per-thread in-flight HLE imports and last calls (<dir>/hle-N.json, reason "fatal").
	SvTrace::Hle::DumpOnFatal();
	SvTrace::Flush();
	TerminateProcess(GetCurrentProcess(), 321);
#endif
	std::_Exit(321);
}

void DbgExitIfHandler(const char* expr, const char* file, int line) {
	DbgReport("--- Fatal Error ---", fmt::format("Error: condition ({}) is true", expr), file,
	          line);
}

void DbgNotImplementedHandler(const char* expr, const char* file, int line) {
	DbgReport("--- Fatal Error ---", fmt::format("Not implemented ({})", expr), file, line);
}

void DbgExitHandler(const char* file, int line, std::string_view text) {
	DbgReport("--- Error ---", text, file, line);
}

} // namespace Common
