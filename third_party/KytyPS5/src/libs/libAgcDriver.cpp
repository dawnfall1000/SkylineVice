#include "common/abi.h"
#include "graphics/shader/shader.h" // ShaderRegister by value (svtrace thunks)
#include "libs/agc.h"
#include "libs/libs.h"
#include "trace/svtraceAgc.h"
#include "loader/symbolDatabase.h"

namespace Libs {

namespace Graphics::Agc {

LIB_NAME("Agc", "Agc");

LIB_DEFINE(InitAgcDriver_1) {
	SVTRACE_LIB_FUNC("23LRUSvYu1M", AgcInit);
	SVTRACE_LIB_FUNC("2JtWUUiYBXs", AgcGetRegisterDefaults2);
	SVTRACE_LIB_FUNC("wRbq6ZjNop4", AgcGetRegisterDefaults2Internal);
	SVTRACE_LIB_FUNC("f3dg2CSgRKY", AgcCreateShader);
	SVTRACE_LIB_FUNC("dolOmWH+huQ", AgcGetFusedShaderSize);
	SVTRACE_LIB_FUNC("fd5Bp5tGTgo", AgcFuseShaderHalves_0200);
	SVTRACE_LIB_FUNC("nApJjpKNBl4", AgcFuseShaderHalves);
	SVTRACE_LIB_FUNC("vcmNN+AAXnY", AgcSetCxRegIndirectPatchSetAddress);
	SVTRACE_LIB_FUNC("Qrj4c+61z4A", AgcSetShRegIndirectPatchSetAddress);
	SVTRACE_LIB_FUNC("6lNcCp+fxi4", AgcSetUcRegIndirectPatchSetAddress);
	SVTRACE_LIB_FUNC("whb1RL7K4Ss", AgcSetCxRegIndirectPatchSetNumRegisters);
	SVTRACE_LIB_FUNC("nCUgItdN2ms", AgcSetShRegIndirectPatchSetNumRegisters);
	SVTRACE_LIB_FUNC("fRG-JOH5+sI", AgcSetUcRegIndirectPatchSetNumRegisters);
	SVTRACE_LIB_FUNC("d-6uF9sZDIU", AgcSetCxRegIndirectPatchAddRegisters);
	SVTRACE_LIB_FUNC("z2duB-hHQSM", AgcSetShRegIndirectPatchAddRegisters);
	SVTRACE_LIB_FUNC("vRoArM9zaIk", AgcSetUcRegIndirectPatchAddRegisters);
	SVTRACE_LIB_FUNC("D9sr1xGUriE", AgcCreatePrimState);
	SVTRACE_LIB_FUNC("Y3ymLfZ1384", AgcUpdatePrimState);
	SVTRACE_LIB_FUNC("NKIzURsgV7I", AgcGetGsOversubscription);
	SVTRACE_LIB_FUNC("HV4j+E0MBHE", AgcCreateInterpolantMapping);
	SVTRACE_LIB_FUNC("V++UgBtQhn0", AgcGetDataPacketPayloadAddress);
	SVTRACE_LIB_FUNC("s+VGAMDQ0AQ", AgcGetDataPacketPayloadRange);
	SVTRACE_LIB_FUNC("fPSCdQxgpSw", AgcWriteDataPatchSetAddressOrOffset);
	SVTRACE_LIB_FUNC("2BS4EtAaF28", AgcJumpPatchSetTarget);
	SVTRACE_LIB_FUNC("h9z6+0hEydk", AgcSuspendPoint);
	SVTRACE_LIB_FUNC("qj7QZpgr9Uw", AgcDcbContextStateOp);
	SVTRACE_LIB_FUNC("H6vHS5cidSA", AgcDcbContextStateOpGetSize);
	SVTRACE_LIB_FUNC("BfBDZGbti7A", AgcGetIsTrinityMode);
	SVTRACE_LIB_FUNC("dbOlWdppb4o", AgcCreateInterpolantMapping2);

	SVTRACE_LIB_FUNC("LtTouSCZjHM", AgcCbNop);
	SVTRACE_LIB_FUNC("t7PlZ9nt5Lc", AgcCbNopGetSize);
	SVTRACE_LIB_FUNC("k3GhuSNmBLU", AgcCbDispatch);
	SVTRACE_LIB_FUNC("Abendgtz+3o", AgcCbDispatchGetSize);
	SVTRACE_LIB_FUNC("w1KFAHVqpaU", AgcCbBranch);
	SVTRACE_LIB_FUNC("uZW-mqsxkrM", AgcCbBranchGetSize);
	SVTRACE_LIB_FUNC("7Wa3aeJgeVU", AgcBranchPatchSetThenTarget);
	SVTRACE_LIB_FUNC("n2fD4A+pb+g", AgcCbSetShRegisterRangeDirect);
	SVTRACE_LIB_FUNC("bxGoVxpdSPQ", AgcCbSetShRegisterRangeDirectGetSize);
	SVTRACE_LIB_FUNC("UZbQjYAwwXM", AgcCbSetShRegistersDirect);
	SVTRACE_LIB_FUNC("yUBESvCCJ4I", AgcCbSetShRegistersDirectGetSize);
	SVTRACE_LIB_FUNC("03RZmELWWzw", AgcCbSetUcRegistersDirect);
	SVTRACE_LIB_FUNC("wr23dPKyWc0", AgcCbReleaseMem);
	SVTRACE_LIB_FUNC("hL7C0IRpWZI", AgcCbQueueEndOfPipeActionGetSize);
	SVTRACE_LIB_FUNC("T6xuVw0KUJo", AgcDebugRaiseException);
	SVTRACE_LIB_FUNC("JrtiDtKeS38", AgcAcbResetQueue);
	SVTRACE_LIB_FUNC("da1Sm8-QDoU", AgcAcbAtomicMemGetSize);
	SVTRACE_LIB_FUNC("hcIxS8pmXF4", AgcAcbAtomicGdsGetSize);
	SVTRACE_LIB_FUNC("cFazmnXpJOE", AgcAcbEventWrite);
	SVTRACE_LIB_FUNC("Y-5vneiBtzk", AgcAcbEventWriteGetSize);
	SVTRACE_LIB_FUNC("KT-hTp-Ch14", AgcAcbAcquireMem);
	SVTRACE_LIB_FUNC("ewobAQeMo5k", AgcAcbAcquireMemGetSize);
	SVTRACE_LIB_FUNC("qyM2bxYFPAk", AgcAcbCondExec);
	SVTRACE_LIB_FUNC("ozKzBP4aki4", AgcAcbCondExecGetSize);
	SVTRACE_LIB_FUNC("e1DFTg+Sd8U", AgcAcbJump);
	SVTRACE_LIB_FUNC("b-oySn+G2tE", AgcAcbJumpGetSize);
	SVTRACE_LIB_FUNC("DwICrVxerkY", AgcAcbRewind);
	SVTRACE_LIB_FUNC("0ZOG0jc9nRg", AgcAcbRewindGetSize);
	SVTRACE_LIB_FUNC("htn36gPnBk4", AgcAcbWaitRegMem);
	SVTRACE_LIB_FUNC("q4VuU-QsLOE", AgcAcbMemSemaphore);
	SVTRACE_LIB_FUNC("szG7hz2yEhA", AgcAcbPrimeUtcl2);
	SVTRACE_LIB_FUNC("eCjKaqeeQ5s", AgcAcbPrimeUtcl2GetSize);
	SVTRACE_LIB_FUNC("idlaArvdXEs", AgcAcbWaitOnAddressGetSize);
	SVTRACE_LIB_FUNC("-RnpfpxIhec", AgcAcbDmaData);
	SVTRACE_LIB_FUNC("M0ttm8h7SKA", AgcAcbDmaDataGetSize);
	SVTRACE_LIB_FUNC("qzMN2XKGA4k", AgcAcbCopyData);
	SVTRACE_LIB_FUNC("CbQh3DKMSno", AgcAcbCopyDataGetSize);
	SVTRACE_LIB_FUNC("j3EtxFkSIhQ", AgcAcbDispatchIndirect);
	SVTRACE_LIB_FUNC("PxKWV2fVAps", AgcAcbDispatchIndirectGetSize);
	SVTRACE_LIB_FUNC("eZ4+17OQz4Q", AgcAcbWriteData);
	SVTRACE_LIB_FUNC("xAeBOa0A3kk", AgcAcbSetMarker);
	SVTRACE_LIB_FUNC("cpCILPya5Zk", AgcAcbPushMarker);
	SVTRACE_LIB_FUNC("6mFxkVqdmbQ", AgcAcbPopMarker);
	SVTRACE_LIB_FUNC("TRO721eVt4g", AgcDcbResetQueue);
	SVTRACE_LIB_FUNC("MWiElSNE8j8", AgcDcbWaitUntilSafeForRendering);
	SVTRACE_LIB_FUNC("LFSPFmGc9Hg", AgcDcbSetWorkloadsActive);
	SVTRACE_LIB_FUNC("hEK26Wdny6s", AgcDcbSetWorkloadComplete);
	SVTRACE_LIB_FUNC("rVOmPz2RBlg", AgcAcbSetWorkloadsActive);
	SVTRACE_LIB_FUNC("opR1JeJZCBU", AgcAcbSetWorkloadComplete);
	SVTRACE_LIB_FUNC("QhCbS4X9Rl8", AgcDcbSetMarker);
	SVTRACE_LIB_FUNC("pFLArOT53+w", AgcDcbSetShRegisterDirect);
	SVTRACE_LIB_FUNC("QhPDD513V0w", AgcDcbSetShRegisterDirectGetSize);
	SVTRACE_LIB_FUNC("LHFXRrlTPD8", AgcDcbSetCxRegisterDirect);
	SVTRACE_LIB_FUNC("1DeUNpRIDDA", AgcDcbSetCxRegisterDirectGetSize);
	SVTRACE_LIB_FUNC("w4-d0n60hdo", AgcDcbSetUcRegisterDirect);
	SVTRACE_LIB_FUNC("aP1Ki9G3++4", AgcDcbSetUcRegisterDirectGetSize);
	SVTRACE_LIB_FUNC("ZvwO9euwYzc", AgcDcbSetCxRegistersIndirect);
	SVTRACE_LIB_FUNC("GBCh3zCihoU", AgcDcbSetCxRegistersIndirectGetSize);
	SVTRACE_LIB_FUNC("-HOOCn0JY48", AgcDcbSetShRegistersIndirect);
	SVTRACE_LIB_FUNC("nNlUtdDDvZ0", AgcDcbSetShRegistersIndirectGetSize);
	SVTRACE_LIB_FUNC("hvUfkUIQcOE", AgcDcbSetUcRegistersIndirect);
	SVTRACE_LIB_FUNC("GIIW2J37e70", AgcDcbSetIndexSize);
	SVTRACE_LIB_FUNC("ca4KPvp0qLQ", AgcDcbSetIndexSizeGetSize);
	SVTRACE_LIB_FUNC("l4fM9K-Lyks", AgcDcbSetIndexBuffer);
	SVTRACE_LIB_FUNC("j4emHHndCPY", AgcDcbSetIndexBufferGetSize);
	SVTRACE_LIB_FUNC("8N2tmT3jmC8", AgcDcbSetIndexCount);
	SVTRACE_LIB_FUNC("mljzuGDZRQ4", AgcDcbSetIndexCountGetSize);
	SVTRACE_LIB_FUNC("tSBxhAPyytQ", AgcDcbSetNumInstances);
	SVTRACE_LIB_FUNC("6DFuRKT4C9w", AgcDcbSetNumInstancesGetSize);
	SVTRACE_LIB_FUNC("q88lQ+GP5Yk", AgcDcbDrawIndex);
	SVTRACE_LIB_FUNC("6ee9Hd3EWXQ", AgcDcbDrawIndexGetSize);
	SVTRACE_LIB_FUNC("Ikfdt-rIqCE", AgcJumpPatchSetTarget_0300);
	SVTRACE_LIB_FUNC("Rlx+bykm0r0", AgcDcbDrawIndexMultiInstanced);
	SVTRACE_LIB_FUNC("mR9j7+SfM34", AgcDcbDrawIndexMultiInstancedGetSize);
	SVTRACE_LIB_FUNC("Yw0jKSqop+E", AgcDcbDrawIndexAuto);
	SVTRACE_LIB_FUNC("WrdP9Zxx3lQ", AgcDcbDrawIndexAutoGetSize);
	SVTRACE_LIB_FUNC("B+aG9DUnTKA", AgcDcbDrawIndexOffset);
	SVTRACE_LIB_FUNC("qMlfB1ZhMDc", AgcDcbDrawIndexOffsetGetSize);
	SVTRACE_LIB_FUNC("RmaJwLtc8rY", AgcDcbSetBaseIndirectArgs);
	SVTRACE_LIB_FUNC("1q1titRBL6o", AgcDcbDrawIndirect);
	SVTRACE_LIB_FUNC("cxPZ4Wgvdj8", AgcDcbDrawIndirectGetSize);
	SVTRACE_LIB_FUNC("kUlvghKs-mA", AgcDcbDrawIndirectMulti);
	SVTRACE_LIB_FUNC("pYoKs3lPy88", AgcDcbDrawIndirectMultiGetSize);
	SVTRACE_LIB_FUNC("t1vNu082-jM", AgcDcbDrawIndexIndirect);
	SVTRACE_LIB_FUNC("mStuvI0zOtc", AgcDcbDrawIndexIndirectGetSize);
	SVTRACE_LIB_FUNC("ypVBz4uPKcQ", AgcDcbDrawIndexIndirectMulti);
	SVTRACE_LIB_FUNC("r98I08t+LOg", AgcDcbDrawIndexIndirectMultiGetSize);
	SVTRACE_LIB_FUNC("CtB+A9-VxO0", AgcDcbDispatchIndirect);
	SVTRACE_LIB_FUNC("w8HVkEeXPv8", AgcDcbDispatchIndirectGetSize);
	SVTRACE_LIB_FUNC("aJf+j5yntiU", AgcDcbEventWrite);
	SVTRACE_LIB_FUNC("C4l9fB17t8w", AgcDcbEventWriteGetSize);
	SVTRACE_LIB_FUNC("57labkp+rSQ", AgcDcbAcquireMem);
	SVTRACE_LIB_FUNC("-vnlTPPXPrw", AgcDcbAcquireMemGetSize);
	SVTRACE_LIB_FUNC("W0WEyog0f74", AgcAcquireMemSetEngine);
	SVTRACE_LIB_FUNC("oz6zQq1JwCE", AgcDcbAtomicMemGetSize);
	SVTRACE_LIB_FUNC("1tB0xkLNjcw", AgcDcbAtomicGdsGetSize);
	SVTRACE_LIB_FUNC("1rZSWUv1IRc", AgcDcbCopyData);
	SVTRACE_LIB_FUNC("b5u0Jzm8TF8", AgcDcbCopyDataGetSize);
	SVTRACE_LIB_FUNC("WmAc2MEj6Io", AgcDcbDmaData);
	SVTRACE_LIB_FUNC("xSAR0LTcRKM", AgcDcbJump);
	SVTRACE_LIB_FUNC("VEGu4dixjUg", AgcDcbJumpGetSize);
	SVTRACE_LIB_FUNC("QIXCsbipds0", AgcDcbRewindGetSize);
	SVTRACE_LIB_FUNC("zfcxg-ewMK8", AgcDcbRewind);
	SVTRACE_LIB_FUNC("BIPexNBSGog", AgcDcbCondExec);
	SVTRACE_LIB_FUNC("ou16V5hh5sg", AgcDcbCondExecGetSize);
	SVTRACE_LIB_FUNC("bbFueFP+J4k", AgcDcbSetPredication);
	SVTRACE_LIB_FUNC("-KRzWekV120", AgcDcbSetIndexSize_0600);
	SVTRACE_LIB_FUNC("IxYiarKlXxM", AgcDmaDataPatchSetDstAddressOrOffset);
	SVTRACE_LIB_FUNC("cdDRpqcFGbU", AgcDmaDataPatchSetSrcAddressOrOffsetOrImmediate);
	SVTRACE_LIB_FUNC("Lkf86B98qPc", AgcGetPacketSize);
	SVTRACE_LIB_FUNC("w6Dj1VJt5qY", AgcSetPacketPredication);
	SVTRACE_LIB_FUNC("n8vgpaQg6dA", AgcSetRangePredication);
	SVTRACE_LIB_FUNC("K2mciNVxUCE", AgcSetNop);
	SVTRACE_LIB_FUNC("i1jyy49AjXU", AgcDcbWriteData);
	SVTRACE_LIB_FUNC("p9tI+yTvx68", AgcDcbWriteDataGetSize);
	SVTRACE_LIB_FUNC("vuSXe69VILM", AgcDcbGetLodStats);
	SVTRACE_LIB_FUNC("rUuVjyR+Rd4", AgcDcbGetLodStatsGetSize);
	SVTRACE_LIB_FUNC("VmW0Tdpy420", AgcDcbWaitRegMem);
	SVTRACE_LIB_FUNC("G0jrLdvEqDw", AgcDcbMemSemaphore);
	SVTRACE_LIB_FUNC("43WJ08sSugE", AgcDcbWaitOnAddressGetSize);
	SVTRACE_LIB_FUNC("+kSrjIVxKFE", AgcDcbPushMarker);
	SVTRACE_LIB_FUNC("H7uZqCoNuWk", AgcDcbPopMarker);
	SVTRACE_LIB_FUNC("u2T2DiA5hRI", AgcDcbStallCommandBufferParser);
	SVTRACE_LIB_FUNC("+u6dKSLWM2o", AgcDcbStallCommandBufferParserGetSize);
	SVTRACE_LIB_FUNC("jt3pl7EN17o", AgcDcbPrimeUtcl2);
	SVTRACE_LIB_FUNC("KjPeVduz6jU", AgcDcbPrimeUtcl2GetSize);
	SVTRACE_LIB_FUNC("3KDcnM3lrcU", AgcWaitRegMemPatchAddress);
	SVTRACE_LIB_FUNC("7nOoijNPvEU", AgcWaitRegMemPatchReference);
	SVTRACE_LIB_FUNC("n485EBnIWmk", AgcWaitRegMemPatchCompareFunction);
	SVTRACE_LIB_FUNC("0fWWK5uG9rQ", AgcQueueEndOfPipeActionPatchAddress);
	SVTRACE_LIB_FUNC("MlEw1feXcjg", AgcQueueEndOfPipeActionPatchData);
	SVTRACE_LIB_FUNC("ORWsxIbk4TE", AgcCondExecPatchSetEnd);
	SVTRACE_LIB_FUNC("YWTKOju587o", AgcCondExecPatchSetCommandAddress);
	SVTRACE_LIB_FUNC("k-JpyR2dYAM", AgcCondExecPatchSetEnd); // sceAgcAsyncCondExecPatchSetEnd
	SVTRACE_LIB_FUNC("3ZWa3AoyWZQ", AgcCondExecPatchSetCommandAddress); // sceAgcAsyncCondExecPatchSetCommandAddress
	SVTRACE_LIB_FUNC("ziVA3whp3p4", AgcRewindPatchSetRewindState);
	SVTRACE_LIB_FUNC("eWaWyFegzgQ", AgcRewindPatchSetRewindState); // sceAgcAsyncRewindPatchSetRewindState
	SVTRACE_LIB_FUNC("YUeqkyT7mEQ", AgcDcbSetFlip);
	SVTRACE_LIB_FUNC("ebixW91gpPw", AgcAcbSetFlip);
}

} // namespace Graphics::Agc

namespace Graphics::AgcDriver {

LIB_NAME("AgcDriver", "AgcDriver");

LIB_DEFINE(InitAgcDriver_1) {
	SVTRACE_LIB_FUNC("UglJIZjGssM", AgcDriverSubmitDcb);
	SVTRACE_LIB_FUNC("AhGvpITrf4M", AgcDriverAgrSubmit); // sceAgcDriverAgrSubmitDcb
	SVTRACE_LIB_FUNC("6UzEidRZwkg", AgcDriverSubmitMultiDcbs);
	SVTRACE_LIB_FUNC("+T8Xo6LtFJI", AgcDriverAgrSubmit); // sceAgcDriverAgrSubmitMultiDcbs
	SVTRACE_LIB_FUNC("b4fpgH5ZXxQ", AgcDriverSubmitCommandBuffer);
	SVTRACE_LIB_FUNC("Fj7r9EHzF38", AgcDriverSubmitMultiCommandBuffers);
	SVTRACE_LIB_FUNC("gSRnr79F8tQ", AgcDriverSubmitAcb);
	SVTRACE_LIB_FUNC("HF3YllT3mXU", AgcDriverSubmitMultiAcbs);
	SVTRACE_LIB_FUNC("w2rJhmD+dsE", AgcDriverAddEqEvent);
	SVTRACE_LIB_FUNC("DL2RXaXOy88", AgcDriverDeleteEqEvent);
	SVTRACE_LIB_FUNC("5CdQTZIQPxM", AgcDriverGetEqEventType);
	SVTRACE_LIB_FUNC("Zw7uUVPulbw", AgcDriverGetEqContextId);
	SVTRACE_LIB_FUNC("XlNp7jzGiPo", AgcDriverSetTFRing);
	SVTRACE_LIB_FUNC("MM4IZSEYytQ", AgcDriverSetHsOffchipParam);
	SVTRACE_LIB_FUNC("Ddwk4gLT5j0", AgcDriverIsCaptureInProgress);
	SVTRACE_LIB_FUNC("U9ueyEhSkF4", AgcDriverRegisterDefaultOwner);
	SVTRACE_LIB_FUNC("F0ZXt5q0ZTA", Agc::AgcDriverGetDefaultOwner);
	SVTRACE_LIB_FUNC("F0Y42t-3e18", Agc::AgcDriverInitResourceRegistration);
	SVTRACE_LIB_FUNC("AOLcoIkQDgM", Agc::AgcDriverQueryResourceRegistrationUserMemoryRequirements);
	SVTRACE_LIB_FUNC("uJziRsODk1c", Agc::AgcDriverGetResourceRegistrationMaxNameLength);
	SVTRACE_LIB_FUNC("X-Nm5KLREeg", Agc::AgcDriverRegisterOwner);
	SVTRACE_LIB_FUNC("W5z4eZrjEas", Agc::AgcDriverRegisterResource);
	SVTRACE_LIB_FUNC("ZLJk9r2+2Aw", Agc::AgcDriverUnregisterOwnerAndResources);
	SVTRACE_LIB_FUNC("pWLG7WOpVcw", Agc::AgcDriverUnregisterResource);
	SVTRACE_LIB_FUNC("3AyTaWcF-H8", Agc::AgcDriverRegisterWorkloadStream);
}

} // namespace Graphics::AgcDriver

LIB_DEFINE(InitAgcDriver_1) {
	Graphics::Agc::InitAgcDriver_1(s);
	Graphics::AgcDriver::InitAgcDriver_1(s);
}

} // namespace Libs
