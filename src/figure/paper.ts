import type { Spot } from "../stats/spray";
import { FigureFlow } from "./flow";
import {
  frameIsDue,
  hexToRgb,
  NO_SCENE,
  sceneInCorner,
  sceneInSlot,
  type Figure,
  type FigurePaint,
  type Rgb,
  type Scene,
  type SlotAlign,
} from "./scene";
import {
  createShader,
  RIPPLE_LIFE,
  type Frame,
  type Painted,
  type Shader,
} from "./shader";

/** More pixels than this cannot be told apart in a grain, and they cost. */
const MAX_DPR = 1.5;
/** The moment a still figure shows. Any would do; the mockups use this one. */
const STILL_TIME = 20;
const TILE_PX = 256;
/** Paint gives way to the pointer at most this far around it, however large the figure is. */
const LONGEST_REACH = 380;
/** A screen that comes this long after the last figure left starts from bare paper. */
const FORGOTTEN_MS = 1000;
/** The sheets of a fan that lies there. */
const WHOLE_FAN = 4;
/** Sheets that land in a second. */
const LANDING = 2.2;
/** Rings that pass one place in a second while they spread. */
const SPREADING = 0.9;
const BLACK: Rgb = [0, 0, 0];
/** Bare paper that does not move. */
const NO_FIGURE: Omit<Frame, keyof Ground> = {
  time: STILL_TIME,
  figure: { ...NO_SCENE, detail: [0, 0, 0], body: BLACK, light: BLACK },
  pointer: { x: 0, y: 0, on: 0, reach: 1 },
  ripples: [],
};

interface Ripple {
  x: number;
  y: number;
  age: number;
}

interface Ground {
  ground: Rgb;
  grain: Rgb;
}

type Paint = Pick<Painted, "body" | "light">;

/**
 * The paper behind a screen, with its figure (ADR-0021).
 *
 * There is one canvas for the whole app, and each screen takes it over. A canvas per screen would
 * compile the shader on every screen change and leave a WebGL context behind each time, and the
 * browser allows only a few of them.
 *
 * Live, the figure moves at 30 frames a second, leans to the pointer, ripples under a press and flows
 * into the figure of the next screen (ADR-0022). It stops while it cannot be seen or the window is not
 * in use. Still, it is one frame, drawn again only for a new figure, size or theme.
 */
class Paper {
  private canvas: HTMLCanvasElement | null = null;
  private shader: Shader | null = null;
  /** The light under the pointer. A layer of its own, because the canvas ends after one window. */
  private light: HTMLElement | null = null;
  private host: HTMLElement | null = null;
  private readonly flow = new FigureFlow();
  private leftAt = -FORGOTTEN_MS;
  /** How many sheets have landed, and how far the rings have run. */
  private landed = 0;
  private spread = 0;
  /** The rooms that layouts keep for the figure. During a screen change both screens have theirs. */
  private readonly slots = new Map<HTMLElement, SlotAlign>();
  /** Pictures on a canvas of their own, and how each is drawn again for a new theme. */
  private readonly pictures = new Map<HTMLCanvasElement, () => void>();
  /** The text that a figure without a slot stays above. */
  private floor: HTMLElement | null = null;
  private live = false;
  private ground: Ground | null = null;
  private readonly paints = new Map<FigurePaint, Paint>();

  private raf = 0;
  private lastFrame = 0;
  private time = STILL_TIME;
  private inView = true;
  /** In CSS pixels of the window, so scrolling moves the paper under a resting pointer. */
  private pointer = { x: 0, y: 0, toX: 0, toY: 0, on: 0, toOn: 0 };
  private ripples: Ripple[] = [];

  private watching = false;
  private readonly calm =
    typeof matchMedia === "function"
      ? matchMedia("(prefers-reduced-motion: reduce)")
      : null;
  private sizes: ResizeObserver | null = null;
  private views: IntersectionObserver | null = null;
  private readonly tiles = new Map<string, string>();

