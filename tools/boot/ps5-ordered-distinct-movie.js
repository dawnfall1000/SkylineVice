"use strict";

// CDB, with retail mapped: .scriptload D:/SkylineVice/tools/boot/ps5-ordered-distinct-movie.js
// dx @$armOrderedDistinctMovie()
// Read-only witness for one stock ordered traversal. IDs 4111–4112 must be free.
const captureRva = 0x018f4b34;
const finishRva = 0x0114d11d;
const bands = [0x031c6c44, 0x031c6d0e, 0x031c6d88];
let base;
let scope;
let armed = false;

function command(text) {
    for (const _ of host.namespace.Debugger.Utility.Control.ExecuteCommand(text)) {}
}

function read(address, offset, size, count = 1) {
    return Array.from(host.memory.readMemoryValues(address.add(offset), count, size, false));
}

function field(address, offset, size = 8) {
    return read(address, offset, size)[0];
}

function hex(value) {
    return "0x" + value.toString(16);
}

function same(left, right) {
    // WinDbg returns a boxed Int64 even when compareTo reports equality.
    const result = left.compareTo(right);
    return (typeof result === "number" ? result : result.getLowPart()) === 0;
}

function emit(kind, fields) {
    host.diagnostics.debugLog("ORDERED_DISTINCT_" + kind + " " + JSON.stringify(fields) + "\n");
}

function epoch() {
    return Number(field(base, 0x0e7cb964, 4));
}

function clear() {
    for (const id of [4111, 4112]) command("bc " + id);
    armed = false;
}

function armOrderedDistinctMovie() {
    if (armed) throw new Error("ordered witness already armed");
    const retail = Array.from(host.currentProcess.Modules).find(
        module => /(?:^|[\\/])retail(?:\.exe)?$/i.test(module.Name)
    );
    if (!retail) throw new Error("retail.exe is not mapped");
    base = retail.BaseAddress;
    const anchors = [
        [captureRva, [0x80, 0x7d, 0xcc, 0, 0x0f, 0x85, 0x8b, 0, 0, 0, 0x84, 0xc0]],
        [finishRva - 5, [0xe8, 0x83, 0x9a, 0x07, 0x02, 0xe8, 0xfe, 0x19, 0, 0]],
        [0x018f495b, [0xe8, 0xf0, 0, 0, 0]],
        [0x018f498e, [0xe8, 0xbd, 0, 0, 0]],
        ...bands.map(rva => [rva - 3, [0xff, 0x51, 0x30]]),
        [0x00522b88, [0x48, 0x8b, 0x46, 0x28]],
    ];
    for (const [rva, bytes] of anchors) {
        const actual = read(base, rva, 1, bytes.length);
        if (bytes.some((value, i) => value !== actual[i])) {
            throw new Error("ordered witness opcode changed at " + hex(rva));
        }
    }
    scope = undefined;
    for (const [id, rva, step] of [[4111, captureRva, 1], [4112, finishRva, 2]]) {
        command('bp' + id + ' /w "@$orderedDistinctReady(' + step + ')" retail+' + hex(rva) +
            ' "dx @$orderedDistinctStep(' + step + ');gc"');
    }
    command("bd 4112");
    armed = true;
}

function boundedName(definition) {
    try {
        let link = definition;
        for (const offset of [0x60, 0x18, 0x40]) link = field(link, offset);
        const tag = field(link, 0x48);
        const address = tag.add(0xc - (tag.getLowPart() & 3));
        const bytes = read(address, 0, 1, 128);
        const end = bytes.indexOf(0);
        return end < 0 ? "unterminated" : String.fromCharCode(...bytes.slice(0, end));
    } catch (_) {
        return "unreadable";
    }
}

function mountedSource(definition, name) {
    const match = /^memory:\$[0-9a-f]+,([0-9]+),[0-9]+:str:([0-9]+)\(([0-9]+)\)$/i.exec(name);
    if (!match) return undefined;
    const [bytes, local, id] = match.slice(1).map(Number);
    const identity = {bytes, local, id: hex(id)};
    try {
        const store = base.add(0x0e77b108);
        const start = field(store, 8, 4);
        const stride = field(store, 0x40, 4);
        if (!Number.isSafeInteger(local) || local > 0x3ffffe ||
            id !== start + local || id > 0x0ffffffe || stride < 16 || stride > 0x10000) return identity;
        const pool = field(store, 0x38);
        if (!same(field(pool, local * stride + 8), definition)) return identity;
        const tokens = field(base, 0x0e7d3600);
        const token = field(tokens, 4 * id, 4);
        if ((token & 0xffff) !== 0xffff) identity.token = hex(token);
    } catch (_) {}
    return identity;
}

