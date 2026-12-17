"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import React, { useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import { NextIntlClientProvider, type AbstractIntlMessages } from "next-intl";
import { isLocale, type Locale } from "@/i18n/locales";
import { useWallet } from "@/context/WalletContext";
import {
  LocalePreferenceContext,
  useLocalePreference,
  useOptionalLocalePreference,
  type LocalePreferenceContextValue,
} from "./localePreferenceStore";
import enMessages from "@/i18n/messages/en.json";
import esMessages from "@/i18n/messages/es.json";
import frMessages from "@/i18n/messages/fr.json";

export {
  useLocalePreference,
  useOptionalLocalePreference,
  type LocalePreferenceContextValue,
};

const MESSAGES_BY_LOCALE: Record<Locale, AbstractIntlMessages> = {
  en: enMessages as AbstractIntlMessages,
  es: esMessages as AbstractIntlMessages,
  fr: frMessages as AbstractIntlMessages,
};

export interface LocalePreferenceProviderProps {
  initialLocale: Locale;
  initialMessages?: AbstractIntlMessages;
  children: React.ReactNode;
}

/**
 * Provides immediate, reload-free locale switching backed by `/api/user/settings`.
 *
 * When a user signs in (from any device), their persisted account locale is fetched
 * and applied automatically. Changing the language updates active messages immediately
 * and persists the choice to the backend account settings as well as the local cookie.
 */
export function LocalePreferenceProvider({
  initialLocale,
  initialMessages,
  children,
}: LocalePreferenceProviderProps) {
  const [locale, setLocaleState] = useState<Locale>(initialLocale);
  const [isSyncing, setIsSyncing] = useState(false);
  const accountIdRef = useRef<string | null>(null);

  const applyLocaleLocally = useCallback((nextLocale: Locale) => {
    setLocaleState(nextLocale);
    if (typeof document !== "undefined") {
      document.documentElement.lang = nextLocale;
      document.cookie = `NEXT_LOCALE=${nextLocale};path=/;max-age=31536000;samesite=lax`;
    }
  }, []);

  const syncFromAccount = useCallback(
    async (accountId: string) => {
      setIsSyncing(true);
      try {
        const res = await fetch(
          `/api/user/settings?address=${encodeURIComponent(accountId)}`
        );
        if (!res.ok) return;
        const data = (await res.json()) as {
          settings?: { locale?: string };
        };
        const persisted = data.settings?.locale;
        if (typeof persisted === "string" && isLocale(persisted)) {
          applyLocaleLocally(persisted);
        }
      } catch {
        // Keep current locale if the settings endpoint is temporarily unreachable.
      } finally {
        setIsSyncing(false);
      }
    },
    [applyLocaleLocally]
  );

  const bindAccount = useCallback(
    (accountId: string | null) => {
      if (accountIdRef.current === accountId) return;
      accountIdRef.current = accountId;
      if (accountId) {
        void syncFromAccount(accountId);
      }
    },
    [syncFromAccount]
  );

  const setLocale = useCallback(
    async (nextLocale: Locale) => {
      if (!isLocale(nextLocale)) return;
      applyLocaleLocally(nextLocale);

      const accountId = accountIdRef.current;
      if (!accountId) return;

      setIsSyncing(true);
      try {
        await fetch("/api/user/settings", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ address: accountId, locale: nextLocale }),
        });
      } catch {
        // Local switch already applied; backend sync can retry on next change.
      } finally {
        setIsSyncing(false);
      }
    },
    [applyLocaleLocally]
  );

  const messages = useMemo<AbstractIntlMessages>(() => {
    if (locale === initialLocale && initialMessages) {
      return initialMessages;
    }
    return MESSAGES_BY_LOCALE[locale];
  }, [locale, initialLocale, initialMessages]);

  const value = useMemo<LocalePreferenceContextValue>(
    () => ({ locale, isSyncing, setLocale, bindAccount }),
    [locale, isSyncing, setLocale, bindAccount]
  );

  return (
    <LocalePreferenceContext.Provider value={value}>
      <NextIntlClientProvider locale={locale} messages={messages}>
        {children}
      </NextIntlClientProvider>
    </LocalePreferenceContext.Provider>
  );
}

/**
 * Connects WalletProvider sign-in state to LocalePreferenceProvider so a user's
 * persisted language is automatically applied whenever they sign in on any device.
 */
export function LocaleAccountSync() {
  const { publicKey, activeAddress, isConnected } = useWallet();
  const ctx = useContext(LocalePreferenceContext);
  const accountId = isConnected ? (activeAddress ?? publicKey ?? null) : null;

  useEffect(() => {
    ctx?.bindAccount(accountId);
  }, [ctx, accountId]);

  return null;
}
