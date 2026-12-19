---
name: git-pull
description: >-
  Pulls the latest changes from https://github.com/seungwan76/PMBOK_PC.git (origin main)
  into the current PMBOK_PC_Work project. Use this skill whenever the user says
  "git-pull", "/git-pull", or asks to pull/sync the latest changes from GitHub for this project.
---

# git-pull (PMBOK_PC)

Pull the latest commits from `https://github.com/seungwan76/PMBOK_PC.git` (`origin main`) safely into the local workspace.

## Target Repository
- Remote: `origin` (`https://github.com/seungwan76/PMBOK_PC.git`)
- Branch: `main`

## Steps

1. **Check local working tree and remote configuration**
   Run inside the workspace:
   ```powershell
   git status --short --branch
   git remote get-url origin
   ```
   - Verify `origin` points to `https://github.com/seungwan76/PMBOK_PC.git`. If missing or different, stop and confirm with the user before changing remotes.
   - If there are uncommitted local changes that could conflict with incoming commits, report them to the user and ask whether to stash, commit, or abort (do **not** run `git reset --hard` or discard local changes).

2. **Pull latest changes from `origin main`**
   Run (outside the sandbox if network access to `github.com` is blocked by sandbox policy):
   ```powershell
   git pull --ff-only origin main
   ```
   - If `--ff-only` fails because local and remote branches diverged, do **not** force-merge or rebase blindly; show `git log --oneline --graph -n 10 --all` and ask the user how to resolve.

3. **Report result**
   Summarize concisely in Korean:
   - Whether the workspace was already up to date or updated
   - New commit hash(es) and changed file list (`git log -n 5 --oneline` or `git diff --stat ORIG_HEAD..HEAD` when updated)
   - If `src-tauri/` or `*.html` / `*.js` changed, note that `npm run build` can be run to refresh `release/PMBOK Manager.exe`.
