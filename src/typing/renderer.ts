import { codeKinds } from "./code";
import { DONE, ERROR, FIXED, type TypingEngine } from "./engine";

/** What the session needs from a text view. */
export interface TextView {
  /** Repaints from the old cursor position to the new one, which covers every state change. */
  moveCursor(cursor: number): void;
  /** Moves the ghost's marker, repainting its old and new position. */
  moveGhost(pos: number): void;
  dispose(): void;
}

export interface TextViewOptions {
  /** Blind mode: typed characters all look done, and errors are not marked until the end. */
  blind?: boolean;
  /** Lines end where the text says, with indents and line ends drawn (ADR-0015). */
  code?: boolean;
}

const CHUNK = 512;
/** Code is short and its window is tall, so a whole snippet is in the DOM from the start. */
const CODE_CHUNK = 2048;
/** Past this, a text has no usable break, and a chunk is cut wherever it stands. */
const CHUNK_LIMIT = 2048;
const LOOKAHEAD = 256;
/** A longer word could not fit on one line, so it is allowed to break. */
const MAX_NOWRAP_WORD = 40;

/** The line the cursor rests on, from 0. Code is read by blocks, so more of it stays above. */
const REST_LINE = 1;
const CODE_REST_LINE = 4;

/** Characters that no glyph shows, as the error mark draws them. */
const SHOWN_AS: Record<string, string> = { "\n": "↵", "\t": "⇥" };

/** Where the chunk starting at `start` should end: at a space, so words stay whole. */
export function chunkEnd(text: string, start: number): number {
  return cutAfter(text, start, CHUNK, CHUNK_LIMIT, " ");
}

/** Code is cut at a line end, so a line never wraps differently in the next chunk. */
export function codeChunkEnd(text: string, start: number): number {
  return cutAfter(text, start, CODE_CHUNK, CODE_CHUNK + CHUNK_LIMIT, "\n");
}

function cutAfter(
  text: string,
  start: number,
  size: number,
  limit: number,
  separator: string,
): number {
  const wanted = start + size;
  if (wanted >= text.length) {
    return text.length;
  }
  const at = text.indexOf(separator, wanted);
  if (at < 0 || at >= start + limit) {
    return Math.min(start + limit, text.length);
  }
  return at + 1;
}

/**
 * Shows a small window of the text, so a key press costs the same on any length.
 *
 * - Only about two chunks of characters exist in the DOM. Everything else is in the engine.
 * - The typing font is proportional, so line breaks are measured instead of computed. Measuring
 *   happens once per chunk, outside the key handler. A press only reads the stored line.
 * - A press touches two nodes and one transform, and reads nothing from the DOM. In code it also
 *   touches the few characters the cursor jumped over.
 */
export class TextRenderer implements TextView {
  private readonly engine: TypingEngine;
  private readonly stream: HTMLElement;
  private readonly observer: ResizeObserver | null;
  private readonly lineHeight: () => number;

  private start = 0;
  private end = 0;
  private spans: HTMLElement[] = [];
  /** The line of each window position, counted from the top of the text. */
  private lines: number[] = [];
  private cursor = 0;
  private shiftedLines = -1;
  /** The characters of the line that has just left the window. */
  private left: HTMLElement[] = [];
  private cachedLineHeight = 0;
  private maintenance: ReturnType<typeof setTimeout> | null = null;
  private width = 0;
  private disposed = false;
  private readonly windowEl: HTMLElement;
  private readonly blind: boolean;
  private readonly code: boolean;
  /** How each character of code is drawn. Empty for plain text. */
  private readonly kinds: string[];
  private readonly chunk: number;
  /** Lines the window shows, known once it has been fitted. */
  private visibleLines = 0;
  /** The ghost's position, or -1 without a ghost. */
  private ghost = -1;

  constructor(
    windowEl: HTMLElement,
    stream: HTMLElement,
    engine: TypingEngine,
    options: TextViewOptions = {},
  ) {
    this.engine = engine;
    this.blind = options.blind ?? false;
    this.code = options.code ?? false;
    this.kinds = this.code ? codeKinds(engine.text) : [];
    this.chunk = this.code ? CODE_CHUNK : CHUNK;
    this.stream = stream;
    this.windowEl = windowEl;
    this.cursor = engine.cursor;
    this.lineHeight = () => {
      if (this.cachedLineHeight === 0) {
        this.cachedLineHeight =
          parseFloat(getComputedStyle(windowEl).lineHeight) || 1;
      }
      return this.cachedLineHeight;
    };
    this.mount(this.cursor);

    this.observer =
      typeof ResizeObserver === "undefined"
        ? null
        : new ResizeObserver((entries) => {
            const width = entries[0]?.contentRect.width ?? 0;
            // The first report only tells the width that the mount has already measured.
            if (this.width !== 0 && width !== this.width) {
              this.cachedLineHeight = 0;
              this.mount(this.cursor);
            } else if (this.code && this.width !== 0) {
              // The window of code has fewer lines on a low screen.
              this.fitShortText();
              this.scrollToCursor();
            }
            this.width = width;
          });
    this.observer?.observe(windowEl);
  }

