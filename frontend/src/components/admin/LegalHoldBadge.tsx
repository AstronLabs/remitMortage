"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import React from "react";
import { ShieldAlert } from "lucide-react";
import { activeHolds, reasonLabel, type HeldRecord } from "@/lib/legalHold";

/**
 * Shown on any record that is under an active legal hold: states that it is
 * exempt from automated purging, and why. Renders nothing for a record with
 * no active hold. Use it everywhere the record is shown to staff.
 */
export default function LegalHoldBadge({ record }: { record: Pick<HeldRecord, "holds"> }) {
  const holds = activeHolds(record);
  if (holds.length === 0) return null;

  return (
    <div
      role="status"
      data-testid="legal-hold-badge"
      className="rounded-xl border border-amber-500/40 bg-amber-500/10 p-4 text-sm text-amber-100"
    >
      <p className="flex items-center gap-2 font-bold text-amber-300">
        <ShieldAlert aria-hidden="true" className="h-4 w-4" />
        Legal hold active
      </p>
      <p className="mt-1 text-xs">
        This record is exempt from automated retention purging and cannot be erased while a hold is active.
      </p>
      <ul className="mt-2 space-y-1 text-xs">
        {holds.map((hold) => (
          <li key={hold.holdId} data-testid="legal-hold-reason">
            <span className="font-semibold">Reason:</span> {reasonLabel(hold.reason)}
            <span className="text-amber-200/70">
              {" "}
              · placed {new Date(hold.createdAt).toLocaleDateString("en-US")}
              {hold.createdBy === "system" ? " automatically" : ""}
              {hold.expiresAt ? ` · expires ${new Date(hold.expiresAt).toLocaleDateString("en-US")}` : ""}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}
