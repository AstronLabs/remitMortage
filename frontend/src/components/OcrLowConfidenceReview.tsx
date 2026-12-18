"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import React, { useState } from "react";

export interface OcrBoundingBox {
  topPct: number;
  leftPct: number;
  widthPct: number;
  heightPct: number;
}

export interface OcrExtractedField {
  fieldName: string;
  label: string;
  extractedValue: string;
  confidence: number;
  boundingBox: OcrBoundingBox;
}

export interface OcrLowConfidenceReviewProps {
  documentUrl: string;
  fields: OcrExtractedField[];
  confidenceThreshold?: number;
  onSaveCorrection: (fieldName: string, correctedValue: string) => Promise<void> | void;
}

export function OcrLowConfidenceReview({
  documentUrl,
  fields,
  confidenceThreshold = 0.75,
  onSaveCorrection,
}: OcrLowConfidenceReviewProps) {
  const lowConfidenceFields = fields.filter((f) => f.confidence < confidenceThreshold);
  const [drafts, setDrafts] = useState<Record<string, string>>(() =>
    Object.fromEntries(lowConfidenceFields.map((f) => [f.fieldName, f.extractedValue]))
  );
  const [savingField, setSavingField] = useState<string | null>(null);

  const handleSave = async (fieldName: string) => {
    setSavingField(fieldName);
    try {
      await onSaveCorrection(fieldName, drafts[fieldName] ?? "");
    } finally {
      setSavingField(null);
    }
  };

  return (
    <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
      <div className="relative border border-slate-200 dark:border-zinc-800 rounded-xl overflow-hidden bg-slate-100 dark:bg-zinc-900">
        <img src={documentUrl} alt="Uploaded document for OCR review" className="w-full h-auto block" />
        {lowConfidenceFields.map((field) => (
          <div
            key={field.fieldName}
            data-testid={`ocr-highlight-${field.fieldName}`}
            title={`${field.label}: ${field.extractedValue} (${Math.round(field.confidence * 100)}%)`}
            style={{
              top: `${field.boundingBox.topPct}%`,
              left: `${field.boundingBox.leftPct}%`,
              width: `${field.boundingBox.widthPct}%`,
              height: `${field.boundingBox.heightPct}%`,
            }}
            className="absolute border-2 border-amber-500 bg-amber-400/20 rounded pointer-events-none"
          />
        ))}
      </div>

      <div className="space-y-4">
        <h2 className="text-lg font-semibold text-slate-900 dark:text-slate-100">
          Low OCR Confidence Fields ({lowConfidenceFields.length})
        </h2>
        {lowConfidenceFields.length === 0 ? (
          <p className="text-sm text-slate-500 dark:text-slate-400">
            All extracted fields meet the confidence threshold.
          </p>
        ) : (
          lowConfidenceFields.map((field) => (
            <div
              key={field.fieldName}
              className="p-4 rounded-xl border border-amber-300 dark:border-amber-700/60 bg-amber-50/60 dark:bg-amber-950/20 space-y-2"
            >
              <div className="flex items-center justify-between text-sm">
                <span className="font-medium text-slate-900 dark:text-slate-100">{field.label}</span>
                <span className="text-xs font-mono text-amber-700 dark:text-amber-300">
                  Confidence: {Math.round(field.confidence * 100)}%
                </span>
              </div>
              <p className="text-xs text-slate-600 dark:text-slate-300">
                Uncertain extracted value: <code className="font-mono">{field.extractedValue}</code>
              </p>
              <div className="flex gap-2">
                <input
                  type="text"
                  aria-label={`Correct ${field.label}`}
                  value={drafts[field.fieldName] ?? ""}
                  onChange={(e) =>
                    setDrafts((prev) => ({ ...prev, [field.fieldName]: e.target.value }))
                  }
                  className="flex-1 rounded-lg border border-slate-300 dark:border-zinc-700 bg-white dark:bg-zinc-900 px-3 py-1.5 text-sm"
                />
                <button
                  type="button"
                  disabled={savingField === field.fieldName}
                  onClick={() => handleSave(field.fieldName)}
                  className="px-3 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-sm font-medium disabled:opacity-50"
                >
                  {savingField === field.fieldName ? "Saving..." : "Save"}
                </button>
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
