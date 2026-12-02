/* svcov: DynamoRIO client for one-boot execution coverage.
 *   -app <exe>    only activate in a process whose exe name matches (default: any)
 *   -out <file>   streaming text log (flushed per record; survives TerminateProcess)
 *   -sites <file> optional: hex main-module RVAs (one per line) of indirect sites to
 *                 instrument; default is every indirect call/jmp in the main module
 *   -rets         also record returns (off by default)
 * Records: M base size name | X code rip_abs rip_rva fault_addr access rsp in_main (exception delivered to app) | B rva size (translated block, i.e. entered) | I site_rva target_abs
 * Block coverage costs nothing at run time (recorded when DR builds the block).
 * Indirect sites cost one clean call each execution; use -sites to keep that small. */
#include "dr_api.h"
#include "drmgr.h"
typedef unsigned int uint32;
#include <string.h>
static int ci_eq(const char *a, const char *b) { for (; *a && *b; a++, b++) { char x=*a,y=*b; if (x>='A'&&x<='Z') x+=32; if (y>='A'&&y<='Z') y+=32; if (x!=y) return 0; } return *a==*b; }
static int hexv(char c) { return c>='0'&&c<='9'?c-'0':c>='a'&&c<='f'?c-'a'+10:c>='A'&&c<='F'?c-'A'+10:-1; }
static void sort32(uint32 *a, size_t n) { /* shell sort */ for (size_t g=n/2; g>0; g/=2) for (size_t i=g;i<n;i++){uint32 t=a[i];size_t j=i;for(;j>=g&&a[j-g]>t;j-=g)a[j]=a[j-g];a[j]=t;} }

#define TBITS 22
#define TSIZE (1u << TBITS)
typedef struct { volatile uint64 target; volatile uint32 site; volatile uint32 used; } ent_t;
static ent_t *tab;
static void *lock;
static file_t out = INVALID_FILE;
static app_pc mbase; static size_t msize;
static uint32 *sites; static size_t nsites; static bool filter, want_rets;
static char appname[256];

static void wr(const char *s, size_t n) { dr_write_file(out, s, n); }

static bool is_site(uint32 rva) { if (!filter) return true; size_t lo=0, hi=nsites; while (lo<hi) { size_t m=(lo+hi)/2; if (sites[m]<rva) lo=m+1; else hi=m; } return lo<nsites && sites[lo]==rva; }

static void at_mbr(app_pc instr, app_pc target) {
    uint32 site = (uint32)(instr - mbase);
    uint64 t = (uint64)(ptr_uint_t)target;
    uint32 h = (uint32)((t * 0x9E3779B97F4A7C15ull ^ ((uint64)site * 0xC2B2AE3D27D4EB4Full)) >> (64 - TBITS));
    for (uint32 i = 0; i < 64; i++) {
        ent_t *e = &tab[(h + i) & (TSIZE - 1)];
        if (e->used) { if (e->site == site && e->target == t) return; continue; }
        dr_mutex_lock(lock);
        e = &tab[(h + i) & (TSIZE - 1)];
        while (e->used) {
            if (e->site == site && e->target == t) { dr_mutex_unlock(lock); return; }
            i++; if (i >= 64) { dr_mutex_unlock(lock); return; }
            e = &tab[(h + i) & (TSIZE - 1)];
        }
        e->site = site; e->target = t; e->used = 1;
        char b[96]; int n = dr_snprintf(b, sizeof b, "I %08X %016llX\n", site, (unsigned long long)t);
        wr(b, n);
        dr_mutex_unlock(lock);
        return;
    }
}

static dr_emit_flags_t on_bb_app2app(void *dc, void *tag, instrlist_t *bb, bool trace, bool tr) { return DR_EMIT_DEFAULT; }
static dr_emit_flags_t on_bb_analysis(void *dc, void *tag, instrlist_t *bb, bool for_trace, bool translating, void **user) {
    if (translating) return DR_EMIT_DEFAULT;
    instr_t *first = instrlist_first_app(bb), *last = instrlist_last_app(bb);
    if (first && last) {
        app_pc s = instr_get_app_pc(first), e = instr_get_app_pc(last) + instr_length(dc, last);
        if (s >= mbase && s < mbase + msize) {
            char b[96]; int n = dr_snprintf(b, sizeof b, "B %08X %X\n", (uint32)(s - mbase), (uint32)(e - s));
            dr_mutex_lock(lock); wr(b, n); dr_mutex_unlock(lock);
        }
    }
    return DR_EMIT_DEFAULT;
}
static dr_emit_flags_t on_bb_insert(void *dc, void *tag, instrlist_t *bb, instr_t *inst, bool for_trace, bool translating, void *user) {
    if (!instr_is_app(inst)) return DR_EMIT_DEFAULT;
    app_pc pc = instr_get_app_pc(inst);
    if (pc < mbase || pc >= mbase + msize) return DR_EMIT_DEFAULT;
    if (instr_is_call_indirect(inst) || (instr_is_mbr(inst) && !instr_is_return(inst))) {
        if (is_site((uint32)(pc - mbase)))
            dr_insert_mbr_instrumentation(dc, bb, inst, (app_pc)at_mbr, SPILL_SLOT_1);
    } else if (want_rets && instr_is_return(inst) && is_site((uint32)(pc - mbase))) {
        dr_insert_mbr_instrumentation(dc, bb, inst, (app_pc)at_mbr, SPILL_SLOT_1);
    }
    return DR_EMIT_DEFAULT;
}
static void on_load(void *dc, const module_data_t *m, bool loaded) {
    const char *n = dr_module_preferred_name(m);
    char b[512]; int k = dr_snprintf(b, sizeof b, "M %016llX %X %s\n", (unsigned long long)(ptr_uint_t)m->start,
                                     (uint32)(m->end - m->start), n ? n : "?");
    dr_mutex_lock(lock); wr(b, k); dr_mutex_unlock(lock);
}

