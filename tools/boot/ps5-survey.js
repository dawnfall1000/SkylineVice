"use strict";

// Diagnostic only. Do not treat a resumed path as stock execution.
const sites = new Map();
const tainted = new Set();
const avStreaks = new Map();
let sequence = 0;
const maxEvents = 300;
const maxDistinctAVs = 5;
const nullLimit = 0x10000;
const schedulerOwnerRva = 0x0dcebca0;
const tlsIndexRva = 0x0f621028;
const frameInputRva = 0x019986af;
const frameSamples = new Map();
const frameHits = new Map();
const address = "[0-9a-f`]+";
const gpr = /^(?:[re](?:ax|bx|cx|dx|si|di|bp|sp)|(?:[abcd][lh]|[sd]il|bpl|spl)|r(?:[89]|1[0-5])(?:b|w|d)?|[abcd]x|[sd]i|[bs]p)$/i;

function command(text) {
    return Array.from(host.namespace.Debugger.Utility.Control.ExecuteCommand(text));
}
function log(tag, fields) {
    host.diagnostics.debugLog(tag + " " + JSON.stringify(fields) + "\n");
}
function hex(value) { return "0x" + value.toString(16); }
function clean(word) { return word.replace(/`/g, "").toLowerCase(); }
function number(word) { return parseInt(clean(word), 16); }
function read(addr, count, size) {
    return host.memory.readMemoryValues(addr, count, size, false);
}
function pointerKey(value) {
    if (typeof value === "number") {
        if (!Number.isSafeInteger(value) || value < 0) throw new RangeError("imprecise pointer");
        return value.toString(16).padStart(16, "0");
    }
    return (value.getHighPart() >>> 0).toString(16).padStart(8, "0") +
        (value.getLowPart() >>> 0).toString(16).padStart(8, "0");
}
function ptr(addr) {
    const result = number(pointerKey(read(addr, 1, 8)[0]));
    if (!Number.isSafeInteger(result)) throw new RangeError("noncanonical pointer");
    return result;
}
let executable;
// KytyPS5 host (tools/kyty/bridge): the title is Kyty's ELF mapping, not a PE module. The bridge
// publishes {magic "SVKT" (u64 0x544b5653), pe_base, image_end, text_begin, text_end, svtext_begin, svtext_end}
// once the plan is attached; addresses keep the PE convention (ELF VA = ip - base - 0x10000).
// Address of kyty_emulator.exe's exported skylinevice_kyty_title_layout, read from the
// PE export directory itself: the MinGW build ships no PDB and cdb's export-symbol lookup
// is not reliable, so a symbol expression silently fell back to the emulator image.
let kytyLayoutAddress;
function kytyLayout() {
    if (kytyLayoutAddress !== undefined) return kytyLayoutAddress;
    for (const module of host.currentProcess.Modules) {
        if (!/kyty_emulator\.exe$/i.test(String(module.Name))) continue;
        const base = number(pointerKey(module.BaseAddress));
        try {
            const pe = base + read(base + 0x3c, 1, 4)[0];
            const exportRva = read(pe + 0x88, 1, 4)[0];
            if (!exportRva) break;
            const dir = base + exportRva;
            const [functions, names, functionTable, nameTable, ordinalTable] = read(dir + 0x14, 5, 4);
            for (let i = 0; i < names; i++) {
                const nameAt = base + read(base + nameTable + 4 * i, 1, 4)[0];
                // 29 name bytes plus the terminating NUL, so a longer export cannot match.
                const bytes = read(nameAt, 30, 1);
                const name = String.fromCharCode(...bytes);
                if (name !== "skylinevice_kyty_title_layout\0") continue;
                const ordinal = read(base + ordinalTable + 2 * i, 1, 2)[0];
                if (ordinal >= functions) break;
                kytyLayoutAddress = base + read(base + functionTable + 4 * ordinal, 1, 4)[0];
                log("SURVEY_KYTY_LAYOUT", {module: String(module.Name), at: hex(kytyLayoutAddress)});
                return kytyLayoutAddress;
            }
        } catch (error) {
            log("SURVEY_KYTY_LAYOUT", {module: String(module.Name), error: String(error)});
            return null;
        }
        log("SURVEY_KYTY_LAYOUT", {module: String(module.Name), error: "export not found"});
        kytyLayoutAddress = null;
        return null;
    }
    return null; // not a Kyty process (or the exe module is not listed yet)
}
function kytyImage() {
    const at = kytyLayout();
    if (!at) return null;
    try {
        // Bridge present but the title not attached yet: report pending so nobody caches
        // the emulator executable as the title image.
        if (ptr(at) !== 0x544b5653) return {pending: true}; // "SVKT" little endian
    } catch (_) { return {pending: true}; }
    const [base, end, textBegin, textEnd, svBegin, svEnd] = [1, 2, 3, 4, 5, 6].map(i => ptr(at + 8 * i));
    if (!base || end <= base) return null;
    return {base, end, sections: [{start: textBegin, end: textEnd, code: true}, {start: svBegin, end: svEnd, code: true}]};
}
function image() {
    if (executable) return executable;
    const kyty = kytyImage();
    if (kyty && !kyty.pending) {
        executable = kyty;
        return executable;
    }
    if (kyty && kyty.pending) {
        // Before attach under Kyty there is no title image; an empty range makes every
        // address "outside the title" for now, and the next event asks again.
        return {base: 0, end: 0, sections: []};
    }
    // Match the loader's executable entry, not its debugger image-name alias.
    const line = command('.printf "ENTRY %p\\n", @$exentry').find(text => text.startsWith("ENTRY "));
    if (!line) throw new Error("missing executable entry");
    const entry = number(line.trim().split(/\s+/)[1]);
    for (const module of host.currentProcess.Modules) {
        const base = number(pointerKey(module.BaseAddress));
        if (base > entry) continue;
        let pe, end, sections;
        try {
            pe = base + read(base + 0x3c, 1, 4)[0];
            if (base + read(pe + 0x28, 1, 4)[0] !== entry) continue;
            end = base + read(pe + 0x50, 1, 4)[0];
            sections = [];
            const first = pe + 24 + read(pe + 20, 1, 2)[0];
            const count = read(pe + 6, 1, 2)[0];
            if (count < 1 || count > 96) continue;
            for (let i = 0; i < count; ++i) {
                const words = read(first + i * 40, 10, 4);
                const start = base + words[3];
                sections.push({start, end: Math.min(end, start + Math.max(words[2], words[4])),
                    code: (words[9] & 0x20000000) !== 0});
            }
        } catch (_) { continue; }
        executable = {base, end, sections};
        return executable;
    }
    throw new Error("executable module not found");
}
function context() {
    const line = command('.printf "CTX %x %p %p %p %p %p %p %p %p %p %p\\n", @$tid, @$teb, @rip, @rsp, @rbp, @rax, @rcx, @rdx, @rdi, @rsi, @r8')
        .find(text => text.startsWith("CTX "));
    if (!line) throw new Error("missing debugger context");
    const [tid, teb, rip, rsp, rbp, rax, rcx, rdx, rdi, rsi, r8] = line.trim().split(/\s+/).slice(1).map(clean);
    return {tid: "0x" + tid, teb: number(teb), rip: number(rip), rsp: number(rsp), rbp: number(rbp),
        regs: {rax: "0x" + rax, rcx: "0x" + rcx, rdx: "0x" + rdx,
            rdi: "0x" + rdi, rsi: "0x" + rsi, r8: "0x" + r8}};
}
function exception() {
    const text = command(".exr -1").join("\n");
    function field(name) {
        const match = new RegExp(name + "\\s*:\\s*(" + address + ")", "i").exec(text);
        return match ? match[1] : null;
    }
    const ip = field("ExceptionAddress"), code = field("ExceptionCode");
    if (ip === null || code === null) throw new Error("missing exception record");
    const access = field("Parameter\\[0\\]"), fault = field("Parameter\\[1\\]");
    return {ip: number(ip), code: number(code), access: access === null ? null : number(access),
        fault: fault === null ? null : "0x" + clean(fault)};
}
function tryRead(addr, count, size) {
    try { return read(addr, count, size); } catch (_) { return null; }
}
function byteString(bytes) {
    return Array.from(bytes, value => value.toString(16).padStart(2, "0")).join("");
}
function decode(ip) {
    const pattern = new RegExp("^\\s*(" + address + ")\\s+([0-9a-f]{2,30})\\s+(.+)$", "i");
    for (const line of command("u " + hex(ip) + " L1")) {
        const match = pattern.exec(line);
        if (!match || number(match[1]) !== ip || match[2].length % 2 !== 0 || match[3].startsWith("???")) continue;
        return {ip: ip + match[2].length / 2, bytes: match[2].toLowerCase(), text: match[3]};
    }
    return null;
}
function continuation(insn, readFault) {
    if (!insn) return null;
    // Skip other operands and SIMD loads without guessing a destination.
    const load = /^(?:mov|movzx|movsx|movsxd)\s+(\w+)\s*,\s*[^,]*\[/i.exec(insn.text);
    const dest = load && load[1].toLowerCase();
    return {ip: insn.ip,
        zero: readFault && dest && gpr.test(dest) && !/^(?:[er]?[bs]p|[bs]pl)$/.test(dest) ? dest : null};
}
function codeAddress(img, ip) {
    return img.sections.some(s => s.code && ip >= s.start && ip < s.end);
}
function stackBounds(regs) {
    try {
        // NT_TIB.StackBase and StackLimit, including the case of a switched stack.
        const top = ptr(regs.teb + 8), bottom = ptr(regs.teb + 16);
        if (bottom <= regs.rsp && regs.rsp < top) return {top, source: "teb"};
    } catch (_) { /* no TIB for this context */ }
    return {top: regs.rsp + 0x100000, source: "bounded-rsp"};
}
function callers(regs, img, stack) {
    const frames = [];
    let fp = regs.rbp;
    for (let i = 0; i < 3 && fp >= regs.rsp && fp + 16 <= stack.top && fp % 8 === 0; ++i) {
        try {
            const ret = ptr(fp + 8);
            if (!codeAddress(img, ret)) break;
            frames.push({rbp: hex(fp), return: hex(ret)});
            const next = ptr(fp);
            if (next <= fp) break;
            fp = next;
        } catch (_) { break; }
    }
    // RBP can be inherited at unframed code/thunks even when all its saved
    // returns are real. Compare the current unwind, not only the RBP range.
    const unwind = [];
    const wide = "(?:[0-9a-f]{8}`[0-9a-f]{8}|[0-9a-f]{8,16})";
    const frame = new RegExp("^\\s*(?:[0-9a-f]{1,3}\\s+)?(" + wide + ")\\s+(" + wide + ")\\s+", "i");
    let previousSp = regs.rsp - 1;
    for (const line of command("k 12")) {
        const m = frame.exec(line);
        if (!m) continue;
        const sp = number(m[1]), ret = number(m[2]);
        if (sp < regs.rsp || sp <= previousSp || sp >= stack.top) break;
        previousSp = sp;
        if (codeAddress(img, ret)) unwind.push(hex(ret));
        if (unwind.length === 3) break;
    }
    const rbpReturns = frames.map(item => item.return);
    const disagrees = unwind.some((ret, i) => i < frames.length && ret !== rbpReturns[i]);
    const useUnwind = disagrees || unwind.length > frames.length;
    const result = useUnwind ? unwind : rbpReturns;
    return {rbpFrames: frames, returns: result.concat([null, null, null]).slice(0, 3),
        frameSource: result.length ? (useUnwind ? "cdb-k" : "rbp") : null};
}
// These checked inline stamps are terminal even during discovery: advancing
// over the NOP padding would let stock continue as if a draw/bind succeeded.
function frameCallbackRefusal(elf, tail) {
    if (!tail || byteString(tail) !== "909090") return null;
    switch (elf) {
        case 0x08d55610: return "menu captured-frame ImEffect (native pass unavailable), lifecycle state 4";
        case 0x0113d74e: case 0x0113d8b8: case 0x0113d911: case 0x0113d953: case 0x0113db06:
            return "regular HDR/secondary route";
        default: return null;
    }
}
function guardMessage(regs, img, stack) {
    // Heuristic: bounded stack scan for direct pointers to a printable,
    // NUL-terminated string in the title image. Keep the pointer and slot so
    // an analyst can confirm it; a raw UD2 does not necessarily have one.
    const end = Math.min(stack.top, regs.rsp + 0x200);
    let best = null, bestScore = -1;
    for (let slot = regs.rsp; slot + 8 <= end; slot += 8) {
        try {
            const pointer = ptr(slot);
            const section = img.sections.find(s => pointer >= s.start && pointer + 8 <= s.end);
            if (!section) continue;
            const data = tryRead(pointer, Math.min(128, section.end - pointer), 1);
            if (!data) continue;
            const bytes = Array.from(data);
            const nul = bytes.indexOf(0);
            if (nul < 8 || bytes.slice(0, nul).some(b => b !== 9 && b !== 10 && b !== 13 && (b < 32 || b > 126))) continue;
            const text = String.fromCharCode(...bytes.slice(0, nul));
            if (!/[a-z]{3}/i.test(text) || !/[\s:_.\/\\]/.test(text)) continue;
            const score = (/guard|assert|error|fail|unsupported|fatal|unimplemented/i.test(text) ? 2 : 0) + (section.code ? 0 : 1);
            if (score > bestScore) {
                bestScore = score;
                best = {pointer: hex(pointer), stackSlot: hex(slot), bytes: byteString(bytes.slice(0, 8))};
            }
        } catch (_) { /* stack word was not a readable pointer */ }
    }
    return best;
}
function rowFor(regs, img, scheduler) {
    // Claim admission is the same as ps5-startup-stall.js. A counted table
    // lookup is enrichment, not a prerequisite (e.g. phase 3 retirement).
    try {
        if (scheduler?.status) return {status: scheduler.status};
        if (img.end - img.base < Math.max(schedulerOwnerRva + 8, tlsIndexRva + 4)) return {status: "no-title-layout"};
        const owner = scheduler ? scheduler.owner : ptr(img.base + schedulerOwnerRva);
        if (!owner) return {status: "no-owner"};
        const tlsIndex = scheduler ? scheduler.tlsIndex : read(img.base + tlsIndexRva, 1, 4)[0];
        if (tlsIndex >= 0x1000) return {status: "invalid-index"};
        const vector = ptr(regs.teb + 0x58);
        const tls = vector && ptr(vector + 8 * tlsIndex);
        if (!tls) return {status: "no-tls"};
        const row = ptr(tls + 0xef0);
        if (!row) return {status: "no-row"};
        if (ptr(row + 0x80) !== owner) return {status: "owner-mismatch"};
        const context = ptr(row + 0xd0);
        if (!context) return {status: "no-job-context"};
        const claim = {row: hex(row), context: hex(context), hash: hex(read(row + 0xdc, 1, 4)[0]),
            callback: hex(ptr(row + 0x50)), phase: read(row + 0xe0, 1, 1)[0], state: read(row + 0xf0, 1, 4)[0], index: null};
        try {
            const count = read(owner + 0x3c, 1, 4)[0];
            if (count > 0 && count <= 0x100) {
                const key = pointerKey(row);
                const entries = read(ptr(owner + 0x40), count, 8);
                for (let i = 0; i < count; ++i) {
                    if (pointerKey(entries[i]) === key) { claim.index = i; break; }
                }
            }
        } catch (_) { /* the active TLS claim is still identified */ }
        return {status: "claimed", claim};
    } catch (_) { return {status: "unreadable"}; }
}
function elfAddress(img, ip) {
    if (!codeAddress(img, ip)) return null;
    const va = ip - img.base - 0x10000;
    return va < 0 ? "-" + hex(-va) : hex(va);
}
function snapshotRecord(kind, fields) { log("STALL_SNAPSHOT " + kind, fields); }
function frameInputSample() {
    try {
        const img = image(), regs = context();
        if (regs.rip !== img.base + frameInputRva) return;
        const hits = (frameHits.get(regs.tid) || 0) + 1;
        frameHits.set(regs.tid, hits);
        const regular = regs.regs.rcx === "0x0000000000000004";
        const key = regs.tid + (regular ? ":rcx4" : ":other");
        if (frameSamples.has(key) && hits % 128 !== 0) return;
        if (!frameSamples.has(key) && frameSamples.size >= 32) return;
        const stack = callers(regs, img, stackBounds(regs));
        frameSamples.set(key, {tid: regs.tid, registers: regs.regs, siteElf: elfAddress(img, regs.rip),
            atHit: hits, priorSkip: tainted.has(regs.tid + ":" + regs.teb), frameSource: stack.frameSource,
            returnsElf: stack.returns.filter(Boolean).map(ret => elfAddress(img, Number(ret))),
            returns: stack.returns});
    } catch (_) { /* never affect witness continuation */ }
}
function armFrameInput() {
    try {
        const img = image(), ip = img.base + frameInputRva;
        if (!codeAddress(img, ip)) return;
        // Existing witness commands are decorated in the runner's staged copy.
        const pattern = new RegExp("^\\s*\\d+\\s+[ed]\\s+(" + address + ")\\s+", "i");
        if (command("bl").some(line => {
            const match = pattern.exec(line);
            return match && number(match[1]) === ip;
        })) return;
        // Take one frame-input sample. Sampling inside a persistent breakpoint
        // still suspends all engine workers on every hit.
        command('bp /1 ' + hex(ip) + ' "dx @$ps5SurveyFrame();gc"');
    } catch (error) { log("SURVEY_FRAME_ARM_ERROR", {detail: String(error)}); }
}
function stallScheduler(img) {
    const {base, end} = img;
    let result;
    try {
        if (end - base < Math.max(schedulerOwnerRva + 8, tlsIndexRva + 4)) {
            result = {status: "no-title-layout"};
        } else {
            const owner = ptr(base + schedulerOwnerRva);
            result = owner ? {owner, tlsIndex: read(base + tlsIndexRva, 1, 4)[0]} : {status: "no-owner"};
        }
    } catch (_) { result = {status: "unreadable"}; }
    const owner = result.owner;
    const dword = offset => owner ? tryRead(owner + offset, 1, 4)?.[0] ?? null : null;
    const pending = dword(0xb0), count = dword(0x3c);
    snapshotRecord("SCHEDULER", {graph_pending: pending, event_word: dword(0x48),
        sched: owner ? hex(owner) : null, count, pending, status: result.status || "published"});
    return {...result, pending, count};
}
// Read-only stock state-3 readiness and frame admission, even after the
// startup-group owner is gone. The CPU clock stamp is not a GPU fence label.
function stallPostgroupFrameGate({base, end}) {
    const addr = elf => base + 0x10000 + elf;
    function cell(elf, size) {
        const at = addr(elf);
        return at + size <= end ? tryRead(at, 1, size)?.[0] ?? null : null;
    }
    function ptrKey(value) {
        return value === null ? null : "0x" + pointerKey(value).replace(/^0+(?=[0-9a-f])/, "");
    }
    function matches(elf, expected) {
        const at = addr(elf), size = expected.length / 2;
        const bytes = at + size <= end && tryRead(at, size, 1);
        return !!bytes && byteString(bytes) === expected;
    }
    if (!matches(0x0449a5c9, "e812cbac04") || !matches(0x0113c1f7, "e8e4aee207")) {
        snapshotRecord("POSTGROUP_FRAME_GATE", {status: "unverified-layout"});
        return;
    }
    // 06F4CD99 paired this table with the signed row selector at 0DCDB950.
    // Refuse to dereference a different pointer or to cross the five rows.
    const selector = ptrKey(cell(0x0d83bcb8, 8));
    const row = selector === hex(addr(0x0dcdb950)) ? cell(0x0dcdb950, 4) : null;
    const validRow = row !== null && row >= 0 && row < 5;
    const rowElf = validRow ? 0x0d83bb00 + row * 0x58 : null;
    const stamp = validRow ? cell(rowElf + 0x18, 4) : null;
    const clockStatus = selector !== hex(addr(0x0dcdb950)) ? "unmatched-selector"
        : !validRow ? "selector-out-of-range" : stamp === null ? "stamp-unreadable" : "readable";
    snapshotRecord("POSTGROUP_FRAME_GATE", {
        status: "readable", clockStatus,
        gameState: cell(0x0dcec710, 4), epoch: cell(0x0e7bb964, 4), slot: cell(0x0e7bb968, 4),
        request: cell(0x0afad5f4, 1), hold: cell(0x0afad5f5, 1),
        handshakeEvent: ptrKey(cell(0x0afad5f8, 8)), callbackPaceTick: cell(0x0afad5ec, 4),
        rendererMode: cell(0x0afad5f0, 4), admission: cell(0x0afaedf0, 4),
        callbackReady: cell(0x0afad600, 1), callbackModeGate: cell(0x0afad628, 1),
        admissionInhibit: cell(0x0afaee19, 1), transientMode: cell(0x0e384158, 1),
        pad0EdgeLatched: cell(0x0e063630 + 0x28, 1), pad0Handle: cell(0x0e063630 + 0x5b0, 4),
        padConnectCallback: ptrKey(cell(0x0e064d38, 8)), loginUser0: cell(0x0ab211c0, 4),
        localUserDrainGate: cell(0x0e427880, 4),
        frameEndTick: ptrKey(cell(0x0e0e75d0, 8)), heartbeatPause: cell(0x0e0e75cc, 4),
        clockSelector: selector, clockRow: row, clockStamp: stamp,
        clockTick: validRow ? cell(rowElf, 4) : null, clockParent: ptrKey(cell(0x0d83bcc8, 8)),
    });
}
function stallThreads() {
    const threads = new Map();
    for (const line of command('~*e .printf "SNAP_THR %x %p %p\\n", @$tid, @$teb, @rip')) {
        const m = /^\s*SNAP_THR\s+([0-9a-f]+)\s+([0-9a-f`]+)\s+([0-9a-f`]+)\s*$/i.exec(line);
        if (!m) continue;
        const tid = hex(number(m[1]));
        threads.set(tid, {tid, teb: number(m[2]), rip: number(m[3])});
    }
    if (!threads.size) throw new Error("no thread contexts returned");
    return threads;
}
const wideStackWord = "(?:[0-9a-f]{8}`[0-9a-f]{8}|[0-9a-f]{8,16})";
const stallFrame = new RegExp("^\\s*(?:[0-9a-f]{1,3}\\s+)?" + wideStackWord + "\\s+(" + wideStackWord + ")\\s+(.*)$", "i");
const stallThreadId = /^\s*[.#]?\s*\d+\s+Id:\s*[0-9a-f]+\.([0-9a-f]+)\s/i;
function parseStallStack(img, thread, lines) {
    let pc = thread.rip, top = null, caller = null, title = false, startupWait = false;
    const stack = [];
    for (const line of lines) {
        const m = stallFrame.exec(line);
        if (!m) continue;
        if (!top) top = m[2].trim();
        else if (!caller) caller = {pc, symbol: m[2].trim()};
        const retPc = number(m[1]), ip = elfAddress(img, pc), ret = elfAddress(img, retPc);
        pc = retPc; // The next frame's PC is this frame's return VA.
        title ||= ip !== null || ret !== null;
        startupWait ||= retPc === img.base + 0x08aec8ca;
        const annotation = [ip && "va=" + ip, ret && "return=" + ret].filter(Boolean).join(" ");
        stack.push(line + (annotation ? " [elf " + annotation + "]" : ""));
    }
    return {stack, top, caller, title, startupWait};
}
const waitFunction = /^(ntdll!(?:Nt|Zw)(?:Wait\w*|SignalAndWait\w*|DelayExecution|RemoveIoCompletion\w*))(?:\+|$)/i;
function stallWait(thread, {top, caller}, lines) {
    const fn = waitFunction.exec(top || "");
    if (!fn) return;
    const args = lines.find(line => line.startsWith("SNAP_WAIT "))?.trim().split(/\s+/).slice(1).map(word => "0x" + clean(word));
    if (!args || args.length !== 8) {
        snapshotRecord("WAIT", {tid: thread.tid, function: fn[1], status: "registers-unavailable"});
        return;
    }
    const [rcx, r10, rdx, r8, r9, rbx, rdi, r14] = args;
    // The paused Windows syscall context need not preserve all volatile
    // registers. Print what was captured and flag the register-only inference.
    const syscallReturn = number(rcx) === thread.rip;
    const first = syscallReturn ? r10 : rcx;
    const arg = word => word.replace(/^0x0+(?=[0-9a-f])/, "0x");
    const wait = {tid: thread.tid, function: fn[1], args: [first, rdx, r8, r9],
        source: syscallReturn ? "registers-r10-best-effort" : "registers-rcx-best-effort"};
    if (/!(?:Nt|Zw)WaitForSingleObject$/i.test(fn[1])) {
        // Match the exact wrapper call sequence, not a Windows-version offset:
        // mov r8,r14 / movzx edx,dil / mov rcx,rbx / call [IAT].
        const bytes = caller && /^kernelbase!WaitForSingleObjectEx\+/i.test(caller.symbol) && tryRead(caller.pc - 17, 17, 1);
        if (bytes && byteString(bytes).startsWith("4d8bc6400fb6d7488bcb48ff15")) {
            wait.args = [rbx, hex(number(rdi.slice(-2))), r14];
            wait.source = "verified-WaitForSingleObjectEx-call";
        } else {
            wait.args.length = 3;
        }
        wait.handle = arg(wait.args[0]);
    } else if (/WaitForKeyedEvent|RemoveIoCompletion/i.test(fn[1])) {
        wait.handle = arg(first);
    } else if (/SignalAndWaitForSingleObject/i.test(fn[1])) {
        wait.signalHandle = arg(first);
        wait.handle = arg(rdx);
    } else if (/DelayExecution/i.test(fn[1])) {
        wait.args.length = 2;
    }
    if (/WaitForMultipleObjects/i.test(fn[1])) {
        const count = number(first), list = number(rdx);
        const handles = count > 0 && count <= 64 && Number.isSafeInteger(list) && list && tryRead(list, count, 8);
        if (handles) wait.handles = Array.from(handles, value => "0x" + pointerKey(value));
    }
    snapshotRecord("WAIT", wait);
}
function emitStallStack(thread, parsed, waitLines, main) {
    snapshotRecord("STACK_THREAD", {tid: thread.tid, claimed: !!thread.claim, frameInput: main,
        title: parsed.title, startupWait: parsed.startupWait});
    for (const line of parsed.stack) host.diagnostics.debugLog("STALL_SNAPSHOT STACK " + line + "\n");
    stallWait(thread, parsed, waitLines);
}
function stallStackCommand(tid, withStack) {
    return command("~~[" + tid + "]e " +
        (withStack ? "k 20; " : "") + '.printf "SNAP_WAIT %p %p %p %p %p %p %p %p\\n", @rcx, @r10, @rdx, @r8, @r9, @rbx, @rdi, @r14');
}
function stallPending(img, threads, scheduler) {
    const {base} = img;
    if (scheduler.status) return;
    const {owner, count, pending} = scheduler;
    if (count === null || pending === null) throw new Error("scheduler count or pending unreadable");
    if (count > 0x100 || pending > count) throw new Error("scheduler count outside startup layout");
    if (!count) return;
    let active = 0, unreadable = 0;
    const seen = new Set();
    const rows = read(ptr(owner + 0x40), count, 8);
    for (let index = 0; index < count; ++index) {
        try {
            const row = number(pointerKey(rows[index]));
            if (!row || ptr(row + 0x80) !== owner || seen.has(row)) throw new Error("unexpected scheduler row owner or duplicate");
            seen.add(row);
            // Same counted-retirement rule as startupStallSnapshot().
            const state = read(row + 0xf0, 1, 4)[0], phase = read(row + 0xe0, 1, 1)[0];
            if (!state || phase === 3) continue;
            const callback = ptr(row + 0x50), job = ptr(row + 0xd0);
            const callable = callback === base + 0x009670c0 ? ptr(row + 0x58) : 0;
            const claimThreads = threads.filter(t => t.claim && t.claim.row === hex(row)).map(t => t.tid);
            snapshotRecord("PENDING_ROW", {index, row: hex(row), hash: hex(read(row + 0xdc, 1, 4)[0]),
                callback: hex(callback), callbackElf: elfAddress(img, callback),
                callableElf: callable ? elfAddress(img, callable) : null, phase, state,
                dependencies: read(row + 0x70, 1, 2)[0], predicateTested: read(row + 0xf7, 1, 1)[0],
                jobContext: job ? hex(job) : null, claimThreads,
                jobStatus: claimThreads.length ? "claimed" : job ? "context-without-observed-claim" : "no-published-context"});
            ++active;
        } catch (error) {
            ++unreadable;
            snapshotRecord("UNAVAILABLE", {scope: "pending-row", index, detail: String(error)});
        }
    }
    snapshotRecord("PENDING_ROWS", {expected: pending, active, unreadable, complete: unreadable === 0 && active === pending});
}
function stallSnapshot(img) {
    snapshotRecord("BEGIN", {base: hex(img.base), surveyedEvents: sequence});
    const scheduler = stallScheduler(img);
    let threads = new Map(), errors = 0;
    function capture(scope, fn) {
        try { fn(); }
        catch (error) { ++errors; snapshotRecord("UNAVAILABLE", {scope, detail: String(error)}); }
    }
    capture("postgroup-frame-gate", () => stallPostgroupFrameGate(img));
    capture("thread-contexts", () => { threads = stallThreads(); });
    const priority = new Set(), startupWaits = [];
    function priorityStack(thread, main) {
        priority.add(thread.tid);
        capture("stack:" + thread.tid, () => {
            const lines = stallStackCommand(thread.tid, true);
            const parsed = parseStallStack(img, thread, lines);
            if (!parsed.top) throw new Error("CDB returned no stack: " + lines.join(" | "));
            emitStallStack(thread, parsed, lines, main);
            if (parsed.startupWait) startupWaits.push(thread.tid);
        });
    }
    function claimThread(thread) {
        Object.assign(thread, rowFor(thread, img, scheduler));
        if (thread.claim) snapshotRecord("TLS", {tid: thread.tid, status: thread.status, claim: thread.claim});
    }
    // Emit frame-input and claimed stacks before any all-thread unwind. Process
    // claimants as found instead of logging one TLS record per native thread.
    for (const tid of frameHits.keys()) {
        const thread = threads.get(tid);
        if (!thread) continue;
        claimThread(thread);
        priorityStack(thread, true);
    }
    for (const thread of threads.values()) {
        if (priority.has(thread.tid)) continue;
        claimThread(thread);
        if (thread.claim) priorityStack(thread, false);
    }
    const tops = new Map();
    capture("title-stack-discovery", () => {
        // One bulk unwind is needed to distinguish a native waiter with a title
        // caller from a native-only thread. Reuse these stacks for the output.
        let thread, lines = [];
        function finish() {
            if (!thread || priority.has(thread.tid)) return;
            const parsed = parseStallStack(img, thread, lines);
            if (parsed.title) {
                priority.add(thread.tid);
                capture("stack:" + thread.tid, () => {
                    const regs = waitFunction.test(parsed.top || "") ? stallStackCommand(thread.tid, false) : [];
                    emitStallStack(thread, parsed, regs, false);
                });
                if (parsed.startupWait) startupWaits.push(thread.tid);
            } else {
                tops.set(thread.tid, parsed.top);
            }
        }
        for (const line of command("~* k 20")) {
            const match = stallThreadId.exec(line);
            if (match) {
                finish();
                thread = threads.get(hex(number(match[1])));
                lines = [];
            } else if (thread && !priority.has(thread.tid)) {
                lines.push(line);
            }
        }
        finish();
    });
    let remaining = 0;
    for (const {tid, status} of threads.values()) {
        if (priority.has(tid)) continue;
        if (remaining++ < 80) snapshotRecord("THREAD", {tid, top: tops.get(tid) || null, status});
    }
    capture("pending-rows", () => stallPending(img, Array.from(threads.values()), scheduler));
    capture("frame-input", () => {
        if (!frameSamples.size) snapshotRecord("FRAME_INPUT", {status: "no-sample", sitePE: hex(frameInputRva)});
        for (const sample of frameSamples.values()) snapshotRecord("FRAME_INPUT", {...sample, totalHits: frameHits.get(sample.tid)});
    });
    snapshotRecord("END", {errors, startupWaitThreads: startupWaits, summaryOmitted: Math.max(0, remaining - 80)});
}
// Discovery-only null sink (SKYLINEVICE_NULL_SINK=1 in the title's env; see
// crates/skylinevice-arena-host/src/abi/startup_null_sink.rs). A first-chance
// AV whose memory operand's base register is 0 is backed with debuggee memory
// when that register was loaded from a cell that still holds 0: either a
// RIP-relative global (mov reg,qword ptr [rip+disp]) or a struct field
// (mov reg,qword ptr [r2+disp], r2 live and nonzero). The cell is written, the
// register set, and the same instruction re-executed. Everything else keeps
// the survey's ordinary handling.
const nullSinkMax = 256;
const nullSinkDefault = 0x100000;
const nullSinkWindow = 0x400;
const nullSinkBlocks = new Set();
let nullSinkSymbols = null;
const reg64 = {al: "rax", ah: "rax", ax: "rax", eax: "rax", rax: "rax", bl: "rbx", bh: "rbx", bx: "rbx", ebx: "rbx", rbx: "rbx",
    cl: "rcx", ch: "rcx", cx: "rcx", ecx: "rcx", rcx: "rcx", dl: "rdx", dh: "rdx", dx: "rdx", edx: "rdx", rdx: "rdx",
    sil: "rsi", si: "rsi", esi: "rsi", rsi: "rsi", dil: "rdi", di: "rdi", edi: "rdi", rdi: "rdi",
    bpl: "rbp", bp: "rbp", ebp: "rbp", rbp: "rbp", spl: "rsp", sp: "rsp", esp: "rsp", rsp: "rsp"};
function canonical(name) {
    const word = String(name || "").trim().toLowerCase();
    if (reg64[word]) return reg64[word];
    const m = /^(r(?:[89]|1[0-5]))[bwd]?$/.exec(word);
    return m ? m[1] : null;
}
const callClobbers = ["rax", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11"];
function splitOperands(text) {
    const out = [];
    let depth = 0, cur = "";
    for (const ch of text) {
        if (ch === "[") ++depth;
        if (ch === "]") --depth;
        if (ch === "," && depth === 0) { out.push(cur.trim()); cur = ""; } else cur += ch;
    }
    if (cur.trim()) out.push(cur.trim());
    return out;
}
function parseInsn(text) {
    let words = text.trim().replace(/\s+/g, " ").split(" ");
    while (words.length > 1 && /^(?:lock|rep|repe|repz|repne|repnz|notrack|bnd|data16|addr32)$/i.test(words[0])) words = words.slice(1);
    const mnemonic = (words[0] || "").toLowerCase();
    return {mnemonic, operands: splitOperands(words.slice(1).join(" "))};
}
// Registers an instruction writes, plus a barrier flag for control transfers
// after which the linear walk no longer describes the dataflow.
function insnEffect(text) {
    const {mnemonic, operands} = parseInsn(text);
    if (/^(?:jmp|ret|retn|retf|int3|ud2|iret\w*|hlt)$/.test(mnemonic)) return {writes: [], barrier: true};
    if (mnemonic === "call") return {writes: callClobbers, barrier: false};
    if (/^(?:cmp\w*|test|push\w*|j\w+|nop\w*|bt|prefetch\w*|[lsm]fence|pause|clflush\w*|int)$/.test(mnemonic) &&
        !/^cmpxchg/.test(mnemonic) && !/^cmov/.test(mnemonic)) return {writes: [], barrier: false};
    const writes = new Set();
    const first = canonical(operands[0]);
    if (first) writes.add(first);
    if (/^(?:xchg|xadd)$/.test(mnemonic)) { const second = canonical(operands[1]); if (second) writes.add(second); }
    if (/^cmpxchg/.test(mnemonic)) writes.add("rax");
    if (/^(?:mul|div|idiv|cqo|cdq|cwd|rdtsc\w*|rdpid)$/.test(mnemonic) || (mnemonic === "imul" && operands.length === 1)) { writes.add("rax"); writes.add("rdx"); }
    if (/^(?:cdqe|cwde|cbw|lods\w*|lahf)$/.test(mnemonic)) writes.add("rax");
    if (/^(?:movs[bwdq]?|stos\w*|lods\w*|cmps\w*|scas\w*)$/.test(mnemonic) && !operands.some(op => /xmm|ymm/i.test(op))) {
        writes.add("rcx"); writes.add("rsi"); writes.add("rdi");
    }
    if (mnemonic === "cpuid") ["rax", "rbx", "rcx", "rdx"].forEach(r => writes.add(r));
    if (mnemonic === "syscall") ["rax", "rcx", "r11"].forEach(r => writes.add(r));
    if (mnemonic === "leave") { writes.add("rbp"); writes.add("rsp"); }
    if (mnemonic === "pop") writes.add("rsp");
    return {writes: Array.from(writes), barrier: false};
}
function parseDisp(text) {
    if (!text) return 0;
    const m = /^([+-])\s*([0-9a-f`]+)h?$/i.exec(text.trim());
    if (!m) return null;
    const value = parseInt(m[2].replace(/`/g, ""), 16);
    return m[1] === "-" ? -value : value;
}
// Single memory operand of the faulting instruction: base register (no
// scale), optional index and displacement. Segment-prefixed operands are
// rejected.
function memoryOperand(text) {
    const {operands} = parseInsn(text);
    const mem = operands.filter(op => op.includes("["));
    if (mem.length !== 1 || /\b[defgcs]s:/i.test(mem[0])) return null;
    const inner = /\[([^\]]+)\]/.exec(mem[0])[1].replace(/\s+/g, "");
    const terms = inner.match(/[+-]?[^+-]+/g) || [];
    const regs = [];
    let disp = 0;
    for (const term of terms) {
        const body = term.replace(/^[+-]/, "");
        if (body.includes("*")) { regs.push({reg: canonical(body.split("*")[0]), scaled: true}); continue; }
        const reg = canonical(body);
        if (reg) { regs.push({reg, scaled: false}); continue; }
        const value = parseDisp(term.startsWith("+") || term.startsWith("-") ? term : "+" + term);
        if (value === null) return null;
        disp += value;
    }
    if (regs.some(r => !r.reg)) return null;
    return {regs, disp};
}
function regValue(name) {
    const line = command('.printf "REG %p\\n", @' + name).find(text => text.startsWith("REG "));
    if (!line) throw new Error("register " + name + " unreadable");
    return number(line.trim().split(/\s+/)[1]);
}
function stubReturn(regs, img, stack, executeAV) {
    const inImage = a => a >= img.base && a < img.end;
    const inStack = a => a >= regs.rsp && a + 16 <= stack.top;
    try {
        if (executeAV) {
            // The call just pushed its return address: return straight to the caller.
            const ret = ptr(regs.rsp);
            if (!inImage(ret)) return null;
            return {rip: ret, rsp: regs.rsp + 8, rbp: regs.rbp, to: hex(ret), toElf: hex(ret - img.base - 0x10000), frame: "call"};
        }
        // Leave the current rbp frame: rsp = rbp + 16, rip = [rbp + 8], rbp = [rbp].
        if (!inStack(regs.rbp)) return null;
        const ret = ptr(regs.rbp + 8), saved = ptr(regs.rbp);
        if (!inImage(ret)) return null;
        return {rip: ret, rsp: regs.rbp + 16, rbp: saved, to: hex(ret), toElf: hex(ret - img.base - 0x10000), frame: "rbp"};
    } catch (_) { return null; }
}
let discoveryCached = null, discoveryForced = false;
const stubbedSites = new Set();
// Set by the launcher (ps5-survey-run.ps1) when SKYLINEVICE_NULL_SINK=1: discovery never
// depends on resolving a DLL symbol.
function surveyDiscovery() {
    discoveryForced = true;
    discoveryCached = true;
    host.diagnostics.debugLog("SURVEY_DISCOVERY_ON\n");
}
function discoveryMode() {
    if (discoveryForced) return true;
    if (discoveryCached !== null) return discoveryCached;
    const sym = nullSinkResolve();
    if (!sym) return false;  // DLL symbols may not be loaded yet: ask again next event.
    const value = tryRead(sym.enabled, 1, 4);
    discoveryCached = !!value && value[0] === 1;
    return discoveryCached;
}
function nullSinkResolve() {
    if (nullSinkSymbols) return nullSinkSymbols;
    try {
        // Export lookup through the JS host first; .printf below is the fallback.
        const enabled = host.getModuleSymbolAddress("skylinevice_arena", "SKYLINEVICE_NULL_SINK_ENABLED");
        const ring = host.getModuleSymbolAddress("skylinevice_arena", "SKYLINEVICE_NULL_SINKS");
        if (enabled && ring) {
            nullSinkSymbols = {enabled: number(enabled), ring: number(ring)};
            return nullSinkSymbols;
        }
    } catch (_) { /* fall through */ }
    try {
        const line = command('.printf "NSINK %p %p\\n", skylinevice_arena!SKYLINEVICE_NULL_SINK_ENABLED, skylinevice_arena!SKYLINEVICE_NULL_SINKS')
            .find(text => text.startsWith("NSINK "));
        if (!line) return null;
        const [enabled, ring] = line.trim().split(/\s+/).slice(1).map(number);
        if (!enabled || !ring) return null;
        nullSinkSymbols = {enabled, ring};
        return nullSinkSymbols;
    } catch (_) { return null; }
}
function insnLines(start, end) {
    const pattern = new RegExp("^\\s*(" + address + ")\\s+([0-9a-f]{2,30})\\s+(.+)$", "i");
    const out = [];
    for (const line of command("u " + hex(start) + " " + hex(end))) {
        const m = pattern.exec(line);
        if (!m || m[2].length % 2 !== 0) continue;
        out.push({ip: number(m[1]), bytes: m[2].toLowerCase(), text: m[3]});
    }
    return out;
}
function functionBegin(img, ip) {
    try {
        const text = command(".fnent " + hex(ip)).join("\n");
        const m = /BeginAddress\s*=\s*([0-9a-f`]+)/i.exec(text);
        if (!m) return null;
        const begin = img.base + number(m[1]);
        return begin < ip && ip - begin <= 0x10000 ? begin : null;
    } catch (_) { return null; }
}
// Linear walk from a decode start that lands exactly on ip. Returns the last
// instruction writing `reg` before ip and every later write, or null.
function lastWriter(img, ip, reg) {
    const starts = [];
    const begin = functionBegin(img, ip);
    if (begin !== null) starts.push(begin);
    for (const back of [nullSinkWindow, 0x200, 0x100, 0x80, 0x40]) if (ip - back >= img.base) starts.push(ip - back);
    for (const start of starts) {
        const lines = insnLines(start, ip + 1);
        const at = lines.findIndex(line => line.ip === ip);
        if (at < 0) continue;
        let writer = null, after = [];
        for (const line of lines.slice(0, at)) {
            const effect = insnEffect(line.text);
            if (effect.barrier) { writer = null; after = []; continue; }
            if (effect.writes.includes(reg)) { writer = line; after = []; continue; }
            if (writer) after.push(...effect.writes);
        }
        return writer ? {writer, after: new Set(after)} : null;
    }
    return null;
}
function nullSinkRegister(sym, entry) {
    const count = ptr(sym.ring);
    if (count >= nullSinkMax) return false;
    const slot = sym.ring + 8 + 40 * count;
    command("eq " + hex(slot) + " " + [entry.cell, entry.block, entry.size, entry.siteElf, entry.kind].map(hex).join(" "));
    command("eq " + hex(sym.ring) + " " + hex(count + 1));
    return true;
}
function nullSink(regs, ex, img) {
    if (ex.code !== 0xc0000005 || (ex.access !== 0 && ex.access !== 1) || ex.fault === null) return false;
    if (Number(ex.fault) >= nullLimit || regs.rip !== ex.ip || !codeAddress(img, ex.ip)) return false;
    // Forced discovery sinks even when the DLL ring cannot be resolved (no guard tracing then).
    const sym = nullSinkResolve();
    if (!discoveryForced && (!sym || tryRead(sym.enabled, 1, 4)?.[0] !== 1)) return false;
    if (nullSinkBlocks.size >= nullSinkMax) return false;
    const ip = ex.ip, insn = decode(ip);
    if (!insn) return false;
    const operand = memoryOperand(insn.text);
    if (!operand) return false;
    const bases = operand.regs.filter(r => !r.scaled && r.reg !== "rsp" && regValue(r.reg) === 0);
    if (bases.length !== 1) return false;
    const base = bases[0].reg;
    const found = lastWriter(img, ip, base);
    if (!found) return false;
    const {writer, after} = found;
    const load = /^mov\s+(\w+)\s*,\s*qword ptr\s+\[([^\]]+)\]$/i.exec(writer.text.trim().replace(/\s+/g, " "));
    if (!load || canonical(load[1]) !== base || canonical(load[1]) !== load[1].toLowerCase()) return false;
    const bytes = writer.bytes, len = bytes.length / 2;
    let cell, cellKind, fieldBase = null, kind;
    if (len === 7 && /^4[89cd]8b/.test(bytes) && (parseInt(bytes.slice(4, 6), 16) & 0xc7) === 0x05) {
        let disp = parseInt(bytes.slice(6, 14).match(/../g).reverse().join(""), 16);
        if (disp >= 0x80000000) disp -= 0x100000000;
        cell = writer.ip + len + disp;
        cellKind = "global";
        kind = 1;
    } else {
        const inner = load[2].replace(/\s+/g, "");
        const m = /^(\w+)([+-][0-9a-f`]+h?)?$/i.exec(inner);
        const r2 = m && canonical(m[1]);
        if (!r2 || r2 === base || r2 === "rip" || after.has(r2)) return false;
        const disp = parseDisp(m[2]);
        const r2Value = regValue(r2);
        if (disp === null || !r2Value) return false;
        cell = r2Value + disp;
        fieldBase = hex(r2Value);
        cellKind = "field";
        kind = 2;
    }
    if (!Number.isSafeInteger(cell) || cell <= 0) return false;
    const current = tryRead(cell, 1, 8);
    if (!current) return false;
    const held = number(pointerKey(current[0]));
    const siteElf = ip - img.base - 0x10000;
    if (held !== 0) {
        // Another thread's fault already sank this cell after our load.
        if (!nullSinkBlocks.has(held)) return false;
        command("r " + base + "=" + hex(held));
        log("SURVEY_NULL_SINK_REUSE", {site: hex(siteElf), cellKind, cell: hex(cell), block: hex(held), tid: regs.tid});
        return true;
    }
    const fault = Number(ex.fault);
    let size = nullSinkDefault;
    while (size <= operand.disp + 0x1000 || size <= fault + 0x1000) size *= 2;
    const line = command(".dvalloc " + hex(size)).find(text => /starting at/i.test(text));
    const at = line && /starting at\s+([0-9a-f`]+)/i.exec(line);
    if (!at) return false;
    const block = number(at[1]);
    if (!block) return false;
    command("eq " + hex(cell) + " " + hex(block));
    command("r " + base + "=" + hex(block));
    nullSinkBlocks.add(block);
    const registered = sym ? nullSinkRegister(sym, {cell, block, size, siteElf, kind}) : false;
    log("SURVEY_NULL_SINK", {site: hex(siteElf), cellKind, cell: hex(cell),
        cellElf: kind === 1 ? hex(cell - img.base - 0x10000) : null, field_base: fieldBase, size: hex(size), block: hex(block),
        reg: base, producer: hex(writer.ip - img.base - 0x10000), insn: insn.text.trim(), tid: regs.tid,
        sinks: nullSinkBlocks.size, registered});
    return true;
}
function ps5Survey(secondChance) {
    try {
        const regs = context(), ex = exception(), img = image();
        // The PowerShell watchdog injects a remote debugger break only into
        // the process CDB launched. A debugger break outside retail ends here.
        if (ex.code === 0x80000003 && (ex.ip < img.base || ex.ip >= img.end) &&
            command("k 4").some(line => /ntdll!DbgUiRemoteBreakin/i.test(line))) {
            stallSnapshot(img);
            if (discoveryMode()) {
                // Discovery: record where everything waits, then let the title keep running.
                log("SURVEY_STALL_CONTINUE", {ip: hex(ex.ip)});
                command("r @$t19=1");
                return;
            }
            log("SURVEY_STOP", {reason: "watchdog-breakpoint", ip: hex(ex.ip)});
            return;
        }
        const identity = regs.tid + ":" + regs.teb;
        const knownStockAV = ex.code === 0xc0000005 && regs.rip === img.base + 0x0848c55a;
        if (!secondChance && knownStockAV) {
            command("r @$t19=2"); // Known stock first-chance exception.
            return;
        }
        // A witness breakpoint cleared (bc) at budget exhaustion while another thread was already
        // trapped on its int3: CDB restored the stock byte, so this is a stale debugger event,
        // not a title exception. Re-execute the restored instruction.
        if (ex.code === 0x80000003 && ex.ip >= img.base && ex.ip < img.end && regs.rip === ex.ip) {
            const now = tryRead(ex.ip, 1, 1);
            if (now && now[0] !== 0xcc) {
                log("SURVEY_STALE_BREAKPOINT", {site: hex(ex.ip - img.base), tid: regs.tid});
                command("r @$t19=1");
                return;
            }
        }
        // Guard-page touches belong to the title's null-sink VEH.
        if (!secondChance && ex.code === 0x80000001) {
            command("r @$t19=2");
            return;
        }
        if (!secondChance && nullSink(regs, ex, img)) {
            command("r @$t19=1"); // Handled: re-execute the same instruction.
            return;
        }
        let kind = "other", resume = null, terminalUd2 = false, placementRefusal = false;
        let callbackRefusal = null;
        const ip = ex.ip, executeAV = ex.code === 0xc0000005 && ex.access === 8;
        const opcode = codeAddress(img, ip) ? tryRead(ip, 2, 1) : null;
        let instructionBytes = null;
        if (!executeAV && opcode && opcode[0] === 0xcd && (opcode[1] === 0x29 || opcode[1] === 0x41)) {
            kind = "int41";
            // Row-252 native INT41 is followed by a terminal UD2/backedge.
            // Never fabricate a continuation for an unpublished placement.
            const tail = tryRead(ip + 2, 4, 1);
            placementRefusal = opcode[1] === 0x41 && !!tail && byteString(tail) === "0f0bebfc";
            if (!placementRefusal) resume = {ip: ip + 2, zero: "rax"};
            instructionBytes = byteString(opcode);
        } else if (ex.code === 0xc000001d && opcode && opcode[0] === 0x0f && opcode[1] === 0x0b) {
            kind = "ud2";
            const tail = tryRead(ip + 2, 2, 1);
            const taggedUd2 = !!tail && tail[0] === 0xeb && tail[1] === 0xfc;
            const tag = taggedUd2 ? tryRead(ip + 4, 4, 1) : null;
            if (tail && tail[0] === 0x90 && tail[1] === 0x90) {
                callbackRefusal = frameCallbackRefusal(ip - img.base - 0x10000, tryRead(ip + 2, 3, 1));
            }
            terminalUd2 = taggedUd2 || callbackRefusal !== null;
            placementRefusal = !!tag && byteString(tag) === "52323532";
            if (!terminalUd2) resume = {ip: ip + 2, zero: null};
            instructionBytes = byteString(opcode);
        } else if (ex.code === 0xc0000005) {
            kind = "av";
            if (regs.rip === ip && (ex.access === 0 || ex.access === 1) && ex.fault !== null) {
                const insn = decode(ip);
                resume = continuation(insn, ex.access === 0);
                instructionBytes = insn ? insn.bytes : null;
            }
        }
        if (instructionBytes === null && opcode && !executeAV) {
            const insn = decode(ip);
            instructionBytes = insn ? insn.bytes : null;
        }
        const retail = ip >= img.base && ip < img.end;
        const site = retail ? hex(ip - img.base) : "va:" + hex(ip);
        const seen = sites.get(site) || 0;
        sites.set(site, seen + 1);
        let streak = null;
        if (kind === "av") {
            streak = avStreaks.get(identity) || {count: 0, sites: new Set()};
            ++streak.count;
            streak.sites.add(site);
            avStreaks.set(identity, streak);
        } else {
            avStreaks.delete(identity);
        }
        const lowConfidence = kind === "av" && ex.fault !== null && Number(ex.fault) >= nullLimit;
        const stack = stackBounds(regs);
        const event = {seq: ++sequence, site, kind, tid: regs.tid, priorSkip: tainted.has(identity),
            full: seen === 0, lowConfidence, instructionBytes, rip: hex(regs.rip), rsp: hex(regs.rsp), rbp: hex(regs.rbp),
            stackBoundsSource: stack.source, ...callers(regs, img, stack)};
        const elf = ip - img.base - 0x10000;
        event.elf = retail ? (elf < 0 ? "-" + hex(-elf) : hex(elf)) : null;
        if (!seen) {
            event.registers = regs.regs;
            event.code = hex(ex.code);
        }
        if (kind === "av") {
            event.fault = ex.fault;
            event.access = ex.access;
            event.consecutiveAVs = streak.count;
            event.distinctAVSites = streak.sites.size;
        }
        const attribution = rowFor(regs, img);
        event.claimStatus = attribution.status;
        if (attribution.claim) {
            const {claim} = attribution;
            event.claim = claim;
            event.row = "row=" + (claim.index === null ? claim.row : claim.index) +
                ":hash=" + claim.hash + ":job=" + claim.context;
        }
        const terminal = secondChance && (kind === "av" ? knownStockAV : !(ex.code === 0xc0000409 && kind === "int41"));
        // Discovery boots (null sink enabled) keep the title alive so a later frame can show
        // what it draws: the event and AV-streak caps only bound normal surveys.
        // Asked lazily so normal surveys issue no extra debugger commands.
        let discovery = false;
        if (!secondChance && (executeAV || sequence >= maxEvents || terminalUd2 || resume === null ||
            (streak && streak.sites.size >= maxDistinctAVs))) {
            discovery = discoveryMode();
        }
        const eventCap = discovery ? 100000 : maxEvents, streakCap = discovery ? 1000 : maxDistinctAVs;
        const reason = callbackRefusal ? "frame-callback-refusal" :
            placementRefusal ? "row252-placement-refusal" :
            executeAV ? "execute-av" : sequence >= eventCap ? "event-cap" :
            streak && streak.sites.size >= streakCap ? "av-streak" : terminal ? "second-chance" :
            terminalUd2 ? "terminal-ud2" : resume === null ? (kind === "av" ? "undecodable-av" : "unsupported") : null;
        event.action = reason ? "stop" : "skip";
        if (callbackRefusal) event.refusal = callbackRefusal;
        if (!reason && kind === "av") event.zero = resume.zero;
        if ((!reason || terminalUd2) && kind === "ud2") event.guardMessage = guardMessage(regs, img, stack);
        log("SURVEY", event);
        // Discovery: a null-pointer AV the sink could not back (pointer from a call result or
        // computed) returns 0 from the current function instead of skipping instructions one by one
        // on garbage state. Logged once per site; repeats stay silent.
        if (!reason && kind === "av" && !secondChance && ex.fault !== null && Number(ex.fault) < nullLimit &&
            discoveryMode()) {
            const stub = stubReturn(regs, img, stack, false);
            if (stub) {
                if (!stubbedSites.has(site)) {
                    stubbedSites.add(site);
                    log("SURVEY_STUB_RETURN", {site, elf: event.elf, reason: "null-av", fault: ex.fault,
                        to: stub.to, toElf: stub.toElf, frame: stub.frame});
                }
                command("r rax=0");
                command("r rbp=" + hex(stub.rbp));
                command("r rsp=" + hex(stub.rsp));
                command("r rip=" + hex(stub.rip));
                tainted.add(identity);
                command("r @$t19=1");
                return;
            }
        }
        if (reason && discovery && !secondChance &&
            (reason === "terminal-ud2" || reason === "execute-av" || reason === "undecodable-av" || reason === "unsupported")) {
            // RPCS3-style stub: an unimplemented path returns 0 to its caller and is logged once per
            // site, so the boot continues and every stub is an addressed TODO.
            const stub = stubReturn(regs, img, stack, executeAV);
            if (stub) {
                log("SURVEY_STUB_RETURN", {site, elf: event.elf, reason, kind, to: stub.to, toElf: stub.toElf, frame: stub.frame});
                command("r rax=0");
                command("r rbp=" + hex(stub.rbp));
                command("r rsp=" + hex(stub.rsp));
                command("r rip=" + hex(stub.rip));
                tainted.add(identity);
                command("r @$t19=1");
                return;
            }
        }
        if (reason) {
            log("SURVEY_STOP", {reason});
            return;
        }
        if (resume.zero) command("r " + resume.zero + "=0");
        command("r rip=" + hex(resume.ip));
        tainted.add(identity);
        command("r @$t19=1");
    } catch (error) {
        log("SURVEY_STOP", {reason: "profile-error", detail: String(error)});
    }
}
function surveyReady(pid) {
    armFrameInput();
    host.diagnostics.debugLog("SURVEY_READY pid=" + pid.toString(16) + "\n");
}
function initializeScript() {
    return [new host.functionAlias(ps5Survey, "ps5Survey"), new host.functionAlias(frameInputSample, "ps5SurveyFrame"),
        new host.functionAlias(surveyReady, "ps5SurveyReady"),
        new host.functionAlias(surveyDiscovery, "ps5SurveyDiscovery")];
}
