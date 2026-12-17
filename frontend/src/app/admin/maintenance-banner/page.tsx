"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { useCallback, useEffect, useState } from "react";
import { useWallet, OptionalWalletProvider } from "@/context/WalletContext";
import MaintenanceBannerScheduler, {
  type BannerDraft,
  type ScheduledBanner,
} from "@/components/admin/MaintenanceBannerScheduler";

// The admin wallet authorized to manage the maintenance banner schedule,
// same gate as the main admin page.
const ADMIN_ADDRESS = process.env.NEXT_PUBLIC_ADMIN_ADDRESS ?? "";

export default function MaintenanceBannerAdminPage() {
  return (
    <OptionalWalletProvider>
      <MaintenanceBannerAdminPageInner />
    </OptionalWalletProvider>
  );
}

function MaintenanceBannerAdminPageInner() {
  const { publicKey, isConnected, connect } = useWallet();
  const isAdmin = isConnected && !!publicKey && publicKey === ADMIN_ADDRESS;
  const [banners, setBanners] = useState<ScheduledBanner[]>([]);

  const load = useCallback(async () => {
    const response = await fetch("/api/admin/maintenance-banners");
    if (!response.ok) return;
    const data = await response.json();
    setBanners(Array.isArray(data.banners) ? data.banners : []);
  }, []);

  useEffect(() => {
    if (isAdmin) void load();
  }, [isAdmin, load]);

  if (!isConnected) {
    return (
      <div className="p-6 text-center">
        <p className="mb-4 text-sm text-[var(--text-secondary)]">
          Connect the admin wallet to manage the maintenance banner schedule.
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

  async function createBanner(draft: BannerDraft) {
    const response = await fetch("/api/admin/maintenance-banners", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(draft),
    });
    if (!response.ok) throw new Error("create failed");
    await load();
  }

  async function editBanner(id: string, draft: BannerDraft) {
    const response = await fetch(`/api/admin/maintenance-banners/${id}`, {
      method: "PATCH",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(draft),
    });
    if (!response.ok) throw new Error("edit failed");
    await load();
  }

  async function cancelBanner(id: string) {
    const response = await fetch(`/api/admin/maintenance-banners/${id}`, {
      method: "DELETE",
    });
    if (!response.ok) return;
    await load();
  }

  return (
    <div className="mx-auto max-w-2xl p-6 md:p-8">
      <h1 className="mb-6 text-lg font-bold">Maintenance Banner Schedule</h1>
      <MaintenanceBannerScheduler
        banners={banners}
        onCreate={createBanner}
        onEdit={editBanner}
        onCancel={cancelBanner}
      />
    </div>
  );
}
