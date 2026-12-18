"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { useLocale, useTranslations } from "next-intl";
import { useOptionalLocalePreference } from "@/context/LocaleContext";
import { type Locale } from "./locales";

export const LOCALE_LABELS: Record<Locale, string> = {
  en: "English",
  es: "Español",
  fr: "Français",
};

export interface LocaleSwitcherProps {
  /** Optional custom aria-label override. */
  ariaLabel?: string;
  /** Compact variant used inside dropdown menus such as the account menu. */
  compact?: boolean;
}

export function LocaleSwitcher({ ariaLabel, compact = false }: LocaleSwitcherProps = {}) {
  const t = useTranslations("nav");
  const intlLocale = useLocale() as Locale;
  const preference = useOptionalLocalePreference();
  const locale = preference?.locale ?? intlLocale;
  const label = ariaLabel ?? t("language");

  const handleChange = (nextLocale: Locale) => {
    if (preference) {
      void preference.setLocale(nextLocale);
      return;
    }
    if (typeof document !== "undefined") {
      document.documentElement.lang = nextLocale;
      document.cookie = `NEXT_LOCALE=${nextLocale};path=/;max-age=31536000;samesite=lax`;
    }
  };

  return (
    <label className="flex items-center gap-2 text-sm text-slate-300">
      <span className="sr-only">{label}</span>
      <select
        aria-label={label}
        value={locale}
        disabled={preference?.isSyncing ?? false}
        onChange={(event) => handleChange(event.target.value as Locale)}
        className={
          compact
            ? "w-full rounded-md border border-slate-700 bg-slate-900/80 px-2 py-1.5 text-xs text-slate-100 focus:border-cyan-400 focus:outline-none"
            : "rounded-lg border border-slate-700 bg-slate-900/80 px-2.5 py-2 text-sm text-slate-100 focus:border-cyan-400 focus:outline-none"
        }
      >
        <option value="en">{LOCALE_LABELS.en}</option>
        <option value="es">{LOCALE_LABELS.es}</option>
        <option value="fr">{LOCALE_LABELS.fr}</option>
      </select>
    </label>
  );
}
