// The paper of the lab: one canvas, handed from stage to stage as in the app (ADR-0021), and a second,
// hidden one that draws still pictures: the thumbnails, the keyboard, the icons, and the light to measure.

// fit: the size of a figure in a room of side 1. area: it fills its room and has no outline of its own,
// so the edge of the room is wide and soft. The others keep a narrow one, only for the last of the spray.
const FIT = {
  sphere: { fit: 0.7 }, halo: { fit: 0.86 }, petals: { fit: 0.86 }, fan: { fit: 0.76 }, rings: { fit: 0.62 }, glow: { fit: 0.46 },
  ribbons: { area: (w, h) => Math.min(w / 1.15, h * 1.7) },
  dunes: { area: (w, h) => h / 0.92 },
  curtains: { area: (w, h) => h * 1.05 },
  stripes: { area: (w, h) => Math.sqrt(w * h) * 0.6 },
};
const css = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
const paintOf = (paint) => [css(`--paint-${paint}`), css(`--paint-${paint}-light`)];
// Bare paper keeps its grain, in the colour of a rule.
const bareColors = () => [css('--color-rule'), css('--color-rule')];

/** A figure in its room: rect is the room in pixels of the canvas, align the side a figure leans to. */
function figureAt({ figure, paint, density = 1, sheets = 4, total = 4, spread = 0 }, rect, align = 'start') {
  if (!rect || figure === 'none' || rect.width < 8 || rect.height < 8) {
    return { shape: [FIGURES.none, 0, 0, 1], box: [-900, -900, 1, 1], opt: [1, 0, 0, 0], total: 4, colors: bareColors() };
  }
  const { width: w, height: h } = rect;
  const kind = FIT[figure];
  const side = Math.min(w, h, 460);
  const area = Boolean(kind.area);
  const x = area || align === 'center' ? rect.left + w / 2 : align === 'end' ? rect.left + w - side / 2 : rect.left + side / 2;
  const soft = area ? Math.min(90, Math.min(w, h) * 0.24) : Math.min(22, side * 0.09);
  return {
    shape: [FIGURES[figure], x, rect.top + h / 2, area ? kind.area(w, h) : side * kind.fit],
    box: [rect.left + w / 2, rect.top + h / 2, w / 2, h / 2],
    opt: [soft, soft, density, figure === 'rings' ? spread : sheets],
    total,
    colors: paintOf(paint),
  };
}

const FLOW = 1.1;
const ease = (x) => { const c = Math.min(1, Math.max(0, x)); return c * c * (3 - 2 * c); };
const seconds = () => performance.now() / 1000;
const CONTROL = 'button, a, input, select, textarea, label, [data-control]';

class Paper {
  constructor(settings) {
    this.settings = settings; // { live(), light(), lightOn(), radius() }
    this.canvas = document.createElement('canvas');
    this.canvas.className = 'paper';
    this.canvas.setAttribute('aria-hidden', 'true');
    this.shader = createShader(this.canvas, () => this.redraw());
    this.host = null;
    this.from = this.to = { figure: 'none', paint: 'amber' };
    this.began = -100;
    this.time = 20;
    this.frames = 0;
    this.raf = 0;
    this.seen = true;
    this.pointer = { x: 0, y: 0, toX: 0, toY: 0, on: 0, toOn: 0 };
    this.ripples = [];
    this.onframe = null;
    this.sizes = new ResizeObserver(() => this.redraw());
    this.views = new IntersectionObserver((list) => { this.seen = list[list.length - 1].isIntersecting; this.sync(); });
    addEventListener('pointermove', (e) => this.point(e), { passive: true });
    addEventListener('pointerdown', (e) => { this.point(e); if (this.moves && this.host?.contains(e.target) && !e.target.closest(CONTROL)) this.ripple(e.clientX, e.clientY); }, { passive: true });
    document.documentElement.addEventListener('pointerleave', () => { this.pointer.toOn = 0; });
    document.addEventListener('visibilitychange', () => this.sync());
  }

  get moves() { return Boolean(this.shader && this.host && !this.host.hasAttribute('data-still') && this.settings.live()); }

