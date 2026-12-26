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
                                  ┌─────────────────────────────┐
                                  │  frontend (nginx + Vite SPA)│
                                  └──────────────┬──────────────┘
                                                 │ /auth, /api, /ws
                                                 ▼
                                  ┌─────────────────────────────┐
                                  │  gateway       (Rust · axum)│
                                  │  auth · reverse-proxy · WS  │
                                  │  rate-limit · idempotency   │
                                  │  correlation                │
                                  └──────┬───┬────────┬──────────┘
                                         │   │        │
                ┌────────────────────────┘   │        └────────────────────────┐
                │                            │                                 │
                ▼                            ▼                                 ▼
   ┌────────────────────┐    ┌────────────────────┐                ┌────────────────────┐
   │  room-service      │    │  doc-service       │                │  latex-service     │
   │  (Rust · axum)     │    │  (Rust · axum)     │                │  (Rust · axum)     │
   │  Mongo + Postgres  │    │  Postgres + Redis  │                │  pdflatex + DOCX   │
   └────────┬───────────┘    └────────┬───────────┘                └────────┬───────────┘
            │                         │                                  │
            └─────────► RabbitMQ (ed.events, ed.events.dlx) ◄───────────┘
                              │
                              ▼
                  ┌──────────────────────────┐
                  │  Postgres + Mongo + Redis │
                  └──────────────────────────┘
```

- **`packages/`** -- 9 reusable Rust crates (the "DULL" services).
- **`backend/`** -- room, document, LaTeX, and identity services.
- **`gateway/`** -- Rust (axum): browser sessions, reverse-proxy, WS proxy, rate-limit, idempotency.
- **`infra/`** -- docker-compose, Dockerfiles, secret generation.
- **`frontend/`** -- account and editor UI, with same-origin requests to the gateway.

The detailed design lives in **[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)**.

---

## Repository layout

```
Document-editor/
├── Cargo.toml                  # umbrella workspace
├── rust-toolchain.toml
├── packages/                   # 9 reusable Rust crates
│   ├── domain/                 # ed-domain       -- pure types
│   ├── contracts/              # ed-contracts    -- wire types, topics, events
│   ├── errors/                 # ed-errors       -- AppError + ProblemDetails
│   ├── observability/          # ed-observability-- tracing + correlation
│   ├── auth/                   # ed-auth         -- internal tokens + revocation
│   ├── cache/                  # ed-cache        -- Redis + RateLimiter
│   ├── persistence-postgres/   # ed-...          -- sqlx + outbox + RowStamp
│   ├── persistence-mongo/      # ed-...          -- MongoDB conventions
│   └── messaging-rabbitmq/     # ed-...          -- lapin + OutboxRelay
├── backend/                    # 4 Rust services
│   ├── room-service/           # whiteboards + WS
│   ├── doc-service/            # documents + WS (CRDT)
│   ├── latex-service/          # pdflatex + DOCX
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

# 2. Write random secrets to infra/.env (once)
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

Prerequisites: **Rust 1.81+**, **PostgreSQL 16+**, **MongoDB 7+**,
**Redis 7+**, **RabbitMQ 3.13+**.

```bash
# 1. Build the workspace
cargo build --workspace

# 2. Run unit tests (no infrastructure required)
cargo test --workspace --exclude '*-integration-tests' --exclude '*-end-to-end-tests'

# 3. Run integration tests (testcontainers -- spin up real infra)
cargo test --workspace --features integration

# 4. Start an individual service
cd backend/room-service
DATABASE_URL=postgres://ed:ed@localhost:5432/ed \
  MONGO_URL=mongodb://localhost:27017/ed \
  REDIS_URL=redis://localhost:6379 \
  RABBITMQ_URL=amqp://guest:guest@localhost:5672/ \
  cargo run
```

For the **gateway**:

```bash
cargo run -p gateway    # builds + runs on :8080 with auto-reload via cargo-watch
cargo test -p gateway
```

---

## Crate map

| Crate                      | Purpose                                                  | Public surface                                  |
|----------------------------|----------------------------------------------------------|-------------------------------------------------|
| `ed-domain`                | Pure types: entities, value objects, IDs, errors         | `Room`, `Document`, `RoomId`, `DocumentId`, ...  |
| `ed-contracts`             | Wire types: envelope, topic catalog, event payloads      | `EventMessage<T>`, `Topics`, `events::*`        |
| `ed-errors`                | `AppError` -> RFC-7807 ProblemDetails                    | `AppError`, `ProblemDetails`                    |
| `ed-observability`         | `tracing` + correlation + OTel plumbing                  | `init_tracing`, `correlation::*`                |
| `ed-auth`                  | Tokens between services, user lookup, access revocation  | `require_user`, `User`, `Revocations`           |
| `ed-cache`                 | `deadpool-redis` + token-bucket rate limiter + sessions  | `Cache`, `RateLimiter`, `Session`               |
| `ed-persistence-postgres`  | sqlx + outbox table + RowStamp + migrations              | `PlatformDb`, `OutboxStore`, `make_outbox`      |
| `ed-persistence-mongo`     | MongoDB driver + conventions + `MongoRepo<T>`            | `MongoDb`, `MongoRepo<T>`, `AuditFields`        |
| `ed-messaging-rabbitmq`    | lapin + type-resolver + `OutboxRelayService`             | `IEventBus`, `Topology`, `OutboxRelayService`   |

Dependency direction (no cycles):

```
errors  domain  contracts  observability
   │      │         │            │
   └──────┴────┬────┴────────────┘
              ▼
   auth  cache  persistence-mongo
              │
              ▼
       persistence-postgres
              │
              ▼
       messaging-rabbitmq
              │
              ▼
      backend/{room,doc,latex}-service
```

---

## RabbitMQ topology

Services publish to the durable topic exchange `ed.events`, which they declare
themselves. Nothing subscribes yet, so the broker discards the events.

Routing-key convention: **`<bounded-context>.<aggregate>.<event>`** --
e.g. `room.created`, `document.commit_recorded`,
`latex.compile.succeeded`.

The outbox pattern in `ed-persistence-postgres` + `ed-messaging-rabbitmq`
guarantees at-least-once delivery: business writes and outbox rows are
committed in the same DB transaction; the relay polls the outbox, publishes
to RabbitMQ, and marks rows as `Sent` on broker ack. Consumers must dedupe
on `OutboxMessage.Id`.

---

## Configuration

The Compose stack reads `infra/.env` (written by `gen-env`). To run a service
by hand, set these yourself:

| Variable                        | Used by                                   |
|---------------------------------|-------------------------------------------|
| `DATABASE_URL`                  | room, document, LaTeX, identity services  |
| `MONGO_URL`                     | room service                              |
| `REDIS_URL`                     | gateway, LaTeX service                    |
| `RABBITMQ_URL`                  | room, document, LaTeX services            |
| `INTERNAL_SERVICE_TOKEN_SECRET` | every service; at least 32 characters     |
| `IDENTITY_SERVICE_URL`          | gateway, room and document services       |
| `EDITOR_ORIGIN`                 | gateway                                   |
| `GATEWAY_TRUST_PROXY`           | gateway, behind a proxy that sets `X-Forwarded-For` |
| `RUST_LOG`                      | every service                             |

See `infra/.env.example`.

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
