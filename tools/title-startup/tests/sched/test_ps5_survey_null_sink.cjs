// Exercise the survey null sink against a scripted CDB, without a title or CDB.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const survey = fs.readFileSync(path.join(__dirname, '../../../boot/ps5-survey.js'), 'utf8');

const base = 0x3f0000, ip = base + 0x10000 + 0x2010;
const enabledAddr = 0x7ff800001000, ringAddr = 0x7ff800002000, block = 0x1d000000000;
const w = n => n.toString(16).padStart(16, '0').replace(/^(.{8})/, '$1`');

function run({enabled = 1, producer, regs = {rcx: 0, rdx: 0}, between = [], cell = 0}) {
    const commands = [], events = [], memory = new Map([[enabledAddr, enabled], [ringAddr, 0]]);
    const listing = [
        {ip: ip - 0x10, bytes: producer.bytes, text: producer.text},
        ...between,
        {ip, bytes: '8b4118', text: 'mov     eax,dword ptr [rcx+18h]'},
    ];
    const c = vm.createContext({});
    vm.runInContext(survey, c);
    Object.assign(c, {
        context: () => ({tid: '0x10', teb: 0x2000, rip: ip, rsp: 0x8000, rbp: 0x8100, regs: {}}),
        exception: () => ({code: 0xc0000005, ip, access: 0, fault: '0x18'}),
        image: () => ({base, end: base + 0x10000000, sections: []}),
        codeAddress: () => true,
        stackBounds: () => ({source: 'fixture'}),
        callers: () => ({}),
        rowFor: () => ({status: 'none'}),
        read: (addr, count) => [memory.has(addr) ? memory.get(addr) : cell],
        tryRead: (addr, count) => [memory.has(addr) ? memory.get(addr) : cell],
        log: (tag, fields) => events.push([tag, fields]),
        command: cmd => {
            commands.push(cmd);
            if (cmd.startsWith('.printf "NSINK')) return ['NSINK ' + w(enabledAddr) + ' ' + w(ringAddr)];
            const reg = /^\.printf "REG %p\\n", @(\w+)$/.exec(cmd);
            if (reg) return ['REG ' + w(regs[reg[1]] || 0)];
            if (cmd.startsWith('u ') && cmd.endsWith(' L1')) {
                const at = parseInt(cmd.split(' ')[1], 16);
                const insn = listing.find(l => l.ip === at);
                return insn ? [w(insn.ip) + ' ' + insn.bytes + ' ' + insn.text] : [];
            }
            if (cmd.startsWith('u ')) return ['retail+0x2000:', ...listing.map(l => w(l.ip) + ' ' + l.bytes + ' ' + l.text)];
            if (cmd.startsWith('.fnent')) return ['No function entry'];
            if (cmd.startsWith('.dvalloc')) return ['Allocated 100000 bytes starting at ' + w(block)];
            return [];
        },
    });
    c.ps5Survey(0);
    return {commands, events};
}

// (a) mov rcx,qword ptr [rip+0x1000] -> global cell.
const globalLoad = {bytes: '488b0d00100000', text: 'mov     rcx,qword ptr [retail+0x3000 (00000000`00403007)]'};
const g = run({producer: globalLoad});
const cellA = ip - 0x10 + 7 + 0x1000;
assert.equal(g.events.length, 1);
assert.equal(g.events[0][0], 'SURVEY_NULL_SINK');
assert.equal(g.events[0][1].cellKind, 'global');
assert.equal(g.events[0][1].cell, '0x' + cellA.toString(16));
assert.equal(g.events[0][1].block, '0x' + block.toString(16));
assert.ok(g.commands.includes('eq 0x' + cellA.toString(16) + ' 0x' + block.toString(16)));
assert.ok(g.commands.includes('r rcx=0x' + block.toString(16)));
assert.ok(g.commands.some(cmd => cmd.startsWith('eq 0x' + (ringAddr + 8).toString(16) + ' ')));
assert.ok(g.commands.includes('eq 0x' + ringAddr.toString(16) + ' 0x1'));
assert.equal(g.commands.at(-1), 'r @$t19=1');
assert.ok(!g.commands.some(cmd => cmd.startsWith('r rip=')), 'resume at the same ip');

// (b) mov rcx,qword ptr [rdx+20h] with rdx live and nonzero -> struct field.
const fieldLoad = {bytes: '488b4a20', text: 'mov     rcx,qword ptr [rdx+20h]'};
const f = run({producer: fieldLoad, regs: {rcx: 0, rdx: 0x5000}});
assert.equal(f.events[0][0], 'SURVEY_NULL_SINK');
assert.equal(f.events[0][1].cellKind, 'field');
assert.equal(f.events[0][1].cell, '0x5020');
assert.equal(f.events[0][1].field_base, '0x5000');

// rdx clobbered after the load: not a live field producer -> ordinary AV skip.
const clobbered = run({producer: fieldLoad, regs: {rcx: 0, rdx: 0x5000},
    between: [{ip: ip - 0x8, bytes: '33d2', text: 'xor     edx,edx'}]});
assert.equal(clobbered.events[0][0], 'SURVEY');
assert.equal(clobbered.events[0][1].action, 'skip');

// A jmp between producer and fault breaks the linear dataflow.
const barrier = run({producer: globalLoad, between: [{ip: ip - 0x8, bytes: 'eb00', text: 'jmp     retail+0x2018'}]});
assert.equal(barrier.events[0][0], 'SURVEY');

// Sink disabled -> exactly today's behaviour.
const off = run({enabled: 0, producer: globalLoad});
assert.equal(off.events[0][0], 'SURVEY');
assert.ok(!off.commands.some(cmd => cmd.startsWith('.dvalloc')));

// Cell already holds a foreign pointer -> not sunk.
const held = run({producer: globalLoad, cell: 0x1234});
assert.equal(held.events[0][0], 'SURVEY');
console.log('survey null sink: global and field producers sunk; clobber, barrier, disabled and held cells fall through');
