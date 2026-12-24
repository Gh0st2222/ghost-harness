---
name: docker-images
description: Write small, cacheable, secure Dockerfiles and Compose files for Node, Python, Go, Rust or .NET. Use when containerising an app or when an image is large, slow or won't stop.
---

# Docker images

## Choose the base

| Program | Build stage | Final stage |
|---|---|---|
| Node | `node:26-trixie-slim` | the same, without build tools |
| Python | `python:3.14-slim` with uv | `python:3.14-slim` |
| Go | `golang:1.27` | `gcr.io/distroless/static-debian13:nonroot` |
| Rust | `rust:1-slim-trixie` | `debian:trixie-slim`, the same Debian version as the build stage |
| .NET | `mcr.microsoft.com/dotnet/sdk:10.0` | `mcr.microsoft.com/dotnet/aspnet:10.0` |
| Static site | `node` | `nginx:alpine` or `caddy:alpine` |

Name the version the project uses, never `latest`. Alpine uses a different C library: Python packages may have to be compiled, and DNS and native modules sometimes behave differently. The `slim` images cause less trouble and are only a little larger. For repeatable builds add the digest (`@sha256:...`), and let Renovate or Dependabot update it, since otherwise you never get security fixes.

## Order for the cache

A changed line rebuilds everything below it. So first what seldom changes: system packages, then the lockfile and installation, then the source.

```dockerfile
# syntax=docker/dockerfile:1
FROM node:26-trixie-slim AS deps
WORKDIR /app
COPY package.json package-lock.json ./
RUN --mount=type=cache,target=/root/.npm npm ci

FROM deps AS build
COPY . .
RUN npm run build && npm prune --omit=dev

FROM node:26-trixie-slim
ENV NODE_ENV=production
WORKDIR /app
COPY --from=build --chown=node:node /app/node_modules ./node_modules
COPY --from=build --chown=node:node /app/dist ./dist
COPY --chown=node:node package.json ./
USER node
EXPOSE 3000
CMD ["node", "dist/server.js"]
```

Python with uv:

```dockerfile
# syntax=docker/dockerfile:1
FROM python:3.14-slim AS build
COPY --from=ghcr.io/astral-sh/uv:0.14 /uv /bin/uv
ENV UV_COMPILE_BYTECODE=1 UV_LINK_MODE=copy UV_PYTHON_DOWNLOADS=0
WORKDIR /app
COPY pyproject.toml uv.lock ./
RUN --mount=type=cache,target=/root/.cache/uv uv sync --locked --no-dev --no-install-project
COPY . .
RUN --mount=type=cache,target=/root/.cache/uv uv sync --locked --no-dev --no-editable

FROM python:3.14-slim
RUN useradd --system --uid 10001 app
WORKDIR /app
COPY --from=build /app/.venv /app/.venv
ENV PATH="/app/.venv/bin:$PATH" PYTHONUNBUFFERED=1
USER app
CMD ["uvicorn", "myapp.main:app", "--host", "0.0.0.0", "--port", "8000"]
```

`.dockerignore` is part of it. Without one, `COPY . .` brings along `node_modules` made for Windows, `.git` and `.env`:

```
.git
**/node_modules
**/dist
**/target
**/.venv
.env*
*.log
```

`apt-get` always in one line, with cleaning up: `RUN apt-get update && apt-get install -y --no-install-recommends curl && rm -rf /var/lib/apt/lists/*`. Deleting in a later line doesn't make the image smaller.

## Secrets

`ARG` and `ENV` remain readable in the image. For the build:

```dockerfile
RUN --mount=type=secret,id=npmrc,target=/root/.npmrc npm ci
```

with `docker build --secret id=npmrc,src=.npmrc .`. At run time pass them through the environment or files.

## It won't stop, or gets killed

- `docker stop` waits 10 seconds and then kills. **Cause 1:** `CMD npm start` or `CMD node server.js` without brackets, where a shell is the main process and doesn't pass the signal on. Use the form with brackets. In a start script the last line is `exec "$@"`. **Cause 2:** process 1 ignores signals it doesn't handle itself. Handle `SIGTERM`, or start with `docker run --init` (`init: true` in Compose), which also clears up finished child processes.
- **Exit code 137:** killed. With `docker inspect -f '{{.State.OOMKilled}}'` true, the memory limit was reached. Runtimes should know the limit: Node `--max-old-space-size` at about 75% of it, for the JVM `-XX:MaxRAMPercentage=75`.
- **Exit code 127 or "no such file or directory" for a file that's there:** script with Windows line endings (`*.sh text eol=lf` in `.gitattributes`), a missing interpreter, or a program linked against another C library.
- **"exec format error":** wrong processor type. `docker buildx build --platform linux/amd64`.

## Can't be reached

The program must listen on `0.0.0.0`, not `127.0.0.1`. `EXPOSE` only documents, `-p 8080:3000` opens it (host first). Containers reach each other by service name and inner port. The computer itself is `host.docker.internal` in Docker Desktop. On Linux add `--add-host=host.docker.internal:host-gateway`. On a server bind to `127.0.0.1:8080:3000` if a proxy stands in front, because Docker's ports bypass `ufw`.

## Compose for development

```yaml
services:
  app:
    build: .
    ports: ["3000:3000"]
    environment:
      DATABASE_URL: postgres://app:dev@db:5432/app
    depends_on:
      db: { condition: service_healthy }
    develop:
      watch:
        - { action: sync, path: ./src, target: /app/src }
        - { action: rebuild, path: package-lock.json }
  db:
    image: postgres:18
    environment: { POSTGRES_USER: app, POSTGRES_PASSWORD: dev, POSTGRES_DB: app }
    volumes: ["db:/var/lib/postgresql"]
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U app"]
      interval: 2s
      retries: 20
volumes:
  db:
```

- `docker compose`, without the hyphen. The `version:` line is obsolete.
- `depends_on` alone waits only for the start, not for readiness.
- From Postgres 18 on the volume belongs at `/var/lib/postgresql`, before that at `/var/lib/postgresql/data`. A volume of an older major version can't be read by a newer one. Dump and restore.
- Folders from Windows mounted into Linux containers are slow and report no file changes. Keep the code in the WSL file system, or use `watch`.
- `docker compose down -v` deletes the database. Never run it unasked.

## Size

`docker history <image>` shows large layers, `dive` their content. The usual finds: build tools in the final stage, development packages, the package manager's cache, and a `chown -R` in a separate `RUN`, which stores everything twice (use `COPY --chown`).

## Check

```powershell
docker build -t app .
docker run --rm --read-only --tmpfs /tmp -p 3000:3000 --name t app
docker exec t id            # not uid 0
Measure-Command { docker stop t }   # well under 10 s
```

Change one source file and build again: installation must come from the cache. Scan with `docker scout cves app` or `trivy image app`. Look for secrets with `docker history --no-trunc app`. If Docker isn't available here, say that the image wasn't built, and don't call it tested.
