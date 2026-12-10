# Contracts, Completions, and Defense-in-Depth Integration

## Falsifiable obligations (`S1` to `S5`, `MF-1` to `MF-21`)

Every invariant of `mayflybox` is stated in `CONTRACT.md` before implementation and pinned by automated tests across `tests/mayfly.rs`, `tests/setup.rs`, `tests/examples_and_docs.rs`, and `tests/launch_v040.rs`. Core setup obligations `S1` to `S5` govern repository hygiene, CI parity, and zero em/en dash enforcement, while `MF-1` through `MF-21` cover fresh 6-namespace isolation, scrubbed environment variables, read-only bind validation, three-layer cleanup, release supply-chain hardening, read-only inspection and MCP serving, and `v0.4.0` documentation.

## Installing shell completions

```sh
mayflybox completions bash > ~/.local/share/bash-completion/completions/mayflybox
mayflybox completions zsh > ~/.zfunc/_mayflybox
mayflybox completions fish > ~/.config/fish/completions/mayflybox.fish
mayflybox completions powershell > mayflybox.ps1
```

## Composing `mayflybox` in an agent loop

In a defense-in-depth supervisor, `arvin` checks run stage health, `ironpost` gates the proposed command, `nightlatch` injects any required scoped token into `--allow-env`, and `mayflybox` executes the command inside a fresh namespace sandbox that vanishes on exit. Read the runnable walkthrough and CI specification in [Four-Tool Suite Composition](./suite-composition.md) and [`examples/suite-composition/run.py`](https://github.com/david-engelmann/mayflybox/blob/main/examples/suite-composition/run.py).
