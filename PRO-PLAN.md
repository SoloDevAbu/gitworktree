# Worktree Pro implementation plan

**In progress · 14 December 2026** · [Execution order and evidence log](PLAN.md) · [Engineering rules](AGENTS.md)

The first successful session should let a developer save a working project, try an agent's changes and get back to a known version without entering a Git command. The full release adds side-by-side comparison and a safe way to combine the best changes.

## Purchase terms

| Decision     | Worktree Pro                                                        |
| ------------ | ------------------------------------------------------------------- |
| Editions     | One download and one feature set on Windows and macOS               |
| Trial        | Seven consecutive days of full access, no payment required          |
| After expiry | Purchase required to continue using the app. No permanent free tier |
| Price        | USD 29 once. No automatic charge, renewal or subscription           |
| Ownership    | Lifetime use of the purchased software. Activation never expires    |

**Proposed defaults.** Start the clock on **Start 7-day trial**, before requesting folder access. No card or Worktree account. One personal key works on the buyer's own Windows and Mac computers, including replacements. Honor existing keys across app updates. Decide how to describe future major upgrades and support before publishing the terms. Never disable a purchased build because a newer version exists.

**Local-first trade-off.** Use local trial records and offline verification of signed keys. This permits offline work and avoids device fingerprinting. Deleting all local state can reset a trial, and a copied valid key cannot reliably be revoked offline. Accept these limitations for launch. Record refunds in the order system without promising remote deactivation.

## The customer journey

```mermaid
flowchart LR
    Welcome -->|Start trial| Trial[7 days of Pro]
    Welcome -->|Already purchased| Key[Enter license key]
    Trial -->|168 hours elapsed| Locked[Activation screen]
    Trial -->|Buy early| Pay[$29 one-time checkout]
    Locked -->|Buy| Pay
    Locked -->|Already purchased| Key
    Pay -->|Paid order| Key
    Key -->|Valid signature| Pro[Lifetime Pro]
    Locked -->|Recover existing data| Export[Export saved files]
```

Use plain language throughout the purchase flow.

| Moment         | Message and actions                                                                                                                                                   |
| -------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| First launch   | “Try every feature free for 7 days. Then $29 once, yours for life.” **Start 7-day trial** · **Enter license key**                                                     |
| During trial   | Show remaining time and the exact local end date in Settings. Offer **Buy for $29** without interrupting work                                                         |
| Final 24 hours | Show one dismissible reminder with the expiry time and a link to save work                                                                                            |
| Expired        | “Your trial has ended. Your projects and saved versions are still on this device.” **Buy for $29** · **Enter license key** · **Find my key** · **Export saved files** |
| Activated      | “Lifetime license active.” Return to the previous project after checking permissions. Remove trial reminders and purchase prompts                                     |

Expiry never removes projects, branches, experiments or saved versions. The proposed export exception only copies previously captured files to a newly approved empty directory. It cannot scan projects, compare, restore in place, create checkpoints or run Git. Users retain ordinary access to their repositories outside Worktree.

## Implementation order

Complete phases 0–8 in [PLAN.md](PLAN.md) in order. Resolve open native checks and preserve the current development profile before commercial builds. Use a separate test identity and disposable repositories. Keep live checkout disabled until phase 9 passes. Partial implementations and platform gaps are tracked in PLAN.md.

### 8A. Trial and lifetime access

**In progress**

**First implementation slice.** Prove that an existing project can go through trial, expiry and offline activation without losing settings or starting a scan while locked.

- [ ] Add a Rust licensing domain under `src-tauri/src/features`. Use typed operations for status, start trial and activate. Keep trial and license records separate from preferences and catalog data. Persist atomically with user-only permissions. Use an injectable clock and test signing keys in tests only.
- [x] Derive access in Rust. A verified lifetime key takes priority over any clock or trial state. Start a trial once and persist its UTC deadline as start + 604,800 seconds. At or after the deadline, require activation. Track the latest observed time, handle small corrections and explain significant rollback or corrupt records with a retry and key entry path. Never replace a valid key on failed entry.
- [ ] Gate `workspace` in `src-tauri/src/features/mod.rs` before `Workspace::load`, background index and scan dispatch, and normal requests. Allow only explicit startup, activation, recovery, cancellation and safe shutdown operations while locked. Check watcher events, queued jobs and confirmation tokens too. Reject unknown operations by default. Keep access to local `main` only.
- [ ] Split `src/app/App.tsx` into an access screen and a mounted workspace. Defer `useCatalog`, discovery, listeners and shortcuts until access is valid. Add typed responses in `src/features/workspaces.ts`. Handle expiry on resume, focus, deadline and each native action. Provide accessible activation and retry states in both themes.
- [ ] On expiry, refuse new work, invalidate outstanding previews, stop watches and cancel read jobs. Stop only app-owned preview processes. Let an already-started atomic write reach a safe boundary, preserve partial drafts and report the outcome. Never terminate an external editor or agent.
- [x] Plan an explicit migration from `dev.local.worktree` to the final identifier. Preserve existing preferences with user review of approved locations. Existing testers start their seven days only on opt-in. Updates retain activation and never restart a trial.

