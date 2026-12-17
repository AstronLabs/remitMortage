"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import React, { useState } from "react";
import dynamic from "next/dynamic";
import Link from "next/link";
import { OptionalWalletProvider, useWallet } from "@/context/WalletContext";
import LegalHoldPanel from "@/components/admin/LegalHoldPanel";
import { legalHoldApi, type HeldRecord } from "@/lib/legalHold";

const Navbar = dynamic(() => import("@/components/Navbar"), { ssr: false });

const ADMIN_ADDRESS = process.env.NEXT_PUBLIC_ADMIN_ADDRESS ?? "";

export default function AdminLegalHoldsPage() {
  return (
    <OptionalWalletProvider>
      <AdminLegalHoldsPageInner />
    </OptionalWalletProvider>
  );
}

function AdminLegalHoldsPageInner() {
  const { publicKey, isConnected, connect } = useWallet();
  const isAdmin = isConnected && !!publicKey && (!ADMIN_ADDRESS || publicKey === ADMIN_ADDRESS);
  const [requestId, setRequestId] = useState("");
  const [record, setRecord] = useState<HeldRecord | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  async function lookup(event: React.FormEvent) {
    event.preventDefault();
    const id = requestId.trim();
    if (!id) return;
    setLoading(true);
    setError(null);
    try {
      setRecord(await legalHoldApi.getRecord(id));
    } catch (err) {
      setRecord(null);
      setError(err instanceof Error ? err.message : "The record could not be loaded.");
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="min-h-screen bg-[#060913] text-slate-100">
      <Navbar />
      <div className="max-w-3xl mx-auto px-4 sm:px-6 pt-28 pb-16 space-y-6">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-2xl font-bold text-white">Legal Holds</h1>
            <p className="text-sm text-slate-400 mt-1">
              Place or release a legal hold on a record. A held record is exempt from automated retention purging.
            </p>
          </div>
          <Link href="/admin" className="text-sm text-cyan-400 hover:underline">
            Back to Admin Console
          </Link>
        </div>

        {!isConnected ? (
          <div className="rounded-xl border border-slate-800 bg-slate-900/50 py-14 text-center">
            <p className="text-sm text-slate-300 mb-4">Connect an admin wallet to manage legal holds.</p>
            <button
              type="button"
              onClick={() => connect()}
              className="rounded-lg bg-cyan-500 px-5 py-2.5 text-sm font-semibold text-slate-950"
            >
              Connect Wallet
            </button>
          </div>
        ) : !isAdmin ? (
          <div role="alert" className="rounded-xl border border-red-500/40 bg-red-500/10 px-6 py-10 text-center">
            <p className="text-base font-bold text-red-400 mb-1">Unauthorized — Admin access only</p>
            <p className="text-sm text-slate-300">Only an admin wallet can place or release legal holds.</p>
          </div>
        ) : (
          <>
            <form onSubmit={lookup} className="flex flex-col gap-3 sm:flex-row">
              <label className="flex-1">
                <span className="sr-only">Record ID</span>
                <input
                  value={requestId}
                  onChange={(event) => setRequestId(event.target.value)}
                  placeholder="Erasure request ID"
                  className="w-full rounded-lg border border-slate-700 bg-slate-950/70 p-2.5 font-mono text-sm text-white"
                />
              </label>
              <button
                type="submit"
                disabled={loading || !requestId.trim()}
                className="rounded-lg bg-cyan-500 px-5 py-2.5 text-sm font-semibold text-slate-950 disabled:opacity-50"
              >
                {loading ? "Loading…" : "Open record"}
              </button>
            </form>
            {error && (
              <p role="alert" className="text-sm text-red-400">
                {error}
              </p>
            )}
            {record && <LegalHoldPanel record={record} onChange={setRecord} />}
          </>
        )}
      </div>
    </div>
  );
}
