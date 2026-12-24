import type { Spot } from "../stats/spray";
import {
  frameIsDue,
  hexToRgb,
  placeInCorner,
  placeInSlot,
  toShape,
  type Figure,
  type FigurePaint,
  type Place,
  type Rgb,
  type SlotAlign,
} from "./scene";
import { createShader, RIPPLE_LIFE, type Frame, type Shader } from "./shader";

/** More pixels than this cannot be told apart in a grain, and they cost. */
const MAX_DPR = 1.5;
/** The moment a still figure shows. Any would do; the mockups use this one. */
const STILL_TIME = 20;
const TILE_PX = 256;
/** Bare paper: the figure is out of sight. */
const NO_FIGURE: Omit<Frame, keyof Colors> = {
  time: STILL_TIME,
  shape: [0, 100, 100, 1],
  pointer: { x: 0, y: 0, on: 0 },
  ripples: [],
};

interface Ripple {
  x: number;
  y: number;
  age: number;
}

interface Colors {
  ground: Rgb;
  body: Rgb;
  light: Rgb;
}

/**
 * The paper behind a screen, with its figure (ADR-0021).
 *
 * There is one canvas for the whole app, and each screen takes it over. A canvas per screen would
 * compile the shader on every screen change and leave a WebGL context behind each time, and the
 * browser allows only a few of them.
 *
 * Live, the figure moves at 30 frames a second, leans to the pointer and ripples under a press. It
 * stops while it cannot be seen or the window is not in use. Still, it is one frame, drawn again
 * only for a new size or theme.
 */
