---
name: forge
description: Use the forge CLI to work with pull requests on the Forgejo repository in the current directory.
---

# Forge CLI

`forge` is a focused CLI for the Forgejo repository in the current directory. It
reads the repository host, owner, and name from the `origin` remote and uses
`FORGEJO_TOKEN` for authenticated API requests.

## Commands

- `forge ping`: Print the authenticated Forgejo user's name.
- `forge pr view <NUMBER>`: View a pull request.
- `forge pr create --title <TITLE> --body <MARKDOWN_FILE> [--base <BASE>] [--head <HEAD>]`: Create a pull request. `--base` defaults to `main`; `--head` defaults to the current branch.
- `forge pr edit <NUMBER> [--title <TITLE>] [--body <MARKDOWN_FILE>]`: Edit a pull request. Provide at least one option.
- `forge pr comment <NUMBER> (--message <TEXT> | --body-file <MARKDOWN_FILE>) --image <IMAGE_FILE> [--alt <TEXT>]`: Add a comment with an uploaded image.
- `forge pr merge <NUMBER> [--method <METHOD>]`: Merge a pull request. Methods are `merge`, `rebase`, `rebase-merge`, `squash`, and `fast-forward-only`; the default is `merge`.
- `forge skill install`: Install or refresh this skill at `.agents/skills/forge/SKILL.md`.
- `-h, --help`: Show help for any command or subcommand.
