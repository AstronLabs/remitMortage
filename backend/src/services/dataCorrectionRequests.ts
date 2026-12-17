// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Applicant-proposed corrections to their own application data (#1089).
 *
 * A proposal is queued as PENDING and never touches stored data. Only an
 * admin approval applies it; a rejection keeps the original value and carries
 * a reason. The applicant is notified either way through `notify`.
 */

export type CorrectionStatus = "PENDING" | "APPROVED" | "REJECTED";

export interface CorrectionRequest {
  id: string;
  applicationId: string;
  applicantId: string;
  field: string;
  proposedValue: string;
  status: CorrectionStatus;
  reason?: string;
  createdAt: string;
  decidedAt?: string;
  decidedBy?: string;
}

export interface ApplicationRecord {
  id: string;
  applicantId: string;
  data: Record<string, unknown>;
}

export interface CorrectionDeps {
  getApplication: (id: string) => ApplicationRecord | null;
  updateField: (applicationId: string, field: string, value: string) => void;
  notify: (applicantId: string, message: string) => void;
}

export class CorrectionError extends Error {
  constructor(
    message: string,
    public readonly status: number,
  ) {
    super(message);
    this.name = "CorrectionError";
  }
}

const requests = new Map<string, CorrectionRequest>();
let seq = 0;

export function resetCorrectionRequests(): void {
  requests.clear();
  seq = 0;
}

export function proposeCorrection(
  deps: CorrectionDeps,
  applicantId: string,
  applicationId: string,
  field: string,
  proposedValue: string,
): CorrectionRequest {
  const app = deps.getApplication(applicationId);
  if (!app) throw new CorrectionError("Application not found", 404);
  if (app.applicantId !== applicantId) {
    throw new CorrectionError("You can only correct your own application", 403);
  }
  if (!(field in app.data)) throw new CorrectionError(`Unknown field: ${field}`, 400);

  const request: CorrectionRequest = {
    id: `corr_${++seq}`,
    applicationId,
    applicantId,
    field,
    proposedValue,
    status: "PENDING",
    createdAt: new Date().toISOString(),
  };
  requests.set(request.id, request);
  return request;
}

export function listPendingCorrections(): CorrectionRequest[] {
  return [...requests.values()].filter((r) => r.status === "PENDING");
}

export function decideCorrection(
  deps: CorrectionDeps,
  requestId: string,
  adminId: string,
  decision: "APPROVED" | "REJECTED",
  reason?: string,
): CorrectionRequest {
  const request = requests.get(requestId);
  if (!request) throw new CorrectionError("Correction request not found", 404);
  if (request.status !== "PENDING") throw new CorrectionError("Already decided", 409);
  if (decision === "REJECTED" && !reason?.trim()) {
    throw new CorrectionError("A rejection needs a reason", 400);
  }

  if (decision === "APPROVED") {
    deps.updateField(request.applicationId, request.field, request.proposedValue);
  }
  request.status = decision;
  request.reason = reason;
  request.decidedAt = new Date().toISOString();
  request.decidedBy = adminId;

  deps.notify(
    request.applicantId,
    decision === "APPROVED"
      ? `Your correction to ${request.field} was approved.`
      : `Your correction to ${request.field} was rejected: ${reason}`,
  );
  return request;
}
