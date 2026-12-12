# Worktree

Build a small local Git worktree manager for macOS and Windows. The empty window is intentional. Keep product features out of foundation changes.

## Development

Use Node 24, pnpm from package.json, Git and stable Rust with rustfmt and Clippy. Install Xcode Command Line Tools on macOS or MSVC C++ Build Tools, Windows SDK and WebView2 on Windows.

- Run `pnpm install --frozen-lockfile` and `pnpm tauri dev`. Vite binds to loopback on port 1420.
- Run `pnpm lint`, `pnpm format:check` and `pnpm build` (includes strict type checking).
- In src-tauri run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.
- Run `pnpm tauri build` from the root for a native release. CI produces unsigned test artifacts. Confirm the bundle identifier and configure signing before distribution.
- To verify the executable without the packaging CLI, run `pnpm build` and then `cargo build --manifest-path src-tauri/Cargo.toml --locked --release --features tauri/custom-protocol`. This embeds dist in the executable under src-tauri/target/release.
- Commit both lockfiles. Review dependency and binary size changes. Avoid background processes, eager scans and speculative abstractions.

## Boundaries

Keep composition in src/app and colocate React components, hooks and tests by domain in src/features. Use @/ for shared imports. Add shadcn components to src/components/ui only when needed. Use src/lib/utils.ts for class merging.

Keep startup in src-tauri/src/main.rs. Register domain modules in src-tauri/src/features/mod.rs. Rust owns filesystem and Git operations. Keep command handlers thin, validate inputs and return typed errors. Run blocking work off the UI thread. Test with temporary repositories including paths with spaces and platform-specific path handling.

## Privacy and security

No remote services, analytics, telemetry, external databases, remote fonts or runtime downloads. Never log repository contents, credentials or full local paths. Keep production CSP restrictive.

The webview starts with no granted capabilities. Review each new IPC command separately. Scope permissions to the main local window and user-selected paths. Never expose arbitrary filesystem or shell access. Resolve symlinks and validate path boundaries in Rust. Invoke Git directly with separate arguments, guard against option injection and require explicit user intent for destructive changes.
