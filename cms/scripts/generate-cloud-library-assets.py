#!/usr/bin/env python3
"""Generates curated high-DPI .webp media assets for cms/cloud-library/assets/."""

from __future__ import annotations

import argparse
import base64
from pathlib import Path

from playwright.sync_api import sync_playwright

ASSET_JS = r"""
({ kind, width, height, title, accent }) => {
  const c = document.createElement('canvas');
  c.width = width;
  c.height = height;
  const ctx = c.getContext('2d');

  const rr = (x, y, w, h, r) => {
    ctx.beginPath();
    ctx.roundRect(x, y, w, h, r);
  };

  if (kind === 'saas') {
    const bg = ctx.createLinearGradient(0, 0, width, height);
    bg.addColorStop(0, '#eef2ff');
    bg.addColorStop(0.55, '#f8fafc');
    bg.addColorStop(1, '#e0e7ff');
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, width, height);

    ctx.fillStyle = 'rgba(79,70,229,0.12)';
    ctx.beginPath();
    ctx.arc(980, 140, 260, 0, Math.PI * 2);
    ctx.fill();

    // App shell frame
    ctx.save();
    ctx.shadowColor = 'rgba(15,23,42,0.14)';
    ctx.shadowBlur = 44;
    ctx.shadowOffsetY = 20;
    rr(64, 56, 1072, 638, 22);
    ctx.fillStyle = '#ffffff';
    ctx.fill();
    ctx.restore();

    rr(64, 56, 1072, 638, 22);
    ctx.strokeStyle = '#e2e8f0';
    ctx.lineWidth = 2;
    ctx.stroke();

    // Window header + sidebar
    ctx.fillStyle = '#0f172a';
    rr(64, 56, 220, 638, [22, 0, 0, 22]);
    ctx.fill();

    ['#ef4444', '#f59e0b', '#10b981'].forEach((col, i) => {
      ctx.fillStyle = col;
      ctx.beginPath();
      ctx.arc(102 + i * 22, 94, 6, 0, Math.PI * 2);
      ctx.fill();
    });

    ctx.fillStyle = '#e2e8f0';
    ctx.font = '700 18px system-ui, sans-serif';
    ctx.fillText('OpenDash Studio', 92, 148);
    ['Overview', 'Block Canvas', 'Cloud Library', 'Design Tokens', 'Deployments'].forEach((lbl, i) => {
      rr(86, 180 + i * 48, 176, 36, 10);
      ctx.fillStyle = i === 0 ? 'rgba(99,102,241,0.28)' : 'rgba(255,255,255,0.04)';
      ctx.fill();
      ctx.fillStyle = i === 0 ? '#ffffff' : '#94a3b8';
      ctx.font = '500 14px system-ui, sans-serif';
      ctx.fillText(lbl, 104, 203 + i * 48);
    });

    // KPI Row
    const kpis = [
      ['Monthly ARR', '$142.8K', '+31.4%', '#eef2ff', '#4338ca'],
      ['Median TTFB', '14 ms', '99.98% SLA', '#ecfdf5', '#047857'],
      ['Published Nodes', '18,420', 'Zero drift', '#fff7ed', '#c2410c'],
    ];
    kpis.forEach(([label, val, sub, pillBg, pillFg], idx) => {
      const x = 318 + idx * 264;
      rr(x, 90, 246, 126, 16);
      ctx.fillStyle = '#f8fafc';
      ctx.fill();
      ctx.strokeStyle = '#e2e8f0';
      ctx.lineWidth = 1.5;
      ctx.stroke();

      ctx.fillStyle = '#64748b';
      ctx.font = '600 13px system-ui, sans-serif';
      ctx.fillText(label, x + 20, 122);
      ctx.fillStyle = '#0f172a';
      ctx.font = '700 30px system-ui, sans-serif';
      ctx.fillText(val, x + 20, 164);

      rr(x + 20, 178, 96, 24, 99);
      ctx.fillStyle = pillBg;
      ctx.fill();
      ctx.fillStyle = pillFg;
      ctx.font = '600 12px system-ui, sans-serif';
      ctx.fillText(sub, x + 32, 194);
    });

    // Smooth Curve Card
    rr(318, 240, 774, 272, 18);
    ctx.fillStyle = '#ffffff';
    ctx.fill();
    ctx.strokeStyle = '#e2e8f0';
    ctx.stroke();
    ctx.fillStyle = '#0f172a';
    ctx.font = '700 17px system-ui, sans-serif';
    ctx.fillText('Global Edge Throughput & Conversion Velocity', 346, 278);

    const pts = [[354, 468], [456, 444], [558, 398], [660, 412], [762, 344], [864, 318], [966, 294], [1054, 276]];
    const areaGrad = ctx.createLinearGradient(0, 280, 0, 488);
    areaGrad.addColorStop(0, 'rgba(79,70,229,0.28)');
    areaGrad.addColorStop(1, 'rgba(79,70,229,0.0)');
    ctx.beginPath();
    ctx.moveTo(pts[0][0], 488);
    pts.forEach(([px, py]) => ctx.lineTo(px, py));
    ctx.lineTo(pts[pts.length - 1][0], 488);
    ctx.closePath();
    ctx.fillStyle = areaGrad;
    ctx.fill();

    ctx.beginPath();
    pts.forEach(([px, py], i) => (i === 0 ? ctx.moveTo(px, py) : ctx.lineTo(px, py)));
    ctx.strokeStyle = '#4f46e5';
    ctx.lineWidth = 4;
    ctx.stroke();
    pts.forEach(([px, py]) => {
      ctx.beginPath();
      ctx.arc(px, py, 6, 0, Math.PI * 2);
      ctx.fillStyle = '#ffffff';
      ctx.fill();
      ctx.strokeStyle = '#4f46e5';
      ctx.lineWidth = 3;
      ctx.stroke();
    });

    // Bottom status bar
    rr(318, 534, 774, 126, 16);
    ctx.fillStyle = '#f8fafc';
    ctx.fill();
    ctx.strokeStyle = '#e2e8f0';
    ctx.stroke();
    ['Release v2.4 • Edge Synced', 'Token Theme • Verified 0 Overflow', 'Asset Cache • WebP Deduplicated'].forEach((item, i) => {
      rr(338 + i * 246, 558, 232, 78, 12);
      ctx.fillStyle = '#ffffff';
      ctx.fill();
      ctx.strokeStyle = '#e2e8f0';
      ctx.stroke();
      ctx.fillStyle = '#0f172a';
      ctx.font = '600 14px system-ui, sans-serif';
      ctx.fillText(item.split('•')[0].trim(), 354 + i * 246, 592);
      ctx.fillStyle = '#10b981';
      ctx.font = '600 12px system-ui, sans-serif';
      ctx.fillText('● ' + item.split('•')[1].trim(), 354 + i * 246, 618);
    });
  } else if (kind === 'bento') {
    const bg = ctx.createLinearGradient(0, 0, width, height);
    bg.addColorStop(0, '#090d16');
    bg.addColorStop(1, '#131c31');
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, width, height);

    const glow = ctx.createRadialGradient(640, 220, 20, 640, 220, 420);
    glow.addColorStop(0, 'rgba(56,189,248,0.28)');
    glow.addColorStop(0.55, 'rgba(99,102,241,0.16)');
    glow.addColorStop(1, 'rgba(9,13,22,0)');
    ctx.fillStyle = glow;
    ctx.fillRect(0, 0, width, height);

    // Subtle dot grid
    ctx.fillStyle = 'rgba(148,163,184,0.18)';
    for (let x = 48; x < width - 40; x += 36) {
      for (let y = 48; y < height - 40; y += 36) {
        ctx.fillRect(x, y, 2, 2);
      }
    }

    // Main telemetry glass card
    rr(56, 54, 848, 388, 22);
    ctx.fillStyle = 'rgba(15,23,42,0.78)';
    ctx.fill();
    ctx.strokeStyle = 'rgba(148,163,184,0.24)';
    ctx.lineWidth = 2;
    ctx.stroke();

    ctx.fillStyle = '#38bdf8';
    ctx.font = '700 13px ui-monospace, monospace';
    ctx.fillText('MULTI-REGION EDGE ROUTING • ACTIVE', 92, 102);
    ctx.fillStyle = '#f8fafc';
    ctx.font = '700 34px system-ui, sans-serif';
    ctx.fillText('14.2 ms Global p99', 92, 148);

    // Nodes & links
    const nodes = [
      [180, 290, 'IAD 9ms'],
      [380, 232, 'LHR 12ms'],
      [560, 260, 'FRA 14ms'],
      [750, 326, 'SGP 11ms'],
      [818, 222, 'NRT 16ms'],
    ];
    ctx.strokeStyle = 'rgba(56,189,248,0.5)';
    ctx.lineWidth = 2.5;
    ctx.beginPath();
    nodes.forEach(([nx, ny], i) => (i === 0 ? ctx.moveTo(nx, ny) : ctx.lineTo(nx, ny)));
    ctx.stroke();

    nodes.forEach(([nx, ny, lbl]) => {
      ctx.beginPath();
      ctx.arc(nx, ny, 14, 0, Math.PI * 2);
      ctx.fillStyle = 'rgba(56,189,248,0.22)';
      ctx.fill();
      ctx.beginPath();
      ctx.arc(nx, ny, 6, 0, Math.PI * 2);
      ctx.fillStyle = '#38bdf8';
      ctx.fill();
      rr(nx - 36, ny + 22, 78, 24, 6);
      ctx.fillStyle = 'rgba(30,41,59,0.92)';
      ctx.fill();
      ctx.fillStyle = '#e2e8f0';
      ctx.font = '600 12px ui-monospace, monospace';
      ctx.fillText(lbl, nx - 27, ny + 38);
    });

    // Bottom bars
    rr(56, 470, 410, 194, 20);
    ctx.fillStyle = 'rgba(15,23,42,0.82)';
    ctx.fill();
    ctx.strokeStyle = 'rgba(148,163,184,0.2)';
    ctx.stroke();
    ctx.fillStyle = '#e2e8f0';
    ctx.font = '600 16px system-ui, sans-serif';
    ctx.fillText('Request Cache Hit Ratio', 84, 512);
    for (let i = 0; i < 10; i++) {
      const bh = 38 + ((i * 29) % 72);
      rr(86 + i * 34, 632 - bh, 22, bh, 5);
      ctx.fillStyle = i >= 7 ? '#38bdf8' : 'rgba(99,102,241,0.55)';
      ctx.fill();
    }

    rr(494, 470, 410, 194, 20);
    ctx.fillStyle = 'rgba(15,23,42,0.82)';
    ctx.fill();
    ctx.strokeStyle = 'rgba(148,163,184,0.2)';
    ctx.stroke();
    ctx.fillStyle = '#e2e8f0';
    ctx.font = '600 16px system-ui, sans-serif';
    ctx.fillText('Zero Cold-Start Execution', 522, 512);
    ctx.fillStyle = '#34d399';
    ctx.font = '700 44px system-ui, sans-serif';
    ctx.fillText('0.38 ms', 522, 578);
    ctx.fillStyle = '#94a3b8';
    ctx.font = '500 14px system-ui, sans-serif';
    ctx.fillText('Wasmi & single-binary SSR isolation', 522, 622);
  } else if (kind === 'devtools') {
    ctx.fillStyle = '#0b1020';
    ctx.fillRect(0, 0, width, height);
    const glow = ctx.createRadialGradient(260, 180, 30, 320, 220, 560);
    glow.addColorStop(0, 'rgba(16,185,129,0.18)');
    glow.addColorStop(1, 'rgba(11,16,32,0)');
    ctx.fillStyle = glow;
    ctx.fillRect(0, 0, width, height);

    rr(72, 64, 1056, 622, 22);
    ctx.fillStyle = '#111827';
    ctx.fill();
    ctx.strokeStyle = '#1f2937';
    ctx.lineWidth = 2;
    ctx.stroke();

    // Terminal left + Pipeline right
    rr(108, 106, 512, 538, 16);
    ctx.fillStyle = '#030712';
    ctx.fill();
    ctx.strokeStyle = '#1f2937';
    ctx.stroke();

    const lines = [
      ['#10b981', '$ opendash build --verify --strict'],
      ['#94a3b8', '▸ Checking 59 core block schemas... OK (1.2ms)'],
      ['#94a3b8', '▸ Validating C-SEC sandboxes & CSP... PASS'],
      ['#38bdf8', '▸ Bundling WASM workers (Wasmi 2.0)... 384 KiB'],
      ['#94a3b8', '▸ Rewriting $media assets -> SHA256'],
      ['#e2e8f0', '✓ Binary digest: sha256:9f84c2a1...e71b'],
      ['#10b981', '✓ Ready on single-file runtime (<16 MiB RAM)'],
    ];
    ctx.font = '600 16px ui-monospace, monospace';
    lines.forEach(([col, txt], i) => {
      ctx.fillStyle = col;
      ctx.fillText(txt, 136, 164 + i * 54);
    });

    const stages = [
      ['01  Schema Contract', 'Strict typed FieldSpec validation', '#38bdf8'],
      ['02  WASM Isolation', 'Memory-capped plugin capability gates', '#a78bfa'],
      ['03  Atomic SQLite', 'Single-transaction WAL state mutations', '#34d399'],
      ['04  Static Edge Cache', 'Zero-proxy ETag & immutable variants', '#fbbf24'],
    ];
    stages.forEach(([st, desc, bar], i) => {
      const y = 108 + i * 138;
      rr(654, y, 434, 114, 16);
      ctx.fillStyle = '#182235';
      ctx.fill();
      ctx.strokeStyle = '#26344d';
      ctx.stroke();
      rr(676, y + 24, 6, 66, 3);
      ctx.fillStyle = bar;
      ctx.fill();
      ctx.fillStyle = '#f8fafc';
      ctx.font = '700 18px system-ui, sans-serif';
      ctx.fillText(st, 700, y + 50);
      ctx.fillStyle = '#94a3b8';
      ctx.font = '500 14px system-ui, sans-serif';
      ctx.fillText(desc, 700, y + 80);
    });
  } else if (kind === 'editorial') {
    const bg = ctx.createLinearGradient(0, 0, width, height);
    bg.addColorStop(0, '#f5f0e8');
    bg.addColorStop(1, '#e6dccf');
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, width, height);

    // Architectural sunlit planes
    ctx.fillStyle = '#dfd3c3';
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.lineTo(660, 0);
    ctx.lineTo(420, height);
    ctx.lineTo(0, height);
    ctx.closePath();
    ctx.fill();

    // Dark bronze arch monolith
    ctx.fillStyle = '#1c1917';
    ctx.beginPath();
    ctx.roundRect(220, 120, 440, 560, [220, 220, 0, 0]);
    ctx.fill();

    // Inner warm illuminated portal
    const portal = ctx.createLinearGradient(280, 180, 620, 660);
    portal.addColorStop(0, '#fbbf24');
    portal.addColorStop(0.55, '#d97706');
    portal.addColorStop(1, '#78350f');
    ctx.beginPath();
    ctx.roundRect(290, 200, 300, 480, [150, 150, 0, 0]);
    ctx.fillStyle = portal;
    ctx.fill();

    // Sunlit shadow cut
    ctx.fillStyle = 'rgba(28,25,23,0.16)';
    ctx.beginPath();
    ctx.moveTo(660, 120);
    ctx.lineTo(1060, 460);
    ctx.lineTo(1060, 800);
    ctx.lineTo(660, 680);
    ctx.closePath();
    ctx.fill();

    // Editorial grid lines & typography stamp
    ctx.strokeStyle = 'rgba(28,25,23,0.18)';
    ctx.lineWidth = 1.5;
    ctx.strokeRect(72, 64, width - 144, height - 128);
    ctx.fillStyle = '#292524';
    ctx.font = '700 16px ui-monospace, monospace';
    ctx.fillText('MONOGRAPH 04 — SPATIAL DESIGN SYSTEMS', 740, 150);
    ctx.fillStyle = '#57534e';
    ctx.font = '500 22px Georgia, serif';
    ctx.fillText('Proportion, surface tension,', 740, 210);
    ctx.fillText('and luminous contrast.', 740, 244);
  } else if (kind === 'commerce') {
    const bg = ctx.createLinearGradient(0, 0, width, height);
    bg.addColorStop(0, '#eceae4');
    bg.addColorStop(1, '#d6d3cb');
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, width, height);

    // Stone plinth
    ctx.fillStyle = '#c5c0b5';
    rr(140, 560, 720, 140, 14);
    ctx.fill();
    ctx.fillStyle = 'rgba(0,0,0,0.12)';
    ctx.beginPath();
    ctx.ellipse(500, 566, 220, 28, 0, 0, Math.PI * 2);
    ctx.fill();

    // Anodized flagship chassis
    const bodyGrad = ctx.createLinearGradient(290, 150, 710, 560);
    bodyGrad.addColorStop(0, '#27272a');
    bodyGrad.addColorStop(0.5, '#18181b');
    bodyGrad.addColorStop(1, '#3f3f46');
    rr(290, 150, 420, 412, 34);
    ctx.fillStyle = bodyGrad;
    ctx.fill();

    // Machined acoustic grille + copper crown dial
    ctx.fillStyle = '#d97706';
    ctx.beginPath();
    ctx.arc(500, 330, 108, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = '#09090b';
    ctx.beginPath();
    ctx.arc(500, 330, 88, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = 'rgba(255,255,255,0.22)';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.arc(500, 330, 54, 0, Math.PI * 2);
    ctx.stroke();

    ctx.fillStyle = '#27272a';
    ctx.font = '700 14px ui-monospace, monospace';
    ctx.fillText('SERIES 01  •  CNC ANODIZED ALUMINUM', 318, 108);
  } else if (kind === 'hospitality') {
    const bg = ctx.createLinearGradient(0, 0, width, height);
    bg.addColorStop(0, '#432818');
    bg.addColorStop(0.6, '#6f1d1b');
    bg.addColorStop(1, '#2a1810');
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, width, height);

    // Warm candlelight glow
    const candle = ctx.createRadialGradient(580, 390, 30, 580, 390, 460);
    candle.addColorStop(0, 'rgba(251,191,36,0.34)');
    candle.addColorStop(1, 'rgba(42,24,16,0)');
    ctx.fillStyle = candle;
    ctx.fillRect(0, 0, width, height);

    // Linen placemat + stoneware plates
    rr(180, 140, 840, 520, 26);
    ctx.fillStyle = '#efe5d8';
    ctx.fill();

    // Shadow & main ceramic plate
    ctx.fillStyle = 'rgba(67,40,24,0.16)';
    ctx.beginPath();
    ctx.arc(520, 415, 198, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = '#faf7f2';
    ctx.beginPath();
    ctx.arc(508, 400, 192, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = '#d6c7b4';
    ctx.lineWidth = 4;
    ctx.stroke();

    // Amber glaze + botanical plating accents
    ctx.fillStyle = '#d97706';
    ctx.beginPath();
    ctx.ellipse(508, 400, 96, 64, -0.35, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = '#3f6212';
    ctx.beginPath();
    ctx.ellipse(478, 382, 34, 18, 0.5, 0, Math.PI * 2);
    ctx.fill();
    ctx.beginPath();
    ctx.ellipse(534, 418, 28, 16, -0.6, 0, Math.PI * 2);
    ctx.fill();

    // Ceramic side vessel
    ctx.fillStyle = '#b45309';
    ctx.beginPath();
    ctx.arc(845, 290, 74, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = '#78350f';
    ctx.beginPath();
    ctx.arc(845, 290, 52, 0, Math.PI * 2);
    ctx.fill();
  } else if (kind === 'avatar') {
    const bg = ctx.createLinearGradient(0, 0, width, height);
    bg.addColorStop(0, accent[0]);
    bg.addColorStop(1, accent[1]);
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, width, height);

    ctx.fillStyle = 'rgba(255,255,255,0.14)';
    ctx.beginPath();
    ctx.arc(width * 0.78, height * 0.22, 68, 0, Math.PI * 2);
    ctx.fill();

    // Subtle portrait silhouette
    ctx.fillStyle = 'rgba(255,255,255,0.92)';
    ctx.beginPath();
    ctx.arc(width / 2, height * 0.38, 40, 0, Math.PI * 2);
    ctx.fill();
    ctx.beginPath();
    ctx.arc(width / 2, height * 0.92, 74, Math.PI, 0);
    ctx.fill();

    ctx.fillStyle = accent[1];
    ctx.font = '800 22px system-ui, sans-serif';
    ctx.textAlign = 'center';
    ctx.fillText(title, width / 2, height * 0.415);
  } else if (kind === 'partner') {
    ctx.clearRect(0, 0, width, height);
    ctx.fillStyle = '#0f172a';
    // Geometric emblem at left
    rr(24, 24, 48, 48, 12);
    ctx.fillStyle = accent;
    ctx.fill();
    ctx.fillStyle = '#ffffff';
    ctx.beginPath();
    ctx.arc(48, 48, 12, 0, Math.PI * 2);
    ctx.fill();
    // Clean wordmark
    ctx.fillStyle = '#0f172a';
    ctx.font = '700 28px system-ui, sans-serif';
    ctx.textBaseline = 'middle';
    ctx.fillText(title, 90, 49);
  }

  return c.toDataURL('image/webp', 0.86);
}
"""

