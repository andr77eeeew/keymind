describe("formatTime", () => {
  it.each([
    [0, "00:00"],
    [61_500, "01:01"],
    [3_600_000, "60:00"],
  ])("formats %i ms as %s", (ms, expected) => {
    expect(formatTime(ms)).toBe(expected);
  });

  it("rejects a negative time", () => {
    expect(() => formatTime(-1)).toThrow(/negative/);
  });
});
