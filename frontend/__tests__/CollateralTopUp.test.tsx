import React from "react";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import CollateralTopUp from "@/components/CollateralTopUp";
import type { CollateralChain, LoanCollateralView } from "@/lib/collateralChain";
import {
  STROOPS_PER_UNIT,
  applyTopUp,
  formatRatio,
  isLoanId,
  parseAmount,
  previewTopUp,
  ratioBps,
  type CollateralState,
} from "@/lib/collateralTopUp";

const U = (n: number) => BigInt(n) * STROOPS_PER_UNIT;
const LOAN_ID = "ab".repeat(32);
const ACCOUNT = "GBORROWER";

const state = (over: Partial<CollateralState> = {}): CollateralState => ({
  principal: U(70_000),
  repaid: 0n,
  initialCollateral: U(10_000),
  releasedCollateral: 0n,
  haircutBps: 0,
  ...over,
});

describe("ratioBps matches the contract's own results", () => {
  // Vectors taken from the lending-pool contract's top-up tests.
  it("10k against 70k is 1428 bps; topping up 20k gives 4285 bps", () => {
    expect(ratioBps(state())).toBe(1_428);
    expect(ratioBps(applyTopUp(state(), U(20_000)))).toBe(4_285);
  });

  it("30k + 7k top-up against 70k is 5285 bps", () => {
    expect(ratioBps(applyTopUp(state({ initialCollateral: U(30_000) }), U(7_000)))).toBe(5_285);
  });

  it("applies the asset-class haircut to the face value", () => {
    expect(ratioBps(state({ initialCollateral: U(30_000), haircutBps: 5_000 }))).toBe(2_142);
  });

  it("accounts for repayment-driven release on a partly repaid loan", () => {
    // 20k repaid of 70k: ~8.57k of the 30k is earned for release, leaving ~21.43k against 50k.
    expect(ratioBps(state({ initialCollateral: U(30_000), repaid: U(20_000) }))).toBe(4_285);
  });

  it("returns 0 for no principal or no collateral, and 100% once fully repaid", () => {
    expect(ratioBps(state({ principal: 0n }))).toBe(0);
    expect(ratioBps(state({ initialCollateral: 0n }))).toBe(0);
    expect(ratioBps(state({ repaid: U(70_000), initialCollateral: U(30_000) }))).toBe(10_000);
  });

  it("previewTopUp reports before, after and the change, and the amount never lowers the ratio", () => {
    const p = previewTopUp(state(), U(20_000));
    expect(p).toEqual({ currentRatioBps: 1_428, resultingRatioBps: 4_285, changeBps: 4_285 - 1_428 });
    for (const amount of [1n, U(1), U(500), U(100_000)]) {
      for (const repaid of [0n, U(10_000), U(69_999)]) {
        const s = state({ repaid, initialCollateral: U(30_000) });
        expect(previewTopUp(s, amount).resultingRatioBps).toBeGreaterThanOrEqual(ratioBps(s));
      }
    }
  });
});

describe("input parsing", () => {
  it("accepts positive decimals up to 7 places", () => {
    expect(parseAmount("20000")).toEqual({ ok: true, stroops: U(20_000) });
    expect(parseAmount("0.0000001")).toEqual({ ok: true, stroops: 1n });
    expect(parseAmount(" 1.5 ")).toEqual({ ok: true, stroops: 15_000_000n });
  });
  it("rejects empty, zero, negative, over-precise and non-numeric input", () => {
    for (const bad of ["", "0", "0.0", "-1", "1.00000001", "abc", "1e3"]) {
      expect(parseAmount(bad).ok).toBe(false);
    }
  });
  it("validates loan ids", () => {
    expect(isLoanId(LOAN_ID)).toBe(true);
    expect(isLoanId("xyz")).toBe(false);
    expect(formatRatio(4285)).toBe("42.85%");
  });
});

function makeChain(initial: LoanCollateralView, after?: LoanCollateralView) {
  let current = initial;
  const chain = {
    readLoan: jest.fn(async (_loanId: string, _account: string) => current),
    submitTopUp: jest.fn(async (_loanId: string, _account: string, _amount: bigint) => "txhash123"),
    waitForConfirmation: jest.fn(async (_hash: string) => {
      if (after) current = after;
    }),
  } satisfies CollateralChain;
  return chain;
}

const view = (s: CollateralState, over: Partial<LoanCollateralView> = {}): LoanCollateralView => ({
  state: s,
  onChainRatioBps: ratioBps(s),
  topUpAllowed: true,
  status: "Approved",
  ...over,
});

async function loadLoan() {
  fireEvent.change(screen.getByPlaceholderText(/Loan ID/), { target: { value: LOAN_ID } });
  fireEvent.click(screen.getByRole("button", { name: "Load loan" }));
  await screen.findByTestId("current-ratio");
}

