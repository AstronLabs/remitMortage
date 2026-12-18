"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { useWallet, OptionalWalletProvider } from "@/context/WalletContext";
import ExportJobsList from "@/components/admin/ExportJobsList";

const ADMIN_ADDRESS = process.env.NEXT_PUBLIC_ADMIN_ADDRESS ?? "";

export default function AdminExportsPage() {
  return (
    <OptionalWalletProvider>
      <AdminExportsPageInner />
    </OptionalWalletProvider>
  );
}

function AdminExportsPageInner() {
  const { publicKey, isConnected, connect } = useWallet();
  const isAdmin = isConnected && !!publicKey && publicKey === ADMIN_ADDRESS;

  if (!isConnected) {
    return (
      <div className="p-6 text-center">
        <p className="mb-4 text-sm text-[var(--text-secondary)]">Connect the admin wallet to see your exports.</p>
        <button onClick={() => connect()} className="btn-primary !py-2.5 !px-5">
          Connect Wallet
        </button>
      </div>
    );
  }

  if (!isAdmin) {
    return (
      <div role="alert" className="mx-auto max-w-md p-6 text-center">
        <p className="mb-1 text-lg font-bold text-red-400">Unauthorized: admin access only</p>
        <p className="text-sm text-[var(--text-secondary)]">
          The connected wallet is not the configured protocol administrator.
        </p>
      </div>
    );
  }

  return (
    <main id="main-content" className="mx-auto max-w-4xl p-6">
      <h1 className="mb-2 text-2xl font-bold">My exports</h1>
      <p className="mb-4 text-sm text-[var(--text-secondary)]">
        Large exports run in the background. This page shows only the exports you requested.
      </p>
      <ExportJobsList />
    </main>
  );
}
