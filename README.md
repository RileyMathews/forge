# forge

`forge` is a personal Forgejo CLI.

## Install

```sh
cargo install --path .
```

## Development

```sh
cargo run -- --help
cargo test
```

## Agent skill

Install the bundled Forge CLI skill in the current repository:

```sh
forge skill install
```

This creates or refreshes `.agents/skills/forge/SKILL.md`.

## Pull requests

Set `FORGEJO_TOKEN` and run these commands inside a repository whose `origin`
points to Forgejo:

```sh
forge pr view 12
forge pr create --title "Add a feature" --body pr.md
forge pr edit 12 --title "Updated title" --body pr.md
forge pr comment 12 --message "Verified the mobile layout" --image screenshot.png
forge pr merge 12
```

`create` requires a Markdown body file. When omitted, its base defaults to
`main` and its head defaults to the current branch. Use `--base` and `--head`
to override them. `edit` requires at least one of `--title` or `--body`.

Create a comment containing notes and an uploaded image with `pr comment`.
Provide exactly one of `--message` for inline text or `--body-file` for a
Markdown file. Use `--alt` to override the image's alternative text:

```sh
forge pr comment 12 --body-file verification.md --image screenshot.png \
  --alt "Responsive checkout"
```

The command requires a token with `read:repository` and `write:issue` scopes.
Forgejo's configured attachment size, type, and quota limits apply.
