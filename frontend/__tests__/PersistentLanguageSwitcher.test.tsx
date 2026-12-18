import React from "react";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";

// Lightweight next-intl mock that reads live messages from NextIntlClientProvider
jest.mock("next-intl", () => {
  const ReactMod = jest.requireActual<typeof import("react")>("react");
  const IntlCtx = ReactMod.createContext<{
    locale: string;
    messages: Record<string, Record<string, string>>;
  }>({ locale: "en", messages: {} });

  return {
    NextIntlClientProvider: ({
      locale,
      messages,
      children,
    }: {
      locale: string;
      messages: Record<string, Record<string, string>>;
      children: React.ReactNode;
    }) =>
      ReactMod.createElement(
        IntlCtx.Provider,
        { value: { locale, messages } },
        children
      ),
    useLocale: () => ReactMod.useContext(IntlCtx).locale,
    useTranslations: (ns: string) => {
      const { messages } = ReactMod.useContext(IntlCtx);
      return (key: string) => messages?.[ns]?.[key] ?? key;
    },
  };
});

import { useTranslations } from "next-intl";
import { LocalePreferenceProvider, LocaleAccountSync } from "@/context/LocaleContext";
import WalletAccountMenu from "@/components/WalletAccountMenu";

let mockPublicKey: string | null = null;
let mockIsConnected = false;

jest.mock("@/context/WalletContext", () => ({
  WALLET_PROVIDER_LABELS: {
    stellar: "Stellar",
    ledger: "Ledger",
    evm: "EVM",
    solana: "Solana",
  },
  useWallet: () => ({
    publicKey: mockPublicKey,
    activeAddress: mockPublicKey,
    isConnected: mockIsConnected,
  }),
}));

function TranslatedHeader() {
  const t = useTranslations("nav");
  return <h1 data-testid="translated-nav-help">{t("help")}</h1>;
}

function TestApp({ initialLocale = "en" as const }: { initialLocale?: "en" | "es" | "fr" }) {
  return (
    <LocalePreferenceProvider initialLocale={initialLocale}>
      <LocaleAccountSync />
      <TranslatedHeader />
      <WalletAccountMenu
        connectedWallets={
          mockPublicKey
            ? [
                {
                  provider: "stellar",
                  label: "Stellar",
                  address: mockPublicKey,
                  isActive: true,
                  usdcBalance: "100.00",
                },
              ]
            : []
        }
        onSetActive={jest.fn()}
        onDisconnect={jest.fn()}
        connectors={{}}
      />
    </LocalePreferenceProvider>
  );
}

describe("Persistent Language Switcher (#1206)", () => {
  const originalFetch = global.fetch;

  beforeEach(() => {
    mockPublicKey = null;
    mockIsConnected = false;
    document.cookie = "NEXT_LOCALE=;path=/;max-age=0";

    const backendAccountLocales = new Map<string, string>();
    global.fetch = jest.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = typeof input === "string" ? input : input.toString();
      const parsed = new URL(url, "http://localhost");
      if (init?.method === "POST") {
        const body = JSON.parse(String(init.body ?? "{}")) as { address?: string; locale?: string };
        if (body.address && body.locale) {
          backendAccountLocales.set(body.address, body.locale);
        }
        return {
          ok: true,
          status: 200,
          json: async () => ({ success: true, settings: { locale: body.locale ?? "en" } }),
        } as Response;
      }
      const address = parsed.searchParams.get("address") ?? "";
      return {
        ok: true,
        status: 200,
        json: async () => ({
          success: true,
          settings: { locale: backendAccountLocales.get(address) ?? "en" },
        }),
      } as Response;
    }) as unknown as typeof fetch;
  });

  afterAll(() => {
    global.fetch = originalFetch;
  });

  it("changes the display language immediately without reload and persists across sign-in on another simulated device", async () => {
    const accountAddress = "GCTESTDEVICEPERSISTENCEUSER0000000000000000000000000001";
    mockPublicKey = accountAddress;
    mockIsConnected = true;

    // Device 1: user signs in with default English and switches to Spanish
    const device1 = render(<TestApp initialLocale="en" />);
    expect(screen.getByTestId("translated-nav-help")).toHaveTextContent("Help Center");

    const switcher = screen.getByLabelText("Account language");
    fireEvent.change(switcher, { target: { value: "es" } });

    // Immediate update without full page reload
    expect(screen.getByTestId("translated-nav-help")).toHaveTextContent("Centro de ayuda");
    expect(document.documentElement.lang).toBe("es");

    await waitFor(() => {
      expect(global.fetch).toHaveBeenCalledWith(
        "/api/user/settings",
        expect.objectContaining({ method: "POST" })
      );
    });

    device1.unmount();

    // Device 2: brand new browser state (cookies cleared, starts on English)
    document.cookie = "NEXT_LOCALE=;path=/;max-age=0";
    document.documentElement.lang = "en";

    render(<TestApp initialLocale="en" />);

    // Persisted Spanish language is fetched from backend and applied automatically on sign-in
    await waitFor(() => {
      expect(screen.getByTestId("translated-nav-help")).toHaveTextContent("Centro de ayuda");
    });
    expect((screen.getByLabelText("Account language") as HTMLSelectElement).value).toBe("es");
  });
});