function displayList(holder) {
    try {
        const root = field(holder, 0);
        if (same(root, 0)) return {state: "no retained root"};
        const kind = field(root, 0x28, 4);
        const result = {root: hex(root), kind};
        if (kind !== 1) return {...result, state: "other root type"};
        const packet = field(root, 0x30);
        result.packet = hex(packet);
        if (same(packet, 0)) return {...result, state: "no packet"};
        const cache = field(packet, 0x28);
        result.cache = hex(cache);
        if (same(cache, 0)) return {...result, state: "cache absent at capture"};
        const [head, tail] = read(cache, 0x70, 8, 2);
        result.head = hex(head);
        result.tail = hex(tail);
        if (same(head, 0)) return {...result, state: "empty cached list"};
        result.first = read(head, 0, 8, 6).map(hex);
        return {...result, state: "populated cached list"};
    } catch (_) {
        return {state: "unreadable capture/list"};
    }
}

// The breakpoint condition suppresses hits outside the sampled invocation.
// The handler repeats the exact stack and row checks before reporting.
function orderedDistinctReady(step) {
    if (!armed) return false;
    try {
        const thread = host.currentThread;
        const regs = thread.Registers.User;
        if (scope && scope.tid !== thread.Id.toString()) return false;
        if (step === 2) {
            return !!scope && same(regs.rbp, scope.caller) && same(regs.rsp, scope.frame.add(16));
        }
        const callback = field(regs.rbp, 0);
        const frame = field(callback, 0);
        if (scope) return same(frame, scope.frame) && epoch() === scope.epoch;
        return same(field(callback, 8), base.add(bands[0])) &&
            same(field(frame, 8), base.add(finishRva)) && Number(field(regs.rbp, -0x20, 4)) === 0;
    } catch (_) {
        return false;
    }
}

function orderedDistinctStep(step) {
    if (!armed) return;
    const regs = host.currentThread.Registers.User;
    const tid = host.currentThread.Id.toString();
    try {
        if (step === 2) {
            if (!orderedDistinctReady(2)) return;
            clear();
            emit("END", {epoch: scope.epoch, baseline: scope.baselineName || null,
                repeated: scope.repeated, unreadable: scope.unreadable || 0, distinct: false});
            return;
        }
        if ((regs.rax.getLowPart() & 0xff) === 0 ||
            Number(field(regs.rbp, -0x34, 1)) !== 0 || same(regs.r12, 0)) return;
        const submitReturn = field(regs.rbp, 8);
        if (![0x018f4960, 0x018f4993].some(rva => same(submitReturn, base.add(rva)))) return;
        const callback = field(regs.rbp, 0);
        const frame = field(callback, 0);
        if (!same(field(frame, 8), base.add(finishRva))) return;
        const frameEpoch = epoch();
        if (scope && (scope.tid !== tid || scope.epoch !== frameEpoch ||
            !same(frame, scope.frame))) return;
        const bandReturn = field(callback, 8);
        const band = bands.findIndex(rva => same(bandReturn, base.add(rva)));
        if (band < 0) return;
        const bank = Number(field(callback, -0x10, 4));
        const ordinal = Number(field(regs.rbp, -0x20, 4));
        if (bank > 2 || ordinal >= Number(field(base, 0x0afba0d8 + bank * 4, 4))) return;
        const row = field(callback, -0x18);
        if (!same(field(row, 0), base.add(0x0a32d7a8)) ||
            Number(field(row, 0x10, 2)) !== 1) return;
        const movie = field(row, 0x18);
        const definition = field(movie, 0x50);
        if (same(definition, 0)) return;
        if (!scope) {
            if (band !== 0 || ordinal !== 0 || Number(field(row, 8, 4)) !== 2) return;
            const name = boundedName(definition);
            if (!/:str:00049\(1063844\)$/.test(name)) return;
            scope = {tid, frame, caller: field(frame, 0), epoch: frameEpoch,
                movie, definition, baselineName: name, repeated: 0};
            command("be 4112");
            emit("BEGIN", {epoch: scope.epoch, bank, ordinal, capture: hex(regs.r12), name});
            return;
        }
        const sameView = same(scope.movie, movie);
        const sameDefinition = same(scope.definition, definition);
        if (sameView && sameDefinition) {
            scope.repeated++;
            return;
        }
        const name = boundedName(definition);
        const record = {
            epoch: scope.epoch, bank, ordinal, order: field(row, 8, 4) | 0,
            returnChain: [hex(submitReturn), hex(bandReturn), hex(base.add(finishRva))],
            row: hex(row), cookie: hex(field(row, 0x28, 4)), captureMode: field(row, 0x2c, 1),
            movie: hex(movie), definition: hex(definition), sameView, sameDefinition, name,
            baselineMovie: hex(scope.movie), baselineDefinition: hex(scope.definition),
            repeated: scope.repeated, capture: hex(regs.r12), renderer: hex(regs.rbx),
            source: mountedSource(definition, name), display: displayList(regs.r14),
        };
        clear();
        emit("MOVIE", record);
    } catch (_) {
        // A missing frame, bank, or field cannot establish a second identity.
        // Expiration still lives at the matching outer return.
        if (scope && step === 1) scope.unreadable = (scope.unreadable || 0) + 1;
    }
}

function initializeScript() {
    return [new host.functionAlias(armOrderedDistinctMovie, "armOrderedDistinctMovie"),
        new host.functionAlias(orderedDistinctReady, "orderedDistinctReady"),
        new host.functionAlias(orderedDistinctStep, "orderedDistinctStep")];
}
