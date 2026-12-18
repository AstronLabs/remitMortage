// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import type { Metadata, Viewport } from "next";
import { WalletProvider } from "../context/WalletContext";
import "./globals.css";
import { ContractRegistryProvider } from "@/context/ContractRegistryContext";
import { ThemeProvider } from "@/context/ThemeContext";
import { DataSaverProvider } from "@/context/DataSaverContext";
import { AuthProvider } from "@/context/AuthContext";
import { NotificationProvider } from "@/context/NotificationContext";
import { NotificationLayer } from "@/components/NotificationLayer";
import { ToastProvider } from "@/context/ToastContext";
import { IdleSessionProvider } from "@/context/IdleSessionContext";
import { KeyboardShortcutsProvider } from "@/context/KeyboardShortcutsContext";
import { NarrationProvider } from "@/context/NarrationContext";
import { ToastContainer } from "@/components/ToastContainer";
import { HotToaster } from "@/components/HotToaster";
import { FeatureAnnouncements } from "@/components/FeatureAnnouncements";
import { InstallPrompt } from "@/components/InstallPrompt";
import WalletBanner from "@/components/WalletBanner";
import { DemoModeProvider } from "@/context/DemoModeContext";
import DemoModeBanner from "@/components/DemoModeBanner";
import ImpersonationBanner from "@/components/ImpersonationBanner";
import SkipToContent from "@/components/SkipToContent";
import { LiveRegionAnnouncer } from "@/components/LiveRegionAnnouncer";
import Footer from "@/components/Footer";
import CommandPalette from "@/components/CommandPalette";
import DashboardBreadcrumbs from "@/components/DashboardBreadcrumbs";
import { getLocale, getMessages } from "next-intl/server";
import { LocalePreferenceProvider, LocaleAccountSync } from "@/context/LocaleContext";
import { isLocale, type Locale } from "@/i18n/locales";
import { THEME_BOOT_SCRIPT } from "./lib/theme-boot";
import { TEXT_SIZE_BOOT_SCRIPT } from "./lib/text-size-boot";
import { DirectionProvider } from "@/context/DirectionContext";
import { directionForLocale } from "@/lib/direction";

const BASE_URL = process.env.NEXT_PUBLIC_BASE_URL ?? "https://remitmortgage.com";

const TITLE = "RemitMortgage — Remittance-Backed Property Financing on Stellar";
const DESCRIPTION =
  "Turn your verified remittance history into a pathway to homeownership. Save, borrow, and build — all settled in USDC on the Stellar network.";

export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  themeColor: "#060913",
};

export const metadata: Metadata = {
  metadataBase: new URL(BASE_URL),
  title: {
    default: TITLE,
    template: "%s | RemitMortgage",
  },
  description: DESCRIPTION,
  keywords: [
    "remittance",
    "mortgage",
    "Stellar",
    "Soroban",
    "USDC",
    "DeFi",
    "property financing",
    "diaspora",
  ],
  authors: [{ name: "AstronLabs", url: BASE_URL }],
  creator: "AstronLabs",
  openGraph: {
    type: "website",
    url: BASE_URL,
    siteName: "RemitMortgage",
    title: TITLE,
    description: DESCRIPTION,
    images: [
      {
        url: "/og-image.png",
        width: 1200,
        height: 630,
        alt: "RemitMortgage — Remittance-Backed Property Financing on Stellar",
      },
    ],
    locale: "en_US",
  },
  twitter: {
    card: "summary_large_image",
    title: TITLE,
    description: DESCRIPTION,
    images: ["/og-image.png"],
    creator: "@remitmortgage",
    site: "@remitmortgage",
  },
  appleWebApp: {
    capable: true,
    title: "RemitMortgage",
    statusBarStyle: "black-translucent",
  },
  robots: {
    index: true,
    follow: true,
    googleBot: {
      index: true,
      follow: true,
      "max-snippet": -1,
      "max-image-preview": "large",
    },
  },
  alternates: {
    canonical: BASE_URL,
  },
};

export default async function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  const rawLocale = await getLocale();
  const locale: Locale = isLocale(rawLocale) ? rawLocale : "en";
  const messages = await getMessages();
  const direction = directionForLocale(locale);

  return (
    <html lang={locale} dir={direction} suppressHydrationWarning>
      <head>
        {/* SRI: This inline theme script is same-origin and not a CDN load, so Subresource Integrity does not apply.
            It resolves System / Scheduled / Manual mode before first paint (see lib/theme-boot.ts) and is intentionally inline to avoid FOUC and is protected by CSP script-src 'self'.
            For any future third-party CDN <script src="https://..."> or <link rel="stylesheet" href="https://...">,
            use `import { sriProps } from "@/lib/sri"` and spread `{...sriProps(url)}` to enforce
            integrity="sha384-..." + crossorigin="anonymous". See frontend/src/lib/sri.ts and docs/SRI_AUDIT.md. */}
        <script dangerouslySetInnerHTML={{ __html: THEME_BOOT_SCRIPT }} />
        {/* Same-origin inline script (CSP script-src 'self'); applies the saved text-size
            scale before first paint to avoid a reflow flash. See lib/text-size-boot.ts. */}
        <script dangerouslySetInnerHTML={{ __html: TEXT_SIZE_BOOT_SCRIPT }} />
      </head>
      <body className="min-h-screen bg-[#060913] text-slate-100 font-sans antialiased flex flex-col justify-between">
        <SkipToContent />
        <LiveRegionAnnouncer />
        <LocalePreferenceProvider initialMessages={messages} initialLocale={locale}>
          <DirectionProvider direction={direction}>
          <DemoModeProvider>
          <ImpersonationBanner />
          <WalletBanner />
          <DemoModeBanner />
          <ThemeProvider>
          <DataSaverProvider>
            <WalletProvider>
              <LocaleAccountSync />
              <ContractRegistryProvider>
              <AuthProvider>
              <NotificationProvider>
                <ToastProvider>
                  <IdleSessionProvider>
                    <KeyboardShortcutsProvider>
                      <NarrationProvider>
                        <main id="main-content" role="main" tabIndex={-1} className="flex-1 focus:outline-none">
                          <CommandPalette />
                          <DashboardBreadcrumbs />
                          {children}
                        </main>
                        <Footer />
                        <NotificationLayer />
                        <ToastContainer />
                        <HotToaster />
                        <FeatureAnnouncements />
                        <InstallPrompt />
                      </NarrationProvider>
                    </KeyboardShortcutsProvider>
                  </IdleSessionProvider>
                </ToastProvider>
                </NotificationProvider>
              </AuthProvider>
              </ContractRegistryProvider>
            </WalletProvider>
          </DataSaverProvider>
          </ThemeProvider>
          </DemoModeProvider>
          </DirectionProvider>
        </LocalePreferenceProvider>
      </body>
    </html>
  );
}
