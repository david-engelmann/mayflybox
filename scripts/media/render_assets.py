#!/usr/bin/env python3
"""Deterministic brand SVG, PNG, and real-CLI terminal demo renderer for mayflybox.

Run with no arguments to regenerate docs/media/* and update v0.4.1 docs/assets/* SVGs.
Run with --check (including in bare Python CI environments) to verify SVGs match
deterministically and PNG/GIF assets exist with valid headers and expected sizes.
"""

from __future__ import annotations

import argparse
import os
import pathlib
import shutil
import struct
import subprocess
import tempfile
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parents[2]
DOCS_ASSETS = ROOT / "docs" / "assets"
DOCS_MEDIA = ROOT / "docs" / "media"

THEME_DARK = {
    "bg": "#090b10",
    "panel": "#111622",
    "panel2": "#161d2e",
    "border": "#26314a",
    "accent": "#a78bfa",
    "accent_soft": "#2e2459",
    "accent_text": "#ddd6fe",
    "emerald": "#34d399",
    "emerald_soft": "#103b2c",
    "sky": "#38bdf8",
    "sky_soft": "#12344d",
    "amber": "#fbbf24",
    "text": "#f1f5f9",
    "muted": "#94a3b8",
}

THEME_LIGHT = {
    "bg": "#f8fafc",
    "panel": "#ffffff",
    "panel2": "#f1f5f9",
    "border": "#cbd5e1",
    "accent": "#6d28d9",
    "accent_soft": "#ede9fe",
    "accent_text": "#5b21b6",
    "emerald": "#047857",
    "emerald_soft": "#d1fae5",
    "sky": "#0369a1",
    "sky_soft": "#e0f2fe",
    "amber": "#b45309",
    "text": "#0f172a",
    "muted": "#475569",
}


def render_lockup_svg(palette: dict[str, str]) -> str:
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 220" role="img" aria-label="mayflybox overview lockup">
  <rect width="960" height="220" rx="18" fill="{palette['bg']}" stroke="{palette['border']}" stroke-width="1.5"/>
  <rect x="28" y="34" width="152" height="152" rx="22" fill="{palette['panel2']}" stroke="{palette['accent']}" stroke-width="2"/>
  <polygon points="104,54 148,79 148,131 104,156 60,131 60,79" fill="{palette['accent_soft']}" stroke="{palette['accent']}" stroke-width="3"/>
  <polygon points="104,76 128,90 128,120 104,134 80,120 80,90" fill="none" stroke="{palette['emerald']}" stroke-width="2.5"/>
  <circle cx="104" cy="105" r="7" fill="{palette['accent']}"/>
  <text x="208" y="88" font-family='ui-monospace, SFMono-Regular, Menlo, Consolas, monospace' font-size="42" font-weight="700" fill="{palette['text']}">mayflybox</text>
  <rect x="466" y="54" width="84" height="28" rx="14" fill="{palette['accent_soft']}" stroke="{palette['accent']}" stroke-width="1.2"/>
  <text x="508" y="73" text-anchor="middle" font-family='ui-monospace, SFMono-Regular, Menlo, Consolas, monospace' font-size="14" font-weight="700" fill="{palette['accent_text']}">v0.4.1</text>
  <text x="208" y="124" font-family='ui-sans-serif, -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif' font-size="18" fill="{palette['muted']}">Disposable Linux namespace sandboxes built for one agent task and incinerated on exit</text>
  <rect x="208" y="148" width="166" height="32" rx="8" fill="{palette['emerald_soft']}" stroke="{palette['emerald']}" stroke-width="1"/>
  <text x="291" y="169" text-anchor="middle" font-family='ui-monospace, SFMono-Regular, Menlo, Consolas, monospace' font-size="12" font-weight="600" fill="{palette['emerald']}">pivot_root + cap drop</text>
  <rect x="386" y="148" width="174" height="32" rx="8" fill="{palette['sky_soft']}" stroke="{palette['sky']}" stroke-width="1"/>
  <text x="473" y="169" text-anchor="middle" font-family='ui-monospace, SFMono-Regular, Menlo, Consolas, monospace' font-size="12" font-weight="600" fill="{palette['sky']}">tmpfs /work + /tmp</text>
  <rect x="572" y="148" width="184" height="32" rx="8" fill="{palette['accent_soft']}" stroke="{palette['accent']}" stroke-width="1"/>
  <text x="664" y="169" text-anchor="middle" font-family='ui-monospace, SFMono-Regular, Menlo, Consolas, monospace' font-size="12" font-weight="600" fill="{palette['accent_text']}">doctor / explain / MCP</text>
