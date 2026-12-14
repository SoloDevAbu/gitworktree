# Worktree execution plan

Worktree helps developers try changes in parallel, compare running versions, recover earlier work and combine the results visually. It runs locally on macOS and Windows. Workspaces created by Claude Code, Cursor, Codex, Antigravity and ordinary Git commands must work without an account or an agent integration.

Read [AGENTS.md](AGENTS.md) for the stack, code boundaries and commands. Phases 0–8 cover the existing Git workspace foundation. The [Pro implementation plan](PRO-PLAN.md) extends that foundation before phase 9 release qualification. The commercial model is one edition, seven days of full access, then a single $29 lifetime purchase. There is no ongoing free tier or subscription.

## Working agreement

Start at the first unfinished phase. Change its status to **In progress**, check off verified tasks and update the evidence log as work proceeds. Use **In progress** when a required check cannot proceed and record the reason and next action. Mark **Complete** only after the acceptance checks pass. Update user documentation alongside behavior changes.

Use disposable, real Git repositories for tests and UI walkthroughs. Keep fixtures out of the shipped app. Exercise spaces, Unicode, invalid paths, missing directories, denied access and platform-specific path handling. Run the relevant checks from AGENTS.md after each phase. Record the platform, commands, outcomes, limitations and outstanding blockers. Never infer runtime success from a build.

## Safety rules for every phase

- Start with no discovery roots. Scan only user-approved locations. A Git registration, symlink or Windows junction grants no additional access. Show out-of-scope worktrees as requiring approval. Stop watching revoked roots and discard their cached results.
- Keep preferences and necessary metadata on device. Bound background work, avoid idle polling and never initiate network traffic during inspection, including implicit Git fetches. Only a user action may fetch. Distinguish local observations, last successful fetch and failed refresh.
- Treat missing evidence as unknown. Agent attribution, activity, remote state and storage estimates must expose uncertainty. Show incomplete scans and their causes.
- Preview each destructive action, including the exact targets, affected refs or Git metadata, excluded items and estimated recoverable bytes where applicable. Require explicit confirmation. Recheck identity, resolved boundaries and Git state immediately before each change. Invalidate stale previews and never delete outside the approved target.
- Block cleanup of main, locked, active, dirty, unmerged, unpushed or uncertain worktrees. Account for untracked and ignored files at risk. Never silently force-remove a worktree or branch. Keep branch deletion separate from worktree removal.

## Phases

### 0. Foundation audit

**In progress**

- [x] Inspect manifests, lockfile locations, app entry points, IPC permissions, CSP and platform bundle configuration.
- [x] Compare local tool versions and development commands with CI. Run frontend formatting, lint, type checking and Rust formatting.
- [x] Verify frozen installation and frontend build. Existing Windows executable measured 3,238,400 bytes.
- [ ] Verify baseline Clippy, Rust tests and native build. Launch the baseline app and record startup and idle memory.

**Acceptance.** Document reproducible baseline results and any environment constraints. Confirm the empty window is expected, the webview has no granted capabilities and Vite listens only on loopback.

### 1. Native application foundation

**In progress**

- [ ] Add narrow, typed Tauri commands and consistent errors for Git availability, native directory selection and local preferences. Restrict calls to the local main window.
- [ ] Persist approved locations and preferences across restarts. Validate paths in Rust and run blocking work with bounded concurrency. Provide actionable recovery for missing Git.

**Acceptance.** Test a fresh install, restart, picker cancellation, revoked access, malformed preferences, missing Git and invalid IPC inputs. Verify an unapproved path and an option-like argument cannot trigger an operation.

### 2. Repository and worktree discovery

**In progress**

- [ ] Support manual repository addition and configurable discovery roots. Discover repositories automatically within approved roots and group linked worktrees by shared Git identity.
- [ ] Detect external creation, movement and removal through debounced filesystem watchers, incremental scans and a local cache. Provide manual refresh and recover from missed events.
- [ ] Distinguish missing, broken, orphaned and stale worktrees. Show the evidence for reliable agent attribution and use Unknown otherwise.

