---
name: git-push
description: >-
  Stages, commits, and pushes completed changes in the current PMBOK_PC project
  to https://github.com/seungwan76/PMBOK_PC.git (origin/<current-branch>). Use this
  skill whenever the user says "git-push", "/git-push", or asks to push/apply
  completed work to GitHub for this project.
---

# git-push (PMBOK_PC)

Stage, commit, and push local project changes safely to `https://github.com/seungwan76/PMBOK_PC.git` (`origin/<current-branch>`).

## Target Repository
- Remote: `origin` (`https://github.com/seungwan76/PMBOK_PC.git`)
- Branch: Detected dynamically from the current checked-out Git branch (`<branch>`)

## Steps

1. **Locate the Git repository, detect the current branch, and inspect status/diff/remote**
   Run inside the workspace (if the workspace root is not a Git repository itself, check whether a project subfolder such as `PMBOK_PC/` contains `.git` and run commands there):
   ```powershell
   git rev-parse --show-toplevel
   git branch --show-current
   git status --short --branch
   git diff --stat
   git remote get-url origin
   ```
   - If no Git repository exists in the current project, stop and inform the user.
   - Save the output of `git branch --show-current` as `<branch>`. If it is empty (detached `HEAD`), stop and ask the user which branch to push to.
   - Verify `origin` points to `https://github.com/seungwan76/PMBOK_PC.git`. If missing or different, stop and confirm with the user.
   - Optionally check the configured upstream with `git rev-parse --abbrev-ref --symbolic-full-name "@{u}"`; if it differs from `origin/<branch>`, report the mismatch and confirm with the user before pushing.
   - Check that no unintended temporary/build/secret files (`.env`, `node_modules/`, `src-tauri/target/`, `dist/`, credentials) are being staged.
   - If there are no local changes and no unpushed commits (`ahead 0`), inform the user and stop.

2. **Stage and commit changes**
   - If there are uncommitted changes:
     ```powershell
     git add -A
     git status --short
     ```
   - Write a clear, concise commit message summarizing the actual changes (or use the exact message supplied by the user).
   - Commit with:
     ```powershell
     git commit -m "<commit message>"
     ```
   - If the user has not changed Git author config, do not override it; use the configured `Seungwan Ryu <seungwan76@gmail.com>`.

3. **Push to `origin <branch>`**
   Run (outside the sandbox if network access to `github.com` is blocked by sandbox policy):
   ```powershell
   git push origin <branch>
   ```
   - If no upstream tracking branch is configured for `<branch>`, use `git push -u origin <branch>` only after confirming with the user if unintended remote branch creation is possible.
   - Never use `--force` unless explicitly requested by the user.
   - If push is rejected because the remote has newer commits, stop and report it (offer to run `git-pull` first and resolve any conflict before pushing again).

4. **Report result**
   Summarize concisely in Korean:
   - Pushed commit hash and message
   - Number of changed files (`git show --stat --oneline HEAD`)
   - Target repository and actual branch (`https://github.com/seungwan76/PMBOK_PC.git`, `<branch>`)
