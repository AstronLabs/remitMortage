"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import React, { useEffect, useMemo, useState } from "react";
import { Clock, Inbox, Mail } from "lucide-react";
import {
  buildDigestPreview,
  DEFAULT_DIGEST_SCHEDULE,
  DIGEST_QUEUE_EVENT,
  isDigestEligible,
  type DigestNotificationItem,
  type DigestScheduleConfig,
} from "@/lib/digestPreview";

export interface NotificationDigestPreviewProps {
  /** Account address / userId to load queued digest items from the API. */
  userId?: string | null;
  /** Initial queued items (useful for SSR or unit tests). */
  initialItems?: DigestNotificationItem[];
  /** Initial digest schedule matching the user's configured digest time. */
  initialSchedule?: DigestScheduleConfig;
  /** Optional fixed reference timestamp for deterministic display/testing. */
  now?: Date;
}

const CATEGORY_LABELS: Record<DigestNotificationItem["category"], string> = {
  deposits: "Deposits & Escrow",
  milestones: "Construction Milestones",
  governance: "Governance",
  security: "Security",
};

function formatScheduledTime(iso: string, sendTimeUtc: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return `${sendTimeUtc} UTC`;
  const day = date.toISOString().slice(0, 10);
  return `${day} at ${sendTimeUtc} UTC`;
}

export default function NotificationDigestPreview({
  userId,
  initialItems = [],
  initialSchedule = DEFAULT_DIGEST_SCHEDULE,
  now,
}: NotificationDigestPreviewProps) {
  const [items, setItems] = useState<DigestNotificationItem[]>(initialItems);
  const [schedule, setSchedule] = useState<DigestScheduleConfig>(initialSchedule);
  const [loading, setLoading] = useState(Boolean(userId) && initialItems.length === 0);

  useEffect(() => {
    if (!userId) return;
    let active = true;
    setLoading(true);

    fetch(`/api/notifications/digest-preview?address=${encodeURIComponent(userId)}`)
      .then((res) => (res.ok ? res.json() : null))
      .then((data) => {
        if (!active || !data?.preview) return;
        setItems(data.preview.items ?? []);
        if (data.schedule) setSchedule(data.schedule);
      })
      .catch(() => {
        // Retain local queue state on transient fetch error.
      })
      .finally(() => {
        if (active) setLoading(false);
      });

    return () => {
      active = false;
    };
  }, [userId]);

  useEffect(() => {
    const handleQueued = (event: Event) => {
      const custom = event as CustomEvent<DigestNotificationItem>;
      const incoming = custom.detail;
      if (!incoming) return;
      if (!isDigestEligible(incoming.category, schedule.categoryFrequencies)) return;
      setItems((prev) => {
        if (prev.some((existing) => existing.id === incoming.id)) return prev;
        return [...prev, incoming];
      });
    };

    window.addEventListener(DIGEST_QUEUE_EVENT, handleQueued);
    return () => window.removeEventListener(DIGEST_QUEUE_EVENT, handleQueued);
  }, [schedule]);

  const preview = useMemo(
    () => buildDigestPreview(items, schedule, now),
    [items, schedule, now]
  );

  return (
    <section
      aria-label="Next notification digest preview"
      className="rounded-xl border border-slate-800 bg-slate-900/60 p-6 space-y-5"
    >
      <header className="flex flex-wrap items-start justify-between gap-4 border-b border-slate-800 pb-4">
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <Mail className="w-5 h-5 text-cyan-400" aria-hidden="true" />
            <h2 className="text-lg font-semibold text-white">Next Notification Digest Preview</h2>
          </div>
          <p className="text-xs text-slate-400">
            Shows the exact notifications currently queued for your next digest. Updates live as new
            digest-eligible notifications arrive.
          </p>
        </div>

        <div
          data-testid="digest-scheduled-send-time"
          className="rounded-lg border border-cyan-500/30 bg-cyan-500/10 px-3.5 py-2 text-xs"
        >
          <span className="flex items-center gap-1.5 font-semibold text-cyan-300">
            <Clock className="w-3.5 h-3.5" aria-hidden="true" />
            Next digest scheduled
          </span>
          <span className="block text-slate-100 font-mono mt-0.5">
            {formatScheduledTime(preview.scheduledSendAt, preview.sendTimeUtc)}
          </span>
        </div>
      </header>

      <div className="flex items-center justify-between text-xs text-slate-400">
        <span data-testid="digest-item-count" role="status" aria-live="polite">
          {preview.items.length} notification{preview.items.length === 1 ? "" : "s"} queued
        </span>
        <span>Security alerts are always sent immediately and are never held for a digest.</span>
      </div>

      {loading ? (
        <p className="text-sm text-slate-400 py-6 text-center">Loading queued digest items…</p>
      ) : preview.items.length === 0 ? (
        <div
          data-testid="digest-empty-state"
          className="rounded-lg border border-dashed border-slate-700 py-10 px-4 text-center space-y-2"
        >
          <Inbox className="w-6 h-6 text-slate-500 mx-auto" aria-hidden="true" />
          <p className="text-sm font-medium text-slate-300">No notifications queued yet</p>
          <p className="text-xs text-slate-400">
            New digest-eligible notifications will appear here live before your next scheduled send.
          </p>
        </div>
      ) : (
        <ul data-testid="digest-preview-list" className="space-y-3">
          {preview.items.map((item) => (
            <li
              key={item.id}
              data-testid={`digest-item-${item.id}`}
              className="rounded-lg border border-slate-800 bg-slate-950/50 p-4 space-y-1"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="rounded-full bg-slate-800 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-cyan-300">
                  {CATEGORY_LABELS[item.category]}
                </span>
                <time
                  dateTime={item.queuedAt}
                  className="text-[11px] font-mono text-slate-500"
                >
                  {item.queuedAt}
                </time>
              </div>
              <p className="text-sm font-semibold text-white">{item.title}</p>
              <p className="text-xs text-slate-300">{item.message}</p>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
