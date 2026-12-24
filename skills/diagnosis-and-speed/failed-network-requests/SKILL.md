---
name: failed-network-requests
description: Diagnose requests that fail or time out - DNS, proxy, TLS certificates, CORS, ports, firewalls. Use for connection refused, certificate, CORS or "works in curl" problems.
---

# Requests that fail

## Read the error for the layer

A request passes name, connection, encryption, HTTP and, in browsers, CORS. The message tells you how far it got. Don't try fixes for a later layer.

| Message | Layer | Meaning |
|---|---|---|
| `ENOTFOUND`, `getaddrinfo`, "could not resolve host" | Name | Wrong name, no DNS, VPN off |
| `ECONNREFUSED` | Connection | The machine answered: nobody listens on that port |
| Timeout while connecting | Connection | Packets are dropped: firewall, wrong address, VPN |
| `ECONNRESET`, "socket hang up" | Connection | The other side or something between cut it: crash, proxy, an old keep-alive connection |
| "certificate", `SELF_SIGNED_CERT_IN_CHAIN`, `UNABLE_TO_VERIFY_LEAF_SIGNATURE` | Encryption | See below |
| `SSL_ERROR_RX_RECORD_TOO_LONG`, "wrong version number" | Encryption | HTTPS spoken to an HTTP port |
| 407 | Proxy | The proxy wants a sign-in |
| 502, 504 | Behind the proxy | The proxy is fine, the application behind it isn't |
| "blocked by CORS policy", or "Failed to fetch" only in the browser | Browser | See below |
| Timeout after connecting | HTTP | The server is working, stuck, or sends no complete answer |

## Test each layer

```powershell
Resolve-DnsName api.example.com
Test-NetConnection api.example.com -Port 443          # TcpTestSucceeded
curl.exe -v https://api.example.com/health            # name, connection, certificate, headers
curl.exe -s -o NUL -w "dns %{time_namelookup} connect %{time_connect} tls %{time_appconnect} first byte %{time_starttransfer} total %{time_total}`n" https://api.example.com/health
Get-NetTCPConnection -State Listen -LocalPort 3000 | ForEach-Object { Get-Process -Id $_.OwningProcess }
```

`ping` proves little, since many servers don't answer it. Write `curl.exe`, because `curl` is something else in Windows PowerShell.

Then test from where the request really starts: inside the container, on the server, as the service account. Success on your machine doesn't count for them.

## `localhost`

- `localhost` can mean `::1` or `127.0.0.1`. A server listening on only one of them refuses the other, and Node takes the order given by the system. Use `127.0.0.1` on both sides to test it.
- In a container `localhost` is the container. Reach the host with `host.docker.internal`, and other containers by service name with the inner port.
- A server bound to `127.0.0.1` can't be reached from outside, phones and containers included. It must listen on `0.0.0.0`. Windows then asks about the firewall.
- "Port in use" with nobody listening, or `EACCES`: Windows has reserved the range. `netsh interface ipv4 show excludedportrange protocol=tcp`. Choose another port.

## Works in the browser, fails in the program

- **Proxy.** Browsers use the Windows settings, and most programs don't. `netsh winhttp show proxy` and the internet settings show them. Programs read `HTTPS_PROXY` and `NO_PROXY`. Node does so by itself only with `NODE_USE_ENV_PROXY=1` (24 and later).
- **Company certificate.** Security software on the network replaces certificates with its own. The browser trusts it through the Windows store. Let the program do the same: Node `--use-system-ca` (or `NODE_EXTRA_CA_CERTS=file.pem`), Python `truststore`, git `http.sslBackend schannel`, uv `--system-certs`. pip uses the Windows store by itself since 24.2.
- **Header or bot check.** Copy the request from DevTools as cURL and remove headers until it fails.

Never "solve" a certificate error by switching off checking (`verify=False`, `rejectUnauthorized: false`, `NODE_TLS_REJECT_UNAUTHORIZED=0`, `-k`). Anyone in between can then read and change everything. It's acceptable for one diagnostic call without secrets, never in code.

## Certificates

`curl.exe -v` names the fault. Typical ones:

- **Works in browsers, fails elsewhere:** the server doesn't send the intermediate certificate, and browsers fetch it themselves. Fix the server: install the full chain.
- **Expired:** look at the dates, and at the clock of the machine that complains.
- **Name doesn't match:** the certificate must list the exact host. `*.example.com` covers neither `example.com` nor `a.b.example.com`.

## CORS

The browser asks, the server answers with permission. So the fix is always on the server that receives the request, or in going through your own server. No header in the client's request helps, and `mode: "no-cors"` only gives you an answer you can't read.

1. Look at the Network tab for the real status. A 500 or 404 without CORS headers appears as a CORS error. Fix that error first.
2. Is there an `OPTIONS` request before it? It's sent for JSON bodies, `Authorization` and methods such as `PUT`. It must be answered with 2xx, without sign-in and without a redirect.
3. The answer needs `Access-Control-Allow-Origin` with the exact origin (scheme, host, port, no slash at the end), and for the preflight `Allow-Methods` and `Allow-Headers` with everything used.
4. With cookies: `credentials: "include"` in the request, `Access-Control-Allow-Credentials: true`, and the origin named, not `*`. Add `Vary: Origin`. The cookie needs `SameSite=None; Secure` if the sites differ.
5. A redirect from `http` to `https`, or because of a missing slash at the end, breaks the preflight. Call the final URL.

During development use the dev server's proxy (`server.proxy` in Vite), so that everything has one origin.

An `http:` request from an `https:` page is blocked as mixed content, which is a different message.

## Sometimes it works

- Several DNS addresses, one of them dead: test each with `curl.exe --resolve host:443:1.2.3.4`.
- Failures after some idle time: the server closed the connection just as the client reused it. The server's keep-alive must last longer than the client's or proxy's. Repeating safe requests once is right.
- Failures under load: too many new connections. Reuse one client. `Get-NetTCPConnection | Group-Object State` shows thousands in `TimeWait`.
- Large answers fail, small ones work: a size or time limit in the proxy, or the packet size on a VPN.

## Report

Name the layer, the command that shows it, and its output. "The name resolves, port 443 is open, the certificate expired on 20 December" leads directly to the person who can fix it. If that's an administrator or a provider, write the message for them. Remove tokens and cookies from any output you pass on.
