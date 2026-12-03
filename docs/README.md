# Mayflybox Documentation Index

This directory holds the operator and sandbox architecture guide and adaptive SVG visual diagrams for `mayflybox`.

## Documents and references

- [GUIDE.md](GUIDE.md), the single-page operator and sandbox architecture guide covering Linux namespace isolation, private writable `/work` and `/tmp` `tmpfs` mounts, `--ro-bind` read-only host mounts, environment scrubbing, resource bounds, exit codes, and three-layer cleanup.
- [Operator Handbook](../book/src/SUMMARY.md), the multi-chapter `mdBook` manual published at [david-engelmann.github.io/mayflybox](https://david-engelmann.github.io/mayflybox/).
- [CONTRACT.md](../CONTRACT.md), the complete obligation specification from `MF-1` through `MF-18`.
- [examples/README.md](../examples/README.md), runnable Rust and Python sandbox quickstarters with captured outputs.

## Visual assets

- [assets/hero.svg](assets/hero.svg), adaptive light and dark overview card (with explicit [assets/hero-dark.svg](assets/hero-dark.svg) and [assets/hero-light.svg](assets/hero-light.svg) variants).
- [assets/architecture.svg](assets/architecture.svg), adaptive Linux namespace init and three-layer incineration diagram.
- [assets/safety-stack.svg](assets/safety-stack.svg), adaptive four-tool composition diagram alongside `arvin`, `ironpost`, and `nightlatch`.
- [assets/social-card.svg](assets/social-card.svg) and [assets/social-card.png](assets/social-card.png), `1280x640` social preview card.