</svg>
"""


def render_how_it_works_svg(palette: dict[str, str]) -> str:
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 280" role="img" aria-label="mayflybox single-run lifecycle">
  <rect width="960" height="280" rx="16" fill="{palette['bg']}" stroke="{palette['border']}" stroke-width="1.5"/>
  <text x="32" y="40" font-family='ui-sans-serif, -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif' font-size="18" font-weight="700" fill="{palette['text']}">One-Shot Sandbox Lifecycle (Zero Prepared Host Leakage on Refusal)</text>
  <rect x="32" y="66" width="210" height="176" rx="12" fill="{palette['panel']}" stroke="{palette['sky']}" stroke-width="1.5"/>
  <text x="50" y="96" font-family='ui-monospace, SFMono-Regular, Menlo, monospace' font-size="14" font-weight="700" fill="{palette['sky']}">1. Pre-Prepare Gate</text>
  <text x="50" y="124" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Validate backend + bounds</text>
  <text x="50" y="146" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Check --ro-bind via lstat</text>
  <text x="50" y="168" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Refuse symlinks at exit 125</text>
  <text x="50" y="210" font-family='ui-monospace, monospace' font-size="12" fill="{palette['emerald']}">Zero directories created</text>

  <line x1="242" y1="154" x2="266" y2="154" stroke="{palette['accent']}" stroke-width="2.5"/>
  <polygon points="266,148 278,154 266,160" fill="{palette['accent']}"/>

  <rect x="278" y="66" width="210" height="176" rx="12" fill="{palette['panel']}" stroke="{palette['accent']}" stroke-width="1.5"/>
  <text x="296" y="96" font-family='ui-monospace, SFMono-Regular, Menlo, monospace' font-size="14" font-weight="700" fill="{palette['accent']}">2. Unshare &amp; Pivot</text>
  <text x="296" y="124" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">user mnt pid uts ipc net</text>
  <text x="296" y="146" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Read-only system mounts</text>
  <text x="296" y="168" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Private tmpfs /work + /tmp</text>
  <text x="296" y="210" font-family='ui-monospace, monospace' font-size="12" fill="{palette['accent_text']}">pivot_root + empty caps</text>

  <line x1="488" y1="154" x2="512" y2="154" stroke="{palette['accent']}" stroke-width="2.5"/>
  <polygon points="512,148 524,154 512,160" fill="{palette['accent']}"/>

  <rect x="524" y="66" width="200" height="176" rx="12" fill="{palette['panel']}" stroke="{palette['amber']}" stroke-width="1.5"/>
  <text x="542" y="96" font-family='ui-monospace, SFMono-Regular, Menlo, monospace' font-size="14" font-weight="700" fill="{palette['amber']}">3. Bounded Task</text>
  <text x="542" y="124" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">--timeout monotonic clock</text>
  <text x="542" y="146" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">RLIMIT_CPU soft/hard pair</text>
  <text x="542" y="168" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">RLIMIT_AS + scrub env</text>
  <text x="542" y="210" font-family='ui-monospace, monospace' font-size="12" fill="{palette['amber']}">Exit code or 128+sig</text>

  <line x1="724" y1="154" x2="748" y2="154" stroke="{palette['accent']}" stroke-width="2.5"/>
  <polygon points="748,148 760,154 748,160" fill="{palette['accent']}"/>

  <rect x="760" y="66" width="168" height="176" rx="12" fill="{palette['panel']}" stroke="{palette['emerald']}" stroke-width="1.5"/>
  <text x="776" y="96" font-family='ui-monospace, SFMono-Regular, Menlo, monospace' font-size="14" font-weight="700" fill="{palette['emerald']}">4. Incinerate</text>
  <text x="776" y="124" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Remove run dir</text>
  <text x="776" y="146" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Janitor pipe backup</text>
  <text x="776" y="168" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Emit RunReport JSON</text>
  <text x="776" y="210" font-family='ui-monospace, monospace' font-size="12" fill="{palette['emerald']}">sandbox_removed true</text>
</svg>
"""


