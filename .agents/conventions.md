# Conventions

## General
- **Everything in the repository is in English**: docs, code comments, log and error messages,
  commit messages, PR descriptions. Oper is built for an international audience.
- Small, focused changes; don't refactor outside the task.

## Rust (`src-tauri`)
- Edition 2024, async with `tokio`.
- Errors: `thiserror` inside modules, `anyhow` only at command/test boundaries.
- Tauri commands return `Result<T, String>` when they can fail.
- No `unwrap()`/`expect()` on network paths; fine in tests & startup.
- Must pass `cargo clippy --all-targets -- -D warnings` and `cargo fmt`.
- Unit tests live in the same module (`#[cfg(test)]`), especially for protocol encode/decode.

## Frontend (`src`)
- Svelte 5 runes (`$state`, `$derived`, `$props`), TypeScript, SvelteKit 3.
- Internal imports use `#lib/...` **with the extension** (`#lib/os.ts`, `#lib/stores/devices.svelte.ts`).
- Styling is Tailwind only; light "OPER 2026" theme (tokens in `src/app.css`: `brand`, `surface`, `line`, `ink`, …).
- Components in `src/lib/components/`, shared state in `src/lib/stores/`.
- Types mirroring Rust structs live in `src/lib/types.ts` and are kept in sync by hand.

## Commits
- Conventional Commits: `feat: …`, `fix: …`, `docs: …`, `chore: …`, `build: …`.
- Only commit/push when asked; work on a branch and open a PR (see `AGENTS.md`).
