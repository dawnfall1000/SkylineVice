"use strict";

function readValue(addr, size) {
    const value = host.memory.readMemoryValues(addr, 1, size, false)[0];
    const n = parseInt(value.toString(16).replace(/`/g, ""), 16);
    if (!Number.isSafeInteger(n) || n < 0) throw Error("invalid pointer or integer");
    return n;
}

// Lookup follows 0299ADE0 in the running title, including the fallback table.
function semantic(base, cls, hash) {
    let h = hash;
    h = Math.imul(h ^ (h >>> 16), 0x85ebca6b);
    h = Math.imul(h ^ (h >>> 13), 0xc2b2ae35);
    h = (h ^ (h >>> 16)) >>> 0;
    for (const va of [0xe3a6af8, 0xe3a6b38]) {
        const table = base + va + cls * 16;
        const count = readValue(table, 4);
        if (!count) continue;
        if ((count & (count - 1)) || count > 65536) throw Error("invalid semantic capacity");
        const entries = readValue(table + 8, 8);
        if (!entries) throw Error("missing semantic entries");
        for (let i = 0; i < count; ++i) {
            const at = entries + 8 * ((h + i) & (count - 1));
            const key = readValue(at, 4);
            if (!key) break;
            if (key === hash) return readValue(at + 4, 2);
        }
    }
    return 0;
}

function readSlots(base, ctx, stage) {
    const owner = readValue(base + 0xbe846a8, 8);
    if (!ctx || !owner) throw Error("missing classifier owner or context");
    const gate = readValue(owner + 270, 1);
    const slots = {};
    for (const [label, hash, word] of [
        ["B619", 0xccde6f6c, owner + 0x9a],
        ["A623", 0x8c2628f3, base + 0xb9aaa62],
        ["A624", 0x6f7dc6b0, base + 0xb9aaa5c],
        ["B627", 0x1138cd9d, base + 0xb9aaa5e],
        ["D122", 0xb6b5539d, owner + 0x7e],
        ["D124", 0xf937ecb3, null],
        ["D125", 0x7fe58838, owner + 0x9c],
    ]) {
        const cls = label[0] === "D" ? 1 : 0;
        const id = semantic(base, cls, hash);
        if (!id || (word !== null && readValue(word, 2) !== id)) throw Error("unverified ID " + label);
        const index = id >>> 2;
        const record = readValue(ctx + (cls ? 0x39c0 : 0x40) + index * 8, 8);
        slots[label] = {hash, id, index, record};
    }
    return {stage, ctx, owner, gate, slots};
}

function classifier(stage) {
    try {
        const regs = host.currentThread.Registers.User;
        const pc = parseInt(regs.rip.toString(16).replace(/`/g, ""), 16);
        const ctx = parseInt(regs.rbx.toString(16).replace(/`/g, ""), 16);
        const base = pc - (stage === 123 ? 0x643bdd9 : 0x643c53d);
        const result = readSlots(base, ctx, stage);
        host.diagnostics.debugLog("SVSLOT " + JSON.stringify(result) + "\n");
    } catch (e) {
        host.diagnostics.debugLog("SVSLOT_ERROR " + String(e) + "\n");
    }
}
function initializeScript() {
    return [new host.functionAlias(classifier, "svClassifier")];
}