def render_three_layer_teardown_svg(palette: dict[str, str]) -> str:
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 250" role="img" aria-label="mayflybox three-layer teardown">
  <rect width="960" height="250" rx="16" fill="{palette['bg']}" stroke="{palette['border']}" stroke-width="1.5"/>
  <text x="32" y="40" font-family='ui-sans-serif, sans-serif' font-size="18" font-weight="700" fill="{palette['text']}">Three-Layer Teardown &amp; Provenance Safety</text>
  <rect x="32" y="64" width="280" height="156" rx="12" fill="{palette['panel']}" stroke="{palette['emerald']}" stroke-width="1.5"/>
  <text x="50" y="94" font-family='ui-monospace, monospace' font-size="15" font-weight="700" fill="{palette['emerald']}">Layer 1 Supervisor</text>
  <text x="50" y="124" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Detects child exit or SIGTERM/SIGINT</text>
  <text x="50" y="146" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Kills process group and unlinks run dir</text>
  <text x="50" y="176" font-family='ui-monospace, monospace' font-size="12" fill="{palette['emerald']}">Writes per-run clean token O_NOFOLLOW</text>

  <rect x="340" y="64" width="280" height="156" rx="12" fill="{palette['panel']}" stroke="{palette['accent']}" stroke-width="1.5"/>
  <text x="358" y="94" font-family='ui-monospace, monospace' font-size="15" font-weight="700" fill="{palette['accent']}">Layer 2 Janitor</text>
  <text x="358" y="124" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Detached process reading stdin token</text>
  <text x="358" y="146" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Fires if supervisor dies from SIGKILL</text>
  <text x="358" y="176" font-family='ui-monospace, monospace' font-size="12" fill="{palette['accent_text']}">Ignores FIFOs, symlinks, forged markers</text>

  <rect x="648" y="64" width="280" height="156" rx="12" fill="{palette['panel']}" stroke="{palette['sky']}" stroke-width="1.5"/>
  <text x="666" y="94" font-family='ui-monospace, monospace' font-size="15" font-weight="700" fill="{palette['sky']}">Layer 3 Orphan Sweep</text>
  <text x="666" y="124" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Runs under --root after 5s grace window</text>
  <text x="666" y="146" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Checks .mayfly-provenance == run_id</text>
  <text x="666" y="176" font-family='ui-monospace, monospace' font-size="12" fill="{palette['sky']}">Reads one /proc snapshot, skips live PIDs</text>
</svg>
"""


def render_safety_stack_svg(palette: dict[str, str]) -> str:
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 240" role="img" aria-label="mayflybox standalone and composed safety stack">
  <rect width="960" height="240" rx="16" fill="{palette['bg']}" stroke="{palette['border']}" stroke-width="1.5"/>
  <text x="32" y="38" font-family='ui-sans-serif, sans-serif' font-size="18" font-weight="700" fill="{palette['text']}">Runtime Guard Composition (Zero Cross-Repo Dependencies)</text>
  <rect x="32" y="62" width="206" height="144" rx="12" fill="{palette['panel']}" stroke="{palette['border']}" stroke-width="1.5"/>
  <text x="50" y="92" font-family='ui-monospace, monospace' font-size="15" font-weight="700" fill="{palette['sky']}">ironpost</text>
  <text x="50" y="120" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Admits proposed tool call</text>
  <text x="50" y="142" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">against caller policy</text>

  <rect x="262" y="62" width="206" height="144" rx="12" fill="{palette['panel']}" stroke="{palette['border']}" stroke-width="1.5"/>
  <text x="280" y="92" font-family='ui-monospace, monospace' font-size="15" font-weight="700" fill="{palette['amber']}">nightlatch</text>
  <text x="280" y="120" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Redeems one short-lived</text>
  <text x="280" y="142" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">credential into --allow-env</text>

  <rect x="492" y="62" width="214" height="144" rx="12" fill="{palette['panel2']}" stroke="{palette['accent']}" stroke-width="2"/>
  <text x="510" y="92" font-family='ui-monospace, monospace' font-size="15" font-weight="700" fill="{palette['accent']}">mayflybox</text>
  <text x="510" y="120" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['text']}">Runs one command isolated</text>
  <text x="510" y="142" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['text']}">and incinerates sandbox</text>
  <text x="510" y="176" font-family='ui-monospace, monospace' font-size="12" fill="{palette['emerald']}">THIS REPOSITORY</text>

  <rect x="730" y="62" width="198" height="144" rx="12" fill="{palette['panel']}" stroke="{palette['border']}" stroke-width="1.5"/>
  <text x="748" y="92" font-family='ui-monospace, monospace' font-size="15" font-weight="700" fill="{palette['emerald']}">arvin</text>
  <text x="748" y="120" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">Tracks progress proofs</text>
  <text x="748" y="142" font-family='ui-sans-serif, sans-serif' font-size="13" fill="{palette['muted']}">and spend cutoff ladder</text>
</svg>
"""


