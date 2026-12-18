"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { useEffect, useId, useState } from "react";
import { Users } from "lucide-react";
import {
  loadCoApplicantInvitation,
  sendCoApplicantInvite,
  validateInviteContact,
  type CoApplicantInvitation,
  type CoApplicantStatus,
  type InviteChannel,
} from "@/lib/coApplicantApi";

export const CO_APPLICANT_POLL_MS = 15_000;

const STATUS_TEXT: Record<CoApplicantStatus, string> = {
  NOT_INVITED: "Not invited",
  INVITED: "Invited",
  IN_PROGRESS: "In progress",
  COMPLETE: "Complete",
};

const STATUS_HINT: Record<CoApplicantStatus, string> = {
  NOT_INVITED: "Invite your co-applicant so they can fill in their own part of the application.",
  INVITED: "We sent the invitation. Your co-applicant has not started yet.",
  IN_PROGRESS: "Your co-applicant has started their section.",
  COMPLETE: "Your co-applicant has finished their section.",
};

interface CoApplicantInviteProps {
  applicationId: string;
  pollIntervalMs?: number;
}

/**
 * Lets the primary applicant invite a co-applicant by email or phone and
 * follow their progress. The co-applicant fills in their section from the
 * invitation link in their own session, never from here.
 */
export default function CoApplicantInvite({ applicationId, pollIntervalMs = CO_APPLICANT_POLL_MS }: CoApplicantInviteProps) {
  const id = useId();
  const [invitation, setInvitation] = useState<CoApplicantInvitation | null>(null);
  const [channel, setChannel] = useState<InviteChannel>("email");
  const [contact, setContact] = useState("");
  const [showError, setShowError] = useState(false);
  const [sending, setSending] = useState(false);
  const [failed, setFailed] = useState(false);

  const status = invitation?.status ?? "NOT_INVITED";
  const waiting = status === "INVITED" || status === "IN_PROGRESS";

  useEffect(() => {
    let cancelled = false;
    loadCoApplicantInvitation(applicationId).then((latest) => {
      if (!cancelled && latest) setInvitation(latest);
    });
    return () => {
      cancelled = true;
    };
  }, [applicationId]);

  // Poll while the co-applicant has been invited but has not finished.
  useEffect(() => {
    if (!waiting) return;
    let cancelled = false;
    const timer = setInterval(() => {
      loadCoApplicantInvitation(applicationId).then((latest) => {
        if (!cancelled && latest) setInvitation(latest);
      });
    }, pollIntervalMs);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [applicationId, waiting, pollIntervalMs]);

  const error = validateInviteContact(channel, contact);

  async function handleSubmit(event: React.FormEvent) {
    event.preventDefault();
    setShowError(true);
    if (error) return;
    setSending(true);
    setFailed(false);
    const result = await sendCoApplicantInvite(applicationId, channel, contact);
    setSending(false);
    if (result) {
      setInvitation(result);
      setContact("");
      setShowError(false);
    } else {
      setFailed(true);
    }
  }

  const fieldId = `${id}-contact`;

  return (
    <section data-testid="co-applicant-invite" aria-labelledby={`${id}-title`} className="rm-workflow-panel">
      <div className="rm-panel-heading">
        <Users size={20} aria-hidden="true" />
        <div>
          <h2 id={`${id}-title`}>Co-applicant</h2>
          <p>{STATUS_HINT[status]}</p>
        </div>
      </div>

      <p role="status" aria-live="polite">
        Status:{" "}
        <strong data-testid="co-applicant-status" data-status={status.toLowerCase()}>
          {STATUS_TEXT[status]}
        </strong>
        {invitation?.contact && status !== "NOT_INVITED" ? <> (sent to {invitation.contact})</> : null}
      </p>

      {status !== "COMPLETE" && (
        <form onSubmit={handleSubmit} noValidate className="rm-form-stack">
          <fieldset>
            <legend>{status === "NOT_INVITED" ? "Send an invitation by" : "Send the invitation again by"}</legend>
            {(["email", "phone"] as const).map((option) => (
              <label key={option} className="mr-4">
                <input
                  type="radio"
                  name={`${id}-channel`}
                  value={option}
                  checked={channel === option}
                  onChange={() => setChannel(option)}
                />{" "}
                {option === "email" ? "Email" : "Phone"}
              </label>
            ))}
          </fieldset>
          <div>
            <label htmlFor={fieldId}>{channel === "email" ? "Co-applicant email" : "Co-applicant phone"}</label>
            <input
              id={fieldId}
              type={channel === "email" ? "email" : "tel"}
              autoComplete="off"
              value={contact}
              onChange={(event) => setContact(event.target.value)}
              aria-invalid={showError && !!error}
              aria-describedby={showError && error ? `${fieldId}-error` : undefined}
            />
            {showError && error && (
              <p id={`${fieldId}-error`} className="text-sm text-red-500">
                {error}
              </p>
            )}
          </div>
          {failed && (
            <p role="alert" className="text-sm text-red-500">
              We could not send the invitation. Please try again.
            </p>
          )}
          <button type="submit" className="btn-primary" disabled={sending}>
            {sending ? "Sending..." : "Send invitation"}
          </button>
        </form>
      )}
    </section>
  );
}
