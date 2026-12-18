// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

export interface RateBuydownRecord {
  loanId: string;
  funderAddress: string;
  contributionAmount: number;
  subsidizedDays: number;
  startDate: string;
  subsidizedRateBps: number;
  postSubsidyRateBps: number;
  onChainMismatch: boolean;
  mismatchReason?: string;
}

export interface OnChainBuydownState {
  funderAddress: string;
  contributionAmount: number;
  subsidizedDays: number;
}

const buydownStore = new Map<string, RateBuydownRecord>();

export function recordRateBuydown(
  input: Omit<RateBuydownRecord, "onChainMismatch" | "mismatchReason">
): RateBuydownRecord {
  const record: RateBuydownRecord = {
    ...input,
    onChainMismatch: false,
  };
  buydownStore.set(input.loanId, record);
  return record;
}

export function getRateBuydown(loanId: string): RateBuydownRecord | undefined {
  return buydownStore.get(loanId);
}

export function getRemainingSubsidizedDays(
  record: RateBuydownRecord,
  now: Date = new Date()
): number {
  const startMs = new Date(record.startDate).getTime();
  if (!Number.isFinite(startMs)) return 0;
  const elapsedDays = Math.max(0, Math.floor((now.getTime() - startMs) / 86_400_000));
  return Math.max(0, record.subsidizedDays - elapsedDays);
}

export function syncRateBuydownWithOnChain(
  loanId: string,
  onChain: OnChainBuydownState
): RateBuydownRecord | undefined {
  const existing = buydownStore.get(loanId);
  if (!existing) return undefined;

  const mismatches: string[] = [];
  if (existing.funderAddress !== onChain.funderAddress) mismatches.push("funderAddress");
  if (existing.contributionAmount !== onChain.contributionAmount) mismatches.push("contributionAmount");
  if (existing.subsidizedDays !== onChain.subsidizedDays) mismatches.push("subsidizedDays");

  const updated: RateBuydownRecord = {
    ...existing,
    onChainMismatch: mismatches.length > 0,
    mismatchReason:
      mismatches.length > 0 ? `On-chain mismatch detected for: ${mismatches.join(", ")}` : undefined,
  };
  buydownStore.set(loanId, updated);
  return updated;
}
