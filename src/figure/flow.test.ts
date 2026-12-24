import { describe, expect, it } from "vitest";
import { FigureFlow, FLOW_SECONDS } from "./flow";
import type { Figure } from "./scene";

const SPHERE: Figure = { shape: "sphere", paint: "amber" };
const HALO: Figure = { shape: "halo", paint: "lilac" };
const FAN: Figure = { shape: "fan", paint: "blue" };

function resting(figure: Figure | null): FigureFlow {
  const flow = new FigureFlow();
  flow.finish(figure);
  return flow;
}

describe("FigureFlow", () => {
  it("flows from one figure into the next, slowly at both ends", () => {
    const flow = resting(SPHERE);
    flow.show(HALO);
    expect(flow.now).toEqual({ from: SPHERE, to: HALO, mix: 0 });
    flow.step(FLOW_SECONDS / 10);
    expect(flow.now.mix).toBeCloseTo(0.028);
    flow.step(FLOW_SECONDS * 0.4);
    expect(flow.now.mix).toBeCloseTo(0.5);
    flow.step(FLOW_SECONDS);
    expect(flow.running).toBe(false);
    expect(flow.now.to).toBe(HALO);
  });

  it("starts from bare paper", () => {
    const flow = new FigureFlow();
    flow.show(SPHERE);
    expect(flow.now.from).toBeNull();
    expect(flow.running).toBe(true);
  });

  it("does nothing for the figure that is already there", () => {
    const flow = resting(SPHERE);
    flow.show({ ...SPHERE });
    expect(flow.running).toBe(false);
  });

  it("lets sheets land without a flow, and flows into another number of them", () => {
    const fan = (total: number, landed: number): Figure => ({
      ...FAN,
      sheets: { total, landed },
    });
    const flow = resting(fan(3, 0));
    flow.show(fan(3, 1));
    expect(flow.running).toBe(false);
    expect(flow.last?.sheets?.landed).toBe(1);
    flow.show(fan(5, 1));
    expect(flow.running).toBe(true);
  });

  it("finishes a flow before the next one and goes faster", () => {
    const flow = resting(SPHERE);
    flow.show(HALO);
    flow.step(FLOW_SECONDS / 2);
    flow.show(FAN);
    expect(flow.now.to).toBe(HALO);
    expect(flow.last).toBe(FAN);
    // Half of the way is left, at three times the speed.
    flow.step(FLOW_SECONDS / 6 + 0.001);
    expect(flow.now).toEqual({ from: HALO, to: FAN, mix: 0 });
  });

  it("keeps only the last figure asked for", () => {
    const flow = resting(SPHERE);
    flow.show(HALO);
    flow.step(0.1);
    flow.show(FAN);
    flow.show(SPHERE);
    flow.step(FLOW_SECONDS);
    expect(flow.now.to).toBe(SPHERE);
  });

  it("forgets a figure in between when the pointer comes back", () => {
    const flow = resting(SPHERE);
    flow.show(HALO);
    flow.step(0.1);
    flow.show(FAN);
    flow.show(HALO);
    flow.step(FLOW_SECONDS);
    expect(flow.running).toBe(false);
    expect(flow.now.to).toBe(HALO);
  });

  it("jumps to the last figure when nothing may move", () => {
    const flow = resting(SPHERE);
    flow.show(HALO);
    flow.show(FAN);
    flow.finish();
    expect(flow.running).toBe(false);
    expect(flow.now.to).toBe(FAN);
  });
});
