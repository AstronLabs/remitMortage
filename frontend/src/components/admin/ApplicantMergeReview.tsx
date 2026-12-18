"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import React, { useMemo } from "react";

export interface ApplicantRecord {
  id: string;
  /** Field key → display value. Both records are compared key by key. */
  fields: Record<string, string>;
}

interface ApplicantMergeReviewProps {
  recordA: ApplicantRecord;
  recordB: ApplicantRecord;
  /** Field key → human-readable label, in display order. */
  fieldLabels: Record<string, string>;
  /** The id of the record that will remain after the merge. */
  survivingId: ApplicantRecord["id"];
  onConfirm: () => void | Promise<void>;
  onDismiss: () => void | Promise<void>;
  onRequestInfo: () => void | Promise<void>;
}

/**
 * Side-by-side review of a suggested applicant-duplicate merge (#1209).
 * Every field that matches between the two records is marked so at a
 * glance; every field that differs is called out distinctly. The record
 * that will survive the merge is labeled before any decision is made, so
 * the admin never confirms a merge without knowing which record wins.
 */
export default function ApplicantMergeReview({
  recordA,
  recordB,
  fieldLabels,
  survivingId,
  onConfirm,
  onDismiss,
  onRequestInfo,
}: ApplicantMergeReviewProps) {
  const fieldKeys = Object.keys(fieldLabels);

  const rows = useMemo(
    () =>
      fieldKeys.map((key) => {
        const valueA = recordA.fields[key] ?? "";
        const valueB = recordB.fields[key] ?? "";
        return {
          key,
          label: fieldLabels[key] ?? key,
          valueA,
          valueB,
          matches: valueA === valueB,
        };
      }),
    [fieldKeys, fieldLabels, recordA, recordB]
  );

  function recordHeading(record: ApplicantRecord) {
    const survives = record.id === survivingId;
    return (
      <div className="flex items-center gap-2">
        <span className="font-mono text-xs">{record.id}</span>
        {survives && (
          <span
            data-testid="surviving-badge"
            className="rounded bg-emerald-500/15 px-2 py-0.5 text-xs font-semibold uppercase text-emerald-300"
          >
            Will survive the merge
          </span>
        )}
      </div>
    );
  }

  return (
    <div className="space-y-6" aria-label="Review suggested applicant merge">
      <div className="overflow-x-auto rounded-lg border border-[var(--text-muted)]/15">
        <table className="w-full border-collapse text-sm">
          <caption className="sr-only">
            Side-by-side comparison of the two applicant records, with matching and differing
            fields marked
          </caption>
          <thead>
            <tr className="border-b border-[var(--text-muted)]/15 text-left">
              <th scope="col" className="px-3 py-2 font-medium text-[var(--text-muted)]">
                Field
              </th>
              <th scope="col" className="px-3 py-2 font-medium">
                {recordHeading(recordA)}
              </th>
              <th scope="col" className="px-3 py-2 font-medium">
                {recordHeading(recordB)}
              </th>
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <tr
                key={row.key}
                data-testid="merge-field-row"
                data-match={row.matches}
                className="border-b border-[var(--text-muted)]/10"
              >
                <th scope="row" className="px-3 py-2 font-normal text-[var(--text-muted)]">
                  {row.label}
                </th>
                <td
                  className={`px-3 py-2 ${
                    row.matches ? "bg-emerald-500/5" : "bg-amber-500/10 font-semibold"
                  }`}
                >
                  {row.valueA || <span className="text-[var(--text-muted)]">—</span>}
                </td>
                <td
                  className={`px-3 py-2 ${
                    row.matches ? "bg-emerald-500/5" : "bg-amber-500/10 font-semibold"
                  }`}
                >
                  {row.valueB || <span className="text-[var(--text-muted)]">—</span>}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      <p className="text-xs text-[var(--text-muted)]">
        <span className="mr-3 inline-flex items-center gap-1.5">
          <span aria-hidden="true" className="inline-block h-2 w-2 rounded-full bg-emerald-500" />
          Matching field
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span aria-hidden="true" className="inline-block h-2 w-2 rounded-full bg-amber-500" />
          Differs between records
        </span>
      </p>

      <div className="flex flex-wrap gap-2 border-t border-[var(--text-muted)]/15 pt-4">
        <button type="button" onClick={() => onConfirm()} className="btn-primary !py-2 !px-4 text-sm">
          Confirm merge
        </button>
        <button
          type="button"
          onClick={() => onRequestInfo()}
          className="btn-outline !py-2 !px-4 text-sm"
        >
          Request more information
        </button>
        <button
          type="button"
          onClick={() => onDismiss()}
          className="text-sm text-red-400 underline hover:opacity-80"
        >
          Dismiss — not a duplicate
        </button>
      </div>
    </div>
  );
}
