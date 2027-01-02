// Lets whole teams work, with a stand-in for the models. Usage: node tests/team.mjs <scratch folder> [name of one test]
// Needs target/debug/ghost-bridge.exe (cargo build -p ghost-bridge), or another one named in GHOST_EXE. Each test has its own Ghost, so they run side by side.
import { spawn, execFileSync } from 'node:child_process';
import { createInterface } from 'node:readline';
import fs from 'node:fs';
import path from 'node:path';
import assert from 'node:assert/strict';
import { serve } from './fake-team.mjs';

const scratch = process.argv[2], only = process.argv[3];
if (!scratch) throw 'Name a scratch folder.';
const root = path.resolve(import.meta.dirname, '..');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const git = (dir, ...a) => execFileSync('git', ['-C', dir, ...a], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();

class Ghost {
  constructor(home, port) { Object.assign(this, { home, port }); }
  async start() {
    this.events = []; this.waits = new Map(); this.n = 0; this.view = undefined;
    this.p = spawn(process.env.GHOST_EXE ?? path.join(root, 'target/debug/ghost-bridge.exe'), { env: { ...process.env, GHOST_HOME: this.home, GHOST_BASE_URL: `http://127.0.0.1:${this.port}`, GHOST_API_KEY: 'test-key', GHOST_QUIET: '1', GHOST_YOUR_BROWSER: 'none' }, stdio: ['pipe', 'pipe', 'inherit'] });
    createInterface({ input: this.p.stdout }).on('line', (l) => {
      let v; try { v = JSON.parse(l); } catch { return; }
      if (v.event === 'ghost') { this.events.push(v.data); if (v.data.kind === 'team') this.view = v.data.view; }
      const w = this.waits.get(v.id); if (w) { this.waits.delete(v.id); v.error !== undefined ? w[1](new Error(v.error)) : w[0](v.ok); }
    });
    return this;
  }
  call(call, args = {}) { const id = ++this.n; return new Promise((ok, no) => { this.waits.set(id, [ok, no]); this.p.stdin.write(JSON.stringify({ id, call, args }) + '\n'); }); }
  team(op, more = {}) { return this.call('team', { op, id: this.id, ...more }); }
  async until(what, f, ms = 60000) {
    const end = Date.now() + ms;
    for (;;) {
      const v = await this.team('get');
      if (f(v)) return v;
      if (Date.now() > end) throw new Error(`Waited too long for: ${what}\n${show(v)}`);
      await sleep(80);
    }
  }
  async stop() { if (this.p.exitCode !== null) return; const gone = new Promise((r) => this.p.once('exit', r)); this.p.stdin.end(); await gone; }
  async kill() { const gone = new Promise((r) => this.p.once('exit', r)); this.p.kill(); await gone; }
}
const show = (v) => `${v.state} ${v.note}\n${v.tasks.map((t) => `#${t.id} ${t.state} ${v.members.find((m) => m.id === t.owner)?.name ?? ''} ${t.note}`).join('\n')}\n${v.members.map((m) => `${m.name}: ${m.state} ${m.doing}`).join('\n')}`;
const task = (v, id) => v.tasks.find((t) => t.id === id);
const who = (v, name) => v.members.find((m) => m.name === name);
const goal = (said, plan) => `${said}\n\nPLAN\n${JSON.stringify(plan)}\nEND`;
const job = (id, does, more = {}) => ({ id, title: `Part ${id}`, detail: `Make part ${id}.\ndo: ${JSON.stringify(does)}`, ...more });

let port = +(process.env.PORT ?? 8230);
async function fresh(name, { repo = true } = {}) {
  const base = path.join(scratch, 'team', name), project = path.join(base, 'tide clock');
  fs.rmSync(base, { recursive: true, force: true }); fs.mkdirSync(project, { recursive: true });
  fs.writeFileSync(path.join(project, 'notes.txt'), 'hello from notes\n');
  if (repo) {
    git(project, 'init', '-q', '-b', 'main');
    for (const [k, v] of [['user.name', 'Test'], ['user.email', 'test@example.invalid'], ['core.autocrlf', 'false'], ['commit.gpgsign', 'false']]) git(project, 'config', k, v);
    git(project, 'add', '.'); git(project, 'commit', '-qm', 'Start');
  }
  const home = path.join(base, 'home'); fs.mkdirSync(home);
  fs.writeFileSync(path.join(home, 'settings.json'), JSON.stringify({ notify: false }));
  const mine = ++port, fake = await serve(mine);
  return { project, home, fake, ghost: await new Ghost(home, mine).start() };
}
const read = (project, f) => fs.readFileSync(path.join(project, f), 'utf8').replaceAll('\r', '').trim();
function clean(x, v) {
  assert.deepEqual(x.fake.problems, []);
  assert.equal(git(x.project, 'status', '--porcelain'), '', 'nothing is left lying around');
  assert.equal(git(x.project, 'for-each-ref', 'refs/ghost'), '', 'no names of states are left');
  assert.deepEqual(fs.readdirSync(path.join(x.home, 'copies')), [], 'the copies are gone');
  assert.equal(git(x.project, 'branch', '--list', 'ghost*'), '', 'and their branches');
}

const tests = {
  // Order, work side by side, one sent back, one stuck, two that change the same line, a message, and everything in the project at the end.
  async together() {
    const x = await fresh('together'), { ghost: g, project } = x;
    g.id = await g.team('new', { team: { project, goal: goal('Build a tide clock.', {
      board: { rules: 'Times are written as 14:20.', final: 'Both dials are there.', tasks: [
        job(1, [['write', 'format.txt', 'HH:MM']]),
        job(2, [['write', 'same.txt', 'from two'], ['wait', 900], ['tell', 'all', 'The dial is round.']], { needs: [1] }),
        job(3, [['write', 'same.txt', 'from three'], ['wait', 900]], { needs: [1] }),
        job(4, [['write', 'four.txt', 'four']], { needs: [1] }),
        job(5, [['stuck', 'Nobody told me the harbour.']], { needs: [4] }),
        job(6, [['idle'], ['write', 'six.txt', 'six']], { needs: [2, 3, 5] }),
      ] }, back: [4], help: { 5: 'The harbour is Cuxhaven.\ndo: [["write", "harbour.txt", "Cuxhaven"]]' } }), agents: [{ name: 'Mia' }, { name: 'Leo', about: 'Knows dials' }, {}] } });
    let v = await g.until('the plan', (v) => v.tasks.length === 6);
    assert.deepEqual([v.git, v.name, v.members.map((m) => m.name)], [true, 'Build a tide clock', ['Orchestrator', 'Mia', 'Leo', 'Ada']]);
    assert.deepEqual([task(v, 2).state, v.last.state], ['waiting', 'waiting']);
    let side = 0, seen = new Set();
    v = await g.until('the end', (v) => { side = Math.max(side, v.tasks.filter((t) => t.state === 'working').length); v.members.forEach((m) => m.doing && seen.add(m.doing)); return v.state === 'done'; });
    assert.ok(side >= 3, `three at the same time, not ${side}`);
    assert.ok([...seen].some((s) => s.startsWith('Writes ')) , [...seen].join());
    assert.deepEqual(v.tasks.map((t) => t.state), Array(6).fill('done'));
    assert.deepEqual([task(v, 4).tries, task(v, 5).tries], [2, 2]);
    assert.deepEqual(['format.txt', 'same.txt', 'four.txt', 'better.txt', 'harbour.txt', 'six.txt'].map((f) => read(project, f)), ['HH:MM', 'both together', 'four', 'better', 'Cuxhaven', 'six']);
    assert.deepEqual(git(project, 'log', '--format=%s %P').split('\n').map((l) => l.split(' ').length), [3, 3, 3, 3, 3, 3, 1], 'one commit for each task, in a row');
    assert.deepEqual([v.landed.commits, v.landed.into, v.report.startsWith('All parts')], [6, 'main', true]);
    assert.ok(v.cost > 0.2 && v.ms > 0);
    for (const k of ['give', 'done', 'take', 'back', 'stuck', 'say', 'end']) assert.ok(v.posts.some((p) => p.kind === k), k);
    // What the next one needs to know came with its task.
    const six = x.fake.log.find((l) => l.fresh.includes('Your task is #6'));
    assert.ok(six.fresh.includes('### #5 Part 5') && six.fresh.includes('Times are written as 14:20') && six.fresh.includes('Project folder:'));
    assert.ok(x.fake.log.some((l) => l.who !== 'Orchestrator' && l.fresh.includes('writes to everybody: The dial is round.')));
    await sleep(1500);
    clean(x);
    // Members aren't among the sessions, and the chat of each can be read.
    assert.deepEqual(await g.call('sessions'), []);
    assert.ok((await g.call('open_session', { id: who(v, 'Mia').id })).entries.length > 5);
    // One task as the window opens it.
    const four = await g.team('task', { task: 4 });
    assert.ok(four.patch.includes('+four') && four.patch.includes('+better') && four.task.report.includes('task 4'));
    await g.team('delete');
    assert.deepEqual([await g.team('list'), fs.readdirSync(path.join(x.home, 'sessions')), fs.readdirSync(path.join(x.home, 'teams'))], [[], [], []]);
    return x;
  },

  // Ghost itself runs the user's check: on every task, one after the other, and on the whole at the end. And what Git ignores can be used where it is.
  async check() {
    const x = await fresh('check'), { ghost: g, project } = x, base = path.dirname(project);
    fs.writeFileSync(path.join(project, 'check.ps1'), `$runs = Join-Path $env:GHOST_PROJECT '../runs.txt'
Add-Content $runs "begin $PWD"
Start-Sleep -Milliseconds 700
'left behind' > left.txt
if (Test-Path two.txt) { if ((Get-Content two.txt) -ne 'good') { Add-Content $runs 'end'; 'two.txt must be good'; exit 3 } }
$whole = Join-Path $env:GHOST_PROJECT '../whole.txt'
if ((Test-Path one.txt) -and (Test-Path two.txt) -and (Test-Path three.txt)) { Add-Content $whole 'x'; if (@(Get-Content $whole).Count -eq 2) { Add-Content $runs 'end'; 'the glue is missing'; exit 1 } }
Add-Content $runs 'end'
'all good'
`);
    fs.writeFileSync(path.join(project, '.gitignore'), '/machine/\n');
    fs.mkdirSync(path.join(project, 'machine')); fs.writeFileSync(path.join(project, 'machine/disk.img'), 'the large disk');
    git(project, 'add', '.'); git(project, 'commit', '-qm', 'A check');
    const two = job(2, [['write', 'two.txt', 'bad']]);
    two.detail += '\nrepair: [["write", "two.txt", "good"]]';
    g.id = await g.team('new', { team: { project, check: ' ./check.ps1 ', goal: goal('A clock that works.', { board: { tasks: [
      job(1, [['run', 'Get-Content "$env:GHOST_PROJECT/machine/disk.img"', 'Look at the disk'], ['write', 'one.txt', 'one']]), two,
      job(3, [['write', 'three.txt', 'three']], { needs: [1, 2] }),
    ] } }), agents: [{ name: 'Mia' }, { name: 'Leo' }] } });
    const seen = new Set();
    let v = await g.until('the end', (v) => { v.members.forEach((m) => m.doing && seen.add(m.doing)); return v.state === 'done'; });
    assert.equal(v.check, './check.ps1');
    assert.deepEqual(['one.txt', 'two.txt', 'three.txt', 'glue.txt'].map((f) => read(project, f)), ['one', 'good', 'three', 'glue']);
    assert.ok(!fs.existsSync(path.join(project, 'left.txt')), 'what the check leaves stays out of the project');
    assert.ok(!git(project, 'log', '--name-only', '--format=').includes('left.txt'));
    const runs = fs.readFileSync(path.join(base, 'runs.txt'), 'utf8').trim().split(/\r?\n/);
    assert.equal(runs.length, 12, 'two for the one that failed, one for each of the others, two at the end: ' + runs);
    runs.forEach((r, i) => assert.ok(r.startsWith(i % 2 ? 'end' : 'begin'), 'never two at once: ' + runs));
    assert.ok(runs.every((r) => r !== `begin ${project}`), 'not in the original folder');
    assert.ok(seen.has("Runs the team's check"), [...seen].join());
    const heard = (who, t) => x.fake.log.some((l) => (l.who === 'Orchestrator') === (who === 'lead') && l.fresh.includes(t));
    assert.ok(heard('agent', 'ended with exit code 3') && heard('agent', 'two.txt must be good') && heard('agent', 'the large disk') && heard('agent', "## The team's check"));
    assert.ok(heard('lead', "The team's check passed on it.") && heard('lead', 'the glue is missing') && heard('lead', "## The team's check"));
    // Changed while it runs, or taken away.
    await g.team('set', { check: 'exit 0' });
    assert.equal((await g.team('get')).check, 'exit 0');
    await g.team('set', { check: '' });
    await g.team('set', { name: 'Clock' });
    assert.equal((await g.team('get')).check, '');
    await sleep(1500);
    clean(x);
    return x;
  },

  // The user changes the team, the board and the goal while it runs.
  async changes() {
    const x = await fresh('changes'), { ghost: g, project } = x;
    g.id = await g.team('new', { team: { project, name: 'Clock', goal: goal('A clock.', { board: { tasks: [
      job(1, [['write', 'half.txt', 'half'], ['wait', 1500], ['wait', 1500], ['write', 'one.txt', 'one']]),
      job(2, [['wait', 2500], ['write', 'two.txt', 'two']]),
      job(3, [['write', 'three.txt', 'three']], { needs: [1, 2] }),
    ] } }), agents: [{ name: 'Mia' }, { name: 'Leo' }] } });
    let v = await g.until('both work', (v) => v.tasks.filter((t) => t.state === 'working').length === 2);
    const mia = who(v, 'Mia').id, leo = who(v, 'Leo').id, has = task(v, 1).owner;
    await g.until('the first half', () => x.fake.log.some((l) => JSON.stringify(l.r).includes('half') && l.r.calls?.[0].name === 'write'));
    await sleep(300);
    // The one with the half-finished task goes. What it did stays.
    await g.team('remove', { member: has });
    v = await g.until('it left', (v) => v.members.length === 2);
    const added = await g.team('add', { agents: [{ name: 'Zoe', about: 'Quick' }, {}] });
    assert.equal(added, null);
    await g.team('set_task', { title: 'Part 4', detail: 'do: [["write", "four.txt", "four"]]' });
    await assert.rejects(g.team('set_task', { task: 3, needs: [3, 9] }), /#9, which isn't on the board/);
    await assert.rejects(g.team('add', { agents: [{ name: 'zoe' }] }), /already somebody called zoe/);
    await g.team('set', { rules: 'Say it in German.' });
    v = await g.until('the end', (v) => v.state === 'done');
    assert.deepEqual(['half.txt', 'one.txt', 'two.txt', 'three.txt', 'four.txt'].map((f) => read(project, f)), ['half', 'one', 'two', 'three', 'four']);
    assert.notEqual(task(v, 1).owner, has);
    const second = x.fake.log.filter((l) => l.fresh.includes('Your task is #1:'));
    assert.equal(second.length, 2);
    assert.ok(/began this task and left the team/.test(second[1].fresh) && second[1].fresh.includes('The first half is written'), second[1].fresh.slice(0, 900));
    const leads = x.fake.log.filter((l) => l.who === 'Orchestrator').map((l) => l.fresh).join('\n');
    assert.ok(leads.includes('out of the team') && leads.includes('added Zoe (Quick)') && leads.includes('put a new task on the board: #4') && leads.includes('Say it in German'));
    await sleep(1500);
    clean(x);
    // A finished team goes on when there is something new.
    await g.team('set_task', { title: 'Part 5', detail: 'do: [["write", "five.txt", "five"]]' });
    v = await g.until('the second end', (v) => v.state === 'done' && v.tasks.length === 5);
    assert.deepEqual([read(project, 'five.txt'), v.landed.commits], ['five', 1]);
    await sleep(1500);
    clean(x);
    return x;
  },

  // Ghost is closed in the middle, and the provider fails for a moment. Nothing is lost.
  async again() {
    const x = await fresh('again'), { ghost: g, project } = x;
    const id = g.id = await g.team('new', { team: { project, goal: goal('Long work.', { board: { tasks: [
      job(1, [['write', 'one.txt', 'one'], ['wait', 1500], ['write', 'more.txt', 'more']]), job(2, [['write', 'two.txt', 'two']], { needs: [1] }),
    ] } }), agents: [{ name: 'Mia' }], limit: 5 } });
    await g.until('the work', (v) => task(v, 1)?.state === 'working' && x.fake.log.some((l) => l.fresh.includes('Created one.txt')));
    await g.kill();
    await g.start();
    let v = await g.team('get');
    assert.deepEqual([v.state, v.note, task(v, 1).state, who(v, 'Mia').state], ['paused', 'Ghost was closed while the team worked.', 'working', 'idle']);
    await sleep(700);
    assert.ok(!who(await g.team('get'), 'Mia').running, 'nobody works before the user says so');
    await g.team('set', { limit: 0.01 });
    await assert.rejects(g.team('go'), /Raise the limit first/);
    await g.team('set', { limit: 0 });
    await g.team('go');
    v = await g.until('the end', (v) => v.state === 'done');
    assert.ok(x.fake.log.some((l) => l.who === 'Mia' && l.fresh.includes('may not have happened, so check')));
    assert.deepEqual(['one.txt', 'more.txt', 'two.txt'].map((f) => read(project, f)), ['one', 'more', 'two']);
    assert.equal(task(v, 1).tries, 1);
    await sleep(1500);
    clean(x);
    return x;
  },

  // Pausing, a spending limit, and a member the user stops themselves.
  async pausing() {
    const x = await fresh('pausing'), { ghost: g, project } = x;
    g.id = await g.team('new', { team: { project, goal: goal('Slow work.', { board: { tasks: [
      job(1, [['wait', 800], ['wait', 800], ['wait', 800], ['write', 'one.txt', 'one']]), job(2, [['wait', 800], ['wait', 800], ['wait', 800], ['write', 'two.txt', 'two']]),
    ] } }), agents: [{ name: 'Mia' }, { name: 'Leo' }] } });
    let v = await g.until('both work', (v) => v.tasks.filter((t) => t.state === 'working').length === 2);
    await g.team('pause');
    v = await g.until('everybody rests', (v) => v.members.every((m) => !m.running));
    assert.deepEqual([v.state, v.note, v.tasks.map((t) => t.state)], ['paused', 'You paused the team.', ['working', 'working']]);
    await sleep(600);
    assert.ok((await g.team('get')).members.every((m) => !m.running));
    await g.team('go');
    v = await g.until('both again', (v) => v.members.filter((m) => m.running && !m.lead).length === 2);
    await g.call('stop', { id: who(v, 'Leo').id });
    v = await g.until('Leo waits', (v) => who(v, 'Leo').state === 'held');
    v = await g.until('Mia is done', (v) => task(v, 1).state === 'done');
    await sleep(600);
    v = await g.team('get');
    assert.deepEqual([v.state, task(v, 2).state, who(v, 'Leo').state, who(v, 'Orchestrator').running], ['working', 'working', 'held', false], 'the others don\'t go round in circles');
    await g.team('set', { limit: v.cost + 0.005 });
    await g.team('resume', { member: who(v, 'Leo').id });
    v = await g.until('the limit', (v) => v.state === 'paused' && v.members.every((m) => !m.running));
    assert.match(v.note, /reached your spending limit/);
    assert.ok(g.events.some((e) => e.kind === 'told' && e.title.includes('needs you')));
    await g.team('set', { limit: 0 });
    await g.team('go');
    await g.until('the end', (v) => v.state === 'done');
    assert.deepEqual(['one.txt', 'two.txt'].map((f) => read(project, f)), ['one', 'two']);
    await sleep(1500);
    clean(x);
    return x;
  },

  // The user changed the same line meanwhile, first without a commit, then with one.
  async yours() {
    const x = await fresh('yours'), { ghost: g, project } = x;
    g.id = await g.team('new', { team: { project, goal: goal('New notes.', { board: { tasks: [job(1, [['write', 'notes.txt', 'from the team'], ['write', 'one.txt', 'one']])] } }), agents: [{ name: 'Mia' }] } });
    await g.until('the plan', (v) => v.tasks.length === 1);
    fs.writeFileSync(path.join(project, 'notes.txt'), 'from you\n');
    let v = await g.until('the question', (v) => v.state === 'asking');
    assert.deepEqual([v.ask.title, v.ask.options.map((o) => o[0])], ['The result can’t come into your project yet', ['again', 'keep']]);
    assert.match(v.ask.text, /notes\.txt/);
    assert.equal(read(project, 'notes.txt'), 'from you', 'nothing of theirs was touched');
    git(project, 'commit', '-qam', 'Mine');
    await g.team('answer', { choice: 'again' });
    v = await g.until('the other question', (v) => v.state === 'asking');
    assert.deepEqual([v.ask.title, v.ask.options.map((o) => o[0])], ['You changed the same lines', ['join', 'keep']]);
    await g.team('answer', { choice: 'join' });
    v = await g.until('the end', (v) => v.state === 'done');
    assert.deepEqual([read(project, 'notes.txt'), read(project, 'one.txt')], ["yours and the team's", 'one']);
    assert.ok(git(project, 'log', '--format=%s').includes('Mine'));
    await sleep(1500);
    clean(x);
    return x;
  },

  // Without Git they share the folder, and a file belongs to the task that changed it first.
  async shared() {
    const x = await fresh('shared', { repo: false }), { ghost: g, project } = x;
    assert.deepEqual(await g.team('place', { project }), { git: false, loose: 0 });
    g.id = await g.team('new', { team: { project, goal: goal('One folder.', { board: { tasks: [
      job(1, [['write', 'same.txt', 'first'], ['wait', 1200]]), job(2, [['wait', 400], ['write', 'same.txt', 'second'], ['write', 'two.txt', 'two']]), job(3, [['write', 'same.txt', 'third']], { needs: [1, 2] }),
    ] } }), agents: [{ name: 'Mia' }, { name: 'Leo' }] } });
    let v = await g.until('the end', (v) => v.state === 'done');
    assert.equal(v.git, false);
    assert.deepEqual([read(project, 'same.txt'), read(project, 'two.txt')], ['third', 'two']);
    assert.ok(x.fake.log.some((l) => /This file belongs to #1 of (Mia|Leo)/.test(l.fresh)), 'the second one was told whose file it is');
    assert.deepEqual(x.fake.problems, []);
    return x;
  },

  // The provider fails for a while: everybody rests and goes on.
  async outage() {
    const x = await fresh('outage'), { ghost: g, project } = x;
    g.id = await g.team('new', { team: { project, goal: goal('Work.', { board: { tasks: [job(1, [['wait', 500], ['wait', 500], ['write', 'one.txt', 'one']])] } }), agents: [{ name: 'Mia' }] } });
    await g.until('the work', (v) => task(v, 1)?.state === 'working' && who(v, 'Mia').running);
    x.fake.fail(1);
    let v = await g.until('it rests', (v) => who(v, 'Mia').state === 'rest');
    assert.match(who(v, 'Mia').doing, /out of order/);
    v = await g.until('the end', (v) => v.state === 'done', 50000);
    assert.equal(read(project, 'one.txt'), 'one');
    await sleep(1500);
    clean(x);
    return x;
  },
};

const all = Object.entries(tests).filter(([n]) => !only || n === only);
const results = await Promise.all(all.map(async ([n, f]) => {
  const from = Date.now();
  let x;
  try { x = await f(); await x.ghost.stop(); x.fake.close(); return `ok      ${n} (${((Date.now() - from) / 1000).toFixed(1)} s)`; } catch (e) { return `FAILED  ${n}: ${e.stack}`; }
}));
console.log(results.join('\n'));
process.exit(results.some((r) => r.startsWith('FAILED')) ? 1 : 0);
