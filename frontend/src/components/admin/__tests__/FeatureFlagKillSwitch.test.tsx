import React from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { FeatureFlagKillSwitch } from "../FeatureFlagKillSwitch";

describe("FeatureFlagKillSwitch", () => {
  it("requires typing the flag name before triggering kill switch and displays actor", async () => {
    const onKillSwitch = jest.fn().mockResolvedValue(undefined);
    render(
      <FeatureFlagKillSwitch
        flagName="instant_payouts"
        adminActor="admin@remitmortgage.org"
        onKillSwitch={onKillSwitch}
      />,
    );

    const button = screen.getByRole("button", { name: /Disable Everywhere/i });
    expect(button).toBeDisabled();

    const input = screen.getByLabelText(/Confirm flag name/i);
    fireEvent.change(input, { target: { value: "wrong_flag" } });
    expect(button).toBeDisabled();

    fireEvent.change(input, { target: { value: "instant_payouts" } });
    expect(button).toBeEnabled();

    fireEvent.click(button);

    await waitFor(() => {
      expect(onKillSwitch).toHaveBeenCalledWith(
        "instant_payouts",
        "admin@remitmortgage.org",
      );
      expect(screen.getByRole("status")).toHaveTextContent(
        /Disabled everywhere by admin@remitmortgage\.org/i,
      );
    });
  });
});
