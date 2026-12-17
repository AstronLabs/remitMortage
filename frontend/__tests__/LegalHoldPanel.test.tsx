import React, { useState } from "react";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import LegalHoldPanel from "@/components/admin/LegalHoldPanel";
import {
  RELEASE_CONFIRMATION_TEXT,
  RELEASE_EXPOSURE_WARNING,
  isHoldActive,
  validatePlaceHold,
  type HeldRecord,
  type LegalHold,
  type LegalHoldApi,
} from "@/lib/legalHold";

const hold = (over: Partial<LegalHold> = {}): LegalHold => ({
  holdId: "hold-1",
  reason: "fraud_review",
  createdBy: "GADMIN",
  createdAt: "2026-01-02T00:00:00.000Z",
  expiresAt: null,
  liftedAt: null,
  liftedBy: null,
  ...over,
});

const record = (holds: LegalHold[] = []): HeldRecord => ({
  requestId: "req-1",
  walletAddress: "GBORROWER",
  status: holds.length ? "legal_hold" : "pending",
  holds,
});

function Harness({ initial, api }: { initial: HeldRecord; api: LegalHoldApi }) {
  const [current, setCurrent] = useState(initial);
  return <LegalHoldPanel record={current} onChange={setCurrent} api={api} />;
}

function makeApi(overrides: Partial<LegalHoldApi> = {}): jest.Mocked<LegalHoldApi> {
  return {
    getRecord: jest.fn(),
    placeHold: jest.fn(),
    releaseHold: jest.fn(),
    ...overrides,
  } as jest.Mocked<LegalHoldApi>;
}

describe("LegalHoldPanel (#1292)", () => {
  it("cannot place a hold without a reason", async () => {
    const api = makeApi();
    render(<Harness initial={record()} api={api} />);

    fireEvent.submit(screen.getByRole("button", { name: "Place legal hold" }).closest("form")!);

    expect(await screen.findByRole("alert")).toHaveTextContent("Choose the reason for this legal hold.");
    expect(api.placeHold).not.toHaveBeenCalled();
    expect(screen.queryByTestId("legal-hold-badge")).not.toBeInTheDocument();
  });

  it("places a hold with a reason and then shows it as held, with the reason", async () => {
    const api = makeApi();
    api.placeHold.mockResolvedValue(record([hold({ reason: "tax_compliance" })]));
    render(<Harness initial={record()} api={api} />);

    fireEvent.change(screen.getByLabelText(/Reason for legal hold/), { target: { value: "tax_compliance" } });
    fireEvent.click(screen.getByRole("button", { name: "Place legal hold" }));

    await waitFor(() => expect(api.placeHold).toHaveBeenCalledWith("req-1", "tax_compliance"));
    const badge = await screen.findByTestId("legal-hold-badge");
    expect(badge).toHaveTextContent("Legal hold active");
    expect(badge).toHaveTextContent(/exempt from automated retention purging/);
    expect(within(badge).getByTestId("legal-hold-reason")).toHaveTextContent("Tax compliance");
  });

  it("clearly shows an existing hold and its reason, and nothing for an unheld or released record", () => {
    const { rerender } = render(
      <LegalHoldPanel record={record([hold({ reason: "regulatory_investigation" })])} onChange={jest.fn()} api={makeApi()} />
    );
    expect(screen.getByTestId("legal-hold-badge")).toHaveTextContent("Regulatory investigation");

    rerender(
      <LegalHoldPanel
        record={record([hold({ liftedAt: "2026-02-01T00:00:00.000Z", liftedBy: "GADMIN" })])}
        onChange={jest.fn()}
        api={makeApi()}
      />
    );
    expect(screen.queryByTestId("legal-hold-badge")).not.toBeInTheDocument();
  });

  it("requires confirmation to release a hold, and warns what releasing exposes the record to", async () => {
    const api = makeApi();
    api.releaseHold.mockResolvedValue(record([hold({ liftedAt: "2026-02-01T00:00:00.000Z" })]));
    render(<Harness initial={record([hold()])} api={api} />);

    fireEvent.click(screen.getByRole("button", { name: /Release hold: Fraud review/ }));

    const dialog = await screen.findByRole("alertdialog");
    expect(dialog).toHaveTextContent(RELEASE_EXPOSURE_WARNING);
    // Nothing released just by opening the dialog.
    expect(api.releaseHold).not.toHaveBeenCalled();

    const confirm = within(dialog).getByRole("button", { name: "Release hold" });
    expect(confirm).toBeDisabled();
    fireEvent.click(confirm);
    expect(api.releaseHold).not.toHaveBeenCalled();

    // Wrong phrase keeps it blocked.
    fireEvent.change(within(dialog).getByLabelText(/to continue/), { target: { value: "release" } });
    expect(confirm).toBeDisabled();

    fireEvent.change(within(dialog).getByLabelText(/to continue/), { target: { value: RELEASE_CONFIRMATION_TEXT } });
    expect(confirm).toBeEnabled();
    fireEvent.click(confirm);

    await waitFor(() => expect(api.releaseHold).toHaveBeenCalledWith("req-1", "hold-1"));
    await waitFor(() => expect(screen.queryByTestId("legal-hold-badge")).not.toBeInTheDocument());
  });

  it("cancelling the confirmation leaves the hold in place", async () => {
    const api = makeApi();
    render(<Harness initial={record([hold()])} api={api} />);
    fireEvent.click(screen.getByRole("button", { name: /Release hold: Fraud review/ }));
    fireEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Cancel" }));
    expect(api.releaseHold).not.toHaveBeenCalled();
    expect(screen.getByTestId("legal-hold-badge")).toBeInTheDocument();
  });
});

describe("legalHold helpers", () => {
  it("validatePlaceHold requires a known reason", () => {
    expect(validatePlaceHold("")).not.toBeNull();
    expect(validatePlaceHold(undefined)).not.toBeNull();
    expect(validatePlaceHold("because")).not.toBeNull();
    expect(validatePlaceHold("fraud_review")).toBeNull();
  });

  it("isHoldActive treats lifted and expired holds as inactive", () => {
    const now = new Date("2026-06-01T00:00:00.000Z");
    expect(isHoldActive(hold(), now)).toBe(true);
    expect(isHoldActive(hold({ liftedAt: "2026-05-01T00:00:00.000Z" }), now)).toBe(false);
    expect(isHoldActive(hold({ expiresAt: "2026-05-01T00:00:00.000Z" }), now)).toBe(false);
    expect(isHoldActive(hold({ expiresAt: "2026-07-01T00:00:00.000Z" }), now)).toBe(true);
  });
});
