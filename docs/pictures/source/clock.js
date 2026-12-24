import { tides, untilNext } from './tide.js';

const NOW = 11 + 5 / 60;
const at = (hour, r) => { const a = (hour / 24) * 2 * Math.PI - Math.PI / 2; return [r * Math.cos(a), r * Math.sin(a)].map((v) => v.toFixed(1)); };
const clock = (h) => `${String(Math.floor(h)).padStart(2, '0')}:${String(Math.round((h % 1) * 60)).padStart(2, '0')}`;

function draw(day) {
  const day_ = tides(day);
  // The tide doesn't repeat after 24 hours, so the last two hours lead over to the start of the ring.
  const level = (h) => { const k = Math.max(0, (h - 22) / 2); return day_.height(h) * (1 - k) + day_.height(0) * k; };
  let water = '';
  for (let h = 0; h <= 24; h += 0.25) water += `${h ? 'L' : 'M'}${at(h, 92 + level(h) * 14)}`;
  let marks = '';
  for (let h = 0; h < 24; h++) {
    const [x1, y1] = at(h, 176), [x2, y2] = at(h, h % 6 ? 170 : 162);
    marks += `<path d="M${x1} ${y1}L${x2} ${y2}" stroke="#8fb3b5" stroke-width="${h % 6 ? 1.5 : 3}"/>`;
  }
  const spots = day_.turns.map((t) => { const [x, y] = at(t.hour, 92 + t.height * 14); return `<circle cx="${x}" cy="${y}" r="7" fill="${t.high ? '#e2b15b' : '#eaf3ef'}"/>`; }).join('');
  const [hx, hy] = at(NOW, 156);
  dial.innerHTML = `<circle r="188" fill="#0c2b36"/><circle r="188" fill="none" stroke="#e2b15b" stroke-width="5"/>${marks}<path d="${water}Z" fill="#1f6f78" stroke="#7fd0c8" stroke-width="3"/>${spots}<path d="M0 0L${hx} ${hy}" stroke="#eaf3ef" stroke-width="5" stroke-linecap="round"/><circle r="11" fill="#e2b15b"/>`;
  const next = untilNext(day_, day ? 0 : NOW);
  state.textContent = next.high ? 'Rising' : 'Falling';
  document.querySelector('#next').textContent = `${next.high ? 'High' : 'Low'} water at ${clock(next.hour)}`;
  times.innerHTML = day_.turns.map((t) => `<dt>${t.high ? 'High' : 'Low'}</dt><dd>${clock(t.hour)} &nbsp; ${t.height.toFixed(1)} m</dd>`).join('');
}
for (const b of document.querySelectorAll('button')) b.onclick = () => {
  document.querySelectorAll('button').forEach((o) => o.setAttribute('aria-pressed', o === b));
  draw(+b.dataset.day);
};
draw(0);
