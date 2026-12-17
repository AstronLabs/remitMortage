// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Scheduled recurring report delivery to admins (#1092).
 *
 * An admin subscribes an existing report type to a daily/weekly/monthly
 * cadence. `runDueSubscriptions` is the sweep a scheduler calls on a tick:
 * it sends every subscription whose next run has arrived, using the
 * injected `generateReport` + `sendEmail` (the existing report-generation
 * and email infrastructure, e.g. `gatherPortfolioDigest` / `sendEmail` in
 * `services/email.ts`), then advances `nextRunAt` by the cadence. A
 * deactivated admin, or one who unsubscribed, is skipped and never sent to.
 */

export type ReportCadence = "daily" | "weekly" | "monthly";

export interface ReportSubscription {
  id: string;
  adminId: string;
  reportType: string;
  cadence: ReportCadence;
  nextRunAt: Date;
  active: boolean;
}

export interface ReportSubscriptionDeps {
  isAdminActive: (adminId: string) => boolean;
  getAdminEmail: (adminId: string) => string;
  generateReport: (reportType: string) => Promise<{ subject: string; html: string }>;
  sendEmail: (to: string, subject: string, html: string) => Promise<boolean>;
  now: () => Date;
}

const subscriptions = new Map<string, ReportSubscription>();
let seq = 0;

export function resetReportSubscriptions(): void {
  subscriptions.clear();
  seq = 0;
}

function addCadence(from: Date, cadence: ReportCadence): Date {
  const next = new Date(from);
  if (cadence === "daily") next.setUTCDate(next.getUTCDate() + 1);
  else if (cadence === "weekly") next.setUTCDate(next.getUTCDate() + 7);
  else next.setUTCMonth(next.getUTCMonth() + 1);
  return next;
}

export function subscribe(
  adminId: string,
  reportType: string,
  cadence: ReportCadence,
  startAt: Date,
): ReportSubscription {
  const sub: ReportSubscription = {
    id: `rsub_${++seq}`,
    adminId,
    reportType,
    cadence,
    nextRunAt: startAt,
    active: true,
  };
  subscriptions.set(sub.id, sub);
  return sub;
}

export function unsubscribe(id: string): void {
  const sub = subscriptions.get(id);
  if (sub) sub.active = false;
}

export function listSubscriptions(): ReportSubscription[] {
  return [...subscriptions.values()];
}

/**
 * Sends every active subscription whose `nextRunAt` has arrived, skipping a
 * deactivated admin without sending and without advancing its schedule (so
 * it resumes from where it left off if the admin is reactivated).
 */
export async function runDueSubscriptions(
  deps: ReportSubscriptionDeps,
): Promise<{ sent: string[]; skippedDeactivated: string[] }> {
  const now = deps.now();
  const sent: string[] = [];
  const skippedDeactivated: string[] = [];

  for (const sub of subscriptions.values()) {
    if (!sub.active || sub.nextRunAt.getTime() > now.getTime()) continue;

    if (!deps.isAdminActive(sub.adminId)) {
      skippedDeactivated.push(sub.id);
      continue;
    }

    const report = await deps.generateReport(sub.reportType);
    await deps.sendEmail(deps.getAdminEmail(sub.adminId), report.subject, report.html);
    sub.nextRunAt = addCadence(sub.nextRunAt, sub.cadence);
    sent.push(sub.id);
  }

  return { sent, skippedDeactivated };
}
