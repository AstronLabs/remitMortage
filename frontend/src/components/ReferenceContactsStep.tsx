"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { useEffect, useId, useState } from "react";
import { UserCheck } from "lucide-react";
import {
  MAX_REFERENCE_CONTACTS,
  emptyReferenceContact,
  loadReferenceOutcome,
  submitReferenceContacts,
  validateReferenceContact,
  type ReferenceContact,
  type ReferenceOutcome,
} from "@/lib/referenceContactsApi";

const OUTCOME_TEXT: Record<ReferenceOutcome, string> = {
  PENDING: "We have your references and are contacting them. Nothing else is needed from you.",
  VERIFIED: "Your references have been verified.",
  NOT_VERIFIED: "We could not verify your references. This does not stop your application.",
};

const FIELDS: { key: keyof ReferenceContact; label: string; type: string; autoComplete: string }[] = [
  { key: "name", label: "Full name", type: "text", autoComplete: "off" },
  { key: "relationship", label: "How you know them", type: "text", autoComplete: "off" },
  { key: "email", label: "Email", type: "email", autoComplete: "off" },
  { key: "phone", label: "Phone", type: "tel", autoComplete: "off" },
];

interface ReferenceContactsStepProps {
  applicationId: string;
  /** Called when the applicant skips the step. Skipping never blocks underwriting. */
  onSkip?: () => void;
}

/**
 * Optional underwriting step: the applicant may give one or more reference
 * contacts, or skip. Afterwards only the verification outcome is shown, never
 * any detail of what was discussed with a reference.
 */
export default function ReferenceContactsStep({ applicationId, onSkip }: ReferenceContactsStepProps) {
  const id = useId();
  const [contacts, setContacts] = useState<ReferenceContact[]>([emptyReferenceContact()]);
  const [showErrors, setShowErrors] = useState(false);
  const [skipped, setSkipped] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [failed, setFailed] = useState(false);
  const [outcome, setOutcome] = useState<ReferenceOutcome | null>(null);

  useEffect(() => {
    let active = true;
    loadReferenceOutcome(applicationId).then((result) => {
      if (active) setOutcome(result);
    });
    return () => {
      active = false;
    };
  }, [applicationId]);

  const errors = contacts.map(validateReferenceContact);
  const valid = errors.every((e) => Object.keys(e).length === 0);

  function update(index: number, key: keyof ReferenceContact, value: string) {
    setContacts((current) => current.map((c, i) => (i === index ? { ...c, [key]: value } : c)));
  }

  async function handleSubmit(event: React.FormEvent) {
    event.preventDefault();
    setShowErrors(true);
    if (!valid) return;
    setSubmitting(true);
    setFailed(false);
    const ok = await submitReferenceContacts(applicationId, contacts);
    setSubmitting(false);
    if (ok) setOutcome("PENDING");
    else setFailed(true);
  }

  function handleSkip() {
    setSkipped(true);
    onSkip?.();
  }

  return (
    <section data-testid="reference-contacts-step" aria-labelledby={`${id}-title`} className="rm-workflow-panel">
      <div className="rm-panel-heading">
        <UserCheck size={20} aria-hidden="true" />
        <div>
          <h2 id={`${id}-title`}>
            Reference contacts <span className="text-xs font-normal">(optional)</span>
          </h2>
          <p>
            Underwriters sometimes ask a person who knows you, such as an employer or landlord, to
            confirm details about you. You can skip this step: your application continues either way.
          </p>
        </div>
      </div>

      {outcome ? (
        <p role="status" data-testid="reference-outcome" data-outcome={outcome.toLowerCase()}>
          {OUTCOME_TEXT[outcome]}
        </p>
      ) : skipped ? (
        <p role="status" data-testid="reference-skipped">
          You skipped reference contacts. Your application continues without them.{" "}
          <button type="button" className="underline" onClick={() => setSkipped(false)}>
            Add references instead
          </button>
        </p>
      ) : (
        <form onSubmit={handleSubmit} noValidate className="rm-form-stack">
          {contacts.map((contact, index) => (
            <fieldset key={index} className="space-y-2">
              <legend>Reference {index + 1}</legend>
              {FIELDS.map(({ key, label, type, autoComplete }) => {
                const fieldId = `${id}-${index}-${key}`;
                const error = showErrors ? errors[index][key] : undefined;
                return (
                  <div key={key}>
                    <label htmlFor={fieldId}>{label}</label>
                    <input
                      id={fieldId}
                      type={type}
                      autoComplete={autoComplete}
                      className="input-field w-full"
                      value={contact[key]}
                      aria-invalid={Boolean(error)}
                      aria-describedby={error ? `${fieldId}-error` : undefined}
                      onChange={(e) => update(index, key, e.target.value)}
                    />
                    {error && (
                      <p id={`${fieldId}-error`} className="text-xs text-red-400">
                        {error}
                      </p>
                    )}
                  </div>
                );
              })}
              {contacts.length > 1 && (
                <button
                  type="button"
                  onClick={() => setContacts((current) => current.filter((_, i) => i !== index))}
                >
                  Remove reference {index + 1}
                </button>
              )}
            </fieldset>
          ))}
          {contacts.length < MAX_REFERENCE_CONTACTS && (
            <button type="button" onClick={() => setContacts((current) => [...current, emptyReferenceContact()])}>
              Add another reference
            </button>
          )}
          {failed && (
            <p role="alert" className="text-xs text-red-400">
              We could not send your references. Please try again.
            </p>
          )}
          <div className="flex flex-wrap gap-3">
            <button type="submit" className="rm-action-button" disabled={submitting}>
              {submitting ? "Sending…" : "Submit references"}
            </button>
            <button type="button" className="rm-action-button" onClick={handleSkip} disabled={submitting}>
              Skip this step
            </button>
          </div>
        </form>
      )}
    </section>
  );
}