describe("CollateralTopUp (#1291)", () => {
  it("shows the current ratio and a before/after preview that matches the contract maths", async () => {
    const chain = makeChain(view(state()));
    render(<CollateralTopUp account={ACCOUNT} chain={chain} />);
    await loadLoan();

    expect(chain.readLoan).toHaveBeenCalledWith(LOAN_ID, ACCOUNT);
    expect(screen.getByTestId("current-ratio")).toHaveTextContent("14.28%");
    expect(screen.queryByTestId("ratio-preview")).not.toBeInTheDocument();

    fireEvent.change(screen.getByLabelText(/Collateral to add/), { target: { value: "20000" } });
    expect(screen.getByTestId("preview-before")).toHaveTextContent("14.28%");
    expect(screen.getByTestId("preview-after")).toHaveTextContent("42.85%");

    // Preview follows the amount.
    fireEvent.change(screen.getByLabelText(/Collateral to add/), { target: { value: "7000" } });
    expect(screen.getByTestId("preview-after")).toHaveTextContent("24.28%");

    // Nothing is sent just by previewing.
    expect(chain.submitTopUp).not.toHaveBeenCalled();
  });

  it("does not allow confirming an invalid amount", async () => {
    const chain = makeChain(view(state()));
    render(<CollateralTopUp account={ACCOUNT} chain={chain} />);
    await loadLoan();
    const confirm = screen.getByRole("button", { name: "Confirm top-up" });
    expect(confirm).toBeDisabled();
    fireEvent.change(screen.getByLabelText(/Collateral to add/), { target: { value: "-5" } });
    expect(screen.getByRole("alert")).toBeInTheDocument();
    expect(confirm).toBeDisabled();
    expect(chain.submitTopUp).not.toHaveBeenCalled();
  });

  it("submits the exact previewed amount, then shows the ratio re-read from the chain", async () => {
    const initial = state();
    // The chain's actual post-top-up state, deliberately independent of the preview code path.
    const after = view({ ...initial, initialCollateral: U(30_000) }, { onChainRatioBps: 4_285 });
    const chain = makeChain(view(initial), after);
    render(<CollateralTopUp account={ACCOUNT} chain={chain} />);
    await loadLoan();

    fireEvent.change(screen.getByLabelText(/Collateral to add/), { target: { value: "20000" } });
    const previewed = screen.getByTestId("preview-after").textContent;
    fireEvent.click(screen.getByRole("button", { name: "Confirm top-up" }));

    await waitFor(() => expect(chain.submitTopUp).toHaveBeenCalledWith(LOAN_ID, ACCOUNT, U(20_000)));
    const success = await screen.findByTestId("top-up-success");
    expect(chain.waitForConfirmation).toHaveBeenCalledWith("txhash123");
    // Re-read after confirmation, and displayed value is the chain's.
    expect(chain.readLoan).toHaveBeenCalledTimes(2);
    expect(within(success).getByTestId("updated-ratio")).toHaveTextContent("42.85%");
    expect(within(success).getByTestId("updated-ratio").textContent).toBe(previewed);
    expect(success).toHaveTextContent("was 14.28%");
    expect(screen.getByTestId("current-ratio")).toHaveTextContent("42.85%");
  });

  it("shows the chain's ratio even if it differs from the prediction", async () => {
    const initial = state();
    const after = view({ ...initial, initialCollateral: U(30_000) }, { onChainRatioBps: 4_000 });
    render(<CollateralTopUp account={ACCOUNT} chain={makeChain(view(initial), after)} />);
    await loadLoan();
    fireEvent.change(screen.getByLabelText(/Collateral to add/), { target: { value: "20000" } });
    fireEvent.click(screen.getByRole("button", { name: "Confirm top-up" }));
    expect(await screen.findByTestId("updated-ratio")).toHaveTextContent("40.00%");
  });

  it("reports a failed submission and does not claim success", async () => {
    const chain = makeChain(view(state()));
    chain.submitTopUp.mockRejectedValue(new Error("Transaction was rejected in your wallet."));
    render(<CollateralTopUp account={ACCOUNT} chain={chain} />);
    await loadLoan();
    fireEvent.change(screen.getByLabelText(/Collateral to add/), { target: { value: "100" } });
    fireEvent.click(screen.getByRole("button", { name: "Confirm top-up" }));
    expect(await screen.findByText("Transaction was rejected in your wallet.")).toBeInTheDocument();
    expect(screen.queryByTestId("top-up-success")).not.toBeInTheDocument();
    expect(chain.waitForConfirmation).not.toHaveBeenCalled();
  });

  it("blocks top-ups on loans that are not active", async () => {
    const chain = makeChain(view(state(), { topUpAllowed: false, status: "Defaulted" }));
    render(<CollateralTopUp account={ACCOUNT} chain={chain} />);
    await loadLoan();
    expect(screen.getByTestId("top-up-blocked")).toHaveTextContent("Defaulted");
    expect(screen.queryByRole("button", { name: "Confirm top-up" })).not.toBeInTheDocument();
  });

  it("rejects a malformed loan id without calling the chain", () => {
    const chain = makeChain(view(state()));
    render(<CollateralTopUp account={ACCOUNT} chain={chain} />);
    fireEvent.change(screen.getByPlaceholderText(/Loan ID/), { target: { value: "nope" } });
    fireEvent.click(screen.getByRole("button", { name: "Load loan" }));
    expect(screen.getByRole("alert")).toHaveTextContent(/64 hexadecimal/);
    expect(chain.readLoan).not.toHaveBeenCalled();
  });
});
