---
name: fastapi-services
description: Build Python web APIs with FastAPI, Pydantic 2 and SQLAlchemy 2 - dependencies, sessions, async rules, validation. Use for FastAPI code or old Pydantic 1 style.
---

# FastAPI services

Checked against FastAPI 0.168, Pydantic 2.14 and SQLAlchemy 2.1 (December 2026). FastAPI breaks things in its 0.x releases, so pin the version and read the release notes before raising it. Several releases in October 2026 changed how defaults, `null` and form fields are handled. FastAPI no longer supports `pydantic.v1` models.

## `def` or `async def`

This decides whether one slow request stops all others.

| The handler calls | Write |
|---|---|
| Only async libraries (`httpx.AsyncClient`, async SQLAlchemy, asyncpg) | `async def` |
| Anything blocking (`requests`, sync SQLAlchemy, `boto3`, files, pandas) | plain `def`. It runs in a thread pool of 40 |
| Both | `async def`, with `await run_in_threadpool(f, x)` for the blocking part |
| Computing for more than about 100 ms | A worker process or job queue |

`async def` with a blocking call is the worst combination, and it works perfectly with one user.

## Pydantic 2 names

| Version 1 | Version 2 |
|---|---|
| `.dict()`, `.json()` | `.model_dump()`, `.model_dump_json()` |
| `parse_obj`, `parse_raw` | `model_validate`, `model_validate_json` |
| `class Config: orm_mode = True` | `model_config = ConfigDict(from_attributes=True)` |
| `@validator` | `@field_validator("x")` plus `@classmethod` |
| `@root_validator` | `@model_validator(mode="after")`, a method that returns `self` |
| `constr(...)`, `conint(...)` | `Annotated[str, Field(min_length=1)]` |
| `BaseSettings` in pydantic | `from pydantic_settings import BaseSettings` |

`Optional[str]` without a default is a required field that may be null. Write `str | None = None` if it can be missing. Unknown fields are ignored silently. Use `extra="forbid"` where a typing error should be reported.

Use separate models for input, stored data and output. One shared model lets clients set `is_admin` and shows them `password_hash`.

For `PATCH`, use `body.model_dump(exclude_unset=True)`. It's the only way to tell "not sent" from "sent as null".

## Dependencies

```python
SessionDep = Annotated[AsyncSession, Depends(get_session)]
UserDep = Annotated[User, Depends(current_user)]

@router.get("/orders/{order_id}")
async def read_order(order_id: int, session: SessionDep, user: UserDep) -> OrderOut:
    order = await session.scalar(select(Order).where(Order.id == order_id, Order.account_id == user.account_id))
    if order is None:
        raise HTTPException(404, "Order not found")
    return order
```

- The return annotation filters the output and appears in the docs. With an ORM object, `OrderOut` needs `from_attributes=True`.
- Apply login to a whole router with `APIRouter(dependencies=[Depends(current_user)])`, so that a new route can't forget it.
- Fixed paths come before variable ones: `/orders/export` after `/orders/{order_id}` gives a 422.

## Start and stop

`@app.on_event` is deprecated. Shared clients and pools are created in the lifespan:

```python
@asynccontextmanager
async def lifespan(app: FastAPI):
    async with httpx.AsyncClient(timeout=10) as client:
        yield {"http": client}      # available as request.state.http
    await engine.dispose()

app = FastAPI(lifespan=lifespan)
```

## Database

```python
engine = create_async_engine(url, pool_pre_ping=True)
Session = async_sessionmaker(engine, expire_on_commit=False)

async def get_session():
    async with Session() as session:
        yield session
```

- One session per request. Never share one between tasks of a `gather` or `TaskGroup`.
- `expire_on_commit=False`: otherwise reading an attribute after `commit()` triggers a load, which fails in async code with `MissingGreenlet`. Relationships have the same problem: load them explicitly with `options(selectinload(Order.lines))`.
- Commit inside the handler or service, not after the `yield`. The code after `yield` can run after the response has been sent, so the client would see success for a failed commit.
- Old: `session.query(Order).filter_by(...)`. Now: `select(Order).where(...)` with `session.scalars(...)`. Models use `Mapped[int] = mapped_column(...)`.
- Connections: pool size times worker processes must stay under the database limit.
- Schema changes go through Alembic, not `create_all`. Read what `--autogenerate` writes: a rename appears as drop and add.

## Errors and background work

- Turn domain errors into responses in one place, with `@app.exception_handler(OutOfStock)`.
- Override the handler for `RequestValidationError` if the error format must match the rest of the API.
- `BackgroundTasks` runs in the same process, and is lost on restart. That's enough for a log entry or a non-critical email. Use a queue for anything that must happen.
- With several workers, everything in memory (caches, WebSocket lists, rate limits) exists once per process.

## Uploads and CORS

- `UploadFile` is spooled to disk, but `await file.read()` loads it whole. Read in chunks and stop at the limit. The size limit itself belongs in the proxy as well.
- `allow_origins=["*"]` together with `allow_credentials=True` is unsafe: list the origins. If a browser reports a CORS error on a 500, the real fault is the 500, whose response has no CORS headers.

## Tests

```python
@pytest.fixture
async def client(session):
    app.dependency_overrides[get_session] = lambda: session
    async with AsyncClient(transport=ASGITransport(app=app), base_url="http://test") as c:
        yield c
    app.dependency_overrides.clear()
```

`ASGITransport` doesn't run the lifespan. Use `with TestClient(app) as c:` when the test needs it. `TestClient` now warns that it wants the `httpx2` package instead of `httpx`. The `AsyncClient(app=app)` form was removed from httpx.

## Check

Run `fastapi dev` and look at `/docs`: every route should show the right models, status codes and lock symbol. Then find blocking calls: send 20 parallel requests to the slowest route while calling a trivial one such as `/health`. If `/health` slows down, something blocks the loop. Finally request an object that belongs to somebody else.
