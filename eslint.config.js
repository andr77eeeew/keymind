import js from "@eslint/js";
import prettier from "eslint-config-prettier";
import vue from "eslint-plugin-vue";
import tseslint from "typescript-eslint";

export default tseslint.config(
  {
    ignores: [
      // Checkouts of other branches, each with its own lint run.
      ".claude/",
      "dist/",
      "coverage/",
      "src-tauri/target/",
      "src-tauri/gen/",
      "design/",
      "tools/content/.venv/",
      // Snippets to type, not code that runs.
      "content/",
    ],
  },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  ...vue.configs["flat/recommended"],
  {
    files: ["**/*.vue"],
    languageOptions: {
      parserOptions: { parser: tseslint.parser },
    },
    // The type checker covers undefined names, and this rule does not know DOM types.
    rules: { "no-undef": "off" },
  },
  // Node scripts: the same reason, for Node globals.
  {
    files: ["scripts/**/*.mjs"],
    rules: { "no-undef": "off" },
  },
  // Must stay last: turns off every style rule that Prettier owns.
  prettier,
);
