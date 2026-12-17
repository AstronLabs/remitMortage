"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { UserSearch } from "lucide-react";

interface ManualReviewNoticeProps {
  /** Short sentence on why the applicant is being routed to a reviewer. */
  reason?: string;
}

/**
 * Shown whenever an automated identity check hands the applicant over to a
 * human reviewer. It is never a dead end: the application keeps moving and the
 * applicant is told what happens next.
 */
export default function ManualReviewNotice({ reason }: ManualReviewNoticeProps) {
  return (
    <div role="status" data-testid="manual-review-notice" className="rm-inline-message">
      <UserSearch size={20} aria-hidden="true" />
      <div>
        <strong>We&apos;ll verify your identity manually</strong>
        {reason && <p>{reason}</p>}
        <p>
          A member of our verification team will review your documents, usually within 2 business days.
          Your application stays open in the meantime and we&apos;ll email you if we need anything else.
        </p>
      </div>
    </div>
  );
}
