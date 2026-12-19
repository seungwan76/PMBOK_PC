---
name: git-push
description: >-
  Stages, commits, and pushes completed changes in PMBOK_PC_Work to
  https://github.com/seungwan76/PMBOK_PC.git (origin main). Use this skill whenever
  the user says "git-push", "/git-push", or asks to push/apply completed work to GitHub
  for this project.
---

# git-push (PMBOK_PC)

Stage, commit, and push local project changes safely to `https://github.com/seungwan76/PMBOK_PC.git` (`origin main`).

## Target Repository
- Remote: `origin` (`https://github.com/seungwan76/PMBOK_PC.git`)
- Branch: `main`

## Steps

1. **Inspect status, diff, and remote**
   Run inside the workspace:
   ```powershell
   git status --short --branch
   git diff --stat
   git remote get-url origin
   ```
   - Verify `origin` points to `https://github.com/seungwan76/PMBOK_PC.git`. If missing or different, stop and confirm with the user.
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

3. **Push to `origin main`**
   Run (outside the sandbox if network access to `github.com` is blocked by sandbox policy):
   ```powershell
   git push origin main
   ```
   - Never use `--force` unless explicitly requested by the user.
   - If push is rejected because the remote has newer commits, stop and report it (offer to run `git-pull` first and resolve any conflict before pushing again).

4. **Report result**
   Summarize concisely in Korean:
   - Pushed commit hash and message
   - Number of changed files (`git show --stat --oneline HEAD`)
   - Target repository and branch (`https://github.com/seungwan76/PMBOK_PC.git`, `main`)
