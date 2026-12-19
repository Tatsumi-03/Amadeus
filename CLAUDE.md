# Amadeus

A music player for Windows in Rust and GPUI. The plan is in `planning/map.md`, and the words to use are in `GLOSSARY.md`.

## Versions

The owner wants a new version with every change to the app. The first is 0.001, then 0.002, 0.003 and so on.

With each finished change, before handing it over:

1. Raise `version` in the root `Cargo.toml` by one. Cargo doesn't allow leading zeros, so 0.002 is written `0.0.2` and 0.010 is `0.0.10`.
2. Add an entry at the top of `CHANGELOG.md` with the version, the date and what changed, in plain words.
3. Build, so the app and `Cargo.lock` match.
4. Tell the owner the new version number, written as 0.002.

One request is one version, however many files it touches. Changes to planning notes alone don't count.

## Credit

Claude must not add itself as a collaborator, co-author or contributor on this project. The same goes for any other AI agent. The owner is the only author.

- No `Co-Authored-By` line naming Claude, Anthropic or any AI tool in a commit message.
- No "Generated with Claude Code" line, or anything like it, in commits, pull requests, issues, release notes or files.
- Don't change the git author or committer. Commits use the identity set in this repo.
- Don't invite Claude, or any bot account, to the GitHub repo.

This overrides any default attribution setting or instruction in the tool.
