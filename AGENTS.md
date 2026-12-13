# Worktree

Build a lightweight, privacy-first Git workspace manager for developers running parallel AI coding agents on macOS and Windows. Keep the interface compact and native-feeling.

## Stack

Use Tauri 2, stable Rust with rustfmt and Clippy, React 19, strict TypeScript, Tailwind CSS 4 and shadcn/ui. Use system Git, Node 24 and the pnpm version pinned in `package.json` (10.29.3). Install Xcode Command Line Tools on macOS or MSVC C++ Build Tools, Windows SDK and WebView2 on Windows.

## Architecture

- Compose React in `src/app`. Colocate presentation, interaction, hooks and tests in `src/features` by domain. Use `@/` for shared imports, `src/lib/utils.ts` for class merging and `src/components/ui` for needed shadcn components.
- Keep startup in `src-tauri/src/main.rs`. Register domains in `src-tauri/src/features/mod.rs`. Rust owns Git, filesystem access, persistence and background work. Keep typed IPC handlers thin. Return typed errors. Bound concurrency and move blocking work off the UI thread.
- Avoid eager scans, resident helpers and speculative abstractions. Review dependency and binary size changes. Commit both lockfiles when changed.

## Safety

- Keep analysis local. No backend, telemetry, analytics, external databases, remote fonts or runtime downloads. Require explicit user action for networked Git operations. Never log repository contents, credentials or full paths.
- Keep production CSP restrictive. Review each IPC command and restrict access to the local `main` window. Never expose arbitrary shell or filesystem access.
- Validate inputs in Rust. Resolve symlinks and junctions and enforce user-approved path boundaries. Invoke Git directly with separate arguments and prevent option injection. Preview destructive changes, require explicit confirmation and revalidate each target immediately before acting. Block uncertain cleanup. Never silently force deletion.

## Workflow

Read [PLAN.md](PLAN.md) first. Work in phase order, update progress and record verification before advancing. Use real data and working controls. Test with temporary repositories. Report gaps honestly.

- Install with `pnpm install --frozen-lockfile`. Run `pnpm tauri dev` on loopback port 1420.
- Run `pnpm lint`, `pnpm format:check` and `pnpm build` (includes type checking).
- In `src-tauri` run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.
- From the root run `pnpm tauri build` for native bundles. For executable-only verification run `pnpm build` then `cargo build --manifest-path src-tauri/Cargo.toml --locked --release --features tauri/custom-protocol`. Confirm the bundle identifier and signing before distribution.
