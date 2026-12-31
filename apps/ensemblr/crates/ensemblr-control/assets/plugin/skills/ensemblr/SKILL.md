---
name: ensemblr
description: How Ensemblr works from inside it. The Workspace, its git worktree and its Child worktrees, the Ensemblr control tools and what their answers mean, `.ensemblr/settings.toml` (setup and run scripts, git, prompts, environment variables, Infisical, Linear) and the compute queue. Read it when a task touches repository settings, run scripts, terminals, Workspaces or branches, the diff and its review comments, or any tool whose name contains `ensemblr_`.
---

# Ensemblr

Ensemblr runs coding agents in Workspaces. Each Workspace of a Project is a git worktree of its own, on a branch of its own cut from the Project's base branch, so agents in different Workspaces never share a working tree. Within a Workspace, an Orchestrator can give a sub-agent a Child worktree of its own, which merges back into the root worktree's branch. A Workspace has chat tabs, each showing one Session with one Harness (Claude Code, Codex, Pi or Muse Code), and a dock below them with its setup script, its run scripts and its terminals. A Workspace sits on the Board in one column: backlog, in progress, in review, done or canceled.

Ensemblr's daemon owns all of it, and its control tools let an agent drive the app: start and wait on other Sessions, run terminals and heavy commands, read the diff and its review comments, move the Workspace on the Board, work with Linear. This skill writes each tool bare, as `ensemblr_<name>`, which is how Pi holds them; Claude Code, Codex and Muse Code hold the same tools as `mcp__ensemblr__ensemblr_<name>`. Which ones you hold depends on who you are: a sub-agent holds fewer than the Session that started it, and an agent run from a Workspace terminal has no chat tab.

`.context/` at the Workspace's root is Ensemblr's working directory there: plans (`.context/plans/`), compute-queue logs (`.context/compute-queue/`) and attachments live under it. Keep scratch files you need to hand on there too.

Ensemblr also ships the factory, a second plugin that a person or an Issue pickup starts: `/factory:maintain` triages or builds tracker issues, `/factory:build` turns one source into a whole app, and `/factory:adopt` installs the factory's files in a repository. Don't start one yourself.

Read the reference you need:

- `references/control-tools.md`: the tools by what they are for, what their answers mean, the waits that come back as laps, and the failure codes.
- `references/settings-toml.md`: every key of `.ensemblr/settings.toml`, the repository's committed settings.
- `references/workspaces-and-git.md`: worktrees, Child worktrees and merging them back, branches and names, the git rules agents follow, the Permission modes, Plan Mode and AFK, pull requests.