**Acceptance.** Test nested and overlapping roots, linked worktrees with a `.git` file, external changes, inaccessible entries and link cycles. Verify no duplicates, no boundary escapes and no agent attribution from a branch name alone. One unreadable directory must not hide other results.

### 3. Workspace dashboard

**In progress**

- [ ] Build a compact sidebar and repository-grouped worktree list with search, filters, sorting, native window controls and the Midnight Dunes and Japan Pixel styles.
- [ ] Show repository, worktree, local branch and dirty worktree counts. Show branch, path, last activity and Git status per worktree. Add storage figures when phase 5 supplies measured values.
- [ ] Open the selected workspace in a supported IDE, terminal or file manager through scoped Rust actions. Handle unavailable tools and moved paths.

**Acceptance.** Compare totals and rows against Git across multiple repositories. Verify search, filters, sort order, theme persistence and launch destinations with spaces and Unicode. Check loading, empty and error states. Omit unavailable features until implemented.

### 4. Git intelligence

**In progress**

- [ ] Show staged, unstaged and untracked files, detached HEAD, unpushed commits and separate ahead/behind counts against the configured base and upstream.
- [ ] Show merged, unmerged, diverged and inactive branches, plus a navigable commit graph with branch labels and merge parents. Expose the base and inactivity criteria.
- [ ] Compare changed paths across parallel worktrees. Distinguish overlap from predicted merge conflicts and explain which changes the analysis covers. Preserve working trees, indexes and refs.
- [ ] Provide explicit fetch with freshness and failure indicators. Keep locally known remote information usable offline.

**Acceptance.** Compare results with Git using clean, dirty, detached, merged, diverged, no-upstream and unpushed cases. Use a local bare remote to test stale refs, successful fetch and failure. Test overlapping edits with and without conflicts and verify inspection leaves files, indexes and refs unchanged.

### 5. Storage analysis

**In progress**

- [ ] Scan asynchronously with progress, cancellation and incremental refresh. Account for shared Git objects, hard links and shared directories once across totals. Document the size metric and separate shared bytes from exclusive bytes.
- [ ] Add dashboard storage totals, repository and worktree sizes and an interactive treemap with drill-down. Surface large files, caches, `node_modules`, `.next`, `dist` and `target`.
- [ ] Estimate recoverable storage for a selection using only bytes expected to be freed. Exclude retained shared data and flag partial results.

**Acceptance.** Check known-size fixtures, hard links, linked worktrees, shared objects, inaccessible entries and symlinks. Reconcile treemap and dashboard totals. Cancel a large scan, confirm the UI remains responsive and verify a rescan replaces partial results.

### 6. Worktree management

**In progress**

- [ ] Create worktrees from new or existing branches in approved destinations. Validate refs, branch occupancy, destination collisions and path boundaries.
- [ ] Recommend cleanup using merge status, activity, storage and local changes. Explain eligibility and protection reasons per item. Support individual removal, selective pruning of stale registrations and bulk cleanup.
- [ ] Implement the preview and revalidation rules above. Limit pruning to confirmed registrations. Report each outcome and refresh affected repositories after partial failure.

**Acceptance.** Test creation, cancellation, safe removal and mixed bulk selections. After preview, change HEAD, write a file, acquire a lock or replace the target with a link. Verify protected data, sibling paths, unrelated registrations and branches survive. Missing or unavailable storage alone must never authorize pruning.

### 7. Git utilities

**In progress**

- [ ] List and preview stashes. Support apply and confirmed deletion. Recheck stash identity if the list changes and preserve the stash on conflicts.
- [ ] Support branch creation, switching, renaming and safe deletion. Check working changes, ref validity, worktree occupancy, merge and push status as appropriate.
- [ ] Summarize repository health and local workspace activity using existing observations. Explain stale registrations, broken paths, tracking issues and incomplete checks.

**Acceptance.** Test stash conflicts and reordered entries, dirty branch switches, checked-out branches and unsafe deletions. Verify health and activity update after external Git changes without a network request.

### 8. Desktop refinement

**In progress**

- [ ] Add a command palette, platform shortcuts, keyboard navigation, visible focus and accessible labels. Route shortcuts through the same safety checks as visible controls.
- [ ] Refine the sidebar, dense lists, graph and treemap for small and large windows. Preserve native window behavior. Avoid excessive cards, gradients and motion.
- [ ] Review every screen for loading, empty, offline, partial, progress, cancellation, error and retry states.

