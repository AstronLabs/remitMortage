// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Client for a syndicated loan's participant view. Requests go through the
 * `/api/loan` proxy, which forwards the session cookie; the backend only
 * returns a syndicate to one of its own participants.
 *
 * Shares are always derived here from each participant's recorded allocation
 * (in stroops, using exact integer maths) rather than trusting any
 * precomputed percentage, so what is displayed can never drift from the
 * allocation actually recorded for the syndicate.
 */

export interface SyndicateParticipant {
  address: string;
  /** Recorded allocation in stroops (7 decimals), as an integer string. */
  allocatedStroops: string;
}

export interface SyndicateRepayment {
  paidAt: string;
  amountStroops: string;
  status: "ON_TIME" | "LATE" | "MISSED";
}

export interface SyndicateDetail {
  loanId: string;
  principalStroops: string;
  interestRateBps: number;
  termMonths: number;
  status: string;
  participants: SyndicateParticipant[];
  repayments: SyndicateRepayment[];
}

export type SyndicateLoadResult =
  | { kind: "ok"; syndicate: SyndicateDetail }
  | { kind: "denied" }
  | { kind: "not_found" }
  | { kind: "error" };

const INT = /^\d+$/;
const STROOPS_PER_UNIT = 10_000_000n;

function isParticipant(v: unknown): v is SyndicateParticipant {
  const p = v as SyndicateParticipant | null;
  return !!p && typeof p.address === "string" && typeof p.allocatedStroops === "string" && INT.test(p.allocatedStroops);
}

function isRepayment(v: unknown): v is SyndicateRepayment {
  const r = v as SyndicateRepayment | null;
  return (
    !!r &&
    typeof r.paidAt === "string" &&
    typeof r.amountStroops === "string" &&
    INT.test(r.amountStroops) &&
    ["ON_TIME", "LATE", "MISSED"].includes(r.status)
  );
}

/** Keeps only a well-formed syndicate from a backend response. */
export function pickSyndicate(payload: unknown): SyndicateDetail | null {
  const p = payload as Partial<SyndicateDetail> | null;
  if (
    !p ||
    typeof p.loanId !== "string" ||
    typeof p.principalStroops !== "string" ||
    !INT.test(p.principalStroops) ||
    typeof p.interestRateBps !== "number" ||
    typeof p.termMonths !== "number" ||
    !Array.isArray(p.participants) ||
    !p.participants.every(isParticipant)
  ) {
    return null;
  }
  return {
    loanId: p.loanId,
    principalStroops: p.principalStroops,
    interestRateBps: p.interestRateBps,
    termMonths: p.termMonths,
    status: typeof p.status === "string" ? p.status : "UNKNOWN",
    participants: p.participants.map((x) => ({ address: x.address, allocatedStroops: x.allocatedStroops })),
    repayments: Array.isArray(p.repayments) ? p.repayments.filter(isRepayment) : [],
  };
}

/**
 * Each participant's share of the syndicate in basis points, from recorded
 * allocations. Rounds down, then hands the leftover basis points to the
 * largest remainders so the shares always sum to exactly 10_000.
 */
export function computeShareBps(participants: SyndicateParticipant[]): number[] {
  const amounts = participants.map((p) => BigInt(p.allocatedStroops));
  const total = amounts.reduce((a, b) => a + b, 0n);
  if (total === 0n) return participants.map(() => 0);
  const raw = amounts.map((a) => a * 10_000n);
  const floors = raw.map((r) => r / total);
  let leftover = 10_000 - floors.reduce((a, b) => a + Number(b), 0);
  const order = raw
    .map((r, i) => ({ i, rem: r % total }))
    .sort((a, b) => (b.rem > a.rem ? 1 : b.rem < a.rem ? -1 : a.i - b.i));
  const result = floors.map(Number);
  for (const { i } of order) {
    if (leftover <= 0) break;
    result[i] += 1;
    leftover -= 1;
  }
  return result;
}

/** Sum of recorded allocations, in stroops. */
export function totalAllocatedStroops(participants: SyndicateParticipant[]): bigint {
  return participants.reduce((a, p) => a + BigInt(p.allocatedStroops), 0n);
}

/** Formats an integer stroop amount as a token amount with two decimals. */
export function formatStroops(stroops: string | bigint): string {
  const value = typeof stroops === "bigint" ? stroops : BigInt(stroops);
  const cents = (value * 100n) / STROOPS_PER_UNIT;
  const whole = (cents / 100n).toLocaleString("en-US");
  return `${whole}.${(cents % 100n).toString().padStart(2, "0")}`;
}

export function formatBps(bps: number): string {
  return `${(bps / 100).toFixed(2)}%`;
}

/**
 * Loads a syndicate for `viewerAddress`. Even when the backend returns data,
 * it is discarded unless the viewer is one of the listed participants, so a
 * non-participant never sees the list just by knowing the loan id.
 */
export async function loadSyndicate(loanId: string, viewerAddress: string): Promise<SyndicateLoadResult> {
  try {
    const response = await fetch(
      `/api/loan/syndicates/${encodeURIComponent(loanId)}?viewer=${encodeURIComponent(viewerAddress)}`,
      { credentials: "include", cache: "no-store" }
    );
    if (response.status === 401 || response.status === 403) return { kind: "denied" };
    if (response.status === 404) return { kind: "not_found" };
    if (!response.ok) return { kind: "error" };
    const syndicate = pickSyndicate(await response.json());
    if (!syndicate) return { kind: "error" };
    if (!syndicate.participants.some((p) => p.address === viewerAddress)) return { kind: "denied" };
    return { kind: "ok", syndicate };
  } catch {
    return { kind: "error" };
  }
}
