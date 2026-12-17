import React from "react";
import { render, screen, act } from "@testing-library/react";
import NotificationDigestPreview from "@/components/NotificationDigestPreview";
import {
  buildDigestPreview,
  emitDigestNotificationQueued,
  type DigestNotificationItem,
  type DigestScheduleConfig,
} from "@/lib/digestPreview";

describe("NotificationDigestPreview (#1207)", () => {
  const schedule: DigestScheduleConfig = {
    sendTimeUtc: "18:30",
    categoryFrequencies: {
      deposits: "DAILY_DIGEST",
      milestones: "DAILY_DIGEST",
      governance: "WEEKLY_DIGEST",
    },
  };

  const fixedNow = new Date("2026-12-17T10:00:00.000Z");

  const initialItems: DigestNotificationItem[] = [
    {
      id: "n1",
      category: "deposits",
      title: "Escrow deposit confirmed",
      message: "Your 500 USDC escrow deposit was confirmed.",
      queuedAt: "2026-12-17T08:15:00.000Z",
    },
    {
      id: "n2",
      category: "milestones",
      title: "Foundation inspection uploaded",
      message: "Contractor uploaded evidence for tranche #1.",
      queuedAt: "2026-12-17T09:30:00.000Z",
    },
  ];

  it("lists currently queued items matching the exact digest payload and shows the configured send time", () => {
    const expectedDigest = buildDigestPreview(initialItems, schedule, fixedNow);

    render(
      <NotificationDigestPreview
        initialItems={initialItems}
        initialSchedule={schedule}
        now={fixedNow}
      />
    );

    // Scheduled send time matches configured digest time (18:30 UTC)
    expect(screen.getByTestId("digest-scheduled-send-time")).toHaveTextContent(
      "2026-12-17 at 18:30 UTC"
    );
    expect(screen.getByTestId("digest-item-count")).toHaveTextContent("2 notifications queued");

    for (const item of expectedDigest.items) {
      expect(screen.getByTestId(`digest-item-${item.id}`)).toHaveTextContent(item.title);
      expect(screen.getByTestId(`digest-item-${item.id}`)).toHaveTextContent(item.message);
    }
  });

  it("updates live when a new digest-eligible notification is queued and excludes immediate security alerts", () => {
    render(
      <NotificationDigestPreview
        initialItems={initialItems}
        initialSchedule={schedule}
        now={fixedNow}
      />
    );

    expect(screen.getByTestId("digest-item-count")).toHaveTextContent("2 notifications queued");

    // Queue a new digest-eligible governance notification live
    act(() => {
      emitDigestNotificationQueued({
        id: "n3",
        category: "governance",
        title: "Proposal #42 opened",
        message: "Vote on the Q1 pool rate adjustment.",
        queuedAt: "2026-12-17T11:00:00.000Z",
      });
    });

    expect(screen.getByTestId("digest-item-count")).toHaveTextContent("3 notifications queued");
    expect(screen.getByTestId("digest-item-n3")).toHaveTextContent("Proposal #42 opened");

    // Security alerts are always immediate and must never appear in the digest preview
    act(() => {
      emitDigestNotificationQueued({
        id: "sec1",
        category: "security",
        title: "New device sign-in",
        message: "Immediate security alert.",
        queuedAt: "2026-12-17T11:05:00.000Z",
      });
    });

    expect(screen.getByTestId("digest-item-count")).toHaveTextContent("3 notifications queued");
    expect(screen.queryByTestId("digest-item-sec1")).not.toBeInTheDocument();
  });
});
