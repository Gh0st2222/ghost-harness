// Stands in for GitHub's `gh` in the window tests. What it answers is in gh.json next to the sessions, and every call is noted in gh.log.
import { appendFileSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
const home = process.env.GHOST_HOME, args = process.argv.slice(2), what = args.slice(0, 2).join(' ');
const state = existsSync(`${home}/gh.json`) ? JSON.parse(readFileSync(`${home}/gh.json`, 'utf8')) : { signed: false };
const flag = (n) => args[args.indexOf(n) + 1];
const input = args.includes('--body-file') ? readFileSync(0, 'utf8') : undefined;
appendFileSync(`${home}/gh.log`, JSON.stringify({ args, input }) + '\n');
const say = (v) => { console.log(typeof v === 'string' ? v : JSON.stringify(v)); process.exit(0); };
const no = (text) => { console.error(text); process.exit(1); };
if (what === 'auth status') state.signed ? say('github.com\n  ✓ Logged in to github.com account ann (keyring)\n  - Active account: true') : no('You are not logged into any GitHub hosts. To log in, run: gh auth login');
if (what === 'repo view') say({ nameWithOwner: 'ann/tide-clock', defaultBranchRef: { name: 'main' }, isPrivate: true });
if (what === 'pr view') state.here ? say(state.here) : no(`no pull requests found for branch "${args[2]}"`);
if (what === 'pr list') say(state.pulls ?? []);
if (what === 'issue list') say(state.issues ?? []);
if (what === 'pr create') {
  state.here = { number: 12, title: flag('--title'), url: 'https://github.com/ann/tide-clock/pull/12', state: 'OPEN', isDraft: args.includes('--draft'), headRefName: flag('--head'), baseRefName: flag('--base'), mergeable: 'MERGEABLE', reviewDecision: '', comments: [], reviews: [], ...state.next };
  writeFileSync(`${home}/gh.json`, JSON.stringify(state));
  say('https://github.com/ann/tide-clock/pull/12');
}
if (what === 'repo create') {
  execFileSync('git', ['remote', 'add', 'origin', `https://github.com/ann/${args[2]}.git`]);
  execFileSync('git', ['push', '-q', '-u', 'origin', 'HEAD']);
  say(`https://github.com/ann/${args[2]}`);
}
no(`unknown: ${args.join(' ')}`);
