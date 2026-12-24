import { sameFigure, type Figure } from "./scene";

/** How long one figure takes to flow into the next, in seconds. */
export const FLOW_SECONDS = 1.1;
/** How much faster it goes when another one already waits. */
const HURRY = 3;

/**
 * Which figure is on the paper, and which one it is turning into. Null is bare paper.
 *
 * A figure that is asked for in the middle of a flow waits for its end, and the flow hurries. A new
 * start from the middle would show as a jump, and a pointer that runs over the rows of Home asks for
 * several figures in a second. Only the last one asked for is kept.
 */
export class FigureFlow {
  private from: Figure | null = null;
  private to: Figure | null = null;
  private waiting: { figure: Figure | null } | null = null;
  /** From 0 to 1. */
  private done = 1;

  get running(): boolean {
    return this.done < 1;
  }

  /** The figure that will stay, for the colour of the light. */
  get last(): Figure | null {
    return this.waiting ? this.waiting.figure : this.to;
  }

  /** What to draw now. `mix` goes from 0 to 1, slowly at both ends. */
  get now(): { from: Figure | null; to: Figure | null; mix: number } {
    const { from, to, done } = this;
    return { from, to, mix: done * done * (3 - 2 * done) };
  }

  show(figure: Figure | null): void {
    if (this.running) {
      if (sameFigure(figure, this.to)) {
        this.to = figure;
        this.waiting = null;
      } else {
        this.waiting = { figure };
      }
    } else if (sameFigure(figure, this.to)) {
      this.to = figure;
    } else {
      this.start(figure);
    }
  }

  /** Shows a figure at once, or the last one asked for. */
  finish(figure: Figure | null = this.last): void {
    this.from = figure;
    this.to = figure;
    this.waiting = null;
    this.done = 1;
  }

  step(seconds: number): void {
    if (!this.running) {
      return;
    }
    const speed = this.waiting ? HURRY : 1;
    this.done = Math.min(1, this.done + (seconds / FLOW_SECONDS) * speed);
    if (this.done === 1 && this.waiting) {
      this.start(this.waiting.figure);
    }
  }

  private start(figure: Figure | null): void {
    this.from = this.to;
    this.to = figure;
    this.waiting = null;
    this.done = 0;
  }
}
