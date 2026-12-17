// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Admin UI for scheduling a maintenance banner (#1212): create, list with
 * status, and cancel a still-upcoming one before it goes live.
 */

import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import MaintenanceBannerScheduler, {
  type ScheduledBanner,
} from "../MaintenanceBannerScheduler";

const NOW = new Date("2026-06-15T12:00:00.000Z");

describe("MaintenanceBannerScheduler", () => {
  it("creates a banner matching exactly what was entered in the form", async () => {
    const user = userEvent.setup();
    const onCreate = jest.fn().mockResolvedValue(undefined);
    render(
      <MaintenanceBannerScheduler
        banners={[]}
        onCreate={onCreate}
        onEdit={jest.fn()}
        onCancel={jest.fn()}
        now={NOW}
      />
    );

    await user.type(screen.getByLabelText("Message"), "Scheduled downtime for an upgrade.");
    const [startInput, endInput] = screen.getAllByLabelText(/time$/i);
    fireEvent.change(startInput, { target: { value: "2026-07-01T02:00" } });
    fireEvent.change(endInput, { target: { value: "2026-07-01T04:00" } });
    await user.click(screen.getByRole("button", { name: "Schedule banner" }));

    expect(onCreate).toHaveBeenCalledWith({
      message: "Scheduled downtime for an upgrade.",
      startAt: "2026-07-01T02:00",
      endAt: "2026-07-01T04:00",
    });
  });

  it("rejects an end time that is not after the start time, without calling onCreate", async () => {
    const user = userEvent.setup();
    const onCreate = jest.fn();
    render(
      <MaintenanceBannerScheduler
        banners={[]}
        onCreate={onCreate}
        onEdit={jest.fn()}
        onCancel={jest.fn()}
        now={NOW}
      />
    );

    await user.type(screen.getByLabelText("Message"), "Bad window");
    const [startInput, endInput] = screen.getAllByLabelText(/time$/i);
    fireEvent.change(startInput, { target: { value: "2026-07-01T04:00" } });
    fireEvent.change(endInput, { target: { value: "2026-07-01T02:00" } });
    await user.click(screen.getByRole("button", { name: "Schedule banner" }));

    expect(screen.getByRole("alert")).toHaveTextContent("end time must be after the start time");
    expect(onCreate).not.toHaveBeenCalled();
  });

  it("lists upcoming and past banners with their status", () => {
    const banners: ScheduledBanner[] = [
      {
        id: "future",
        message: "Future maintenance",
        startAt: "2026-07-01T00:00:00.000Z",
        endAt: "2026-07-01T02:00:00.000Z",
      },
      {
        id: "past",
        message: "Past maintenance",
        startAt: "2026-05-01T00:00:00.000Z",
        endAt: "2026-05-01T02:00:00.000Z",
      },
    ];
    render(
      <MaintenanceBannerScheduler
        banners={banners}
        onCreate={jest.fn()}
        onEdit={jest.fn()}
        onCancel={jest.fn()}
        now={NOW}
      />
    );

    const rows = screen.getAllByTestId("scheduled-banner");
    expect(rows).toHaveLength(2);
    const future = rows.find((row) => row.textContent?.includes("Future maintenance"));
    const past = rows.find((row) => row.textContent?.includes("Past maintenance"));
    expect(future).toHaveAttribute("data-status", "upcoming");
    expect(past).toHaveAttribute("data-status", "past");
  });

  it("cancels an upcoming banner so it never appears to users, and hides cancel for past banners", async () => {
    const user = userEvent.setup();
    const onCancel = jest.fn().mockResolvedValue(undefined);
    const banners: ScheduledBanner[] = [
      {
        id: "future-1",
        message: "Future maintenance",
        startAt: "2026-07-01T00:00:00.000Z",
        endAt: "2026-07-01T02:00:00.000Z",
      },
      {
        id: "past-1",
        message: "Past maintenance",
        startAt: "2026-05-01T00:00:00.000Z",
        endAt: "2026-05-01T02:00:00.000Z",
      },
    ];
    render(
      <MaintenanceBannerScheduler
        banners={banners}
        onCreate={jest.fn()}
        onEdit={jest.fn()}
        onCancel={onCancel}
        now={NOW}
      />
    );

    expect(screen.getAllByRole("button", { name: "Cancel" })).toHaveLength(1);
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onCancel).toHaveBeenCalledWith("future-1");
  });
});
