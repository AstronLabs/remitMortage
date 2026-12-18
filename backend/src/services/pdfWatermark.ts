// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Visible watermark for sensitive PDF exports (issue #1182).
 *
 * Every page of a sensitive export carries a small line naming the admin who
 * requested it and when, so a copy found somewhere it should not be can be
 * traced back to its source. Routine exports are never watermarked.
 */

import type PDFDocument from "pdfkit";

type Doc = InstanceType<typeof PDFDocument>;

/** What kind of PDF is being produced; decides whether it is sensitive. */
export type PdfExportKind = "verification_report" | "applicant_file";

/** Kinds that hold an applicant's personal or financial file and are watermarked. */
export const SENSITIVE_PDF_EXPORT_KINDS: ReadonlySet<PdfExportKind> = new Set<PdfExportKind>([
  "applicant_file",
]);

export interface PdfExportRequester {
  /** Identifier of the admin who requested the export (wallet address). */
  adminId: string;
  exportedAt: Date;
}

export function isSensitivePdfExport(kind: PdfExportKind | undefined): boolean {
  return kind !== undefined && SENSITIVE_PDF_EXPORT_KINDS.has(kind);
}

export function watermarkText(requester: PdfExportRequester): string {
  return `Exported by ${requester.adminId} on ${requester.exportedAt.toISOString()}`;
}

/** Distance of the watermark baseline from the bottom edge, inside the page margin. */
const BOTTOM_OFFSET = 22;

function stampPage(doc: Doc, text: string): void {
  const { x, y } = doc;
  const margins = doc.page.margins;
  const savedBottom = margins.bottom;
  // Text below the bottom margin would make pdfkit start a new page.
  margins.bottom = 0;
  doc.save();
  doc
    .fillColor("#94a3b8")
    .fillOpacity(0.7)
    .font("Helvetica")
    .fontSize(7)
    .text(text, 0, doc.page.height - BOTTOM_OFFSET, {
      width: doc.page.width,
      align: "center",
      lineBreak: false,
    });
  doc.restore();
  margins.bottom = savedBottom;
  doc.x = x;
  doc.y = y;
}

/**
 * Stamps the current page and every page added afterwards. Call once, right
 * after the document is created.
 */
export function applyPdfWatermark(doc: Doc, requester: PdfExportRequester): void {
  const text = watermarkText(requester);
  stampPage(doc, text);
  doc.on("pageAdded", () => stampPage(doc, text));
}

/**
 * Watermarks the document only when its export kind is sensitive. Returns
 * whether a watermark was applied.
 */
export function watermarkIfSensitive(
  doc: Doc,
  kind: PdfExportKind | undefined,
  requester: PdfExportRequester | undefined
): boolean {
  if (!isSensitivePdfExport(kind) || !requester) return false;
  applyPdfWatermark(doc, requester);
  return true;
}
