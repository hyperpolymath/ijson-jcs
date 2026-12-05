<!-- SPDX-License-Identifier: MPL-2.0 -->
# Contributing

Thanks for helping with `ijson-jcs`.

## Ground rules

- Open an issue first for anything larger than a small fix.
- Report security problems privately, following [SECURITY.md](.github/SECURITY.md).
- Contributions are accepted under the repository licence (MPL-2.0). Do not add code you cannot license that way.

## Before you open a pull request

Run these Rust checks from CI locally:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
cargo test --locked --test feature_unification --features serde_json/arbitrary_precision
cargo test --locked --manifest-path verification/creusot/Cargo.toml
```

- Every behaviour change needs a test. Bug fixes need a test that fails without the fix.
- Conformance and differential vectors live in `tests/`. Do not edit recorded vectors to make a test pass; explain the change in the pull request.
- Keep warnings at zero. CI treats clippy warnings as errors.
- Update `CHANGELOG.adoc` for user-visible changes.

## Pull requests

- One topic per pull request, with a short description of what and why.
- A maintainer reviews every pull request before merge.
- Commits are signed where the maintainer's rules require it.
