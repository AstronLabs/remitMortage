"use client";

import React, { useState } from "react";

export type BankAccountStatus = "pending" | "enabled";

export interface MicroDepositConfirmResult {
  verified: boolean;
  remainingAttempts: number;
}

export interface MicroDepositConfirmationProps {
  accountLabel: string;
  initialRemainingAttempts: number;
  onConfirm: (
    amount1: number,
    amount2: number,
  ) => Promise<MicroDepositConfirmResult>;
  onResend?: () => Promise<{ remainingAttempts: number } | void>;
}

export function MicroDepositConfirmation({
  accountLabel,
  initialRemainingAttempts,
  onConfirm,
  onResend,
}: MicroDepositConfirmationProps) {
  const [amount1, setAmount1] = useState("");
  const [amount2, setAmount2] = useState("");
  const [status, setStatus] = useState<BankAccountStatus>("pending");
  const [remainingAttempts, setRemainingAttempts] = useState(
    initialRemainingAttempts,
  );
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (remainingAttempts <= 0 || submitting || status === "enabled") return;

    const val1 = Number(amount1);
    const val2 = Number(amount2);
    if (!Number.isFinite(val1) || !Number.isFinite(val2) || val1 <= 0 || val2 <= 0) {
      setError("Enter both micro-deposit amounts.");
      return;
    }

    setSubmitting(true);
    setError(null);
    try {
      const result = await onConfirm(val1, val2);
      setRemainingAttempts(result.remainingAttempts);
      if (result.verified) {
        setStatus("enabled");
      } else {
        setError("Amounts did not match. Please try again.");
      }
    } finally {
      setSubmitting(false);
    }
  }

  async function handleResend() {
    if (!onResend || submitting) return;
    setSubmitting(true);
    setError(null);
    try {
      const res = await onResend();
      setRemainingAttempts(res?.remainingAttempts ?? initialRemainingAttempts);
      setAmount1("");
      setAmount2("");
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <section className="rounded-lg border p-4">
      <div className="flex items-center justify-between">
        <h3 className="text-base font-semibold">Verify {accountLabel}</h3>
        <span data-testid="account-status" className="text-sm font-medium">
          Status: {status === "enabled" ? "Enabled for payments" : "Pending verification"}
        </span>
      </div>

      {status === "enabled" ? (
        <p role="status" className="mt-3 text-sm text-green-700">
          Bank account verified and enabled for payments.
        </p>
      ) : (
        <form onSubmit={handleSubmit} className="mt-3 space-y-3">
          <p data-testid="remaining-attempts" className="text-sm text-gray-700">
            Remaining confirmation attempts: {remainingAttempts}
          </p>

          {remainingAttempts > 0 ? (
            <>
              <div className="flex gap-2">
                <input
                  type="number"
                  step="0.01"
                  aria-label="First micro-deposit amount"
                  value={amount1}
                  onChange={(e) => setAmount1(e.target.value)}
                  className="rounded border px-3 py-1.5 text-sm"
                />
                <input
                  type="number"
                  step="0.01"
                  aria-label="Second micro-deposit amount"
                  value={amount2}
                  onChange={(e) => setAmount2(e.target.value)}
                  className="rounded border px-3 py-1.5 text-sm"
                />
              </div>
              {error && (
                <p role="alert" className="text-sm text-red-600">
                  {error}
                </p>
              )}
              <button
                type="submit"
                disabled={submitting}
                className="rounded bg-blue-600 px-4 py-1.5 text-sm font-medium text-white"
              >
                Confirm Amounts
              </button>
            </>
          ) : (
            <button
              type="button"
              onClick={handleResend}
              disabled={submitting}
              className="rounded bg-amber-600 px-4 py-1.5 text-sm font-medium text-white"
            >
              Resend Micro-Deposits
            </button>
          )}
        </form>
      )}
    </section>
  );
}

export default MicroDepositConfirmation;
