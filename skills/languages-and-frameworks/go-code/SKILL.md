---
name: go-code
description: Write current Go - errors, contexts, goroutines, interfaces, slog, net/http routing, modules. Use when writing or reviewing Go services and tools.
---

# Writing Go

Checked against the release notes up to Go 1.27 (2026). The `go` line in `go.mod` decides which language features and standard library functions you may use, whatever toolchain is installed.

## Start with `go fix`

Since 1.26 `go fix ./...` rewrites old idioms to current ones that the module's Go version allows. In your own new code, or when asked to modernise, run it and read the diff. Don't run it over a project where you were asked for a small change.

## Outdated habits

| Old | Now |
|---|---|
| `x := x` inside loops | Unnecessary from `go 1.22` on: each iteration has its own variable |
| `for i := 0; i < n; i++` | `for i := range n` (1.22) |
| `sort.Slice` | `slices.SortFunc(xs, func(a, b T) int { return cmp.Compare(a.N, b.N) })` |
| Hand-written contains, max, map copy | `slices.Contains`, `max(a, b)`, `maps.Clone` |
| `gorilla/mux` for simple routing | `mux.HandleFunc("GET /users/{id}", h)` and `r.PathValue("id")` (1.22) |
| `log.Printf` in services | `log/slog` with key and value pairs |
| `var e *MyErr; errors.As(err, &e)` | `e, ok := errors.AsType[*MyErr](err)` (1.26) |
| Helper `ptr(v)` | `new(v)` with a value (1.26) |
| `wg.Add(1); go func(){ defer wg.Done()... }()` | `wg.Go(func(){...})` (1.25) |
| `for i := 0; i < b.N; i++` | `for b.Loop() { }` (1.24) |
| `context.Background()` in tests | `t.Context()` (1.24) |
| `time.Sleep` in tests of concurrent code | `testing/synctest` with a fake clock (1.25) |
| `tools.go` | `go get -tool`, then `go tool name` (1.24) |
| `omitempty` on `time.Time` or a struct | `omitzero` (1.24). `omitempty` never leaves them out |
| `google/uuid` for new IDs | `uuid` in the standard library (1.27) |
| `ReverseProxy.Director` | `Rewrite` (`Director` lets clients strip headers) |

## Errors

- Wrap with what you were doing: `fmt.Errorf("load config %s: %w", path, err)`. No "failed to" at each level, since they pile up into one long line.
- `%w` makes the inner error part of your API. Use `%v` to hide it.
- Compare with `errors.Is`, not `==`.
- Return a literal `nil`. A nil `*MyErr` in an `error` variable is not equal to nil.
- Handle an error once: return it or log it.
- `defer f.Close()` loses write errors. For files you wrote: `if err := f.Close(); err != nil`. `defer` in a loop runs only when the function ends.
- Panic only for programming mistakes. A panic in any goroutine ends the whole program, and `recover` works only in that same goroutine.

## Goroutines

Before you write `go`, know how it ends. Every send and receive that might wait needs a way out:

```go
select {
case out <- v:
case <-ctx.Done():
	return ctx.Err()
}
```

- Groups with errors: `errgroup.WithContext`, `g.SetLimit(8)`. It's `golang.org/x/sync/errgroup`.
- The sender closes a channel, never the receiver. Sending on a closed channel panics.
- A map that's written while another goroutine reads ends the program with a fatal error that can't be recovered.
- Don't copy a struct that contains a `sync.Mutex`. `go vet` reports it. Methods on it need pointer receivers.
- `ctx` is the first parameter, not a struct field. Always call `cancel`, usually with `defer`.
- Leaks: since 1.27 the `goroutineleak` profile lists goroutines that can never continue: `/debug/pprof/goroutineleak`.

## HTTP

- `http.DefaultClient` and `http.ListenAndServe` have no timeouts. Set `http.Client{Timeout: 10 * time.Second}`, and on the server `ReadHeaderTimeout`, `ReadTimeout`, `WriteTimeout` and `IdleTimeout`.
- Close `resp.Body` also when the status is an error, and check `resp.StatusCode`, because a 500 isn't an `err`.
- After `http.Error(...)` you need `return`.
- Limit input with `http.MaxBytesReader`.
- Stop with `signal.NotifyContext` and `srv.Shutdown(ctx)`. `ListenAndServe` then returns `http.ErrServerClosed`, which isn't a failure.

## JSON

Only exported fields are encoded. Numbers decoded into `any` become `float64`, so large ids lose digits: decode into a struct or call `UseNumber`. A missing field and a zero value look the same, so use a pointer when the difference matters. A nil slice is encoded as `null`. If clients expect `[]`, make an empty one. `encoding/json/v2` (1.27) encodes nil slices as `[]`, matches names by exact case and rejects duplicate keys. Switching an existing API to it changes its output.

## Design

- Small interfaces, declared where they're used, not beside the implementation. Return concrete types.
- Don't create an interface for a single implementation, unless a test needs to replace something slow or remote.
- Name packages after what they provide. No `utils`, `common` or `models`. `cmd/name/main.go` stays thin, the rest goes to `internal/`. The `pkg/` folder isn't required by anything.
- Generics for containers and slice helpers. If an interface with a method does it, use that.
- Appending to a sub-slice can overwrite the parent's elements: cut with `s[:n:n]` or `slices.Clone`.
- Useful zero values instead of constructors. Options as a struct, or functional options when there are many.

## Check

```powershell
go vet ./...
go test -race -count=1 ./...
go mod tidy
gofmt -l .
```

`-race` needs cgo and a C compiler on Windows. If there's none, say that it wasn't run. `-count=1` avoids cached results. Run `staticcheck` or `golangci-lint` if the project has a config for it. For services add `govulncheck ./...`.
