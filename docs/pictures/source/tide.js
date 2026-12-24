// Sample tide: a high water every 12 h 25 min, and 50 minutes later each day.
const PERIOD = 12.42, FIRST_HIGH = 1.9;

export function tides(day) {
  const high = (FIRST_HIGH + day * 0.84) % PERIOD;
  const height = (h) => 2.5 + 2 * Math.cos(((h - high) / PERIOD) * 2 * Math.PI);
  const turns = [];
  for (let k = -1; k < 5; k++) {
    const hour = high + (k * PERIOD) / 2;
    if (hour >= 0 && hour < 24) turns.push({ hour, height: height(hour), high: k % 2 === 0 });
  }
  return { height, turns };
}

export const untilNext = (day, now) => day.turns.find((t) => t.hour > now) ?? day.turns[0];