static volatile int nexc;
/* X code rip_rva|abs fault_addr(ExceptionInformation[1]) info0 rsp rva_is_main */
static bool on_exception(void *dc, dr_exception_t *ex) {
    if (out == INVALID_FILE || nexc >= 4096) return true;
    nexc++;
    ULONG_PTR i0 = ex->record->NumberParameters > 0 ? ex->record->ExceptionInformation[0] : 0;
    ULONG_PTR i1 = ex->record->NumberParameters > 1 ? ex->record->ExceptionInformation[1] : 0;
    app_pc pc = (app_pc)ex->mcontext->xip;
    int inmain = pc >= mbase && pc < mbase + msize;
    char b[256]; int n = dr_snprintf(b, sizeof b, "X %08X %016llX %08X %016llX %llX %016llX %d\n",
        (uint32)ex->record->ExceptionCode, (unsigned long long)(ptr_uint_t)pc, inmain ? (uint32)(pc - mbase) : 0u,
        (unsigned long long)i1, (unsigned long long)i0, (unsigned long long)ex->mcontext->xsp, inmain);
    dr_mutex_lock(lock); wr(b, n); dr_mutex_unlock(lock);
    return true;
}
DR_EXPORT void dr_client_main(client_id_t id, int argc, const char *argv[]) {
    const char *outp = "svcov.log", *sitep = NULL;
    const char *app = NULL;
    for (int i = 1; i < argc; i++) {
        if (!strcmp(argv[i], "-app") && i + 1 < argc) app = argv[++i];
        else if (!strcmp(argv[i], "-out") && i + 1 < argc) outp = argv[++i];
        else if (!strcmp(argv[i], "-sites") && i + 1 < argc) sitep = argv[++i];
        else if (!strcmp(argv[i], "-rets")) want_rets = true;
    }
    module_data_t *mm = dr_get_main_module();
    const char *nm = mm ? dr_module_preferred_name(mm) : NULL;
    if (app && (!nm || !ci_eq(app, nm))) { if (mm) dr_free_module_data(mm); return; } /* inert */
    mbase = mm->start; msize = mm->end - mm->start;
    lock = dr_mutex_create();
    tab = dr_global_alloc(sizeof(ent_t) * TSIZE); memset(tab, 0, sizeof(ent_t) * TSIZE);
    char pid[32]; dr_snprintf(pid, sizeof pid, ".%d", (int)dr_get_process_id());
    char path[600]; dr_snprintf(path, sizeof path, "%s%s", outp, pid);
    out = dr_open_file(path, DR_FILE_WRITE_OVERWRITE | DR_FILE_ALLOW_LARGE);
    if (sitep) {
        file_t f = dr_open_file(sitep, DR_FILE_READ);
        if (f != INVALID_FILE) {
            uint64 sz; dr_file_size(f, &sz);
            char *buf = dr_global_alloc((size_t)sz + 1); size_t got = dr_read_file(f, buf, (size_t)sz); buf[got] = 0; dr_close_file(f);
            size_t cap = 1 << 16; sites = dr_global_alloc(cap * 4);
            for (char *p = buf; *p;) {
                uint32 v = 0; int any = 0, d;
                while ((d = hexv(*p)) >= 0) { v = v * 16 + d; p++; any = 1; }
                if (any) { if (nsites == cap) { uint32 *n2 = dr_global_alloc(cap * 8); memcpy(n2, sites, cap * 4); dr_global_free(sites, cap * 4); sites = n2; cap *= 2; } sites[nsites++] = v; }
                while (*p && *p != '\n') p++;
                while (*p == '\n' || *p == '\r') p++;
            }
            sort32(sites, nsites); filter = true;
            dr_global_free(buf, (size_t)sz + 1);
        }
    }
    char hdr[200]; int n = dr_snprintf(hdr, sizeof hdr, "H main=%s base=%016llX size=%X sites=%d rets=%d\n", nm ? nm : "?",
        (unsigned long long)(ptr_uint_t)mbase, (uint32)msize, filter ? (int)nsites : -1, want_rets);
    wr(hdr, n);
    dr_free_module_data(mm);
    drmgr_init();
    drmgr_register_module_load_event(on_load);
    drmgr_register_exception_event(on_exception);
    drmgr_register_bb_instrumentation_event(on_bb_analysis, on_bb_insert, NULL);
}