**Pass when** tests cover first launch, repeated and concurrent starts, one second before and exactly at expiry, sleep, restart, time zone changes, clock changes, corrupt files, invalid keys, early purchase, offline activation and an expired direct IPC call. Verify zero project reads on locked startup and no new scan, watcher or mutation after expiry.

### 8B. Time Machine

**In progress**

**User outcome.** “Keep my redesign, but bring back the discount field I lost.”

- [ ] Add **Save version** on a project and **Protect this session** for automatic checkpoints. Explain what is saved before opt-in. Capture a baseline, then save after quiet periods using existing watcher events plus a bounded reconciliation pass. Show last successful save, gaps and paused protection. No resident helper when Worktree is closed.
- [ ] Store a versioned manifest and deduplicated content in private app data outside repositories. Record repository identity, base commit, relative paths, file modes, hashes, deletions, coverage and optional label. Capture working file contents including staged and unstaged edits, and explicitly selected untracked files. Explain that restoring files does not reconstruct Git staging, databases or external services.
- [ ] Exclude secrets by default, ignored and generated folders, Git internals, linked targets and unsupported files. Show exclusions before saving. Never assume every secret can be detected. Verify a stable read, mark incomplete captures and publish manifests only after durable writes. Offer storage limits, pinning and reviewed removal. Pause when full. Never silently evict recovery data.
- [ ] Build a timeline with named versions, file comparisons, optional user-approved local screenshots and **Mark as working**. Show which checks actually ran. Distinguish a user label from a passing check.
- [ ] Restore selected files over a copy of the current version or recreate a complete saved version in a new approved location. Preview additions, replacements, removals and exclusions. Verify content and identities again before writing. Keep the original untouched. Support independent export even if the source repository is gone.
- [ ] On location revocation, stop capture and clear cached observations. Explain separately stored user saves and offer reviewed export or deletion. Require renewed approval before any further access to the source.

**Pass when** a disposable project with uncommitted changes survives an agent rewrite, file deletion, restart and selective recovery. Verify recovered bytes, unchanged source files, index and refs. Cover interrupted saves, concurrent edits, missing blobs, low disk, binary files, Unicode, case collisions, junction swaps and export after expiry.

### 8C. Playground

**In progress**

**User outcome.** “Show me the current checkout and two redesigns so I can choose.”

- [ ] Create named experiments from an explicit commit or verified saved version using the existing worktree validation in `actions.rs`. Preview the branch, destination, local edits included and estimated disk impact. Open the selected editor there. Keep external worktrees usable without assigning an agent by guesswork.
- [ ] Support a baseline and two alternatives initially. Start with locally installed Vite-based React and Next.js projects. Check dependencies per copy and show setup gaps. Never auto-install packages, copy secrets or start scripts during discovery.
- [ ] Treat running project code as a trust decision. Show the exact supported executable, arguments and directory before launch. Require explicit approval for each session. Recheck on changes, bind to loopback, isolate ports, bound processes and stop owned children on close. Never accept shell text from the UI. Explain that project code can access local resources and make network requests. A worktree alone provides no process isolation.
- [ ] Render live pages in isolated, unprivileged preview surfaces with no Tauri commands or access to the main window. Preserve the main CSP, including its frame restriction. Validate loopback destinations and redirects. Demonstrate isolation on both platforms before enabling embedded previews. Offer external browser comparison if embedded preview is unavailable and record any unmet acceptance checks.
- [ ] Compare the same relative route and viewport, with optional synchronized navigation and local screenshot capture. Never replay form submissions, credentials or payments. Show server readiness, test results and a clear **Keep this version** action leading to review in Merge Studio. Discard goes through existing protected cleanup.

**Pass when** three local versions run concurrently on distinct ports, show the same checkout route and stop cleanly. Test busy ports, failed builds, missing dependencies, restarts, a redirected page, denied IPC, stale approvals and unrelated process survival. Confirm both original and losing versions remain untouched by selection.

### 8D. Merge Studio

**In progress**

**User outcome.** “Keep the new checkout design and the working discount calculation.”

