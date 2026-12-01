# CRITICAL RULES - MUST FOLLOW

## PLANNING MODE

- Always ask clarifying questions
- Never assume design, tech stack or features

## DESTRUCTIVE ACTIONS

- Before any destructive or hard-to-reverse action, stop and ask for explicit confirmation first — never assume consent
  from a prior instruction on a different task
- This includes (non-exhaustive): dropping/truncating DB tables or schemas, running migrations that drop columns or
  data, `rm -rf`, `git reset --hard`, `git push --force`, `git clean`, deleting branches, overwriting uncommitted
  changes, and any `mise run` task whose effect is destructive (e.g. `clean`, `migrate` if it involves down-migrations)
- State plainly what will be destroyed (table, file, branch, data) and wait for a clear yes before running it — a vague
  or implied approval is not enough

## TOOLING

- Change files with `Edit` and `Write` (`replace_all` for a mechanical rename), never with a shell rewrite (`perl -pi`,
  `sed -i`, heredoc)
- Search text with `git grep`, read with `Read`
- `LSP` is a deferred tool: load it with `ToolSearch` (`select:LSP`) before the first call. Use it for definition,
  references and hover on Rust and `.ts` files, in particular before changing a public signature. It has no rename
  or diagnostics call, and no server for `.vue`
- The TypeScript server reads `typescript` from the repo root: when `LSP` answers "Could not find a valid TypeScript
  installation", run `ln -s frontend/node_modules node_modules` there (gitignored, one per checkout or worktree)
- Two diagnostics are noise, confirm with the real build before acting on them:
  - SourceKit `No such module` on Swift files: it has no Xcode index. Check with `mise run build-ios`
  - rustc `error communicating with database`: PostgreSQL is down, and the errors stay until rust-analyzer re-checks.
    Check with `mise run lint-clippy`, which runs offline

## PR TITLES

- Format `type(scope): description`, in English, imperative. Players read the description (release notes, Discord)
- No issue reference in the title: it goes in the PR body
- `feat` / `fix` only for player-visible changes; anything else is `refactor`, `test`, `docs`, `build`, `chore`, `ci`…
- Scopes: `web`, `ios`, `backend`, `api`, or a domain scope. Never `frontend`. `prototype` for experiments. No scope
  when the PR touches several clients
- Details: [CONTRIBUTING.md](CONTRIBUTING.md)

## BRANCHES

- Develop in a worktree unless the user says otherwise
- History: linear, rebased on `main`, one commit per issue
- Before pushing, and when the pre-push hook fails, check the database with the `dev-servers` skill. If it is down, ask
  the user to start it
- Once the PR is open, offer to remove the worktrees and local branches whose PR is merged

## SUBAGENTS

The main session keeps the decisions: design, grilling, ADR, glossary, epic split, hard bug diagnosis. Delegate the
rest to the agent whose model fits the task:

| Task                                                     | Agent                               |
| -------------------------------------------------------- | ----------------------------------- |
| Locate code, read and summarise files                    | `Explore` (Haiku)                   |
| Read a web page or library docs, take notes              | `general-purpose`, `model: "haiku"` |
| Run checks or tests, read CI or test logs                | `runner` (Haiku)                    |
| Implement a settled issue or spec, bump dependencies     | `implementer` (Sonnet)              |
| Check a web page in the browser, compare with the mockup | `verifier` (Sonnet)                 |
| The two sub-agents of the `code-review` skill            | `reviewer` (Opus)                   |

- Pass `model` to every `general-purpose` agent: without it, the agent inherits the main session's model
- Fable only when the user asks for it

## Architecture

Vue d'ensemble technique (couches, contrats générés, traitements asynchrones, clients, déploiement) :
[ARCHITECTURE.md](ARCHITECTURE.md). À lire avant toute modification structurante.

## Instructions

- **CI/CD**: [ci.instructions.md](.claude/instructions/ci.instructions.md)
- **Coding Standards**: [CODING_STANDARDS.md](CODING_STANDARDS.md) — the do / don't rules per area (backend, web,
  iOS), to read before writing or reviewing code
- **Database Schema**: [database-schema.instructions.md](.claude/instructions/database-schema.instructions.md)
- **Design System**: [design-system.instructions.md](.claude/instructions/design-system.instructions.md)
- **API Endpoints**: [endpoints.instructions.md](.claude/instructions/endpoints.instructions.md)
- **iOS App**: [ios.instructions.md](.claude/instructions/ios.instructions.md)
- **Mise & Workflow**: [mise.instructions.md](.claude/instructions/mise.instructions.md)
- **Trade Workflow**: [trade-workflow.instructions.md](.claude/instructions/trade-workflow.instructions.md)

## Agent skills

### Issue tracker

Issues live in GitHub Issues for michaelcoll/arcane-exchange, using the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Les cinq labels canoniques par défaut (needs-triage, needs-info, ready-for-agent, ready-for-human, wontfix). See
`docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md`, `docs/adr/` (architecture decisions) and `docs/pdr/` (product decisions) at the repo
root. See [domain.md](docs/agents/domain.md).