  dispose(): void {
    this.disposed = true;
    this.observer?.disconnect();
    if (this.maintenance !== null) {
      clearTimeout(this.maintenance);
    }
    this.stream.replaceChildren();
  }

  moveCursor(cursor: number): void {
    const previous = this.cursor;
    this.cursor = cursor;

    if (cursor < this.start) {
      // Backspace went past what is in the DOM. Rare, and the user sees the result at once.
      this.mount(cursor);
      return;
    }
    const last = Math.max(previous, cursor);
    for (let pos = Math.min(previous, cursor); pos <= last; pos += 1) {
      const span = this.spans[pos - this.start];
      if (span) {
        this.applyClass(span, pos);
      }
    }
    this.scrollToCursor();
    this.scheduleMaintenance();
  }

  moveGhost(pos: number): void {
    const previous = this.ghost;
    if (previous === pos) {
      return;
    }
    this.ghost = pos;
    for (const at of [previous, pos]) {
      const span = this.spans[at - this.start];
      if (at >= 0 && span) {
        this.applyClass(span, at);
      }
    }
  }

  /** Replaces everything with chunks around `pos`. */
  private mount(pos: number): void {
    const start = this.lineSafeStart(pos);
    this.start = start;
    this.end = start;
    this.spans = [];
    this.lines = [];
    this.shiftedLines = -1;
    this.left = [];
    this.stream.replaceChildren();
    this.appendChunk();
    while (this.end < this.engine.text.length && this.end < pos + this.chunk) {
      this.appendChunk();
    }
    this.fitShortText();
    this.scrollToCursor();
  }

  /**
   * A text shorter than the window gets a window of its own height, once for each layout, so
   * nothing moves while typing. It only runs when the whole text is in the DOM.
   */
  private fitShortText(): void {
    const style = this.windowEl.style;
    style.removeProperty("--lines");
    const full = Number(
      getComputedStyle(this.windowEl).getPropertyValue("--lines"),
    );
    this.visibleLines = full;
    if (this.start !== 0 || this.end < this.engine.text.length) {
      return;
    }
    const count = (this.lines[this.lines.length - 1] ?? 0) + 1;
    if (count < full) {
      style.setProperty("--lines", String(count));
      this.visibleLines = count;
    }
  }

  /**
   * A window must start at the start of a line, or the wrapping would differ from the first
   * layout. Before a measurement exists the only known line start is a space, which is good
   * enough: greedy wrapping settles within a line.
   */
  private lineSafeStart(pos: number): number {
    const wanted = Math.max(0, pos - this.chunk / 2);
    if (wanted === 0) {
      return 0;
    }
    if (this.code) {
      return this.engine.text.lastIndexOf("\n", wanted) + 1;
    }
    const space = this.engine.text.indexOf(" ", wanted);
    return space < 0 || space >= pos ? wanted : space + 1;
  }

  private appendChunk(): void {
    const { text } = this.engine;
    const from = this.end;
    if (this.code) {
      this.appendCode(from, codeChunkEnd(text, from));
      return;
    }
    const to = chunkEnd(text, from);
    const fragment = document.createDocumentFragment();
    let word: HTMLElement | null = null;
    let insideLongWord = false;
    const added: HTMLElement[] = [];

    for (let pos = from; pos < to; pos += 1) {
      const c = text[pos];
      const span = document.createElement("span");
      span.textContent = c;
      this.applyClass(span, pos);
      added.push(span);

      if (c === " ") {
        word = null;
        insideLongWord = false;
        fragment.append(span);
      } else {
        if (word === null && !insideLongWord) {
          if (this.wordFits(pos, to)) {
            word = document.createElement("span");
            word.className = "w";
            fragment.append(word);
          } else {
            insideLongWord = true;
          }
        }
        (word ?? fragment).append(span);
      }
    }
    this.stream.append(fragment);
    this.spans.push(...added);
    this.end = to;
    this.measure(added);
  }

  /**
   * Code keeps its own lines, and a line too long for the window wraps. The line end is a glyph of
   * its own, followed by the real one, so the cursor has something to stand on.
   */
  private appendCode(from: number, to: number): void {
    const { text } = this.engine;
    const fragment = document.createDocumentFragment();
    const added: HTMLElement[] = [];
    for (let pos = from; pos < to; pos += 1) {
      const c = text[pos];
      const span = document.createElement("span");
      span.textContent = c === "\n" ? SHOWN_AS[c] : c;
      this.applyClass(span, pos);
      added.push(span);
      fragment.append(span);
      if (c === "\n") {
        fragment.append("\n");
      }
    }
    this.stream.append(fragment);
    this.spans.push(...added);
    this.end = to;
    this.measure(added);
  }

  private wordFits(pos: number, limit: number): boolean {
    const { text } = this.engine;
    for (let i = pos; i < limit && i < pos + MAX_NOWRAP_WORD; i += 1) {
      if (text[i] === " ") {
        return true;
      }
    }
    return pos + MAX_NOWRAP_WORD >= limit;
  }