**Acceptance.** Walk through discovery, inspection, storage and cleanup by keyboard. Verify focus restoration, readable contrast, long paths, resizing and system theme changes. Check every shipped action works with real data.

### 8A–8F. Worktree Pro

**In progress**

Follow the [detailed implementation and acceptance checklist](PRO-PLAN.md) after the existing foundation phases. Keep earlier acceptance gaps visible. Record results here as each phase is verified.

- [ ] 8A. Establish the trial, lifetime license and safe startup behavior with test keys.
- [ ] 8B. Build Time Machine and prove recovery without modifying the source.
- [ ] 8C. Build Playground with isolated experiments and comparable local previews.
- [ ] 8D. Build Merge Studio with conflict choices, checks and reversible integration.
- [ ] 8E. Connect Overview, the project graph and the end-to-end user journeys.
- [ ] 8F. Rehearse one-time checkout, license delivery and customer recovery before enabling sales.

**Acceptance.** Pass the Pro workflow and purchase tests with disposable projects and test orders on both platforms. Phase 9 remains the final distribution gate.

### 9. Release readiness

**Blocked**

- [x] Run Windows lint, format, frontend tests, strict build, Rust tests and full Clippy.
- [ ] Run all AGENTS.md checks, automated UI tests added during development and production builds. Review lockfiles, dependency changes, IPC permissions, CSP, startup time, idle memory and binary size against the baseline.
- [ ] Install or launch packaged builds on Windows and macOS separately. Exercise discovery, external changes, offline inspection, explicit fetch, scan cancellation and cleanup protection. Verify no unexpected network activity or sensitive logging.
- [ ] Document setup, workflows, recovery, privacy boundaries and known limitations. Confirm the production bundle identifier, configure signing and verify release artifacts before distribution.

**Acceptance.** Record Windows NSIS and macOS app build, runtime and signing results separately. CI's unsigned test artifacts do not establish distribution readiness. Deliver a concise report of features, architecture decisions, checks, limitations and remaining blockers.

## Evidence log

### Windows Pro work · 14 December 2026

- Foundation 0–3. Preserved the existing development profile. Isolated `pnpm tauri dev --no-watch` rendered folder approval and Git available on 127.0.0.1:1420. Native process 41,291,776 working-set bytes at one observation, excluding WebView2. Existing release binary 5,399,552 bytes. Added grant revalidation before exposing cached groups.
- Foundation 4–8. Frozen install, lint, format, 15 Vitest tests, strict build, diff check, Rust formatting and Clippy passed on the starting tree. 13/14 sandbox Rust tests passed, hard-link creation denied. Added changed-grant, invalid IPC, dirty switch and stash reordering fixtures. Unchecked foundation acceptance items above remain open, including native platform walkthroughs. Continue local Pro development only, no commercial builds.
- 8A in progress. Keep the development identifier and test independently. At identifier migration, retain a backup, import appearance separately, present old roots for reapproval before indexing and preserve signed entitlements and original trial times. Never migrate cached grants automatically.

- 8A Windows. Foundation rerun passed all 16 Rust tests outside the sandbox. With licensing, Clippy and 18 Rust tests passed including concurrent starts, deadline, rollback, corrupt state and offline activation with temporary keys. Added ed25519-dalek 2 and sha2 0.11, no new IPC commands or capabilities. Native sleep, Windows ACL audit, cross-platform upgrade rehearsal and full expiry walkthrough remain open. Roll back using the prior binary with a backup of the profile and retain pro-v1 unchanged.
- 8B in progress. Store reviewed content separately and export only into empty folders.

- 8B Windows. All 20 Rust tests, Clippy, 16 frontend tests and strict build passed. Recovered a Unicode binary alongside a redesign and exported staged plus unstaged bytes after source loss. Verified unchanged index and refs, blocked nonempty destination and missing blob. Corrected a lint issue in timeline loading. No new dependencies. Automatic capture is scoped to the open Time Machine view. Screenshots, power-loss and junction race tests remain open. Rollback must preserve the full versions-v1 folder.
- 8C in progress. Use the external browser fallback with the existing restrictive CSP.

