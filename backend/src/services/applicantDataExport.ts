import crypto from "node:crypto";

export interface ApplicantSubmittedData {
  applicantId: string;
  fullName?: string;
  email?: string;
  walletAddress?: string;
  applications?: Array<Record<string, unknown>>;
  documents?: Array<Record<string, unknown>>;
  internalNotes?: unknown;
  staffNotes?: unknown;
  reviewerNotes?: unknown;
  [key: string]: unknown;
}

export interface ApplicantDataExportJob {
  jobId: string;
  applicantId: string;
  status: "completed";
  format: "json";
  createdAt: string;
  payload: Record<string, unknown>;
}

const INTERNAL_STAFF_KEYS = new Set([
  "internalNotes",
  "internal_notes",
  "staffNotes",
  "staff_notes",
  "reviewerNotes",
  "reviewer_notes",
  "underwriterNotes",
  "underwriter_notes",
]);

const exportJobs = new Map<string, ApplicantDataExportJob>();

export function sanitizeApplicantData(
  raw: Record<string, unknown>,
): Record<string, unknown> {
  const clean: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(raw)) {
    if (INTERNAL_STAFF_KEYS.has(key)) {
      continue;
    }
    if (Array.isArray(value)) {
      clean[key] = value.map((item) =>
        item && typeof item === "object" && !Array.isArray(item)
          ? sanitizeApplicantData(item as Record<string, unknown>)
          : item,
      );
    } else if (value && typeof value === "object") {
      clean[key] = sanitizeApplicantData(value as Record<string, unknown>);
    } else {
      clean[key] = value;
    }
  }
  return clean;
}

export function createApplicantExportJob(
  requesterId: string,
  targetApplicantId: string,
  submittedData: ApplicantSubmittedData,
): ApplicantDataExportJob {
  if (requesterId !== targetApplicantId) {
    const err = new Error("Forbidden: cannot export another applicant's data");
    (err as Error & { statusCode?: number }).statusCode = 403;
    throw err;
  }

  const jobId = crypto.randomUUID();
  const job: ApplicantDataExportJob = {
    jobId,
    applicantId: targetApplicantId,
    status: "completed",
    format: "json",
    createdAt: new Date().toISOString(),
    payload: sanitizeApplicantData(submittedData),
  };
  exportJobs.set(jobId, job);
  return job;
}

export function getApplicantExportJob(
  requesterId: string,
  jobId: string,
): ApplicantDataExportJob | null {
  const job = exportJobs.get(jobId);
  if (!job) {
    return null;
  }
  if (job.applicantId !== requesterId) {
    const err = new Error("Forbidden: cannot download another applicant's export");
    (err as Error & { statusCode?: number }).statusCode = 403;
    throw err;
  }
  return job;
}

export function clearApplicantExportJobs(): void {
  exportJobs.clear();
}
