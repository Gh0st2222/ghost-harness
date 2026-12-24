---
name: injection-and-untrusted-input
description: Stop outside input from becoming SQL, shell, HTML, paths, URLs or objects - injection, XSS, traversal, SSRF. Use when code passes user or web data to any of these.
---

# Input that turns into code

The pattern is always the same: a text from outside is put into another language (SQL, shell, HTML, a path, a URL), and part of it is read as an instruction. The cure is also the same: hand over data and instruction separately. Escaping by hand and forbidden-word lists fail.

"Outside" includes request bodies, headers, file names, uploaded content, answers from other services, database fields that users once filled in, and model output.

## By destination

| Goes into | Safe way | Typical hole |
|---|---|---|
| SQL | Parameters: `WHERE id = $1` | Column names, `ORDER BY`, `IN` lists, `LIKE`, raw parts of ORMs |
| Shell | List of arguments, no shell | File names beginning with `-`, `.cmd` files on Windows |
| HTML | The template's automatic escaping | `dangerouslySetInnerHTML`, `{@html}`, `v-html`, `innerHTML`, `\|safe` |
| `href`, `src` | Permit only `https:`, `http:`, `mailto:` | `javascript:` addresses, which frameworks don't always block |
| `<script>` data | JSON with `<` replaced by `\u003c` | `</script>` in a name |
| Path | Resolve, then compare with the base folder | `..`, absolute paths, links |
| Request to a URL | Permit known hosts | Internal addresses |
| Redirect | Own paths only | `//evil.com`, `/\evil.com` |
| Header, mail | Library that rejects line breaks | `\r\n` in a subject |
| Object, deserialisation | JSON plus schema | `pickle`, `yaml.load`, `BinaryFormatter`, Java serialisation |
| Template text | Variables only | User text as the template itself |
| Regex | Escape it, or a linear engine (RE2) | Hanging on crafted input |
| MongoDB query | Schema that forces a string | `{ "password": { "$ne": null } }` |
| Spreadsheet export | Text cells | `=HYPERLINK(...)` |

## SQL

Values are parameters. Names can't be, so look them up in a fixed list:

```ts
const SORT = { name: "name", newest: "created_at DESC" } as const;
const order = SORT[req.query.sort as keyof typeof SORT] ?? SORT.name;
await db.query(`SELECT * FROM items WHERE owner = $1 AND name ILIKE $2 ORDER BY ${order}`,
  [userId, `%${term.replace(/[\\%_]/g, "\\$&")}%`]);
```

Lists: `= ANY($1)` in Postgres. Look out for `text(f"...")`, `$queryRawUnsafe`, `.raw(`, `knex.raw`, and SQL built inside stored procedures with `EXECUTE`. With tagged templates such as `` sql`... ${x}` `` the values are parameters, but only if you use the tag. The database user of the application should not own the tables.

`SORT["constructor"]` finds something as well. For look-ups with outside keys use a `Map`, `Object.hasOwn`, or an object without a prototype.

## Shell

`spawn("git", ["clone", "--", url, dir])` and `subprocess.run([...])` without `shell=True`. `--` ends the options, or a name like `--upload-pack=...` becomes one. On Windows `.bat` and `.cmd` files are always run by `cmd.exe`, which reads arguments again: don't pass outside text to them. Better to use a library than a program.

## HTML

Frameworks escape text in elements and attributes. So search for the exceptions in the table above. For rich text or Markdown, clean the **finished HTML**, as the last step, with DOMPurify (`nh3` in Python), and with a list of permitted tags. Cleaning first and changing afterwards opens it again.

As a second line, set a policy with a random value per response:

```
Content-Security-Policy: script-src 'nonce-R4nd0m' 'strict-dynamic'; object-src 'none'; base-uri 'none'; frame-ancestors 'self'
```

`'unsafe-inline'` in `script-src` makes it useless. Try it as `Content-Security-Policy-Report-Only` first.

For messages between windows check `event.origin`, and send with an exact target, not `"*"`.

## Paths

```python
base = Path("/srv/files").resolve()
target = (base / name).resolve()
if not target.is_relative_to(base):
    raise NotFound()
```

Comparing with `startswith` on text lets `/srv/files-secret` through. Joining with an absolute path drops the base entirely. `resolve` also follows links. Best is not to use the name at all: an id, and the path from the database.

## Fetching a URL from a user

Previews, webhooks, imports and "avatar by link" can reach your internal network and the cloud's metadata address `169.254.169.254`.

1. If possible, permit only known hosts.
2. Otherwise: only `http` and `https`, resolve the name, and refuse all addresses that aren't public: private, loopback, link-local, also in IPv6 and as `::ffff:10.0.0.1`.
3. Connect to exactly the address you checked, since the name can resolve differently a moment later. Do it in the connection step of the HTTP client (`lookup` in Node, a custom transport), so that redirects are checked too.
4. Limit redirects, time and size. Send no internal headers, and don't show the raw answer.
5. Run it in a place that can't reach internal systems. This is the only one that covers mistakes in the others.

Comparing the text of the address isn't enough: `http://2130706433/`, `http://0x7f.1/` and `http://localtest.me/` all lead to your own machine.

## Models that read foreign text

A web page or document can contain instructions for the model, and no prompt prevents that reliably. Give it only rights that the author of the text may have as well: no secrets in the context, confirmation by a person before sending, paying or deleting, and no loading of images or links from its output, since they carry data out. Treat its output like user input.

## Finding them

Start at the destinations, not at the inputs, because there are fewer:

```powershell
rg -n "innerHTML|dangerouslySetInnerHTML|@html|v-html|\|\s*safe|insertAdjacentHTML|document\.write" src
rg -n "exec\(|execSync|shell\s*[:=]\s*[Tt]rue|os\.system|popen|Invoke-Expression" src
rg -n "queryRawUnsafe|\.raw\(|text\(f|execute\(f|EXECUTE\s+format" src
rg -n "pickle\.load|yaml\.load\(|BinaryFormatter|ObjectInputStream|eval\(|new Function" src
```

Follow every hit back to where the value comes from. If it can't come from outside, note why and go on. Report only paths you followed completely, with an input that shows the effect.

## Check

Write a test per hole with an input that would have worked: `' OR 1=1 --`, `"><img src=x onerror=alert(1)>`, `../../etc/passwd`, `; echo x`, `http://127.0.0.1/`. It should be stored and shown as harmless text, or be refused. Also test honest input that looks similar: O'Brien, `a < b`, `50%_off`. If those fail, someone is filtering instead of separating. Test only against your own local system.