class Paper {
  private canvas: HTMLCanvasElement | null = null;
  private shader: Shader | null = null;
  /** The light under the pointer. A layer of its own, because the canvas ends after one window. */
  private light: HTMLElement | null = null;
  private host: HTMLElement | null = null;
  private figure: Figure | null = null;
  /** The rooms that layouts keep for the figure. During a screen change both screens have theirs. */
  private readonly slots = new Map<HTMLElement, SlotAlign>();
  /** Keyboards with paint under their keys. Each is one still picture. */
  private readonly sprays = new Map<HTMLCanvasElement, readonly Spot[]>();
  private live = false;
  private colors: Colors | null = null;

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
    this.host = host;
    this.figure = figure;
    this.live = live;
    this.colors = null;
    this.ripples = [];
    if (this.shader && this.canvas) {
      host.append(this.canvas);
    }
    if (this.light) {
      this.light.style.setProperty("--light", `var(--paint-${figure.paint})`);
      host.append(this.light);
    }
    this.inView = true;
    this.sizes?.observe(host);
    this.views?.observe(host);
    this.redraw();
    this.sync();
  }

  update(figure: Figure, live: boolean): void {
    this.figure = figure;
    this.live = live;
    this.colors = null;
    this.light?.style.setProperty("--light", `var(--paint-${figure.paint})`);
    this.redraw();
    this.sync();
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
    this.sync();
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

  /**
   * Paint under the weak keys of a keyboard, drawn once on a canvas of its own. The shader of the figure
   * draws it and the picture is copied, because a second WebGL context would stay for a still image.
   */
  spray(target: HTMLCanvasElement, spots: readonly Spot[]): void {
    this.prepare();
    this.sprays.set(target, spots);
    this.drawSpray(target, spots);
    // The canvas of the figure was borrowed. It is drawn again before the browser shows it.
    this.redraw();
  }

  removeSpray(target: HTMLCanvasElement): void {
    this.sprays.delete(target);
  }

  private drawSpray(target: HTMLCanvasElement, spots: readonly Spot[]): void {
    const width = target.clientWidth;
    const height = target.clientHeight;
    const pen = target.getContext("2d");
    if (width === 0 || height === 0 || !pen) {
      return;
    }
    const { shader, canvas } = this;
    const dpr = Math.min(window.devicePixelRatio || 1, MAX_DPR);
    target.width = Math.round(width * dpr);
    target.height = Math.round(height * dpr);
    const colors = this.readColors("amber");
    if (shader && canvas) {
      shader.resize(target.width, target.height, dpr);
      if (shader.draw({ ...colors, ...NO_FIGURE, spots })) {
        pen.drawImage(canvas, 0, 0);
        return;
      }
    }
    // Without WebGL the paint is smooth.
    const [r, g, b] = colors.body.map((c) => Math.round(c * 255));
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
    this.colors = null;
    for (const [target, spots] of this.sprays) {
      this.drawSpray(target, spots);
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
          this.ripples.push({ x: e.clientX, y: e.clientY, age: 0 });
        }
      },
      passive,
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
    } else if (!wanted && this.raf !== 0) {
      cancelAnimationFrame(this.raf);
      this.raf = 0;
    }
  }

  private readonly tick = (now: number): void => {
    this.raf = requestAnimationFrame(this.tick);
    const { pointer } = this;
    const settled =
      Math.abs(pointer.toOn - pointer.on) < 0.01 &&
      Math.hypot(pointer.toX - pointer.x, pointer.toY - pointer.y) < 1;
    const elapsed = now - this.lastFrame;
    if (!frameIsDue(elapsed, settled && this.ripples.length === 0)) {
      return;
    }
    this.lastFrame = now;
    const dt = Math.min(elapsed / 1000, 0.1);
    this.time += dt;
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
    const { host, figure, canvas, shader } = this;
    if (!host || !figure || !canvas) {
      return;
    }
    const { width, height } = host.getBoundingClientRect();
    // Hidden, as in the high contrast mode of Windows.
    if (width === 0 || height === 0) {
      return;
    }
    if (!shader) {
      this.paintWithoutWebgl(host, figure);
      return;
    }
    const dpr = Math.min(window.devicePixelRatio || 1, MAX_DPR);
    this.colors ??= this.readColors(figure.paint);
    host.parentElement?.style.setProperty(
      "--paper-grain",
      this.grain(shader, canvas, this.colors, dpr),
    );
    shader.resize(Math.round(width * dpr), Math.round(height * dpr), dpr);
    this.draw();
  }

  private place(host: HTMLElement, box: DOMRect, figure: Figure): Place {
    for (const [slot, align] of this.slots) {
      if (host.parentElement?.contains(slot) && slot.offsetHeight > 0) {
        return placeInSlot(slot.getBoundingClientRect(), box, align);
      }
    }
    return placeInCorner(figure, box.width);
  }

  private draw(): void {
    const { host, figure, shader, colors, pointer } = this;
    if (!host || !figure || !shader || !colors) {
      return;
    }
    const box = host.getBoundingClientRect();
    if (box.width === 0) {
      return;
    }
    const { moves } = this;
    const toShader = (x: number, y: number): [number, number] => [
      (x - box.left - box.width / 2) / box.width,
      -(y - box.top - box.height / 2) / box.width,
    ];
    const [x, y] = toShader(pointer.x, pointer.y);
    shader.draw({
      ...colors,
      time: moves ? this.time : STILL_TIME,
      shape: toShape(
        figure.shape,
        this.place(host, box, figure),
        box.width,
        box.height,
      ),
      pointer: { x, y, on: moves ? pointer.on : 0 },
      ripples: moves
        ? this.ripples.map((r) => [...toShader(r.x, r.y), r.age])
        : [],
    });
  }

  /**
   * The canvas covers one window, and a page can be many. Under it the same paper goes on as a tile,
   * drawn by the same shader with the figure out of sight, so there is no seam to see. A canvas as
   * tall as the page would redraw all of it 30 times a second.
   */
  private grain(
    shader: Shader,
    canvas: HTMLCanvasElement,
    colors: Colors,
    dpr: number,
  ): string {
    const key = JSON.stringify([colors, dpr]);
    const known = this.tiles.get(key);
    if (known) {
      return known;
    }
    const size = Math.round(TILE_PX * dpr);
    shader.resize(size, size, dpr);
    shader.draw({ ...colors, ...NO_FIGURE });
    const tile = `url("${canvas.toDataURL()}") 0 0 / ${size / dpr}px`;
    this.tiles.set(key, tile);
    return tile;
  }

  private readColors(paint: FigurePaint): Colors {
    const style = getComputedStyle(document.documentElement);
    const read = (name: string, fallback: Rgb) =>
      hexToRgb(style.getPropertyValue(name), fallback);
    return {
      ground: read("--color-paper", [0.965, 0.937, 0.89]),
      body: read(`--paint-${paint}`, [0.93, 0.68, 0.29]),
      light: read(`--paint-${paint}-light`, [0.97, 0.84, 0.55]),
    };
  }

  /** A soft spot in the same place, so the screen is not bare. */
  private paintWithoutWebgl(host: HTMLElement, figure: Figure): void {
    const place = this.place(host, host.getBoundingClientRect(), figure);
    const radius = Math.round(place.size * 0.65);
    host.style.background = `radial-gradient(circle ${radius}px at ${place.x * 100}% ${place.y}px, var(--paint-${figure.paint}-light), var(--paint-${figure.paint}) 45%, transparent)`;
  }
}

export const paper = new Paper();
