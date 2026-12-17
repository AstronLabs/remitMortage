import {
  PAYMENT_APPLICATION_ORDER,
  breakdownTableData,
  buildPaymentBreakdown,
  toMinorUnits,
} from "../paymentBreakdown";

const payment = { id: "p1", principal: "812.3456789", interest: "150.10", fees: "25", total: "987.4456789" };

describe("payment breakdown", () => {
  it("uses the record's own principal, interest and fee amounts", () => {
    const { segments } = buildPaymentBreakdown(payment);
    const byComponent = Object.fromEntries(segments.map((s) => [s.component, s.amount]));
    expect(byComponent).toEqual({ principal: "812.3456789", interest: "150.10", fees: "25" });
    expect(segments.map((s) => s.component)).toEqual([...PAYMENT_APPLICATION_ORDER]);
  });

  it("adds the parts exactly, without floating point error", () => {
    const breakdown = buildPaymentBreakdown(payment);
    expect(breakdown.totalMinorUnits).toBe(toMinorUnits("987.4456789"));
    expect(breakdown.matchesRecordedTotal).toBe(true);
    expect(buildPaymentBreakdown({ ...payment, total: "987.44" }).matchesRecordedTotal).toBe(false);
  });

  it("sizes segments by share and handles a zero payment", () => {
    const { segments } = buildPaymentBreakdown({ id: "p2", principal: "50", interest: "30", fees: "20" });
    expect(segments.map((s) => s.percent)).toEqual([20, 30, 50]);
    const zero = buildPaymentBreakdown({ id: "p3", principal: "0", interest: "0", fees: "0" });
    expect(zero.segments.every((s) => s.percent === 0)).toBe(true);
  });

  it("builds a text alternative with the same values", () => {
    expect(breakdownTableData(payment)).toEqual({
      columns: ["Component", "Amount (USDC)"],
      rows: [
        ["Fees", "25"],
        ["Interest", "150.10"],
        ["Principal", "812.3456789"],
        ["Total", "987.4456789"],
      ],
    });
  });

  it("rejects malformed amounts", () => {
    expect(() => toMinorUnits("-1")).toThrow();
    expect(() => toMinorUnits("1.12345678")).toThrow();
  });
});
