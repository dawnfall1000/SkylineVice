#include "common/abi.h"
#include "graphics/presentation/videoOut.h"
#include "libs/errno.h"
#include "libs/libs.h"
#include "trace/svtraceAgc.h"
#include "loader/symbolDatabase.h"

namespace Libs {

namespace LibGen5 {

LIB_NAME("VideoOut", "VideoOut");

LIB_DEFINE(InitVideoOut_1) {
	PRINT_NAME_ENABLE(true);

	SVTRACE_LIB_FUNC("Up36PTk687E", VideoOut::VideoOutOpen);
	SVTRACE_LIB_FUNC("uquVH4-Du78", VideoOut::VideoOutClose);
	SVTRACE_LIB_FUNC("WkYtyOg30do", VideoOut::VideoOutSetFlipMaster);
	SVTRACE_LIB_FUNC("T0ynQY3mH-0", VideoOut::VideoOutClearFlipMaster);
	SVTRACE_LIB_FUNC("pA8xxaySl7A", VideoOut::VideoOutSetGlobalBlendSpace);
	SVTRACE_LIB_FUNC("MBlv8YWoyOk", VideoOut::VideoOutAddBufferAttributeOption);
	SVTRACE_LIB_FUNC("PjS5uASwcV8", VideoOut::VideoOutSetBufferAttribute2);
	SVTRACE_LIB_FUNC("rKBUtgRrtbk", VideoOut::VideoOutRegisterBuffers2);
	SVTRACE_LIB_FUNC("HuViW4HnrOw", VideoOut::VideoOutSubmitChangeBufferAttribute2);
	SVTRACE_LIB_FUNC("N5KDtkIjjJ4", VideoOut::VideoOutUnregisterBuffers);
	SVTRACE_LIB_FUNC("CBiu4mCE1DA", VideoOut::VideoOutSetFlipRate);
	SVTRACE_LIB_FUNC("HXzjK9yI30k", VideoOut::VideoOutAddFlipEvent);
	SVTRACE_LIB_FUNC("Xru92wHJRmg", VideoOut::VideoOutAddVblankEvent);
	SVTRACE_LIB_FUNC("keipklF0pMY", VideoOut::VideoOutAddPreVblankStartEvent);
	SVTRACE_LIB_FUNC("-Ozn0F1AFRg", VideoOut::VideoOutDeleteFlipEvent);
	SVTRACE_LIB_FUNC("oNOQn3knW6s", VideoOut::VideoOutDeleteVblankEvent);
	SVTRACE_LIB_FUNC("elWQ9vERF-Q", VideoOut::VideoOutDeletePreVblankStartEvent);
	SVTRACE_LIB_FUNC("U46NwOiJpys", VideoOut::VideoOutSubmitFlip);
	SVTRACE_LIB_FUNC("SbU3dwp80lQ", VideoOut::VideoOutGetFlipStatus);
	SVTRACE_LIB_FUNC("zgXifHT9ErY", VideoOut::VideoOutIsFlipPending);
	SVTRACE_LIB_FUNC("1FZBKy8HeNU", VideoOut::VideoOutGetVblankStatus);
	SVTRACE_LIB_FUNC("MTxxrOCeSig", VideoOut::VideoOutSetWindowModeMargins);
	SVTRACE_LIB_FUNC("kmSe30JTs+E", VideoOut::VideoOutAddOutputModeEvent);
	SVTRACE_LIB_FUNC("U2JJtSqNKZI", VideoOut::VideoOutGetEventId);
	SVTRACE_LIB_FUNC("rWUTcKdkUzQ", VideoOut::VideoOutGetEventData);
	SVTRACE_LIB_FUNC("Mt4QHHkxkOc", VideoOut::VideoOutGetEventCount);
	SVTRACE_LIB_FUNC("j6RaAUlaLv0", VideoOut::VideoOutWaitVblank);
	SVTRACE_LIB_FUNC("utPrVdxio-8", VideoOut::VideoOutGetOutputStatus);
	SVTRACE_LIB_FUNC("5tRaBjtdTzY", VideoOut::VideoOutVrrPegToFixedRate);
	SVTRACE_LIB_FUNC("T4ucGB8CsnM", VideoOut::VideoOutVrrUnpegFromFixedRate);
	SVTRACE_LIB_FUNC("+I4K03i3EL0", VideoOut::VideoOutInitializeOutputOptions);
	SVTRACE_LIB_FUNC("Nv8c-Kb+DUM", VideoOut::VideoOutIsOutputSupported);
	SVTRACE_LIB_FUNC("w0hLuNarQxY", VideoOut::VideoOutConfigureOutput);
	SVTRACE_LIB_FUNC("eb-gvTYQcoY", VideoOut::VideoOutLatencyControlWaitBeforeInput);
	SVTRACE_LIB_FUNC("MCJ8SkzsQxY", VideoOut::VideoOutLatencyMeasureSetStartPoint);
	SVTRACE_LIB_FUNC("DYhhWbJSeRg", VideoOut::VideoOutColorSettingsSetGamma);
	SVTRACE_LIB_FUNC("pv9CI5VC+R0", VideoOut::VideoOutAdjustColor);
	SVTRACE_LIB_FUNC("w7Ipp9Xl7hg", VideoOut::VideoOutAllowOutputResolutionWqhdDetection);
}

} // namespace LibGen5

} // namespace Libs
