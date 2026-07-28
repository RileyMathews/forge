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

## Pull requests

Set `FORGEJO_TOKEN` and run these commands inside a repository whose `origin`
points to Forgejo:

```sh
forge pr view 12
forge pr create --title "Add a feature" --body pr.md
forge pr edit 12 --title "Updated title" --body pr.md
forge pr merge 12
```

`create` requires a Markdown body file. When omitted, its base defaults to
`main` and its head defaults to the current branch. Use `--base` and `--head`
to override them. `edit` requires at least one of `--title` or `--body`.
