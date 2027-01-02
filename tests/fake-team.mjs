// A stand-in for the models of a whole team. The orchestrator plans what the goal asks for, looks at what comes in and accepts it.
// An agent does what its task tells it: `do: [["write", "a.txt", "text"], ["wait", 300], ["tell", "Leo", "hello"]]`.
// Plans are written in the goal as JSON between the lines "PLAN" and "END", or in the file PLAN when it is started by itself.
import http from 'node:http';
import { readFileSync } from 'node:fs';

const text = (c) => typeof c === 'string' ? c : (c ?? []).filter((p) => p.type === 'text').map((p) => p.text).join('\n');
const call = (name, args) => ({ name, args: JSON.stringify(args) });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export function serve(port, { pace = 0, slow = 0, plan } = {}) {
  const problems = [], minds = new Map(), last = new Map(), log = [];
  let broken = 0;
  const complain = (m) => problems.push(m);

  function lead(mind, fresh, all) {
    const say = (s, ...calls) => ({ say: s, calls: calls.length ? calls : undefined });
    mind.check ??= new Set(); mind.looked ??= new Set(); mind.back ??= new Set(); mind.fixed ??= new Set();
    const goal = all.match(/PLAN\n([\s\S]*?)\nEND/)?.[1];
    if (goal) mind.plan = JSON.parse(goal); else mind.plan ??= plan;
    for (const x of fresh.matchAll(/#(\d+) "[^"]*" is ready for your check/g)) mind.check.add(+x[1]);
    for (const x of fresh.matchAll(/^#(\d+) .*\(waits for your check/gm)) mind.check.add(+x[1]);
    for (const x of fresh.matchAll(/#(\d+) "[^"]*" is stuck/g)) mind.help = +x[1];
    for (const x of fresh.matchAll(/This held up #(\d+)/g)) mind.help = +x[1];
    if (/this is the final check|final check isn't finished/.test(fresh)) mind.final = true;
    if (/newest version was merged into your folder/.test(fresh) && !/Not saved yet/.test(fresh)) { mind.final = true; mind.join = /- (\S+)\n/.exec(fresh)?.[1]; }
    if (!mind.planned) {
      mind.planned = true;
      if (!/Plan the work now/.test(fresh)) complain('the orchestrator begins without being asked to plan');
      return { think: 'I look at what belongs together and what can run at the same time.', ...say("I'll put the work on the board.", call('team', { action: 'plan', ...mind.plan.board })) };
    }
    // One stage after the other. `boards` holds the tasks of each.
    if (mind.plan.boards) {
      const next = () => { mind.at = (mind.at ?? 0) + 1; mind.final = false; const b = mind.plan.boards[mind.at]; if (!b) complain(`no tasks for stage ${mind.at + 1}`); return say('Now the next stage.', call('team', { action: 'plan', ...b })); };
      if (/The user looks at this stage/.test(fresh)) { mind.looks = true; return say('This stage can be tried now.'); }
      if (mind.looks && /Go on leading the team/.test(fresh)) { mind.looks = false; return next(); }
      if (/Go on right away: look at what the next stage needs/.test(fresh)) return next();
      if (/check the stage now/.test(fresh)) mind.final = true;
      if (/Not saved yet/.test(fresh)) { mind.final = true; mind.join = /- (\S+)\n/.exec(fresh)?.[1]; }
    }
    if ((mind.sets ?? 0) < (mind.plan.sets?.length ?? 0)) { mind.sets = (mind.sets ?? 0) + 1; return say('I adapt the team.', call('team', { action: 'set', ...mind.plan.sets[mind.sets - 1] })); }
    if (mind.plan.need && !mind.asked) { mind.asked = true; return say('The user has to do this.', call('team', { action: 'need', ...mind.plan.need })); }
    // The check of the whole failed, so something small is missing that no task had.
    if (/Not finished yet: the team's check/.test(fresh)) { mind.final = true; return say('The check still misses something.', call('write', { path: 'glue.txt', content: 'glue\n' })); }
    if (mind.join) {
      const f = mind.join; mind.join = undefined; mind.joining = f;
      return say('Both sides changed this file.', call('read', { path: f }));
    }
    if (mind.joining) { const f = mind.joining; mind.joining = undefined; return say('Now both are in.', call('write', { path: f, content: 'yours and the team\'s\n' })); }
    if (mind.help && !mind.fixed.has(mind.help)) {
      const id = mind.help; mind.fixed.add(id); mind.help = undefined;
      return say('That needs another way.', call('team', { action: 'plan', tasks: [{ id, detail: mind.plan.help?.[id] ?? 'do: [["write", "help.txt", "helped"]]' }] }));
    }
    const look = [...mind.check].find((n) => !mind.looked.has(n));
    if (look) { mind.looked.add(look); return say(`Checking #${look}.`, call('team', { action: 'look', task: look })); }
    const ok = [...mind.check][0];
    if (ok) {
      mind.check.delete(ok); mind.looked.delete(ok);
      if (mind.plan.back?.includes(ok) && !mind.back.has(ok)) { mind.back.add(ok); return say('One thing is missing.', call('team', { action: 'back', task: ok, text: 'do: [["write", "better.txt", "better"]]' })); }
      return say('This does what it should.', call('team', { action: 'accept', task: ok }));
    }
    if (mind.final) { mind.final = false; return say('Everything is there. I tested it as a whole.', call('team', { action: 'finish', report: 'All parts are finished and work together. I opened it and tried each of them.' })); }
    return say(/finished\. .* End your message/.test(fresh) ? 'The team is done: everything works together now.' : 'The agents have what they need.');
  }

  function agent(mind, fresh) {
    const task = [...fresh.matchAll(/Your task is #(\d+): .*\n/g)].at(-1);
    if (task) {
      mind.task = +task[1];
      const steps = [...fresh.slice(task.index).matchAll(/^do: (\[\[.*\]\])$/gm)].map((x) => JSON.parse(x[1]));
      // Sent back: only what is missing. Otherwise all of it.
      mind.steps = /don't do it again/.test(fresh) ? [] : [...(/sent it back/.test(fresh) ? steps[1] ?? steps[0] : steps[0] ?? [])];
      // The user did what it needed them for: on from there.
      if (/began this task and then needed the user/.test(fresh)) mind.steps = mind.steps.slice(mind.steps.findIndex((s) => s[0] === 'need') + 1);
      mind.both = [...fresh.matchAll(/hold conflict marks[^\n]*\n((?:- .*\n?)+)/g)].flatMap((x) => [...x[1].matchAll(/- (.*)/g)].map((y) => y[1]));
      mind.notes = fresh;
      mind.repair = [...fresh.slice(task.index).matchAll(/^repair: (\[\[.*\]\])$/gm)].map((x) => JSON.parse(x[1]))[0];
    }
    if (/Not handed in yet: the team's check/.test(fresh)) { if (!fresh.includes('must be good')) complain('the agent was not told what failed: ' + fresh); mind.steps = [...(mind.repair ?? [])]; }
    const both = [...fresh.matchAll(/now hold conflict marks:\n((?:- .*\n?)+)/g)].flatMap((x) => [...x[1].matchAll(/- (.*)/g)].map((y) => y[1]));
    if (both.length) mind.both = both;
    if (mind.both?.length) { const f = mind.both.shift(); mind.solve = f; return { think: 'Two versions of the same lines.', say: 'I bring both together.', calls: [call('read', { path: f })] }; }
    if (mind.solve) { const f = mind.solve; mind.solve = undefined; return { calls: [call('write', { path: f, content: 'both together\n' })] }; }
    if (/taken? .{0,20}off the board/.test(fresh)) { mind.task = undefined; return { say: 'Then I stop here.' }; }
    if (/wants you to stop soon/.test(fresh)) return { say: 'I stopped in the middle. The first half is written.' };
    if (!mind.task) return { say: 'Fine.' };
    const s = mind.steps?.shift();
    if (s?.[0] === 'write') { mind.steps.unshift(['put', s[1], s[2]]); return { think: `I need ${s[1]} for this. Let me see what is there.`, calls: [call('read', { path: s[1] })] }; }
    if (s?.[0] === 'put') return { say: 'Now I write it.', calls: [call('write', { path: s[1], content: s[2] + '\n' })] };
    if (s?.[0] === 'wait') return { wait: s[1], think: 'This takes some thought.', calls: [call('glob', { pattern: '*.txt' })] };
    if (s?.[0] === 'tell') return { calls: [call('team', { action: 'tell', to: s[1], text: s[2], answer: !!s[3] })] };
    if (s?.[0] === 'stuck') return { calls: [call('team', { action: 'stuck', text: s[1] })] };
    if (s?.[0] === 'need') return { calls: [call('team', { action: 'need', text: s[1], wait: !!s[2] })] };
    if (s?.[0] === 'run') return { calls: [call('shell', { command: s[1], about: s[2] })] };
    if (s?.[0] === 'idle') return { say: 'I think that was all.' };
    return { say: 'Done and checked.', calls: [call('team', { action: 'done', report: mind.steps?.report ?? `The part of task ${mind.task} is there. I ran it and looked at the result; nothing is open.` })] };
  }

  const server = http.createServer((req, res) => {
    if (req.url.startsWith('/models')) return void res.end(JSON.stringify({ data: [] }));
    if (!req.url.includes('completions')) return void res.writeHead(404).end('{}');
    let body = '';
    req.setEncoding('utf8').on('data', (d) => (body += d)).on('end', async () => {
      const q = JSON.parse(body), m = q.messages, session = req.headers['x-opencode-session'], system = text(m[0].content);
      if (broken > 0) { broken--; return void res.writeHead(400, { 'content-type': 'application/json' }).end('{"error":{"message":"out of order for a moment"}}'); }
      const mind = minds.get(session) ?? minds.set(session, {}).get(session);
      const at = m.findLastIndex((x) => x.role === 'assistant');
      const fresh = m.slice(at + 1).map((x) => text(x.content)).join('\n'), all = m.slice(1).map((x) => text(x.content)).join('\n');
      const leads = system.includes('# Your role: you lead a team'), name = system.match(/# Your role: (.+), an agent in a team/)?.[1];
      const tools = (q.tools ?? []).map((t) => t.function.name);
      if (!leads && !name) complain('somebody without a role: ' + system.slice(0, 80));
      if (!tools.includes('team') || tools.includes('finish') || leads && tools.includes('plan') || !leads && tools.includes('ask')) complain(`wrong tools for ${name ?? 'the orchestrator'}: ${tools}`);
      const before = last.get(session);
      if (before && !text(m[1].content).startsWith('The conversation so far was condensed')) {
        const same = before.findIndex((x, i) => JSON.stringify(x) !== JSON.stringify(m[i]));
        if (same > 0) complain(`${name ?? 'orchestrator'}: message ${same} changed, so the cache is lost`);
      }
      last.set(session, m);
      const r = leads ? lead(mind, fresh, all) : agent(mind, fresh);
      log.push({ who: name ?? 'Orchestrator', fresh, r });
      res.writeHead(200, { 'content-type': 'text/event-stream' });
      const send = (delta, finish = null) => res.write(`data: ${JSON.stringify({ choices: [{ index: 0, delta, finish_reason: finish }] })}\n\n`);
      for (const w of (r.think ?? 'I go on with the next step.').match(/\s*\S+/g)) { send({ reasoning_content: w }); if (pace) await sleep(pace); }
      if (r.wait) await sleep(r.wait * (slow || 1));
      for (const w of (r.say ?? '').match(/\s*\S+/g) ?? []) { send({ content: w }); if (pace) await sleep(pace); }
      for (const [i, c] of (r.calls ?? []).entries()) send({ tool_calls: [{ index: i, id: `call_${m.length}_${i}`, type: 'function', function: { name: c.name, arguments: c.args } }] });
      send({}, r.calls ? 'tool_calls' : 'stop');
      const size = Math.round(body.length / 4);
      res.write(`data: ${JSON.stringify({ choices: [], usage: { prompt_tokens: size, completion_tokens: 120, prompt_cache_hit_tokens: Math.round(size * .8), cost: 0.01 } })}\n\n`);
      res.end('data: [DONE]\n\n');
    });
  });
  return new Promise((r) => server.listen(port, '127.0.0.1', () => r({ problems, log, fail: (n) => (broken = n), close: () => { server.closeAllConnections(); server.close(); } })));
}

if (process.argv[1]?.endsWith('fake-team.mjs')) serve(+(process.argv[2] ?? 8199), { pace: +(process.env.PACE ?? 25), slow: +(process.env.SLOW ?? 1), plan: process.env.PLAN && JSON.parse(readFileSync(process.env.PLAN, 'utf8')) }).then(() => console.log('ready'));
