const held = new Set<string>();

window.addEventListener("keydown", (event) => {
  held.add(event.code);
  if (event.ctrlKey && event.key === "s") {
    event.preventDefault();
    void save({ force: event.shiftKey });
  }
});
window.addEventListener("keyup", ({ code }) => held.delete(code));
