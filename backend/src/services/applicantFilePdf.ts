// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import PDFDocument from "pdfkit";
import { watermarkIfSensitive, type PdfExportRequester } from "./pdfWatermark.js";

export interface ApplicantFile {
  id: string;
  stellarAddress: string;
  verificationStatus: string;
  creditScore: number | null;
  loanApplications: Array<{ id: string; principal: number; status: string; createdAt: Date }>;
}

/**
 * Streams an applicant's full file as a PDF for staff. This is a sensitive
 * export, so every page carries the requesting admin's watermark (issue #1182).
 */
export function streamApplicantFilePdf(
  file: ApplicantFile,
  requester: PdfExportRequester,
  stream: NodeJS.WritableStream,
  options: { compress?: boolean } = {}
): void {
  const doc = new PDFDocument({
    size: "A4",
    margin: 50,
    compress: options.compress ?? true,
    info: { Title: "Applicant File", Subject: "Applicant file export" },
  });
  doc.pipe(stream);
  watermarkIfSensitive(doc, "applicant_file", requester);

  doc.fillColor("#1e293b").fontSize(18).font("Helvetica-Bold").text("Applicant File");
  doc.moveDown(0.5);
  doc.fontSize(10).font("Helvetica");
  doc.text(`Applicant ID: ${file.id}`);
  doc.text(`Wallet address: ${file.stellarAddress}`);
  doc.text(`Verification status: ${file.verificationStatus}`);
  doc.text(`Credit score: ${file.creditScore ?? "—"}`);

  doc.moveDown(1);
  doc.fontSize(12).font("Helvetica-Bold").text("Loan applications");
  doc.moveDown(0.3);
  doc.fontSize(10).font("Helvetica");
  if (file.loanApplications.length === 0) {
    doc.text("None");
  }
  for (const loan of file.loanApplications) {
    doc.text(`${loan.id}  ·  ${loan.principal}  ·  ${loan.status}  ·  ${loan.createdAt.toISOString()}`);
  }

  doc.end();
}
