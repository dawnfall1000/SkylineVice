"use strict";

// CDB: .scriptload D:/SkylineVice/tools/title-startup/ps5-startup-stall.js
//      dx @$startupStallSnapshot()    // or pass the observed scheduler VA
// Read-only snapshot for the pinned retail PE. All title constants are RVAs.
const waitCall = 0x08aec8c5;
const waitCaller = 0x044ad655;
const callableThunk = 0x009670c0;
const maxPendingRows = 32;
const drainReturns = [0x021e166d, 0x021e18a7];
const drainPumpReturns = [0x037c07d1, 0x037c07e0, 0x037c08e1, 0x037c08f0];
const nullPointer = "0000000000000000";

// Extract both numeric halves through WinDbg's Int64 API. Fixed-width keys
// retain their unsigned order and work across memory, registers and dx args.
function pointerKey(value) {
    if (typeof value === "number") {
        if (!Number.isSafeInteger(value) || value < 0) {
            throw new RangeError("imprecise numeric target address");
        }
        return value.toString(16).padStart(16, "0");
    }
    const high = value.getHighPart() >>> 0;
    const low = value.getLowPart() >>> 0;
    return high.toString(16).padStart(8, "0") + low.toString(16).padStart(8, "0");
}

// The caller bounds both keys to the same range of less than 4 GiB.
function pointerOffset(key, start) {
    return (parseInt(key.slice(-8), 16) - parseInt(start.slice(-8), 16)) >>> 0;
}

function read(address, count, size) {
    if (pointerKey(address) === nullPointer) throw new RangeError("null target address");
    try {
        return host.memory.readMemoryValues(address, count, size, false);
    } catch (_) {
        throw new RangeError("unreadable target address " + hex(address));
    }
}

function field(address, offset, size) {
    return read(address.add(offset), 1, size)[0];
}

function hex(value) {
    return "0x" + value.toString(16);
}

function log(kind, fields) {
    host.diagnostics.debugLog("STARTUP_" + kind + " " + JSON.stringify(fields) + "\n");
}

function anchor(base, rva, bytes) {
    const actual = read(base.add(rva), bytes.length, 1);
    return bytes.every((value, index) => actual[index] === value);
}

function schedulerFromWait(base, threads) {
    const published = field(base, 0x0dcebca0, 8);
    const publishedKey = pointerKey(published);
    if (publishedKey === nullPointer) throw new RangeError("startup scheduler is unpublished");
    const waitReturn = pointerKey(base.add(waitCall + 5));
    const callerReturn = pointerKey(base.add(waitCaller));
    for (const thread of threads) {
        const rsp = thread.Registers.User.rsp;
        for (let offset = 0; offset < 0x2000; offset += 0x100) {
            try {
                const chunk = rsp.add(offset);
                const words = read(chunk, 0x20, 8);
                for (let i = 0; i < words.length; i++) {
                    if (pointerKey(words[i]) !== waitReturn) continue;
                    const slot = chunk.add(8 * i);
                    // The barrier saved its caller's RBX two slots above the
                    // wait return. Its caller holds the startup owner in RBX.
                    if (pointerKey(field(slot, 0x30, 8)) === callerReturn &&
                        pointerKey(field(slot, 0x10, 8)) === publishedKey) return published;
                }
            } catch (error) {
                if (!(error instanceof RangeError)) throw error;
                break;
            }
        }
    }
    throw new RangeError("startup wait frame did not match; pass the observed scheduler VA");
}

