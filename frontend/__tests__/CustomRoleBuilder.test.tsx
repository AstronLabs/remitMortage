import React from "react";
import { render, screen, fireEvent, within, waitFor } from "@testing-library/react";
import CustomRoleBuilder from "@/components/admin/CustomRoleBuilder";
import {
  ADMIN_PERMISSIONS,
  FIXED_ROLE_PRESETS,
  PERMISSION_CATEGORIES,
  getPresetPermissions,
} from "@/lib/adminRoles";

describe("CustomRoleBuilder (#1205)", () => {
  it("builds a custom role from scratch and reflects selected permissions accurately in the pre-save summary", async () => {
    const onSave = jest.fn().mockResolvedValue(undefined);
    render(<CustomRoleBuilder onSave={onSave} />);

    // Every permission category is rendered
    for (const category of PERMISSION_CATEGORIES) {
      expect(screen.getByRole("group", { name: new RegExp(category) })).toBeInTheDocument();
    }

    // Initially blank: 0 allowed, all denied
    expect(screen.getByTestId("summary-counts")).toHaveTextContent(
      `0 allowed · ${ADMIN_PERMISSIONS.length} not allowed`
    );

    // Name the role and select two permissions
    fireEvent.change(screen.getByLabelText("Role name"), {
      target: { value: "Junior Reviewer" },
    });
    fireEvent.click(screen.getByLabelText("View loan applications"));
    fireEvent.click(screen.getByLabelText("Review KYC & remittance proofs"));

    // Pre-save summary reflects exactly the 2 selected permissions
    const canDo = screen.getByTestId("summary-can-do");
    const cannotDo = screen.getByTestId("summary-cannot-do");
    expect(within(canDo).getByText("View loan applications")).toBeInTheDocument();
    expect(within(canDo).getByText("Review KYC & remittance proofs")).toBeInTheDocument();
    expect(within(cannotDo).getByText("Approve or reject loans")).toBeInTheDocument();
    expect(screen.getByTestId("summary-counts")).toHaveTextContent(
      `2 allowed · ${ADMIN_PERMISSIONS.length - 2} not allowed`
    );

    fireEvent.click(screen.getByRole("button", { name: "Save custom role" }));

    await waitFor(() => {
      expect(onSave).toHaveBeenCalledWith({
        name: "Junior Reviewer",
        description: "",
        basePresetId: null,
        permissions: ["loans.view", "users.kyc_review"],
      });
    });
  });

  it("starting from a fixed-role preset produces a role with exact preset permissions until changed", async () => {
    const onSave = jest.fn().mockResolvedValue(undefined);
    render(<CustomRoleBuilder onSave={onSave} />);

    const preset = FIXED_ROLE_PRESETS.find((p) => p.id === "compliance_officer")!;
    const expectedIds = getPresetPermissions("compliance_officer");

    fireEvent.change(screen.getByLabelText("Start from fixed role preset"), {
      target: { value: "compliance_officer" },
    });

    // Checkboxes match exact preset permissions
    for (const perm of ADMIN_PERMISSIONS) {
      const checkbox = screen.getByLabelText(perm.label) as HTMLInputElement;
      expect(checkbox.checked).toBe(expectedIds.includes(perm.id));
    }

    // Save without changing anything -> exact preset permissions
    fireEvent.click(screen.getByRole("button", { name: "Save custom role" }));
    await waitFor(() => {
      expect(onSave).toHaveBeenCalledWith(
        expect.objectContaining({
          name: `${preset.name} (Custom)`,
          basePresetId: "compliance_officer",
          permissions: expectedIds,
        })
      );
    });

    // Customize by toggling one extra permission
    fireEvent.click(screen.getByLabelText("View pool & treasury balances"));
    expect(screen.getByTestId("summary-counts")).toHaveTextContent(
      `${expectedIds.length + 1} allowed`
    );
  });
});