ASSETS = [
    ("saas-analytics-overview.webp", {"kind": "saas", "width": 1200, "height": 750, "title": "SaaS", "accent": "#4f46e5"}),
    ("bento-edge-telemetry.webp", {"kind": "bento", "width": 960, "height": 720, "title": "Telemetry", "accent": "#38bdf8"}),
    ("devtools-pipeline-preview.webp", {"kind": "devtools", "width": 1200, "height": 750, "title": "DevTools", "accent": "#10b981"}),
    ("studio-architecture-editorial.webp", {"kind": "editorial", "width": 1200, "height": 800, "title": "Editorial", "accent": "#d97706"}),
    ("commerce-flagship-object.webp", {"kind": "commerce", "width": 1000, "height": 800, "title": "Commerce", "accent": "#d97706"}),
    ("hospitality-culinary-table.webp", {"kind": "hospitality", "width": 1200, "height": 800, "title": "Hospitality", "accent": "#b45309"}),
    ("avatar-elena.webp", {"kind": "avatar", "width": 256, "height": 256, "title": "ER", "accent": ["#4f46e5", "#1e1b4b"]}),
    ("avatar-minh.webp", {"kind": "avatar", "width": 256, "height": 256, "title": "MT", "accent": ["#0d9488", "#134e4a"]}),
    ("avatar-marcus.webp", {"kind": "avatar", "width": 256, "height": 256, "title": "MK", "accent": ["#d97706", "#78350f"]}),
    ("partner-mark-1.webp", {"kind": "partner", "width": 320, "height": 96, "title": "NORTHSTAR", "accent": "#4f46e5"}),
    ("partner-mark-2.webp", {"kind": "partner", "width": 320, "height": 96, "title": "LATTICE OPS", "accent": "#0f766e"}),
    ("partner-mark-3.webp", {"kind": "partner", "width": 320, "height": 96, "title": "VERIDIAN", "accent": "#0369a1"}),
    ("partner-mark-4.webp", {"kind": "partner", "width": 320, "height": 96, "title": "CHRONOGRID", "accent": "#7c3aed"}),
    ("partner-mark-5.webp", {"kind": "partner", "width": 320, "height": 96, "title": "HARBORLINE", "accent": "#b45309"}),
    ("partner-mark-6.webp", {"kind": "partner", "width": 320, "height": 96, "title": "KESTREL", "accent": "#be123c"}),
]


def generate_assets(out_dir: Path) -> None:
    out_dir.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as p:
        try:
            browser = p.chromium.launch(channel="chrome", headless=True)
        except Exception:
            browser = p.chromium.launch(headless=True)
        page = browser.new_page()
        page.set_content("<!doctype html><html><body></body></html>")
        total = 0
        for filename, spec in ASSETS:
            data_url = page.evaluate(ASSET_JS, spec)
            prefix = "data:image/webp;base64,"
            assert data_url.startswith(prefix), f"Unexpected data URL for {filename}"
            raw = base64.b64decode(data_url[len(prefix):])
            assert raw[:4] == b"RIFF" and raw[8:12] == b"WEBP", f"Invalid WebP header for {filename}"
            (out_dir / filename).write_bytes(raw)
            total += len(raw)
        browser.close()
    print(f"Generated {len(ASSETS)} curated WebP assets ({total / 1024:.1f} KiB) in {out_dir}")


def main() -> int:
    default_out = Path(__file__).resolve().parents[1] / "cloud-library" / "assets"
    parser = argparse.ArgumentParser()
    parser.add_argument("--out-dir", type=Path, default=default_out)
    args = parser.parse_args()
    generate_assets(args.out_dir)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
