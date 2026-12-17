"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { useCallback, useEffect, useState } from "react";
import { useWallet, OptionalWalletProvider } from "@/context/WalletContext";
import ApplicantMergeReview, {
  type ApplicantRecord,
} from "@/components/admin/ApplicantMergeReview";

const ADMIN_ADDRESS = process.env.NEXT_PUBLIC_ADMIN_ADDRESS ?? "";

interface FlaggedMergePair {
  id: string;
  recordA: ApplicantRecord;
  recordB: ApplicantRecord;
  fieldLabels: Record<string, string>;
  survivingId: string;
}

export default function ApplicantMergesAdminPage() {
  return (
    <OptionalWalletProvider>
      <ApplicantMergesAdminPageInner />
    </OptionalWalletProvider>
  );
}

function ApplicantMergesAdminPageInner() {
  const { publicKey, isConnected, connect } = useWallet();
  const isAdmin = isConnected && !!publicKey && publicKey === ADMIN_ADDRESS;
  const [pairs, setPairs] = useState<FlaggedMergePair[]>([]);

  const load = useCallback(async () => {
    const response = await fetch("/api/admin/applicant-merges");
    if (!response.ok) return;
    const data = await response.json();
    setPairs(Array.isArray(data.pairs) ? data.pairs : []);
  }, []);

  useEffect(() => {
    if (isAdmin) void load();
  }, [isAdmin, load]);

  if (!isConnected) {
    return (
      <div className="p-6 text-center">
        <p className="mb-4 text-sm text-[var(--text-secondary)]">
          Connect the admin wallet to review suggested applicant merges.
        </p>
        <button onClick={() => connect()} className="btn-primary !py-2.5 !px-5">
          Connect Wallet
        </button>
      </div>
    );
  }

  if (!isAdmin) {
    return (
      <div role="alert" className="mx-auto max-w-md p-6 text-center">
        <p className="mb-1 text-lg font-bold text-red-400">Unauthorized — Admin access only</p>
        <p className="text-sm text-[var(--text-secondary)]">
          The connected wallet is not the configured protocol administrator.
        </p>
      </div>
    );
  }

  async function resolve(pairId: string, action: "confirm" | "dismiss" | "request_info") {
    const response = await fetch(`/api/admin/applicant-merges/${pairId}`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ action }),
    });
    if (!response.ok) return;
    await load();
  }

  const current = pairs[0];

  return (
    <div className="mx-auto max-w-4xl p-6 md:p-8">
      <h1 className="mb-6 text-lg font-bold">Suggested Applicant Merges</h1>
      {!current ? (
        <p className="text-sm text-[var(--text-muted)]">No flagged pairs awaiting review.</p>
      ) : (
        <ApplicantMergeReview
          recordA={current.recordA}
          recordB={current.recordB}
          fieldLabels={current.fieldLabels}
          survivingId={current.survivingId}
          onConfirm={() => resolve(current.id, "confirm")}
          onDismiss={() => resolve(current.id, "dismiss")}
          onRequestInfo={() => resolve(current.id, "request_info")}
        />
      )}
      {pairs.length > 1 && (
        <p className="mt-4 text-xs text-[var(--text-muted)]">
          {pairs.length - 1} more {pairs.length - 1 === 1 ? "pair" : "pairs"} awaiting review.
        </p>
      )}
    </div>
  );
}