  /** Reads line positions in one pass, so the layout runs once. */
  private measure(added: HTMLElement[]): void {
    if (this.spans.length === 0) {
      return;
    }
    const height = this.lineHeight();
    const anchor = this.spans[0];
    const anchorTop = anchor.offsetTop;
    const anchorLine = this.lines[0] ?? 0;
    for (const span of added) {
      this.lines.push(
        anchorLine + Math.round((span.offsetTop - anchorTop) / height),
      );
    }
  }

  private scrollToCursor(): void {
    if (this.lines.length === 0) {
      return;
    }
    const index = Math.min(this.cursor - this.start, this.lines.length - 1);
    const line = this.lines[index] - this.lines[0];
    let shift: number;
    if (this.code) {
      shift = line - CODE_REST_LINE;
      if (this.end >= this.engine.text.length) {
        // The last line stops at the bottom, so the window never shows empty lines under it.
        const count = this.lines[this.lines.length - 1] - this.lines[0] + 1;
        shift = Math.min(shift, count - this.visibleLines);
      }
    } else {
      // The line above the cursor stays readable.
      shift = line - REST_LINE;
    }
    shift = Math.max(0, shift);
    if (shift !== this.shiftedLines) {
      this.shiftedLines = shift;
      this.stream.style.transform = `translateY(${-shift * this.lineHeight()}px)`;
      this.hideLineAbove(index, shift);
    }
  }

  /**
   * The window shows a little of the room above it, for the label of a wrong key on its first line.
   * The tails and marks of the line before reach into the same room, so that line is hidden. It
   * happens once a line, and visibility needs no layout.
   */
  private hideLineAbove(from: number, shift: number): void {
    for (const span of this.left) {
      span.style.visibility = "";
    }
    this.left = [];
    const above = this.lines[0] + shift - 1;
    for (let i = from; i >= 0 && this.lines[i] >= above; i -= 1) {
      if (this.lines[i] === above) {
        this.spans[i].style.visibility = "hidden";
        this.left.push(this.spans[i]);
      }
    }
  }

  private scheduleMaintenance(): void {
    if (this.maintenance !== null) {
      return;
    }
    const needsMore =
      this.cursor + LOOKAHEAD > this.end && this.end < this.engine.text.length;
    const hasExcess = this.cursor - this.start > this.chunk * 2;
    if (needsMore || hasExcess) {
      this.maintenance = setTimeout(() => {
        this.maintenance = null;
        if (!this.disposed) {
          this.maintain();
        }
      }, 0);
    }
  }

  /** Adds text ahead and removes text behind, in its own task. */
  private maintain(): void {
    if (
      this.cursor + LOOKAHEAD > this.end &&
      this.end < this.engine.text.length
    ) {
      this.appendChunk();
    }
    if (this.cursor - this.start > this.chunk * 2) {
      this.trimBehind();
    }
  }

  private trimBehind(): void {
    // Keep some text behind for Backspace, and cut at a line start so nothing re-wraps.
    let index = this.cursor - this.start - this.chunk;
    while (index > 0 && this.lines[index] === this.lines[index - 1]) {
      index += 1;
    }
    if (index <= 0 || index >= this.spans.length) {
      return;
    }
    const first = this.spans[index];
    const top =
      first.parentElement === this.stream ? first : first.parentElement;
    while (this.stream.firstChild && this.stream.firstChild !== top) {
      this.stream.firstChild.remove();
    }
    // A very long word can hold a line start inside it.
    while (top && top !== first && top.firstChild && top.firstChild !== first) {
      top.firstChild.remove();
    }
    this.spans = this.spans.slice(index);
    this.lines = this.lines.slice(index);
    this.start += index;

    // The removed lines and the smaller shift cancel out, so nothing should animate.
    this.stream.style.transition = "none";
    this.scrollToCursor();
    requestAnimationFrame(() => {
      this.stream.style.transition = "";
    });
  }

  private applyClass(span: HTMLElement, pos: number): void {
    let state = this.engine.stateAt(pos);
    if (this.blind && (state === ERROR || state === FIXED)) {
      state = DONE;
    }
    const atCursor = pos === this.cursor;
    let name = "c";
    if (state === ERROR) {
      name = "c err";
      const typed = this.engine.wrongCharAt(pos) ?? "";
      span.dataset.typed = SHOWN_AS[typed] ?? typed;
    } else {
      if (span.dataset.typed !== undefined) {
        delete span.dataset.typed;
      }
      if (atCursor) {
        name = "c cur";
      } else if (state === DONE) {
        name = "c done";
      } else if (state === FIXED) {
        name = "c fixed";
      }
    }
    if (pos === this.ghost) {
      name += " ghost";
    }
    if (this.kinds[pos]) {
      name += ` ${this.kinds[pos]}`;
    }
    if (span.className !== name) {
      span.className = name;
    }
  }
}
