"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import React, { useMemo, useState } from "react";
import { CheckCircle2, Shield, XCircle } from "lucide-react";
import {
  FIXED_ROLE_PRESETS,
  PERMISSION_CATEGORIES,
  getPermissionsByCategory,
  getPresetPermissions,
  summarizeRolePermissions,
  type CustomAdminRole,
  type PermissionCategory,
} from "@/lib/adminRoles";

export interface CustomRoleBuilderProps {
  /** Called with the composed role payload when the super-admin saves. */
  onSave?: (payload: {
    name: string;
    description: string;
    basePresetId: string | null;
    permissions: string[];
  }) => Promise<CustomAdminRole | void> | CustomAdminRole | void;
}

export default function CustomRoleBuilder({ onSave }: CustomRoleBuilderProps) {
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [basePresetId, setBasePresetId] = useState<string | null>(null);
  const [selectedPermissions, setSelectedPermissions] = useState<Set<string>>(() => new Set());
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [savedRoleName, setSavedRoleName] = useState<string | null>(null);

  const groupedPermissions = useMemo(() => getPermissionsByCategory(), []);
  const summary = useMemo(
    () => summarizeRolePermissions(selectedPermissions),
    [selectedPermissions]
  );

  const applyPreset = (presetId: string) => {
    setSavedRoleName(null);
    setError(null);
    if (!presetId) {
      setBasePresetId(null);
      setSelectedPermissions(new Set());
      return;
    }
    const preset = FIXED_ROLE_PRESETS.find((p) => p.id === presetId);
    setBasePresetId(presetId);
    setSelectedPermissions(new Set(getPresetPermissions(presetId)));
    if (preset && !name.trim()) {
      setName(`${preset.name} (Custom)`);
    }
  };

  const togglePermission = (permissionId: string) => {
    setSavedRoleName(null);
    setSelectedPermissions((prev) => {
      const next = new Set(prev);
      if (next.has(permissionId)) {
        next.delete(permissionId);
      } else {
        next.add(permissionId);
      }
      return next;
    });
  };

  const toggleCategory = (category: PermissionCategory) => {
    setSavedRoleName(null);
    const items = groupedPermissions[category];
    const allSelected = items.every((item) => selectedPermissions.has(item.id));
    setSelectedPermissions((prev) => {
      const next = new Set(prev);
      for (const item of items) {
        if (allSelected) {
          next.delete(item.id);
        } else {
          next.add(item.id);
        }
      }
      return next;
    });
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setSavedRoleName(null);

    const trimmedName = name.trim();
    if (!trimmedName) {
      setError("Enter a name for this custom role.");
      return;
    }

    const payload = {
      name: trimmedName,
      description: description.trim(),
      basePresetId,
      permissions: summary.allowed.map((p) => p.id),
    };

    setSaving(true);
    try {
      if (onSave) {
        await onSave(payload);
      } else {
        const res = await fetch("/api/admin/roles", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(payload),
        });
        if (!res.ok) {
          const data = await res.json().catch(() => ({}));
          throw new Error(data.message || "Failed to save custom role.");
        }
      }
      setSavedRoleName(trimmedName);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to save custom role.");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
      <form onSubmit={handleSubmit} className="lg:col-span-2 space-y-6">
        <section className="rounded-xl border border-slate-800 bg-slate-900/60 p-5 space-y-4">
          <div className="flex items-center gap-2">
            <Shield className="w-5 h-5 text-cyan-400" aria-hidden="true" />
            <h2 className="text-base font-semibold text-white">Role details & starting preset</h2>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
            <label className="block space-y-1 text-sm">
              <span className="text-slate-300 font-medium">Role name</span>
              <input
                type="text"
                aria-label="Role name"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="e.g. Regional Underwriter"
                className="w-full rounded-lg border border-slate-700 bg-slate-950/70 px-3 py-2 text-sm text-white focus:border-cyan-400 focus:outline-none"
              />
            </label>

            <label className="block space-y-1 text-sm">
              <span className="text-slate-300 font-medium">Start from fixed role preset</span>
              <select
                aria-label="Start from fixed role preset"
                value={basePresetId ?? ""}
                onChange={(e) => applyPreset(e.target.value)}
                className="w-full rounded-lg border border-slate-700 bg-slate-950/70 px-3 py-2 text-sm text-white focus:border-cyan-400 focus:outline-none"
              >
                <option value="">Start blank (no permissions)</option>
                {FIXED_ROLE_PRESETS.map((preset) => (
                  <option key={preset.id} value={preset.id}>
                    {preset.name} ({preset.permissions.length} permissions)
                  </option>
                ))}
              </select>
            </label>
          </div>

          <label className="block space-y-1 text-sm">
            <span className="text-slate-300 font-medium">Description</span>
            <input
              type="text"
              aria-label="Role description"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="Optional note on who should hold this role"
              className="w-full rounded-lg border border-slate-700 bg-slate-950/70 px-3 py-2 text-sm text-white focus:border-cyan-400 focus:outline-none"
            />
          </label>
        </section>

        <section className="space-y-4" aria-label="Available permissions">
          {PERMISSION_CATEGORIES.map((category) => {
            const perms = groupedPermissions[category];
            const selectedCount = perms.filter((p) => selectedPermissions.has(p.id)).length;
            const allSelected = selectedCount === perms.length;

            return (
              <fieldset
                key={category}
                aria-label={category}
                className="rounded-xl border border-slate-800 bg-slate-900/60 p-5"
              >
                <div className="flex items-center justify-between gap-3 mb-3">
                  <legend className="text-sm font-semibold text-white">
                    {category}{" "}
                    <span className="text-xs font-normal text-slate-400">
                      ({selectedCount}/{perms.length})
                    </span>
                  </legend>
                  <button
                    type="button"
                    onClick={() => toggleCategory(category)}
                    className="text-xs font-medium text-cyan-400 hover:underline"
                  >
                    {allSelected ? `Clear ${category}` : `Select all ${category}`}
                  </button>
                </div>

                <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                  {perms.map((perm) => {
                    const checked = selectedPermissions.has(perm.id);
                    return (
                      <label
                        key={perm.id}
                        className={`flex items-start gap-2.5 rounded-lg border p-3 cursor-pointer transition-colors ${
                          checked
                            ? "border-cyan-500/50 bg-cyan-500/10"
                            : "border-slate-800 bg-slate-950/40 hover:border-slate-700"
                        }`}
                      >
                        <input
                          type="checkbox"
                          checked={checked}
                          onChange={() => togglePermission(perm.id)}
                          aria-label={perm.label}
                          className="mt-0.5 rounded border-slate-600"
                        />
                        <span className="text-xs">
                          <span className="block font-semibold text-slate-100">{perm.label}</span>
                          <span className="block text-slate-400 mt-0.5">{perm.description}</span>
                        </span>
                      </label>
                    );
                  })}
                </div>
              </fieldset>
            );
          })}
        </section>

        {error && (
          <p role="alert" className="rounded-lg border border-red-500/40 bg-red-500/10 px-4 py-2.5 text-xs text-red-300">
            {error}
          </p>
        )}

        {savedRoleName && (
          <p
            role="status"
            className="rounded-lg border border-emerald-500/40 bg-emerald-500/10 px-4 py-2.5 text-xs text-emerald-300"
          >
            Saved custom role &ldquo;{savedRoleName}&rdquo; with {summary.allowed.length} permission
            {summary.allowed.length === 1 ? "" : "s"}.
          </p>
        )}

        <div className="flex items-center gap-3">
          <button
            type="submit"
            disabled={saving}
            className="rounded-lg bg-cyan-500 px-4 py-2 text-sm font-semibold text-slate-950 hover:bg-cyan-400 disabled:opacity-50"
          >
            {saving ? "Saving…" : "Save custom role"}
          </button>
          <button
            type="button"
            onClick={() => {
              setName("");
              setDescription("");
              setBasePresetId(null);
              setSelectedPermissions(new Set());
              setError(null);
              setSavedRoleName(null);
            }}
            className="rounded-lg border border-slate-700 px-3 py-2 text-sm text-slate-300 hover:border-slate-500"
          >
            Reset
          </button>
        </div>
      </form>

      <aside
        aria-label="Pre-save role summary"
        data-testid="role-permission-summary"
        className="rounded-xl border border-slate-800 bg-slate-900/70 p-5 space-y-5 h-fit"
      >
        <div>
          <h2 className="text-base font-semibold text-white">Pre-save summary</h2>
          <p className="text-xs text-slate-400 mt-1">
            Review exactly what{" "}
            <span className="font-semibold text-slate-200">{name.trim() || "this role"}</span> can
            and cannot do before saving.
          </p>
          <p className="text-xs text-cyan-300 mt-2 font-medium" data-testid="summary-counts">
            {summary.allowed.length} allowed · {summary.denied.length} not allowed (of{" "}
            {summary.totalCount})
          </p>
        </div>

        <div data-testid="summary-can-do">
          <h3 className="text-xs font-semibold uppercase tracking-wider text-emerald-400 mb-2">
            Can do ({summary.allowed.length})
          </h3>
          {summary.allowed.length === 0 ? (
            <p className="text-xs text-slate-500">No permissions selected yet.</p>
          ) : (
            <ul className="space-y-1.5 text-xs text-slate-200">
              {summary.allowed.map((perm) => (
                <li key={perm.id} className="flex items-start gap-1.5">
                  <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400 shrink-0 mt-0.5" aria-hidden="true" />
                  <span>{perm.label}</span>
                </li>
              ))}
            </ul>
          )}
        </div>

        <div data-testid="summary-cannot-do">
          <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-400 mb-2">
            Cannot do ({summary.denied.length})
          </h3>
          {summary.denied.length === 0 ? (
            <p className="text-xs text-emerald-300">All available permissions are granted.</p>
          ) : (
            <ul className="space-y-1.5 text-xs text-slate-400">
              {summary.denied.map((perm) => (
                <li key={perm.id} className="flex items-start gap-1.5">
                  <XCircle className="w-3.5 h-3.5 text-slate-500 shrink-0 mt-0.5" aria-hidden="true" />
                  <span>{perm.label}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
      </aside>
    </div>
  );
}
