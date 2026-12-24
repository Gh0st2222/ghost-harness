---
name: dates-and-time-zones
description: Store, compute, compare and display dates, times, durations and recurring events correctly. Use for schedules, reminders, deadlines, daylight saving bugs or dates that are one day off.
---

# Dates, times and time zones

## Decide what kind of time it is

Most date bugs come from storing one kind as another.

| Meaning | Example | Store as |
|---|---|---|
| A moment that happened | created at, log entry, payment | UTC instant: `timestamptz`, `Temporal.Instant`, `DateTimeOffset`, aware `datetime` |
| A calendar day | birthday, due date, holiday, invoice date | Date only: `date`, `PlainDate`, `DateOnly`. Never midnight |
| A future appointment | meeting at 9:00 in Berlin | Local date and time plus zone name `Europe/Berlin`. Add the computed UTC instant for queries |
| A time that applies everywhere | alarm at 7:00, shop hours | Local time without a zone |
| A length | 90 minutes; 1 month | Seconds, or for calendar units an ISO duration `P1M`. A month isn't 30 days |

"Store everything in UTC" is right for the past and wrong for the future. If a country changes its rules, a stored UTC instant moves the 9:00 meeting to 8:00. When the zone data is updated, recompute the instants of future events.

An offset such as `+02:00` isn't a zone. It can't tell you the offset after the clock change. Abbreviations such as `CST` are ambiguous. Use names like `America/Chicago`.

`timestamptz` in Postgres stores only the instant and forgets the zone it came with. Keep the zone in a column of its own if you need it.

## Traps by language

**JavaScript**
- `new Date("2026-05-01")` is midnight UTC, so it shows April 30 in America. `new Date("2026-05-01T00:00")` is local. `toISOString().slice(0, 10)` gives the UTC day, not the user's.
- Months count from 0. `setMonth(1)` on January 31 lands in March.
- `Temporal` solves these: it's in Node 26 and, as of December 2026, in the current versions of all major browsers. Use `@js-temporal/polyfill` for older ones. Don't start new code with Moment.
- A day for display: `new Intl.DateTimeFormat("en-GB", { dateStyle: "medium", timeZone: zone })`. Always pass `timeZone` on a server.

**Python**
- `datetime.utcnow()` returns a value without a zone and is deprecated. Use `datetime.now(timezone.utc)`.
- `zoneinfo` needs the `tzdata` package on Windows. Without it you get `ZoneInfoNotFoundError`.
- Adding `timedelta(hours=24)` to an aware value moves the wall clock, not elapsed time, across a clock change. Subtracting two values of the same zone ignores the change too. Convert to UTC first for elapsed time.
- `replace(tzinfo=...)` only relabels, `astimezone(...)` converts. With old `pytz` objects, passing `tzinfo=` gives offsets such as +00:53, so use `zoneinfo`.

**C#**
- Use `DateTimeOffset.UtcNow`, `DateOnly` and `TimeOnly`. `DateTime` with `Kind = Unspecified` is treated as local or UTC depending on the method.
- `TimeZoneInfo.FindSystemTimeZoneById("Europe/Berlin")` works on Windows since .NET 6. Take `TimeProvider` as a dependency so tests can set the clock.

**SQL**
- `BETWEEN '2026-05-01' AND '2026-05-31'` on timestamps loses all of May 31 after midnight. Use `>= '2026-05-01' AND < '2026-06-01'`.
- "Today" depends on whose. Compute the start and end of the user's day in their zone, convert both to instants, and query by those.

## Clock changes

In spring an hour is missing, in autumn one occurs twice. Decide and write down:

- **Missing time** (2:30 that doesn't exist): move forward by the length of the gap, so 3:30. This is what `Temporal` does with `disambiguation: "compatible"`.
- **Double time:** take the first.
- **Daily job at 2:30:** it will be skipped or run twice in some schedulers. Choose a time outside 0:00 to 3:00, or run it in UTC.
- A day has 23 or 25 hours twice a year. Go to the next day with calendar arithmetic, not by adding 86,400 seconds. In some zones midnight itself is missing, so ask for the start of the day instead of setting 00:00.

## Repeating events

Compute each occurrence from the original start and never from the previous one. January 31 plus one month is February 28, and plus one more is March 28, so the 31st is lost. `start + n months` keeps it.

For rules like "last Friday" or "every second Tuesday" use an RRULE library (RFC 5545), with the zone of the event. Store changes to a single occurrence as exceptions to the rule.

## Measuring time

For durations and timeouts use the monotonic clock: `performance.now()`, `time.monotonic()`, `Stopwatch`, `Instant`. The wall clock jumps when it's synchronised, and results can be negative.

## Showing and reading

- Use the user's zone, and name it when others see the same time: "14:00 CEST". For relative times ("3 hours ago") add the exact time on hover.
- Dates without a time are shown without any conversion.
- Exchange `2026-05-01T14:30:00Z` between systems. `01/05/2026` is January or May depending on the reader.
- ISO weeks: the year of the week can differ from the calendar year. 2027-01-01 belongs to week 53 of 2026. Format with the week-year (`%G-W%V`), not `%Y`.
- Ranges are half open: start included, end excluded. For people, show the last included day.

## Check

Make the clock and the zone parameters, then test with:

- zones `America/New_York`, `Asia/Kolkata` (+5:30) and `Pacific/Kiritimati` (+14), and the machine set to a zone other than UTC. CI usually runs in UTC and hides these bugs. `TZ=America/New_York` works for Node on every system.
- 2027-03-14 02:30 (missing) and 2027-11-07 01:30 (double) in New York
- 2028-02-29, the 31st of a month, 31 December, and 23:30 local time, when UTC is already on the next day

A date-only value must come back unchanged from form to database to screen in all three zones.
