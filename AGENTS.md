# Project Guidance

This is a personal Forgejo CLI.

- Keep the CLI slim and minimal.
- Only implement commands explicitly requested by the user.
- Do not add speculative features, compatibility layers, or broad command coverage.
- Prefer small, direct implementations with few dependencies.

## Forgejo API Reference

Fetch the current instance OpenAPI specification from
`https://git.rileymathews.com/swagger.v1.json` when API details are needed.
