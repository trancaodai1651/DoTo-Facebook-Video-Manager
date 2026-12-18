import { describe, it, expect } from "vitest";
import { range, targets, pick } from "./lib";
describe("selection", () => {
  it("filters define scope if none checked", () =>
    expect(targets([], 200)).toBe(200));
  it("one checked", () => expect(targets(["42"], 200)).toBe(1));
  it("cross page and hidden picks", () =>
    expect(targets(pick(["42"], ["42", "80"], true), 0)).toBe(2));
  it("uncheck", () => expect(pick(["1", "2"], ["2"], false)).toEqual(["1"]));
});
describe("Vietnam date boundaries", () => {
  const time = Date.parse("2026-12-17T17:00:00Z");
  it("today", () =>
    expect(range(0, time)).toEqual(["2026-12-18", "2026-12-18"]));
  it("yesterday", () =>
    expect(range(1, time)).toEqual(["2026-12-17", "2026-12-17"]));
  it("7 days", () =>
    expect(range(2, time)).toEqual(["2026-12-12", "2026-12-18"]));
  it("all", () => expect(range(8, time)).toEqual(["", ""]));
});
