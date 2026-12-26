# Architecture

How the editor works today: its parts, how they talk to each other, what they
store and what limits them. To run it, see the [README](../README.md).

## 1. The parts

```mermaid
flowchart LR
  B["Browser<br/>React app"] -->|"HTTP + WebSocket<br/>:5173"| N["nginx<br/>(frontend)"]
  N -->|"/auth /api /ws"| G["gateway"]
  G --> I["identity-service"]
  G --> D["doc-service"]
  G --> R["room-service"]
  G --> L["latex-service"]
  D -.->|"look up by email"| I
  R -.->|"look up by email"| I
  G --> RD[("Redis")]
  I --> PG[("PostgreSQL")]
  D --> PG
  R --> MG[("MongoDB")]
  D --> MQ{{"RabbitMQ"}}
```

The gateway and the services are written in Rust (axum), and each part runs in
its own container. Only nginx (`127.0.0.1:5173`) and the gateway (`127.0.0.1:8080`) are
published to the host.

| Part | What it does | What it stores |
|---|---|---|
| nginx | Serves the built React app, forwards `/auth`, `/api` and `/ws`, sets the security headers | nothing |
| gateway | The only way into the backend: sessions, origin check, rate limits, idempotency, HTTP and WebSocket proxy | Redis: sessions, rate-limit counters, replayed responses |
| identity-service | Accounts and password checks (Argon2id) | PostgreSQL, schema `identity` |
| doc-service | Text documents, who may open them, live editing | PostgreSQL, schema `documents` |
| room-service | Rooms, shared by the whiteboard and LaTeX, live editing, saved versions | MongoDB, database `ed` |
| latex-service | Compiles to PDF (`pdflatex`) and DOCX (`pandoc`) | nothing |

Each service owns its data. No service reads another's tables or collections.

## 2. Who is asking

```mermaid
sequenceDiagram
  participant B as Browser
  participant G as gateway
  participant I as identity-service
  participant S as doc / room / latex
  B->>G: POST /auth/login
  G->>I: check the password (gateway secret)
  I-->>G: user id and email
  G-->>B: cookie ed_session (HttpOnly, SameSite=Strict, 8 h)
  B->>G: any later request, with the cookie
  G->>G: look the session up in Redis, check the origin
  G->>S: the request, with a token naming the user
  S->>S: verify the token, then check membership
```

- The gateway strips whatever credentials the browser sent and adds a token that
  names the user, is valid for 60 seconds, and is signed with a secret only the
  addressed service holds. A service cannot use what it receives against another.
- The `Origin` header must match `EDITOR_ORIGIN` for every request that changes
  something, for every socket and for any request that sends the header.
- Looking accounts up by email (to share something) uses a separate secret that
  cannot register or verify anybody.

### Access to a document or room

Each has a list of members with the role `owner` or `member`. Every member can
read, edit, rename and leave; only the owner can invite, remove others and
delete. Somebody who is not a member gets the same answer as for something that
does not exist.

Open sockets follow the same rules. A service closes them with `4403` when a
member is removed or the item deleted, and the gateway closes them with `4401`
when the session is signed out (at once) or expires (checked every 30 s).

## 3. Live editing

