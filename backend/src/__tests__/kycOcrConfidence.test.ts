// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { randomBytes } from "node:crypto";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import express from "express";
import request from "supertest";
import { kycRouter } from "../routes/kyc.js";
import { signSessionToken } from "../services/jwtKeyRing.js";
import { assessOcrConfidence, getOcrProvider, setOcrProvider, type OcrResult } from "../services/ocrService.js";
import { listApplicantDocuments, updateDocumentReview } from "../services/kycStorage.js";
import { prisma } from "../services/db.js";

jest.mock("../config.js", () => ({
  loadConfig: () => ({
    adminApiKey: mockOperatorKey,
    kmsActiveKeyVersion: "test",
    kmsKeyVersions: { test: mockKmsKey },
  }),
}));
jest.mock("../services/db.js", () => ({
  prisma: { kycOcrResult: { create: jest.fn(), findUnique: jest.fn(), update: jest.fn() } },
}));
jest.mock("../services/malwareScanner.js", () => ({
  scanForMalware: async () => ({ status: "clean" }),
}));
jest.mock("../services/kycDocumentForensics.js", () => ({ analyzeAndRecordDocument: jest.fn() }));

const mockOperatorKey = randomBytes(32).toString("hex");
const mockKmsKey = randomBytes(32).toString("hex");
const app = express();
app.use(express.json(), kycRouter);
const walletAddress = "test-applicant";
const fields = { name: "Sample Applicant", idNumber: "TEST1234", address: "1 Sample Street" };
const originalProvider = getOcrProvider();
const originalEnv = process.env;
const queue = "/reviews/pending/manual";
const auth = (address = walletAddress) => `Bearer ${signSessionToken({ walletAddress: address, network: "testnet" })}`;

let dir: string;
beforeEach(async () => {
  dir = await mkdtemp(join(tmpdir(), "ocr-confidence-"));
  process.env = { ...originalEnv, KYC_STORAGE_DIR: dir };
  delete process.env.KYC_OCR_CONFIDENCE_THRESHOLD;
  // Use the real OCR store, with just its Prisma calls backed by one test row.
  let row: Record<string, unknown> | null = null;
  const table = prisma.kycOcrResult;
  (table.create as jest.Mock).mockImplementation(async ({ data }) => (row = data));
  (table.findUnique as jest.Mock).mockImplementation(async () => row);
  (table.update as jest.Mock).mockImplementation(async ({ data }) => (row = { ...row, ...data }));
});

afterEach(async () => {
  setOcrProvider(originalProvider);
  process.env = originalEnv;
  await rm(dir, { recursive: true, force: true });
});

async function upload(confidence?: OcrResult["confidence"]) {
  setOcrProvider({ extract: async () => ({ fields, confidence, success: true, error: null }) });
  const response = await request(app)
    .post(`/${walletAddress}/upload`)
    .set("Authorization", auth())
    .field("documentType", "identity")
    .attach("document", Buffer.from("%PDF-1.4 test document"), "identity.pdf")
    .expect(201);
  return response.body;
}

async function confirm(id: string) {
  await request(app).post(`/${id}/confirm`).set("Authorization", auth())
    .send({ confirmName: true, confirmIdNumber: true, confirmAddress: true }).expect(200);
}

const submit = (id: string) => request(app).post(`/${id}/submit`).set("Authorization", auth());
const pending = () => request(app).get(queue).set("x-admin-api-key", mockOperatorKey);

it("captures reported scores only for fields that were extracted", () => {
  expect(assessOcrConfidence({
    fields: { ...fields, address: null },
    confidence: { name: 0.98, address: 0 },
    success: true,
    error: null,
  })).toEqual({ confidenceThreshold: 0.75, scores: { name: 0.98 }, lowConfidenceFields: [] });
});

it("rejects invalid thresholds instead of silently disabling review", () => {
  process.env.KYC_OCR_CONFIDENCE_THRESHOLD = "invalid";
  expect(() => assessOcrConfidence({ fields, confidence: { name: 0.4 }, success: true, error: null }))
    .toThrow("KYC_OCR_CONFIDENCE_THRESHOLD");
});

it.each([0.98, 0.75, undefined])("keeps the normal confirmation flow for confidence %s", async score => {
  const { documentId } = await upload(score === undefined ? undefined : { idNumber: score });
  await pending().expect(200, []);
  await submit(documentId).expect(400);
  await confirm(documentId);
  await submit(documentId).expect(200, { submitted: true, documentId });
});

it("holds the document for staff and returns only the triggering fields and values to operators", async () => {
  process.env.KYC_OCR_CONFIDENCE_THRESHOLD = "0.9";
  const result = await upload({ name: 0.95, idNumber: 0.81, address: 0 });
  const { documentId } = result;
  expect(result.status).toBe("Under Review");
  expect(result).not.toHaveProperty("lowConfidenceFields");
  const raw = await readFile(join(dir, documentId + ".json"), "utf8");
  expect(raw).not.toContain(fields.idNumber);
  expect(raw).not.toContain(fields.address);
  expect((await listApplicantDocuments(walletAddress))[0]).not.toHaveProperty("lowConfidenceFields");

  await confirm(documentId);
  await request(app).post(`/${documentId}/submit`).set("Authorization", auth("another-user")).expect(403);
  expect((await submit(documentId).expect(409)).body.error).toBe("manual_review_required");
  await expect(updateDocumentReview(documentId, "Accepted")).rejects.toThrow("Staff review required");
  await request(app).get(queue).set("Authorization", auth()).expect(401);

  // A policy change must not change the reason a document was queued.
  process.env.KYC_OCR_CONFIDENCE_THRESHOLD = "0.5";
  const { body } = await pending().expect(200);
  expect(body).toHaveLength(1);
  expect(body[0]).toMatchObject({ documentId, confidenceThreshold: 0.9 });
  expect(body[0].lowConfidenceFields).toEqual([
    expect.objectContaining({ fieldName: "idNumber", extractedValue: fields.idNumber, confidence: 0.81 }),
    expect.objectContaining({ fieldName: "address", extractedValue: fields.address, confidence: 0 }),
  ]);
  expect(JSON.stringify(body)).not.toContain(fields.name);
  expect(body[0]).not.toHaveProperty("envelope");
  expect(body[0]).not.toHaveProperty("ocrAssessment");
  await request(app).patch(`/${documentId}/review`).set("x-admin-api-key", mockOperatorKey)
    .send({ status: "Accepted" }).expect(200);
  await pending().expect(200, []);
  await submit(documentId).expect(200, { submitted: true, documentId });
});

it("keeps the hold and the flagged value if the optional OCR database write fails", async () => {
  (prisma.kycOcrResult.create as jest.Mock).mockRejectedValueOnce(new Error("offline"));
  const { documentId } = await upload({ name: 0.4 });
  await submit(documentId).expect(409);
  const { body } = await pending().expect(200);
  expect(body[0].lowConfidenceFields).toEqual([
    expect.objectContaining({ fieldName: "name", extractedValue: fields.name, confidence: 0.4 }),
  ]);
  await request(app).patch(`/${documentId}/review`).set("x-admin-api-key", mockOperatorKey)
    .send({ status: "Rejected" }).expect(200);
  expect((await submit(documentId).expect(409)).body.error).toBe("document_rejected");
});
