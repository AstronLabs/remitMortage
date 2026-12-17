// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { NextRequest, NextResponse } from "next/server";
import { forwardedHeaders } from "../../../export-jobs/forwardedHeaders";

const backendUrl = process.env.BACKEND_API_URL || "http://localhost:4000";

function unavailable() {
  return NextResponse.json(
    { error: "deployment_service_unavailable", message: "Deployment service is unavailable." },
    { status: 503 }
  );
}

/** Blue-green configuration parity report the swap confirmation screen reviews. */
export async function GET(request: NextRequest, { params }: { params: Promise<{ action: string }> }) {
  const { action } = await params;
  if (action !== "config-diff") return NextResponse.json({ error: "not_found" }, { status: 404 });
  try {
    const response = await fetch(`${backendUrl}/api/admin/deployments/blue-green/config-diff`, {
      headers: forwardedHeaders(request),
      cache: "no-store",
    });
    return NextResponse.json(await response.json(), { status: response.status });
  } catch {
    return unavailable();
  }
}

/** Triggers the swap; the backend re-runs its own parity check before acting. */
export async function POST(request: NextRequest, { params }: { params: Promise<{ action: string }> }) {
  const { action } = await params;
  if (action !== "swap") return NextResponse.json({ error: "not_found" }, { status: 404 });
  try {
    const headers = forwardedHeaders(request);
    headers.set("content-type", "application/json");
    const response = await fetch(`${backendUrl}/api/admin/deployments/blue-green/swap`, {
      method: "POST",
      headers,
      body: await request.text(),
    });
    return NextResponse.json(await response.json(), { status: response.status });
  } catch {
    return unavailable();
  }
}
