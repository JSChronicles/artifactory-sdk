# foundry-rust-template

[![Rust CI](https://github.com/JSChronicles/foundry-rust-template/actions/workflows/rust.yaml/badge.svg)](https://github.com/JSChronicles/foundry-rust-template/actions/workflows/rust.yaml)

<img src="images/logo.png" alt="Foundry" width="80">

A Rust 2024 starter with a command-line application, a small library and no
third-party crates. The sample counts health events by region using a local
file. You can run it without cloud credentials.

## Run the CLI

Install [Rust with rustup](https://rustup.rs/). The [toolchain file](rust-toolchain.toml)
selects stable Rust with rustfmt and Clippy.

```sh
cargo run --locked -- regions.txt
```

Each nonblank line in [regions.txt](regions.txt) represents one event. The
program trims surrounding whitespace and prints each region in sorted order.

```text
us-east-1 1
us-west-2 2
```

Use `cargo run -- --help` for usage. An unreadable file exits with code 1.
Missing or extra arguments exit with code 2.

## Library examples

Both examples use [count_events](src/lib.rs) directly and run without credentials.

- [Region lookup](examples/region_lookup.rs) counts events from a string and
  prints zero for a requested region with no events.
- [Repeated events](examples/repeated_events.rs) embeds the sample file at
  compile time and prints only regions with more than one event.

```sh
cargo run --locked --example region_lookup
cargo run --locked --example repeated_events
```

## Rust project files

| File | What it controls |
| --- | --- |
| [Cargo.toml](Cargo.toml) | Package metadata, Rust edition, dependency requirements and lint rules. Edit this file to change project settings. |
| [Cargo.lock](Cargo.lock) | Exact package versions selected by Cargo. Commit this generated file. Use `--locked` to catch builds that would change it. |
| [rust-toolchain.toml](rust-toolchain.toml) | The compiler channel and components rustup selects for this directory. This template follows stable Rust with rustfmt and Clippy. |

## Start a project

1. Use this template on GitHub or copy its files into a new repository.
2. Replace `foundry-rust-template` with your package name and
   `foundry_rust_template` with its underscore form in source and doctests.
   Update the owner in the badge, issue links and [CODEOWNERS](CODEOWNERS).
3. Edit the description and license details in [Cargo.toml](Cargo.toml).
   Run `cargo check` to refresh Cargo.lock and commit it. Publishing is disabled by default.
4. Replace the example in [main.rs](src/main.rs) and [lib.rs](src/lib.rs),
   the [library examples](examples/), sample file and [CLI tests](tests/cli.rs). Keep argument parsing and
   file access in the binary so the library stays easy to test.
5. Review [security reporting](docs/SECURITY.md) and [repository setup](docs/GOVERNANCE.md).

## Local checks

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
cargo doc --locked --all-features --no-deps
cargo build --locked --release
```

Run `cargo fmt --all` to apply formatting. The [CI workflow](.github/workflows/rust.yaml)
also treats rustdoc warnings as errors. To run formatting and Clippy on each
commit, install [prek](https://github.com/j178/prek) and run these commands
from the repository root. The hooks are defined in [prek.toml](prek.toml).

```sh
prek install
prek run --all-files
```

Run `cargo test --locked --all-features` separately before opening a pull request.

## Conventions

Use `snake_case` for modules and functions, `UpperCamelCase` for types and
`SCREAMING_SNAKE_CASE` for constants. Use `cargo add` to add dependencies
and review both manifest and lockfile changes.

[Contributing](docs/CONTRIBUTING.md) · [Support](docs/SUPPORT.md) · [Changelog](CHANGELOG.md) · [MIT license](LICENSE)
