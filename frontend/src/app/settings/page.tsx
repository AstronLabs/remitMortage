"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import dynamic from "next/dynamic";
import { FormEvent, useEffect, useMemo, useState } from "react";
import { getProductTourStore } from "@/hooks/useProductTourState";
import { useDataSaver } from "@/context/DataSaverContext";
import { useThemeStore } from "@/app/stores/useThemeStore";
import { useTextSizeStore } from "@/app/stores/useTextSizeStore";
import ThemeModeSettings from "@/components/ThemeModeSettings";
import TextSizeSettings from "@/components/TextSizeSettings";
import { isTextSize } from "@/app/lib/textSize";
import NotificationFrequencyControl, {
  type NotificationFrequency,
} from "@/components/NotificationFrequencyControl";
import TimezoneSettings from "@/components/TimezoneSettings";
import NotificationChannelMatrix from "@/components/NotificationChannelMatrix";
import CommunicationConsentToggles from "@/components/CommunicationConsentToggles";
import {
  DEFAULT_COMMUNICATION_CONSENT,
  consentPayload,
  resolveCommunicationConsent,
  type CommunicationConsent,
} from "@/lib/communicationConsent";
import {
  globalFlagsFromEventChannels,
  resolveEventChannels,
  toggleEventChannel,
  type ChannelEventType,
  type EventChannels,
  type NotificationChannel,
} from "@/lib/notificationChannels";

const Navbar = dynamic(() => import("../../components/Navbar"), { ssr: false });
// Push relies on browser-only APIs (ServiceWorker, PushManager, Notification),
// so it must never be evaluated during SSR.
const PushNotificationPanel = dynamic(
  () => import("../../components/PushNotificationPanel"),
  { ssr: false }
);
const DataExportPanel = dynamic(() => import("../../components/DataExportPanel"), {
  ssr: false,
});
const RecoveryCodesManager = dynamic(() => import("../../components/RecoveryCodesManager"), {
  ssr: false,
});
const ReferralInvitePanel = dynamic(() => import("../../components/ReferralInvitePanel"), {
  ssr: false,
});

type SettingsTab =
  | "profile"
  | "wallets"
  | "notifications"
  | "security"
  | "referrals"
  | "contractor"
  | "appearance";

type NotificationKey =
  | "emailAlerts"
  | "smsAlerts"
  | "escrowApproaching"
  | "escrowReached"
  | "paymentMissed"
  | "loanMilestones"
  | "loanApproval";

type FreighterModule = {
  isConnected?: () => boolean | Promise<boolean>;
  requestAccess?: () => void | Promise<void>;
  getPublicKey?: () => string | Promise<string>;
};

const tabs: { id: SettingsTab; label: string }[] = [
  { id: "profile", label: "Profile" },
  { id: "wallets", label: "Wallets" },
  { id: "notifications", label: "Notifications & Alerts" },
  { id: "security", label: "Security" },
  { id: "referrals", label: "Referrals" },
  { id: "contractor", label: "Developer/Contractor" },
  { id: "appearance", label: "Appearance" },
];

const notificationDetails: Record<
  NotificationKey,
  { label: string; description: string; category: "channel" | "escrow" | "loan" }
> = {
  emailAlerts: {
    label: "Email Notifications",
    description: "Receive account and protocol updates via email",
    category: "channel",
  },
  smsAlerts: {
    label: "SMS Text Alerts",
    description: "Receive instant mobile SMS alerts for time-critical milestones",
    category: "channel",
  },
  escrowApproaching: {
    label: "Down-Payment Target Approaching (80%+)",
    description: "Alert when escrow savings reach 80% of the target down payment",
    category: "escrow",
  },
  escrowReached: {
    label: "Down-Payment Target Reached (100%)",
    description: "Alert when 30% down payment is fully accumulated and loan unlock is ready",
    category: "escrow",
  },
  paymentMissed: {
    label: "Missed Payment Warning",
    description: "Immediate alert if an escrow contribution or loan repayment installment is missed",
    category: "escrow",
  },
  loanMilestones: {
    label: "Construction Milestone Updates",
    description: "Notification when contractor IPFS proof is uploaded and multisig approves tranche disbursement",
    category: "loan",
  },
  loanApproval: {
    label: "Loan Status & Approval Alerts",
    description: "Alerts when your 70% lending pool loan application is approved or updated",
    category: "loan",
  },
};

// Channels are chosen per event type now (issue #1116), so only the event
// toggles count as notification rules.
const eventNotificationKeys = (Object.keys(notificationDetails) as NotificationKey[]).filter(
  (key) => notificationDetails[key].category !== "channel"
);

type FrequencyCategory = "deposits" | "milestones" | "governance";

const frequencyCategoryDetails: { key: FrequencyCategory; label: string; description: string }[] = [
  {
    key: "deposits",
    label: "Deposits & Down-Payment Progress",
    description: "Escrow approaching/reached alerts (section 2 above).",
  },
  {
    key: "milestones",
    label: "Construction Milestones",
    description: "Milestone disbursement updates (section 3 above).",
  },
  {
    key: "governance",
    label: "Governance Proposals",
    description: "New protocol governance proposals open for voting.",
  },
];

