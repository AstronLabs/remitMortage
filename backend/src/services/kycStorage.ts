// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { promises as fs } from "fs";
import path from "path";
import crypto from "crypto";
import { decryptBuffer, encryptBuffer, type EnvelopeEncryptedPayload } from "./kmsEncryption.js";
import type { OcrAssessment } from "./ocrService.js";

export interface KycDocumentRecord {
  documentId: string;
  applicantAddress: string;
  documentType: string;
  manualReviewRequired?: boolean;
  status: KycDocumentStatus;
  scanStatus: "clean";
  reviewedAt?: string;
  reviewMessage?: string;
  originalName: string;
  mimeType: string;
  uploadedAt: string;
  envelope: EnvelopeEncryptedPayload;
  /** Sealed separately so the review queue never needs the original document. */
  ocrAssessment?: EnvelopeEncryptedPayload;
}

export type KycDocumentStatus = "Uploaded" | "Under Review" | "Accepted" | "Rejected";

export interface ApplicantKycDocument {
  documentId: string;
  applicantAddress: string;
  documentType: string;
  status: KycDocumentStatus;
  scanStatus: "clean";
  originalName: string;
  mimeType: string;
  uploadedAt: string;
  reviewedAt?: string;
  reviewMessage?: string;
}

/**
 * Stands in for a private cloud storage bucket (e.g. S3/GCS with public
 * access blocked). Only envelope-encrypted payloads are ever written here —
 * callers must encrypt via kmsEncryption before calling storeEncryptedDocument.
 * The on-disk record shape mirrors what a bucket object + metadata would
 * hold, so swapping this for a real bucket client later is a drop-in change.
 */
function getStorageDir(): string {
  return process.env.KYC_STORAGE_DIR || path.join(process.cwd(), "storage", "kyc-private");
}

async function ensureStorageDir(): Promise<string> {
  const dir = getStorageDir();
  await fs.mkdir(dir, { recursive: true });
  return dir;
}

function recordPath(documentId: string): string {
  return path.join(getStorageDir(), `${documentId}.json`);
}

// Readers scanning the rejection history must never see a half-written decision.
async function saveRecord(record: KycDocumentRecord) {
  const destination = recordPath(record.documentId);
  const temporary = destination + "." + crypto.randomUUID() + ".tmp";
  await fs.writeFile(temporary, JSON.stringify(record), { mode: 0o600 });
  await fs.rename(temporary, destination);
}

export async function storeEncryptedDocument(
  applicantAddress: string,
  documentType: string,
  originalName: string,
  mimeType: string,
  envelope: EnvelopeEncryptedPayload,
  assessment?: OcrAssessment
): Promise<KycDocumentRecord> {
  await ensureStorageDir();
  const cap = Number(process.env.KYC_RESUBMISSION_CAP ?? 3);
  if (!Number.isSafeInteger(cap) || cap < 1) throw new Error("Invalid KYC_RESUBMISSION_CAP");
  const history = (await listApplicantDocuments(applicantAddress))
    .filter(doc => doc.documentType === documentType)
    .sort((a, b) => (b.reviewedAt ?? b.uploadedAt).localeCompare(a.reviewedAt ?? a.uploadedAt));
  let rejected = 0;
  for (const doc of history) {
    if (doc.status === "Accepted") break;
    if (doc.status === "Rejected") rejected++;
  }
  const escalate = rejected >= cap || Boolean(assessment?.lowConfidenceFields.length);
  const record: KycDocumentRecord = {
    documentId: crypto.randomUUID(),
    applicantAddress,
    documentType,
    status: escalate ? "Under Review" : "Uploaded",
    ...(escalate && {
      manualReviewRequired: true,
      reviewMessage: "Your document has moved to manual review. No further upload is needed.",
    }),
    scanStatus: "clean",
    originalName,
    mimeType,
    uploadedAt: new Date().toISOString(),
    envelope,
    ...(assessment && {
      ocrAssessment: encryptBuffer(Buffer.from(JSON.stringify(assessment))),
    }),
  };
  await saveRecord(record);
  return record;
}

