"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import dynamic from "next/dynamic";
import { useParams } from "next/navigation";
import { OptionalWalletProvider, useWallet } from "@/context/WalletContext";
import SyndicateDetailView from "@/components/investor/SyndicateDetailView";

const Navbar = dynamic(() => import("@/components/Navbar"), { ssr: false });

function SyndicatePageInner() {
  const { loanId } = useParams<{ loanId: string }>();
  const { publicKey, isConnected, connect } = useWallet();
  return (
    <main className="rm-app-page rm-workflow-page min-h-screen">
      <Navbar />
      <div className="rm-workflow-shell">
        <header className="rm-workflow-header">
          <span>Syndicated loan</span>
          <h1>Syndicate participants</h1>
        </header>
        {!isConnected && (
          <button className="rm-action-button" onClick={() => connect()}>
            Connect wallet
          </button>
        )}
        <SyndicateDetailView loanId={loanId} viewerAddress={isConnected ? publicKey : null} />
      </div>
    </main>
  );
}

export default function SyndicatePage() {
  return (
    <OptionalWalletProvider>
      <SyndicatePageInner />
    </OptionalWalletProvider>
  );
}
