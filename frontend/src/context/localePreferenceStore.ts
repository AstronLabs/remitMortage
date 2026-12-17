"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { createContext, useContext } from "react";
import type { Locale } from "@/i18n/locales";

export interface LocalePreferenceContextValue {
  locale: Locale;
  isSyncing: boolean;
  setLocale: (nextLocale: Locale) => Promise<void>;
  bindAccount: (accountId: string | null) => void;
}

export const LocalePreferenceContext = createContext<LocalePreferenceContextValue | null>(null);

export function useOptionalLocalePreference(): LocalePreferenceContextValue | null {
  return useContext(LocalePreferenceContext);
}

export function useLocalePreference(): LocalePreferenceContextValue {
  const ctx = useContext(LocalePreferenceContext);
  if (!ctx) {
    throw new Error("useLocalePreference must be used within LocalePreferenceProvider");
  }
  return ctx;
}
