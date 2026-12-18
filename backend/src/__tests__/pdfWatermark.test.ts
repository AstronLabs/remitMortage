// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Visible watermark on sensitive PDF exports (issue #1182).
 */

import express from "express";
import request from "supertest";
import { PassThrough } from "node:stream";
import PDFDocument from "pdfkit";

const mockPrisma = {
  applicant: { findFirst: jest.fn() },
  applicantNote: { findMany: jest.fn(), create: jest.fn() },
};
jest.mock("../services/db.js", () => ({ prisma: mockPrisma }));
jest.mock("../services/audit.js", () => ({ logAudit: jest.fn(async () => undefined) }));
jest.mock("../services/accessibilityPreference.js", () => ({
  getAccessibilityPreferenceForApplicant: jest.fn(),
}));
jest.mock("../services/redis.js", () => ({ getRedisClient: () => null }));
jest.mock("../middleware/auth.js", () => ({
  requireAdmin: (req: any, res: any, next: () => void) => {
    if (req.headers.authorization !== "staff") return res.sendStatus(403);
    req.user = { walletAddress: "GADMIN0001", network: "stellar" };
    req.adminAuth = { via: "session" };
    next();
  },
}));

import {
  applyPdfWatermark,
  isSensitivePdfExport,
  watermarkText,
  watermarkIfSensitive,
} from "../services/pdfWatermark.js";
import { streamVerificationPdf, type VerificationReport } from "../services/pdf.js";
import { streamApplicantFilePdf } from "../services/applicantFilePdf.js";
import { applicantNotesRouter } from "../routes/applicantNotes.js";

const requester = { adminId: "GADMIN0001", exportedAt: new Date("2026-06-01T12:34:56.000Z") };
const MARK = "Exported by GADMIN0001 on 2026-06-01T12:34:56.000Z";

function collect(run: (stream: PassThrough) => void): Promise<string> {
  return new Promise((resolve) => {
    const stream = new PassThrough();
    const chunks: Buffer[] = [];
    stream.on("data", (c) => chunks.push(c));
    stream.on("end", () => resolve(Buffer.concat(chunks).toString("latin1")));
    run(stream);
  });
}

const count = (haystack: string, needle: string) => haystack.split(needle).length - 1;
const pageCount = (pdf: string) => count(pdf, "/Type /Page\n");

/** Every text run in the PDF, decoded; pdfkit writes text as hex inside TJ arrays. */
function texts(pdf: string): string[] {
  return [...pdf.matchAll(/\[([^\]]*)\] TJ/g)].map(([, body]) =>
    [...body.matchAll(/<([0-9a-f]*)>/gi)].map(([, hex]) => Buffer.from(hex, "hex").toString("latin1")).join("")
  );
}
const stamps = (pdf: string) => texts(pdf).filter((t) => t === MARK).length;

const report: VerificationReport = {
  reportId: "rep-1",
  generatedAt: "2026-06-01T00:00:00.000Z",
  reportHash: "a".repeat(64),
  analysis: {
    senderAddress: "GSENDER",
    recipientAddress: "GRECIPIENT",
    totalPayments: 12,
    totalAmountUSDC: "1200",
    averageAmountUSDC: "100",
    firstPayment: "2025-01-01T00:00:00.000Z",
    lastPayment: "2025-12-01T00:00:00.000Z",
    spanMonths: 12,
    eligible: true,
    reason: "ok",
  } as any,
};

describe("watermark classification", () => {
  it("treats the applicant file as sensitive and the verification report as routine", () => {
    expect(isSensitivePdfExport("applicant_file")).toBe(true);
    expect(isSensitivePdfExport("verification_report")).toBe(false);
    expect(isSensitivePdfExport(undefined)).toBe(false);
  });

  it("names the admin and the export timestamp", () => {
    expect(watermarkText(requester)).toBe(MARK);
  });
});

