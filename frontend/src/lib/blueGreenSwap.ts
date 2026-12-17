// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Client-side model of the backend's blue-green configuration parity check.
 *
 * The backend compares a fixed set of configuration keys between the blue and
 * green environments and decides whether a swap may proceed. This module
 * mirrors that report for the confirmation screen and fails closed: the swap
 * is shown as blocked whenever the backend blocks it, and also whenever the
 * report is malformed, contains a status the UI doesn't recognise, or claims
 * an override that isn't documented. The UI may be stricter than the backend
 * but never more permissive.
 */

export type ConfigKeyStatus = "MATCH" | "BLOCKING" | "APPROVED_OVERRIDE";

export interface ConfigOverride {
  approvedBy: string;
  reason: string;
  /** Link or id of the change ticket documenting the override, if any. */
  reference?: string;
}

export interface ConfigKeyComparison {
  key: string;
  blue: string | null;
  green: string | null;
  status: ConfigKeyStatus;
  override?: ConfigOverride;
}

export interface ParityReport {
  reportId: string;
  checkedAt: string;
  /** The backend's own verdict. */
  swapAllowed: boolean;
  keys: ConfigKeyComparison[];
}

export type ParityLoadResult = { kind: "ok"; report: ParityReport } | { kind: "error" };

const STATUSES: readonly string[] = ["MATCH", "BLOCKING", "APPROVED_OVERRIDE"];

function str(v: unknown): string | null {
  return typeof v === "string" ? v : v === null || v === undefined ? null : JSON.stringify(v);
}

function pickOverride(v: unknown): ConfigOverride | undefined {
  const o = v as Partial<ConfigOverride> | null;
  if (!o || typeof o.approvedBy !== "string" || typeof o.reason !== "string") return undefined;
  if (!o.approvedBy.trim() || !o.reason.trim()) return undefined;
  return {
    approvedBy: o.approvedBy,
    reason: o.reason,
    reference: typeof o.reference === "string" && o.reference.trim() ? o.reference : undefined,
  };
}

/**
 * Normalises one compared key. An unknown status, or an override without a
 * documented approver and reason, is downgraded to BLOCKING.
 */
function pickKey(v: unknown): ConfigKeyComparison | null {
  const k = v as Record<string, unknown> | null;
  if (!k || typeof k.key !== "string" || !k.key) return null;
  const override = pickOverride(k.override);
  let status: ConfigKeyStatus = STATUSES.includes(k.status as string) ? (k.status as ConfigKeyStatus) : "BLOCKING";
  if (status === "APPROVED_OVERRIDE" && !override) status = "BLOCKING";
  return {
    key: k.key,
    blue: str(k.blue),
    green: str(k.green),
    status,
    override: status === "APPROVED_OVERRIDE" ? override : undefined,
  };
}

/** Keeps a well-formed report; returns null if it can't be trusted at all. */
export function pickParityReport(payload: unknown): ParityReport | null {
  const p = payload as Record<string, unknown> | null;
  if (!p || typeof p.swapAllowed !== "boolean" || !Array.isArray(p.keys)) return null;
  const keys = p.keys.map(pickKey);
  if (keys.some((k) => k === null)) return null;
  return {
    reportId: typeof p.reportId === "string" ? p.reportId : "",
    checkedAt: typeof p.checkedAt === "string" ? p.checkedAt : "",
    swapAllowed: p.swapAllowed,
    keys: keys as ConfigKeyComparison[],
  };
}

export function blockingKeys(report: ParityReport): ConfigKeyComparison[] {
  return report.keys.filter((k) => k.status === "BLOCKING");
}

export function overriddenKeys(report: ParityReport): ConfigKeyComparison[] {
  return report.keys.filter((k) => k.status === "APPROVED_OVERRIDE");
}

/**
 * Whether the UI must block the swap. True whenever the backend says so, and
 * additionally if any key is blocking or the report has no keys or no id to
 * confirm against.
 */
export function isSwapBlocked(report: ParityReport): boolean {
  return !report.swapAllowed || blockingKeys(report).length > 0 || report.keys.length === 0 || !report.reportId;
}

const BASE = "/api/admin/deployments/blue-green";

function csrfHeaders(): Record<string, string> {
  if (typeof document === "undefined") return {};
  const csrf = document.cookie
    .split(";")
    .map((part) => part.trim())
    .find((part) => part.startsWith("csrfToken="))
    ?.slice("csrfToken=".length);
  return csrf ? { "x-csrf-token": decodeURIComponent(csrf) } : {};
}

/** Runs the backend parity check. Never throws. */
export async function loadParityReport(): Promise<ParityLoadResult> {
  try {
    const response = await fetch(`${BASE}/config-diff`, { credentials: "include", cache: "no-store" });
    if (!response.ok) return { kind: "error" };
    const report = pickParityReport(await response.json());
    return report ? { kind: "ok", report } : { kind: "error" };
  } catch {
    return { kind: "error" };
  }
}

/**
 * Triggers the swap against the exact report the admin reviewed, so the
 * backend can refuse it if the configuration changed in the meantime.
 */
export async function triggerSwap(reportId: string): Promise<{ ok: boolean; message?: string }> {
  try {
    const response = await fetch(`${BASE}/swap`, {
      method: "POST",
      credentials: "include",
      headers: { "Content-Type": "application/json", ...csrfHeaders() },
      body: JSON.stringify({ reportId, confirmed: true }),
    });
    if (response.ok) return { ok: true };
    const data = (await response.json().catch(() => null)) as { message?: unknown } | null;
    return { ok: false, message: typeof data?.message === "string" ? data.message : undefined };
  } catch {
    return { ok: false };
  }
}
