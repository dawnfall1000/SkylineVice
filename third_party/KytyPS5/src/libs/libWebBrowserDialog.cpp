#include "common/abi.h"
#include "common/logging/log.h"
#include "libs/libs.h"
#include "loader/symbolDatabase.h"

#include <cinttypes>
#include <atomic>
#include <cstdint>
#include <mutex>

namespace Libs {

LIB_NAME("WebBrowserDialog", "WebBrowserDialog");

namespace WebBrowserDialog {

// CommonDialog status / result / error values (same numbering as ImeDialog, NpCommerceDialog etc.).
constexpr int WEB_BROWSER_DIALOG_STATUS_NONE        = 0;
constexpr int WEB_BROWSER_DIALOG_STATUS_INITIALIZED = 1;
constexpr int WEB_BROWSER_DIALOG_STATUS_RUNNING     = 2;
constexpr int WEB_BROWSER_DIALOG_STATUS_FINISHED    = 3;

constexpr int32_t WEB_BROWSER_DIALOG_RESULT_USER_CANCELED = 1;

constexpr int WEB_BROWSER_DIALOG_ERROR_NOT_INITIALIZED     = static_cast<int>(0x80B80003u);
constexpr int WEB_BROWSER_DIALOG_ERROR_ALREADY_INITIALIZED = static_cast<int>(0x80B80004u);
constexpr int WEB_BROWSER_DIALOG_ERROR_NOT_FINISHED        = static_cast<int>(0x80B80005u);
constexpr int WEB_BROWSER_DIALOG_ERROR_INVALID_STATE       = static_cast<int>(0x80B80006u);
constexpr int WEB_BROWSER_DIALOG_ERROR_RESULT_NONE         = static_cast<int>(0x80B80007u);
constexpr int WEB_BROWSER_DIALOG_ERROR_NOT_RUNNING         = static_cast<int>(0x80B8000Bu);
constexpr int WEB_BROWSER_DIALOG_ERROR_ARG_NULL            = static_cast<int>(0x80B8000Du);

// Offline / no browser: the dialog finishes immediately as "cancelled by user".
static std::mutex g_mutex;
static int        g_status = WEB_BROWSER_DIALOG_STATUS_NONE;

static int KYTY_SYSV_ABI WebBrowserDialogInitialize() {
	PRINT_NAME();

	std::scoped_lock lock(g_mutex);
	if (g_status != WEB_BROWSER_DIALOG_STATUS_NONE) {
		return WEB_BROWSER_DIALOG_ERROR_ALREADY_INITIALIZED;
	}
	g_status = WEB_BROWSER_DIALOG_STATUS_INITIALIZED;
	return 0;
}

static int KYTY_SYSV_ABI WebBrowserDialogTerminate() {
	PRINT_NAME();

	std::scoped_lock lock(g_mutex);
	if (g_status == WEB_BROWSER_DIALOG_STATUS_NONE) {
		return WEB_BROWSER_DIALOG_ERROR_NOT_INITIALIZED;
	}
	if (g_status == WEB_BROWSER_DIALOG_STATUS_RUNNING) {
		return WEB_BROWSER_DIALOG_ERROR_RESULT_NONE;
	}
	g_status = WEB_BROWSER_DIALOG_STATUS_NONE;
	return 0;
}

static int KYTY_SYSV_ABI WebBrowserDialogOpen(const void* param) {
	PRINT_NAME();

	LOGF("\t param = 0x%016" PRIx64 "\n", reinterpret_cast<uint64_t>(param));

	std::scoped_lock lock(g_mutex);
	if (g_status == WEB_BROWSER_DIALOG_STATUS_NONE) {
		return WEB_BROWSER_DIALOG_ERROR_NOT_INITIALIZED;
	}
	if (g_status == WEB_BROWSER_DIALOG_STATUS_RUNNING) {
		return WEB_BROWSER_DIALOG_ERROR_INVALID_STATE;
	}
	if (param == nullptr) {
		return WEB_BROWSER_DIALOG_ERROR_ARG_NULL;
	}
	g_status = WEB_BROWSER_DIALOG_STATUS_FINISHED;
	return 0;
}

static int KYTY_SYSV_ABI WebBrowserDialogClose() {
	PRINT_NAME();

	std::scoped_lock lock(g_mutex);
	if (g_status == WEB_BROWSER_DIALOG_STATUS_NONE) {
		return WEB_BROWSER_DIALOG_ERROR_NOT_INITIALIZED;
	}
	if (g_status != WEB_BROWSER_DIALOG_STATUS_RUNNING) {
		return WEB_BROWSER_DIALOG_ERROR_NOT_RUNNING;
	}
	g_status = WEB_BROWSER_DIALOG_STATUS_FINISHED;
	return 0;
}

// Result struct begins with the int32 dialog result (checked against the AnyPS5 provider).
static int KYTY_SYSV_ABI WebBrowserDialogGetResult(int32_t* result) {
	PRINT_NAME();

	if (result == nullptr) {
		return WEB_BROWSER_DIALOG_ERROR_ARG_NULL;
	}
	std::scoped_lock lock(g_mutex);
	if (g_status == WEB_BROWSER_DIALOG_STATUS_NONE) {
		return WEB_BROWSER_DIALOG_ERROR_NOT_INITIALIZED;
	}
	if (g_status != WEB_BROWSER_DIALOG_STATUS_FINISHED) {
		return WEB_BROWSER_DIALOG_ERROR_NOT_FINISHED;
	}
	*result = WEB_BROWSER_DIALOG_RESULT_USER_CANCELED;
	return 0;
}

static int KYTY_SYSV_ABI WebBrowserDialogGetStatus() {
	PRINT_NAME();

	std::scoped_lock lock(g_mutex);
	return g_status;
}

} // namespace WebBrowserDialog

LIB_DEFINE(InitWebBrowserDialog_1) {
	LIB_FUNC("jqb7HntFQFc", WebBrowserDialog::WebBrowserDialogInitialize);
	LIB_FUNC("ocHtyBwHfys", WebBrowserDialog::WebBrowserDialogTerminate);
	LIB_FUNC("FraP7debcdg", WebBrowserDialog::WebBrowserDialogOpen);
	LIB_FUNC("PSK+Eik919Q", WebBrowserDialog::WebBrowserDialogClose);
	LIB_FUNC("vCaW0fgVQmc", WebBrowserDialog::WebBrowserDialogGetResult);
	LIB_FUNC("CFTG6a8TjOU", WebBrowserDialog::WebBrowserDialogGetStatus);
	LIB_FUNC("h1dR-t5ISgg", WebBrowserDialog::WebBrowserDialogGetStatus); // UpdateStatus
}

} // namespace Libs
