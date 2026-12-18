import logger from "../utils/logger.js";

export type RiskReviewOutcome = "approved" | "conditional" | "rejected";
export type VendorReviewStatus = "current" | "due" | "overdue";

export interface VendorRiskRecord {
  vendorId: string;
  name: string;
  category: string;
  reviewIntervalDays: number;
  lastReviewDate: string;
  lastOutcome: RiskReviewOutcome;
  nextReviewDate: string;
}

const vendors = new Map<string, VendorRiskRecord>();

function computeNextReviewDate(fromDateIso: string, intervalDays: number): string {
  const date = new Date(fromDateIso);
  date.setUTCDate(date.getUTCDate() + intervalDays);
  return date.toISOString();
}

export function registerVendorRiskSchedule(input: {
  vendorId: string;
  name: string;
  category: string;
  reviewIntervalDays: number;
  lastReviewDate: string;
  lastOutcome?: RiskReviewOutcome;
}): VendorRiskRecord {
  const record: VendorRiskRecord = {
    vendorId: input.vendorId,
    name: input.name,
    category: input.category,
    reviewIntervalDays: input.reviewIntervalDays,
    lastReviewDate: input.lastReviewDate,
    lastOutcome: input.lastOutcome ?? "approved",
    nextReviewDate: computeNextReviewDate(input.lastReviewDate, input.reviewIntervalDays),
  };
  vendors.set(input.vendorId, record);
  return record;
}

export function getVendorReviewStatus(record: VendorRiskRecord, now = new Date()): VendorReviewStatus {
  const nextMs = new Date(record.nextReviewDate).getTime();
  const nowMs = now.getTime();
  if (nowMs > nextMs) return "overdue";
  const sevenDaysMs = 7 * 24 * 60 * 60 * 1000;
  if (nextMs - nowMs <= sevenDaysMs) return "due";
  return "current";
}

export function recordVendorRiskReview(
  vendorId: string,
  outcome: RiskReviewOutcome,
  reviewDateIso = new Date().toISOString(),
): VendorRiskRecord | null {
  const existing = vendors.get(vendorId);
  if (!existing) return null;
  const updated: VendorRiskRecord = {
    ...existing,
    lastReviewDate: reviewDateIso,
    lastOutcome: outcome,
    nextReviewDate: computeNextReviewDate(reviewDateIso, existing.reviewIntervalDays),
  };
  vendors.set(vendorId, updated);
  return updated;
}

export function listVendorsDueOrOverdue(now = new Date()): Array<VendorRiskRecord & { status: VendorReviewStatus }> {
  const results: Array<VendorRiskRecord & { status: VendorReviewStatus }> = [];
  for (const vendor of vendors.values()) {
    const status = getVendorReviewStatus(vendor, now);
    if (status === "due" || status === "overdue") {
      if (status === "overdue") {
        logger.warn("vendor_risk_review_overdue", {
          vendorId: vendor.vendorId,
          name: vendor.name,
          nextReviewDate: vendor.nextReviewDate,
        });
      }
      results.push({ ...vendor, status });
    }
  }
  return results;
}
