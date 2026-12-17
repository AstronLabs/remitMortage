"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import React, { useMemo, useState } from "react";
import {
  formatRatio,
  formatStroops,
  isLoanId,
  parseAmount,
  previewTopUp,
} from "@/lib/collateralTopUp";
import type { CollateralChain, LoanCollateralView } from "@/lib/collateralChain";

interface CollateralTopUpProps {
  account: string;
  chain: CollateralChain;
  initialLoanId?: string;
}

type Phase = "idle" | "loading" | "loaded" | "submitting" | "confirming" | "done" | "error";

/**
 * Borrower flow for the mid-loan collateral top-up (issue #1291): see the
 * current ratio, preview the ratio a given amount would achieve, confirm, then
 * show the loan's ratio re-read from the chain.
 */
export default function CollateralTopUp({ account, chain, initialLoanId = "" }: CollateralTopUpProps) {
  const [loanId, setLoanId] = useState(initialLoanId);
  const [loan, setLoan] = useState<LoanCollateralView | null>(null);
  const [amountInput, setAmountInput] = useState("");
  const [phase, setPhase] = useState<Phase>("idle");
  const [error, setError] = useState<string | null>(null);
  const [before, setBefore] = useState<{ ratioBps: number; amount: bigint } | null>(null);
  const [txHash, setTxHash] = useState<string | null>(null);

  const parsed = parseAmount(amountInput);
  const preview = useMemo(
    () => (loan && parsed.ok ? previewTopUp(loan.state, parsed.stroops) : null),
    [loan, parsed]
  );

  async function loadLoan(event?: React.FormEvent) {
    event?.preventDefault();
    if (!isLoanId(loanId)) {
      setError("Enter the loan ID as 64 hexadecimal characters.");
      return;
    }
    setError(null);
    setPhase("loading");
    setBefore(null);
    setTxHash(null);
    try {
      setLoan(await chain.readLoan(loanId.trim(), account));
      setPhase("loaded");
    } catch (err) {
      setLoan(null);
      setError(err instanceof Error ? err.message : "The loan could not be loaded.");
      setPhase("error");
    }
  }

  async function confirm() {
    if (!loan || !parsed.ok || !preview || !loan.topUpAllowed) return;
    const amount = parsed.stroops;
    setError(null);
    setBefore({ ratioBps: loan.onChainRatioBps, amount });
    setPhase("submitting");
    try {
      const hash = await chain.submitTopUp(loanId.trim(), account, amount);
      setTxHash(hash);
      setPhase("confirming");
      await chain.waitForConfirmation(hash);
      // Show what the chain now says, not what we predicted.
      setLoan(await chain.readLoan(loanId.trim(), account));
      setAmountInput("");
      setPhase("done");
    } catch (err) {
      setError(err instanceof Error ? err.message : "The top-up could not be completed.");
      setPhase("error");
    }
  }

  const busy = phase === "submitting" || phase === "confirming" || phase === "loading";

  return (
    <div className="space-y-6" data-testid="collateral-top-up">
      <form onSubmit={loadLoan} className="flex flex-col gap-3 sm:flex-row">
        <label className="flex-1">
          <span className="sr-only">Loan ID</span>
          <input
            value={loanId}
            onChange={(event) => setLoanId(event.target.value)}
            placeholder="Loan ID (64 hex characters)"
            disabled={busy}
            className="w-full rounded-lg border border-slate-700 bg-slate-950/70 p-2.5 font-mono text-xs text-white"
          />
        </label>
        <button
          type="submit"
          disabled={busy || !loanId.trim()}
          className="rounded-lg bg-cyan-500 px-5 py-2.5 text-sm font-semibold text-slate-950 disabled:opacity-50"
        >
          {phase === "loading" ? "Loading…" : "Load loan"}
        </button>
      </form>

      {error && (
        <p role="alert" className="text-sm text-red-400">
          {error}
        </p>
      )}

      {loan && (
        <section aria-label="Loan collateral" className="space-y-5">
          <div className="rounded-xl border border-slate-800 bg-slate-950/40 p-5">
            <p className="text-xs text-slate-400">Current loan-to-value coverage</p>
            <p className="mt-1 text-3xl font-bold text-white" data-testid="current-ratio">
              {formatRatio(loan.onChainRatioBps)}
            </p>
            <p className="mt-1 text-xs text-slate-400">
              Collateral posted: {formatStroops(loan.state.initialCollateral)} · principal{" "}
              {formatStroops(loan.state.principal)} · status {loan.status}
            </p>
          </div>

          {!loan.topUpAllowed ? (
            <p role="status" className="text-sm text-amber-300" data-testid="top-up-blocked">
              This loan is {loan.status}. Collateral can only be added to an approved, active loan.
            </p>
          ) : (
            <div className="space-y-4">
              <label className="block space-y-1.5">
                <span className="text-xs font-semibold text-slate-300">Collateral to add (USDC)</span>
                <input
                  inputMode="decimal"
                  value={amountInput}
                  onChange={(event) => setAmountInput(event.target.value)}
                  disabled={busy}
                  placeholder="0.00"
                  className="w-full rounded-lg border border-slate-700 bg-slate-950/70 p-2.5 text-sm text-white"
                />
              </label>
              {amountInput.trim() !== "" && !parsed.ok && (
                <p role="alert" className="text-xs text-red-400">
                  {parsed.error}
                </p>
              )}

              {preview && (
                <div
                  className="rounded-xl border border-cyan-500/30 bg-cyan-500/5 p-4 text-sm"
                  data-testid="ratio-preview"
                >
                  <p className="text-xs font-semibold text-cyan-300">Preview — before you confirm</p>
                  <p className="mt-1 text-white">
                    <span data-testid="preview-before">{formatRatio(preview.currentRatioBps)}</span>
                    {" → "}
                    <span className="font-bold" data-testid="preview-after">
                      {formatRatio(preview.resultingRatioBps)}
                    </span>
                  </p>
                  <p className="mt-1 text-xs text-slate-400">
                    Calculated with the same rules as the contract. On a partly repaid loan, part of the added
                    collateral becomes releasable straight away rather than staying locked, and the ratio above
                    already reflects that.
                  </p>
                </div>
              )}

              <button
                type="button"
                onClick={confirm}
                disabled={busy || !preview}
                className="rounded-lg bg-emerald-500 px-5 py-2.5 text-sm font-semibold text-slate-950 disabled:opacity-50"
              >
                {phase === "submitting"
                  ? "Waiting for wallet…"
                  : phase === "confirming"
                    ? "Confirming on-chain…"
                    : "Confirm top-up"}
              </button>
            </div>
          )}
        </section>
      )}

      {phase === "done" && loan && before && (
        <div role="status" className="rounded-xl border border-emerald-500/40 bg-emerald-500/10 p-4" data-testid="top-up-success">
          <p className="font-bold text-emerald-300">Top-up confirmed</p>
          <p className="mt-1 text-sm text-white">
            Added {formatStroops(before.amount)} USDC. Coverage is now{" "}
            <span className="font-bold" data-testid="updated-ratio">
              {formatRatio(loan.onChainRatioBps)}
            </span>{" "}
            (was {formatRatio(before.ratioBps)}).
          </p>
          {txHash && <p className="mt-1 break-all font-mono text-xs text-slate-400">Transaction {txHash}</p>}
        </div>
      )}
    </div>
  );
}
