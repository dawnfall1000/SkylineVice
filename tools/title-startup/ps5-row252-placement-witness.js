"use strict";

// After retail is mapped, before resuming the unchanged normal scheduler:
//   .scriptload D:/SkylineVice/tools/title-startup/ps5-row252-placement-witness.js
//   dx @$row252Placement("check")
// Only arm if CHECK reports ok=true and two hardware slots are free (bl):
//   ba4252 e 1 retail+0x0853fef2 "dx @$row252Placement(\"input\"); gc"
//   ba4253 e 1 retail+0x0853ff57 "dx @$row252Placement(\"consumer\"); gc"
// At an existing stop, optionally: dx @$row252Placement("staged", 0)
// Disarm: bc 4252 4253 (before .scriptunload). No target writes or calls.
// STAGED is a list snapshot, never proof of a call. INPUT/ROW are the real
// pre-call arguments. CONSUMER requires a same-thread/frame/slot input hit.
// The current coverage detour rejects unconditionally; absent CONSUMER is
// expected. VIEW is only the selected final-list recipe, not an execution hit.

const input = 0x0853fef2;     // ELF 0852FEF2 (PE RVAs = ELF + 0x10000)
const consumer = 0x0853ff57;  // ELF 0852FF57
const maxRows = 0x400;
const zero = "0000000000000000";
const captures = new Map();
let serial = 0;

