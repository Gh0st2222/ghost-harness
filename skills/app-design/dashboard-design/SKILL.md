---
name: dashboard-design
description: Design dashboards and overview screens that answer questions at a glance - choosing figures, order, comparison, filters. Use for admin panels, analytics, monitoring or a dashboard nobody reads.
---

# Dashboards

## Which question does it answer?

A dashboard is read in seconds, usually to find out "is everything all right, and if not, where do I look?" Before designing, complete this sentence with the user: "When I see ___, I will ___." A figure that leads to no action has no place at the top.

| Kind | Read | Made of |
|---|---|---|
| Monitoring | Constantly, from a distance | State and deviations, few large figures, alarms |
| Steering | Daily or weekly | Goals, progress, comparison with before |
| Analysis | For an hour, by one person | Filters, detail, tables, export |
| Work list | Whenever there's time | What needs doing, sorted by urgency |

Don't mix them. Most disappointing dashboards are a work list hidden behind six charts.

## A number needs company

"1,284" says nothing. Give each figure a comparison (last week, target, normal range), its period, and its unit. State whether up is good. Round as far as the decision allows. If a value is late or incomplete, say so at the value.

Don't mark everything in colour. Colour means "look here", so normal values stay neutral. Never rely on red and green alone.

## Arrangement

- The most important thing at the top left and clearly larger. Not a row of four equal cards out of habit.
- From overview to detail as one goes down.
- What belongs together stands together, with the same period and the same scale.
- Same kind of figure, same form, same place on every page.
- Tables are often the better answer. A list of the ten customers with problems is more useful than a chart about customers with problems.
- Leave out boxes where spacing suffices. A dashboard of twenty framed cards is mostly frames.

Pick charts by the question: a line for development, bars for comparison, a table for looking up. Pies, gauges and 3D take space and show little.

## Filters

A single bar at the top applies to the whole page, with the period always visible. Filters that apply to one chart sit on that chart. The state belongs in the address, so that a view can be shared. Each figure leads to the rows behind it, because the first question is always "which ones?"

## Changing data

Show when it was last updated. Let values change calmly, without everything flashing. New rows mustn't push away what someone is reading. If a source fails, keep the last value, mark its age, and let the rest work.

## The first day

A new user has no data. Show what will appear here and the one step that brings it, or clearly marked sample data. Never an array of zeros.

## Check

- Look at a small screenshot and write down at once whether everything is all right and what needs attention. If that takes searching, the order is wrong.
- For every figure, name the decision it supports. Remove those without one.
- Try extreme values, zero, missing data and a very bad day.
- Compare the figures with their source.
- View it at the size and distance it'll really be used.
