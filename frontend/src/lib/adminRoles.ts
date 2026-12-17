// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

export type PermissionCategory =
  | "Loans & Underwriting"
  | "Users & Compliance"
  | "Treasury & Pool"
  | "Governance & System";

export interface AdminPermission {
  id: string;
  label: string;
  description: string;
  category: PermissionCategory;
}

export interface FixedRolePreset {
  id: string;
  name: string;
  description: string;
  permissions: string[];
}

export interface CustomAdminRole {
  id: string;
  name: string;
  description: string;
  basePresetId: string | null;
  permissions: string[];
  createdAt: string;
}

export const PERMISSION_CATEGORIES: PermissionCategory[] = [
  "Loans & Underwriting",
  "Users & Compliance",
  "Treasury & Pool",
  "Governance & System",
];

export const ADMIN_PERMISSIONS: AdminPermission[] = [
  {
    id: "loans.view",
    label: "View loan applications",
    description: "Inspect submitted mortgage applications and underwriting history.",
    category: "Loans & Underwriting",
  },
  {
    id: "loans.approve",
    label: "Approve or reject loans",
    description: "Make final approval and rejection decisions on loan applications.",
    category: "Loans & Underwriting",
  },
  {
    id: "loans.reassign",
    label: "Reassign loan queue items",
    description: "Assign or reassign loan reviews across underwriters.",
    category: "Loans & Underwriting",
  },
  {
    id: "milestones.approve",
    label: "Approve construction milestones",
    description: "Verify contractor evidence and authorize tranche disbursements.",
    category: "Loans & Underwriting",
  },
  {
    id: "users.view",
    label: "View borrower and investor profiles",
    description: "Read account details, wallets, and verification status.",
    category: "Users & Compliance",
  },
  {
    id: "users.kyc_review",
    label: "Review KYC & remittance proofs",
    description: "Approve or flag identity documents and remittance histories.",
    category: "Users & Compliance",
  },
  {
    id: "users.impersonate",
    label: "Read-only user impersonation",
    description: "Inspect the interface as a borrower or investor for support.",
    category: "Users & Compliance",
  },
  {
    id: "treasury.view",
    label: "View pool & treasury balances",
    description: "Monitor lending pool liquidity, utilization, and reserves.",
    category: "Treasury & Pool",
  },
  {
    id: "treasury.disburse",
    label: "Trigger loan disbursements",
    description: "Release approved loan principal and milestone tranches.",
    category: "Treasury & Pool",
  },
  {
    id: "treasury.configure_rates",
    label: "Configure pool rate parameters",
    description: "Adjust interest rate curves, fees, and LTV ceilings.",
    category: "Treasury & Pool",
  },
  {
    id: "audit.view",
    label: "View & export audit logs",
    description: "Inspect immutable protocol and admin activity logs.",
    category: "Governance & System",
  },
  {
    id: "roles.manage",
    label: "Manage custom admin roles",
    description: "Create, edit, and assign custom permission roles.",
    category: "Governance & System",
  },
];

export const ALL_PERMISSION_IDS = new Set(ADMIN_PERMISSIONS.map((p) => p.id));

export const FIXED_ROLE_PRESETS: FixedRolePreset[] = [
  {
    id: "super_admin",
    name: "Super Admin",
    description: "Full administrative access across underwriting, compliance, treasury, and roles.",
    permissions: ADMIN_PERMISSIONS.map((p) => p.id),
  },
  {
    id: "loan_underwriter",
    name: "Loan Underwriter",
    description: "Reviews applications, approves loans and construction milestones, and views profiles.",
    permissions: [
      "loans.view",
      "loans.approve",
      "loans.reassign",
      "milestones.approve",
      "users.view",
      "treasury.view",
    ],
  },
  {
    id: "compliance_officer",
    name: "Compliance Officer",
    description: "Reviews KYC proofs, inspects applications and audit trails without moving funds.",
    permissions: ["loans.view", "users.view", "users.kyc_review", "audit.view"],
  },
  {
    id: "support_agent",
    name: "Support Agent",
    description: "Assists borrowers and investors with read-only visibility and impersonation.",
    permissions: ["loans.view", "users.view", "users.impersonate"],
  },
  {
    id: "read_only_auditor",
    name: "Read-Only Auditor",
    description: "Read-only access to loans, treasury metrics, and audit logs.",
    permissions: ["loans.view", "users.view", "treasury.view", "audit.view"],
  },
];

export function getPermissionsByCategory(): Record<PermissionCategory, AdminPermission[]> {
  const grouped: Record<PermissionCategory, AdminPermission[]> = {
    "Loans & Underwriting": [],
    "Users & Compliance": [],
    "Treasury & Pool": [],
    "Governance & System": [],
  };
  for (const perm of ADMIN_PERMISSIONS) {
    grouped[perm.category].push(perm);
  }
  return grouped;
}

export function getPresetPermissions(presetId: string): string[] {
  const preset = FIXED_ROLE_PRESETS.find((p) => p.id === presetId);
  return preset ? [...preset.permissions] : [];
}

export interface RolePermissionSummary {
  allowed: AdminPermission[];
  denied: AdminPermission[];
  totalCount: number;
}

export function summarizeRolePermissions(selectedIds: Iterable<string>): RolePermissionSummary {
  const selected = new Set(selectedIds);
  const allowed: AdminPermission[] = [];
  const denied: AdminPermission[] = [];
  for (const perm of ADMIN_PERMISSIONS) {
    if (selected.has(perm.id)) {
      allowed.push(perm);
    } else {
      denied.push(perm);
    }
  }
  return { allowed, denied, totalCount: ADMIN_PERMISSIONS.length };
}
