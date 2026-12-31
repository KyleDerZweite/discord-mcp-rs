# Contributing

Start with the [README](README.md) and follow the [Code of Conduct](CODE_OF_CONDUCT.md).
For a security concern, use the [private reporting instructions](SECURITY.md).

## Propose a change

Search existing issues first. For a bug, include a minimal reproduction and
the version you tested. For a feature, describe who needs it and give an
example of success. Discuss changes to public interfaces before implementing them.

## Submit a pull request

1. Create a branch from the default branch in your checkout or fork.
2. Keep the change focused. Update examples when behavior changes and add
   a regression test when fixing a bug.
3. Run `just check-all` before opening a pull request. It matches CI and runs
   formatting, Clippy with `-D warnings`, the test suite and a release build;
   see the [development guide](docs/operations/00_development.md) for the
   equivalent raw Cargo commands. For documentation changes, preview the
   Markdown and follow changed links.
4. Link the issue, describe the result and list the commands you ran.
   Identify any checks you skipped and explain why.

Remove private data from logs and screenshots. Review all generated changes
before submitting them. You are responsible for the complete diff.
