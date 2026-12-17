"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { useEffect, useId, useState } from "react";
import {
  emptyCoApplicantSection,
  loadCoApplicantEntry,
  saveCoApplicantSection,
  submitCoApplicantSection,
  validateCoApplicantSection,
  type CoApplicantSectionData,
} from "@/lib/coApplicantApi";

const FIELDS: { key: keyof CoApplicantSectionData; label: string; type: string; inputMode?: "decimal" }[] = [
  { key: "fullName", label: "Your full name", type: "text" },
  { key: "relationship", label: "Relationship to the applicant", type: "text" },
  { key: "monthlyIncome", label: "Your monthly income", type: "text", inputMode: "decimal" },
  { key: "employer", label: "Employer (optional)", type: "text" },
];

type LoadState = "loading" | "ready" | "invalid" | "complete";

/**
 * The co-applicant's own section, opened from their invitation link. It talks
 * to the invitation token endpoints in the co-applicant's session only.
 */
export default function CoApplicantSection({ token }: { token: string }) {
  const id = useId();
  const [state, setState] = useState<LoadState>("loading");
  const [primaryName, setPrimaryName] = useState<string | undefined>();
  const [section, setSection] = useState<CoApplicantSectionData>(emptyCoApplicantSection());
  const [showErrors, setShowErrors] = useState(false);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    loadCoApplicantEntry(token).then((entry) => {
      if (!active) return;
      if (!entry) return setState("invalid");
      setPrimaryName(entry.primaryApplicantName);
      setSection(entry.section);
      setState(entry.status === "COMPLETE" ? "complete" : "ready");
    });
    return () => {
      active = false;
    };
  }, [token]);

  const errors = validateCoApplicantSection(section);
  const valid = Object.keys(errors).length === 0;

  function update(key: keyof CoApplicantSectionData, value: string) {
    setSection((current) => ({ ...current, [key]: value }));
  }

  async function save() {
    setBusy(true);
    const ok = await saveCoApplicantSection(token, section);
    setBusy(false);
    setNotice(ok ? "Your progress is saved." : "We could not save your progress. Please try again.");
  }

  async function handleSubmit(event: React.FormEvent) {
    event.preventDefault();
    setShowErrors(true);
    if (!valid) return;
    setBusy(true);
    const ok = await submitCoApplicantSection(token, section);
    setBusy(false);
    if (ok) setState("complete");
    else setNotice("We could not submit your section. Please try again.");
  }

  if (state === "loading") return <p role="status">Loading your invitation...</p>;

  if (state === "invalid") {
    return (
      <p role="alert" data-testid="co-applicant-invalid">
        This invitation link is not valid for the connected wallet, or it has expired. Ask the applicant
        to send a new invitation.
      </p>
    );
  }

  if (state === "complete") {
    return (
      <p role="status" data-testid="co-applicant-complete">
        Thank you. Your section is complete and the applicant can see that you have finished.
      </p>
    );
  }

  return (
    <form onSubmit={handleSubmit} noValidate className="rm-form-stack" aria-labelledby={`${id}-title`}>
      <h1 id={`${id}-title`}>Your co-applicant section</h1>
      <p>
        {primaryName ? `${primaryName} invited you` : "You were invited"} to apply together. Fill in your own
        details below. The applicant sees only whether you have finished.
      </p>
      {FIELDS.map(({ key, label, type, inputMode }) => {
        const fieldId = `${id}-${key}`;
        const error = showErrors ? errors[key] : undefined;
        return (
          <div key={key}>
            <label htmlFor={fieldId}>{label}</label>
            <input
              id={fieldId}
              type={type}
              inputMode={inputMode}
              autoComplete="off"
              value={section[key]}
              onChange={(event) => update(key, event.target.value)}
              aria-invalid={!!error}
              aria-describedby={error ? `${fieldId}-error` : undefined}
            />
            {error && (
              <p id={`${fieldId}-error`} className="text-sm text-red-500">
                {error}
              </p>
            )}
          </div>
        );
      })}
      {notice && <p role="status">{notice}</p>}
      <div className="flex gap-3">
        <button type="button" className="btn-secondary" onClick={() => void save()} disabled={busy}>
          Save and finish later
        </button>
        <button type="submit" className="btn-primary" disabled={busy}>
          Submit my section
        </button>
      </div>
    </form>
  );
}
