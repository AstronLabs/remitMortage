"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import React from "react";
import dynamic from "next/dynamic";
import Link from "next/link";
import { OptionalWalletProvider, useWallet } from "@/context/WalletContext";
import CustomRoleBuilder from "@/components/admin/CustomRoleBuilder";

const Navbar = dynamic(() => import("@/components/Navbar"), { ssr: false });

const ADMIN_ADDRESS = process.env.NEXT_PUBLIC_ADMIN_ADDRESS ?? "";

export default function AdminRolesPage() {
  return (
    <OptionalWalletProvider>
      <AdminRolesPageInner />
    </OptionalWalletProvider>
  );
}

function AdminRolesPageInner() {
  const { publicKey, isConnected, connect } = useWallet();
  const isAdmin = isConnected && !!publicKey && (!ADMIN_ADDRESS || publicKey === ADMIN_ADDRESS);

  return (
    <div className="min-h-screen bg-[#060913] text-slate-100">
      <Navbar />
      <div className="max-w-7xl mx-auto px-4 sm:px-6 pt-28 pb-16 space-y-6">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-2xl font-bold text-white">Custom Admin Role Builder</h1>
            <p className="text-sm text-slate-400 mt-1">
              Compose fine-grained admin roles from individual permissions or customize a fixed role preset.
            </p>
          </div>
          <Link
            href="/admin"
            className="text-sm text-cyan-400 hover:underline"
          >
            Back to Admin Console
          </Link>
        </div>

        {!isConnected ? (
          <div className="rounded-xl border border-slate-800 bg-slate-900/50 py-14 text-center">
            <p className="text-sm text-slate-300 mb-4">
              Connect a super-admin wallet to build and save custom admin roles.
            </p>
            <button
              type="button"
              onClick={() => connect()}
              className="rounded-lg bg-cyan-500 px-5 py-2.5 text-sm font-semibold text-slate-950"
            >
              Connect Wallet
            </button>
          </div>
        ) : !isAdmin ? (
          <div
            role="alert"
            className="max-w-md mx-auto text-center py-12 px-6 rounded-xl border border-red-500/40 bg-red-500/10"
          >
            <p className="text-base font-bold text-red-400 mb-1">Unauthorized — Admin access only</p>
            <p className="text-sm text-slate-300">
              Only the configured super-admin wallet can construct custom admin roles.
            </p>
          </div>
        ) : (
          <CustomRoleBuilder />
        )}
      </div>
    </div>
  );
}