  /** Moves the paper to a screen. `host` is an empty box that covers one window of it. */
  attach(host: HTMLElement, figure: Figure, live: boolean): void {
    this.prepare();
    if (this.host) {
      this.sizes?.unobserve(this.host);
      this.views?.unobserve(this.host);
    }
    if (!this.host && performance.now() - this.leftAt > FORGOTTEN_MS) {
      this.flow.finish(null);
    }
    this.host = host;
    if (live && !this.live) {
      // The light goes on from where the still figure left it.
      this.time = STILL_TIME + (this.flow.last?.turn ?? 0);
    }
    this.live = live;
    if (!live) {
      this.ripples = [];
    }
    this.show(figure);
    if (this.shader && this.canvas) {
      host.append(this.canvas);
    }
    if (this.light) {
      this.tint(this.light);
      host.append(this.light);
    }
    this.inView = true;
    this.sizes?.observe(host);
    this.views?.observe(host);
    this.sync();
    this.redraw();
  }

  update(figure: Figure, live: boolean): void {
    this.show(figure);
    this.live = live;
    if (this.light) {
      this.tint(this.light);
    }
    this.sync();
    if (this.raf === 0) {
      this.redraw();
    }
  }

  /**
   * The next step of a still figure, in one frame. It is for the typing screen, so it does less than
   * `update`: the size, the theme and the colour of the light are as they were.
   */
  step(figure: Figure): void {
    this.show(figure);
    this.draw();
  }

  private show(figure: Figure): void {
    if (figure.sheets && !this.flow.last?.sheets) {
      this.landed = 0;
    }
    this.flow.show(figure);
  }

  /** A ripple from the middle of an element, or of the figure. Only live, like the one of a press. */
  ripple(from: Element | null): void {
    if (this.raf === 0 || !this.host) {
      return;
    }
    if (from) {
      const at = from.getBoundingClientRect();
      if (at.height > 0) {
        this.addRipple(at.left + at.width / 2, at.top + at.height / 2);
      }
      return;
    }
    const box = this.host.getBoundingClientRect();
    const scene = this.scene(this.host, box, this.flow.last);
    if (scene !== NO_SCENE) {
      this.addRipple(box.left + scene.shape[1], box.top + scene.shape[2]);
    }
  }

  private addRipple(x: number, y: number): void {
    this.ripples.push({ x, y, age: 0 });
  }

  private tint(light: HTMLElement): void {
    const paint = this.flow.last?.paint;
    if (paint) {
      light.style.setProperty("--light", `var(--paint-${paint})`);
    }
  }

  detach(host: HTMLElement): void {
    if (this.host !== host) {
      return;
    }
    this.sizes?.unobserve(host);
    this.views?.unobserve(host);
    this.canvas?.remove();
    this.light?.remove();
    this.host = null;
    this.leftAt = performance.now();
    this.pause();
  }

  /** The figure of a screen goes into its slot, whenever the slot appears. */
  addSlot(slot: HTMLElement, align: SlotAlign): void {
    this.prepare();
    this.slots.set(slot, align);
    this.sizes?.observe(slot);
    // Words that grow can move a slot without changing its size, but they do change what holds it.
    if (slot.parentElement) {
      this.sizes?.observe(slot.parentElement);
    }
    this.redraw();
  }

  removeSlot(slot: HTMLElement): void {
    this.slots.delete(slot);
    this.sizes?.unobserve(slot);
    if (slot.parentElement) {
      this.sizes?.unobserve(slot.parentElement);
    }
    this.redraw();
  }

  /** For a screen without a slot: how high its text is, only the layout knows. */
  keepAbove(text: HTMLElement | null): void {
    this.prepare();
    if (this.floor) {
      this.sizes?.unobserve(this.floor);
    }
    this.floor = text;
    if (text) {
      // It also reports the first size, so the figure is drawn again with its floor.
      this.sizes?.observe(text);
    }
  }

