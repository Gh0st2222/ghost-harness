// What the scripted model says and does in the README pictures. Everything else in them is the real app at work.
import { readFileSync } from 'node:fs';
const file = (n) => readFileSync(new URL(n, import.meta.url), 'utf8');
const call = (name, args) => ({ name, args: JSON.stringify(args) });
const plan = (n) => call('plan', { steps: ['Read the tide table', 'Draw the dial', 'Add tomorrow', 'Look at it in the browser'].map((text, i) => ({ text, status: i < n ? 'done' : i === n ? 'doing' : 'todo' })) });
/** The road map picture. A stage takes hours, so `shoot.mjs` fills in the times. */
export const legs = [['Read the real tide table', 'done', 71], ['Warn before a storm', 'done', 48], ['Colours for the night watch', 'doing', 26], ['Keep running without a network', 'todo', 0]].map(([text, status, min]) => ({ text, status, ms: min * 60000, ...(status === 'doing' && { done_when: 'the dial can be read in the dark from the door' }) }));
export const night = (n) => ['Choose reds that spare the eyes', 'Look at it in the dark', 'Switch at sunset'].map((text, i) => ({ text, status: i < n ? 'done' : i === n ? 'doing' : 'todo' }));
const scenes = {
  'tide clock': [
    { say: "I'll read the project and the interface guide first.", calls: [call('read', { path: 'README.md' }), call('read', { path: 'tide.js' }), call('skill', { name: 'interface-design' }), plan(0)] },
    { think: 'A brass dial on deep water. The water line itself shows the tide.', calls: [call('write', { path: 'clock.html', content: file('clock.html') }), call('write', { path: 'clock.css', content: file('clock.css') }), call('write', { path: 'clock.js', content: file('clock.js') }), plan(2)] },
    { calls: [call('edit', { path: 'tide.js', edits: [{ old: 'export function tides() {\n  const high = FIRST_HIGH;', new: 'export function tides(day) {\n  const high = (FIRST_HIGH + day * 0.84) % PERIOD;' }, { old: '// Sample tide: a high water every 12 h 25 min.', new: '// Sample tide: a high water every 12 h 25 min, and 50 minutes later each day.' }] }), call('shell', { command: 'node --check tide.js; node --check clock.js', about: 'Check both scripts' }), plan(3)] },
    { say: 'The dial is drawn. Now I look at it the way you will.', calls: [call('browser', { action: 'open', url: 'clock.html' })] },
    { calls: [call('browser', { action: 'click', element: 2 })] },
    { think: 'Tomorrow switches the dial, the times and the heading. High water moves from 14:19 to 15:10, which fits the 50 minutes a day. The gold dots sit on the peaks of the water line and the pale ones on the lows. The hand should stay at the same time on both days, and it does. The note about sample times is small but readable. Next I compare this with the request: one page, today and tomorrow, no libraries. ' + 'Nothing is loaded from outside, so the page also works without a connection. The brass ring and the button share one colour, and nothing else uses it. The water line closes at midnight without a step. On a narrow screen the dial should come first and the times below it, but the request speaks of one page on the harbour screen. The numbers in the table line up, since they all have the same width. The buttons say which day is chosen, also for a screen reader. What is missing is the real table for the harbour, and I have to say so plainly in the answer. ' + 'Both days are checked. '.repeat(40), calls: [plan(4)] },
    { say: 'The tide clock is ready in **clock.html**. The water line around the dial is the tide itself, and the hand shows the time.\n\n| Checked | Result |\n|---|---|\n| Today and Tomorrow | both switch the dial and the times |\n| Next high water | 14:19 today, 15:10 tomorrow |\n\nThe times are samples. For real ones, put your harbour\'s table in `tide.js`.' },
  ],
  poster: [
    { calls: [call('ask', { question: 'Which direction should the poster take?', options: [{ label: 'A cello bow as a lane line', detail: 'The old pool from above, one strong diagonal. Reads from across the street' }, { label: 'Notes as swimmers', detail: 'Playful and more detailed, better for the flyer than the wall' }, { label: 'Type only', detail: 'The title fills the sheet and dips under water at the bottom' }] })] },
    { say: 'The bow it is.' },
  ],
  arrivals: [
    { calls: [call('screen', { action: 'launch', app: process.env.GHOST_LOG })] },
    { think: 'The log is open and has three boats in it. The Noordster came in this morning at berth B3. The name goes first, then the berth and the time. '.repeat(5), calls: [call('screen', { action: 'type', element: 1, text: 'Noordster' })] },
    { think: 'That is in the right field. Now comes the next one, as it stands in the list.', calls: [call('screen', { action: 'type', element: 2, text: 'B3' })] },
    { think: 'That is in the right field. Now comes the next one, as it stands in the list.', calls: [call('screen', { action: 'type', element: 3, text: '10:20' })] },
    { think: 'All three are right, so the arrival can go into the list.', calls: [call('screen', { action: 'click', element: 4 })] },
    { think: 'Noordster stands in the list with berth B3 and 10:20, and the fields are empty again. The times are in order, so nothing has to be moved. ' + 'The other three rows are unchanged. Next I check whether the message named more boats: it speaks of the morning, and the harbour log had three entries before. The berth is free, since no other row uses B3. The clock in the log runs on local time, so 10:20 stays as it is. ' + 'Nothing else is open in this window. The user can keep working meanwhile. '.repeat(30), say: 'Noordster is in the log: berth B3, 10:20.' },
  ],
  'harbour office': [
    { say: 'The warnings work, also for a storm that starts at midnight. Next come the colours for the night watch.', calls: [call('plan', { stages: legs.map(({ text, status, done_when }) => ({ text, status, done_when })), steps: night(0) }), call('read', { path: 'clock.css' })] },
    { calls: [call('write', { path: 'night.css', content: file('night.css') }), call('edit', { path: 'clock.html', edits: [{ old: '<link rel="stylesheet" href="clock.css">', new: '<link rel="stylesheet" href="clock.css">\n<link rel="stylesheet" href="night.css">' }] }), call('plan', { stages: legs.map(({ text, status, done_when }) => ({ text, status, done_when })), steps: night(1) })] },
    { calls: [call('browser', { action: 'open', url: 'clock.html' })] },
    { think: 'The red stays below the brightness that spoils the eyes for the dark, and the numbers can still be read from the door. The white of the hand is the brightest thing left, so it turns amber too. ' + 'The dots for high and low water still differ, one is deeper and one paler, so nobody has to rely on the colour alone. The heading is large enough to be darker than the numbers. The chosen button stands out by its fill, not only by its outline. Next I compare the page with the day version side by side: the layout must not move when the colours change at sunset, or the watch will look for the numbers in the wrong place. The table lines up as before. What is left in this stage is the switch itself. It should follow the sun and not the clock on the wall, since sunset moves by hours between June and December. The tide table already has the position of the harbour, so nothing new has to be asked. '.repeat(6), say: 'The night colours are in.' },
  ],
  'export test': [{ say: 'The test compares local time with UTC, so it fails after 23:00.' }],
  invoice: [{ say: 'All 48 invoices are sorted by customer and month.' }],
};
// The names in the session list.
Object.assign(scenes['harbour office'], { title: 'Harbour display' });
Object.assign(scenes['tide clock'], { title: 'Tide clock' });
Object.assign(scenes.poster, { title: 'Concert poster' });
Object.assign(scenes.arrivals, { title: 'Morning arrivals' });
Object.assign(scenes['export test'], { title: 'Failing export test' });
Object.assign(scenes.invoice, { title: 'Sort the invoices' });
export default scenes;
