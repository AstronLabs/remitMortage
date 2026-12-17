// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Maps a reviewer's freeform rejection message to a short, concrete example
 * of what's needed, for the common rejection reasons that have a clear fix
 * (#1215). A message that doesn't match any documented category still shows
 * its own specific text via `rejectionReason` — this only adds the example
 * on top when one applies.
 */
export interface DocumentRejectionGuidance {
  /** Short label for the documented category, for tests and debugging. */
  category: string;
  /** Matches if the reviewer's message contains any of these (case-insensitive). */
  keywords: string[];
  /** A short, concrete example of what's needed to fix this specific problem. */
  example: string;
}

export const DOCUMENT_REJECTION_GUIDANCE: DocumentRejectionGuidance[] = [
  {
    category: "blurry_or_illegible",
    keywords: ["blurry", "out of focus", "illegible", "unreadable"],
    example:
      "Example: hold the camera steady in good light so every line of text is sharp and readable.",
  },
  {
    category: "cut_off_or_cropped",
    keywords: ["cut off", "cut-off", "cropped", "edge is missing", "corner is missing"],
    example:
      "Example: keep all four corners and edges of the document inside the frame before capturing.",
  },
  {
    category: "expired",
    keywords: ["expired", "expiry", "out of date", "out-of-date"],
    example:
      "Example: upload a document that has not passed its expiration date.",
  },
  {
    category: "name_mismatch",
    keywords: ["name", "mismatch", "doesn't match", "does not match"],
    example:
      "Example: the name on the document must exactly match the name on your application.",
  },
  {
    category: "wrong_document_type",
    keywords: ["wrong document", "incorrect document", "wrong type", "not the requested document"],
    example:
      "Example: upload the specific document type requested for this item, not a substitute.",
  },
];

/**
 * Returns the short example for a rejection reason, if it matches one of
 * the documented categories above. Returns `undefined` for a reason with no
 * clear, documented fix — the raw reason still displays on its own.
 */
export function getRejectionExample(reviewMessage: string | undefined): string | undefined {
  if (!reviewMessage) return undefined;
  const normalized = reviewMessage.toLowerCase();
  const match = DOCUMENT_REJECTION_GUIDANCE.find((guidance) =>
    guidance.keywords.some((keyword) => normalized.includes(keyword))
  );
  return match?.example;
}