  /**
   * Paint under the weak keys of a keyboard, drawn once on a canvas of its own. The shader of the figure
   * draws it and the picture is copied, because a second WebGL context would stay for a still image.
   */
  spray(target: HTMLCanvasElement, spots: readonly Spot[]): void {
    this.prepare();
    this.addPicture(target, () => this.drawSpray(target, spots));
  }

  /** Small still pictures of figures, side by side in two rows, or one that fills the canvas. */
  sample(target: HTMLCanvasElement, figures: readonly Figure[]): void {
    this.prepare();
    this.addPicture(target, () => this.drawSample(target, figures));
  }

  private addPicture(target: HTMLCanvasElement, draw: () => void): void {
    this.pictures.set(target, draw);
    draw();
    // The canvas of the figure was borrowed. It is drawn again before the browser shows it.
    this.redraw();
  }

  removePicture(target: HTMLCanvasElement): void {
    this.pictures.delete(target);
  }

  /** Gives the canvas its size in device pixels. Null while it cannot be seen. */
  private measure(target: HTMLCanvasElement): {
    width: number;
    height: number;
    dpr: number;
    pen: CanvasRenderingContext2D;
  } | null {
    const width = target.clientWidth;
    const height = target.clientHeight;
    const pen = target.getContext("2d");
    if (width === 0 || height === 0 || !pen) {
      return null;
    }
    const dpr = Math.min(window.devicePixelRatio || 1, MAX_DPR);
    target.width = Math.round(width * dpr);
    target.height = Math.round(height * dpr);
    return { width, height, dpr, pen };
  }

  private drawSample(
    target: HTMLCanvasElement,
    figures: readonly Figure[],
  ): void {
    const size = this.measure(target);
    if (!size) {
      return;
    }
    const { shader, canvas } = this;
    const { dpr, pen } = size;
    const across = figures.length > 1 ? 2 : 1;
    const width = size.width / across;
    const height = size.height / Math.ceil(figures.length / across);
    const box = { left: 0, top: 0, width, height };
    figures.forEach((figure, i) => {
      const x = (i % across) * width * dpr;
      const y = Math.floor(i / across) * height * dpr;
      if (shader && canvas) {
        shader.resize(Math.round(width * dpr), Math.round(height * dpr), dpr);
        const drawn = shader.draw({
          ...this.readGround(),
          ...NO_FIGURE,
          figure: {
            ...sceneInSlot(figure.shape, box, box, "start"),
            detail: this.detail(figure),
            ...this.paint(figure.paint),
          },
        });
        if (drawn) {
          pen.drawImage(canvas, x, y);
          return;
        }
      }
      // Without WebGL every figure is a soft spot, here as on the screens, so a spot is the true sample.
      const [r, g, b] = this.paint(figure.paint).body.map((c) =>
        Math.round(c * 255),
      );
      pen.fillStyle = `rgb(${r}, ${g}, ${b})`;
      pen.beginPath();
      pen.arc(
        x + (width * dpr) / 2,
        y + (height * dpr) / 2,
        Math.min(width, height) * dpr * 0.3,
        0,
        Math.PI * 2,
      );
      pen.fill();
    });
  }

