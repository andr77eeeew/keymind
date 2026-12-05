import type { SymbolSet } from "./types";

/**
 * The sets of the Symbols mode, in the order of the setup screen. The symbols mirror
 * `journal::event::SymbolSet::symbols`, and a test checks the two stay the same.
 */
export const SYMBOL_SETS: readonly {
  id: SymbolSet;
  label: string;
  /** How a line about a session names the set. */
  name: string;
  symbols: string;
}[] = [
  {
    id: "all",
    label: "All",
    name: "all symbols",
    symbols: "()[]{}<>+-*/=!&|%^~.,;:'\"?`@#$_\\0123456789",
  },
  { id: "brackets", label: "Brackets", name: "brackets", symbols: "()[]{}<>" },
  {
    id: "operators",
    label: "Operators",
    name: "operators",
    symbols: "+-*/=<>!&|%^~",
  },
  {
    id: "punctuation",
    label: "Punctuation",
    name: "punctuation",
    symbols: ".,;:'\"?`@#$_\\",
  },
  { id: "digits", label: "Digits", name: "digits", symbols: "0123456789" },
  {
    id: "shift",
    label: "Shift",
    name: "Shift symbols",
    symbols: '!@#$%^&*()_+{}|:"<>?~',
  },
];

function setOf(set: SymbolSet) {
  return SYMBOL_SETS.find((entry) => entry.id === set);
}

/** A set this version does not know reads as symbols in general. */
export function setLabel(set: SymbolSet): string {
  return setOf(set)?.label ?? "Symbols";
}

/** "25 pieces with brackets", or "60 seconds with brackets". */
export function symbolsLine(
  set: SymbolSet,
  count?: number,
  seconds?: number,
): string {
  const name = setOf(set)?.name ?? "symbols";
  return seconds !== undefined
    ? `${seconds} seconds with ${name}`
    : `${count ?? 0} pieces with ${name}`;
}
