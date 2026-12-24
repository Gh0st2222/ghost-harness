---
name: rust-code
description: Write current Rust - ownership choices, error types, async with Tokio, traits, Cargo setup. Use when writing or fixing Rust, including borrow checker errors and non-Send futures.
---

# Writing Rust

Checked against Rust 1.100 (November 2026). Before using anything marked with a version below, look at `rust-version` in `Cargo.toml` and `rust-toolchain.toml`.

## Fix borrow errors by changing the shape

Adding `.clone()` or `Rc<RefCell<_>>` until it compiles is the most common weak spot in generated Rust. Try in this order:

1. **Shorten the borrow.** Copy out the small value you need (`let id = item.id;`) before calling a `&mut self` method.
2. **Borrow fields, not `self`.** `self.a.iter()` and `self.b.push()` can overlap, but two methods taking `self` can't. Turn a helper into a free function that takes the fields it needs.
3. **Take the value out** and put it back: `std::mem::take(&mut self.items)`, `Option::take`, `std::mem::replace`.
4. **Collect first, change second**, when changing a container while walking it. Or `retain`, `extract_if` (1.87 for `Vec`).
5. **Use ids or indices** into a `Vec` or slot map for graphs, trees with parents and anything mutually linked.
6. Clone, if it's small or rare. `Arc` when several threads or tasks own it.

`Rc<RefCell<_>>` moves the error to run time, as a panic. Use it only for truly shared ownership in one thread.

## Signatures

- Parameters: `&str`, `&[T]`, `&Path`. If the function stores the value, take `String` or `impl Into<String>`. Never `&String` or `&Vec<T>`.
- Return owned values or `impl Iterator<Item = T> + '_`. Structs with lifetimes spread through the whole program, so start with owned fields.
- In edition 2024, `impl Trait` in return position captures all input lifetimes. Write `+ use<'a, T>` to limit it.
- Prefer enums to `Box<dyn Trait>` when you know all the cases.
- Newtypes for ids and units: `struct UserId(u64);`.

## Errors

Library: an enum with `thiserror` 2. Application: `anyhow` with `.context("...")`. Don't return `Box<dyn Error>` or `String` from new code.

`unwrap()` only in tests. For an invariant use `expect("reason it can't fail")`. Indexing `v[i]`, `/`, slicing a `str` at a byte offset and `RefCell::borrow_mut` also panic, so use `get`, `checked_div` and `split_at_checked` on outside data. Integer overflow wraps silently in release builds: use `checked_`, `saturating_` or `strict_` (1.91).

## Async with Tokio

- **"future is not Send":** something non-Send lives across an `.await`, usually a `std::sync::MutexGuard`, `Rc` or `RefCell` borrow. End it before the `.await`, with a block or `drop(guard)`.
- `std::sync::Mutex` is right when the lock isn't held across an `.await`. Use `tokio::sync::Mutex` only if it must be.
- Blocking calls (file system, `std::process`, SQLite, heavy computing over about 100 µs) stall every task on that thread. Use `tokio::task::spawn_blocking`.
- Calling `block_on` inside a runtime panics. Go async up to `main`, or run a separate thread.
- `async fn` in traits works without a macro since 1.75, but such a trait can't be used as `dyn`. For `dyn`, use the `async-trait` crate or return a boxed future. If callers must spawn it, declare `fn f(&self) -> impl Future<Output = T> + Send;`.
- `tokio::spawn` needs `'static`: clone an `Arc` before `async move`. Keep the handle, or errors and panics vanish. For groups use `JoinSet`.
- Dropping a future cancels it at its last `.await`. In `select!` loops this loses half-read data.

## Outdated habits

| Old | Now |
|---|---|
| `lazy_static!`, `once_cell` | `std::sync::LazyLock` (1.80), `OnceLock` |
| Nested `if let` | let chains: `if let Some(x) = a && x > 3 { }` (edition 2024, 1.88) |
| `extern crate`, `#[macro_use]` | `use` |
| `#[async_trait]` everywhere | native `async fn` in traits, when no `dyn` is needed |
| `#[allow(...)]` | `#[expect(..., reason = "...")]`, which warns once it's no longer needed (1.81) |
| `format!("{}", x)` | `format!("{x}")` |
| `assert!(matches!(a, P))` | `assert_matches!(a, P)`, which prints the value (1.96) |
| `cfg-if` | `cfg_select!` (1.95) |
| `fs2` or `fs4` for file locks | `File::lock`, `try_lock` (1.89) |
| `std::env::set_var` anywhere | Is `unsafe` in edition 2024. Pass the setting, or use `Command::env` |
| `chrono` by reflex | `jiff` for new code with time zones. Stay with what the project has |

Start new crates with `edition = "2024"`.

## Cargo

- Add dependencies with `cargo add name --features x`, so that the version comes from the registry and not from memory. Then read the API in `cargo doc -p name` or in `~/.cargo/registry/src`.
- Features must only add things. Two features that exclude each other break as soon as another crate enables both.
- In a workspace, put versions into `[workspace.dependencies]`, and lints into `[workspace.lints]` with `lints.workspace = true` in each member.
- Edition 2024 workspaces choose resolver 3 by themselves, which prefers versions that fit your `rust-version`. A virtual workspace has no edition, so set `resolver = "3"` there.
- Commit `Cargo.lock`, for libraries too.

## Unsafe

Every `unsafe` block gets a `// SAFETY:` comment that says why the conditions hold. In edition 2024, `extern` blocks must be `unsafe extern`, and `#[no_mangle]` is `#[unsafe(no_mangle)]`. References to `static mut` are denied: use an atomic, `Mutex`, `OnceLock` or `&raw mut`. Run tests that touch unsafe code under `cargo +nightly miri test` where possible.

For the Windows API use the `windows` crate (safe wrappers, `Result`) or `windows-sys` (raw, compiles faster). Each function needs its module enabled as a feature, for example `Win32_UI_WindowsAndMessaging`. "Unresolved import" there means a missing feature.

## Check

```powershell
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

Note `--all-targets`: without it, tests, examples and benches aren't linted. Then search your diff for `.clone()`, `unwrap()`, `Arc<Mutex<` and `'static`, and be able to give a reason for each.