const verifiedWallets = [
  {
    chain: "Ethereum",
    address: "0x71C7656EC7ab88b098defB751B7401B5f6d8976F",
    verifiedAt: "Remittance sender verified",
  },
  {
    chain: "Solana",
    address: "9xQeWvG816bUx9EPjHmaT23yvVM2ZWjbQyPB3GzAykSF",
    verifiedAt: "Remittance sender verified",
  },
  {
    chain: "Base",
    address: "0x4f3A9b9251C2d8B490C3C314478E9465a33c8A21",
    verifiedAt: "Remittance sender verified",
  },
];

function shortenAddress(address: string) {
  if (address.length <= 16) return address;
  return `${address.slice(0, 8)}...${address.slice(-6)}`;
}

function isValidEmail(email: string) {
  return /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email);
}

function isValidWebhookUrl(webhookUrl: string) {
  if (!webhookUrl.trim()) return true;
  try {
    const url = new URL(webhookUrl);
    return url.protocol === "https:" || url.protocol === "http:";
  } catch {
    return false;
  }
}

async function readFreighterPublicKey() {
  const freighter = (await import("@stellar/freighter-api")) as FreighterModule;

  if (typeof freighter.isConnected === "function" && !(await freighter.isConnected())) {
    throw new Error("Freighter is not available or not connected.");
  }

  if (typeof freighter.requestAccess === "function") {
    await freighter.requestAccess();
  }

  if (typeof freighter.getPublicKey === "function") {
    return freighter.getPublicKey();
  }

  throw new Error("Freighter public key API is unavailable.");
}

