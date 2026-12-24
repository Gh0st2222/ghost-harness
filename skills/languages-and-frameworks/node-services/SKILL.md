---
name: node-services
description: Build Node.js HTTP services and scripts - ES modules, streams, async errors, shutdown, built-in features. Use for Express, Fastify or plain Node back ends.
---

# Node.js services and scripts

Checked against Node 24 and 26 (26 is the current long-term release since October 2026), Express 5.3 and Fastify 5. Check `engines`, `.nvmrc` and the Docker image for the version that really runs.

## Built in now

Don't add a package for these:

| Need | Use | Instead of |
|---|---|---|
| HTTP client | `fetch` | axios, node-fetch |
| `.env` file | `node --env-file=.env app.js`, `process.loadEnvFile()` | dotenv |
| Restart on change | `node --watch` | nodemon |
| Run TypeScript | `node app.ts` (no enums, no type checks) | ts-node |
| Tests | `node --test`, `node:assert/strict` | for small projects |
| Arguments | `parseArgs` from `node:util` | yargs for simple cases |
| SQLite | `node:sqlite` (stable in current docs, a release candidate in some 24 versions) | |
| Colours | `styleText` from `node:util` | chalk |
| File patterns | `glob` from `node:fs/promises` | glob |
| UUID | `crypto.randomUUID()` | uuid |

## Modules

New code: `"type": "module"`, imports with the file extension, and the `node:` prefix for built-ins. `import.meta.dirname` replaces `__dirname`. `require()` of an ES module works since Node 22, unless it uses top-level `await`. Don't convert a working CommonJS project on the side.

## Errors and async

- An unhandled rejection ends the process. That's right. Don't add a `process.on("unhandledRejection")` that only logs, because the program goes on in an unknown state. Log and exit.
- Express 5 passes rejected promises from handlers to the error handler. Express 4 doesn't, and the request hangs. Check which one you have.
- The Express error handler needs all four parameters `(err, req, res, next)` and comes after the routes. If `res.headersSent`, call `next(err)`.
- An `EventEmitter` or stream without an `error` listener throws and ends the process.
- `array.forEach(async ...)` waits for nothing. Use `for...of` or `Promise.all`.
- `return await` inside `try`, or the `catch` never sees the error.

Express 5 also differs in: `/*` must be named, `/*splat`; optional parameters are `/users{/:id}`; `req.body` is `undefined` without a parser; `req.query` is read-only; `res.redirect("back")` and `app.del()` are gone.

## Requests to others

`fetch` has no total timeout and doesn't reject on 500:

```js
const res = await fetch(url, { signal: AbortSignal.timeout(5_000) });
if (!res.ok) throw new Error(`GET ${url}: ${res.status} ${(await res.text()).slice(0, 200)}`);
```

Read or cancel every body (`await res.body?.cancel()`), or connections pile up.

## Don't block the event loop

All requests share one thread. These stop everyone: `*Sync` functions, `JSON.parse` of tens of megabytes, `bcryptjs` and other hashing in JavaScript, sorting large arrays, bad regexes. Use the async version, stream, or move it to a worker thread. Measure with `monitorEventLoopDelay()` from `node:perf_hooks`. A p99 above 50 ms is a problem.

DNS lookups, file system calls, `crypto.scrypt` and zlib share a pool of only four threads (`UV_THREADPOOL_SIZE`).

## Streams

Always `pipeline` from `node:stream/promises`. `.pipe()` doesn't pass errors on and leaks files. For large input use `for await (const chunk of stream)`, which waits properly. For lines use `readline.createInterface({ input, crlfDelay: Infinity })`.

```js
await pipeline(req, createGzip(), createWriteStream(tmp));
```

Collecting a body with `data += chunk` breaks characters that span two chunks. Collect buffers, or call `stream.setEncoding("utf8")`. Set a size limit for bodies.

## Server settings

- Validate the environment once at the start and exit with a clear message if something is missing.
- Behind a proxy, set `trust proxy` to the exact number of proxies or their addresses. With `true`, anyone can fake their IP address and dodge rate limits.
- `server.keepAliveTimeout` must be longer than the load balancer's idle timeout, for example 65 s against 60 s. Node's default of 5 s causes occasional 502 answers.
- Log JSON with `pino`. Request ids travel through `AsyncLocalStorage`.
- `app.listen` errors such as `EADDRINUSE` arrive as an event. On Windows find the holder with `Get-NetTCPConnection -LocalPort 3000 | Select-Object OwningProcess`.

Shutdown:

```js
let stopping = false;
async function stop(signal) {
  if (stopping) return;
  stopping = true;
  setTimeout(() => process.exit(1), 10_000).unref();
  await new Promise((done) => server.close(done));   // finishes running requests, closes idle connections
  await db.end();
  process.exit(0);
}
for (const s of ["SIGTERM", "SIGINT"]) process.on(s, () => stop(s));
```

In Docker start with `CMD ["node", "server.js"]`. `npm start` as the main process doesn't pass on `SIGTERM` reliably. On Windows there is no real `SIGTERM`: `process.kill(pid, "SIGTERM")` ends the process at once without running handlers. Ctrl+C does arrive as `SIGINT`.

## Child processes on Windows

`spawn("npm", ...)` fails with `ENOENT`, because it's `npm.cmd`, and spawning a `.cmd` directly gives `EINVAL` since the security fix of April 2024. Use `spawn("npm run build", { shell: true })` with a constant string, or start the JavaScript file with `process.execPath`. Never pass outside input to a call with `shell: true`. Prefer `execFile` and `spawn` to `exec`, which also stops at 1 MB of output.

## Check

Run it with `NODE_ENV=production` and only production dependencies (`npm ci --omit=dev`), since a package in the wrong list is found only that way. Then try: a broken JSON body, a dead database, a client that disconnects midway, 200 parallel requests with `npx autocannon -c 200 -d 10 http://localhost:3000`, and stopping it under load without a failed request.