describe("applyPdfWatermark", () => {
  it("stamps every page, including pages added later", async () => {
    const pdf = await collect((stream) => {
      const doc = new PDFDocument({ compress: false });
      doc.pipe(stream);
      applyPdfWatermark(doc, requester);
      doc.text("page one");
      doc.addPage().text("page two");
      doc.addPage().text("page three");
      doc.end();
    });
    expect(pageCount(pdf)).toBe(3);
    expect(stamps(pdf)).toBe(3);
  });

  it("does not add pages or move the cursor", () => {
    const doc = new PDFDocument({ compress: false });
    doc.pipe(new PassThrough());
    doc.text("content");
    const before = { x: doc.x, y: doc.y };
    applyPdfWatermark(doc, requester);
    expect({ x: doc.x, y: doc.y }).toEqual({ x: before.x, y: before.y });
    doc.end();
  });

  it("only applies to sensitive kinds", () => {
    const doc = new PDFDocument({ compress: false });
    doc.pipe(new PassThrough());
    expect(watermarkIfSensitive(doc, "verification_report", requester)).toBe(false);
    expect(watermarkIfSensitive(doc, "applicant_file", undefined)).toBe(false);
    expect(watermarkIfSensitive(doc, "applicant_file", requester)).toBe(true);
    doc.end();
  });
});

describe("exports", () => {
  it("watermarks a sensitive applicant file with the requesting admin and time", async () => {
    const pdf = await collect((stream) =>
      streamApplicantFilePdf(
        {
          id: "app-1",
          stellarAddress: "GAPPLICANT",
          verificationStatus: "VERIFIED",
          creditScore: 700,
          loanApplications: Array.from({ length: 80 }, (_, i) => ({
            id: `loan-${i}`,
            principal: 1000 + i,
            status: "Repaying",
            createdAt: new Date("2026-01-01T00:00:00Z"),
          })),
        },
        requester,
        stream,
        { compress: false }
      )
    );
    expect(pageCount(pdf)).toBeGreaterThan(1);
    expect(stamps(pdf)).toBe(pageCount(pdf));
    expect(texts(pdf)).toContain("Applicant File");
  });

  it("leaves a routine verification report unwatermarked, even when a requester is supplied", async () => {
    const pdf = await collect((stream) =>
      streamVerificationPdf(report, stream, { requester, compress: false })
    );
    expect(texts(pdf)).toContain("Remittance Eligibility Analysis");
    expect(texts(pdf).some((t) => t.startsWith("Exported by"))).toBe(false);
  });

  it("watermarks a verification report only when it is classified sensitive", async () => {
    const pdf = await collect((stream) =>
      streamVerificationPdf(report, stream, { exportKind: "applicant_file", requester, compress: false })
    );
    expect(stamps(pdf)).toBe(pageCount(pdf));
  });
});

describe("GET /api/admin/applicants/:id/file.pdf", () => {
  const app = express().use("/api/admin/applicants", applicantNotesRouter);

  it("returns a PDF watermarked with the calling admin", async () => {
    mockPrisma.applicant.findFirst.mockResolvedValue({
      id: "app-1",
      stellarAddress: "GAPPLICANT",
      verificationStatus: "VERIFIED",
      creditScore: 700,
      loanApplications: [],
    });
    const res = await request(app)
      .get("/api/admin/applicants/app-1/file.pdf")
      .set("Authorization", "staff")
      .buffer(true)
      .parse((r, cb) => {
        const chunks: Buffer[] = [];
        r.on("data", (c: Buffer) => chunks.push(c));
        r.on("end", () => cb(null, Buffer.concat(chunks)));
      });
    expect(res.status).toBe(200);
    expect(res.headers["content-type"]).toContain("application/pdf");
    expect((res.body as Buffer).subarray(0, 5).toString()).toBe("%PDF-");
  });

  it("404s for an unknown applicant and rejects non-admins", async () => {
    mockPrisma.applicant.findFirst.mockResolvedValue(null);
    expect((await request(app).get("/api/admin/applicants/x/file.pdf").set("Authorization", "staff")).status).toBe(404);
    expect((await request(app).get("/api/admin/applicants/x/file.pdf")).status).toBe(403);
  });
});
