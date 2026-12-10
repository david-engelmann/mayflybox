# Documentation

Index of documentation, contracts, and rendered media shipped with `mayflybox` (`v0.4.1`).

## Primary guides

- [Operator Handbook (`book/`)](../book/src/README.md) holds the twelve-chapter reference rendered to [GitHub Pages](https://david-engelmann.github.io/mayflybox/).
- [Operator Guide](GUIDE.md) covers namespaces, prepared roots, `--ro-bind`, `--allow-env`, resource bounds, and three-layer cleanup.
- [Contract](../CONTRACT.md) records setup obligations `S1` to `S5` and feature obligations `MF-1` to `MF-21`.
- [Security Policy](../SECURITY.md) defines supported releases (`0.4.x`), namespace boundaries, and private advisory disclosure.

## Visual media and showcase cards

- `media/mayflybox-lockup-dark.svg` and `media/mayflybox-lockup-light.svg` render adaptive header branding.
- `media/how-it-works-dark.svg` and `media/three-layer-teardown-dark.svg` visualize single-run isolation and janitor cleanup alongside light variants.
- `media/safety-stack-dark.svg` and `media/safety-stack-light.svg` show optional runtime composition with `ironpost`, `nightlatch`, and `arvin`.
- `media/icon.png`, `media/social-card-dark.png`, `media/demo.gif`, and `media/demo-poster.png` are generated deterministically by `scripts/media/render_assets.py`.
- `assets/hero.svg`, `assets/architecture.svg`, `assets/safety-stack.svg`, `assets/social-card.svg`, and `assets/social-card.png` provide legacy adaptive SVG assets.
