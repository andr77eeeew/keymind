import { describe, expect, it } from "vitest";
import page from "../../index.html?raw";

const views = import.meta.glob<string>("./*.vue", {
  query: "?raw",
  import: "default",
  eager: true,
});
const idsOf = (source: string) =>
  [...source.matchAll(/\sid="([^"]+)"/g)].map((found) => found[1]);

/** The App section of Settings had the id of the root, so its link went to the top of the page. */
describe("ids", () => {
  it.each(Object.entries(views))("are used once in %s", (_, source) => {
    const ids = [...idsOf(page), ...idsOf(source)];
    expect(ids.filter((id, i) => ids.indexOf(id) !== i)).toEqual([]);
  });
});
