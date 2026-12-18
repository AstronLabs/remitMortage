import React from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MicroDepositConfirmation } from "../MicroDepositConfirmation";

describe("MicroDepositConfirmation", () => {
  it("enables account immediately on correct confirmation", async () => {
    const onConfirm = jest
      .fn()
      .mockResolvedValue({ verified: true, remainingAttempts: 2 });

    render(
      <MicroDepositConfirmation
        accountLabel="Checking •••• 4242"
        initialRemainingAttempts={3}
        onConfirm={onConfirm}
      />,
    );

    fireEvent.change(screen.getByLabelText(/First micro-deposit/i), {
      target: { value: "0.12" },
    });
    fireEvent.change(screen.getByLabelText(/Second micro-deposit/i), {
      target: { value: "0.34" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Confirm Amounts/i }));

    await waitFor(() => {
      expect(onConfirm).toHaveBeenCalledWith(0.12, 0.34);
      expect(screen.getByTestId("account-status")).toHaveTextContent(
        /Enabled for payments/i,
      );
    });
  });

  it("decrements remaining attempts on failure and shows resend when exhausted", async () => {
    const onConfirm = jest
      .fn()
      .mockResolvedValue({ verified: false, remainingAttempts: 0 });
    const onResend = jest.fn().mockResolvedValue({ remainingAttempts: 3 });

    render(
      <MicroDepositConfirmation
        accountLabel="Checking •••• 4242"
        initialRemainingAttempts={1}
        onConfirm={onConfirm}
        onResend={onResend}
      />,
    );

    fireEvent.change(screen.getByLabelText(/First micro-deposit/i), {
      target: { value: "0.11" },
    });
    fireEvent.change(screen.getByLabelText(/Second micro-deposit/i), {
      target: { value: "0.22" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Confirm Amounts/i }));

    await waitFor(() => {
      expect(screen.getByTestId("remaining-attempts")).toHaveTextContent(
        /Remaining confirmation attempts: 0/i,
      );
    });

    fireEvent.click(screen.getByRole("button", { name: /Resend Micro-Deposits/i }));

    await waitFor(() => {
      expect(onResend).toHaveBeenCalled();
      expect(screen.getByTestId("remaining-attempts")).toHaveTextContent(
        /Remaining confirmation attempts: 3/i,
      );
    });
  });
});
