# Worktree

A local desktop utility for inspecting Git worktrees on Windows and macOS. This checkout contains the first application implementation. Native validation, signing and release qualification are outstanding. Use disposable repositories for evaluation, especially for operations that change or remove files.

## Worktree Pro preview

Choose **Start 7-day trial** to begin 168 hours of access. Nothing is charged. Settings shows the local end date. A large backward clock change pauses access until corrected. Projects and saved files remain on disk after expiry. Existing testers keep their preferences and opt in separately. This development build has no live checkout. Do not sell it. The planned price is USD 29 once.

The native app checks Ed25519 signatures offline. Release engineering must supply the public ring at compile time through `WORKTREE_PUBLIC_KEYS` as comma-separated `id=hex` entries. Without a ring the app accepts no keys. Retain prior public keys when adding a new one. Store the signing material separately and offline. No device identification, account, license server or remote revocation is used. Removing all local state can reset a trial. Keep the original receipt and key.

## Save and recover

In Time Machine choose a checkout and review the files. Select individual untracked files, then save or enable session protection. Leaving that checkout or closing Time Machine stops protection. Recheck the exclusions, including ignored files, generated folders, likely credentials, links and files over 16 MiB. Secret detection is imperfect. Working bytes include unstaged edits on top of staged edits. A save cannot restore Git staging, databases or running services.

The local `pro-v1/versions-v1` store deduplicates SHA-256 content. Back up the whole folder. Captures are limited to 10,000 entries and 128 MiB each. When full, review saves for removal or increase the limit. Unpin before removing. **Mark as working** is your own label. Review a version to select files for a copy of the current tracked checkout. Export writes just the captured files, even after expiry or removal of the original project. Choose an empty local directory outside your checkout. If copying stops, inspect the partial copy and retry in another empty folder.

## Compare experiments

Create a branch from the selected commit in Playground. Approve a parent folder in Settings before choosing it for a new worktree. Local edits are excluded. Pick up to two alternatives. Install project dependencies yourself in each copy. Opening a preview runs the local Vite or Next.js entry point using Node from PATH. Check the executable, arguments and folder. Run only trusted projects. They have your account's access to files and the network. The external browser handles pages and redirects. Stop previews before cleaning up. **Run Node tests** requires a tracked `worktree.test.mjs` in the checkout root.

## Rehearse and apply

Choose **Keep this version** or open Merge Studio. Compare the destination and source, review the predicted conflict list and create a named draft. Only committed heads participate. The draft is a new linked checkout on `combined/<name>`. Resume it from Continue review even if the app closes. Reinspect after editing. Choose a side for supported text conflicts or resolve and stage in an editor. Unsupported histories and ambiguous conflicts need manual review.

Save the combined commit, then approve the tracked Node check. Configure your Git author in the repository before committing. Apply requires a current passing check, matching heads and clean checkouts, including ignored files. The destination must have full recovery coverage. Apply saves a verified copy before a fast-forward. To undo in a separate folder, export the **Before apply** version. This preserves later work. Branches are retained and nothing is pushed.

## Run locally

Install Git, Node 24, pnpm 10.29.3 and stable Rust with rustfmt and Clippy. Windows requires MSVC C++ Build Tools, the Windows SDK and WebView2. macOS requires Xcode Command Line Tools.

```sh
pnpm install --frozen-lockfile
pnpm tauri dev
```

The Vite development server listens on loopback port 1420. Use the desktop app for native commands.

## First session