- 8C Windows. Clippy and all 21 Rust tests passed, including three temporary Node HTTP servers using a Vite-shaped local entry, busy ports, missing dependencies, route validation and independent shutdown. Frontend lint and 16 tests passed. Enabled Windows job-object bindings. External browser only. Real Vite and Next.js, redirect behavior, process-tree stress, saved-version forks, synchronized viewports and screenshots remain open. Stop previews before rollback and keep worktrees.
- 8D in progress. Rehearse only in a fresh branch, keep nontrivial conflicts editable, require explicit local checks and verified recovery before integration.

- 8D Windows. Clippy, 22 Rust tests, 16 frontend tests, lint and strict build passed. A real linked draft produced a two-parent commit. Missing check and a late write both blocked integration, then a clean fast-forward retained the pre-apply bytes. Separate rerun passed a real conflict with cancellation, exact side selection and unchanged destination. One committed source at a time. Snapshots as merge inputs, section choices and native approval walkthrough remain open. Roll back by exporting the saved pre-apply copy. No dependency changes.
- 8E in progress. Retain the in-window graph pending second-window isolation review.

### Pro planning · 14 December 2026

Reviewed the current navigation, startup, IPC dispatch, Git inspection, native actions, app permissions and existing phase gaps. [PRO-PLAN.md](PRO-PLAN.md) records the product decisions, proposed implementation and test scenarios. No feature, payment integration or release check is marked complete by this planning pass.

### Overview and text size - In progress

- [x] Windows appearance persistence and compatibility with older preferences. Font size is shared across themes and preserved during artwork changes.
- [x] Restore Overview after location setup, including scoped navigation, review candidates and five measured storage categories. Keep initial approval and the full Projects explorer.
- [x] Verify both themes in headless Chrome with simulated IPC at 1536 × 1024, 1160 × 760 and 750 × 520. No horizontal overflow detected in dashboard panels or navigation across four text sizes. Checked the Add Repository dialog and all four Japan Pixel artwork choices at minimum size.
- [x] Windows frozen install, lint, format check, 15 frontend tests, strict production build, Rust formatting, Clippy with warnings denied and 14 Rust tests passed. The temporary repository hard-link fixture required the approved run outside the sandbox.
- [x] Windows Tauri release build passed after retrying outside the sandbox for NSIS tooling. Executable 5,399,552 bytes, up 16,384 bytes. Installer 3,033,154 bytes. No dependency or permission changes. Unsigned development identifier retained.
- [ ] Native walkthrough and macOS checks remain open.

### Project Explorer · In progress

- Windows baseline, 13 December 2026. Frozen installation, 10 frontend tests, strict type checking and 10 Rust tests passed. The hard-link test required running outside the sandbox. Existing release executable 5,153,792 bytes. Keep the earlier launch measurements separate from this build.
- Implement approved scopes, background catalog, project explorer, history and comparison, categorized storage, reviewed system trash and native verification in that order. Preserve the earlier phase gaps until individually verified.

**Implementation and verification.** Phases 1–3 now include reviewed scope selection, native multi-folder picking, validated directory identity, cached startup, cancellable jobs, progressive project discovery, targeted watcher refresh and expandable Projects with a worktree graph. Phases 4–6 add revision inspection, predictions, unmerged entries, storage categories, a proportional treemap and a separate trash review. Phases 7–8 retain the Git utilities and appearance preferences in the new navigation.

