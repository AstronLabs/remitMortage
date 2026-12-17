"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

export const dynamic = "force-dynamic";

import React from "react";
import loadDynamic from "next/dynamic";
import { useSearchParams } from "next/navigation";
import { OptionalWalletProvider, useWallet } from "@/context/WalletContext";
import CollateralTopUp from "@/components/CollateralTopUp";
import { sorobanCollateralChain } from "@/lib/collateralChain";

const Navbar = loadDynamic(() => import("@/components/Navbar"), { ssr: false });

export default function CollateralTopUpPage() {
  return (
    <OptionalWalletProvider>
      <Inner />
    </OptionalWalletProvider>
  );
}

function Inner() {
  const { publicKey, isConnected, connect } = useWallet();
  const params = useSearchParams();

  return (
    <div className="min-h-screen bg-[#060913] text-slate-100">
      <Navbar />
      <main className="max-w-2xl mx-auto px-4 sm:px-6 pt-28 pb-16 space-y-6">
        <div>
          <h1 className="text-2xl font-bold text-white">Add Collateral</h1>
          <p className="text-sm text-slate-400 mt-1">
            Add collateral to an active loan to raise its loan-to-value coverage. You can see the resulting
            ratio before you confirm.
          </p>
        </div>
        {!isConnected || !publicKey ? (
          <div className="rounded-xl border border-slate-800 bg-slate-900/50 py-14 text-center">
            <p className="text-sm text-slate-300 mb-4">Connect your wallet to add collateral.</p>
            <button
              type="button"
              onClick={() => connect()}
              className="rounded-lg bg-cyan-500 px-5 py-2.5 text-sm font-semibold text-slate-950"
            >
              Connect Wallet
            </button>
          </div>
        ) : (
          <CollateralTopUp
            account={publicKey}
            chain={sorobanCollateralChain}
            initialLoanId={params.get("loanId") ?? ""}
          />
        )}
      </main>
    </div>
  );
}