1. On first launch, use **Find your Git projects**. Choose your account, one accessible profile, the local profiles directory, all fixed local drives or handpicked folders. Review the actual paths, then select **Allow and scan**. Worktree never requests administrator access. Directory names must be visited to find Git projects, but unrelated folders are never measured. Inaccessible entries, symlinks, junctions, remote drives and unsupported Git configurations may limit coverage.
2. **Overview** opens after setup. Use **Add Repository** to approve additional folders. Select a summary card to see the projects, worktrees or storage behind it. **Review Candidates** opens a filtered cleanup list. Each removal still requires review. Open **Projects** for the full explorer. Projects appear as they are validated. Expand a project to inspect linked checkouts, or open its name for the **Worktrees** list and graph. The **Changes** tab shows index and working changes, untracked filenames and unresolved conflicts. The `worktree.agent` Git configuration key is the only source for agent identity.
3. **History** shows reachable commits and the worktrees pointing at them. Select a commit for metadata and expandable patches. Choose branches, worktree heads or loaded commits as comparison endpoints. **Conflicts** separates unmerged entries, isolated committed merge predictions and paths touched on both sides. Uncommitted edits are excluded from predictions. Resolve conflicts in your editor.
4. **Branches** shows local branches and locally known remote-tracking references. The comparison base defaults to the saved choice, origin HEAD, main or master, when available. Choose an explicit local base before branch or worktree removal. **Fetch origin** contacts the remote only after confirmation. Other inspection uses available local objects.
5. **Storage** measures logical bytes automatically. Select a category, project, worktree and folder to drill down. Tracked files outside dependency, build and cache directories are grouped as source and assets. Shared Git metadata is counted once per project. Hard-linked files are separate in the global total. Folder details are capped at the 100 largest entries per level with the remainder aggregated. Sizes can differ from physical allocation.
6. For eligible generated directories use **Review folder cleanup**. Only fully ignored folders with complete evidence can be moved to system trash. Links, tracked files, nested repositories and recent writes block cleanup. Stop builds and editors before confirming. Emptying system trash is a separate user action. **Storage → Cleanup** separately reviews worktrees and stale registrations. Removing a worktree retains its branch.
7. **Settings** can add, replace or forget locations without deleting repository files. **Refresh** rechecks known projects. **Rescan All** repeats discovery across approved locations. Native watchers monitor handpicked locations and known project paths where possible. Use a rescan for new projects elsewhere, moved repositories, unavailable locations or missed events. Press Ctrl+K on Windows or ⌘K on macOS for navigation and search.

## Appearance and dashboard

**Settings → Appearance → Font size** changes text throughout Worktree. Small, Normal, Large and Extra large use 13, 14, 15 and 16 px sidebar labels respectively. Normal is the default. Both themes share this preference, which survives artwork resets and restarts.

Under **Main artwork**, Midnight Dunes offers Moonlit desert, Aurora fjord, Ember canyon and Violet orbit. Japan Pixel offers Mountain sunset, Mount Fuji, Cherry blossoms and Lakeside torii. The preview cards show the current combination for each style.

**Settings → Appearance** switches between Midnight Dunes and Japan Pixel. Set Main artwork or Sidebar artwork to Off independently. Each style remembers its choices when you switch or restart. Restore theme defaults resets only the selected style. Old System, Light and Dark selections open in Midnight Dunes. Changing artwork does not initiate discovery, fetch or storage scans.

New installations start in Midnight Dunes with artwork disabled. Existing installations retain their preferences. The Projects view displays the latest available repository observation or commit time and marks partial measurements. Activity contains local observations for this session.

The application bundles the illustrations, Pixelify Sans and DotGothic16 Latin fonts, and Lucide and Pixelarticons symbols. License notices are in [public/licenses](public/licenses). Other scripts use available system fonts.

## Privacy and recovery

Rust handles Git subprocesses, scanning, native dialogs and local preferences. React renders snapshots and submits scoped commands. No accounts, analytics or application backend are used. Git operations run with restricted configuration, so repositories using custom helpers, filters or object stores may have limited support.

The app stores approved roots, base references, successful fetch timestamps and display settings in `preferences-v1.json` under the Tauri application configuration directory. The local catalog in `catalog-v1.json` stores approved project paths, branch and worktree summaries, commit counts and last measured sizes. It excludes changes, commit messages, patches and activity history. Cached results are revalidated on launch. If preferences are corrupted, close the app and move that file aside before restarting. Restore access to unavailable drives before investigating missing worktrees. After a failed stash apply, inspect conflicts before retrying. The stash is retained.

## Validation and packaging

Follow [AGENTS.md](AGENTS.md) for build and validation commands. Run `pnpm test` for frontend tests. Native tests use temporary repositories. Run `pnpm tauri build` for platform bundles. The Windows target is NSIS and the macOS target is an app bundle. Confirm the production identifier, signing and macOS notarization before distribution.

See [PLAN.md](PLAN.md) for implementation status, limitations and verification evidence.
