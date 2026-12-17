// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Self-service personal data export (issue #1290).
 *
 * The backend (`GET /api/user/data-export`, `getUserDataExport` in
 * `backend/src/services/db.ts`) compiles the archive synchronously and only
 * responds once it is complete. So the statuses below follow what the browser
 * can actually observe, and never run ahead of the backend:
 *
 *  - `requested`: the user asked and the request is being sent.
 *  - `preparing`: the request has been sent and the backend is compiling the
 *    archive; no response has come back yet.
 *  - `ready`:     the backend returned the archive; it can be downloaded.
 *  - `failed`:    the backend (or network) returned an error. Nothing to download.
 */

export type DataExportStatus = "idle" | "requested" | "preparing" | "ready" | "failed";

export const DATA_EXPORT_STATUS_LABELS: Record<DataExportStatus, string> = {
  idle: "No export requested",
  requested: "Requested",
  preparing: "Preparing your archive",
  ready: "Ready to download",
  failed: "Export failed",
};

export const DATA_EXPORT_ENDPOINT = "/api/user/data-export";

export interface ExportedFile {
  blob: Blob;
  filename: string;
}

export class DataExportError extends Error {
  constructor(
    message: string,
    readonly status?: number
  ) {
    super(message);
    this.name = "DataExportError";
  }
}

export interface ExportSection {
  /** Top-level key of the backend archive this describes. */
  key: string;
  label: string;
  detail: string;
}

/**
 * What the archive contains. Each `key` is a top-level field returned by
 * `getUserDataExport`; `__tests__/DataExportPanel.test.tsx` checks this list
 * against the backend source so the two cannot drift apart silently.
 */
export const EXPORT_INCLUDED: ExportSection[] = [
  { key: "exportedAt", label: "Export timestamp", detail: "When the archive was generated." },
  { key: "user", label: "Your wallet address", detail: "The Stellar address you are signed in with." },
  {
    key: "applicantProfile",
    label: "Applicant profile",
    detail: "Verification status, credit score, tax ID, monthly income, and created/updated dates.",
  },
  {
    key: "kycDocuments",
    label: "Identity document records",
    detail: "File name, type, upload date and expiry for each document you uploaded. The uploaded files themselves are not part of the archive.",
  },
  { key: "verificationResults", label: "Verification results", detail: "The outcome of each identity or income check." },
  { key: "loanApplications", label: "Loan applications", detail: "Every application you have submitted." },
  { key: "borrowerCredentials", label: "Borrower credentials", detail: "Credential records issued to you." },
  { key: "notificationPreferences", label: "Notification preferences", detail: "Your saved alert and delivery settings." },
  {
    key: "onChainFinancialActivity",
    label: "Escrow and loan activity",
    detail: "Balances, totals, and your deposits, withdrawals, disbursements and repayments as recorded by the platform.",
  },
  { key: "workspaceMemberships", label: "Workspace memberships", detail: "Workspaces you belong to and your role in each." },
  { key: "workspaceInvitations", label: "Workspace invitations", detail: "Invitations addressed to you and their status." },
  {
    key: "auditLogs",
    label: "Your recent account activity",
    detail: "Up to your 100 most recent audited actions, with IP address and details.",
  },
  { key: "deletionRequests", label: "Data deletion requests", detail: "Any requests you have made to delete your data." },
];

/** What the archive deliberately leaves out. */
export const EXPORT_EXCLUDED: string[] = [
  "Audit history older than your 100 most recent actions.",
  "Other people's data, including co-members of a workspace beyond your own role.",
  "The contents of the identity documents you uploaded (only their records are included).",
  "Your wallet's private keys, recovery codes and session tokens. We never hold your keys.",
  "Transactions that exist only on the Stellar network and have not been recorded by the platform.",
  "Internal staff notes and fraud or compliance analysis about your account.",
];

function parseFilename(header: string | null): string | null {
  if (!header) return null;
  const match = /filename="?([^";]+)"?/i.exec(header);
  return match ? match[1] : null;
}

export interface RequestExportOptions {
  fetchImpl?: typeof fetch;
  /** Called once the request has been sent and the backend is working on it. */
  onPreparing?: () => void;
  signal?: AbortSignal;
}

/**
 * Asks the backend for the archive. Resolves only when the backend has
 * actually produced it; throws `DataExportError` otherwise.
 */
export async function requestDataExport(options: RequestExportOptions = {}): Promise<ExportedFile> {
  const doFetch = options.fetchImpl ?? fetch;
  let response: Response;
  try {
    const pending = doFetch(DATA_EXPORT_ENDPOINT, {
      method: "GET",
      credentials: "include",
      cache: "no-store",
      signal: options.signal,
    });
    options.onPreparing?.();
    response = await pending;
  } catch (error) {
    if (error instanceof DOMException && error.name === "AbortError") throw error;
    throw new DataExportError("We couldn't reach the server. Check your connection and try again.");
  }

  if (response.status === 401) {
    throw new DataExportError("Please sign in again to export your data.", 401);
  }
  if (!response.ok) {
    throw new DataExportError("We couldn't prepare your export. Please try again in a moment.", response.status);
  }

  const blob = await response.blob();
  const filename =
    parseFilename(response.headers.get("content-disposition")) ?? `data-export-${Date.now()}.json`;
  return { blob, filename };
}
