import React, { useState } from "react";
import { fireEvent, render, screen, within } from "@testing-library/react";
import CommunicationConsentToggles from "@/components/CommunicationConsentToggles";
import {
  CONSENT_COPY,
  DEFAULT_COMMUNICATION_CONSENT,
  REQUIRED_MESSAGES_NOTE,
  consentPayload,
  resolveCommunicationConsent,
  setCommunicationConsent,
  type CommunicationConsent,
} from "@/lib/communicationConsent";

function Harness({ initial = DEFAULT_COMMUNICATION_CONSENT, spy }: { initial?: CommunicationConsent; spy?: jest.Mock }) {
  const [value, setValue] = useState(initial);
  return (
    <CommunicationConsentToggles
      value={value}
      onChange={(next) => {
        spy?.(next);
        setValue(next);
      }}
    />
  );
}

const marketing = () => screen.getByRole("switch", { name: CONSENT_COPY.marketing.label });
const transactional = () => screen.getByRole("switch", { name: CONSENT_COPY.transactional.label });

describe("communication consent (#1293)", () => {
  it("defaults to marketing off and transactional on", () => {
    render(<Harness />);
    expect(marketing()).toHaveAttribute("aria-checked", "false");
    expect(transactional()).toHaveAttribute("aria-checked", "true");
  });

  it("toggling marketing never changes transactional", () => {
    const spy = jest.fn();
    render(<Harness spy={spy} />);
    fireEvent.click(marketing());
    expect(marketing()).toHaveAttribute("aria-checked", "true");
    expect(transactional()).toHaveAttribute("aria-checked", "true");
    expect(spy).toHaveBeenLastCalledWith({ marketing: true, transactional: true });
    fireEvent.click(marketing());
    expect(marketing()).toHaveAttribute("aria-checked", "false");
    expect(transactional()).toHaveAttribute("aria-checked", "true");
  });

  it("toggling transactional never changes marketing", () => {
    const spy = jest.fn();
    render(<Harness initial={{ marketing: true, transactional: true }} spy={spy} />);
    fireEvent.click(transactional());
    expect(transactional()).toHaveAttribute("aria-checked", "false");
    expect(marketing()).toHaveAttribute("aria-checked", "true");
    expect(spy).toHaveBeenLastCalledWith({ marketing: true, transactional: false });
  });

  it("describes what each category includes and excludes", () => {
    render(<Harness />);
    for (const key of ["marketing", "transactional"] as const) {
      const includes = within(screen.getByTestId(`consent-${key}-includes`));
      for (const item of CONSENT_COPY[key].includes) expect(includes.getByText(item)).toBeInTheDocument();
      const excludes = within(screen.getByTestId(`consent-${key}-excludes`));
      for (const item of CONSENT_COPY[key].excludes) expect(excludes.getByText(item)).toBeInTheDocument();
    }
    expect(within(screen.getByTestId("consent-transactional-includes")).getByText(/Security alerts/)).toBeInTheDocument();
    expect(within(screen.getByTestId("consent-marketing-includes")).getByText(/Promotions/)).toBeInTheDocument();
    // Account activity is explicitly not marketing.
    expect(within(screen.getByTestId("consent-marketing-excludes")).getByText(/loan, escrow, payments/)).toBeInTheDocument();
  });

  it("states that required transactional messages cannot be disabled, even when the toggle is off", () => {
    render(<Harness initial={{ marketing: false, transactional: false }} />);
    expect(screen.getByTestId("consent-required-note")).toHaveTextContent(REQUIRED_MESSAGES_NOTE);
    expect(screen.queryByTestId("consent-marketing")?.textContent).not.toContain(REQUIRED_MESSAGES_NOTE);
  });
});

describe("communicationConsent helpers", () => {
  it("setCommunicationConsent changes exactly one flag", () => {
    const base = { marketing: false, transactional: true };
    expect(setCommunicationConsent(base, "marketing", true)).toEqual({ marketing: true, transactional: true });
    expect(setCommunicationConsent(base, "transactional", false)).toEqual({ marketing: false, transactional: false });
  });

  it("resolves stored values and defaults missing or malformed ones", () => {
    expect(resolveCommunicationConsent(null)).toEqual(DEFAULT_COMMUNICATION_CONSENT);
    expect(resolveCommunicationConsent({ marketingConsent: true })).toEqual({ marketing: true, transactional: true });
    expect(resolveCommunicationConsent({ marketingConsent: "yes", transactionalConsent: false })).toEqual({
      marketing: false,
      transactional: false,
    });
  });

  it("builds the wire payload", () => {
    expect(consentPayload({ marketing: true, transactional: false })).toEqual({
      marketingConsent: true,
      transactionalConsent: false,
    });
  });
});
