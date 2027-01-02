import { describe, expect, it } from "vitest";
import { parseProfiles, profileContextText } from "./profiles";
import { estimateProfileTokens } from "./types";

describe("parseProfiles", () => {
  it("parses valid profiles and filters malformed entries", () => {
    const raw = JSON.stringify([
      {
        id: "p1",
        name: "Rust",
        system: "Explain ownership concisely.",
        files: [
          { name: "notes.md", content: "Borrow checker rules" },
          { name: 123, content: "bad" },
        ],
        unlimited: true,
        createdAt: 1000,
      },
      { id: 42, name: "Broken" },
    ]);

    const profiles = parseProfiles(raw);
    expect(profiles).toHaveLength(1);
    expect(profiles[0]).toEqual({
      id: "p1",
      name: "Rust",
      system: "Explain ownership concisely.",
      files: [{ name: "notes.md", content: "Borrow checker rules" }],
      unlimited: true,
      createdAt: 1000,
    });
  });

  it("truncates oversized names and handles invalid JSON", () => {
    const raw = JSON.stringify([
      {
        id: "p2",
        name: "a".repeat(80),
        system: "",
        files: [{ name: "f".repeat(200), content: "ok" }],
      },
    ]);
    const [profile] = parseProfiles(raw);
    expect(profile.name).toHaveLength(48);
    expect(profile.files[0].name).toHaveLength(128);
    expect(profile.unlimited).toBe(false);

    expect(parseProfiles(null)).toEqual([]);
    expect(parseProfiles("not-json")).toEqual([]);
    expect(parseProfiles("{}")).toEqual([]);
  });
});

describe("profileContextText", () => {
  it("joins system instructions and labeled file sections", () => {
    const text = profileContextText({
      id: "p1",
      name: "Docs",
      system: "Cite the docs.",
      files: [
        { name: "api.md", content: "GET /health" },
        { name: "faq.txt", content: "No telemetry." },
      ],
      unlimited: false,
      createdAt: 0,
    });

    expect(text).toBe(
      "Cite the docs.\n\n--- api.md ---\nGET /health\n\n--- faq.txt ---\nNo telemetry.",
    );
  });
});

describe("estimateProfileTokens", () => {
  it("estimates roughly four characters per token across system and files", () => {
    expect(
      estimateProfileTokens({
        system: "12345678",
        files: [{ name: "a.txt", content: "12345" }],
      }),
    ).toBe(4);
  });
});
