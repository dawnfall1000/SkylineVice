#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>
#include <intrin.h>

__attribute__((noinline)) static void traps(void) {
    __asm__ volatile("ud2" ::: "memory");
    // One byte addresses and variable-length memory operands are independent of ASLR.
    __asm__ volatile("xor %%r10d, %%r10d; movl $0x9251, 0x10(%%r10)" ::: "r10", "memory");
    unsigned result;
    __asm__ volatile("xor %%r10d, %%r10d; movl $0xbeef, %%eax; movl 0x18(%%r10), %%eax"
                     : "=a"(result) :: "r10", "memory");
    if (result != 0) ExitProcess(10);
    __asm__ volatile("movl $0xbeef, %%eax; int $0x29" : "=a"(result) :: "memory");
    if (result != 0) ExitProcess(11);
    __asm__ volatile("movl $0xbeef, %%eax; int $0x41" : "=a"(result) :: "memory");
    if (result != 0) ExitProcess(12);
}

__attribute__((noinline)) static void invoke_traps(void) { traps(); }

static DWORD WINAPI worker(LPVOID context) {
    (void)context;
    invoke_traps();
    return 0;
}

static const char guard_message[] = "SURVEY fixture guard message";

__attribute__((noinline)) static void guard(void) {
    // Put the diagnostic pointer in a live (not red-zone) stack slot at UD2.
    const char *volatile message = guard_message;
    __asm__ volatile("ud2" :: "m"(message) : "memory");
}

__attribute__((noinline)) static void high_read(void *page) {
    unsigned result;
    __asm__ volatile("movl $0xbeef, %%eax; movl (%1), %%eax"
                     : "=&a"(result) : "r"(page) : "memory");
    if (result != 0) ExitProcess(15);
}

// Expose only the two title-global stand-ins by RVA. Everything behind them
// is read through the real current CDB thread's TEB and Windows TLS vector.
__declspec(dllexport) unsigned fixture_tls_index;
__declspec(dllexport) void *fixture_scheduler;
extern unsigned long _tls_index;

__declspec(dllexport) __attribute__((noinline)) void fixture_frame_input(unsigned mode, unsigned tick) {
    __asm__ volatile("pause" :: "r"(mode), "r"(tick) : "memory");
}

static DWORD WINAPI survey_spinner(LPVOID unused) {
    (void)unused;
    for (;;) YieldProcessor();
}

static void exercise_claim(int stall) {
    static unsigned char tls[0xf00], owner[0xb4], row[0xf8];
    static void *row_ptr = row;
    void *owner_ptr = owner, *job = tls, *table = &row_ptr;
    unsigned hash = 0x1234abcd, count = 1;
    row[0xe0] = 3; // Uncounted phase; state is deliberately zero.
    memcpy(tls + 0xef0, &row_ptr, sizeof(row_ptr));
    memcpy(row + 0x80, &owner_ptr, sizeof(owner_ptr));
    memcpy(row + 0xd0, &job, sizeof(job));
    memcpy(row + 0xdc, &hash, sizeof(hash));
    memcpy(owner + 0x40, &table, sizeof(table));
    fixture_scheduler = owner;
    fixture_tls_index = _tls_index;
    void **vector = (void **)__readgsqword(0x58);
    if (!vector || !vector[fixture_tls_index]) ExitProcess(20);
    void *saved = vector[fixture_tls_index];
    vector[fixture_tls_index] = tls;
    if (stall) {
        memcpy(owner + 0x3c, &count, sizeof(count));
        memcpy(owner + 0xb0, &count, sizeof(count));
        row[0xe0] = 1;
        row[0xf0] = 2;
        if (stall == 3) {
            for (unsigned tick = 0;; ++tick) {
                // Progress for ~4 s then repeated lines with a stable count.
                fixture_frame_input(tick < 16 ? 0x20 - tick : 0x11, tick);
                Sleep(250);
            }
        }
        if (stall == 2) {
            for (unsigned i = 0; i < 84; ++i) {
                // No fixture frames below the native thread entry.
                HANDLE thread = CreateThread(NULL, 0, (LPTHREAD_START_ROUTINE)Sleep,
                                             (LPVOID)(ULONG_PTR)INFINITE, 0, NULL);
                if (!thread) ExitProcess(21);
                CloseHandle(thread);
            }
            HANDLE spinner = CreateThread(NULL, 0, survey_spinner, NULL, 0, NULL);
            HANDLE event = CreateEventW(NULL, TRUE, FALSE, NULL);
            if (!spinner || !event) ExitProcess(22);
            fixture_frame_input(4, 0);
            fprintf(stderr, "FIXTURE_WAIT tid=0x%lx handle=0x%llx\n", GetCurrentThreadId(),
                    (unsigned long long)(ULONG_PTR)event);
            fflush(stderr);
            WaitForSingleObject(event, INFINITE);
            ExitProcess(23);
        }
        fixture_frame_input(4, 0);
        for (;;) Sleep(250);
    }
    guard(); // Claim must survive absence from counted table.
    memcpy(owner + 0x3c, &count, sizeof(count));
    guard(); // Same site: confirm the per-event claim picks up table index.
    vector[fixture_tls_index] = saved;
}

int main(int argc, char **argv) {
    if (argc > 1 && argv[1][0] == 's') {
        const char *mode = getenv("SKYLINE_SURVEY_FIXTURE_STALL");
        exercise_claim(!mode ? 1 : atoi(mode));
    } else if (argc > 1 && (argv[1][0] == 'h' || argv[1][0] == 'm' ||
                           argv[1][0] == 'l' || argv[1][0] == 'x')) {
        void *page = VirtualAlloc(NULL, 4096, MEM_RESERVE | MEM_COMMIT, PAGE_NOACCESS);
        if (!page) return 17;
        if (argv[1][0] == 'x') {
            ((void (*)(void))page)();
            return 18;
        }
        if (argv[1][0] == 'm') guard();
        if (argv[1][0] == 'l') {
            for (int i = 0; i < 6; ++i) high_read(page); // one distinct site
            guard();                                  // reset the consecutive run
            __asm__ volatile("movl (%0), %%eax; movl (%0), %%eax; movl (%0), %%eax;"
                             "movl (%0), %%eax; movl (%0), %%eax" :: "r"(page) : "eax", "memory");
            return 19;
        }
        high_read(page);
        if (argv[1][0] == 'h')
            __asm__ volatile("movl $0x9251, (%0)" :: "r"(page) : "memory");
        VirtualFree(page, 0, MEM_RELEASE);
    } else if (argc > 1 && argv[1][0] == 't') {
        exercise_claim(0);
    } else if (argc > 1 && argv[1][0] == 'b') {
        __asm__ volatile("int3" ::: "memory");
        ExitProcess(16);
    } else if (argc > 1 && argv[1][0] == 'c') {
        for (int i = 0; i < 305; ++i) __asm__ volatile("ud2" ::: "memory");
        ExitProcess(13);
    } else {
        invoke_traps();
        invoke_traps();
        HANDLE thread = CreateThread(NULL, 0, worker, NULL, 0, NULL);
        if (!thread || WaitForSingleObject(thread, INFINITE) != WAIT_OBJECT_0) return 14;
        CloseHandle(thread);
    }
    OutputDebugStringA("SURVEY_FIXTURE_OK");
    puts("SURVEY_FIXTURE_OK");
    return 0;
}
