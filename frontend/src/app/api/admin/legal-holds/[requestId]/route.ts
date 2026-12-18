// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { NextRequest, NextResponse } from "next/server";
import { validatePlaceHold } from "@/lib/legalHold";
import { proxyToBackend } from "../proxy";

type Params = { params: Promise<{ requestId: string }> };

/** Current state of a record, including its holds. */
export async function GET(request: NextRequest, { params }: Params) {
  const { requestId } = await params;
  return proxyToBackend(request, `/${encodeURIComponent(requestId)}`, { method: "GET" });
}

/** Places a hold. A valid reason is required — checked here and again by the backend. */
export async function POST(request: NextRequest, { params }: Params) {
  const { requestId } = await params;
  const body = (await request.json().catch(() => null)) as { reason?: unknown } | null;
  const invalid = validatePlaceHold(body?.reason);
  if (invalid) {
    return NextResponse.json({ error: "reason_required", message: invalid }, { status: 400 });
  }
  return proxyToBackend(request, `/${encodeURIComponent(requestId)}/holds`, {
    method: "POST",
    body: { reason: body!.reason },
  });
}
