# Shell Completions and Defense-in-Depth Integration

## Installing shell completions

```sh
mayflybox completions bash > ~/.local/share/bash-completion/completions/mayflybox
mayflybox completions zsh > ~/.zfunc/_mayflybox
mayflybox completions fish > ~/.config/fish/completions/mayflybox.fish
mayflybox completions powershell > mayflybox.ps1
```

## Composing `mayflybox` in an agent loop

In a defense-in-depth supervisor, `arvin` checks run stage health, `ironpost` gates the proposed command, `nightlatch` injects any required scoped token into `--allow-env`, and `mayflybox` executes the command inside a fresh namespace sandbox that vanishes on exit.
