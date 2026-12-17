// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Mapping from a reviewer's rejection message to a short example of what's
 * needed, for documented rejection categories with a clear fix (#1215).
 */

import {
  DOCUMENT_REJECTION_GUIDANCE,
  getRejectionExample,
} from "../documentRejectionGuidance";

describe("getRejectionExample", () => {
  it.each([
    ["Photo is too blurry to read", "blurry_or_illegible"],
    ["The document is out of focus", "blurry_or_illegible"],
    ["Bottom edge is cut off", "cut_off_or_cropped"],
    ["Image is cropped", "cut_off_or_cropped"],
    ["This ID expired last month", "expired"],
    ["Document is out of date", "expired"],
    ["Name on the document doesn't match your application", "name_mismatch"],
    ["This is the wrong document for this item", "wrong_document_type"],
  ])("maps %j to the %s category's example", (message, category) => {
    const expected = DOCUMENT_REJECTION_GUIDANCE.find((g) => g.category === category);
    expect(expected).toBeDefined();
    expect(getRejectionExample(message)).toBe(expected?.example);
  });

  it("matches case-insensitively", () => {
    expect(getRejectionExample("BLURRY PHOTO")).toBe(getRejectionExample("blurry photo"));
  });

  it("returns undefined for a reason with no documented category", () => {
    expect(getRejectionExample("Please provide additional supporting paperwork.")).toBeUndefined();
  });

  it("returns undefined when there is no message at all", () => {
    expect(getRejectionExample(undefined)).toBeUndefined();
  });

  it("documents every category with at least one keyword and a non-empty example", () => {
    for (const guidance of DOCUMENT_REJECTION_GUIDANCE) {
      expect(guidance.keywords.length).toBeGreaterThan(0);
      expect(guidance.example.trim().length).toBeGreaterThan(0);
    }
  });
});