function key(p) {
    if (typeof p === "number") {
        if (!Number.isSafeInteger(p) || p < 0) throw new RangeError("imprecise target address");
        return p.toString(16).padStart(16, "0");
    }
    return (p.getHighPart() >>> 0).toString(16).padStart(8, "0") +
        (p.getLowPart() >>> 0).toString(16).padStart(8, "0");
}
function add(p, off) { return typeof p === "number" ? p + off : p.add(off); }
function addr(p) { return "0x" + key(p); }
function equal(a, b) { return key(a) === key(b); }
function identity(backing, id) { return key(backing) + ":" + id; }
function requireField(test, message) { if (!test) throw new RangeError(message); }
function small(p, maximum) {
    const n = parseInt(key(p), 16);
    requireField(n <= maximum, "count or slot out of probe bounds: " + addr(p));
    return n;
}
function read(p, off, size, count = 1) {
    requireField(key(p) !== zero, "null metadata pointer");
    return host.memory.readMemoryValues(add(p, off), count, size, false);
}
function at(p, off, size) { return read(p, off, size)[0]; }
function optional(f) { try { return f(); } catch (_) { return null; } }
function say(event, fields) {
    host.diagnostics.debugLog("ROW252_" + event + " " + JSON.stringify(fields) + "\n");
}
function baseAddress() {
    for (const m of host.currentProcess.Modules) {
        if (/(^|[\\/])retail\.exe$/i.test(m.Name)) return m.BaseAddress;
    }
    throw new RangeError("retail.exe not mapped");
}
function bytes(base, off, expected) {
    const b = read(base, off, 1, expected.length);
    return expected.every((v, i) => v === null || b[i] === v);
}
function check(base) {
    requireField(bytes(base, consumer, [0x0f,0xb7,0x76,0x12,0x48,0x8b,0x74,0xf2,0xf8]) &&
        bytes(base, input - 10, [0x4c,0x89,0xe6,0x4c,0x89,0xfa,0x48,0x8b,0x7b,0x18]) &&
        bytes(base, input + 5, [0x48,0x85,0xc0,0x75,0x02,0xcd,0x41]), "unexpected row 252 branch bytes");
    if (bytes(base, input, [0xe8,0x29,0x0d,0,0])) return "stock-call";
    requireField(at(base, input, 1) === 0xe9, "unrecognized input seam");
    const thunk = add(base, input + 5 + (at(base, input + 1, 4) | 0));
    // Checked coverage thunk: save, marshal slot/rows/count, call, reject.
    requireField(bytes(thunk, 0xc1, [0x48,0x89,0xd1,0x48,0x89,0xf2,0x48,0x89,0xfe,
        0x48,0x8d,0x3d,null,null,null,null,0xc5,0xf8,0x77,0xff,0x15,null,null,null,null,
        0xe9,0,0,0,0]) && bytes(thunk, 0xc1 + 30 + 0xb6, [0x0f,0x0b]), "unrecognized coverage detour");
    return "coverage-detour-rejects";
}
function pool(base, slot, views) {
    const active = at(base, 0x0e3e1f28, 8);
    const allocated = at(base, 0x0e3e1f30, 8);
    requireField(key(slot) < key(active) && key(active) <= key(allocated), "slot is not active");
    const pools = at(base, views ? 0x0e3e1f18 : 0x0e3e1f00, 8);
    const caps = at(base, views ? 0x0e7cbb38 : 0x0e7cbb30, 8);
    requireField(key(pools) !== zero, "null pool table");
    const p = add(pools, slot * 0x50);
    const count = small(at(p, 0x40, 8), maxRows);
    const capacity = at(caps, slot * 8, 8);
    const slab = at(p, 0x20, 8);
    requireField(key(count) <= key(capacity) && (count === 0 || key(slab) !== zero), "invalid count/slab");
    return {p, count, capacity, slab, stride: views ? 0x28 : 0x30};
}
function ordinal(p, node) {
    requireField(key(node) >= key(p.slab), "node is below slab");
    const lo = key(node), start = key(p.slab);
    const hiDelta = parseInt(lo.slice(0, 8), 16) - parseInt(start.slice(0, 8), 16);
    requireField(hiDelta <= 1, "node is too far from slab");
    const delta = hiDelta * 0x100000000 + parseInt(lo.slice(8), 16) - parseInt(start.slice(8), 16);
    const n = delta / p.stride;
    requireField(Number.isInteger(n) && key(n) < key(p.capacity), "node is outside slab");
    return n;
}
function walk(p, visit) {
    const sentinel = add(p.p, 0x28);
    let n = at(p.p, 0x30, 8);
    const seen = new Set();
    for (let i = 0; i < p.count; i++) {
        requireField(!equal(n, sentinel), "list ended before count");
        const o = ordinal(p, n);
        requireField(!seen.has(o), "cycle in list");
        seen.add(o);
        visit(n, i, o);
        n = at(n, 8, 8);
    }
    requireField(equal(n, sentinel), "list did not end at count");
}
function directory(table, id) {
    if (id === 0) return {entry: null, clearIndex: null};
    const entry = optional(() => at(table, (id - 1) * 8, 8));
    return {entry: entry === null ? null : addr(entry),
        clearIndex: entry === null ? null : optional(() => at(entry, 0x68, 2))};
}
function describe(record, backing) {
    const kind = at(backing, 0x10, 2);
    const fields = {kind, id: at(backing, 0x12, 2), usage: at(backing, 0x0e, 2),
        first: at(record, 0x10, 4), last: at(record, 0x14, 4)};
    if (kind === 0x0981) {
        fields.resource = "texture";
        fields.extent = {width: at(backing, 0x38, 2), height: at(backing, 0x3a, 2), layers: at(backing, 0x3c, 2)};
        fields.format = at(backing, 0x3f, 1); // engine format, not VkFormat
        const head = at(backing, 0x30, 8); // registration at ELF 040D4508
        fields.stockOwnerChainHead = addr(head);
        fields.stockOwnerHeadIsRecordLink = equal(head, add(record, 8));
    } else if ((kind & 0x1f80) !== 0x0980) {
        // Exact stock linear-sizing branch, ELF 08530CD0–08530CF1.
        fields.resource = "linear-size-path";
        fields.elementCount = at(backing, 8, 4);
        fields.stride = at(backing, 0x0c, 2) & 0xfff;
    } else {
        fields.resource = "texture-size-path-untyped";
    }
    return fields;
}
function views(base, slot, token, rows) {
    const vp = pool(base, slot, true);
    say("VIEW_LIST", {token, count: vp.count, pool: addr(vp.p)});
    walk(vp, (node, i, ordinal) => {
        try {
            const wrapper = at(node, 0x10, 8), backing = at(wrapper, 8, 8);
            const usage = at(backing, 0x0e, 2), flags = at(wrapper, 0x12, 1);
            // Same selection as the stock final walk; no recipe or resource bytes dumped.
            const selectedElf = !(flags & 1) && (usage & 0x40) ?
                ((flags & 0x80) ? "08530BB4" : "08530B8E") : ((usage & 0x20) ? "08530B9E" : null);
            const id = at(backing, 0x12, 2);
            say("VIEW", {token, i, ordinal, node: addr(node), wrapper: addr(wrapper), backing: addr(backing),
                id, flags, usage, selectedElf, rows: rows.get(identity(backing, id)) || []});
        } catch (e) { say("UNREADABLE", {token, list: "view", i, reason: String(e)}); }
    });
}
function collect(base, regs, slot, seam) {
    const p = pool(base, slot, false);
    const table = at(base, 0x0e7cbc58, 8); // actual 0852FF48 directory
    const mode = at(base, 0x0e394158, 1);
    const token = ++serial, rows = new Map();
    let decoded = 0;
    const live = regs !== null;
    if (live) requireField(equal(p.p, regs.r14) && equal(p.count, regs.rdx) &&
        equal(regs.rsi, regs.r12) && p.count > 0, "pre-call arguments do not match selected pool");
    say(live ? "INPUT" : "STAGED", {token, slot, mode, seam, count: p.count, pool: addr(p.p),
        slab: addr(p.slab), scratch: live ? addr(regs.rsi) : null, directory: addr(table), nativeLease: "not-inspected"});
    const seen = new Set();
    function row(record, i) {
        try {
            const node = add(record, -0x10), o = ordinal(p, node);
            requireField(!seen.has(o), "duplicate slab ordinal");
            seen.add(o);
            const backing = at(record, 0, 8);
            const fields = describe(record, backing);
            const k = identity(backing, fields.id);
            if (!rows.has(k)) rows.set(k, []);
            rows.get(k).push(i);
            decoded++;
            say("ROW", {token, i, ordinal: o, node: addr(node), record: addr(record), backing: addr(backing),
                ...fields, projectedDirectory: directory(table, fields.id)});
        } catch (e) { say("UNREADABLE", {token, list: "primary", i, record: addr(record), reason: String(e)}); }
    }
    // Only scratch+0 has been initialized at the actual call (stride 0x18).
    if (live) {
        for (let i = 0; i < p.count; i++) {
            try { row(at(regs.rsi, i * 0x18, 8), i); }
            catch (e) { say("UNREADABLE", {token, list: "scratch", i, reason: String(e)}); }
        }
    } else {
        try { walk(p, (node, i) => row(add(node, 0x10), i)); }
        catch (e) { say("UNREADABLE", {token, list: "staged", reason: String(e)}); }
    }
    try { views(base, slot, token, rows); }
    catch (e) { say("UNREADABLE", {token, list: "view", reason: String(e)}); }
    say("ROWS_END", {token, expected: p.count, decoded});
    return {token, slot, rows};
}
function placement(action, slot = 0) {
    try {
        const base = baseAddress();
        if (action === "check") { say("CHECK", {ok: true, base: addr(base), seam: check(base)}); return true; }
        if (action === "staged") { collect(base, null, small(slot, maxRows), check(base)); return true; }
        const thread = host.currentThread, r = thread.Registers.User;
        const frame = key(thread.Id) + ":" + key(r.rbp);
        if (action === "input") {
            requireField(equal(r.rip, add(base, input)), "not stopped at input seam");
            captures.delete(frame);
            const capture = collect(base, r, small(r.rdi, maxRows), check(base));
            if (captures.size >= 32) captures.delete(captures.keys().next().value);
            captures.set(frame, capture);
        } else if (action === "consumer") {
            requireField(equal(r.rip, add(base, consumer)), "not stopped at consumer seam");
            // RSI is still the backing and RDX is the 1-based ID directory.
            // RCX has already advanced; stock saves the current slot at RBX+0x18.
            const id = at(r.rsi, 0x12, 2), slotNow = small(at(r.rbx, 0x18, 8), maxRows);
            const capture = captures.get(frame);
            const matched = capture && capture.slot === slotNow ? capture : null;
            const inputRows = matched ? (matched.rows.get(identity(r.rsi, id)) || []) : [];
            say(inputRows.length ? "CONSUMER" : "CONSUMER_UNJOINED", {token: matched ? matched.token : null, frame, slot: slotNow,
                mode: at(base, 0x0e394158, 1), backing: addr(r.rsi), id, table: addr(r.rdx),
                current: directory(r.rdx, id), inputRows});
        } else { throw new RangeError("expected check, staged, input, or consumer"); }
        return true;
    } catch (e) {
        say("UNAVAILABLE", {action, reason: String(e)});
        return false;
    }
}
function initializeScript() {
    return [new host.functionAlias(placement, "row252Placement")];
}
