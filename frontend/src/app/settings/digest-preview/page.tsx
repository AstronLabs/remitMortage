"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import React from "react";
import dynamic from "next/dynamic";
import Link from "next/link";
import { OptionalWalletProvider, useWallet } from "@/context/WalletContext";
import NotificationDigestPreview from "@/components/NotificationDigestPreview";

const Navbar = dynamic(() => import("@/components/Navbar"), { ssr: false });

export default function DigestPreviewPage() {
  return (
    <OptionalWalletProvider>
      <DigestPreviewPageInner />
    </OptionalWalletProvider>
  );
}

function DigestPreviewPageInner() {
  const { publicKey, activeAddress } = useWallet();
  const userId = activeAddress ?? publicKey ?? null;

  return (
    <div className="min-h-screen bg-[#060913] text-slate-100">
      <Navbar />
      <div className="max-w-4xl mx-auto px-4 sm:px-6 pt-28 pb-16 space-y-6">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-2xl font-bold text-white">Notification Digest Preview</h1>
            <p className="text-sm text-slate-400 mt-1">
              Inspect every notification queued for your upcoming digest before it is sent.
            </p>
          </div>
          <Link href="/settings" className="text-sm text-cyan-400 hover:underline">
            Back to Settings
          </Link>
        </div>

        <NotificationDigestPreview userId={userId} />
      </div>
    </div>
  );
}
