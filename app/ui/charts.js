/* Broom desktop: live canvas charts, squarified treemap layout and small drawing helpers. */
'use strict';

function alpha(hex, a) {
  const h = String(hex == null ? '' : hex).trim();
  const m = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(h);
  if (!m) return h || `rgba(126,168,232,${a})`;
  let s = m[1];
  if (s.length === 3) s = s[0] + s[0] + s[1] + s[1] + s[2] + s[2];
  const r = parseInt(s.slice(0, 2), 16), g = parseInt(s.slice(2, 4), 16), b = parseInt(s.slice(4, 6), 16);
  return `rgba(${r},${g},${b},${a})`;
}
function fmtClock(ts) {
  const d = new Date(ts);
  const p = (n) => String(n).padStart(2, '0');
  return `${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
}
function roundRect(ctx, x, y, w, h, r) {
  const rr = Math.min(r, w / 2, h / 2);
  ctx.beginPath();
  ctx.moveTo(x + rr, y);
  ctx.lineTo(x + w - rr, y);
  ctx.quadraticCurveTo(x + w, y, x + w, y + rr);
  ctx.lineTo(x + w, y + h - rr);
  ctx.quadraticCurveTo(x + w, y + h, x + w - rr, y + h);
  ctx.lineTo(x + rr, y + h);
  ctx.quadraticCurveTo(x, y + h, x, y + h - rr);
  ctx.lineTo(x, y + rr);
  ctx.quadraticCurveTo(x, y, x + rr, y);
  ctx.closePath();
}

/* Task-Manager style live area chart drawn on a canvas.
   Source is a function returning a ring buffer of {t, v} samples (oldest first). */
class LiveChart {
  constructor(canvas, opts) {
    this.cv = canvas;
    this.ctx = canvas.getContext('2d');
    this.opts = Object.assign({ max: 100, unit: '%', colorVar: '--accent', window: 120 }, opts);
    this.src = this.opts.source || (() => []);
    this.anim = [];
    this.mouseX = null;
    this.w = 0; this.h = 0; this.dpr = 1;
    this.pv = -1;
    this.pal = null;
    this.raf = 0;
    this.running = false;
    this._readPalette();
    this._onMove = (e) => {
      const r = this.cv.getBoundingClientRect();
      this.mouseX = e.clientX - r.left;
    };
    this._onLeave = () => { this.mouseX = null; };
    this.cv.addEventListener('pointermove', this._onMove);
    this.cv.addEventListener('pointerleave', this._onLeave);
    this.cv.addEventListener('pointercancel', this._onLeave);
    this._host = this.cv.parentElement || this.cv;
    this._ro = new ResizeObserver(() => { this.resize(); this.draw(); });
    this._ro.observe(this._host);
    this.resize();
    this.draw();
    this.start();
  }
  _readPalette() {
    const cs = getComputedStyle(document.documentElement);
    const g = (n, f) => cs.getPropertyValue(n).trim() || f;
    this.pal = {
      color: g(this.opts.colorVar, '#7ea8e8'),
      dim: g('--dim', '#7e88aa'),
      border: g('--border', '#2c334c'),
      borderHi: g('--border-hi', '#3a4058'),
      surface: g('--surface', '#181c2b'),
      bright: g('--bright', '#e6ebfb'),
      mono: g('--mono', 'ui-monospace, monospace'),
    };
    this.pv = state.paletteVersion;
  }
  resize() {
    const host = this._host;
    const w = Math.max(40, Math.round(host.clientWidth));
    const h = Math.max(40, Math.round(host.clientHeight));
    const dpr = Math.min(3, window.devicePixelRatio || 1);
    if (this.w === w && this.h === h && this.dpr === dpr) return;
    this.w = w; this.h = h; this.dpr = dpr;
    this.cv.width = Math.round(w * dpr);
    this.cv.height = Math.round(h * dpr);
    this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  }
  start() {
    if (this.running) return;
    this.running = true;
    const loop = () => {
      if (!this.running) return;
      this.draw();
      this.raf = requestAnimationFrame(loop);
    };
    this.raf = requestAnimationFrame(loop);
  }
  destroy() {
    this.running = false;
    if (this.raf) cancelAnimationFrame(this.raf);
    this.raf = 0;
    try { this._ro.disconnect(); } catch (_) {}
    this.cv.removeEventListener('pointermove', this._onMove);
    this.cv.removeEventListener('pointerleave', this._onLeave);
    this.cv.removeEventListener('pointercancel', this._onLeave);
  }
  draw() {
    const w = this.w, h = this.h;
    if (!w || !h) return;
    if (this.pv !== state.paletteVersion || !this.pal) this._readPalette();
    const ctx = this.ctx, pal = this.pal;
    const series = this.src() || [];
    const len = series.length;
    const N = this.opts.window;
    const max = this.opts.max;
    const unit = this.opts.unit || '';

    // ease displayed values toward the real samples
    if (this.anim.length > len) this.anim.length = len;
    for (let i = 0; i < len; i++) {
      const v = series[i].v;
      if (this.anim[i] == null) this.anim[i] = v;
      else this.anim[i] += (v - this.anim[i]) * 0.14;
    }

    ctx.clearRect(0, 0, w, h);
    const padL = w < 300 ? 34 : 42, padR = 8, padT = 10, padB = 20;
    const pw = Math.max(10, w - padL - padR);
    const ph = Math.max(10, h - padT - padB);
    const yOf = (v) => padT + ph - (Math.max(0, Math.min(max, v)) / max) * ph;
    const xOf = (i) => padL + pw * (1 - (len - 1 - i) / (N - 1));

    // horizontal grid + Y labels
    ctx.lineWidth = 1;
    ctx.font = `10px ${pal.mono}`;
    ctx.textBaseline = 'middle';
    ctx.textAlign = 'right';
    for (const tk of [0, 25, 50, 75, 100]) {
      const y = Math.round(yOf(tk)) + 0.5;
      ctx.strokeStyle = tk === 0 ? pal.borderHi : alpha(pal.border, 0.9);
      ctx.setLineDash(tk === 0 ? [] : [3, 3]);
      ctx.beginPath(); ctx.moveTo(padL, y); ctx.lineTo(padL + pw, y); ctx.stroke();
      ctx.setLineDash([]);
      ctx.fillStyle = pal.dim;
      ctx.fillText(tk + unit, padL - 6, y);
    }

    // vertical time grid + X labels
    ctx.textAlign = 'center';
    ctx.textBaseline = 'top';
    for (const f of [0, 0.5, 1]) {
      const x = Math.round(padL + pw * f) + 0.5;
      ctx.strokeStyle = alpha(pal.border, 0.6);
      ctx.setLineDash([2, 4]);
      ctx.beginPath(); ctx.moveTo(x, padT); ctx.lineTo(x, padT + ph); ctx.stroke();
      ctx.setLineDash([]);
      if (!len) continue;
      const idx = len - 1 - Math.round((1 - f) * (N - 1));
      if (idx < 0 || idx >= len) continue;
      ctx.fillStyle = pal.dim;
      const tx = Math.max(padL + 16, Math.min(padL + pw - 16, x));
      ctx.fillText(f === 1 ? 'now' : fmtClock(series[idx].t), tx, padT + ph + 6);
    }

    if (len) {
      // gradient area fill
      const grad = ctx.createLinearGradient(0, padT, 0, padT + ph);
      grad.addColorStop(0, alpha(pal.color, 0.40));
      grad.addColorStop(0.6, alpha(pal.color, 0.12));
      grad.addColorStop(1, alpha(pal.color, 0));
      ctx.beginPath();
      ctx.moveTo(xOf(0), padT + ph);
      for (let i = 0; i < len; i++) ctx.lineTo(xOf(i), yOf(this.anim[i]));
      ctx.lineTo(xOf(len - 1), padT + ph);
      ctx.closePath();
      ctx.fillStyle = grad;
      ctx.fill();

      // crisp glowing line
      ctx.beginPath();
      for (let i = 0; i < len; i++) {
        const x = xOf(i), y = yOf(this.anim[i]);
        if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      ctx.strokeStyle = pal.color;
      ctx.lineWidth = 1.9;
      ctx.lineJoin = 'round';
      ctx.lineCap = 'round';
      ctx.shadowColor = alpha(pal.color, 0.55);
      ctx.shadowBlur = 10;
      ctx.stroke();
      ctx.shadowBlur = 0;

      // head marker
      const hx = xOf(len - 1), hy = yOf(this.anim[len - 1]);
      ctx.beginPath(); ctx.arc(hx, hy, 7, 0, Math.PI * 2);
      ctx.fillStyle = alpha(pal.color, 0.18); ctx.fill();
      ctx.beginPath(); ctx.arc(hx, hy, 3, 0, Math.PI * 2);
      ctx.fillStyle = pal.color; ctx.fill();
    }

    // hover crosshair + tooltip
    if (len && this.mouseX != null) {
      const frac = (this.mouseX - padL) / pw;
      if (frac >= -0.03 && frac <= 1.03) {
        const idx = Math.max(0, Math.min(len - 1, len - 1 - Math.round((1 - frac) * (N - 1))));
        const s = series[idx];
        const x = xOf(idx), y = yOf(this.anim[idx]);
        ctx.strokeStyle = pal.borderHi;
        ctx.lineWidth = 1;
        ctx.setLineDash([3, 3]);
        ctx.beginPath(); ctx.moveTo(x + 0.5, padT); ctx.lineTo(x + 0.5, padT + ph); ctx.stroke();
        ctx.setLineDash([]);
        ctx.beginPath(); ctx.arc(x, y, 4, 0, Math.PI * 2); ctx.fillStyle = pal.color; ctx.fill();
        ctx.beginPath(); ctx.arc(x, y, 8, 0, Math.PI * 2); ctx.strokeStyle = alpha(pal.color, 0.55); ctx.lineWidth = 1.5; ctx.stroke();
        const label = `${s.v.toFixed(1)}${unit}  ${fmtClock(s.t)}`;
        ctx.font = `600 11px ${pal.mono}`;
        const tw = ctx.measureText(label).width + 16, th = 24;
        let bx = x - tw / 2;
        bx = Math.max(4, Math.min(w - tw - 4, bx));
        const by = Math.max(2, y - th - 14);
        ctx.fillStyle = pal.surface;
        ctx.strokeStyle = pal.borderHi;
        ctx.lineWidth = 1;
        roundRect(ctx, bx + 0.5, by + 0.5, tw, th, 6);
        ctx.fill();
        ctx.stroke();
        ctx.fillStyle = pal.bright;
        ctx.textAlign = 'left';
        ctx.textBaseline = 'middle';
        ctx.fillText(label, bx + 8, by + th / 2 + 0.5);
      }
    }
  }
}

/* Squarified treemap (Bruls, Huizing, van Wijk). items: [{value, ...}] sorted by value desc. */
function squarify(items, x, y, w, h) {
  const res = [];
  const total = items.reduce((s, it) => s + it.value, 0);
  if (total <= 0 || w <= 0 || h <= 0) return res;
  const scale = (w * h) / total;
  const nodes = items.map((it) => ({ item: it, area: it.value * scale }));
  let rw = w, rh = h, ox = 0, oy = 0, i = 0;
  const worst = (row, side) => {
    const sum = row.reduce((s, n) => s + n.area, 0);
    if (sum <= 0 || row.length === 0) return Infinity;
    const mx = Math.max(...row.map((n) => n.area));
    const mn = Math.min(...row.map((n) => n.area));
    if (mn <= 0) return Infinity;
    return Math.max((side * side * mx) / (sum * sum), (sum * sum) / (side * side * mn));
  };
  while (i < nodes.length && rw > 0.5 && rh > 0.5) {
    const side = Math.min(rw, rh);
    let row = [];
    let best = Infinity;
    while (i < nodes.length) {
      const cand = row.concat([nodes[i]]);
      const wst = worst(cand, side);
      if (row.length === 0 || wst <= best) { row = cand; best = wst; i++; } else break;
    }
    const sum = row.reduce((s, n) => s + n.area, 0);
    if (rw <= rh) {
      const colW = sum / rh;
      let cy = oy;
      for (const n of row) {
        const nh = colW > 0 ? n.area / colW : 0;
        res.push({ item: n.item, x: x + ox, y: y + cy, w: colW, h: nh });
        cy += nh;
      }
      ox += colW; rw -= colW;
    } else {
      const rowH = sum / rw;
      let cx = ox;
      for (const n of row) {
        const nw = rowH > 0 ? n.area / rowH : 0;
        res.push({ item: n.item, x: x + cx, y: y + oy, w: nw, h: rowH });
        cx += nw;
      }
      oy += rowH; rh -= rowH;
    }
  }
  return res;
}

const TM_COLORS_CSS = [
  'var(--accent)', 'var(--accent2)', 'var(--ok)', 'var(--warn)', 'var(--bad)',
  'color-mix(in srgb, var(--accent) 62%, var(--ok))',
  'color-mix(in srgb, var(--accent2) 58%, var(--bad))',
  'color-mix(in srgb, var(--ok) 55%, var(--accent2))',
];

function paintTreemap(stage, entries) {
  if (!stage || !entries || !entries.length) return;
  const W = stage.clientWidth, H = stage.clientHeight;
  if (W < 20 || H < 20) return;
  const total = entries.reduce((n, e) => n + e.bytes, 0) || 1;
  const sorted = entries.slice().sort((a, b) => b.bytes - a.bytes);
  const rects = squarify(sorted.map((e) => ({ value: e.bytes, e })), 0, 0, W, H);
  stage.innerHTML = rects.map((r, i) => {
    const e = r.item.e;
    const cw = Math.max(0, r.w - 2), ch = Math.max(0, r.h - 2);
    if (cw < 2 || ch < 2) return '';
    const bg = TM_COLORS_CSS[i % TM_COLORS_CSS.length];
    const pct = ((e.bytes / total) * 100).toFixed(1);
    const showName = cw >= 46 && ch >= 18;
    const showSize = cw >= 52 && ch >= 34;
    const left = Math.round((r.x + 1) * 10) / 10, top = Math.round((r.y + 1) * 10) / 10;
    return `<div class="tm-cell" style="left:${left}px;top:${top}px;width:${Math.round(cw * 10) / 10}px;height:${Math.round(ch * 10) / 10}px;background:color-mix(in srgb, ${bg} 82%, var(--surface));${showName ? '' : 'padding:0;'}" title="${esc(e.path || e.name)} — ${fmtBytes(e.bytes)} (${pct}%)">${showName ? `<div class="tm-name">${esc(e.name)}</div>` : ''}${showSize ? `<small>${fmtBytes(e.bytes)}</small>` : ''}</div>`;
  }).join('');
}