Documents, LaTeX sources and whiteboards are [Yjs](https://yjs.dev) documents.
The browser uses `y-websocket`; the services use `yrs`. Concurrent and offline
edits merge without a winner.

```mermaid
sequenceDiagram
  participant A as Editor A
  participant S as doc-service or room-service
  participant B as Editor B
  A->>S: open socket (membership checked)
  S-->>A: sync step 1 (what the server has)
  A->>S: sync step 1 (what A has)
  S-->>A: sync step 2 (what A lacks)
  A->>S: update
  S->>S: append to the log
  S-->>B: update
  S-->>A: stored (custom message 100)
  A->>S: awareness (cursor, name)
  S-->>B: awareness, relayed and never stored
```

- **Stored before shown.** An update is written to the log before anybody else
  receives it. The `stored` message is what turns the editor's badge to "Saved".
- **One log per item.** `documents.document_updates` in PostgreSQL,
  `room_updates` in MongoDB. A log with more than 200 entries is merged into one
  the next time somebody opens it.
- **What a document holds.** A text document is one rich-text fragment (TipTap).
  A room holds a text named `latex`, an array of shapes and a map of how far each
  shape has been moved.
- **Older content.** A room's LaTeX saved before Yjs becomes its first update. A
  document's saved HTML is imported by the first person who opens it.
- **Versions.** "Save version" stores a copy of the LaTeX source in the room,
  separately from the log. The newest 50 are kept.

### One instance of each service

Who is connected to which document is kept in the memory of the process
(`packages/collab/src/hub.rs`). Two copies of `doc-service` or `room-service`
would not see each other's editors. Running more than one needs a shared
publish/subscribe channel first.

## 4. LaTeX

There are two renderers, and they do not give identical results.

| | Preview pane, "Save as PDF" | "Compile with LaTeX", "Save as DOCX" |
|---|---|---|
| Runs in | the browser | latex-service |
| How | text rules and KaTeX | `pdflatex` or `pandoc` |
| Result | an approximation | the real thing |

**Preview.** The source may have been written by somebody else, so it is rendered
in a frame with `sandbox="allow-scripts"`: it has an opaque origin and cannot
reach the application or its cookie. The frame is one self-contained file, built
by `frontend/scripts/build-preview.mjs`, whose content security policy allows no
requests and only the scripts it was built with.

**Compiler.** Each run gets an empty temporary directory, no shell escape,
restricted file access and a time limit. The container is read-only with a
memory and process limit. One compilation per user at a time.

## 5. Events

doc-service records `document.created`, `.updated` and `.deleted` in an
`outbox_messages` table, and a background task publishes them to the RabbitMQ
exchange `ed.events`.

**Nothing consumes them.** The pipeline is a starting point for features such as
notifications or an audit log. Until one exists, RabbitMQ could be removed
without any visible change.

## 6. Limits

| Limit | Value |
|---|---|
| Stored document or room | 4 MiB, then the socket closes with `4413` |
| Saved version | 256 KiB each, 50 per room |
| Owned documents / rooms | 1000 / 200 |
| Members per item | 50 |
| LaTeX source / compile time / output | 1 MiB / 30 s / 16 MiB |
| People compiling or waiting to | 8 |
| Sign-in and registration | 10 per minute |
| Writes / reads / compilations | 60 / 300 / 20 per minute |
| New sockets | 60 per minute |

Rate limits count per signed-in user, or per address before signing in. A write
sent with an `Idempotency-Key` header is answered from Redis if repeated within
24 hours.

## 7. Code

### Shared crates (`packages/`)

| Crate | Contents |
|---|---|
| `ed-domain` | Ids, names and other types with rules, without I/O |
| `ed-contracts` | Event envelope and topics |
| `ed-errors` | `AppError` and problem responses |
| `ed-auth` | Internal tokens, the check that requires one, account lookup, revocations |
| `ed-collab` | The socket session, the in-process hub and the Yjs operations |
| `ed-service` | Listening and shutting down |
| `ed-observability` | Logging setup |
| `ed-persistence-postgres` | Connecting, the outbox |
| `ed-persistence-mongo` | Connecting, repository conventions |
| `ed-messaging-rabbitmq` | Publishing and the outbox relay |

Inside a service the layers are `handlers` (HTTP) → `service` (rules) →
`repository` (queries), with `app.rs` wiring them.

### Frontend (`frontend/src/`)

| Folder | Contents |
|---|---|
| `app/` | Routes, shell, theme and colours |
| `pages/` | One component per route |
| `features/` | Account, documents, rooms, sharing, canvas, LaTeX |
| `core/api/` | REST calls |
| `core/collab/` | The Yjs connection, presence and shared values |
| `shared/` | Components used by several features |

Server data is cached with TanStack Query, shared content lives in Yjs, and the
only other global state is the whiteboard's tool settings (Zustand).

## 8. Configuration

`infra/gen-env.sh` (or `.ps1`) writes the secrets and passwords into
`infra/.env`; [`infra/.env.example`](../infra/.env.example) lists them. The
services refuse to start without them.

## 9. Not there yet

The compose stack is for development. Before real use it needs:

- TLS in front of nginx;
- metrics and alerting (there are structured logs and health checks only);
- backups of PostgreSQL and MongoDB;
- the shared channel described in section 3, to run more than one instance;
- email verification and password reset.