- [ ] Extend `inspection.rs` and `src/features/git/Inspection.tsx`. Choose a destination and one or two source versions. Show the common base, changed files and outstanding local edits. Distinguish shared paths, predicted conflicts, actual conflicts and unknown coverage. Require explicit capture of uncommitted work before including it.
- [ ] Rehearse the combination in a fresh approved worktree. Start with two committed heads, then support verified file snapshots. Show base, left, right and result for each text conflict. Allow file and compatible section choices with plain-language labels. Require manual review for ambiguous changes, binary files, renames and deletions. Preserve an editable draft when blocked.
- [ ] Offer **Open in editor** and a user-reviewed local handoff for an existing agent. Never upload code automatically. Reinspect the result on return. Run only approved checks from the Playground runner. Show passed, failed, skipped and stale checks separately. Verify the running result visually.
- [ ] Default to **Save combined version** on a new branch. Show the resulting diff and explicit commit details. Offer **Apply to project** only after a verified recovery point, clean destination, passed required checks, explicit confirmation and immediate revalidation of source, target and draft. Invalidate on a late edit. Block unsupported histories. No force updates, implicit push or automatic branch deletion.
- [ ] Provide **Undo applied version** through a reviewed recovery copy or a new revert commit where safe. Preserve later work. If interrupted, resume or abandon the draft without touching the original.

**Pass when** independent edits, real conflicts and a clean Git merge with a failing checkout test all produce distinct outcomes. A test failure prevents applying the result. A late write invalidates approval. Verify cancellation, recovery, successful integration and undo against real Git history.

### 8E. Overview, graph and complete journeys

**In progress**

- [ ] Prioritize **Save version**, **New experiment**, **Continue review** and the latest verified recovery point in `Overview.tsx`. Keep storage and cleanup one click away. Only show actions supported by the selected project.
- [ ] Update `Navigation.tsx` and command search. Use Overview, Projects, Time Machine, Playground, Merge Studio, Storage and Settings. Keep existing Conflicts under Merge Studio, Activity under Overview and history, stashes and branches under Projects. Preserve keyboard access.
- [ ] Extend the project graph with labeled save points, experiment forks and combined results. Clearly distinguish Git commits from local saves. Support a floating, expandable view with zoom, fit, keyboard navigation and return to selection.
- [ ] Prototype **Pop out graph** for a second monitor. Render a read-only snapshot in a separate local window with no workspace commands or Tauri capabilities. Only pass the approved project's minimal display data from the trusted app. Close it on project change, revocation, expiry or app exit. Verify it cannot invoke commands or expose hidden paths. Retain the in-window view if the isolation review fails and record the gap.
- [ ] Walk through both themes, all four text sizes and 750 × 520 through large displays. Verify focus recovery, screen readers, empty states and progress. Make Git details expandable.

**Pass when** a tester can complete the checkout scenario from first launch through saving, comparing, selective recovery, combining, applying and undoing without a terminal. Repeat with an expired trial, reactivation and an interrupted project session. Use observed sessions with consent, without app telemetry.

### 8F. Checkout, fulfillment and support

- [ ] Select a hosted one-time checkout provider that supports delivery from a pre-generated key inventory or a documented manual fulfillment process. Confirm seller eligibility, taxes, currency display, receipts, refunds, key resend and test orders. Publish purchase terms, privacy disclosures and a support contact before live sales.
- [ ] Create a separate offline issuer. Sign a versioned license containing product, random license ID, lifetime entitlement and signing-key ID. Ship only verification keys in the app. Keep signing material out of source, CI builds, logs and customer support. Test backups, rotation and recognition of older licenses.
- [ ] Open only a fixed approved checkout URL from **Buy for $29** in the system browser. Send no repository information or device fingerprint. Keep payment details entirely with the provider. A browser return or success page never grants access.
- [ ] Deliver one signed key per settled order by receipt or email. Test duplicate delivery, inventory exhaustion and delayed email. Provide **Find my key** through the order receipt or verified support lookup. Allow paste and offline entry on a replacement computer. Show only a masked reference in Settings.
- [ ] Document cancellation, refunds, compromised keys and lost access. Never require a second purchase for an undelivered key. Keep license verification independent of checkout availability.

**Pass when** a test order on each platform delivers a working key, repeated delivery returns the same key and failed or canceled payments grant nothing. Reinstall and activate offline, upgrade the app, disconnect the network and verify full lifetime access. Confirm no production keys or live purchases were used in tests.

## Phase 9 release gate

Use the [existing release checklist](PLAN.md#9-release-readiness). Run the following checks after each implementation phase and append dated evidence to PLAN.md. Include platform, fixtures, test results, binary and dependency changes, remaining gaps and rollback steps.

| Location        | Checks                                                                                                            |
| --------------- | ----------------------------------------------------------------------------------------------------------------- |
| Repository root | `pnpm install --frozen-lockfile`, `pnpm lint`, `pnpm format:check`, `pnpm test`, `pnpm build`, `git diff --check` |
| src-tauri       | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`                                    |
| Native          | `pnpm tauri dev` on loopback port 1420, then `pnpm tauri build` and installed Windows and macOS walkthroughs      |

Before selling, confirm the final bundle identifier, signed Windows installer, signed and notarized macOS app, supported OS versions, license recovery, snapshot compatibility, privacy behavior and customer documentation. Rehearse rollback to the last verified build without losing keys or saves. Enable checkout only after the packaged release and delivery process pass together.