export default function SettingsPage() {
  const { dataSaver, highContrast, setDataSaver, setHighContrast } = useDataSaver();
  const [activeTab, setActiveTab] = useState<SettingsTab>("profile");
  const [displayName, setDisplayName] = useState("Ada Remit");
  const [email, setEmail] = useState("ada@example.com");
  const [phone, setPhone] = useState("+1 (555) 234-5678");
  const [stellarAddress, setStellarAddress] = useState("");
  const [notifications, setNotifications] = useState<Record<NotificationKey, boolean>>({
    emailAlerts: true,
    smsAlerts: false,
    escrowApproaching: true,
    escrowReached: true,
    paymentMissed: true,
    loanMilestones: true,
    loanApproval: true,
  });
  const [frequencies, setFrequencies] = useState<Record<FrequencyCategory, NotificationFrequency>>({
    deposits: "IMMEDIATE",
    milestones: "IMMEDIATE",
    governance: "IMMEDIATE",
  });
  const [eventChannels, setEventChannels] = useState<EventChannels>(() =>
    resolveEventChannels({ emailAlerts: true, smsAlerts: false })
  );
  const [consent, setConsent] = useState<CommunicationConsent>(DEFAULT_COMMUNICATION_CONSENT);
  const [webhookUrl, setWebhookUrl] = useState("https://partner.example.com/remitmortgage/webhook");
  const [businessName, setBusinessName] = useState("Keystone Build Partners");
  const [registrationNumber, setRegistrationNumber] = useState("NG-RC-204918");
  const [serviceRegion, setServiceRegion] = useState("Lagos, Nigeria");
  const [walletMessage, setWalletMessage] = useState("");
  const [webhookStatus, setWebhookStatus] = useState("");
  const [saveStatus, setSaveStatus] = useState("");
  const [isSaving, setIsSaving] = useState(false);

  const { theme, palette, toggleTheme, togglePalette } = useThemeStore();
  const { textSize, setTextSize } = useTextSizeStore();

  const emailError = email && !isValidEmail(email) ? "Enter a valid linked email address." : "";
  const webhookError =
    webhookUrl && !isValidWebhookUrl(webhookUrl)
      ? "Webhook URL must start with http:// or https://."
      : "";
  const canSave = isValidEmail(email) && isValidWebhookUrl(webhookUrl);

  const enabledNotificationCount = useMemo(
    () => eventNotificationKeys.filter((key) => notifications[key]).length,
    [notifications]
  );

  useEffect(() => {
    async function loadSettings() {
      try {
        const targetId = stellarAddress || email || "default_user";
        const res = await fetch(`/api/user/settings?userId=${encodeURIComponent(targetId)}`);
        if (res.ok) {
          const data = await res.json();
          if (data.settings) {
            if (data.settings.profile) {
              if (data.settings.profile.displayName) setDisplayName(data.settings.profile.displayName);
              if (data.settings.profile.email) setEmail(data.settings.profile.email);
              if (data.settings.profile.phone) setPhone(data.settings.profile.phone);
            }
            if (data.settings.notifications) {
              setNotifications((prev) => ({
                ...prev,
                ...data.settings.notifications,
              }));
              // Seeds any event type without its own channels from the global
              // email/SMS setting, so pre-existing preferences carry over.
              setEventChannels(resolveEventChannels(data.settings.notifications));
              setConsent(resolveCommunicationConsent(data.settings.notifications));
              if (data.settings.notifications.webhookUrl !== undefined) {
                setWebhookUrl(data.settings.notifications.webhookUrl);
              }
              setFrequencies((prev) => ({
                deposits: data.settings.notifications.depositsFrequency ?? prev.deposits,
                milestones: data.settings.notifications.milestonesFrequency ?? prev.milestones,
                governance: data.settings.notifications.governanceFrequency ?? prev.governance,
              }));
            }
            if (data.settings.contractor) {
              if (data.settings.contractor.businessName) setBusinessName(data.settings.contractor.businessName);
              if (data.settings.contractor.registrationNumber)
                setRegistrationNumber(data.settings.contractor.registrationNumber);
              if (data.settings.contractor.serviceRegion) setServiceRegion(data.settings.contractor.serviceRegion);
            }
            if (isTextSize(data.settings.textSize)) {
              setTextSize(data.settings.textSize);
            }
          }
        }
      } catch {
        // Fall back to default state
      }
    }
    loadSettings();
  }, [stellarAddress]);

  async function connectStellarWallet() {
    setWalletMessage("Connecting to Freighter...");

    try {
      const publicKey = await readFreighterPublicKey();
      setStellarAddress(publicKey);
      setWalletMessage("Stellar wallet connected.");
    } catch (error) {
      setWalletMessage(error instanceof Error ? error.message : "Unable to connect Freighter.");
    }
  }

  async function checkWebhookAccessibility() {
    if (!webhookUrl.trim()) {
      setWebhookStatus("Webhook URL is optional.");
      return;
    }

    if (!isValidWebhookUrl(webhookUrl)) {
      setWebhookStatus("Webhook URL format is invalid.");
      return;
    }

    setWebhookStatus("Checking webhook endpoint...");

    try {
      await fetch(webhookUrl, { method: "HEAD", mode: "no-cors" });
      setWebhookStatus("Webhook URL format is valid and endpoint accepted reachability check.");
    } catch {
      setWebhookStatus(
        "Webhook URL format is valid, but the endpoint could not be reached from this browser."
      );
    }
  }

  async function saveSettings(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSaveStatus("");

    if (!canSave) {
      setSaveStatus("Fix the highlighted fields before saving.");
      return;
    }

    setIsSaving(true);

    try {
      const userId = stellarAddress || email;
      const globalChannelFlags = globalFlagsFromEventChannels(eventChannels);

      // Save user profile & notification settings
      const response = await fetch("/api/user/settings", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          userId,
          profile: { displayName, email, phone },
          notifications: {
            ...notifications,
            ...globalChannelFlags,
            eventChannels,
            ...consentPayload(consent),
            webhookUrl,
            depositsFrequency: frequencies.deposits,
            milestonesFrequency: frequencies.milestones,
            governanceFrequency: frequencies.governance,
          },
          contractor: { businessName, registrationNumber, serviceRegion },
          textSize,
        }),
      });

      // Also persist to backend notification preferences API
      await fetch("/api/notifications/preferences", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          address: userId,
          email,
          phone,
          ...globalChannelFlags,
          eventChannels,
          ...consentPayload(consent),
          escrowApproaching: notifications.escrowApproaching,
          escrowReached: notifications.escrowReached,
          paymentMissed: notifications.paymentMissed,
          loanMilestones: notifications.loanMilestones,
          // Governance alerts have no on/off toggle in this UI — only their
          // delivery cadence is configurable, so this always stays enabled.
          governanceAlerts: true,
          depositsFrequency: frequencies.deposits,
          milestonesFrequency: frequencies.milestones,
          governanceFrequency: frequencies.governance,
          webhookUrl,
        }),
      }).catch(() => null);

      const result = await response.json();

      if (!response.ok) {
        throw new Error(result.error || "Settings could not be saved.");
      }

      setSaveStatus("Notification settings and profile saved successfully.");
    } catch (error) {
      setSaveStatus(error instanceof Error ? error.message : "Settings could not be saved.");
    } finally {
      setIsSaving(false);
    }
  }

  function toggleChannel(type: ChannelEventType, channel: NotificationChannel) {
    setEventChannels((current) => toggleEventChannel(current, type, channel));
  }

  function toggleNotification(key: NotificationKey) {
    setNotifications((current) => ({ ...current, [key]: !current[key] }));
  }

  return (
    <main className="rm-app-page min-h-screen bg-[#060913] text-slate-100">
      <Navbar />

      <section className="pt-28 pb-16 px-6">
        <div className="max-w-6xl mx-auto">
          <div className="mb-8">
            <p className="text-xs font-bold uppercase tracking-wider text-cyan-400">Account control center</p>
            <h1 className="text-3xl md:text-5xl font-extrabold text-white mt-1">User Settings</h1>
            <p className="text-slate-400 mt-2 max-w-2xl text-sm">
              Manage profile details, SMS/Email notification preferences for escrow maturity, and contractor status.
            </p>
          </div>

          <div className="grid grid-cols-1 lg:grid-cols-[260px_1fr] gap-6">
            <aside className="bg-slate-900/80 border border-slate-800 rounded-2xl p-3 h-fit backdrop-blur-xl">
              <div className="grid grid-cols-2 sm:grid-cols-4 lg:grid-cols-1 gap-2" role="tablist" aria-label="Settings tabs">
                {tabs.map((tab) => (
                  <button
                    key={tab.id}
                    type="button"
                    role="tab"
                    aria-selected={activeTab === tab.id}
                    onClick={() => setActiveTab(tab.id)}
                    className={`text-left px-4 py-3 rounded-xl text-sm font-semibold transition-all ${
                      activeTab === tab.id
                        ? "bg-gradient-to-r from-cyan-500 to-blue-600 text-white shadow-lg shadow-cyan-500/20"
                        : "text-slate-400 hover:bg-slate-800 hover:text-white"
                    }`}
                  >
                    {tab.label}
                  </button>
                ))}
              </div>
            </aside>

            <form onSubmit={saveSettings} className="bg-slate-900/80 border border-slate-800 rounded-2xl p-6 md:p-8 backdrop-blur-xl shadow-2xl">
              {activeTab === "profile" && (
                <section role="tabpanel" aria-label="Profile settings" className="space-y-6">
                  <div>
                    <h2 className="text-2xl font-bold text-white">Borrower Profile</h2>
                    <p className="text-slate-400 text-sm mt-1">Keep your contact channels updated for SMS and email alerts.</p>
                  </div>

                  <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
                    <label className="space-y-2">
                      <span className="text-xs font-semibold text-slate-300">Display Name</span>
                      <input
                        value={displayName}
                        onChange={(event) => setDisplayName(event.target.value)}
                        className="w-full p-3.5 rounded-xl border border-slate-700 bg-slate-950/70 text-white placeholder-slate-500 focus:outline-none focus:border-cyan-500"
                      />
                    </label>

                    <label className="space-y-2">
                      <span className="text-xs font-semibold text-slate-300">Linked Email Address (Email Alerts)</span>
                      <input
                        type="email"
                        value={email}
                        onChange={(event) => setEmail(event.target.value)}
                        className="w-full p-3.5 rounded-xl border border-slate-700 bg-slate-950/70 text-white placeholder-slate-500 focus:outline-none focus:border-cyan-500"
                      />
                      {emailError && <span className="text-xs text-red-400">{emailError}</span>}
                    </label>

                    <label className="space-y-2 md:col-span-2">
                      <span className="text-xs font-semibold text-slate-300">Mobile Phone Number (SMS Alerts)</span>
                      <input
                        type="tel"
                        value={phone}
                        onChange={(event) => setPhone(event.target.value)}
                        placeholder="+1 (555) 000-0000"
                        className="w-full p-3.5 rounded-xl border border-slate-700 bg-slate-950/70 text-white placeholder-slate-500 focus:outline-none focus:border-cyan-500 font-mono text-sm"
                      />
                      <span className="text-xs text-slate-400 block">
                        Used for urgent SMS notifications (e.g. escrow target reached, missed payment warnings).
                      </span>
                    </label>
                  </div>
                  <div className="mt-6 rounded-xl border border-slate-800 bg-slate-950/60 p-5">
                    <div className="flex flex-col md:flex-row md:items-center md:justify-between gap-4">
                      <div>
                        <h3 className="text-sm font-semibold text-white">Guided Product Tour</h3>
                        <p className="text-xs text-slate-400 mt-1">
                          Re-run the first-time walkthrough of the dashboard features.
                        </p>
                      </div>
                      <button
                        onClick={() => getProductTourStore().getState().reset()}
                        className="btn-outline-blue whitespace-nowrap"
                      >
                        Replay Tour
                      </button>
                    </div>
                  </div>
                  <div className="space-y-3 rounded-xl border border-slate-800 bg-slate-950/60 p-5">
                    <h3 className="text-sm font-semibold text-white">Accessibility & data use</h3>
                    <label className="flex items-start justify-between gap-4 text-sm text-slate-200">
                      <span><span className="font-semibold">Data saver</span><span className="block text-xs text-slate-400 mt-1">Honors your browser&apos;s Save-Data hint, reduces polling and chart payloads, and defers heavy visuals.</span></span>
                      <input aria-label="Data saver" type="checkbox" checked={dataSaver} onChange={(event) => setDataSaver(event.target.checked)} className="mt-1 h-5 w-5 accent-cyan-500" />
                    </label>
                  </div>
                  <DataExportPanel />
                </section>
              )}

              {activeTab === "wallets" && (
                <section role="tabpanel" aria-label="Wallet settings" className="space-y-6">
                  <div>
                    <h2 className="text-2xl font-bold text-white">Stellar & Remittance Wallets</h2>
                    <p className="text-slate-400 text-sm mt-1">
                      View your connected Freighter address and verified remittance sending wallets.
                    </p>
                  </div>

                  <div className="rounded-xl border border-slate-800 bg-slate-950/60 p-5">
                    <div className="flex flex-col md:flex-row md:items-center md:justify-between gap-4">
                      <div>
                        <p className="text-xs text-slate-400 font-semibold uppercase">Connected Stellar Address</p>
                        <p className="font-mono text-sm break-all mt-1 text-cyan-300">
                          {stellarAddress || "No Stellar wallet connected"}
                        </p>
                      </div>
                      <button type="button" onClick={connectStellarWallet} className="btn-primary !py-2.5 !px-5 text-xs">
                        Connect Freighter
                      </button>
                    </div>
                    {walletMessage && <p className="text-xs text-slate-400 mt-3">{walletMessage}</p>}
                  </div>

                  <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
                    {verifiedWallets.map((wallet) => (
                      <article key={`${wallet.chain}-${wallet.address}`} className="rounded-xl border border-slate-800 bg-slate-950/60 p-5">
                        <span className="inline-flex rounded-full bg-cyan-500/10 px-3 py-1 text-xs font-bold text-cyan-400 border border-cyan-500/20">
                          {wallet.chain}
                        </span>
                        <p className="font-mono text-xs break-all mt-3 text-slate-200" title={wallet.address}>
                          {shortenAddress(wallet.address)}
                        </p>
                        <p className="text-xs text-emerald-400 mt-2 font-medium">✓ {wallet.verifiedAt}</p>
                      </article>
                    ))}
                  </div>
                </section>
              )}

              {activeTab === "notifications" && (
                <section role="tabpanel" aria-label="Notification settings" className="space-y-8">
                  <div>
                    <h2 className="text-2xl font-bold text-white">Dynamic Notification Preferences</h2>
                    <p className="text-slate-400 text-sm mt-1">
                      Configure SMS and email alerts for escrow maturity goals, missed payments, and milestone disbursements.
                    </p>
                  </div>

                  {/* Channel Preferences — per event type (issue #1116) */}
                  <div className="space-y-3">
                    <h3 className="text-xs font-bold uppercase tracking-wider text-cyan-400">1. Delivery Channels</h3>
                    <p className="text-xs text-slate-400">
                      Choose how each kind of alert reaches you — for example payment reminders by SMS and
                      email, governance updates by email only. Pick as many channels as you like per alert.
                    </p>
                    <NotificationChannelMatrix value={eventChannels} onToggle={toggleChannel} />
                  </div>

                  {/* Escrow Maturity Milestones */}
                  <div className="space-y-3">
                    <h3 className="text-xs font-bold uppercase tracking-wider text-cyan-400">2. Escrow & Down-Payment Milestone Alerts</h3>
                    <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
                      {(["escrowApproaching", "escrowReached", "paymentMissed"] as NotificationKey[]).map((key) => {
                        const item = notificationDetails[key];
                        const enabled = notifications[key];
                        return (
                          <button
                            key={key}
                            type="button"
                            onClick={() => toggleNotification(key)}
                            aria-pressed={enabled}
                            className={`rounded-xl border p-5 text-left transition-all flex flex-col justify-between ${
                              enabled
                                ? "border-emerald-500/50 bg-emerald-500/10 text-white"
                                : "border-slate-800 bg-slate-950/40 text-slate-400 hover:border-slate-700"
                            }`}
                          >
                            <div>
                              <div className="flex items-center justify-between mb-2">
                                <span className="text-xs font-semibold text-slate-400">Escrow Alert</span>
                                <span className={`w-3 h-3 rounded-full ${enabled ? "bg-emerald-400 shadow-sm shadow-emerald-400" : "bg-slate-700"}`} />
                              </div>
                              <span className="text-sm font-bold text-white leading-tight block">{item.label}</span>
                              <p className="text-xs text-slate-400 mt-2 leading-relaxed">{item.description}</p>
                            </div>
                            <span className="text-[11px] font-semibold mt-4 text-emerald-300">
                              {enabled ? "✓ Alert Enabled" : "Disabled"}
                            </span>
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  {/* Loan & Construction Milestones */}
                  <div className="space-y-3">
                    <h3 className="text-xs font-bold uppercase tracking-wider text-cyan-400">3. Construction & Loan Disbursement Alerts</h3>
                    <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                      {(["loanMilestones", "loanApproval"] as NotificationKey[]).map((key) => {
                        const item = notificationDetails[key];
                        const enabled = notifications[key];
                        return (
                          <button
                            key={key}
                            type="button"
                            onClick={() => toggleNotification(key)}
                            aria-pressed={enabled}
                            className={`rounded-xl border p-5 text-left transition-all ${
                              enabled
                                ? "border-indigo-500/50 bg-indigo-500/10 text-white"
                                : "border-slate-800 bg-slate-950/40 text-slate-400 hover:border-slate-700"
                            }`}
                          >
                            <div className="flex items-center justify-between mb-1">
                              <span className="text-sm font-bold text-white">{item.label}</span>
                              <span className={`px-2.5 py-0.5 rounded-full text-[10px] font-bold ${enabled ? "bg-indigo-500 text-white" : "bg-slate-800 text-slate-400"}`}>
                                {enabled ? "ENABLED" : "DISABLED"}
                              </span>
                            </div>
                            <p className="text-xs text-slate-400 mt-2 leading-relaxed">{item.description}</p>
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  {/* Browser Push */}
                  <div className="space-y-3 pt-2 border-t border-slate-800">
                    <h3 className="text-xs font-bold uppercase tracking-wider text-cyan-400">
                      4. Browser Push Notifications
                    </h3>
                    <PushNotificationPanel address={stellarAddress || email || "default_user"} />
                  </div>

                  {/* Partner Webhook Endpoint */}
                  <label className="block space-y-2 pt-2 border-t border-slate-800">
                    <span className="text-xs font-bold uppercase tracking-wider text-cyan-400">5. Partner Webhook Integration</span>
                    <p className="text-xs text-slate-400">Receive automated JSON webhooks when escrow maturity milestones occur.</p>
                    <div className="flex flex-col sm:flex-row gap-3 pt-2">
                      <input
                        value={webhookUrl}
                        onChange={(event) => {
                          setWebhookUrl(event.target.value);
                          setWebhookStatus("");
                        }}
                        placeholder="https://partner.example.com/webhook"
                        className="w-full p-3.5 rounded-xl border border-slate-700 bg-slate-950/70 text-white placeholder-slate-500 font-mono text-xs focus:outline-none focus:border-cyan-500"
                      />
                      <button type="button" onClick={checkWebhookAccessibility} className="btn-outline-blue text-xs !py-3 !px-5 whitespace-nowrap">
                        Test Webhook
                      </button>
                    </div>
                    {webhookError && <span className="text-xs text-red-400 block">{webhookError}</span>}
                    {webhookStatus && <span className="text-xs text-cyan-300 block">{webhookStatus}</span>}
                  </label>

                  {/* Notification Frequency */}
                  <div className="space-y-3 pt-2 border-t border-slate-800">
                    <h3 className="text-xs font-bold uppercase tracking-wider text-cyan-400">
                      6. Notification Frequency
                    </h3>
                    <p className="text-xs text-slate-400">
                      Choose how often you receive non-urgent alerts for each category below.
                      Immediate sends one email per event; digests batch that category's alerts
                      into a single email at the cadence you pick.
                    </p>
                    <div className="space-y-3">
                      {frequencyCategoryDetails.map((cat) => (
                        <NotificationFrequencyControl
                          key={cat.key}
                          label={cat.label}
                          description={cat.description}
                          value={frequencies[cat.key]}
                          onChange={(value) =>
                            setFrequencies((prev) => ({ ...prev, [cat.key]: value }))
                          }
                        />
                      ))}
                      <NotificationFrequencyControl
                        label="Security Alerts"
                        description="New-device logins and other security-sensitive events."
                        value="IMMEDIATE"
                        onChange={() => {}}
                        locked
                        lockedReason="Security alerts always send immediately and can't be delayed or batched — this keeps you from missing unauthorized account activity while waiting on a digest."
                      />
                    </div>
                  </div>

                  {/* Communication consent — marketing vs. transactional (issue #1293) */}
                  <div className="space-y-3 pt-2 border-t border-slate-800">
                    <h3 className="text-xs font-bold uppercase tracking-wider text-cyan-400">
                      7. Communication Consent
                    </h3>
                    <p className="text-xs text-slate-400">
                      Marketing and transactional messages are controlled separately. Changing one
                      never changes the other.
                    </p>
                    <CommunicationConsentToggles value={consent} onChange={setConsent} />
                  </div>

                  <div className="p-4 rounded-xl bg-slate-950/60 border border-slate-800 flex items-center justify-between text-xs text-slate-400">
                    <span>Active Notification Rules:</span>
                    <span className="font-bold text-white">{enabledNotificationCount} of {eventNotificationKeys.length} enabled</span>
                  </div>
                </section>
              )}

              {activeTab === "security" && (
                <section role="tabpanel" aria-label="Security settings" className="space-y-6">
                  <div>
                    <h2 className="text-2xl font-bold text-white">Security</h2>
                    <p className="text-slate-400 text-sm mt-1">
                      Manage two-factor authentication recovery so you can always get back into your account.
                    </p>
                  </div>
                  <RecoveryCodesManager />
                </section>
              )}

              {activeTab === "referrals" && (
                <section role="tabpanel" aria-label="Referral settings" className="space-y-6">
                  <ReferralInvitePanel ownerAddress={stellarAddress} />
                </section>
              )}

              {activeTab === "contractor" && (
                <section
                  role="tabpanel"
                  aria-label="Developer and contractor settings"
                  className="space-y-6"
                >
                  <div>
                    <h2 className="text-2xl font-bold text-white">Developer / Contractor Credentials</h2>
                    <p className="text-slate-400 text-sm mt-1">
                      Review whitelist status and registered credentials for construction disbursements.
                    </p>
                  </div>

                  <div className="rounded-xl border border-emerald-500/30 bg-emerald-500/10 p-5">
                    <p className="text-xs font-semibold text-emerald-300 uppercase">Multisig Whitelist Status</p>
                    <p className="text-lg font-bold text-white mt-1">✓ Whitelisted Approved Contractor</p>
                  </div>

                  <div className="grid grid-cols-1 md:grid-cols-3 gap-5">
                    <label className="space-y-2">
                      <span className="text-xs font-semibold text-slate-300">Registered Business Name</span>
                      <input
                        value={businessName}
                        onChange={(event) => setBusinessName(event.target.value)}
                        className="w-full p-3.5 rounded-xl border border-slate-700 bg-slate-950/70 text-white focus:outline-none focus:border-cyan-500"
                      />
                    </label>
                    <label className="space-y-2">
                      <span className="text-xs font-semibold text-slate-300">Registration Number</span>
                      <input
                        value={registrationNumber}
                        onChange={(event) => setRegistrationNumber(event.target.value)}
                        className="w-full p-3.5 rounded-xl border border-slate-700 bg-slate-950/70 text-white focus:outline-none focus:border-cyan-500"
                      />
                    </label>
                    <label className="space-y-2">
                      <span className="text-xs font-semibold text-slate-300">Service Region</span>
                      <input
                        value={serviceRegion}
                        onChange={(event) => setServiceRegion(event.target.value)}
                        className="w-full p-3.5 rounded-xl border border-slate-700 bg-slate-950/70 text-white focus:outline-none focus:border-cyan-500"
                      />
                    </label>
                  </div>
                </section>
              )}

              {activeTab === "appearance" && (
                <section role="tabpanel" aria-label="Appearance settings" className="space-y-8">
                  <div>
                    <h2 className="text-2xl font-bold text-white">Appearance</h2>
                    <p className="text-slate-400 text-sm mt-1">
                      Customize the visual theme and accessibility palette. Preferences persist across sessions.
                    </p>
                  </div>

                  <ThemeModeSettings />
                  <TimezoneSettings userId={stellarAddress || email || "anonymous"} />

                  <TextSizeSettings />

                  {/* Theme: Light / Dark / High contrast (picking one switches to Manual mode) */}
                  <div className="space-y-3">
                    <h3 className="text-xs font-bold uppercase tracking-wider text-cyan-400">Color Theme</h3>
                    <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
                      {(["dark", "light"] as const).map((t) => (
                        <button
                          key={t}
                          type="button"
                          aria-pressed={theme === t && !highContrast}
                          onClick={() => {
                            if (theme !== t) toggleTheme();
                            if (highContrast) setHighContrast(false);
                          }}
                          className={`rounded-xl border p-5 text-start transition-all flex items-start gap-4 ${
                            theme === t && !highContrast
                              ? "border-cyan-500 bg-cyan-500/10 shadow-lg shadow-cyan-500/10"
                              : "border-slate-800 bg-slate-950/40 text-slate-400 hover:border-slate-700"
                          }`}
                        >
                          <span className={`mt-0.5 w-9 h-9 rounded-lg flex items-center justify-center flex-shrink-0 ${t === "dark" ? "bg-slate-800 text-slate-200" : "bg-amber-100 text-amber-700"}`}>
                            {t === "dark" ? (
                              <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                                <path d="M21 12.79A9 9 0 1 1 11.21 3a7 7 0 0 0 9.79 9.79z" />
                              </svg>
                            ) : (
                              <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                                <circle cx="12" cy="12" r="5" />
                                <path d="M12 1v2M12 21v2M4.22 4.22l1.42 1.42M18.36 18.36l1.42 1.42M1 12h2M21 12h2M4.22 19.78l1.42-1.42M18.36 5.64l1.42-1.42" strokeWidth="2" stroke="currentColor" fill="none" />
                              </svg>
                            )}
                          </span>
                          <div>
                            <span className="text-sm font-bold text-white capitalize">{t} Mode</span>
                            <p className="text-xs text-slate-400 mt-1">
                              {t === "dark" ? "Deep navy background with high-contrast accents." : "Light paper background for bright environments."}
                            </p>
                            {theme === t && !highContrast && (
                              <span className="inline-block mt-2 px-2 py-0.5 rounded-full text-[10px] font-bold bg-cyan-500 text-slate-950">ACTIVE</span>
                            )}
                          </div>
                        </button>
                      ))}

                      <button
                        type="button"
                        aria-pressed={highContrast}
                        onClick={() => setHighContrast(!highContrast)}
                        className={`rounded-xl border p-5 text-start transition-all flex items-start gap-4 ${
                          highContrast
                            ? "border-cyan-500 bg-cyan-500/10 shadow-lg shadow-cyan-500/10"
                            : "border-slate-800 bg-slate-950/40 text-slate-400 hover:border-slate-700"
                        }`}
                      >
                        <span className="mt-0.5 w-9 h-9 rounded-lg flex items-center justify-center flex-shrink-0 bg-black text-white border border-white">
                          <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true">
                            <circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" strokeWidth="2" />
                            <path d="M12 3a9 9 0 0 1 0 18z" fill="currentColor" />
                          </svg>
                        </span>
                        <div>
                          <span className="text-sm font-bold text-white">High Contrast</span>
                          <p className="text-xs text-slate-400 mt-1">
                            Pure black surfaces and maximum-contrast text meeting WCAG AAA, layered on your theme.
                          </p>
                          {highContrast && (
                            <span className="inline-block mt-2 px-2 py-0.5 rounded-full text-[10px] font-bold bg-cyan-500 text-slate-950">ACTIVE</span>
                          )}
                        </div>
                      </button>
                    </div>
                  </div>

                  {/* Color Palette: Default / Color-Blind Friendly */}
                  <div className="space-y-3">
                    <h3 className="text-xs font-bold uppercase tracking-wider text-cyan-400">Status Color Palette</h3>
                    <p className="text-xs text-slate-400">
                      The color-blind-friendly palette replaces green/red/amber status indicators with shapes and high-contrast colors that remain distinguishable across common color vision deficiencies (protanopia, deuteranopia, tritanopia).
                    </p>
                    <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                      {(["default", "colorblind"] as const).map((p) => (
                        <button
                          key={p}
                          type="button"
                          aria-pressed={palette === p}
                          onClick={() => palette !== p && togglePalette()}
                          className={`rounded-xl border p-5 text-left transition-all ${
                            palette === p
                              ? "border-cyan-500 bg-cyan-500/10 shadow-lg shadow-cyan-500/10"
                              : "border-slate-800 bg-slate-950/40 text-slate-400 hover:border-slate-700"
                          }`}
                        >
                          <div className="flex items-center justify-between mb-3">
                            <span className="text-sm font-bold text-white">
                              {p === "default" ? "Default Palette" : "Color-Blind Friendly"}
                            </span>
                            {palette === p && (
                              <span className="px-2.5 py-0.5 rounded-full text-[10px] font-bold bg-cyan-500 text-slate-950">ACTIVE</span>
                            )}
                          </div>

                          {/* Palette preview swatches */}
                          <div className="flex items-center gap-2 mt-1" aria-hidden="true">
                            {p === "default" ? (
                              <>
                                <span className="w-5 h-5 rounded-full bg-[#10b981] border border-white/10" title="Success (green)" />
                                <span className="w-5 h-5 rounded-full bg-[#f59e0b] border border-white/10" title="Warning (amber)" />
                                <span className="w-5 h-5 rounded-full bg-[#ef4444] border border-white/10" title="Error (red)" />
                                <span className="w-5 h-5 rounded-full bg-[#06b6d4] border border-white/10" title="Info (cyan)" />
                              </>
                            ) : (
                              <>
                                <span className="w-5 h-5 rounded-full bg-[#0066cc] border border-white/10" title="Success (blue)" />
                                <span
                                  className="w-0 h-0 border-l-[10px] border-r-[10px] border-b-[18px] border-l-transparent border-r-transparent border-b-[#ff8800]"
                                  title="Warning (orange triangle)"
                                />
                                <span className="w-5 h-5 rounded-[2px] bg-[#cc0000] border border-white/10" title="Error (red square)" />
                                <span
                                  className="w-4 h-4 rotate-45 bg-[#6600cc] border border-white/10"
                                  title="Info (purple diamond)"
                                />
                              </>
                            )}
                          </div>

                          <p className="text-xs text-slate-400 mt-3 leading-relaxed">
                            {p === "default"
                              ? "Standard green/amber/red palette for most users."
                              : "Validated against protanopia, deuteranopia, and tritanopia simulations. Uses distinct shapes alongside color to convey status."}
                          </p>
                        </button>
                      ))}
                    </div>
                  </div>

                  {/* Live status indicator preview */}
                  <div className="rounded-xl border border-slate-800 bg-slate-950/60 p-5 space-y-3">
                    <h3 className="text-xs font-bold uppercase tracking-wider text-slate-400">Status Indicator Preview</h3>
                    <p className="text-xs text-slate-500">These indicators update instantly as you switch palettes above.</p>
                    <div className="flex flex-wrap gap-4 pt-1">
                      <span className="status-indicator success">Healthy / Approved</span>
                      <span className="status-indicator warning">Pending / Warning</span>
                      <span className="status-indicator error">Overdue / Error</span>
                      <span className="status-indicator info">Info / Secondary</span>
                      <span className="status-indicator neutral">Neutral</span>
                    </div>
                  </div>
                </section>
              )}

              <div className="mt-8 flex flex-col md:flex-row md:items-center md:justify-between gap-4 border-t border-slate-800 pt-6">
                <p className="text-xs font-medium text-slate-400">
                  {saveStatus || "Preferences persist in backend PostgreSQL database configurations."}
                </p>
                <button type="submit" disabled={!canSave || isSaving} className="btn-cta disabled:opacity-60 disabled:cursor-not-allowed">
                  {isSaving ? "Saving Settings..." : "Save Preferences"}
                </button>
              </div>
            </form>
          </div>
        </div>
      </section>
    </main>
  );
}
