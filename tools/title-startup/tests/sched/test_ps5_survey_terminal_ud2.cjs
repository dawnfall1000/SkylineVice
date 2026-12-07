// Exercise the real ps5Survey handler without launching a title or CDB.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const survey = fs.readFileSync(path.join(__dirname, '../../../boot/ps5-survey.js'), 'utf8');

function run(tail) {
    const ip = 0x104c0ca6;
    const commands = [], events = [];
    const c = vm.createContext({});
    vm.runInContext(survey, c);
    Object.assign(c, {
        context: () => ({tid: '1', teb: '2', rip: ip, rsp: 0x8000, rbp: 0x8100}),
        exception: () => ({code: 0xc000001d, ip}),
        image: () => ({base: 0x3f0000, end: 0x12000000}),
        codeAddress: () => true,
        tryRead: addr => addr === ip ? [0x0f, 0x0b] : tail,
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
console.log('survey: terminal guard stops without changing RIP; ordinary UD2 still skips');
