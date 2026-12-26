# Document-editor

A real-time collaborative document-editing platform. The legacy app was a
single Rust binary; the codebase has been refactored into a service-oriented
architecture with reusable Rust crates, four Rust services, a Rust
gateway, and a Docker-first local stack. Everything from the SPA to the
last backing service is Rust.

> **TL;DR** -- run `sh infra/gen-env.sh` once (PowerShell:
> `.\infra\gen-env.ps1`), then
> `docker compose -f infra/docker-compose.yml up`. The editor is at
> http://localhost:5173.

---

## Architecture at a glance

```
            frontend (nginx + Vite SPA)
                       │ /auth, /api, /ws
                       ▼
            gateway: sessions (Redis), rate limit, proxy
     ┌─────────────┬───┴──────────┬────────────────┐
     ▼             ▼              ▼                ▼
 identity      doc-service    room-service    latex-service
 Postgres      Postgres       MongoDB         no data
 (identity)    (documents)         
                   │ outbox
                   ▼
               RabbitMQ
```

Each service owns its data: identity and documents have separate PostgreSQL
schemas, rooms live in MongoDB, and the compiler keeps nothing.

- **`packages/`** -- reusable Rust crates.
- **`backend/`** -- room, document, LaTeX and identity services.
- **`gateway/`** -- browser sessions, reverse proxy, WebSocket proxy, rate limit, idempotency.
- **`infra/`** -- docker-compose, Dockerfiles, secret generation.
- **`frontend/`** -- account and editor UI, with same-origin requests to the gateway.

### Live editing

