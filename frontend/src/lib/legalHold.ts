// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Legal holds on records (issue #1292).
 *
 * Mirrors `backend/src/services/erasureWorkflow.ts` and
 * `backend/src/routes/erasure.ts`: a hold carries one of a fixed set of
 * reasons, is active until it is lifted or passes its optional expiry, and
 * blocks both erasure and automated retention purging of the record.
 */

export const LEGAL_HOLD_REASONS = [
  "active_loan",
  "regulatory_investigation",
  "tax_compliance",
  "fraud_review",
  "other",
] as const;
export type LegalHoldReason = (typeof LEGAL_HOLD_REASONS)[number];

export const LEGAL_HOLD_REASON_LABELS: Record<LegalHoldReason, string> = {
  active_loan: "Active loan — records needed for debt servicing",
  regulatory_investigation: "Regulatory investigation",
  tax_compliance: "Tax compliance",
  fraud_review: "Fraud review",
  other: "Other legal requirement",
};

export interface LegalHold {
  holdId: string;
  reason: LegalHoldReason;
  createdBy: string;
  createdAt: string;
  expiresAt: string | null;
  liftedAt: string | null;
  liftedBy: string | null;
}

export interface HeldRecord {
  requestId: string;
  walletAddress: string;
  status: string;
  holds: LegalHold[];
}

export function isLegalHoldReason(value: unknown): value is LegalHoldReason {
  return typeof value === "string" && (LEGAL_HOLD_REASONS as readonly string[]).includes(value);
}

/** Active = not lifted, and not past its expiry. Same rule as the backend's `isHoldActive`. */
export function isHoldActive(hold: LegalHold, asOf: Date = new Date()): boolean {
  if (hold.liftedAt) return false;
  if (hold.expiresAt && new Date(hold.expiresAt).getTime() <= asOf.getTime()) return false;
  return true;
}

export function activeHolds(record: Pick<HeldRecord, "holds">, asOf?: Date): LegalHold[] {
  return record.holds.filter((hold) => isHoldActive(hold, asOf));
}

export function isUnderLegalHold(record: Pick<HeldRecord, "holds">, asOf?: Date): boolean {
  return activeHolds(record, asOf).length > 0;
}

export function reasonLabel(reason: string): string {
  return isLegalHoldReason(reason) ? LEGAL_HOLD_REASON_LABELS[reason] : reason;
}

/** Returns an error message when a hold cannot be placed yet, or null. */
export function validatePlaceHold(reason: unknown): string | null {
  if (reason === undefined || reason === null || reason === "") {
    return "Choose the reason for this legal hold.";
  }
  if (!isLegalHoldReason(reason)) return "Choose one of the listed reasons.";
  return null;
}

/** The phrase an admin must type to release a hold. */
export const RELEASE_CONFIRMATION_TEXT = "RELEASE";

export const RELEASE_EXPOSURE_WARNING =
  "Releasing this hold makes the record eligible for automated retention purging again, and an erasure request on it can be approved once no other holds remain. Purged data cannot be recovered.";

export class LegalHoldApiError extends Error {
  constructor(
    message: string,
    readonly status?: number
  ) {
    super(message);
    this.name = "LegalHoldApiError";
  }
}

const BASE = "/api/admin/legal-holds";

function csrfHeaders(): Record<string, string> {
  if (typeof document === "undefined") return {};
  const csrf = document.cookie
    .split(";")
    .map((part) => part.trim())
    .find((part) => part.startsWith("csrfToken="))
    ?.slice("csrfToken=".length);
  return csrf ? { "x-csrf-token": decodeURIComponent(csrf) } : {};
}

async function readError(response: Response, fallback: string): Promise<LegalHoldApiError> {
  let message = fallback;
  try {
    const body = (await response.json()) as { error?: string; message?: string };
    message = body.message || body.error || fallback;
  } catch {
    // keep fallback
  }
  return new LegalHoldApiError(message, response.status);
}

export interface LegalHoldApi {
  getRecord(requestId: string): Promise<HeldRecord>;
  placeHold(requestId: string, reason: LegalHoldReason): Promise<HeldRecord>;
  releaseHold(requestId: string, holdId: string): Promise<HeldRecord>;
}

export const legalHoldApi: LegalHoldApi = {
  async getRecord(requestId) {
    const response = await fetch(`${BASE}/${encodeURIComponent(requestId)}`, {
      credentials: "include",
      cache: "no-store",
    });
    if (!response.ok) throw await readError(response, "The record could not be loaded.");
    return (await response.json()) as HeldRecord;
  },

  async placeHold(requestId, reason) {
    const invalid = validatePlaceHold(reason);
    if (invalid) throw new LegalHoldApiError(invalid, 400);
    const response = await fetch(`${BASE}/${encodeURIComponent(requestId)}`, {
      method: "POST",
      credentials: "include",
      headers: { "Content-Type": "application/json", ...csrfHeaders() },
      body: JSON.stringify({ reason }),
    });
    if (!response.ok) throw await readError(response, "The legal hold could not be placed.");
    return ((await response.json()) as { request: HeldRecord }).request;
  },

  async releaseHold(requestId, holdId) {
    const response = await fetch(
      `${BASE}/${encodeURIComponent(requestId)}/${encodeURIComponent(holdId)}`,
      { method: "DELETE", credentials: "include", headers: csrfHeaders() }
    );
    if (!response.ok) throw await readError(response, "The legal hold could not be released.");
    return (await response.json()) as HeldRecord;
  },
};
