import { onBeforeUnmount, ref, type Ref } from "vue";
import type { Mode } from "../typing/types";

/** A pointer on its way across a list must not wake every row. */
const REST_MS = 90;

/** The mode whose row has the pointer or the focus, so the figure can show it. */
export function useModePreview(): {
  pointed: Ref<Mode | null>;
  point: (mode: Mode | null) => void;
} {
  const pointed = ref<Mode | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;

  function point(mode: Mode | null): void {
    clearTimeout(timer);
    timer = setTimeout(() => {
      pointed.value = mode;
    }, REST_MS);
  }

  onBeforeUnmount(() => clearTimeout(timer));
  return { pointed, point };
}