  private drawSpray(target: HTMLCanvasElement, spots: readonly Spot[]): void {
    const size = this.measure(target);
    if (!size) {
      return;
    }
    const { shader, canvas } = this;
    const { width, height, dpr, pen } = size;
    const { body } = this.paint("amber");
    if (shader && canvas) {
      shader.resize(target.width, target.height, dpr);
      const figure = { ...NO_FIGURE.figure, ...this.paint("amber") };
      if (shader.draw({ ...this.readGround(), ...NO_FIGURE, figure, spots })) {
        pen.drawImage(canvas, 0, 0);
        return;
      }
    }
    // Without WebGL the paint is smooth.
    const [r, g, b] = body.map((c) => Math.round(c * 255));
    pen.scale(dpr, dpr);
    for (const { x, y, radius, density } of spots) {
      const paint = pen.createRadialGradient(x, y, 0, x, y, radius * 1.5);
      paint.addColorStop(0, `rgba(${r}, ${g}, ${b}, ${density * 0.8})`);
      paint.addColorStop(1, `rgba(${r}, ${g}, ${b}, 0)`);
      pen.fillStyle = paint;
      pen.fillRect(0, 0, width, height);
    }
  }

  /** After a new theme or a lost context. */
  private repaint(): void {
    this.ground = null;
    this.paints.clear();
    for (const draw of this.pictures.values()) {
      draw();
    }
    this.redraw();
  }

  /** The first screen with a figure creates the canvas and the listeners. They stay for the app. */
  private prepare(): void {
    if (this.watching) {
      return;
    }
    this.watching = true;
    this.canvas = document.createElement("canvas");
    this.light = document.createElement("div");
    this.light.className = "paper__light";
    this.shader = createShader(this.canvas, () => this.repaint());

    this.sizes = new ResizeObserver(() => this.redraw());
    this.views = new IntersectionObserver((entries) => {
      this.inView = entries[entries.length - 1].isIntersecting;
      this.sync();
    });
    // The theme changes the paper itself.
    new MutationObserver(() => this.repaint()).observe(
      document.documentElement,
      {
        attributes: true,
        attributeFilter: ["data-theme"],
      },
    );
    this.calm?.addEventListener("change", () => {
      this.redraw();
      this.sync();
    });
    document.addEventListener("visibilitychange", () => this.sync());
    window.addEventListener("focus", () => this.sync());
    window.addEventListener("blur", () => this.sync());

    const passive = { passive: true };
    window.addEventListener(
      "pointermove",
      (e) => {
        this.point(e);
        this.shine(e);
      },
      passive,
    );
    window.addEventListener(
      "pointerdown",
      (e) => {
        this.point(e);
        if (this.raf !== 0) {
          this.addRipple(e.clientX, e.clientY);
        }
      },
      passive,
    );
    // A button that a key pressed answers like one under the pointer. No pointer has clicked it. This
    // comes before the button itself, which may take its screen away.
    window.addEventListener(
      "click",
      (e) => {
        if (e.isTrusted && e.detail === 0 && e.target instanceof Element) {
          const button = e.target.closest("button, a");
          if (button) {
            this.ripple(button);
          }
        }
      },
      { capture: true },
    );
    document.documentElement.addEventListener("pointerleave", () => {
      this.pointer.toOn = 0;
      this.dim();
    });
  }

  /**
   * Moves the light with the pointer. It needs no loop, and it goes on where the canvas has scrolled
   * away. How bright it is stands in the styles, where a test holds it to a readable contrast.
   */
  private shine(event: PointerEvent): void {
    if (!this.light || !this.host || !this.moves) {
      return;
    }
    if (event.pointerType !== "mouse") {
      return;
    }
    this.light.style.transform = `translate(${event.clientX}px, ${event.clientY}px)`;
    this.light.classList.add("is-on");
  }

  private dim(): void {
    this.light?.classList.remove("is-on");
  }

  private point(event: PointerEvent): void {
    if (!event.isPrimary || this.raf === 0) {
      return;
    }
    const { pointer } = this;
    if (pointer.on < 0.02) {
      // The paint wakes up under the pointer instead of running to it from its last place.
      pointer.x = event.clientX;
      pointer.y = event.clientY;
    }
    pointer.toX = event.clientX;
    pointer.toY = event.clientY;
    pointer.toOn = 1;
  }

  private get moves(): boolean {
    return this.live && !this.calm?.matches;
  }

