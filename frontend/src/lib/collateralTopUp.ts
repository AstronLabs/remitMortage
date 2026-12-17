// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Mid-loan collateral top-up maths (issue #1291).
 *
 * `ratioBps` is a line-for-line port of the lending-pool contract's
 * `compute_collateral_release` (contracts/lending-pool/src/lib.rs), using
 * BigInt so the same integer division and truncation apply. The previewed
 * "after" ratio is the contract's own function applied to the state
 * `top_up_collateral` produces (initial collateral + amount), so the preview
 * and the on-chain result agree by construction.
 *
 * All amounts are in stroops (7 decimals), as `i128` values on-chain.
 */

export const STROOPS_PER_UNIT = 10_000_000n;
const BPS = 10_000n;

export interface CollateralState {
  /** Loan principal. */
  principal: bigint;
  /** Amount repaid so far. */
  repaid: bigint;
  /** `LoanCollateralRecord.initial_collateral` (face value). */
  initialCollateral: bigint;
  /** `LoanCollateralRecord.released_collateral`. */
  releasedCollateral: bigint;
  /** Haircut for the collateral's asset class, in bps. */
  haircutBps: number;
}

/** The collateralization ratio, in bps, exactly as the contract computes it. */
export function ratioBps(state: CollateralState): number {
  const { principal, repaid, initialCollateral, releasedCollateral } = state;
  if (principal <= 0n || initialCollateral <= 0n) return 0;

  const principalPaid = repaid < principal ? repaid : principal;
  const earnedRelease = (principalPaid * initialCollateral) / principal;
  const releasable = earnedRelease > releasedCollateral ? earnedRelease - releasedCollateral : 0n;

  const consumed = releasedCollateral + releasable;
  const remainingCollateral = initialCollateral > consumed ? initialCollateral - consumed : 0n;
  const remainingPrincipal = principal > principalPaid ? principal - principalPaid : 0n;

  const effectiveCollateral = (remainingCollateral * (BPS - BigInt(state.haircutBps))) / BPS;

  if (remainingPrincipal <= 0n) return 10_000;
  // The contract casts to u32.
  return Number(((effectiveCollateral * BPS) / remainingPrincipal) & 0xffffffffn);
}

/** The state `top_up_collateral` leaves behind: only `initial_collateral` changes. */
export function applyTopUp(state: CollateralState, amount: bigint): CollateralState {
  return { ...state, initialCollateral: state.initialCollateral + amount };
}

export interface TopUpPreview {
  currentRatioBps: number;
  resultingRatioBps: number;
  changeBps: number;
}

export function previewTopUp(state: CollateralState, amount: bigint): TopUpPreview {
  const currentRatioBps = ratioBps(state);
  const resultingRatioBps = ratioBps(applyTopUp(state, amount));
  return { currentRatioBps, resultingRatioBps, changeBps: resultingRatioBps - currentRatioBps };
}

/** `15000` → `150.00%`. */
export function formatRatio(bps: number): string {
  return `${(bps / 100).toFixed(2)}%`;
}

/** Stroops → decimal string with up to 7 places and no trailing zeros (min 2 places). */
export function formatStroops(value: bigint): string {
  const negative = value < 0n;
  const abs = negative ? -value : value;
  const whole = abs / STROOPS_PER_UNIT;
  const frac = (abs % STROOPS_PER_UNIT).toString().padStart(7, "0").replace(/0+$/, "").padEnd(2, "0");
  return `${negative ? "-" : ""}${whole.toLocaleString("en-US")}.${frac}`;
}

export type AmountParse = { ok: true; stroops: bigint } | { ok: false; error: string };

/** Strictly parses a positive decimal amount with at most 7 decimal places. */
export function parseAmount(input: string): AmountParse {
  const trimmed = input.trim();
  if (!trimmed) return { ok: false, error: "Enter an amount to add." };
  if (!/^\d+(\.\d{1,7})?$/.test(trimmed)) {
    return { ok: false, error: "Enter a positive amount with up to 7 decimal places." };
  }
  const [whole, frac = ""] = trimmed.split(".");
  const stroops = BigInt(whole) * STROOPS_PER_UNIT + BigInt(frac.padEnd(7, "0"));
  if (stroops <= 0n) return { ok: false, error: "The amount must be greater than zero." };
  return { ok: true, stroops };
}

/** A loan id is a 32-byte value, entered as 64 hex characters. */
export function isLoanId(value: string): boolean {
  return /^[0-9a-fA-F]{64}$/.test(value.trim());
}
