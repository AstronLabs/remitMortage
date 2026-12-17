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

/** List every scheduled maintenance banner (#1212). */
export async function GET(request: NextRequest) {
  try {
    const response = await fetch(`${backendUrl}/api/admin/maintenance-banners`, {
      headers: forwardedHeaders(request, false),
    });
    const data = await response.json();
    return NextResponse.json(data, { status: response.status });
  } catch {
    return NextResponse.json(
      { error: "maintenance_banners_unavailable", message: "Banner service is unavailable." },
      { status: 503 }
    );
  }
}

/** Schedule a new maintenance banner. */
export async function POST(request: NextRequest) {
  try {
    const body = await request.json();
    const response = await fetch(`${backendUrl}/api/admin/maintenance-banners`, {
      method: "POST",
      headers: forwardedHeaders(request, true),
      body: JSON.stringify(body),
    });
    const data = await response.json();
    return NextResponse.json(data, { status: response.status });
  } catch {
    return NextResponse.json(
      { error: "maintenance_banner_create_failed", message: "Banner service is unavailable." },
      { status: 503 }
    );
  }
}