  /** Runs the loop only while someone can see it and uses the window. */
  private sync(): void {
    if (!this.moves || !document.hasFocus()) {
      this.dim();
    }
    const wanted =
      this.moves &&
      this.host !== null &&
      this.shader !== null &&
      this.inView &&
      !document.hidden &&
      document.hasFocus();
    if (wanted && this.raf === 0) {
      this.lastFrame = performance.now();
      this.raf = requestAnimationFrame(this.tick);
    } else if (!wanted) {
      this.pause();
      if (this.flow.running) {
        // Nothing would finish it, and a figure must not stay half changed.
        this.flow.finish();
        this.draw();
      }
    }
  }

  private pause(): void {
    cancelAnimationFrame(this.raf);
    this.raf = 0;
  }

  private readonly tick = (now: number): void => {
    this.raf = requestAnimationFrame(this.tick);
    const { pointer } = this;
    const settled =
      Math.abs(pointer.toOn - pointer.on) < 0.01 &&
      Math.hypot(pointer.toX - pointer.x, pointer.toY - pointer.y) < 1;
    const elapsed = now - this.lastFrame;
    const sheets = this.flow.last?.sheets?.landed ?? this.landed;
    const calm =
      settled &&
      this.ripples.length === 0 &&
      !this.flow.running &&
      this.landed === sheets;
    if (!frameIsDue(elapsed, calm)) {
      return;
    }
    this.lastFrame = now;
    const dt = Math.min(elapsed / 1000, 0.1);
    this.time += dt;
    this.flow.step(dt);
    this.landed =
      this.landed < sheets
        ? Math.min(sheets, this.landed + dt * LANDING)
        : Math.max(sheets, this.landed - dt * LANDING);
    if (this.flow.last?.spreading) {
      this.spread += dt * SPREADING;
    }
    const follow = 1 - Math.exp(-dt * 7);
    pointer.x += (pointer.toX - pointer.x) * follow;
    pointer.y += (pointer.toY - pointer.y) * follow;
    pointer.on += (pointer.toOn - pointer.on) * (1 - Math.exp(-dt * 4));
    for (const ripple of this.ripples) {
      ripple.age += dt;
    }
    this.ripples = this.ripples.filter((ripple) => ripple.age < RIPPLE_LIFE);
    this.draw();
  };

  /** A new size, theme or figure. Reads the layout, so it never runs on the input path. */
  private redraw(): void {
    const { host, canvas, shader } = this;
    if (!host || !canvas) {
      return;
    }
    const { width, height } = host.getBoundingClientRect();
    // Hidden, as in the high contrast mode of Windows.
    if (width === 0 || height === 0) {
      return;
    }
    if (!shader) {
      this.paintWithoutWebgl(host);
      return;
    }
    const dpr = Math.min(window.devicePixelRatio || 1, MAX_DPR);
    host.parentElement?.style.setProperty(
      "--paper-grain",
      this.grain(shader, canvas, dpr),
    );
    shader.resize(Math.round(width * dpr), Math.round(height * dpr), dpr);
    this.draw();
  }

  /** Both figures of a change stand in the room of the new screen: the old room may hold text now. */
  private scene(
    host: HTMLElement,
    paper: DOMRect,
    figure: Figure | null,
  ): Scene {
    if (!figure) {
      return NO_SCENE;
    }
    for (const [slot, align] of this.slots) {
      if (host.parentElement?.contains(slot) && slot.offsetHeight > 0) {
        const box = slot.getBoundingClientRect();
        return sceneInSlot(figure.shape, box, paper, align);
      }
    }
    if (!figure.place) {
      return NO_SCENE;
    }
    const floor = this.floor?.getBoundingClientRect().top ?? Infinity;
    return sceneInCorner(
      figure.shape,
      figure.place,
      paper.width,
      floor - paper.top,
    );
  }

