"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { useCallback, useEffect, useId, useState } from "react";
import { AlertOctagon, CheckCircle2, RefreshCw, ShieldAlert } from "lucide-react";
import {
  blockingKeys,
  isSwapBlocked,
  loadParityReport,
  overriddenKeys,
  triggerSwap,
  type ConfigKeyComparison,
  type ParityLoadResult,
} from "@/lib/blueGreenSwap";

const STATUS_LABEL: Record<ConfigKeyComparison["status"], string> = {
  MATCH: "Match",
  BLOCKING: "Blocking difference",
  APPROVED_OVERRIDE: "Approved override",
};

const STATUS_CLASS: Record<ConfigKeyComparison["status"], string> = {
  MATCH: "text-emerald-400",
  BLOCKING: "text-red-400 font-semibold",
  APPROVED_OVERRIDE: "text-amber-400",
};

function displayValue(v: string | null) {
  return v === null ? <em>not set</em> : <code>{v}</code>;
}

interface BlueGreenSwapConfirmationProps {
  onSwapped?: () => void;
}

/**
 * Shown before a blue-green swap. Lists every configuration key the backend
 * parity check compared, separates blocking differences from documented,
 * approved overrides, and requires an explicit confirmation before the swap
 * button does anything — even when nothing differs.
 */
export default function BlueGreenSwapConfirmation({ onSwapped }: BlueGreenSwapConfirmationProps) {
  const id = useId();
  const [result, setResult] = useState<ParityLoadResult | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [swapping, setSwapping] = useState(false);
  const [swapError, setSwapError] = useState<string | null>(null);
  const [swapped, setSwapped] = useState(false);

  const refresh = useCallback(async () => {
    setResult(null);
    setConfirmed(false);
    setSwapError(null);
    setResult(await loadParityReport());
  }, []);

  useEffect(() => {
    let active = true;
    loadParityReport().then((r) => {
      if (active) setResult(r);
    });
    return () => {
      active = false;
    };
  }, []);

  if (!result) {
    return (
      <section className="rm-workflow-panel" aria-busy="true">
        <p role="status">Running configuration parity check…</p>
      </section>
    );
  }

  if (result.kind === "error") {
    return (
      <section className="rm-workflow-panel" data-testid="swap-check-error">
        <p role="alert">
          The configuration parity check could not be completed, so the swap is blocked. Try again before
          swapping.
        </p>
        <button type="button" className="rm-action-button" onClick={refresh}>
          <RefreshCw size={16} aria-hidden="true" /> Re-run check
        </button>
      </section>
    );
  }

  const { report } = result;
  const blocked = isSwapBlocked(report);
  const blocking = blockingKeys(report);
  const overrides = overriddenKeys(report);
  const differences = blocking.length + overrides.length;

  async function handleSwap() {
    if (blocked || !confirmed) return;
    setSwapping(true);
    setSwapError(null);
    const outcome = await triggerSwap(report.reportId);
    setSwapping(false);
    if (outcome.ok) {
      setSwapped(true);
      onSwapped?.();
    } else {
      setSwapError(outcome.message ?? "The swap was not triggered. Re-run the check and try again.");
    }
  }

  if (swapped) {
    return (
      <section className="rm-workflow-panel" data-testid="swap-triggered">
        <p role="status">
          <CheckCircle2 size={18} aria-hidden="true" /> Swap triggered. Traffic is moving to the idle environment.
        </p>
      </section>
    );
  }

  return (
    <section
      data-testid="blue-green-swap-confirmation"
      data-blocked={blocked}
      aria-labelledby={`${id}-title`}
      className="rm-workflow-panel"
    >
      <div className="rm-panel-heading">
        <ShieldAlert size={20} aria-hidden="true" />
        <div>
          <h2 id={`${id}-title`}>Confirm blue-green swap</h2>
          <p>
            {report.keys.length} configuration {report.keys.length === 1 ? "key" : "keys"} compared
            {report.checkedAt && <> at {new Date(report.checkedAt).toLocaleString()}</>}.
          </p>
        </div>
      </div>

      {blocked ? (
        <div role="alert" data-testid="swap-blocked" className="text-red-400">
          <AlertOctagon size={18} aria-hidden="true" />{" "}
          <strong>Swap blocked.</strong>{" "}
          {blocking.length > 0
            ? `${blocking.length} blocking ${blocking.length === 1 ? "difference" : "differences"} must be resolved first.`
            : "The backend parity check does not allow this swap."}
        </div>
      ) : (
        <p role="status" data-testid="swap-ready">
          {differences === 0
            ? "No configuration differences found."
            : `No blocking differences. ${overrides.length} approved ${overrides.length === 1 ? "override" : "overrides"} will carry over.`}
        </p>
      )}

      <table className="w-full text-sm" data-testid="config-diff-table">
        <thead>
          <tr>
            <th scope="col">Key</th>
            <th scope="col">Blue</th>
            <th scope="col">Green</th>
            <th scope="col">Result</th>
          </tr>
        </thead>
        <tbody>
          {report.keys.map((k) => (
            <tr key={k.key} data-key={k.key} data-status={k.status.toLowerCase()}>
              <th scope="row">
                <code>{k.key}</code>
              </th>
              <td>{displayValue(k.blue)}</td>
              <td>{displayValue(k.green)}</td>
              <td>
                <span className={STATUS_CLASS[k.status]}>
                  {k.status === "BLOCKING" && <AlertOctagon size={14} aria-hidden="true" className="inline" />}{" "}
                  {STATUS_LABEL[k.status]}
                </span>
                {k.override && (
                  <p className="text-xs" data-testid="override-detail">
                    Approved by {k.override.approvedBy}: {k.override.reason}
                    {k.override.reference && <> ({k.override.reference})</>}
                  </p>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>

      <div className="rm-form-stack mt-4">
        <label className="flex items-start gap-2">
          <input
            type="checkbox"
            checked={confirmed}
            disabled={blocked}
            onChange={(e) => setConfirmed(e.target.checked)}
          />
          <span>
            I have reviewed every compared key above and want to swap production traffic to the idle environment.
          </span>
        </label>
        {swapError && (
          <p role="alert" className="text-red-400">
            {swapError}
          </p>
        )}
        <div className="flex flex-wrap gap-3">
          <button
            type="button"
            className="rm-action-button"
            onClick={handleSwap}
            disabled={blocked || !confirmed || swapping}
          >
            {swapping ? "Swapping…" : "Swap environments"}
          </button>
          <button type="button" className="rm-action-button" onClick={refresh} disabled={swapping}>
            <RefreshCw size={16} aria-hidden="true" /> Re-run check
          </button>
        </div>
      </div>
    </section>
  );
}
