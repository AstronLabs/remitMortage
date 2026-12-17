"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { useWallet, OptionalWalletProvider } from "@/context/WalletContext";
import BlueGreenSwapConfirmation from "@/components/admin/BlueGreenSwapConfirmation";

// Same admin gate as the other admin pages.
const ADMIN_ADDRESS = process.env.NEXT_PUBLIC_ADMIN_ADDRESS ?? "";

export default function DeploymentsAdminPage() {
  return (
    <OptionalWalletProvider>
      <DeploymentsAdminPageInner />
    </OptionalWalletProvider>
  );
}

function DeploymentsAdminPageInner() {
  const { publicKey, isConnected, connect } = useWallet();
  const isAdmin = isConnected && !!publicKey && publicKey === ADMIN_ADDRESS;

  if (!isConnected) {
    return (
      <div className="p-6 text-center">
        <p className="mb-4 text-sm text-[var(--text-secondary)]">
          Connect the admin wallet to manage blue-green deployments.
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

  return (
    <div className="mx-auto max-w-3xl p-6 md:p-8">
      <h1 className="mb-6 text-lg font-bold">Blue-Green Deployment</h1>
      <BlueGreenSwapConfirmation />
    </div>
  );
}