- [x] Windows disposable fixtures cover 14 Rust tests, including nested dependency repositories, validated submodule pointers, merge-tree conflicts with an unchanged checkout, ignored-directory review and protection after staging.
- [x] All 15 Windows frontend tests passed. Coverage includes onboarding approval, automatic measurement, project navigation, category scopes, rectangle area, cleanup preview cancellation, merge parents, conflict types and artwork persistence.
- [x] Initial native smoke test used a separate application identifier and disposable repository. The Projects accessibility tree reported one project, two worktrees and two local branches. A line-ending discrepancy prompted preserving the scalar Git autocrlf setting during restricted inspection.
- [x] Rechecked with `pnpm tauri dev` on 127.0.0.1:1420 using the isolated identifier. Native WebView2 showed the correct single modified checkout, 39.6 KB total storage, a cached startup followed by refresh, and an active watcher. The test process used 37,376,000 working-set bytes at one observation, excluding WebView2. Removed only the temporary test repos and isolated app profile after closing the test build.
- [x] Windows checks passed on 13 December 2026. Frozen installation, pnpm lint, format:check, test, typecheck and build, cargo fmt --check, Clippy across all targets with warnings denied, cargo test, git diff --check and pnpm tauri build. The NSIS tools required network access at build time. The frontend totals 1,941,513 bytes. The release executable is 5,383,168 bytes, up 229,376 bytes. The NSIS x64 installer is 3,019,942 bytes. Both artifacts are unsigned and still use the development identifier.
- [x] Reviewed the dependency and permission changes. Native selection and watching now use rfd and notify on both platforms. Shell and Foundation bindings provide system trash. No new frontend runtime dependencies or Tauri permissions were required for this pass. The production CSP and main-window restriction remain in place.
- [ ] Complete the packaged Windows and macOS walkthroughs, confirmation dialogs, trash and restore, large-drive stress testing, native scaling and release signing.

### Appearance redesign · In progress

- [x] Add and verify three additional local main illustrations per style, preserving the original defaults and independent sidebar choices.

**Artwork expansion · Windows.** Verified all six main images and their matching Settings thumbnails in headless Chrome with simulated IPC at 1160 × 760. All ten frontend tests, ten Rust tests, lint, format checks, Clippy, type checking and the Tauri release build passed. The expanded frontend totals 1,951,362 bytes. The unsigned NSIS installer is 2.81 MiB. Native walkthrough and macOS verification remain open.

This pass covers preferences in phase 1, dashboard in phase 3, existing domain views in phases 4–7, desktop refinement in phase 8 and regression checks in phase 9. Existing phase acceptance gaps remain open.

- [x] Baseline on Windows. Frozen install and four frontend tests passed. The existing executable is 3,502,080 bytes. Overview shares the worktree table. Theme changes currently discard scan and selection state.
- [x] Prepare local reference artwork and fonts.
- [x] Store independent background choices and migrate legacy System, Light and Dark to Midnight Dunes. Japan Pixel is the second fixed appearance.
- [x] Replace navigation and build a dedicated overview and repository list with measured data.
- [x] Apply the same components and tokens across domain views, charts and dialogs.
- [x] Compare desktop layouts, test both styles and record checks and remaining limitations.

**Implementation.** Four local WebP layers and small previews, Pixelify Sans and DotGothic16 Latin subsets, Lucide and Pixelarticons. The existing main-window workspace handler validates per-style artwork selections and saves them separately from discovery. Permissions and production CSP are unchanged. The dashboard distinguishes measured logical sizes, review hints and activity observations. More background variants, personal imports and expanded Git analysis remain future work.

**Windows checks.** Rust formatting, Clippy with warnings denied and nine Rust tests passed. The hard-link fixture required access outside the sandbox. The local browser harness used four disposable Git projects with a simulated IPC boundary. The production CSP caught inlined preview images during review. Vite now emits separate files. A second pass verified previews, repository search and inspector navigation and found no horizontal overflow at 1536 × 1024, 1160 × 760 and 750 × 520 in both dashboard styles.

**Final redesign checks on Windows, 13 December 2026.** Frozen pnpm install, lint, format check, type checking, production build, all ten frontend tests, Rust formatting, Clippy, all nine Rust tests, whitespace check and `pnpm tauri build` passed. The build needed network access for the NSIS tools. The browser harness also exercised both styles at simulated 125%, 150% and 200% scaling, plus the graph and cleanup destinations. Tests covered independent artwork, reset, rollback, restoration, filter and scan retention, empty roots, missing Git and partial storage.

