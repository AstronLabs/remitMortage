import React from "react";
import { render, screen } from "@testing-library/react";
import {
  isBuyDownReminderDue,
  RateBuyDownDisclosure,
  RateBuyDownInfo,
} from "../RateBuyDownDisclosure";

describe("RateBuyDownDisclosure (#1288)", () => {
  const activeBuyDown: RateBuyDownInfo = {
    active: true,
    funderName: "Builder Partners LLC",
    temporaryRatePct: 4.5,
    postBuyDownRatePct: 6.25,
    endsAt: "2027-06-01",
    daysRemaining: 14,
  };

  it("renders funder, temporary rate, post-buydown rate, and reminder when active", () => {
    render(<RateBuyDownDisclosure buyDown={activeBuyDown} />);

    expect(screen.getByText(/Builder Partners LLC/)).toBeInTheDocument();
    expect(screen.getByText(/4\.50%/)).toBeInTheDocument();
    expect(screen.getByText(/6\.25%/)).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent(/ends soon/i);
  });

  it("hides disclosure once buy-down is inactive or ended", () => {
    const { container } = render(
      <RateBuyDownDisclosure buyDown={{ ...activeBuyDown, active: false, daysRemaining: 0 }} />,
    );
    expect(container.firstChild).toBeNull();
    expect(isBuyDownReminderDue({ ...activeBuyDown, daysRemaining: 45 })).toBe(false);
    expect(isBuyDownReminderDue(activeBuyDown)).toBe(true);
  });
});
