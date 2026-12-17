"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  DATA_EXPORT_STATUS_LABELS,
  EXPORT_EXCLUDED,
  EXPORT_INCLUDED,
  requestDataExport,
  type DataExportStatus,
  type ExportedFile,
} from "@/lib/dataExport";

interface DataExportPanelProps {
  /** Injected in tests; defaults to the real backend call. */
  requestExport?: typeof requestDataExport;
}

const STEPS: DataExportStatus[] = ["requested", "preparing", "ready"];

/** Request and download your own data from account settings (issue #1290). */
export default function DataExportPanel({ requestExport = requestDataExport }: DataExportPanelProps) {
  const [status, setStatus] = useState<DataExportStatus>("idle");
  const [error, setError] = useState<string | null>(null);
  const [file, setFile] = useState<{ url: string; filename: string } | null>(null);
  const urlRef = useRef<string | null>(null);
  const mountedRef = useRef(true);

  const releaseUrl = useCallback(() => {
    if (urlRef.current) {
      URL.revokeObjectURL(urlRef.current);
      urlRef.current = null;
    }
  }, []);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      releaseUrl();
    };
  }, [releaseUrl]);

  const busy = status === "requested" || status === "preparing";

  async function handleRequest() {
    if (busy) return;
    releaseUrl();
    setFile(null);
    setError(null);
    setStatus("requested");
    try {
      const exported: ExportedFile = await requestExport({
        onPreparing: () => {
          if (mountedRef.current) setStatus("preparing");
        },
      });
      if (!mountedRef.current) return;
      const url = URL.createObjectURL(exported.blob);
      urlRef.current = url;
      setFile({ url, filename: exported.filename });
      setStatus("ready");
    } catch (err) {
      if (!mountedRef.current) return;
      setError(err instanceof Error ? err.message : "We couldn't prepare your export.");
      setStatus("failed");
    }
  }

  return (
    <div className="space-y-4 rounded-xl border border-slate-800 bg-slate-950/60 p-5" data-testid="data-export-panel">
      <div className="flex flex-col md:flex-row md:items-start md:justify-between gap-4">
        <div>
          <h3 className="text-sm font-semibold text-white">Download your data</h3>
          <p className="text-xs text-slate-400 mt-1 max-w-xl">
            Request a copy of the personal data we hold about you. The archive is a single JSON file that only
            you can request for your own account.
          </p>
        </div>
        <button
          type="button"
          onClick={handleRequest}
          disabled={busy}
          className="btn-outline-blue whitespace-nowrap disabled:opacity-50"
        >
          {status === "ready" || status === "failed" ? "Request a new export" : "Request data export"}
        </button>
      </div>

      <div role="status" aria-live="polite" data-testid="data-export-status" data-status={status}>
        <p className="text-xs font-semibold text-slate-300">
          Status: <span className="text-white">{DATA_EXPORT_STATUS_LABELS[status]}</span>
        </p>
        {status !== "idle" && status !== "failed" && (
          <ol className="mt-2 flex flex-wrap gap-2 text-xs" aria-label="Export progress">
            {STEPS.map((step) => {
              const reached = STEPS.indexOf(step) <= STEPS.indexOf(status);
              return (
                <li
                  key={step}
                  aria-current={step === status ? "step" : undefined}
                  className={`rounded-full border px-3 py-1 ${
                    reached ? "border-cyan-500/60 text-cyan-300" : "border-slate-700 text-slate-500"
                  }`}
                >
                  {DATA_EXPORT_STATUS_LABELS[step]}
                </li>
              );
            })}
          </ol>
        )}
        {status === "failed" && error && (
          <p role="alert" className="mt-2 text-xs text-red-400">
            {error}
          </p>
        )}
      </div>

      {status === "ready" && file && (
        <a
          href={file.url}
          download={file.filename}
          className="inline-block rounded-lg bg-cyan-500 px-4 py-2 text-xs font-semibold text-slate-950"
        >
          Download {file.filename}
        </a>
      )}

      <div className="grid gap-4 md:grid-cols-2 text-xs">
        <div>
          <p className="font-semibold text-slate-300">What&apos;s included</p>
          <ul className="mt-1 space-y-1 text-slate-400" data-testid="data-export-included">
            {EXPORT_INCLUDED.map((section) => (
              <li key={section.key}>
                <span className="text-slate-200">{section.label}</span> — {section.detail}
              </li>
            ))}
          </ul>
        </div>
        <div>
          <p className="font-semibold text-slate-300">What&apos;s not included</p>
          <ul className="mt-1 list-disc pl-4 space-y-1 text-slate-400" data-testid="data-export-excluded">
            {EXPORT_EXCLUDED.map((item) => (
              <li key={item}>{item}</li>
            ))}
          </ul>
        </div>
      </div>
    </div>
  );
}
