"use client";

import React from "react";

export interface RateBuyDownInfo {
  active: boolean;
  funderName: string;
  temporaryRatePct: number;
  postBuyDownRatePct: number;
  endsAt: string;
  daysRemaining: number;
}

export function isBuyDownReminderDue(info: RateBuyDownInfo): boolean {
  return info.active && info.daysRemaining > 0 && info.daysRemaining <= 30;
}

export function RateBuyDownDisclosure({ buyDown }: { buyDown: RateBuyDownInfo | null | undefined }) {
  if (!buyDown || !buyDown.active || buyDown.daysRemaining <= 0) {
    return null;
  }

  const reminderDue = isBuyDownReminderDue(buyDown);

  return (
    <section
      aria-label="Rate buy-down disclosure"
      className="rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-950"
    >
      <p className="font-semibold">
        Temporary Rate Buy-Down Funded by {buyDown.funderName}
      </p>
      <p className="mt-1">
        Current temporary rate: <strong>{buyDown.temporaryRatePct.toFixed(2)}%</strong>{" "}
        · Post-buy-down rate: <strong>{buyDown.postBuyDownRatePct.toFixed(2)}%</strong>
      </p>
      <p className="mt-1 text-xs text-amber-800">
        Ends on {buyDown.endsAt} ({buyDown.daysRemaining} days remaining).
      </p>
      {reminderDue && (
        <p role="status" className="mt-2 text-xs font-medium text-amber-900">
          Reminder: Your rate buy-down period ends soon and will adjust to{" "}
          {buyDown.postBuyDownRatePct.toFixed(2)}%.
        </p>
      )}
    </section>
  );
}
