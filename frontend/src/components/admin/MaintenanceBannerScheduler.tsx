"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import React, { useMemo, useState } from "react";

export interface ScheduledBanner {
  id: string;
  message: string;
  /** ISO 8601 timestamp. */
  startAt: string;
  /** ISO 8601 timestamp. */
  endAt: string;
}

export type BannerStatus = "upcoming" | "active" | "past";

export interface BannerDraft {
  message: string;
  startAt: string;
  endAt: string;
}

interface MaintenanceBannerSchedulerProps {
  banners: ScheduledBanner[];
  onCreate: (draft: BannerDraft) => void | Promise<void>;
  onEdit: (id: string, draft: BannerDraft) => void | Promise<void>;
  onCancel: (id: string) => void | Promise<void>;
  /** Injectable for deterministic status/tests; defaults to the real clock. */
  now?: Date;
}

export function bannerStatus(banner: ScheduledBanner, now: Date): BannerStatus {
  const start = new Date(banner.startAt);
  const end = new Date(banner.endAt);
  if (now < start) return "upcoming";
  if (now > end) return "past";
  return "active";
}

const STATUS_STYLES: Record<BannerStatus, string> = {
  upcoming: "bg-sky-500/15 text-sky-300",
  active: "bg-emerald-500/15 text-emerald-300",
  past: "bg-[var(--text-muted)]/15 text-[var(--text-muted)]",
};

const EMPTY_DRAFT: BannerDraft = { message: "", startAt: "", endAt: "" };

/**
 * Admin UI for scheduling a future maintenance banner (#1212): create one
 * with a start time, end time and message, see every scheduled banner with
 * its current status, and edit or cancel one that hasn't gone live yet.
 */
export default function MaintenanceBannerScheduler({
  banners,
  onCreate,
  onEdit,
  onCancel,
  now = new Date(),
}: MaintenanceBannerSchedulerProps) {
  const [draft, setDraft] = useState<BannerDraft>(EMPTY_DRAFT);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const sorted = useMemo(
    () => [...banners].sort((a, b) => a.startAt.localeCompare(b.startAt)),
    [banners]
  );

  function startEditing(banner: ScheduledBanner) {
    setEditingId(banner.id);
    setDraft({ message: banner.message, startAt: banner.startAt, endAt: banner.endAt });
    setError(null);
  }

  function cancelEditing() {
    setEditingId(null);
    setDraft(EMPTY_DRAFT);
    setError(null);
  }

  async function handleSubmit(event: React.FormEvent) {
    event.preventDefault();
    setError(null);

    if (!draft.message.trim() || !draft.startAt || !draft.endAt) {
      setError("A start time, end time and message are all required.");
      return;
    }
    if (new Date(draft.endAt) <= new Date(draft.startAt)) {
      setError("The end time must be after the start time.");
      return;
    }

    setSubmitting(true);
    try {
      if (editingId) {
        await onEdit(editingId, draft);
      } else {
        await onCreate(draft);
      }
      setEditingId(null);
      setDraft(EMPTY_DRAFT);
    } catch {
      setError("Could not save the banner. Please try again.");
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="space-y-6">
      <form
        onSubmit={handleSubmit}
        aria-label={editingId ? "Edit scheduled banner" : "Schedule a maintenance banner"}
        className="space-y-4 rounded-lg border border-[var(--text-muted)]/15 p-4"
      >
        <h2 className="text-sm font-semibold">
          {editingId ? "Edit scheduled banner" : "Schedule a new banner"}
        </h2>

        <label className="block text-sm">
          <span className="mb-1 block">Message</span>
          <textarea
            value={draft.message}
            onChange={(e) => setDraft((d) => ({ ...d, message: e.target.value }))}
            className="w-full rounded border border-[var(--text-muted)]/30 bg-transparent p-2 text-sm"
            rows={2}
          />
        </label>

        <div className="grid gap-4 sm:grid-cols-2">
          <label className="block text-sm">
            <span className="mb-1 block">Start time</span>
            <input
              type="datetime-local"
              value={draft.startAt}
              onChange={(e) => setDraft((d) => ({ ...d, startAt: e.target.value }))}
              className="w-full rounded border border-[var(--text-muted)]/30 bg-transparent p-2 text-sm"
            />
          </label>
          <label className="block text-sm">
            <span className="mb-1 block">End time</span>
            <input
              type="datetime-local"
              value={draft.endAt}
              onChange={(e) => setDraft((d) => ({ ...d, endAt: e.target.value }))}
              className="w-full rounded border border-[var(--text-muted)]/30 bg-transparent p-2 text-sm"
            />
          </label>
        </div>

        {error && (
          <p role="alert" className="text-sm text-red-400">
            {error}
          </p>
        )}

        <div className="flex gap-2">
          <button type="submit" disabled={submitting} className="btn-primary !py-2 !px-4 text-sm">
            {editingId ? "Save changes" : "Schedule banner"}
          </button>
          {editingId && (
            <button
              type="button"
              onClick={cancelEditing}
              className="btn-outline !py-2 !px-4 text-sm"
            >
              Cancel edit
            </button>
          )}
        </div>
      </form>

      <div>
        <h2 className="mb-3 text-sm font-semibold">Scheduled banners</h2>
        {sorted.length === 0 ? (
          <p className="text-sm text-[var(--text-muted)]">No banners scheduled yet.</p>
        ) : (
          <ul className="space-y-2">
            {sorted.map((banner) => {
              const status = bannerStatus(banner, now);
              return (
                <li
                  key={banner.id}
                  data-testid="scheduled-banner"
                  data-status={status}
                  className="flex items-start justify-between gap-3 rounded-lg border border-[var(--text-muted)]/15 p-3"
                >
                  <div className="space-y-1">
                    <span
                      className={`inline-block rounded px-2 py-0.5 text-xs font-semibold uppercase ${STATUS_STYLES[status]}`}
                    >
                      {status}
                    </span>
                    <p className="text-sm">{banner.message}</p>
                    <p className="text-xs text-[var(--text-muted)]">
                      {new Date(banner.startAt).toLocaleString()} –{" "}
                      {new Date(banner.endAt).toLocaleString()}
                    </p>
                  </div>
                  {status === "upcoming" && (
                    <div className="flex shrink-0 gap-2">
                      <button
                        type="button"
                        onClick={() => startEditing(banner)}
                        className="text-xs underline text-[var(--text-muted)] hover:opacity-80"
                      >
                        Edit
                      </button>
                      <button
                        type="button"
                        onClick={() => onCancel(banner.id)}
                        className="text-xs underline text-red-400 hover:opacity-80"
                      >
                        Cancel
                      </button>
                    </div>
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </div>
  );
}
