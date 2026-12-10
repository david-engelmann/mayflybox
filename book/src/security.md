# Security Model and Verification

## Release archive verification

```sh
curl -fsSLO https://github.com/david-engelmann/mayflybox/releases/download/v0.4.0/mayflybox-v0.4.0-x86_64-unknown-linux-gnu.tar.gz
curl -fsSLO https://github.com/david-engelmann/mayflybox/releases/download/v0.4.0/SHA256SUMS.txt
sha256sum -c --ignore-missing SHA256SUMS.txt
```

## Threat boundaries and disclosure

- Mayflybox uses unprivileged Linux kernel namespaces rather than a hardware hypervisor or micro-VM, so kernel-level isolation shares the host Linux kernel (`CONTRACT.md` `MF-1` and `MF-12`).
- Inspection commands `doctor`, `explain`, and `mcp` never follow symbolic links, never expose environment variable values, and never create run directories or spawn child tasks.
- Host home and workspace directories are absent from the sandbox unless explicitly mounted read-only via `--ro-bind`.
- Report suspected security vulnerabilities privately through [GitHub Security Advisories](https://github.com/david-engelmann/mayflybox/security/advisories/new).