function documentMetadata(record: KycDocumentRecord): ApplicantKycDocument {
  return {
    documentId: record.documentId,
    applicantAddress: record.applicantAddress,
    documentType: record.documentType ?? "identity",
    status: record.status ?? "Uploaded",
    scanStatus: record.scanStatus ?? "clean",
    originalName: record.originalName,
    mimeType: record.mimeType,
    uploadedAt: record.uploadedAt,
    ...(record.reviewedAt ? { reviewedAt: record.reviewedAt } : {}),
    ...(record.reviewMessage ? { reviewMessage: record.reviewMessage } : {}),
  };
}

/** Lists safe, non-sensitive metadata for one applicant's uploaded documents. */
export async function listApplicantDocuments(
  applicantAddress: string
): Promise<ApplicantKycDocument[]> {
  const dir = getStorageDir();
  let names: string[];
  try {
    names = await fs.readdir(dir);
  } catch (err) {
    if ((err as NodeJS.ErrnoException).code === "ENOENT") return [];
    throw err;
  }

  const records = await Promise.all(names.filter((name) => name.endsWith(".json")).map(async (name) => {
    try {
      const record = JSON.parse(await fs.readFile(path.join(dir, name), "utf8")) as KycDocumentRecord;
      if (record.applicantAddress !== applicantAddress) return null;
      return documentMetadata(record);
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === "ENOENT") return null;
      throw error;
    }
  }));
  return records.filter((record): record is ApplicantKycDocument => record !== null);
}

/** Update review state while retaining ciphertext and upload metadata. */
export async function updateDocumentReview(
  documentId: string,
  status: KycDocumentStatus,
  reviewMessage?: string,
  reviewer: "automated" | "staff" = "automated"
): Promise<ApplicantKycDocument | null> {
  const record = await getEncryptedDocument(documentId);
  if (!record) return null;
  if (record.manualReviewRequired && reviewer !== "staff") {
    throw new Error("Staff review required");
  }
  const updated: KycDocumentRecord & { reviewMessage?: string } = {
    ...record,
    status,
    reviewedAt: new Date().toISOString(),
    ...(reviewMessage ? { reviewMessage } : { reviewMessage: undefined }),
  };
  await saveRecord(updated);
  const { envelope: _envelope, ocrAssessment: _assessment, ...safeRecord } = updated;
  return safeRecord;
}

type PendingReview = ApplicantKycDocument &
  Partial<Pick<OcrAssessment, "confidenceThreshold" | "lowConfidenceFields">>;

/** Operator-only. Never include these fields in the applicant document list. */
export async function listPendingManualReviews(): Promise<PendingReview[]> {
  let names: string[];
  try {
    names = await fs.readdir(getStorageDir());
  } catch (err) {
    if ((err as NodeJS.ErrnoException).code === "ENOENT") return [];
    throw err;
  }

  const records = await Promise.all(names.filter(name => name.endsWith(".json")).map(
    async (name): Promise<PendingReview | null> => {
      const record = await getEncryptedDocument(path.basename(name, ".json"));
      if (record?.status !== "Under Review") return null;

      const metadata = documentMetadata(record);
      if (!record.ocrAssessment) return metadata;
      const { confidenceThreshold, lowConfidenceFields }: OcrAssessment =
        JSON.parse(decryptBuffer(record.ocrAssessment).toString("utf8"));
      return { ...metadata, confidenceThreshold, lowConfidenceFields };
    }
  ));
  return records.filter((record): record is PendingReview => record !== null);
}

export async function getEncryptedDocument(documentId: string): Promise<KycDocumentRecord | null> {
  try {
    const raw = await fs.readFile(recordPath(documentId), "utf8");
    return JSON.parse(raw) as KycDocumentRecord;
  } catch (err) {
    if ((err as NodeJS.ErrnoException).code === "ENOENT") return null;
    throw err;
  }
}
