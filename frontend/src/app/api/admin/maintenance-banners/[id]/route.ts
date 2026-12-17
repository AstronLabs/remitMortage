// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { NextRequest, NextResponse } from "next/server";

const backendUrl = process.env.BACKEND_API_URL || "http://localhost:4000";

function forwardedHeaders(request: NextRequest, json = true) {
  const headers = new Headers();
  if (json) headers.set("content-type", "application/json");
  const cookie = request.headers.get("cookie");
  const csrf = request.headers.get("x-csrf-token");
  const auth = request.headers.get("authorization");
  if (cookie) headers.set("cookie", cookie);
  if (csrf) headers.set("x-csrf-token", csrf);
  if (auth) headers.set("authorization", auth);
  return headers;
}

/** Edit a still-upcoming maintenance banner (#1212). */
export async function PATCH(
  request: NextRequest,
  { params }: { params: Promise<{ id: string }> }
) {
  const { id } = await params;
  try {
    const body = await request.json();
    const response = await fetch(
      `${backendUrl}/api/admin/maintenance-banners/${encodeURIComponent(id)}`,
      {
        method: "PATCH",
        headers: forwardedHeaders(request, true),
        body: JSON.stringify(body),
      }
    );
    const data = await response.json();
    return NextResponse.json(data, { status: response.status });
  } catch {
    return NextResponse.json(
      { error: "maintenance_banner_edit_failed", message: "Banner service is unavailable." },
      { status: 503 }
    );
  }
}

/**
 * Cancel a still-upcoming maintenance banner. Cancelling removes it from the
 * schedule entirely, so it can never go live to users.
 */
export async function DELETE(
  request: NextRequest,
  { params }: { params: Promise<{ id: string }> }
) {
  const { id } = await params;
  try {
    const response = await fetch(
      `${backendUrl}/api/admin/maintenance-banners/${encodeURIComponent(id)}`,
      {
        method: "DELETE",
        headers: forwardedHeaders(request, false),
      }
    );
    if (response.status === 204) {
      return new NextResponse(null, { status: 204 });
    }
    const data = await response.json();
    return NextResponse.json(data, { status: response.status });
  } catch {
    return NextResponse.json(
      { error: "maintenance_banner_cancel_failed", message: "Banner service is unavailable." },
      { status: 503 }
    );
  }
}
