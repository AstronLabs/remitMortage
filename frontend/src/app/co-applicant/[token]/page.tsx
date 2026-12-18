"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { useParams } from "next/navigation";
import { OptionalWalletProvider, useWallet } from "@/context/WalletContext";
import CoApplicantSection from "@/components/CoApplicantSection";

/**
 * Entry point for an invited co-applicant (issue #1203). They connect their
 * own wallet, so everything they enter is saved in their own session rather
 * than the primary applicant's.
 */
export default function CoApplicantEntryPage() {
  return (
    <OptionalWalletProvider>
      <CoApplicantEntryPageInner />
    </OptionalWalletProvider>
  );
}

function CoApplicantEntryPageInner() {
  const params = useParams<{ token: string }>();
  const token = typeof params?.token === "string" ? params.token : "";
  const { isConnected, connect } = useWallet();

  return (
    <main id="main-content" className="mx-auto max-w-xl p-6">
      {isConnected ? (
        <CoApplicantSection token={token} />
      ) : (
        <div className="text-center">
          <h1 className="mb-2 text-xl font-bold">You have been invited as a co-applicant</h1>
          <p className="mb-4 text-sm text-[var(--text-secondary)]">
            Connect your own wallet to fill in your section of the application.
          </p>
          <button onClick={() => connect()} className="btn-primary !py-2.5 !px-5">
            Connect Wallet
          </button>
        </div>
      )}
    </main>
  );
}
