# Repository instructions

Before continuing paused work, inspect the current branch, `git status`, and recent commits in this worktree. Use the current checkout as the source of truth; earlier chat context may describe files that have since been migrated. Do not restore superseded files from an older checkpoint or finish work in another checkout without integrating it here.

First-party implementation and test code uses Rust 2024, Nushell, and Nix. Keep QML and its embedded JavaScript where Qt requires them, the scoped Electron adapter JavaScript, C for kernel or driver interfaces, browser test pages, and upstream patches. Do not add first-party Python, C++, or other script languages. When changing a fixture, migrate its existing behavior and remove its superseded source.

Before claiming a migration or refactor complete, run `nix build .#checks.x86_64-linux.source-contracts --no-link` and the relevant build or behavioral tests, then verify this worktree is the one containing the result.

## Development loop

Start with the affected component's build and isolated behavior tests. Use the
focused commands in CONTRIBUTING.md. Keep implementation work moving while
broader checks run in the background. A consumer system rebuild, fleet
publication and reboot are separate deployment steps. Run required release
checks before publication and preserve the consumer's activation safeguards.

## Engineering Showcase

At handoff, check whether the change affects the project's description,
supported behavior, limitations, attribution, demo, evidence or links.
For Lumen, distinguish desktop behavior from compositor patches and host policy.
Separate isolated fixtures, nested renders and checks on a live desktop.

If the showcase needs an update, add or refresh one entry in the private
Obsidian note “Homepage plan and project updates” under “Project updates”
when available and authorized. Include the project, revision or PR, what
changed, checks and limitations, and a proposed sentence for the website.
If the note is unavailable, include the same details in the task summary.
For work with no impact, say so briefly in the summary and skip the entry.
Keep private notes out of this repository. A handoff does not authorize
editing the frozen preview or publishing website changes.
