#include "common/abi.h"
#include "libs/errno.h"
#include "libs/libs.h"
#include "loader/symbolDatabase.h"

namespace Libs {

LIB_NAME("TextToSpeech2", "TextToSpeech2");

namespace TextToSpeech2 {

// SCE_KERNEL_ERROR_EOPNOTSUPP: no TTS engine on this host. This is the contract of the
// AnyPS5 libSceTextToSpeech2 provider; titles treat it as "TTS unavailable" and continue.
constexpr int TEXT_TO_SPEECH2_ERROR_NOT_SUPPORTED = static_cast<int>(0x8002002Du);

static int KYTY_SYSV_ABI TextToSpeech2Initialize(const void* /*param*/) {
	PRINT_NAME();

	return TEXT_TO_SPEECH2_ERROR_NOT_SUPPORTED;
}

static int KYTY_SYSV_ABI TextToSpeech2Terminate() {
	PRINT_NAME();

	return TEXT_TO_SPEECH2_ERROR_NOT_SUPPORTED;
}

static int KYTY_SYSV_ABI TextToSpeech2Open(const void* /*param*/) {
	PRINT_NAME();

	return TEXT_TO_SPEECH2_ERROR_NOT_SUPPORTED;
}

static int KYTY_SYSV_ABI TextToSpeech2Close() {
	PRINT_NAME();

	return TEXT_TO_SPEECH2_ERROR_NOT_SUPPORTED;
}

static int KYTY_SYSV_ABI TextToSpeech2Speak(const void* /*param*/) {
	PRINT_NAME();

	return TEXT_TO_SPEECH2_ERROR_NOT_SUPPORTED;
}

static int KYTY_SYSV_ABI TextToSpeech2GetSpeechStatus(int32_t* /*status*/) {
	PRINT_NAME();

	return TEXT_TO_SPEECH2_ERROR_NOT_SUPPORTED;
}

static int KYTY_SYSV_ABI TextToSpeech2Cancel() {
	PRINT_NAME();

	return TEXT_TO_SPEECH2_ERROR_NOT_SUPPORTED;
}

} // namespace TextToSpeech2

LIB_DEFINE(InitTextToSpeech2_1) {
	LIB_FUNC("UOjiprYwVNw", TextToSpeech2::TextToSpeech2Initialize);
	LIB_FUNC("SoWHuVW0gpU", TextToSpeech2::TextToSpeech2Terminate);
	LIB_FUNC("X0HZNbSiqyg", TextToSpeech2::TextToSpeech2Open);
	LIB_FUNC("t4e879M-cSw", TextToSpeech2::TextToSpeech2Close);
	LIB_FUNC("8ntsRd07EQA", TextToSpeech2::TextToSpeech2Speak);
	LIB_FUNC("08JSg9p6bgQ", TextToSpeech2::TextToSpeech2GetSpeechStatus);
	LIB_FUNC("2jiIxUmcsGo", TextToSpeech2::TextToSpeech2Cancel);
}

} // namespace Libs