function threadSnapshots() {
    const control = host.namespace.Debugger.Utility.Control;
    const lines = control.ExecuteCommand(
        '~*e .printf "STALL_THREAD %p %p %p %p\\n", @$tid, @$teb, @rip, @rsp');
    const threads = [];
    for (const line of lines) {
        const parts = /^\s*STALL_THREAD\s+([0-9a-f`]+)\s+([0-9a-f`]+)\s+([0-9a-f`]+)\s+([0-9a-f`]+)\s*$/i.exec(line);
        if (parts) {
            const [tid, teb, rip, rsp] = parts.slice(1).map(word =>
                host.parseInt64("0x" + word.replace(/`/g, "")));
            threads.push({ tid, teb, rip, rsp });
        }
    }
    if (threads.length === 0) throw new RangeError("unrecognized debugger thread snapshot");
    return threads;
}

function drainOnStack(base, thread, context) {
    const stack = pointerKey(thread.rsp);
    const end = pointerKey(context);
    if (end <= stack || end >= pointerKey(thread.rsp.add(0x10000))) return false;
    const ip = pointerKey(thread.rip);
    let pumpSeen = ip >= pointerKey(base.add(0x037c0640)) && ip < pointerKey(base.add(0x037c092a));
    const drainKeys = drainReturns.map(rva => pointerKey(base.add(rva)));
    const pumpKeys = drainPumpReturns.map(rva => pointerKey(base.add(rva)));
    const wordCount = pointerOffset(end, stack) >>> 3;
    if (wordCount === 0) return false;
    for (const word of read(thread.rsp, wordCount, 8)) {
        const key = pointerKey(word);
        if (pumpSeen && drainKeys.includes(key)) return true;
        if (pumpKeys.includes(key)) pumpSeen = true;
    }
    return false;
}

function startupClaims(base, scheduler, knownDrain) {
    const tlsIndex = field(base, 0x0f621028, 4);
    if (tlsIndex >= 0x1000) throw new RangeError("unrecognized retail TLS index");
    let claims = 0;
    let unavailable = 0;
    let drain = false;
    const schedulerKey = pointerKey(scheduler);
    const seen = new Set();
    for (const thread of threadSnapshots()) {
        try {
            const tlsVector = field(thread.teb, 0x58, 8);
            if (pointerKey(tlsVector) === nullPointer) continue;
            const titleTls = field(tlsVector, 8 * tlsIndex, 8);
            if (pointerKey(titleTls) === nullPointer) continue;
            const row = field(titleTls, 0xef0, 8);
            const rowKey = pointerKey(row);
            if (rowKey === nullPointer || seen.has(rowKey) ||
                pointerKey(field(row, 0x80, 8)) !== schedulerKey) continue;
            const context = field(row, 0xd0, 8);
            if (pointerKey(context) === nullPointer) continue;
            const claim = {
                tid: hex(thread.tid), row: hex(row), rip: hex(thread.rip),
                callback: hex(field(row, 0x50, 8)), hash: hex(field(row, 0xdc, 4)),
                context: hex(context), phase: field(row, 0xe0, 1), state: field(row, 0xf0, 4)
            };
            seen.add(rowKey);
            if (++claims <= 4) log("CLAIM", claim);
            if (knownDrain && !drain) drain = drainOnStack(base, thread, context);
        } catch (error) {
            if (++unavailable <= 4) log("UNAVAILABLE", { scope: "claim TLS or stack", tid: hex(thread.tid), reason: String(error) });
        }
    }
    log("CLAIMS", { count: claims, shown: Math.min(claims, 4), unavailable, knownDrain: drain });
    return drain;
}

function callbackRva(base, address) {
    const key = pointerKey(address);
    if (key < pointerKey(base.add(0x10000)) || key >= pointerKey(base.add(0x08f79000))) return null;
    return hex(pointerOffset(key, pointerKey(base)));
}

function pendingRows(base, scheduler, count, pending) {
    // Stock initializes +F0 at 08AEC713/08AEC7B0 and clears it at
    // 007A61BC before decrementing the wait count at 08ACF0A2.
    // Phase 3 bypasses ordinary counted retirement.
    if (!anchor(base, 0x08aec713, [0xc7, 0x87, 0xf0, 0, 0, 0, 2, 0, 0, 0]) ||
        !anchor(base, 0x007a61b3, [0x80, 0xbf, 0xe0, 0, 0, 0, 3, 0x74, 0x0a]) ||
        !anchor(base, 0x08acf098, [0x41, 0x80, 0xbd, 0xe0, 0, 0, 0, 3, 0x74, 0x09])) {
        throw new RangeError("unrecognized counted startup row layout");
    }
    const hasCallableThunk = anchor(base, callableThunk, [0x48, 0x89, 0xf8, 0x48, 0x89, 0xf7, 0xff, 0x20]);
    const table = field(scheduler, 0x40, 8);
    const rows = read(table, count, 8);
    const schedulerKey = pointerKey(scheduler);
    const thunkKey = pointerKey(base.add(callableThunk));
    const seen = new Set();
    let active = 0;
    let shown = 0;
    let unavailable = 0;
    for (let index = 0; index < rows.length; index++) {
        const row = rows[index];
        try {
            const owner = field(row, 0x80, 8);
            if (pointerKey(owner) !== schedulerKey) {
                throw new RangeError("unexpected row owner " + hex(owner));
            }
            const rowKey = pointerKey(row);
            if (seen.has(rowKey)) throw new RangeError("duplicate scheduler row");
            seen.add(rowKey);
            const state = field(row, 0xf0, 4);
            if (state === 0) continue;
            const phase = field(row, 0xe0, 1);
            if (phase === 3) continue;
            active++;
            if (shown >= maxPendingRows) continue;
            const callback = field(row, 0x50, 8);
            const inner = hasCallableThunk && pointerKey(callback) === thunkKey
                ? field(row, 0x58, 8) : null;
            log("PENDING_ROW", {
                index, row: hex(row), hash: hex(field(row, 0xdc, 4)),
                callback: hex(callback), callbackRva: callbackRva(base, callback),
                callable: inner === null ? null : hex(inner),
                callableRva: inner === null ? null : callbackRva(base, inner),
                dependencies: field(row, 0x70, 2), phase, state,
                context: hex(field(row, 0xd0, 8)), predicateTested: field(row, 0xf7, 1)
            });
            shown++;
        } catch (error) {
            if (++unavailable <= 4) log("UNAVAILABLE", {
                scope: "scheduler row", index, row: hex(row), reason: String(error)
            });
        }
    }
    log("PENDING_ROWS", {
        expected: pending, active, shown, unavailable,
        complete: unavailable === 0 && active === pending && shown === active
    });
}

function completionHeads(owner) {
    const heads = read(owner.add(0x20 + 0x98), 0x1f7 * (0xa0 / 8), 8);
    let count = 0;
    for (let lane = 0; lane < 0x1f7; lane++) {
        const node = heads[lane * (0xa0 / 8)];
        if (pointerKey(node) === nullPointer) continue;
        if (++count <= 12) {
            log("COMPLETION_HEAD", {
                lane, node: hex(node), id: hex(field(node, 0, 4)),
                stage: field(node, 0xa0, 1), next: hex(field(node, 0x80, 8))
            });
        }
    }
    return count;
}

function streamRequest(row, poolOffset, slot, source) {
    log("STREAM_REQUEST", {
        pool: hex(poolOffset), slot, source, row: hex(row), id: hex(field(row, 0, 4)),
        stage: field(row, 0xa0, 1), firstSegments: field(row, 8, 1),
        scratch: hex(field(row, 0x10, 8)), region: hex(field(row, 0x18, 8)),
        address: hex(field(row, 0x20, 8)), bytes: hex(field(row, 0x28, 8)),
        prefix: field(row, 0x8b, 1), field78: hex(field(row, 0x78, 8)),
        backendTag: hex(field(row, 0x8c, 2)), order: hex(field(row, 0x98, 8))
    });
}

function alternatePool(bank, offset) {
    const pool = bank.add(offset);
    const records = field(pool, 0, 8);
    const stride = field(pool, 8, 4);
    const capacity = field(pool, 0xc, 4);
    if (pointerKey(records) === nullPointer && capacity === 0) return;
    if (stride !== 0xa8 || capacity === 0 || capacity > 0x800) {
        throw new RangeError("unrecognized alternate pool at bank+" + hex(offset));
    }
    const bitmap = read(field(pool, 0x30, 8), Math.ceil(capacity / 32), 4);
    let active = 0;
    for (let slot = 0; slot < capacity; slot++) {
        if (((bitmap[slot >>> 5] >>> (slot & 31)) & 1) === 0) continue;
        if (++active > 12) continue;
        streamRequest(records.add(slot * stride), offset, slot, "active bitmap");
    }
    const releases = field(pool, 0x54, 4);
    const allocations = field(pool, 0x64, 4);
    if (active !== 0 || releases !== 0 || allocations !== 0) {
        log("STREAM_BANK", { bank: hex(bank), pool: hex(offset), active, shown: Math.min(active, 12), releases, allocations });
    }
    // The alternate worker keeps separate lists after bitmap admission.
    // Only the primary pool's list layout is established by the saved reads.
    if (offset !== 0x18) return;
    for (const [source, countOffset, count] of [["release", 0x54, releases], ["allocation", 0x64, allocations]]) {
        try {
            if (count === 0) continue;
            if (count > capacity) throw new RangeError("queue count exceeds pool capacity");
            const list = read(field(pool, countOffset + 4, 8), Math.min(count, 4), 8);
            const start = pointerKey(records);
            const end = pointerKey(records.add(capacity * stride));
            for (const row of list) {
                const key = pointerKey(row);
                if (key < start || key >= end) {
                    throw new RangeError("queue row outside alternate pool");
                }
                const delta = pointerOffset(key, start);
                if (delta % stride !== 0) throw new RangeError("unaligned alternate queue row");
                streamRequest(row, offset, delta / stride, source);
            }
        } catch (error) {
            log("UNAVAILABLE", { scope: "alternate queue", source, reason: String(error) });
        }
    }
}

function drainState(base, verifiedDrain) {
    const owner = field(base, 0x0e5665a8, 8);
    const alternate = field(base, 0x0e565d58, 8);
    const tallies = [];
    for (let i = 0; i < 13; i++) tallies.push(field(owner, 0x15f70 + 8 * i, 8));
    const pendingList = field(owner, 0x16848, 8);
    if (!verifiedDrain && pointerKey(pendingList) === nullPointer &&
        tallies.every(value => pointerKey(value) === nullPointer)) return;
    log("STREAM_DRAIN", {
        basis: verifiedDrain ? "verified drain stack" : "outstanding streaming state",
        owner: hex(owner), alternate: hex(alternate), tallies: tallies.map(hex),
        pendingList: hex(pendingList)
    });
    if (pointerKey(alternate) !== nullPointer) {
        for (const offset of [0x18, 0xa8]) {
            try {
                alternatePool(alternate, offset);
            } catch (error) {
                log("UNAVAILABLE", { scope: "alternate pool", offset: hex(offset), reason: String(error) });
            }
        }
    }
    log("COMPLETION_HEADS", { count: completionHeads(owner) });
}

function startupStallSnapshot(owner) {
    try {
        const retail = Array.from(host.currentProcess.Modules).find(
            module => /(?:^|[\\/])retail(?:\.exe)?$/i.test(module.Name));
        if (!retail) throw new RangeError("retail.exe is not mapped");
        const base = retail.BaseAddress;
        if (!anchor(base, waitCall, [0xe8, 0xe6, 0xae, 0x48, 0]) ||
            !anchor(base, waitCaller - 5, [0xe8, 0x2b, 0xf2, 0x63, 4])) {
            throw new RangeError("unrecognized retail startup wait code");
        }
        const scheduler = owner === undefined ? schedulerFromWait(base, host.currentProcess.Threads) :
            host.parseInt64(typeof owner === "string" ? owner.replace(/`/g, "") : "0x" + pointerKey(owner));
        const count = field(scheduler, 0x3c, 4);
        const pending = field(scheduler, 0xb0, 4);
        if (count === 0 || count > 0x100 || pending > count) throw new RangeError("unrecognized startup scheduler");
        const knownDrain = anchor(base, 0x021e1668, [0xe8, 0xd3, 0xef, 0x5d, 1]) &&
            anchor(base, 0x021e18a2, [0xe8, 0x99, 0xed, 0x5d, 1]);
        log("SCHEDULER", { base: hex(base), owner: hex(scheduler), count, pending });
        let drain = false;
        try {
            drain = startupClaims(base, scheduler, knownDrain);
        } catch (error) {
            log("UNAVAILABLE", { scope: "claims", reason: String(error) });
        }
        if (knownDrain) {
            try {
                drainState(base, drain);
            } catch (error) {
                log("UNAVAILABLE", { scope: "streaming state", reason: String(error) });
            }
        }
        try {
            pendingRows(base, scheduler, count, pending);
        } catch (error) {
            log("UNAVAILABLE", { scope: "pending scheduler rows", reason: String(error) });
        }
    } catch (error) {
        log("UNAVAILABLE", { reason: String(error) });
    }
}

function initializeScript() {
    return [new host.functionAlias(startupStallSnapshot, "startupStallSnapshot")];
}
