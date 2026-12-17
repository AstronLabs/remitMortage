"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { useEffect, useId, useState } from "react";
import { Lock, Users } from "lucide-react";
import {
  computeShareBps,
  formatBps,
  formatStroops,
  loadSyndicate,
  totalAllocatedStroops,
  type SyndicateLoadResult,
} from "@/lib/syndicateApi";

const REPAYMENT_STATUS: Record<"ON_TIME" | "LATE" | "MISSED", string> = {
  ON_TIME: "On time",
  LATE: "Late",
  MISSED: "Missed",
};

function shortAddress(address: string) {
  return address.length > 12 ? `${address.slice(0, 6)}…${address.slice(-4)}` : address;
}

interface SyndicateDetailViewProps {
  loanId: string;
  /** Connected wallet address of the viewer; null when no wallet is connected. */
  viewerAddress: string | null;
}

/**
 * Syndicate detail for a jointly funded loan: who is in the syndicate, each
 * participant's share of the recorded allocation, the loan's terms and its
 * repayment history. Only rendered for the loan's own participants.
 */
export default function SyndicateDetailView({ loanId, viewerAddress }: SyndicateDetailViewProps) {
  const id = useId();
  const requestKey = `${loanId}|${viewerAddress ?? ""}`;
  // Tagged with the request it answers, so a stale result is never shown
  // after the loan or the connected wallet changes.
  const [loaded, setLoaded] = useState<{ key: string; result: SyndicateLoadResult } | null>(null);
  const result = loaded?.key === requestKey ? loaded.result : null;

  useEffect(() => {
    if (!viewerAddress) return;
    let active = true;
    const key = `${loanId}|${viewerAddress}`;
    loadSyndicate(loanId, viewerAddress).then((r) => {
      if (active) setLoaded({ key, result: r });
    });
    return () => {
      active = false;
    };
  }, [loanId, viewerAddress]);

  if (!viewerAddress) {
    return (
      <section className="rm-workflow-panel" data-testid="syndicate-connect">
        <p>Connect the wallet you invested with to view this syndicate.</p>
      </section>
    );
  }

  if (!result) {
    return (
      <section className="rm-workflow-panel" aria-busy="true">
        <p role="status">Loading syndicate…</p>
      </section>
    );
  }

  if (result.kind !== "ok") {
    const text =
      result.kind === "error"
        ? "We couldn't load this syndicate right now. Please try again later."
        : "This syndicate is only visible to the investors funding it.";
    return (
      <section className="rm-workflow-panel" data-testid="syndicate-denied" data-reason={result.kind}>
        <div className="rm-panel-heading">
          <Lock size={20} aria-hidden="true" />
          <div>
            <h2>Syndicate unavailable</h2>
            <p role={result.kind === "error" ? "alert" : "status"}>{text}</p>
          </div>
        </div>
      </section>
    );
  }

  const { syndicate } = result;
  const shares = computeShareBps(syndicate.participants);
  const total = totalAllocatedStroops(syndicate.participants);

  return (
    <section data-testid="syndicate-detail" aria-labelledby={`${id}-title`} className="rm-workflow-panel">
      <div className="rm-panel-heading">
        <Users size={20} aria-hidden="true" />
        <div>
          <h2 id={`${id}-title`}>Syndicate for loan {syndicate.loanId}</h2>
          <p>Every investor funding this loan, with their share of the recorded allocation.</p>
        </div>
      </div>

      <dl className="grid grid-cols-2 gap-3 sm:grid-cols-4" data-testid="syndicate-terms">
        <div>
          <dt>Principal</dt>
          <dd>{formatStroops(syndicate.principalStroops)}</dd>
        </div>
        <div>
          <dt>Interest rate</dt>
          <dd>{formatBps(syndicate.interestRateBps)}</dd>
        </div>
        <div>
          <dt>Term</dt>
          <dd>{syndicate.termMonths} months</dd>
        </div>
        <div>
          <dt>Status</dt>
          <dd>{syndicate.status}</dd>
        </div>
      </dl>

      <table className="w-full text-sm" data-testid="syndicate-participants">
        <caption className="text-left font-semibold">Participants</caption>
        <thead>
          <tr>
            <th scope="col">Investor</th>
            <th scope="col">Allocation</th>
            <th scope="col">Share</th>
          </tr>
        </thead>
        <tbody>
          {syndicate.participants.map((p, i) => (
            <tr key={p.address} data-address={p.address}>
              <td title={p.address}>
                {shortAddress(p.address)}
                {p.address === viewerAddress && <span className="ml-1 text-xs">(you)</span>}
              </td>
              <td>{formatStroops(p.allocatedStroops)}</td>
              <td data-testid="participant-share">{formatBps(shares[i])}</td>
            </tr>
          ))}
        </tbody>
        <tfoot>
          <tr>
            <th scope="row">Total</th>
            <td>{formatStroops(total)}</td>
            <td>{formatBps(shares.reduce((a, b) => a + b, 0))}</td>
          </tr>
        </tfoot>
      </table>

      <h3 className="mt-4 font-semibold">Repayment history</h3>
      {syndicate.repayments.length === 0 ? (
        <p data-testid="syndicate-no-repayments">No repayments recorded yet.</p>
      ) : (
        <table className="w-full text-sm" data-testid="syndicate-repayments">
          <thead>
            <tr>
              <th scope="col">Date</th>
              <th scope="col">Amount</th>
              <th scope="col">Status</th>
            </tr>
          </thead>
          <tbody>
            {syndicate.repayments.map((r, i) => (
              <tr key={`${r.paidAt}-${i}`}>
                <td>{new Date(r.paidAt).toLocaleDateString()}</td>
                <td>{formatStroops(r.amountStroops)}</td>
                <td>{REPAYMENT_STATUS[r.status]}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </section>
  );
}
