// The airbrushed figure behind a screen. Mockup and app share the rule written here:
//   - a screen draws at most one figure, on <canvas class="paper" data-figure="sphere" data-paint="amber">;
//   - data-x is a fraction of the width, data-y and data-size are pixels (data-size for a 1100 px
//     window: a narrower window draws the figure smaller, down to 60%);
//   - data-slot puts the figure in the visible [data-figure-slot] of its screen, as large as the slot
//     allows, so the layout and not a number keeps it off the text. data-x, y and size stay for a
//     window with no slot in view;
//   - data-sky="<minute of day>" asks for the sun, dusk or moon of that hour instead of a shape;
//   - data-still draws the figure once and again only on a resize or a theme change. The typing
//     screens use it: the live figure redraws 30 times a second, and the typing screen must not
//     carry any steady work (ADR-0004).
// Without WebGL the system script paints a soft gradient in the same place.
(() => {
  const P = window.PaperAirbrush;
  if (!P) return;
  const root = document.documentElement;
  const ground = () => getComputedStyle(root).getPropertyValue('--color-paper').trim() || P.GROUND.light;
  const dark = () => root.dataset.theme === 'dark';
  const calm = matchMedia('(prefers-reduced-motion: reduce)');

  const slots = [...document.querySelectorAll('[data-figure-slot]')];
  const slotOf = (canvas) => slots.find((s) => canvas.parentElement.contains(s) && s.offsetHeight > 0);

  // The body of a figure is a little smaller than its slot: the sprayed edge needs the rest.
  function slotPlace(canvas) {
    const slot = 'slot' in canvas.dataset && slotOf(canvas);
    if (!slot) return null;
    const c = canvas.getBoundingClientRect();
    const r = slot.getBoundingClientRect();
    const box = Math.min(r.width, r.height);
    const x = slot.dataset.figureSlot === 'end' ? r.right - box / 2 : r.left + box / 2;
    return { x: (x - c.left) / (c.width || 1), y: r.top + r.height / 2 - c.top, size: box * 0.88 };
  }

  function sceneOf(canvas) {
    const d = canvas.dataset;
    const width = canvas.getBoundingClientRect().width || innerWidth;
    if (d.sky !== undefined) return P.skyScene(Number(d.sky), width, dark());
    return {
      shape: P.FIGURES[d.figure] ?? P.FIGURES.sphere,
      x: Number(d.x ?? 0.5),
      y: Number(d.y ?? 160),
      // Below 1100 px the figure shrinks with the window, down to 60%, so it stays in its corner.
      size: Number(d.size ?? 300) * Math.min(1, Math.max(0.6, width / 1100)),
      colors: P.PAINTS[d.paint] ?? P.PAINTS.amber,
      ...slotPlace(canvas),
    };
  }

  // One frame, no loop: the shader's own scene format, worked out as mountPaper would.
  function still(canvas) {
    const shader = P.createShader(canvas, 1.5);
    if (!shader) return P.mountPaper(canvas, { scene: sceneOf(canvas), ground: ground(), reduceMotion: true });
    const draw = () => {
      shader.resize();
      const r = canvas.getBoundingClientRect();
      const w = r.width || 1;
      const s = sceneOf(canvas);
      const bg = { bg: [s.shape, s.x - 0.5, (r.height / 2 - s.y) / w, s.size / w], colors: s.colors, zone: [9, 0] };
      shader.draw({ time: 20, from: bg, to: bg, mix: 1, pointer: { x: 0, y: 0, on: 0 }, ripples: [], ground: ground() });
    };
    const observer = new ResizeObserver(draw);
    observer.observe(canvas);
    return { setGround: draw, redraw: draw, destroy: () => { observer.disconnect(); shader.dispose(); } };
  }

  function live(canvas) {
    const paper = P.mountPaper(canvas, { scene: sceneOf(canvas), morphKey: location.pathname, ground: ground(), reduceMotion: calm.matches });
    const redraw = () => paper.update(sceneOf(canvas));
    // A slot changes with the window, the fonts and the state on the screen.
    const observer = new ResizeObserver(redraw);
    if ('slot' in canvas.dataset) [canvas, ...slots].forEach((el) => observer.observe(el));
    return { setGround: (g) => paper.setGround(g), redraw, destroy: () => { observer.disconnect(); paper.destroy(); } };
  }

  const figures = [...document.querySelectorAll('canvas[data-figure], canvas[data-sky]')].map((c) => ('still' in c.dataset ? still(c) : live(c)));
  // The theme switch changes the paper, and the night sky follows the theme too.
  new MutationObserver(() => figures.forEach((f) => { f.setGround(ground()); f.redraw(); })).observe(root, { attributes: true, attributeFilter: ['data-theme'] });
})();