  private draw(): void {
    const { host, shader, pointer, moves } = this;
    const box = host?.getBoundingClientRect();
    if (!host || !shader || !box || box.width === 0) {
      return;
    }
    const { from, to, mix } = this.flow.now;
    const painted = (figure: Figure | null): Painted => ({
      ...this.scene(host, box, figure),
      detail: this.detail(figure),
      // Bare paper has no paint of its own. It takes the one it flows into, or the change would grey it.
      ...this.paint((figure ?? to ?? from)?.paint ?? "amber"),
    });
    const last = painted(to);
    shader.draw({
      ...this.readGround(),
      time: moves ? this.time : STILL_TIME + (to?.turn ?? 0),
      ...(this.flow.running
        ? { figure: painted(from), next: { figure: last, mix } }
        : { figure: last }),
      pointer: {
        x: pointer.x - box.left,
        y: pointer.y - box.top,
        on: moves ? pointer.on : 0,
        reach: Math.min(last.shape[3], LONGEST_REACH),
      },
      ripples: moves
        ? this.ripples.map((r) => [r.x - box.left, r.y - box.top, r.age])
        : [],
    });
  }

  private detail(figure: Figure | null): Painted["detail"] {
    const density = figure?.density ?? 1;
    if (figure?.shape === "rings") {
      return [0, figure.spreading ? this.spread : 0, density];
    }
    if (figure?.sheets) {
      const { total, landed } = figure.sheets;
      // Nothing lands while the loop rests, so the sheets are simply there.
      return [total, this.raf === 0 ? landed : this.landed, density];
    }
    return [WHOLE_FAN, WHOLE_FAN, density];
  }

  /**
   * The canvas covers one window, and a page can be many. Under it the same paper goes on as a tile,
   * drawn by the same shader without a figure, so there is no seam to see. A canvas as tall as the page
   * would redraw all of it 30 times a second.
   */
  private grain(
    shader: Shader,
    canvas: HTMLCanvasElement,
    dpr: number,
  ): string {
    const ground = this.readGround();
    const key = JSON.stringify([ground, dpr]);
    const known = this.tiles.get(key);
    if (known) {
      return known;
    }
    const size = Math.round(TILE_PX * dpr);
    shader.resize(size, size, dpr);
    shader.draw({ ...ground, ...NO_FIGURE });
    const tile = `url("${canvas.toDataURL()}") 0 0 / ${size / dpr}px`;
    this.tiles.set(key, tile);
    return tile;
  }

  private readGround(): Ground {
    this.ground ??= {
      ground: readColor("--color-paper", [0.965, 0.937, 0.89]),
      grain: readColor("--color-rule", [0.847, 0.808, 0.749]),
    };
    return this.ground;
  }

  private paint(name: FigurePaint): Paint {
    let paint = this.paints.get(name);
    if (!paint) {
      paint = {
        body: readColor(`--paint-${name}`, [0.93, 0.68, 0.29]),
        light: readColor(`--paint-${name}-light`, [0.97, 0.84, 0.55]),
      };
      this.paints.set(name, paint);
    }
    return paint;
  }

  /** A soft spot in the same room, so the screen is not bare. */
  private paintWithoutWebgl(host: HTMLElement): void {
    const figure = this.flow.last;
    const { shape, room } = this.scene(
      host,
      host.getBoundingClientRect(),
      figure,
    );
    const radius = Math.round(
      Math.min(shape[3] * 0.65, room[2] * 0.95, room[3] * 0.95),
    );
    host.style.background =
      figure && radius > 0
        ? `radial-gradient(circle ${radius}px at ${shape[1]}px ${shape[2]}px, var(--paint-${figure.paint}-light), var(--paint-${figure.paint}) 45%, transparent)`
        : "";
  }
}

function readColor(name: string, fallback: Rgb): Rgb {
  const style = getComputedStyle(document.documentElement);
  return hexToRgb(style.getPropertyValue(name), fallback);
}

export const paper = new Paper();