  /** Moves the canvas to a stage. The figure there is new, so nothing flows. */
  attach(host, scene = { figure: 'none', paint: 'amber' }) {
    if (this.host) { this.sizes.disconnect(); this.views.disconnect(); }
    this.host = host;
    this.from = this.to = scene;
    this.began = -100;
    this.ripples = [];
    this.pointer.on = this.pointer.toOn = 0;
    if (!host) { this.canvas.remove(); this.sync(); return; }
    host.prepend(this.canvas);
    this.sizes.observe(host);
    this.views.observe(host);
    this.redraw();
    this.sync();
  }

  /** The next scene. It flows over 1.1 s, or is simply there when nothing may move. */
  show(scene, flow = true) {
    if (flow && this.moves) {
      const done = (seconds() - this.began) / FLOW;
      if (done > 0.5) this.from = this.to;
      this.began = seconds();
    } else {
      this.from = scene;
      this.began = -100;
    }
    this.to = scene;
    this.redraw();
  }

  ripple(clientX, clientY) { if (this.moves) this.ripples.push([clientX, clientY, 0]); }
  rippleFrom(el) { const r = el.getBoundingClientRect(); this.ripple(r.left + r.width / 2, r.top + r.height / 2); }

  point(e) {
    if (!e.isPrimary || !this.moves) return;
    const p = this.pointer;
    // The light lies on paper only: it goes out over a control and outside the stage.
    p.toOn = this.host.contains(e.target) && !e.target.closest(CONTROL) ? 1 : 0;
    if (p.on < 0.02) { p.x = e.clientX; p.y = e.clientY; }
    p.toX = e.clientX; p.toY = e.clientY;
  }

  sync() {
    const wanted = this.moves && this.seen && !document.hidden;
    if (wanted && !this.raf) { this.last = performance.now(); this.raf = requestAnimationFrame(this.tick); }
    if (!wanted && this.raf) { cancelAnimationFrame(this.raf); this.raf = 0; }
  }

  tick = (now) => {
    this.raf = requestAnimationFrame(this.tick);
    const p = this.pointer;
    const busy = this.ripples.length || seconds() - this.began < FLOW + 0.1 || Math.abs(p.toOn - p.on) > 0.01 || Math.hypot(p.toX - p.x, p.toY - p.y) > 1;
    const elapsed = now - this.last;
    if (elapsed < (busy ? 1000 / 60 : 1000 / 30) - 3) return;
    this.last = now;
    const dt = Math.min(elapsed / 1000, 0.1);
    this.time += dt;
    p.x += (p.toX - p.x) * (1 - Math.exp(-dt * 7));
    p.y += (p.toY - p.y) * (1 - Math.exp(-dt * 7));
    p.on += (p.toOn - p.on) * (1 - Math.exp(-dt * 4));
    this.ripples.forEach((r) => { r[2] += dt; });
    this.ripples = this.ripples.filter((r) => r[2] < 3);
    // Things that go on inside a scene: sheets on their way down, rings on their way out.
    for (const s of new Set([this.from, this.to])) {
      if (s.sheetsTo > s.sheets) s.sheets = Math.min(s.sheetsTo, s.sheets + dt * 2.2);
      if (s.rate) s.spread = (s.spread ?? 0) + dt * s.rate;
    }
    this.draw();
  };

  redraw() {
    if (!this.moves) { this.ripples = []; this.pointer.on = 0; if (this.to.sheetsTo) this.to.sheets = this.to.sheetsTo; }
    this.draw();
  }

  draw() {
    if (!this.host) return;
    const box = this.host.getBoundingClientRect();
    if (!box.width || !box.height) return;
    const slot = [...this.host.querySelectorAll('[data-slot]')].find((el) => el.offsetHeight > 0);
    const r = slot?.getBoundingClientRect();
    const rect = r && { left: r.left - box.left, top: r.top - box.top, width: r.width, height: r.height };
    if (!this.shader) { this.fallback(rect); return; }
    const { x, y, on } = this.pointer;
    const moves = this.moves;
    const mix = moves ? ease((seconds() - this.began) / FLOW) : 1;
    // Both figures of a change stand in the room of the new screen. The old room may hold text by now.
    const to = figureAt(this.to, rect, slot?.dataset.slot);
    this.shader.draw({
      width: box.width, height: box.height, dpr: Math.min(devicePixelRatio || 1, 1.5),
      time: (moves ? this.time : 20) + (this.to.turn ?? 0),
      from: mix < 1 ? figureAt(this.from, rect, slot?.dataset.slot) : to, to, mix: mix < 1 ? mix : 0,
      pointer: [x - box.left, y - box.top, moves ? on : 0, this.settings.radius()],
      ripples: moves ? this.ripples.map(([a, b, age]) => [a - box.left, b - box.top, age]) : [],
      light: this.settings.light(), lightOn: this.settings.lightOn(),
      ground: css('--color-paper'),
    });
    this.frames += 1;
    this.onframe?.();
  }