Documents, LaTeX sources and whiteboards are [Yjs](https://yjs.dev) documents,
so edits made at the same time, or while offline, merge instead of replacing one
another. The services speak the `y-websocket` protocol: they check access, store
each update before passing it on (PostgreSQL for documents, MongoDB for rooms),
merge stored updates now and then, and relay cursors. A stored document is
limited to 4 MiB.

Content written before this existed is kept: a room's committed LaTeX becomes the
first update of the room, and a document's saved HTML is imported by the first
person who opens it.

### Using the editor

- Every screen has its own address, so it can be bookmarked, shared with people
  who have access, and reached with the browser's back button.
- The badge in the header says whether your changes are stored: **Saved**,
  **Saving…**, **Offline, not saved yet** or **Not saved: too large**.
- Documents and rooms can be renamed by anyone they are shared with and deleted
  by their owner.
- Whiteboard: **V** select, **H** pan, **F** draw, **R** rectangle, **E**
  ellipse, **T** text, **X** eraser. The arrows move the selection (with Shift,
  further), Delete removes it, and Ctrl or Cmd with the wheel zooms. **Objects**
  lists the shapes, to work on the board from the keyboard or a screen reader.
- LaTeX rooms keep named versions: **Save version**, then **History** to read,
  copy or restore one.
- The editor follows the system's light or dark setting.

The detailed design lives in **[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)**.

---

## Repository layout

```
Document-editor/
├── Cargo.toml                  # umbrella workspace
├── rust-toolchain.toml
├── packages/                   # reusable Rust crates
│   ├── domain/                 # ed-domain       -- pure types
│   ├── contracts/              # ed-contracts    -- wire types, topics, events
│   ├── errors/                 # ed-errors       -- AppError + ProblemDetails
│   ├── observability/          # ed-observability-- tracing + correlation
│   ├── auth/                   # ed-auth         -- internal tokens + revocation
│   ├── collab/                 # ed-collab       -- live rooms + Yjs sync
│   ├── service/                # ed-service      -- startup and shutdown
│   ├── persistence-postgres/   # ed-...          -- schema pools + outbox
│   ├── persistence-mongo/      # ed-...          -- MongoDB conventions
│   └── messaging-rabbitmq/     # ed-...          -- lapin + OutboxRelay
├── backend/                    # 4 Rust services
│   ├── room-service/           # whiteboards + WS
│   ├── doc-service/            # documents + WS
│   ├── latex-service/          # pdflatex + DOCX, stateless
│   └── identity-service/       # email/password accounts and PostgreSQL migrations
├── gateway/                    # Rust API gateway (axum)
│   ├── src/{config,error,state,security,auth,proxy,ws,
│   │       middleware,health,app}.rs
│   └── tests/auth.rs
├── infra/
│   ├── docker-compose.yml      # the full local stack
│   ├── docker/Dockerfile.rust-service  # shared for all Rust services + gateway
│   └── gen-env.{sh,ps1}        # writes infra/.env with random secrets
├── frontend/                   # Vite + React
├── postman/                    # API collection and local environment
├── docs/
│   ├── ARCHITECTURE.md
│   └── refactor/done/          # per-issue tracking records
├── .github/workflows/
├── .gitignore
└── README.md
```

---

## Quick start (Docker)

Prerequisites: **Docker** (with Compose v2) and **~8 GB of free RAM**.

```bash
# 1. Clone
git clone https://github.com/DimonBel/Document-editor
cd Document-editor

# 2. Write random secrets to infra/.env (again after an update: adds new ones)
sh infra/gen-env.sh        # PowerShell: .\infra\gen-env.ps1

# 3. Build and bring up the whole stack
docker compose -f infra/docker-compose.yml up -d --build --wait

# 4. Tail logs
docker compose -f infra/docker-compose.yml logs -f

# 5. Verify
curl http://localhost:8080/healthz
```

Open [Document Editor](http://localhost:5173) and select **Create account**.
Enter an email address and a password of at least eight characters. Use the
same details to sign in later.

Identity stores accounts and Argon2id password hashes in its own PostgreSQL
schema. The gateway manages browser sessions in Redis and exposes the
registration and sign-in routes through the editor's origin. No mail service is
required.

A document or room is visible only to the person who created it and to the
people they invite by email with **Share**. Documents and rooms created before
this rule have no owner and are not shown to anyone.

To use a different browser port, set `EDITOR_PORT` and the corresponding
`EDITOR_ORIGIN` in `infra/.env`. For example, use `EDITOR_PORT=5180` and
`EDITOR_ORIGIN=http://127.0.0.1:5180`.

To **tear down** (keep volumes):

```bash
docker compose -f infra/docker-compose.yml down
```

To **tear down and reset data**:

```bash
docker compose -f infra/docker-compose.yml down -v
```

### Try the API with Postman

Import both files from [`postman/`](postman/):

- `Document-Editor.postman_collection.json`: every public endpoint, with tests,
  in an order that runs from top to bottom.
- `local.postman_environment.json`: the address of the local stack. Select it
  before running.

Test accounts and ids are generated and saved as collection variables, and the
session cookie is kept by Postman, so nothing has to be copied by hand.
WebSocket addresses are listed in the collection's description.

### What's running, and where

| Service          | Internal port | Host port | Notes                                      |
|------------------|---------------|-----------|--------------------------------------------|
| `frontend`       | 80            | 5173      | Vite SPA, nginx in production              |
| `gateway`        | 8080          | 8080      | Rust auth, reverse-proxy, WS proxy         |
| `room-service`   | 8080          | --        | Reachable via the gateway                  |
| `doc-service`    | 8080          | --        | Reachable via the gateway                  |
| `latex-service`  | 8080          | --        | Reachable via the gateway                  |
| `identity-service` | 8080        | --        | Accounts and password verification for the gateway |
| `postgres`       | 5432          | --        | Internal database `ed`                    |
| `mongo`          | 27017         | --        | Internal database `ed`                    |
| `redis`          | 6379          | --        | Internal cache/rate-limit                 |
| `rabbit`         | 5672          | --        | Internal AMQP                              |

---

## Local development (without Docker, for the Rust side)

Prerequisites: the Rust toolchain in `rust-toolchain.toml`, **PostgreSQL 16+**,
**MongoDB 7+**, **Redis 7+**, **RabbitMQ 3.13+**, and for compilation
`pdflatex` and `pandoc`.

```bash
cargo build --workspace
cargo test --workspace          # needs no running infrastructure

# One service; see "Configuration" for the variables of each.
MONGO_URL=mongodb://localhost:27017/ed \
  IDENTITY_SERVICE_URL=http://localhost:8081 \
  SERVICE_TOKEN_SECRET=... IDENTITY_LOOKUP_TOKEN=... \
  PORT=8082 cargo run -p room-service
```

---

## Tests

| What | Command | Needs |
|---|---|---|
| Rust unit and HTTP tests | `cargo test --workspace` | nothing |
| Documents and rooms against real databases | `cargo test -p doc-service -p room-service -- --ignored` | `DATABASE_URL` and `MONGO_URL` of disposable servers |
| Frontend lint and unit tests | `npm run lint` and `npm test` in `frontend/` | `npm ci` |
| Two people in two browsers | `npm run e2e` in `frontend/` | the running stack, and Chrome or Edge |
| The whole API | `sh infra/smoke.sh` | the running stack |

The browser tests use the browser already installed (Edge on Windows, Chrome
elsewhere; `E2E_BROWSER` overrides) and `E2E_BASE_URL`, which defaults to
`http://localhost:5173`.

---

## Crate map

| Crate                     | Purpose                                                 |
|---------------------------|---------------------------------------------------------|
| `ed-domain`               | Entities, value objects, ids, rules                     |
| `ed-contracts`            | Event envelope, topics and payloads                     |
| `ed-errors`               | `AppError` and RFC 7807 problem details                 |
| `ed-observability`        | `tracing` setup and correlation ids                     |
| `ed-auth`                 | Tokens between services, user lookup, access revocation |
| `ed-collab`               | In-process rooms with bounded queues for the sockets    |
| `ed-service`              | Environment, listening and graceful shutdown            |
| `ed-persistence-postgres` | A pool per schema and the outbox                        |
| `ed-persistence-mongo`    | MongoDB driver conventions                              |
| `ed-messaging-rabbitmq`   | Event bus and the outbox relay                          |

---

## Events

The document service records `document.created`, `document.updated` and
`document.deleted` in its outbox, in the same transaction as the change. A
relay publishes them to the durable topic exchange `ed.events` with
at-least-once delivery, so consumers must deduplicate on the message id.
Nothing subscribes yet, so the broker discards them.

---

## Configuration

The Compose stack reads `infra/.env` (written by `gen-env`). To run a service
by hand, set these yourself:

| Variable                | Used by                                              |
|-------------------------|------------------------------------------------------|
| `DATABASE_URL`          | identity and document services                       |
| `MONGO_URL`             | room service                                         |
| `REDIS_URL`             | gateway                                              |
| `RABBITMQ_URL`          | document service                                     |
| `IDENTITY_TOKEN_SECRET` | gateway and identity                                 |
| `IDENTITY_LOOKUP_TOKEN` | identity, document and room services                 |
| `SERVICE_TOKEN_SECRET`  | document, room and LaTeX services (each its own)     |
| `DOC_TOKEN_SECRET`, `ROOM_TOKEN_SECRET`, `LATEX_TOKEN_SECRET` | gateway, matching each service |
| `IDENTITY_SERVICE_URL`  | gateway, document and room services                  |
| `EDITOR_ORIGIN`         | gateway                                              |
| `GATEWAY_TRUST_PROXY`   | gateway, behind a proxy that sets `X-Forwarded-For`  |
| `LATEX_MAX_CONCURRENCY` | LaTeX service; default: one per CPU, from 2 to 4     |
| `RUST_LOG`              | every service                                        |

Secrets need at least 32 characters. See `infra/.env.example`.

### Updating an existing installation

Run `gen-env` again: it adds the new secrets and leaves the old values alone
(`INTERNAL_SERVICE_TOKEN_SECRET` is no longer read). On first start the
document service moves its tables from the `public` schema into `documents`
with their data. The old `public.outbox_messages` and `public._sqlx_migrations`
tables and the `ed_latex_artefacts` volume are no longer used and can be
removed.

---

## Operations

- **Logs**: `docker compose -f infra/docker-compose.yml logs -f <service>`
- **Restart one service**: `docker compose -f infra/docker-compose.yml restart <service>`
- **Rebuild one service**: `docker compose -f infra/docker-compose.yml build <service>`
- **Reset all state**: `docker compose -f infra/docker-compose.yml down -v`
- **Open Postgres**: `docker compose -f infra/docker-compose.yml exec postgres psql -U ed ed`
- **Open Mongo**: `docker compose -f infra/docker-compose.yml exec mongo mongosh -u ed -p` (password in `infra/.env`)
- **Open Redis**: `docker compose -f infra/docker-compose.yml exec redis redis-cli` (then `AUTH` with the password in `infra/.env`)

---

## Development workflow

The project is tracked on the GitHub Project board
(`<https://github.com/users/DimonBel/projects/6>`). Issues are organized by
milestone:

- `M0 Foundations` -- reusable crates
- `M1 Containers`  -- docker-compose, Dockerfiles, RabbitMQ topology
- `M2 Gateway`     -- Rust (axum) reverse-proxy + auth
- `M3 room-service`
- `M4 doc-service`
- `M5 latex-service`
- `M6 E2E + cutover`

Branch convention (mirrors `fix/ci-and-code-quality`):

- `feat/<scope>`         -- new feature
- `fix/<scope>`          -- bugfix
- `chore/<scope>`        -- non-functional change
- `refactor/<scope>`     -- internal restructuring
- `docs/<scope>`         -- documentation only

Commit convention: Conventional Commits (`feat:`, `fix:`, `chore:`, etc.).
The first line stays under 72 characters; the body explains *why*.

---

## License

MIT. See `LICENSE` (TBD -- not yet committed).

## Maintainers

- @DimonBel
