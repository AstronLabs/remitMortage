"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import React, { useState } from "react";
import ConfirmationDialog from "@/components/ConfirmationDialog";
import LegalHoldBadge from "@/components/admin/LegalHoldBadge";
import {
  LEGAL_HOLD_REASONS,
  LEGAL_HOLD_REASON_LABELS,
  RELEASE_CONFIRMATION_TEXT,
  RELEASE_EXPOSURE_WARNING,
  activeHolds,
  legalHoldApi,
  reasonLabel,
  validatePlaceHold,
  type HeldRecord,
  type LegalHold,
  type LegalHoldApi,
} from "@/lib/legalHold";

interface LegalHoldPanelProps {
  record: HeldRecord;
  onChange: (record: HeldRecord) => void;
  api?: LegalHoldApi;
}

/** Place and release legal holds on a record (issue #1292). */
export default function LegalHoldPanel({ record, onChange, api = legalHoldApi }: LegalHoldPanelProps) {
  const [reason, setReason] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [placing, setPlacing] = useState(false);
  const [releasing, setReleasing] = useState<LegalHold | null>(null);

  const holds = activeHolds(record);

  async function handlePlace(event: React.FormEvent) {
    event.preventDefault();
    if (placing) return;
    const invalid = validatePlaceHold(reason);
    if (invalid) {
      setError(invalid);
      return;
    }
    setError(null);
    setPlacing(true);
    try {
      const updated = await api.placeHold(record.requestId, reason as (typeof LEGAL_HOLD_REASONS)[number]);
      onChange(updated);
      setReason("");
    } catch (err) {
      setError(err instanceof Error ? err.message : "The legal hold could not be placed.");
    } finally {
      setPlacing(false);
    }
  }

  async function confirmRelease() {
    if (!releasing) return;
    // Thrown errors are shown inside the dialog by ConfirmationDialog.
    const updated = await api.releaseHold(record.requestId, releasing.holdId);
    onChange(updated);
  }

  return (
    <section aria-label="Legal holds" className="space-y-4" data-testid="legal-hold-panel">
      <div>
        <p className="text-xs text-slate-400">Record</p>
        <p className="font-mono text-sm text-white break-all">{record.requestId}</p>
        <p className="text-xs text-slate-400 mt-1">
          Wallet <span className="font-mono">{record.walletAddress}</span> · status {record.status}
        </p>
      </div>

      <LegalHoldBadge record={record} />

      {holds.length > 0 && (
        <ul className="space-y-2">
          {holds.map((hold) => (
            <li
              key={hold.holdId}
              className="flex flex-col gap-2 rounded-xl border border-slate-800 bg-slate-950/40 p-4 sm:flex-row sm:items-center sm:justify-between"
            >
              <span className="text-sm text-white">{reasonLabel(hold.reason)}</span>
              <button
                type="button"
                onClick={() => setReleasing(hold)}
                aria-label={`Release hold: ${reasonLabel(hold.reason)}`}
                className="rounded-lg border border-red-500/50 px-3 py-1.5 text-xs font-semibold text-red-300 hover:bg-red-500/10"
              >
                Release hold
              </button>
            </li>
          ))}
        </ul>
      )}

      <form onSubmit={handlePlace} className="space-y-3 rounded-xl border border-slate-800 bg-slate-950/40 p-4">
        <label className="block space-y-1.5">
          <span className="text-xs font-semibold text-slate-300">Reason for legal hold (required)</span>
          <select
            value={reason}
            onChange={(event) => {
              setReason(event.target.value);
              setError(null);
            }}
            required
            className="w-full rounded-lg border border-slate-700 bg-slate-950/70 p-2.5 text-sm text-white"
          >
            <option value="">Select a reason…</option>
            {LEGAL_HOLD_REASONS.map((value) => (
              <option key={value} value={value}>
                {LEGAL_HOLD_REASON_LABELS[value]}
              </option>
            ))}
          </select>
        </label>
        {error && (
          <p role="alert" className="text-xs text-red-400">
            {error}
          </p>
        )}
        <button
          type="submit"
          disabled={placing}
          className="rounded-lg bg-amber-500 px-4 py-2 text-xs font-semibold text-slate-950 disabled:opacity-50"
        >
          {placing ? "Placing hold…" : "Place legal hold"}
        </button>
      </form>

      <ConfirmationDialog
        isOpen={releasing !== null}
        title="Release legal hold?"
        description={
          <>
            <p>{RELEASE_EXPOSURE_WARNING}</p>
            {releasing && (
              <p className="mt-2">
                Hold being released: <strong>{reasonLabel(releasing.reason)}</strong>
              </p>
            )}
          </>
        }
        confirmLabel="Release hold"
        confirmationText={RELEASE_CONFIRMATION_TEXT}
        onConfirm={confirmRelease}
        onCancel={() => setReleasing(null)}
      />
    </section>
  );
}
