// Exercise the real ps5Survey handler without launching a title or CDB.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const survey = fs.readFileSync(path.join(__dirname, '../../../boot/ps5-survey.js'), 'utf8');

function run(tail, {opcode = [0x0f, 0x0b], code = 0xc000001d, tag = null, discovery = false} = {}) {
    const ip = 0x104c0ca6;
    const commands = [], events = [];
    const c = vm.createContext({});
    vm.runInContext(survey, c);
    Object.assign(c, {
        context: () => ({tid: '1', teb: '2', rip: ip, rsp: 0x8000, rbp: 0x8100}),
        exception: () => ({code, ip}),
        discoveryMode: () => discovery,
        stubReturn: () => { throw new Error("placement refusal must not stub-return"); },
        image: () => ({base: 0x3f0000, end: 0x12000000}),
        codeAddress: () => true,
        tryRead: addr => addr === ip ? opcode : addr === ip + 2 ? tail : tag,
        stackBounds: () => ({source: 'fixture'}),
        callers: () => ({}),
        rowFor: () => ({status: 'none'}),
        guardMessage: () => null,
        command: cmd => commands.push(cmd),
        log: (tag, fields) => events.push([tag, fields]),
    });
    c.ps5Survey(0);
    return {commands, events};
}

const terminal = run([0xeb, 0xfc]);
assert.equal(terminal.events[0][1].action, 'stop');
assert.equal(terminal.events[1][0], 'SURVEY_STOP');
assert.equal(terminal.events[1][1].reason, 'terminal-ud2');
// Only the lazy discovery-mode probe may run; without the null-sink symbol the stop is unchanged.
assert.deepEqual(terminal.commands.filter(cmd => !cmd.includes('NSINK')), []);
for (const tail of [[0x48, 0x8d], [0xeb, 0xfd], null]) {
    const ordinary = run(tail);
    assert.equal(ordinary.events.length, 1);
    assert.equal(ordinary.events[0][1].action, 'skip');
    assert.deepEqual(ordinary.commands, ['r rip=0x104c0ca8', 'r @$t19=1']);
}
for (const discovery of [false, true]) {
    const int41 = run([0x0f, 0x0b, 0xeb, 0xfc], {opcode: [0xcd, 0x41], code: 0xc0000005, discovery});
    const invalid = run([0xeb, 0xfc], {tag: [0x52, 0x32, 0x35, 0x32], discovery});
    for (const result of [int41, invalid]) {
        assert.equal(result.events[0][1].action, 'stop');
        assert.equal(result.events[1][1].reason, 'row252-placement-refusal');
        assert.deepEqual(result.commands, []);
    }
}
const stock = run([0x4c, 0x8b, 0x3d, 0xfb], {opcode: [0xcd, 0x41], code: 0xc0000005});
assert.equal(stock.events[0][1].action, 'skip');
console.log('survey: row-252 refusal stops in survey and discovery; ordinary UD2 and INT41 still skip');
