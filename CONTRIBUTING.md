# Contributing

The repository layout (one folder per app, shared files at the root) is described in
[ARCHITECTURE.md](ARCHITECTURE.md).

## Prerequisites

- [`mise`](https://mise.jdx.dev/) — the single entry point for local commands. It pins Node, pnpm, Swift and the
  Rust/iOS CLI tools, and exports the environment they rely on (`DATABASE_URL`, `BACKEND_PORT`, external API URLs).
  Run tasks through `mise run`, not `cargo`, `pnpm` or `sqlx` directly.
- A stable **Rust** toolchain (edition 2024).
- A **PostgreSQL 19** instance.
- For the iOS app only: **Xcode 26**.

## Setup

```bash
mise install                                            # toolchains — the postinstall hook also installs the lefthook git hooks
mise run setup                                          # install dependencies
cp .env.example .env                                    # then fill in your Clerk keys (see README › Configuration)
docker compose -f ccpt_local/docker-compose.yml up -d   # or use your own PostgreSQL
mise run migrate                                        # apply database migrations

mise run back                                           # API on http://localhost:8080
mise run front                                          # app on http://localhost:3000
```

`ccpt_local/docker-compose.yml` is the local database (PostgreSQL 19, data in a Docker volume). The root
`docker-compose.yml` is the production stack: its folders under `/mnt/ssd/…` can be moved with `CCPT_DATA_DIR` and
`CCPT_DB_DIR`.

### iOS app

```bash
cp ios-app/Config/Local.xcconfig.example ios-app/Config/Local.xcconfig   # then fill in your team and Clerk key
mise run build-ios
mise run test-ios
```

See [`.claude/instructions/ios.instructions.md`](.claude/instructions/ios.instructions.md) for the details (XcodeGen,
Metal toolchain, …).

## Useful tasks

`mise tasks` lists every task with its description. The ones you will need most:

| Task                     | What it does                                                                                  |
| ------------------------ | --------------------------------------------------------------------------------------------- |
| `mise run test-backend`  | Backend tests — also regenerates the frontend TypeScript bindings (`frontend/app/bindings/`)  |
| `mise run test-frontend` | Frontend tests                                                                                |
| `mise run sqlx-prepare`  | Regenerates the `backend/.sqlx` metadata — required after changing any SQL query (needs a DB) |
| `mise run rebuild-docs`  | Regenerates `docs/openapi.yml`, `docs/db.md` and its lock `docs/erdify.lock`                  |
| `mise run checks`        | Checks the generated files are up to date, runs the tests and lints (needs a DB)              |
| `mise run format`        | Formats the codebase                                                                          |

## Before pushing

The lefthook hooks run `mise run format` on every commit and, on every push, the same checks as `mise run checks`, as
jobs run one after the other (see `lefthook.yml`): the hook output names the failing job. `checks` verifies the
generated files and fails with the command that regenerates them, which you run yourself. CI enforces the same gates,
notably:

- **`docs/openapi.yml` must be up to date** — after touching a controller or a DTO, run `mise run rebuild-docs` and
  commit the result.
- **SQL queries are checked at compile time** — after changing one, run `mise run sqlx-prepare` and commit
  `backend/.sqlx/`.
- **ESLint fails on warnings**, and SwiftLint runs in `--strict` mode.

## Commits and pull requests

- Use [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `refactor:`, `docs:`, `build:`,
  `chore:`, …), with an optional scope such as `feat(ios):` or `fix(web):`.
- Keep a branch's history linear and rebased on `main`, with one commit per issue it closes.
- Use the same convention for pull request titles: `type(scope): description`, in English, in the imperative mood.
  - `feat` and `fix` are reserved for changes players can see. Everything else (`refactor`, `test`, `docs`, `build`,
    `chore`, `ci`, …) is maintenance.
  - Canonical scopes: `web`, `ios`, `backend`, `api`, plus the domain scopes (e.g. `trade`, `collection`). Never
    `frontend`. Use `prototype` for experiments. Omit the scope when the PR touches several clients.
  - The description is shown to players: write it so that they can understand it. No issue reference in the title:
    it goes in the PR body.
  - The title decides the section of the GitHub release notes and of the Discord announcement. Only titles starting
    with `feat` / `fix` get the matching label; any other PR lands in "Maintenance".
- Issues are tracked in [GitHub Issues](https://github.com/michaelcoll/arcane-exchange/issues).

## Documentation

- [`ARCHITECTURE.md`](ARCHITECTURE.md) — layers, generated contracts, background jobs, clients, deployment. Read it
  before any structural change.
- [`CODING_STANDARDS.md`](CODING_STANDARDS.md) — the rules code is written and reviewed against, per area.
- [`GLOSSARY.md`](GLOSSARY.md) — the domain glossary.
- [`docs/adr/`](docs/adr) — architecture decisions.
- [`docs/pdr/`](docs/pdr) — product decisions.
- [`docs/openapi.yml`](docs/openapi.yml) — the HTTP API, generated from the backend.
- [`docs/db.md`](docs/db.md) — the database schema (ERD).
- [`AGENTS.md`](AGENTS.md) and [`.claude/`](.claude) — agents, skills and references per area (endpoints, iOS,
  database, design system, CI).
