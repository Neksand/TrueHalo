import { describe, expect, it } from "vitest";
import { formatHotkey } from "./hotkeys";

describe("formatHotkey", () => {
  it("strips Digit and Key prefixes and formats modifiers", () => {
    const region = formatHotkey("Alt+Shift+Digit2");
    expect(region).toContain("2");
    expect(region).not.toContain("Digit");

    const letter = formatHotkey("Control+KeyK");
    expect(letter).toContain("K");
    expect(letter).not.toContain("Key");

    const compact = formatHotkey("Alt+Shift+Digit3", true);
    expect(compact).toContain("3");
    expect(compact).not.toContain(" ");
  });
});
