// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { NextRequest, NextResponse } from "next/server";

const backendUrl = process.env.BACKEND_API_URL || "http://localhost:4000";

function forwardedHeaders(request: NextRequest) {
  const headers = new Headers();
  const cookie = request.headers.get("cookie");
  const csrf = request.headers.get("x-csrf-token");
  const auth = request.headers.get("authorization");
  if (cookie) headers.set("cookie", cookie);
  if (csrf) headers.set("x-csrf-token", csrf);
  if (auth) headers.set("authorization", auth);
  return headers;
}

/** List applicant pairs flagged as suggested duplicates, pending review (#1209). */
export async function GET(request: NextRequest) {
  try {
    const response = await fetch(`${backendUrl}/api/admin/applicant-merges`, {
      headers: forwardedHeaders(request),
    });
    const data = await response.json();
    return NextResponse.json(data, { status: response.status });
  } catch {
    return NextResponse.json(
      { error: "applicant_merges_unavailable", message: "Applicant merge service is unavailable." },
      { status: 503 }
    );
  }
}
