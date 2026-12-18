// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { NextRequest, NextResponse } from "next/server";
import {
  buildDigestPreview,
  DEFAULT_DIGEST_SCHEDULE,
  isDigestEligible,
  isValidDigestTime,
  type DigestCategory,
  type DigestNotificationItem,
  type DigestScheduleConfig,
} from "@/lib/digestPreview";

interface UserDigestState {
  schedule: DigestScheduleConfig;
  queue: DigestNotificationItem[];
}

const digestStore = new Map<string, UserDigestState>();

function getOrCreateState(userId: string): UserDigestState {
  let state = digestStore.get(userId);
  if (!state) {
    state = {
      schedule: {
        sendTimeUtc: DEFAULT_DIGEST_SCHEDULE.sendTimeUtc,
        categoryFrequencies: { ...DEFAULT_DIGEST_SCHEDULE.categoryFrequencies },
      },
      queue: [],
    };
    digestStore.set(userId, state);
  }
  return state;
}

export async function GET(request: NextRequest) {
  const { searchParams } = new URL(request.url);
  const userId = searchParams.get("userId") || searchParams.get("address");
  if (!userId) {
    return NextResponse.json(
      { error: "userId or address query parameter is required." },
      { status: 400 }
    );
  }

  const state = getOrCreateState(userId);
  const preview = buildDigestPreview(state.queue, state.schedule);

  return NextResponse.json({
    success: true,
    schedule: state.schedule,
    preview,
  });
}

export async function POST(request: NextRequest) {
  try {
    const body = (await request.json()) as {
      userId?: string;
      address?: string;
      sendTimeUtc?: string;
      categoryFrequencies?: Partial<DigestScheduleConfig["categoryFrequencies"]>;
      notification?: {
        id?: string;
        category: DigestCategory;
        title: string;
        message: string;
        queuedAt?: string;
      };
    };

    const userId = body.userId || body.address;
    if (!userId) {
      return NextResponse.json({ error: "userId or address is required." }, { status: 400 });
    }

    const state = getOrCreateState(userId);

    if (body.sendTimeUtc !== undefined) {
      if (!isValidDigestTime(body.sendTimeUtc)) {
        return NextResponse.json(
          { error: "invalid_digest_time", message: "sendTimeUtc must use 24-hour HH:MM format." },
          { status: 400 }
        );
      }
      state.schedule.sendTimeUtc = body.sendTimeUtc;
    }

    if (body.categoryFrequencies) {
      state.schedule.categoryFrequencies = {
        ...state.schedule.categoryFrequencies,
        ...body.categoryFrequencies,
      };
    }

    let queued = false;
    if (body.notification) {
      const item: DigestNotificationItem = {
        id: body.notification.id ?? `digest-${Date.now().toString(36)}-${state.queue.length + 1}`,
        category: body.notification.category,
        title: body.notification.title,
        message: body.notification.message,
        queuedAt: body.notification.queuedAt ?? new Date().toISOString(),
      };
      if (isDigestEligible(item.category, state.schedule.categoryFrequencies)) {
        state.queue.push(item);
        queued = true;
      }
    }

    const preview = buildDigestPreview(state.queue, state.schedule);
    return NextResponse.json({
      success: true,
      queued,
      schedule: state.schedule,
      preview,
    });
  } catch {
    return NextResponse.json({ error: "Invalid request payload" }, { status: 400 });
  }
}
