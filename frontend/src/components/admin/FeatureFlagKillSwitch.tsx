"use client";

import React, { useState } from "react";

export interface FeatureFlagKillSwitchProps {
  flagName: string;
  adminActor: string;
  initialDisabled?: boolean;
  initialDisabledBy?: string | null;
  onKillSwitch?: (flagName: string, disabledBy: string) => Promise<void> | void;
}

export function FeatureFlagKillSwitch({
  flagName,
  adminActor,
  initialDisabled = false,
  initialDisabledBy = null,
  onKillSwitch,
}: FeatureFlagKillSwitchProps) {
  const [confirmationText, setConfirmationText] = useState("");
  const [isDisabled, setIsDisabled] = useState(initialDisabled);
  const [disabledBy, setDisabledBy] = useState<string | null>(initialDisabledBy);
  const [submitting, setSubmitting] = useState(false);

  const isConfirmed = confirmationText.trim() === flagName;

  async function handleTrigger() {
    if (!isConfirmed || submitting || isDisabled) return;
    setSubmitting(true);
    try {
      await onKillSwitch?.(flagName, adminActor);
      setIsDisabled(true);
      setDisabledBy(adminActor);
      setConfirmationText("");
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <section
      aria-label={`Emergency kill switch for ${flagName}`}
      className="rounded-lg border-2 border-red-500 bg-red-50 p-4"
    >
      <h3 className="text-sm font-bold text-red-900">
        Emergency Kill Switch: {flagName}
      </h3>
      <p className="mt-1 text-xs text-red-800">
        Type <code>{flagName}</code> below to disable this flag everywhere immediately.
      </p>

      {isDisabled ? (
        <div role="status" className="mt-3 text-sm font-medium text-red-900">
          Status: Disabled everywhere by {disabledBy ?? "admin"}
        </div>
      ) : (
        <div className="mt-3 flex flex-col gap-2 sm:flex-row sm:items-center">
          <input
            type="text"
            aria-label="Confirm flag name"
            placeholder={`Type ${flagName} to confirm`}
            value={confirmationText}
            onChange={(e) => setConfirmationText(e.target.value)}
            className="rounded border border-red-300 bg-white px-3 py-1.5 text-sm"
          />
          <button
            type="button"
            disabled={!isConfirmed || submitting}
            onClick={handleTrigger}
            className="rounded bg-red-700 px-4 py-1.5 text-sm font-semibold text-white disabled:cursor-not-allowed disabled:opacity-50"
          >
            {submitting ? "Disabling..." : "Disable Everywhere"}
          </button>
        </div>
      )}
    </section>
  );
}

export default FeatureFlagKillSwitch;
