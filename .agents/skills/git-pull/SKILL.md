---
name: git-pull
description: >-
  Pulls the latest changes for the current local branch from
  https://github.com/seungwan76/PMBOK_PC.git (origin/<current-branch>)
  into the current PMBOK_PC project. Use this skill whenever the user says
  "git-pull", "/git-pull", or asks to pull/sync the latest changes from GitHub for this project.
---

# git-pull (PMBOK_PC)

Pull the latest commits from `https://github.com/seungwan76/PMBOK_PC.git` (`origin/<current-branch>`) safely into the local workspace.

## Target Repository
- Remote: `origin` (`https://github.com/seungwan76/PMBOK_PC.git`)
- Branch: Detected dynamically from the current checked-out Git branch (`<branch>`)

## Steps

1. **Locate the Git repository, detect the current branch, and check remote configuration**
   Run inside the workspace (if the workspace root is not a Git repository itself, check whether a project subfolder such as `PMBOK_PC/` contains `.git` and run commands there):
   ```powershell
   git rev-parse --show-toplevel
   git branch --show-current
   git status --short --branch
   git remote get-url origin
   ```
   - If no Git repository exists in the current project, stop and inform the user.
   - Save the output of `git branch --show-current` as `<branch>`. If it is empty (detached `HEAD`), stop and ask the user which branch to pull.
   - Verify `origin` points to `https://github.com/seungwan76/PMBOK_PC.git`. If missing or different, stop and confirm with the user before changing remotes.
   - Optionally check the configured upstream with `git rev-parse --abbrev-ref --symbolic-full-name "@{u}"`; if it differs from `origin/<branch>`, report the mismatch and confirm with the user before pulling.
   - If there are uncommitted local changes that could conflict with incoming commits, report them to the user and ask whether to stash, commit, or abort (do **not** run `git reset --hard` or discard local changes).

2. **Pull latest changes from `origin <branch>`**
   Run (outside the sandbox if network access to `github.com` is blocked by sandbox policy):
   ```powershell
   git pull --ff-only origin <branch>
   ```
   - If `--ff-only` fails because local and remote branches diverged, do **not** force-merge or rebase blindly; show `git log --oneline --graph -n 10 --all` and ask the user how to resolve.

3. **Report result**
   Summarize concisely in Korean:
   - Target repository and actual branch (`<branch>`)
   - Whether the workspace was already up to date or updated
   - New commit hash(es) and changed file list (`git log -n 5 --oneline` or `git diff --stat ORIG_HEAD..HEAD` when updated)
   - If `src-tauri/` or `*.html` / `*.js` changed, note that `npm run build` can be run to refresh `release/PMBOK Manager.exe`.
