---
name: deploys-and-rollbacks
description: Ship changes so they can be undone - health checks, gradual rollout, feature flags, rollback plans. Use before a risky deploy or when a release has broken production.
---

# Shipping so that it can be undone

## Production is broken right now

1. **Did anything change recently?** Deployment, setting, flag, migration, certificate, provider. Look at the times.
2. **Yes: undo it first, understand later.** Going back takes minutes, finding the fault takes an unknown time. Look out for one thing only: has the database changed since, so that the old version can't work any more? If so, see "Going back" below.
3. **No:** look at load, a full disk, expired certificates, and the status pages of providers.
4. Limit the damage while you search: switch the feature off, stop the job, block one customer's import.
5. Save logs, a dump and the time before restarting. A restart destroys evidence.
6. Say what you know every half hour, in plain words, without guesses about the cause.

Actions on production need the user's go-ahead, unless given for this case. Prepare the exact command and name its effect. Don't try several changes at once.

A "quick fix forward" is right only if going back is impossible or the fault is obvious in one line and tested.

## Before a risky deployment

Answer these in writing, in one sentence each:

- How do we notice within five minutes that it went wrong? Name the graph, query or page.
- What's the command to go back, and has anybody run it before?
- What can't be undone: deleted data, sent mails, changed formats, messages in queues?
- Do old and new version work side by side? During every rollout they do.
- Who's there for the next hour? Not Friday evening.

Make it small. Ten small releases have ten small faults, each easy to find. Bring risky code in switched off, and turn it on as a separate step.

## Old and new side by side

- **Database:** add first, remove in a later release. No renaming. The migration runs before the new code and must suit the old one.
- **Interfaces:** new fields optional. Clients ignore what they don't know.
- **Queues:** new code must read old messages, and old code must survive new ones. So first deploy the reader, then the writer.
- **Sessions, caches, tokens:** put a version into the key when the format changes.
- **Browsers:** an open tab still runs the old JavaScript and asks for files with old names. Keep the previous build's files for some days. When loading a part fails, reload the page once.

## Kinds of rollout

| | Good for | Costs |
|---|---|---|
| Replace one instance after another | The normal case | Both versions are live |
| Two complete environments, then switch | Going back in seconds | Double resources. One database remains |
| Small share first (1%, 10%, 50%, 100%) | Many users, risk that shows only under load | Comparable metrics per version |
| Feature flag | Deciding per customer, switching off without deploying | Two paths in the code |
| Stop, change, start | Internal tools | Announced downtime |

For most small projects the platform's way of replacing plus a health check plus one flag for risky things is enough.

With a small share compare the new version's error rate and duration with the old version's *at the same time*, not with yesterday. Wait long enough for at least some hundred requests per stage.

## Health checks

Two questions, two addresses:

- **Alive** (`/livez`): answers as long as the process works. No database. If it fails, the platform restarts. If it checked the database, a short outage there would restart all instances at once.
- **Ready** (`/readyz`): connections made, migrations present, warm. If it fails, the instance gets no traffic. It turns to "not ready" when shutting down.

Shutting down: on `SIGTERM` report "not ready", wait about 5 seconds until the load balancer notices, take no new requests, finish the running ones, close connections, exit. The platform's grace period must be longer than your slowest request. If each deployment shows a few 502 errors, this part is missing.

## Going back

- Build once, and deploy the same build everywhere. Then going back means "start the previous image", not "build an old commit", which may turn out differently today. Refer to it by commit or digest, never by `latest`.
- Practise it: deploy, go back, deploy again. Best on a quiet day.
- **The database stays forward.** Don't run `down` migrations in a hurry. If you've always added first, the old code runs with the new schema.
- If the new version has written data the old one can't read, going back does damage. Then switch the feature off and repair forward.
- Going back also concerns settings, flags, scheduled jobs and the CDN's cache.
- Afterwards stop the pipeline, or the next merge brings the fault back.

## Directly after

Try the central action yourself, as a real user in production. Watch errors, duration, load and the business number for 15 to 30 minutes, compared with the same time yesterday. Mark the deployment in the dashboard. Only then say it's done.

A script does the first part better:

```powershell
$base = 'https://app.example.com'
foreach ($p in '/', '/login', '/readyz') {
  $c = curl.exe -s -o NUL -w '%{http_code}' --max-time 10 "$base$p"
  if ($c -ne '200') { throw "$p answered $c" }
}
$v = (curl.exe -s "$base/version" | ConvertFrom-Json).commit
if ($v -ne (git rev-parse HEAD)) { throw "still running $v" }
```

The last two lines catch the frequent case that nothing was deployed at all.

## After a fault

Write down within two days: timeline, effect on users in numbers, cause, why it wasn't noticed earlier, and one to three measures with names. "Be more careful" isn't one. Usually the best measure is noticing it earlier or going back faster.

## Check

A deployment process is good if these work: a version that crashes at the start never gets traffic. A deployment under constant load (`npx autocannon -d 60 ...`) shows no failed request. Going back takes under five minutes, by one command written down where everyone finds it.
