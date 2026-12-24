---
name: logs-and-metrics
description: Add logs, metrics and traces that answer real questions - fields, levels, names, alerts, OpenTelemetry. Use when a service is hard to debug in production or logs are noise.
---

# Logs, metrics and traces

Start from the questions, not from the tool. Write down five that somebody will ask at night: Is it broken for everyone or for one customer? Since when? Which step is slow? What did this request do? Did last night's job run? Everything you add must answer one of them.

| Question | Tool |
|---|---|
| How many, how often, how slow, over time | Metric. Cheap, no details |
| What exactly happened in this case | Log event |
| Where did the time go, across several services | Trace |

A small app needs good logs, an error collector (Sentry or similar) and an outside check that the page answers. Metrics and traces come with the second service or the first real load.

## Logs

**One event per unit of work,** written at its end, with everything known about it. This replaces ten lines such as "entering function":

```json
{"time":"2026-05-01T10:00:00.123Z","level":"info","msg":"request finished","request_id":"01J...","route":"POST /orders/{id}/pay","status":502,"duration_ms":1843,"account_id":"a_81","order_id":9914,"db_ms":41,"provider_ms":1780,"error":"provider_timeout","version":"4f2c1e9"}
```

- JSON in production, readable text on the developer's screen. To stdout, and let the platform collect it.
- The message is a fixed sentence, the values are fields: `log.info({ orderId }, "order paid")`, not `` log.info(`order ${orderId} paid`) ``. Otherwise nobody can search or count.
- One name for one thing everywhere (`account_id`, not also `accountId` and `customer`), and units in the name (`_ms`, `_bytes`).
- A `request_id` in every line without passing it by hand: `AsyncLocalStorage` in Node, `contextvars` in Python (`structlog.contextvars`), `ILogger.BeginScope` in .NET, `tracing` spans in Rust, `slog` with context in Go. Take it from the incoming header, pass it on to outgoing requests and jobs, and show it to the user on error pages.
- **Log an error once,** where it's handled, with stack and context. Not at each level on its way up.

Levels, by who has to act:

| | |
|---|---|
| `error` | Something is broken and somebody should look. A wrong password isn't an error |
| `warn` | Handled, but strange if it happens often: retry, fallback, limit reached |
| `info` | Finished units of work, start, stop, changes of configuration |
| `debug` | Off in production, can be switched on without a deployment |

Never in logs: passwords, tokens, cookies, complete request bodies, card numbers, and names and addresses unless needed. Set the removal in the logger (`redact` in pino, a processor in structlog). Put line breaks from outside into JSON fields, not text, or people can forge lines.

For large volumes, keep all errors and slow requests, and a tenth of the rest. Set how long they're kept, 14 to 30 days for example.

## Metrics

For anything that answers requests: **rate, errors, duration**. For things with limits (pool, queue, disk, memory): **how full, and how much is waiting**. Plus one or two numbers of the business: orders per minute, sign-ins. These notice problems that all technical ones miss.

- Counter for events, gauge for a level, histogram for durations. Not an average: 95th and 99th percentile, calculated from histograms. Percentiles of several servers can't be averaged.
- Labels only with few values: route pattern, status class, region. Never user id, complete path or error text. Each combination is a series of its own, and a million of them brings the system down.
- Names in the Prometheus style: `http_request_duration_seconds`, `jobs_failed_total`.
- Count the start of a label at 0 where possible, or the first error doesn't show up as an increase.

## Traces

Use OpenTelemetry with automatic instrumentation, and add spans by hand only for your own important steps.

- The SDK must be loaded before everything else: `node --import ./otel.mjs app.js`, `opentelemetry-instrument python app.py`. If spans for HTTP or the database are missing, it was loaded too late.
- Settings through the standard variables: `OTEL_SERVICE_NAME`, `OTEL_EXPORTER_OTLP_ENDPOINT`, `OTEL_TRACES_SAMPLER=parentbased_traceidratio`, `OTEL_TRACES_SAMPLER_ARG=0.1`.
- Attributes by the published names: `http.request.method`, `http.route`, `http.response.status_code`, `db.system.name`.
- Queues break the chain unless you put `traceparent` into the message.
- Write `trace_id` into the logs, so that you can jump from one to the other.
- Flush when stopping, or the last spans, usually the interesting ones, are lost.

## Alerts

Only for what users feel, and only if somebody must act now: share of errors, slow answers, queue growing older, disk full in less than a day, certificate about to expire, last success of the nightly job too long ago. CPU at 90% isn't an alert.

- Condition over a time (`5% errors for 5 minutes, at least 50 requests`), not a single event.
- Every alert names: what the user notices, where to look first, a link to the page with instructions.
- An alert that's ignored three times gets changed or deleted.
- A silent service must alert as well. "No data" isn't "all good".

One dashboard per service, top to bottom: rate, errors, duration, saturation, with a mark for each deployment. Most problems start at one.

## Desktop and mobile apps

Write a file in the app's data folder, with rotation (5 files of 5 MB). Begin each start with a line giving version, system and language. Offer a menu item "Open log folder". Send nothing without consent, and say what is sent. Install a handler for uncaught errors that writes before the program ends.

## Adding it to an existing service

1. Structured logger plus request id plus the one event per request. That's most of the benefit.
2. Error collector.
3. Outside calls with their duration and result.
4. Rate, errors, duration, and two alerts.
5. Traces.
6. Then delete old lines nobody reads.

## Check

Cause three faults on purpose: a database that's off, a slow foreign service, and an exception in a job. For each, answer from the data alone, without looking at the code: what failed, for whom, since when, why? Whatever you can't answer is the missing field. Then search the output for a test password and a test token. Measure the service's speed with logging on, as synchronous writing can noticeably slow it down.
