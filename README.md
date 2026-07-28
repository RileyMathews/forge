# forge

`forge` is a personal Forgejo CLI focused on pull request workflows, starting with reliable image uploads in comments.

## Install

```sh
cargo install --path .
```

## Comment with images

Set a Forgejo API token with repository write access:

```sh
export FORGEJO_TOKEN=...
```

From a clone with an `origin` remote, add a pull request comment and embed one or more images:

```sh
forge pr comment 42 --body "Before and after" --image before.png --image after.png
```

The command uploads each image using Forgejo's issue attachment API, then appends its Markdown image link to the comment. The repository and host are inferred from `origin`; use `--host` or `FORGE_HOST` to override the host.

## Roadmap

- PR viewing and review actions
- Create and edit PRs
- Clipboard image capture
