// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { NextRequest, NextResponse } from "next/server";

const backendUrl = process.env.BACKEND_API_URL || "http://localhost:4000";

function forwardedHeaders(request: NextRequest) {
  const headers = new Headers();
  headers.set("content-type", "application/json");
  const cookie = request.headers.get("cookie");
  const csrf = request.headers.get("x-csrf-token");
  const auth = request.headers.get("authorization");
  if (cookie) headers.set("cookie", cookie);
  if (csrf) headers.set("x-csrf-token", csrf);
  if (auth) headers.set("authorization", auth);
  return headers;
}

/**
 * Resolve a flagged applicant pair: confirm the merge, dismiss it as not a
 * duplicate, or request more information before deciding (#1209). The body
 * is `{ action: "confirm" | "dismiss" | "request_info" }`.
 */
export async function POST(
  request: NextRequest,
  { params }: { params: Promise<{ id: string }> }
) {
  const { id } = await params;
  try {
    const body = await request.json();
    const response = await fetch(
      `${backendUrl}/api/admin/applicant-merges/${encodeURIComponent(id)}/resolve`,
      {
        method: "POST",
        headers: forwardedHeaders(request),
        body: JSON.stringify(body),
      }
    );
    const data = await response.json();
    return NextResponse.json(data, { status: response.status });
  } catch {
    return NextResponse.json(
      { error: "applicant_merge_resolve_failed", message: "Applicant merge service is unavailable." },
      { status: 503 }
    );
  }
}
