---
name: python-projects
description: Set up and write current Python - pyproject, uv, ruff, typing, asyncio, packaging. Use for Python scripts, packages or tools. For web APIs use fastapi-services.
---

# Python projects and scripts

Checked against Python 3.15 and uv 0.14 (December 2026). Look at `requires-python` before using newer syntax. 3.10 is out of support.

## Setup

Use what the project uses. A `uv.lock` means uv, `poetry.lock` means Poetry, `requirements.txt` with nothing else means pip in a virtual environment. Don't add a second tool.

New project:

```powershell
uv init --package invoices     # src layout with a build system and a command
cd invoices
uv add httpx
uv add --dev pytest ruff
uv run pytest
```

- `uv run` creates and updates the environment itself. Don't activate anything, and don't use `uv pip install` in such a project, because it bypasses the lockfile.
- One file with dependencies needs no project: `uv add --script tool.py rich`, then `uv run tool.py`. The dependencies are stored in a comment block at the top.
- Tools: `uvx ruff check`, without installing.
- Everything goes into `pyproject.toml`. Don't create `setup.py`, `setup.cfg` or `MANIFEST.in` for new code.
- Tests import the installed package. `sys.path.insert` and `PYTHONPATH` tricks are a sign that it isn't installed.
- On Windows, `python` can be a Microsoft Store stub that prints nothing useful. `py -0p` lists the real installations.

## Types and data

- Write `list[int]`, `str | None`, `dict[str, Any]`. `List`, `Optional` and `Union` from `typing` are the old form.
- Generics since 3.12: `def first[T](xs: Sequence[T]) -> T`, and `type Pair = tuple[int, int]`.
- Take `Sequence`, `Mapping` or `Iterable` as parameters, and return `list` or `dict`. A `str` is also an `Iterable[str]`, a frequent bug when one string is passed instead of a list.
- Internal records: `@dataclass(slots=True, frozen=True)`. Data from outside: Pydantic, or a hand-written check. A dataclass doesn't check types.
- Mutable defaults such as `def f(x=[])` are shared between calls. In a dataclass use `field(default_factory=list)`.
- `StrEnum` for string constants, `match` for shapes of data, not as a replacement for a dictionary lookup.
- From 3.14 annotations are evaluated only when asked for, so `from __future__ import annotations` is unnecessary there.

## Things that go wrong

- **Encoding:** until 3.14, `open()` on Windows uses the system code page. Always write `encoding="utf-8"`. When you print to a pipe, use `python -X utf8` or `sys.stdout.reconfigure(encoding="utf-8")`. Files for `csv` need `newline=""`.
- **subprocess:** `subprocess.run([...], check=True, capture_output=True, text=True, encoding="utf-8", timeout=60)`. Without `check=True` a failure passes silently. On Windows `npm` and other `.cmd` files aren't found by that name, so resolve them with `shutil.which("npm")`. Avoid `shell=True`.
- **multiprocessing:** Windows starts a fresh interpreter, so the entry point needs `if __name__ == "__main__":`, and arguments must be picklable. Since 3.14 Linux no longer uses `fork` by default either.
- **Closures in loops:** `lambda: f(i)` sees the last `i`. Bind it with `lambda i=i: f(i)`.
- **Import name against package name:** `yaml` is `pyyaml`, `cv2` is `opencv-python`, `PIL` is `pillow`. A local file named `random.py` or `email.py` shadows the standard library.
- **Floats:** `round(2.5)` is 2. Use `Decimal("0.10")` for money, built from strings.
- **Paths:** `pathlib` throughout. `Path(__file__).parent` for files beside the code, `importlib.resources.files(pkg)` for data in a package.
- `datetime.utcnow()` is deprecated: `datetime.now(timezone.utc)`.
- Removed from the standard library in 3.12 and 3.13: `distutils`, `imp`, `asyncore`, `cgi`, `crypt`, `telnetlib`, `pipes`.

## asyncio

- Start with `asyncio.run(main())`. `get_event_loop()` raises when no loop is running, since 3.14.
- Groups of tasks: `async with asyncio.TaskGroup() as tg:`. Failures arrive as an `ExceptionGroup`, so catch them with `except* ValueError`. Time limits: `async with asyncio.timeout(5):`.
- One blocking call (`requests`, `time.sleep`, a large `json.loads`) stops everything. Use an async client or `await asyncio.to_thread(f, x)`.
- One `httpx.AsyncClient` for the life of the program, not one per request. Its default timeout is 5 seconds, `requests` has none.
- Don't make a script async for three sequential requests.

## Speed

Look at the algorithm and the data structure first: `x in list` inside a loop, `+=` on strings, `pandas` row by row. For numbers use NumPy, for several cores `ProcessPoolExecutor`. The free-threaded build (3.14 and later, `python3.14t`) runs threads in parallel, but only if every C extension supports it.

A slow start usually comes from imports: `python -X importtime -c "import app"`. From 3.15, `lazy import pandas` at the top of the file defers it. Before that, import inside the function.

## Command line tools

`argparse` is enough for a few options. Return an exit code from `main()` with `raise SystemExit(main())`, print results to stdout and messages to stderr. Register the command in `[project.scripts]`.

Logging: `log = logging.getLogger(__name__)` in modules, `basicConfig` only in the entry point, and `log.exception("...")` inside `except`.

## Check

```powershell
uv run ruff check --fix
uv run ruff format
uv run mypy src          # or pyright, whichever the project uses
uv run pytest -q
```

Ruff replaces black, isort and flake8. If the project doesn't use a formatter, leave formatting alone. For a package, run `uv build` and try the wheel elsewhere: `uvx --from dist/invoices-0.1.0-py3-none-any.whl invoices`. That finds missing data files and undeclared dependencies, which tests from the source folder don't.