def render_icon_svg() -> str:
    return """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#090b10"/>
      <stop offset="100%" stop-color="#171e30"/>
    </linearGradient>
    <linearGradient id="hex" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#a78bfa"/>
      <stop offset="100%" stop-color="#38bdf8"/>
    </linearGradient>
  </defs>
  <rect width="512" height="512" rx="112" fill="url(#bg)"/>
  <polygon points="256,84 406,170 406,342 256,428 106,342 106,170" fill="#1e1b4b" stroke="url(#hex)" stroke-width="18"/>
  <polygon points="256,154 344,205 344,307 256,358 168,307 168,205" fill="none" stroke="#34d399" stroke-width="14"/>
  <circle cx="256" cy="256" r="28" fill="#ddd6fe"/>
</svg>
"""


def expected_svg_map() -> dict[pathlib.Path, str]:
    files = {
        DOCS_MEDIA / "mayflybox-lockup-dark.svg": render_lockup_svg(THEME_DARK),
        DOCS_MEDIA / "mayflybox-lockup-light.svg": render_lockup_svg(THEME_LIGHT),
        DOCS_MEDIA / "how-it-works-dark.svg": render_how_it_works_svg(THEME_DARK),
        DOCS_MEDIA / "how-it-works-light.svg": render_how_it_works_svg(THEME_LIGHT),
        DOCS_MEDIA / "three-layer-teardown-dark.svg": render_three_layer_teardown_svg(THEME_DARK),
        DOCS_MEDIA / "three-layer-teardown-light.svg": render_three_layer_teardown_svg(THEME_LIGHT),
        DOCS_MEDIA / "safety-stack-dark.svg": render_safety_stack_svg(THEME_DARK),
        DOCS_MEDIA / "safety-stack-light.svg": render_safety_stack_svg(THEME_LIGHT),
    }
    for name in ("hero.svg", "hero-dark.svg", "hero-light.svg", "social-card.svg"):
        p = DOCS_ASSETS / name
        text = p.read_text(encoding="utf-8")
        files[p] = text.replace(">v0.3.0</text>", ">v0.4.1</text>")
    return files


def verify_png_dimensions(path: pathlib.Path, expected_w: int, expected_h: int) -> None:
    data = path.read_bytes()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", f"{path} invalid PNG signature"
    w, h = struct.unpack(">II", data[16:24])
    assert (w, h) == (expected_w, expected_h), f"{path} size {(w, h)} != {(expected_w, expected_h)}"


def verify_gif_header(path: pathlib.Path) -> None:
    data = path.read_bytes()
    assert data[:6] in (b"GIF87a", b"GIF89a"), f"{path} invalid GIF header"
    assert len(data) > 4096, f"{path} unexpectedly small ({len(data)} bytes)"


def chrome_binary() -> str:
    for candidate in (
        shutil.which("google-chrome"),
        shutil.which("chromium"),
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    ):
        if candidate and pathlib.Path(candidate).exists():
            return candidate
    raise RuntimeError("Google Chrome binary not found for PNG rendering")


def rasterize_svg_with_chrome(svg_text: str, out_png: pathlib.Path, width: int, height: int) -> None:
    chrome = chrome_binary()
    with tempfile.TemporaryDirectory() as tmp:
        tmp_dir = pathlib.Path(tmp)
        html = tmp_dir / "render.html"
        profile = tmp_dir / "chrome-profile"
        html.write_text(
            f"<!doctype html><html><body style='margin:0;padding:0;background:transparent;'>"
            f"<div style='width:{width}px;height:{height}px;'>{svg_text}</div></body></html>",
            encoding="utf-8",
        )
        subprocess.run(
            [
                chrome,
                "--headless=new",
                "--disable-gpu",
                "--no-sandbox",
                f"--user-data-dir={profile}",
                f"--window-size={width},{height}",
                "--default-background-color=00000000",
                f"--screenshot={out_png}",
                html.as_uri(),
            ],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )


