import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import PaymentBreakdownBar from "../PaymentBreakdownBar";

const payment = { id: "p1", principal: "812.35", interest: "150.10", fees: "25.00", total: "987.45" };

it("draws each segment with the payment record's exact amount", () => {
  render(<PaymentBreakdownBar payment={payment} />);
  expect(screen.getByTestId("payment-breakdown-principal")).toHaveAttribute("data-amount", "812.35");
  expect(screen.getByTestId("payment-breakdown-interest")).toHaveAttribute("data-amount", "150.10");
  expect(screen.getByTestId("payment-breakdown-fees")).toHaveAttribute("data-amount", "25.00");
  expect(screen.getByRole("img")).toHaveAccessibleName(
    "Payment applied to fees 25.00 USDC, interest 150.10 USDC, principal 812.35 USDC."
  );
});

it("offers the same breakdown as a data table", async () => {
  const user = userEvent.setup();
  render(<PaymentBreakdownBar payment={payment} />);
  await user.click(screen.getByRole("button", { name: /View as table/ }));
  const table = screen.getByRole("table");
  expect(within(table).getByRole("rowheader", { name: "Principal" }).closest("tr")).toHaveTextContent("812.35");
  expect(within(table).getByRole("rowheader", { name: "Interest" }).closest("tr")).toHaveTextContent("150.10");
  expect(within(table).getByRole("rowheader", { name: "Fees" }).closest("tr")).toHaveTextContent("25.00");
});

it("warns when the parts do not add up to the recorded total", () => {
  render(<PaymentBreakdownBar payment={{ ...payment, total: "990.00" }} />);
  expect(screen.getByRole("alert")).toHaveTextContent("do not add up");
});
