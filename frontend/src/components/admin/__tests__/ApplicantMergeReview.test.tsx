// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Side-by-side review of a suggested applicant-duplicate merge (#1209).
 */

import type { ComponentProps } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import ApplicantMergeReview, { type ApplicantRecord } from "../ApplicantMergeReview";

const recordA: ApplicantRecord = {
  id: "applicant_1",
  fields: {
    name: "Jordan Alvarez",
    email: "jordan@example.com",
    phone: "555-0101",
    address: "12 Birch Street",
  },
};

const recordB: ApplicantRecord = {
  id: "applicant_2",
  fields: {
    name: "Jordan Alvarez",
    email: "jordan@example.com",
    phone: "555-0199",
    address: "88 Maple Avenue",
  },
};

const fieldLabels = {
  name: "Full name",
  email: "Email address",
  phone: "Phone number",
  address: "Mailing address",
};

function renderReview(overrides: Partial<ComponentProps<typeof ApplicantMergeReview>> = {}) {
  const onConfirm = jest.fn();
  const onDismiss = jest.fn();
  const onRequestInfo = jest.fn();
  render(
    <ApplicantMergeReview
      recordA={recordA}
      recordB={recordB}
      fieldLabels={fieldLabels}
      survivingId={recordA.id}
      onConfirm={onConfirm}
      onDismiss={onDismiss}
      onRequestInfo={onRequestInfo}
      {...overrides}
    />
  );
  return { onConfirm, onDismiss, onRequestInfo };
}

describe("ApplicantMergeReview", () => {
  it("distinguishes matching fields from differing ones before any decision is made", () => {
    renderReview();

    const rows = screen.getAllByTestId("merge-field-row");
    expect(rows).toHaveLength(4);

    const byLabel = (label: string) =>
      rows.find((row) => row.textContent?.includes(label));

    expect(byLabel("Full name")).toHaveAttribute("data-match", "true");
    expect(byLabel("Email address")).toHaveAttribute("data-match", "true");
    expect(byLabel("Phone number")).toHaveAttribute("data-match", "false");
    expect(byLabel("Mailing address")).toHaveAttribute("data-match", "false");

    expect(byLabel("Phone number")).toHaveTextContent("555-0101");
    expect(byLabel("Phone number")).toHaveTextContent("555-0199");
  });

  it("shows which record will survive the merge before it is confirmed", () => {
    renderReview({ survivingId: recordB.id });

    const badges = screen.getAllByTestId("surviving-badge");
    expect(badges).toHaveLength(1);
    expect(badges[0]).toHaveTextContent("Will survive the merge");
    // The badge sits in applicant_2's column, not applicant_1's.
    expect(badges[0].closest("th")).toHaveTextContent(recordB.id);
  });

  it("confirms the merge on request", async () => {
    const user = userEvent.setup();
    const { onConfirm, onDismiss, onRequestInfo } = renderReview();

    await user.click(screen.getByRole("button", { name: "Confirm merge" }));

    expect(onConfirm).toHaveBeenCalledTimes(1);
    expect(onDismiss).not.toHaveBeenCalled();
    expect(onRequestInfo).not.toHaveBeenCalled();
  });

  it("dismisses a flagged pair as not a duplicate on request", async () => {
    const user = userEvent.setup();
    const { onConfirm, onDismiss } = renderReview();

    await user.click(screen.getByRole("button", { name: "Dismiss — not a duplicate" }));

    expect(onDismiss).toHaveBeenCalledTimes(1);
    expect(onConfirm).not.toHaveBeenCalled();
  });

  it("requests more information before deciding", async () => {
    const user = userEvent.setup();
    const { onRequestInfo } = renderReview();

    await user.click(screen.getByRole("button", { name: "Request more information" }));

    expect(onRequestInfo).toHaveBeenCalledTimes(1);
  });
});