  /** Without WebGL: a soft spot in the same room. */
  fallback(rect) {
    const { figure, paint } = this.to;
    if (!rect || figure === 'none') { this.host.style.background = ''; return; }
    const [deep, light] = paintOf(paint);
    const radius = Math.min(rect.width, rect.height) * 0.42;
    this.host.style.background = `radial-gradient(circle ${radius}px at ${rect.left + rect.width / 2}px ${rect.top + rect.height / 2}px, ${light}, ${deep} 45%, transparent)`;
  }
}

// ---- Still pictures
const bench = createShader(document.createElement('canvas'));

/** Draws one frame into a plain canvas, at the size it has on the page or the one given. */
function still(target, scene, { width = target.clientWidth, height = target.clientHeight, dpr = Math.min(devicePixelRatio || 1, 2), ground = css('--color-paper'), ...rest } = {}) {
  if (!bench || !width || !height) return;
  target.width = Math.round(width * dpr);
  target.height = Math.round(height * dpr);
  bench.draw({ width, height, dpr, from: scene, ground, ...rest });
  target.getContext('2d').drawImage(bench.gl.canvas, 0, 0);
}

// ---- Contrast under the light
const linear = Array.from({ length: 256 }, (_, i) => { const v = i / 255; return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; });
const luminance = (hex) => { const [r, g, b] = rgb(hex).map((v) => linear[Math.round(v * 255)]); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
const ratio = (a, b) => (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
const SQUARE = 8;

/**
 * The lowest contrast of ink and of muted text on paper under the light, over the five paints, for
 * the light alone and with the ripple of a press in the middle of it. Read from the drawn pixels in squares of 8 px, about
 * one letter, because the eye sees the grain behind a letter and not single dots.
 */
function measureLight(theme, strength, radius) {
  if (!bench) return null;
  const { paper: ground, ink, muted } = THEMES[theme];
  const size = Math.ceil((radius * 3) / SQUARE) * SQUARE;
  const text = { ink: luminance(ink), muted: luminance(muted) };
  const worst = { ink: Infinity, muted: Infinity, paint: '' };
  const pixels = new Uint8Array(size * size * 4);
  const bare = figureAt({ figure: 'none' });
  for (const paint of PAINT_NAMES) {
    const scene = { ...bare, colors: paintOf(paint) };
    for (const age of [-1, 0.04, 0.12]) {
      bench.draw({ width: size, height: size, dpr: 1, from: scene, pointer: [size / 2, size / 2, 1, radius], ripples: [[size / 2, size / 2, age]], light: strength, lightOn: strength, ground });
      bench.gl.readPixels(0, 0, size, size, bench.gl.RGBA, bench.gl.UNSIGNED_BYTE, pixels);
      for (let y = 0; y < size; y += SQUARE) for (let x = 0; x < size; x += SQUARE) {
        let sum = 0;
        for (let j = 0; j < SQUARE; j += 1) for (let i = 0; i < SQUARE; i += 1) {
          const at = ((y + j) * size + x + i) * 4;
          sum += 0.2126 * linear[pixels[at]] + 0.7152 * linear[pixels[at + 1]] + 0.0722 * linear[pixels[at + 2]];
        }
        const under = sum / (SQUARE * SQUARE);
        const inkNow = ratio(text.ink, under);
        if (inkNow < worst.ink) { worst.ink = inkNow; worst.paint = paint; }
        worst.muted = Math.min(worst.muted, ratio(text.muted, under));
      }
    }
  }
  return worst;
}
const lightPasses = (m) => m.ink >= 12 && m.muted >= 4.5;
/** The strongest light in steps of 1% that passes, or 0. */
function strongestLight(theme, radius) {
  let low = 0; let high = 100;
  if (lightPasses(measureLight(theme, 1, radius))) return 100;
  while (high - low > 1) { const mid = (low + high) >> 1; if (lightPasses(measureLight(theme, mid / 100, radius))) low = mid; else high = mid; }
  return low;
}