**Local measurements.** The frontend output including assets and license notices totals 1,018,321 bytes. The release executable grew from 3,502,080 to 4,221,440 bytes. The Windows x64 NSIS installer is 2,006,286 bytes. One local launch exposed the native window after 464 ms. This measures window creation only. Ten seconds later the responsive native process used 31,842,304 working-set bytes. Six WebView2 processes reported 379,203,584 bytes in aggregate, which can double-count shared pages. The test window closed cleanly. These are single-run observations.

**Open checks.** The executable and installer are unsigned and still use the development identifier. Installer walkthrough, native scaling and screen reader checks, live end-to-end Git actions, macOS Retina and packaged macOS checks remain open. The browser harness and unit tests do not establish native workflow or distribution readiness.

### Phase 0 · Foundation `be32f1e`

- **Source review.** The React root component returns `null`. No custom IPC commands or capabilities are configured. Vite binds to `127.0.0.1:1420`.
- **Windows.** Node 24, pnpm 10.29.3, Git and stable Rust are installed. `pnpm format:check`, `pnpm lint`, `pnpm typecheck` and `cargo fmt --check` passed. Cargo required adding its bin directory to the session PATH.
- **macOS.** Reviewed CI and bundle configuration only. Build and runtime verification remain open.

### Implementation pass · Windows

| Phase | Implemented                                                                                                                                                  | Remaining verification and limitations                                                                                                                                                                    |
| ----- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0     | Frozen dependency installation and frontend build.                                                                                                           | The Windows build policy blocker was resolved. Baseline startup and idle memory remain unmeasured.                                                                                                        |
| 1     | Main-window IPC, preferences, native folder picker, bounded Git subprocess execution and approved location checks.                                           | Verify runtime permissions, picker behavior and configuration recovery. Commands serialize through a Rust mutex.                                                                                          |
| 2     | Trusted-root discovery, shared Git identity, external worktree listing, approval states, watchers and explicit worktree.agent attribution.                   | Verify native event delivery and large roots. Branch results are cached by ref signature. Refresh still walks approved roots.                                                                             |
| 3     | Grouped dashboard, search, filters, sorting, themes and native launch targets.                                                                               | Verify actual launches, Windows and macOS layouts, and accessible navigation.                                                                                                                             |
| 4     | Status, tracking, base ancestry, manual origin fetch, graph, combined overlapping paths and isolated committed-head merge prediction.                        | Verify against real histories and remotes. Graph pages do not preserve lane context across page boundaries.                                                                                               |
| 5     | Logical sizes, hard-link identity, shared Git accounting, treemap, progress and cancellation.                                                                | Treemap interaction test passed. Physical allocation and incremental storage rescans remain open.                                                                                                         |
| 6     | New and existing branch worktrees, bulk review, short-lived previews, conservative protection, per-item confirmation and targeted stale registration review. | Late writes, token replay, clean removal and branch retention passed. Further race testing remains open. Do not evaluate cleanup on valuable data. Review candidates can be sorted by last measured size. |
| 7     | Branch operations, stash preview/apply/drop, health indicators and bounded session activity.                                                                 | Exercise conflict recovery and externally reordered stashes. Windows activity reports the changed root.                                                                                                   |
| 8     | Native decorations, compact desktop layouts, command navigation, keyboard shortcuts and focus styles.                                                        | Needs real desktop keyboard, screen reader, scaling and theme checks.                                                                                                                                     |
| 9     | Added frontend tests to CI and wrote the README.                                                                                                             | No new executable or installer verified. Identifier, signing, notarization and packaged runtime checks remain outstanding.                                                                                |

- **Passed locally.** Frozen pnpm installation, lint, formatting, strict TypeScript and Vite production build, Vitest, Rust formatting and whitespace checks. Frontend tests cover branch classification, storage navigation, review hints and cross-worktree renames.
- **Native validation.** Windows Application Control no longer blocks the toolchain. All seven Rust tests passed with access to temporary hard links. Full Clippy passed with warnings denied. All four Vitest tests passed.
- **Desktop regression.** The first Windows release exposed a blank dashboard after repository selection. Convert native filenames to strings before serialization. The discovery test now checks repository and worktree display names, including Unicode.
- **Safety decision.** Block removal for ignored content, including generated folders and local secrets. Never infer that an application is idle solely from commit age. Native confirmation asks the operator to verify that agents and editors have stopped.
