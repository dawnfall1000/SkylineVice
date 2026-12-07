"use strict";

// After retail is mapped, before resuming the unchanged normal scheduler:
//   .scriptload D:/SkylineVice/tools/boot/ps5-row252-placement-witness.js
//   dx @$row252Placement("check")
// Arm once, after CHECK reports ok=true. Replace rather than duplicate the
// generated row252_first_drain breakpoint at the same address:
//   bp4252 /1 retail+0x0853fef2 "dx @$row252Placement(\"input\"); gc"
// Stock-only optional directory consumer (not reachable through native placement):
//   bp4253 /1 retail+0x0853ff57 "dx @$row252Placement(\"consumer\"); gc"
// At an existing stop, optionally: dx @$row252Placement("staged", 0)
// Disarm: bc 4252 4253 (before .scriptunload). No target writes or calls.
// STAGED is a list snapshot, never proof of a call. INPUT/ROW are the real
// pre-call arguments. CONSUMER requires a same-thread/frame/slot input hit.
// Absent CONSUMER is expected on the native path. VIEW is the queued
// recipe, not proof of draw use or execution of the stock view builder.

const input = 0x0853fef2;     // ELF 0852FEF2 (PE RVAs = ELF + 0x10000)
const consumer = 0x0853ff57;  // ELF 0852FF57
const maxRows = 0x4000;
const lists = [
    {name: "physical", rva: 0x0e3e1f00, stride: 0x30, caps: 0x0e7cbb30},
    {name: "F08", rva: 0x0e3e1f08, stride: 0x40, caps: 0x0e7cbb38},
    {name: "F10", rva: 0x0e3e1f10, stride: 0x40, caps: 0x0e7cbb38},
    {name: "F18", rva: 0x0e3e1f18, stride: 0x28, caps: 0x0e7cbb38},
];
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
    // Placement thunk: _SAVE, SysV marshal, indirect call, status 1 / 3.
    const body = 0xc1;
    requireField(bytes(thunk, body, [0x48,0x89,0xd1,0x48,0x89,0xf2,0x48,0x89,0xfe,
        0x48,0x8d,0x3d,null,null,null,null,0xc5,0xf8,0x77,0xff,0x15,null,null,null,null,
        0x83,0xf8,1,0x0f,0x84,null,null,null,null,0x83,0xf8,3,0x0f,0x85]), "unrecognized placement detour");
    const success = body + 34 + (at(thunk, body + 30, 4) | 0);
    requireField(bytes(thunk, success - 8, [0x31,0xc0,0xcd,0x41,0x0f,0x0b,0xeb,0xfc]),
        "unexpected placement refusal continuation");
    const rejoin = success + 0xb6;
    requireField(at(thunk, rejoin, 1) === 0xe9 &&
        equal(add(thunk, rejoin + 5 + (at(thunk, rejoin + 1, 4) | 0)), add(base, 0x08540bc3)),
        "unexpected placement continuation");
    return "native-placement";
}
function pool(base, slot, spec) {
    const active = at(base, 0x0e3e1f28, 8);
    const allocated = at(base, 0x0e3e1f30, 8);
    requireField(key(slot) < key(active) && key(active) <= key(allocated), "slot is not active");
    const pools = at(base, spec.rva, 8);
    const caps = at(base, spec.caps, 8);
    requireField(key(pools) !== zero, "null pool table");
    const p = add(pools, slot * 0x50);
    const count = small(at(p, 0x40, 8), maxRows);
    const capacity = at(caps, slot * 8, 8);
    const slab = at(p, 0x20, 8);
    requireField(key(count) <= key(capacity) && (count === 0 || key(slab) !== zero), "invalid count/slab");
    return {p, count, capacity, slab, stride: spec.stride};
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
    const head = at(backing, 0x30, 8);
    fields.stockOwnerChainHead = addr(head);
    fields.stockOwnerHeadIsRecordLink = equal(head, add(record, 8));
    fields.nodeLink = addr(at(record, 8, 8));
    fields.tagState = Array.from(read(record, 0x18, 1, 4));
    if ((kind & 0x1f80) === 0x0980) {
        fields.resource = "texture";
        fields.extent = {width: at(backing, 0x38, 2), height: at(backing, 0x3a, 2), third: at(backing, 0x3c, 2)};
        fields.dimension = at(backing, 0x3e, 1);
        fields.format = at(backing, 0x3f, 1); // engine format, not VkFormat
        fields.samples = at(backing, 0x41, 1);
        fields.mips = at(backing, 0x42, 1);
        fields.routeOverride = at(backing, 0x4b, 1);
    } else {
        // Exact stock linear-sizing branch, ELF 08530CD0–08530CF1.
        fields.resource = "linear-size-path";
        fields.elementCount = at(backing, 8, 4);
        fields.stride = at(backing, 0x0c, 2) & 0xfff;
    }
    return fields;
}
function views(base, slot, token, rows, spec) {
    const vp = pool(base, slot, spec);
    say("VIEW_LIST", {token, list: spec.name, count: vp.count, capacity: addr(vp.capacity),
        pool: addr(vp.p), slab: addr(vp.slab), head: addr(at(vp.p, 0x30, 8))});
    let decoded = 0;
    walk(vp, (node, i, ordinal) => {
        try {
            const wrapper = at(node, 0x10, 8), backing = at(wrapper, 8, 8);
            const usage = at(backing, 0x0e, 2), flags = at(wrapper, 0x12, 1);
            const kind = at(backing, 0x10, 2), id = at(backing, 0x12, 2);
            let recipe, selectedElf;
            if (spec.name === "F18") {
                selectedElf = !(flags & 1) && (usage & 0x40) ?
                    ((flags & 0x80) ? "08530BB4" : "08530B8E") : ((usage & 0x20) ? "08530B9E" : null);
                recipe = {range: Array.from(read(node, 0x18, 4, 3)), flags: Array.from(read(node, 0x24, 1, 4))};
                // Compound rebuild resets/frees these stock arrays at 01BCA1B7.
                // Record their CPU shape only; their contents are not native resource handles.
                if (selectedElf === "08530BB4") {
                    recipe.compound = optional(() => ({
                        primaryCapacity: at(wrapper, 0x20, 4), primaryCount: at(wrapper, 0x24, 4),
                        primaryArray: addr(at(wrapper, 0x28, 8)),
                        secondaryCapacity: at(wrapper, 0x30, 4), secondaryCount: at(wrapper, 0x34, 4),
                        secondaryArray: addr(at(wrapper, 0x38, 8)),
                    }));
                }
            } else if ((kind & 0x1f80) === 0x0980) {
                recipe = {words: Array.from(read(node, 0x18, 4, 6)),
                    flags: Array.from(read(node, 0x30, 1, 4)), alternate: at(backing, 0x4b, 1)};
                // The mode 1/2 whole-root special arms can bypass this normal call.
                selectedElf = spec.name === "F08" ? "0853028F-family" : "08530898-family";
            } else {
                recipe = {words: Array.from(read(node, 0x34, 4, 3))};
                const typedKind = (kind & 0x1f80) === 0x1600;
                selectedElf = spec.name === "F08" ? (typedKind ? "08530358" : "08530402") :
                    typedKind ? ((usage & 2) ? "085309DC" : "08530979") : (usage & 0x80) ? "0853093B" : null;
            }
            decoded++;
            say("VIEW", {token, list: spec.name, i, ordinal, node: addr(node), wrapper: addr(wrapper),
                backing: addr(backing), kind, id, flags, usage, selectedElf, recipe,
                rows: rows.get(identity(backing, id)) || []});
        } catch (e) { say("UNREADABLE", {token, list: spec.name, i, reason: String(e)}); }
    });
    say("VIEWS_END", {token, list: spec.name, expected: vp.count, decoded});
}
function collect(base, regs, slot, seam) {
    const token = ++serial, live = regs !== null;
    const frame = live ? addr(regs.rbp) : null;
    const tid = live ? key(host.currentThread.Id) : null;
    // Preserve the actual values even when validation prevents an INPUT or
    // VIEW_LIST event (null tables, invalid active count, count > capacity).
    say("POOLS", {token, slot, live, frame, tid,
        active: addr(at(base, 0x0e3e1f28, 8)), allocated: addr(at(base, 0x0e3e1f30, 8)),
        scratch: live ? addr(regs.rsi) : null, scratchCount: live ? addr(regs.rdx) : null,
        tables: lists.map(spec => {
            const pools = at(base, spec.rva, 8), caps = at(base, spec.caps, 8);
            const p = add(pools, slot * 0x50);
            const field = f => optional(() => addr(f()));
            return {list: spec.name, pools: addr(pools), caps: addr(caps),
                count: key(pools) === zero ? null : field(() => at(p, 0x40, 8)),
                slab: key(pools) === zero ? null : field(() => at(p, 0x20, 8)),
                capacity: key(caps) === zero ? null : field(() => at(caps, slot * 8, 8))};
        })});
    const p = pool(base, slot, lists[0]);
    const table = at(base, 0x0e7cbc58, 8); // actual 0852FF48 directory
    const mode = at(base, 0x0e394158, 1);
    const rows = new Map();
    let decoded = 0;
    if (live) requireField(equal(p.p, regs.r14) && equal(p.count, regs.rdx) &&
        equal(regs.rsi, regs.r12) && p.count > 0, "pre-call arguments do not match selected pool");
    say(live ? "INPUT" : "STAGED", {token, slot, mode, seam, count: p.count, pool: addr(p.p),
        active: addr(at(base, 0x0e3e1f28, 8)), allocated: addr(at(base, 0x0e3e1f30, 8)),
        capacity: addr(p.capacity), slab: addr(p.slab), head: addr(at(p.p, 0x30, 8)),
        tid, frame,
        scratch: live ? addr(regs.rsi) : null, directory: addr(table), nativeLease: "not-inspected"});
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
    for (const spec of lists.slice(1)) {
        try { views(base, slot, token, rows, spec); }
        catch (e) { say("UNREADABLE", {token, list: spec.name, reason: String(e)}); }
    }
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
    return [new host.functionAlias(placement, "row252Placement"),
        new host.functionAlias(() => placement("check"), "row252Check"),
        new host.functionAlias(() => placement("input"), "row252Input")];
}
