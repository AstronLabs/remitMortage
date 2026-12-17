// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { NextRequest, NextResponse } from "next/server";
import {
  ALL_PERMISSION_IDS,
  FIXED_ROLE_PRESETS,
  type CustomAdminRole,
} from "@/lib/adminRoles";

const customRolesStore = new Map<string, CustomAdminRole>();

export async function GET() {
  return NextResponse.json({
    success: true,
    presets: FIXED_ROLE_PRESETS,
    roles: Array.from(customRolesStore.values()),
  });
}

export async function POST(request: NextRequest) {
  try {
    const body = (await request.json()) as {
      name?: unknown;
      description?: unknown;
      basePresetId?: unknown;
      permissions?: unknown;
    };

    const name = typeof body.name === "string" ? body.name.trim() : "";
    if (!name) {
      return NextResponse.json(
        { error: "invalid_role_name", message: "Role name is required." },
        { status: 400 }
      );
    }

    if (!Array.isArray(body.permissions)) {
      return NextResponse.json(
        { error: "invalid_permissions", message: "permissions must be an array of permission IDs." },
        { status: 400 }
      );
    }

    const uniquePermissions: string[] = [];
    const seen = new Set<string>();
    for (const item of body.permissions) {
      if (typeof item !== "string" || !ALL_PERMISSION_IDS.has(item)) {
        return NextResponse.json(
          { error: "unknown_permission", message: `Unknown permission: ${String(item)}` },
          { status: 400 }
        );
      }
      if (!seen.has(item)) {
        seen.add(item);
        uniquePermissions.push(item);
      }
    }

    const basePresetId =
      typeof body.basePresetId === "string" &&
      FIXED_ROLE_PRESETS.some((p) => p.id === body.basePresetId)
        ? body.basePresetId
        : null;

    const id = `role-${Date.now().toString(36)}-${customRolesStore.size + 1}`;
    const role: CustomAdminRole = {
      id,
      name,
      description: typeof body.description === "string" ? body.description.trim() : "",
      basePresetId,
      permissions: uniquePermissions,
      createdAt: new Date().toISOString(),
    };

    customRolesStore.set(id, role);

    return NextResponse.json({ success: true, role }, { status: 201 });
  } catch {
    return NextResponse.json({ error: "Invalid request payload" }, { status: 400 });
  }
}
