"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import React from "react";
import { Lock } from "lucide-react";
import {
  CONSENT_COPY,
  REQUIRED_MESSAGES_NOTE,
  setCommunicationConsent,
  type CommunicationConsent,
  type ConsentKey,
} from "@/lib/communicationConsent";

interface CommunicationConsentTogglesProps {
  value: CommunicationConsent;
  onChange: (next: CommunicationConsent) => void;
}

const ORDER: ConsentKey[] = ["transactional", "marketing"];

/**
 * Two independent consent switches (issue #1293). Each switch only ever
 * changes its own flag — see `setCommunicationConsent`.
 */
export default function CommunicationConsentToggles({ value, onChange }: CommunicationConsentTogglesProps) {
  return (
    <div className="space-y-3" role="group" aria-label="Communication consent">
      {ORDER.map((key) => {
        const copy = CONSENT_COPY[key];
        const enabled = value[key];
        const titleId = `consent-${key}-title`;
        return (
          <div
            key={key}
            data-testid={`consent-${key}`}
            className="rounded-xl border border-slate-800 bg-slate-950/40 p-4 space-y-3"
          >
            <div className="flex items-start justify-between gap-4">
              <div>
                <span id={titleId} className="text-sm font-bold text-white block">
                  {copy.label}
                </span>
                <p className="text-xs text-slate-400 mt-0.5">{copy.summary}</p>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={enabled}
                aria-labelledby={titleId}
                onClick={() => onChange(setCommunicationConsent(value, key, !enabled))}
                className={`shrink-0 rounded-lg border px-3 py-1.5 text-xs font-bold transition-colors ${
                  enabled
                    ? "border-emerald-500/60 bg-emerald-500/10 text-emerald-300"
                    : "border-slate-700 text-slate-400 hover:border-slate-600"
                }`}
              >
                {enabled ? "On" : "Off"}
              </button>
            </div>

            <div className="grid gap-3 sm:grid-cols-2 text-xs">
              <div>
                <p className="font-semibold text-slate-300">Includes</p>
                <ul className="mt-1 list-disc pl-4 space-y-0.5 text-slate-400" data-testid={`consent-${key}-includes`}>
                  {copy.includes.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ul>
              </div>
              <div>
                <p className="font-semibold text-slate-300">Does not include</p>
                <ul className="mt-1 list-disc pl-4 space-y-0.5 text-slate-400" data-testid={`consent-${key}-excludes`}>
                  {copy.excludes.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ul>
              </div>
            </div>

            {key === "transactional" && (
              <p
                data-testid="consent-required-note"
                className="flex items-start gap-2 rounded-lg border border-amber-500/30 bg-amber-500/5 p-3 text-xs text-amber-200"
              >
                <Lock aria-hidden="true" className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-400" />
                <span>{REQUIRED_MESSAGES_NOTE}</span>
              </p>
            )}
          </div>
        );
      })}
    </div>
  );
}