def capture_terminal_demo() -> None:
    from PIL import Image, ImageDraw, ImageFont

    subprocess.run(["cargo", "build", "--quiet", "--bin", "mayflybox"], cwd=ROOT, check=True)
    bin_path = ROOT / "target" / "debug" / "mayflybox"

    steps = [
        (
            "$ mayflybox --version",
            subprocess.check_output([str(bin_path), "--version"], text=True).strip().splitlines(),
        ),
        (
            "$ mayflybox doctor --format json",
            subprocess.check_output([str(bin_path), "doctor", "--format", "json"], text=True)
            .strip()
            .splitlines()[:10],
        ),
        (
            "$ mayflybox explain --allow-env SCOPED_KEY --timeout 5 -- /bin/echo hi",
            subprocess.check_output(
                [
                    str(bin_path),
                    "explain",
                    "--allow-env",
                    "SCOPED_KEY",
                    "--timeout",
                    "5",
                    "--",
                    "/bin/echo",
                    "hi",
                ],
                text=True,
            )
            .strip()
            .splitlines()[:11],
        ),
        (
            "$ mayflybox mcp-config --client claude",
            subprocess.check_output(
                [str(bin_path), "mcp-config", "--client", "claude"],
                text=True,
            )
            .strip()
            .splitlines(),
        ),
    ]

    font = None
    for font_path in (
        "/System/Library/Fonts/SFNSMono.ttf",
        "/System/Library/Fonts/Menlo.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    ):
        if os.path.exists(font_path):
            font = ImageFont.truetype(font_path, 16)
            break
    if font is None:
        font = ImageFont.load_default()

    width, height = 900, 440
    frames: list[Image.Image] = []
    durations: list[int] = []
    history: list[tuple[str, str]] = []

    def draw_frame(lines: list[tuple[str, str]]) -> Image.Image:
        img = Image.new("RGB", (width, height), (11, 14, 22))
        draw = ImageDraw.Draw(img)
        draw.rounded_rectangle([(12, 12), (width - 12, height - 12)], radius=14, outline=(46, 56, 82), width=2)
        draw.rectangle([(14, 14), (width - 14, 48)], fill=(22, 27, 42))
        for cx, col in ((34, (244, 63, 94)), (54, (251, 191, 36)), (74, (52, 211, 153))):
            draw.ellipse([(cx - 6, 25), (cx + 6, 37)], fill=col)
        draw.text((100, 22), "mayflybox v0.4.1  |  cross-platform CLI + MCP preflight", fill=(148, 163, 184), font=font)
        y = 66
        for text, color_kind in lines[-17:]:
            color = (
                (167, 139, 250)
                if color_kind == "cmd"
                else (52, 211, 153)
                if "allow_run" in text or "true" in text
                else (226, 232, 240)
            )
            draw.text((28, y), text[:92], fill=color, font=font)
            y += 21
        return img

    for cmd, out_lines in steps:
        history.append((cmd, "cmd"))
        frames.append(draw_frame(history))
        durations.append(750)
        for line in out_lines:
            history.append((line, "out"))
        frames.append(draw_frame(history))
        durations.append(1600)

    frames[-1].save(DOCS_MEDIA / "demo-poster.png", format="PNG")
    frames[0].save(
        DOCS_MEDIA / "demo.gif",
        save_all=True,
        append_images=frames[1:],
        duration=durations,
        loop=0,
    )


def run_generate() -> None:
    DOCS_MEDIA.mkdir(parents=True, exist_ok=True)
    for path, content in expected_svg_map().items():
        ET.fromstring(content)
        path.write_text(content, encoding="utf-8")

    rasterize_svg_with_chrome(render_icon_svg(), DOCS_MEDIA / "icon.png", 512, 512)
    rasterize_svg_with_chrome(
        (DOCS_ASSETS / "social-card.svg").read_text(encoding="utf-8"),
        DOCS_MEDIA / "social-card-dark.png",
        1280,
        640,
    )
    shutil.copyfile(DOCS_MEDIA / "social-card-dark.png", DOCS_ASSETS / "social-card.png")
    capture_terminal_demo()
    print("Generated all mayflybox SVG, PNG, and demo GIF assets cleanly.")


def run_check() -> None:
    for path, expected in expected_svg_map().items():
        assert path.is_file(), f"missing asset {path}"
        actual = path.read_text(encoding="utf-8")
        assert "\u2014" not in actual and "\u2013" not in actual, f"dash in {path}"
        ET.fromstring(actual)
        assert actual == expected, f"stale asset {path} (run python3 scripts/media/render_assets.py)"
    verify_png_dimensions(DOCS_MEDIA / "icon.png", 512, 512)
    verify_png_dimensions(DOCS_MEDIA / "social-card-dark.png", 1280, 640)
    verify_png_dimensions(DOCS_ASSETS / "social-card.png", 1280, 640)
    verify_png_dimensions(DOCS_MEDIA / "demo-poster.png", 900, 440)
    verify_gif_header(DOCS_MEDIA / "demo.gif")
    print("mayflybox render_assets --check PASSED")


def main() -> int:
    parser = argparse.ArgumentParser(description="Render or verify mayflybox showcase assets.")
    parser.add_argument("--check", action="store_true", help="Verify generated assets are up to date.")
    args = parser.parse_args()
    if args.check:
        run_check()
    else:
        run_generate()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
