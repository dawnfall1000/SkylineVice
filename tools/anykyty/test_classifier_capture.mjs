import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import vm from "node:vm";

const script = readFileSync(new URL("./classifier_capture.js", import.meta.url), "utf8");
const base = 0x140000000;
const ctx = 0x900000000;
const owner = 0xa00000000;
const primary = base + 0xe3a6af8;
const fallback = base + 0xe3a6b38;
const entries = 0xb00000000;

// City126 semantic names use the mounted labels. The stock context is
// indexed by the live word, not the number in the label. Pin the low 16
// hash bits for a synthetic 65536-entry table independently of the probe.
// label, hash, bucket, word, index, word address, context byte offset
const rows = [
    ["B619", 0xccde6f6c, 48808, 0xa11, 644, owner + 0x9a, 0x1460],
    ["A623", 0x8c2628f3, 22852, 0xa21, 648, base + 0xb9aaa62, 0x1480],
    ["A624", 0x6f7dc6b0, 33999, 0xa25, 649, base + 0xb9aaa5c, 0x1488],
    ["B627", 0x1138cd9d, 40173, 0xa31, 652, base + 0xb9aaa5e, 0x14a0],
    ["D122", 0xb6b5539d, 25147, 0x24d, 147, owner + 0x7e, 0x3e58],
    ["D124", 0xf937ecb3, 23044, 0x255, 149, null, 0x3e68],
    ["D125", 0x7fe58838, 3550, 0x259, 150, owner + 0x9c, 0x3e70],
];

function fixture() {
    const memory = new Map();
    const log = [];
    const put = (address, size, value) => memory.set(address, {size, value});
    const host = {
        memory: {
            readMemoryValues(address, count, size, signed) {
                assert.equal(count, 1);
                assert.equal(signed, false);
                const cell = memory.get(address);
                if (!cell) throw Error("unmapped address " + address.toString(16));
                assert.equal(cell.size, size, "read width at " + address.toString(16));
                // WinDbg separates the two halves of a 64-bit pointer.
                return [{toString(radix) {
                    assert.equal(radix, 16);
                    return cell.value.toString(16).replace(/(.+)(.{8})$/, "$1`$2");
                }}];
            },
        },
        diagnostics: {debugLog: line => log.push(line)},
        currentThread: {Registers: {User: {rbx: ctx, rip: base + 0x643bdd9}}},
    };
    const api = vm.runInNewContext(script + "\n({readSlots, semantic, classifier})", {host});
    put(base + 0xbe846a8, 8, owner);
    put(owner + 270, 1, 1);
    for (const cls of [0, 1]) {
        put(primary + cls * 16, 4, 65536);
        put(primary + cls * 16 + 8, 8, entries + cls * 0x80000);
        put(fallback + cls * 16, 4, 0);
    }
    const slots = {};
    for (const [label, hash, bucket, id, index, word, offset] of rows) {
        const at = entries + (label.startsWith("D") ? 0x80000 : 0) + bucket * 8;
        put(at, 4, hash);
        put(at + 4, 2, id);
        if (word !== null) put(word, 2, id);
        const record = label === "D122" ? 0 : 0xc00000000 + index * 0x100;
        put(ctx + offset, 8, record);
        slots[label] = {hash, id, index, record};
    }
    return {api, put, memory, log, slots, host};
}

test("City126 uses stock indices for both captures and preserves an explicit null", () => {
    const {api, slots, host, log} = fixture();
    for (const [stage, pc] of [[123, 0x643bdd9], [124, 0x643c53d]]) {
        const expected = {stage, ctx, owner, gate: 1, slots};
        assert.deepEqual(structuredClone(api.readSlots(base, ctx, stage)), expected);
        host.currentThread.Registers.User.rip = base + pc;
        api.classifier(stage);
        assert.deepEqual(log.splice(0), ["SVSLOT " + JSON.stringify(expected) + "\n"]);
    }
});

test("primary collision probes the next bucket before consulting fallback", () => {
    const {api, put} = fixture();
    const at = entries + 48808 * 8;
    put(at, 4, 0x12345678);
    put(at + 4, 2, 0x123);
    put(at + 8, 4, 0xccde6f6c);
    put(at + 12, 2, 0xa11);
    assert.equal(api.semantic(base, 0, 0xccde6f6c), 0xa11);
});

test("D124 uses the class-one fallback after a primary miss", () => {
    const {api, put, slots} = fixture();
    put(entries + 0x80000 + 23044 * 8, 4, 0);
    put(fallback + 16, 4, 8);
    put(fallback + 24, 8, 0xd00000000);
    put(0xd00000000 + 4 * 8, 4, 0xf937ecb3);
    put(0xd00000000 + 4 * 8 + 4, 2, 0x255);
    assert.deepEqual(structuredClone(api.readSlots(base, ctx, 124).slots.D124), slots.D124);
});

test("every independently published word must match even when its index agrees", () => {
    for (const [label, , , id, , word] of rows) {
        if (word === null) continue;
        const {api, put} = fixture();
        put(word, 2, id ^ 1);
        assert.throws(() => api.readSlots(base, ctx, 123), new RegExp("unverified ID " + label));
    }
});

test("missing semantic and unreadable descriptor never masquerade as null records", () => {
    const {api, memory, put, log} = fixture();
    const at = entries + 0x80000 + 23044 * 8;
    put(at, 4, 0);
    assert.throws(() => api.readSlots(base, ctx, 123), /unverified ID D124/);
    put(at, 4, 0xf937ecb3);
    memory.delete(ctx + 0x3e58);
    assert.throws(() => api.readSlots(base, ctx, 123), /unmapped address/);
    api.classifier(123);
    assert.equal(log.length, 1);
    assert.match(log[0], /^SVSLOT_ERROR .*unmapped address/);
});

test("missing entries pointer and invalid semantic capacity are errors", () => {
    const {api, put} = fixture();
    put(primary + 8, 8, 0);
    assert.throws(() => api.readSlots(base, ctx, 123), /missing semantic entries/);
    for (const count of [3, 131072]) {
        put(primary, 4, count);
        assert.throws(() => api.readSlots(base, ctx, 123), /invalid semantic capacity/);
    }
});
