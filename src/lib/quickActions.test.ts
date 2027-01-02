import { describe, expect, it } from "vitest";
import { BUILT_IN_ACTIONS, parseCustomActions } from "./quickActions";

describe("BUILT_IN_ACTIONS", () => {
  it("has unique IDs, labels, and non-empty prompts", () => {
    const ids = new Set(BUILT_IN_ACTIONS.map((a) => a.id));
    expect(ids.size).toBe(BUILT_IN_ACTIONS.length);
    for (const action of BUILT_IN_ACTIONS) {
      expect(action.label.trim().length).toBeGreaterThan(0);
      expect(action.prompt.trim().length).toBeGreaterThan(0);
    }
  });
});

describe("parseCustomActions", () => {
  it("keeps only well-formed action objects", () => {
    const raw = JSON.stringify([
      { id: "c1", label: "Write tests", prompt: "Write unit tests." },
      { id: "bad", label: "Missing prompt" },
      null,
    ]);
    expect(parseCustomActions(raw)).toEqual([
      { id: "c1", label: "Write tests", prompt: "Write unit tests." },
    ]);
  });

  it("returns empty array for null, invalid JSON, or non-arrays", () => {
    expect(parseCustomActions(null)).toEqual([]);
    expect(parseCustomActions("{broken")).toEqual([]);
    expect(parseCustomActions('{"id":"x"}')).toEqual([]);
  });
});
