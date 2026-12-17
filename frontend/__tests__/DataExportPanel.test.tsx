/**
 * @jest-environment jsdom
 */
import React from "react";
import fs from "node:fs";
import path from "node:path";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import DataExportPanel from "@/components/DataExportPanel";
import {
  DATA_EXPORT_ENDPOINT,
  DataExportError,
  EXPORT_EXCLUDED,
  EXPORT_INCLUDED,
  requestDataExport,
} from "@/lib/dataExport";

function fakeResponse(status: number, body = "", headers: Record<string, string> = {}) {
  return {
    ok: status >= 200 && status < 300,
    status,
    headers: { get: (name: string) => headers[name.toLowerCase()] ?? null },
    blob: async () => new Blob([body]),
  };
}

const status = () => screen.getByTestId("data-export-status");

function deferred<T>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

beforeEach(() => {
  (URL as any).createObjectURL = jest.fn(() => "blob:mock-export");
  (URL as any).revokeObjectURL = jest.fn();
});

describe("DataExportPanel (#1290)", () => {
  it("requests an export and shows requested -> preparing -> ready, then offers the download", async () => {
    const gate = deferred<{ blob: Blob; filename: string }>();
    const requestExport = jest.fn(async (opts?: { onPreparing?: () => void }) => {
      opts?.onPreparing?.();
      return gate.promise;
    });
    render(<DataExportPanel requestExport={requestExport as any} />);

    expect(status()).toHaveAttribute("data-status", "idle");
    expect(screen.queryByRole("link", { name: /download/i })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Request data export" }));
    expect(requestExport).toHaveBeenCalledTimes(1);

    // While the backend is working: preparing, button locked, nothing to download.
    await waitFor(() => expect(status()).toHaveAttribute("data-status", "preparing"));
    expect(screen.getByRole("button", { name: "Request data export" })).toBeDisabled();
    expect(screen.queryByRole("link", { name: /download/i })).not.toBeInTheDocument();

    await act(async () => {
      gate.resolve({ blob: new Blob(["{}"], { type: "application/json" }), filename: "data-export-GABC.json" });
    });

    await waitFor(() => expect(status()).toHaveAttribute("data-status", "ready"));
    const link = screen.getByRole("link", { name: "Download data-export-GABC.json" });
    expect(link).toHaveAttribute("href", "blob:mock-export");
    expect(link).toHaveAttribute("download", "data-export-GABC.json");
  });

  it("shows `requested` before the request has been dispatched", async () => {
    const gate = deferred<{ blob: Blob; filename: string }>();
    // Never calls onPreparing: the backend has not been reached yet.
    const requestExport = jest.fn(() => gate.promise);
    render(<DataExportPanel requestExport={requestExport as any} />);
    fireEvent.click(screen.getByRole("button", { name: "Request data export" }));
    expect(status()).toHaveAttribute("data-status", "requested");
    expect(status()).toHaveTextContent("Requested");
  });

  it("never reports ready when the backend fails, and allows a retry", async () => {
    const requestExport = jest
      .fn()
      .mockRejectedValueOnce(new DataExportError("We couldn't prepare your export.", 500))
      .mockResolvedValueOnce({ blob: new Blob(["{}"]), filename: "x.json" });
    render(<DataExportPanel requestExport={requestExport as any} />);

    fireEvent.click(screen.getByRole("button", { name: "Request data export" }));
    await waitFor(() => expect(status()).toHaveAttribute("data-status", "failed"));
    expect(screen.getByRole("alert")).toHaveTextContent("We couldn't prepare your export.");
    expect(screen.queryByRole("link", { name: /download/i })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Request a new export" }));
    await waitFor(() => expect(status()).toHaveAttribute("data-status", "ready"));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("explains what is and is not included", () => {
    render(<DataExportPanel requestExport={jest.fn() as any} />);
    const included = within(screen.getByTestId("data-export-included"));
    for (const section of EXPORT_INCLUDED) expect(included.getByText(section.label)).toBeInTheDocument();
    const excluded = within(screen.getByTestId("data-export-excluded"));
    for (const item of EXPORT_EXCLUDED) expect(excluded.getByText(item)).toBeInTheDocument();
  });

  it("revokes the download URL when a new export is requested", async () => {
    const requestExport = jest.fn().mockResolvedValue({ blob: new Blob(["{}"]), filename: "x.json" });
    render(<DataExportPanel requestExport={requestExport as any} />);
    fireEvent.click(screen.getByRole("button", { name: "Request data export" }));
    await waitFor(() => expect(status()).toHaveAttribute("data-status", "ready"));
    fireEvent.click(screen.getByRole("button", { name: "Request a new export" }));
    expect(URL.revokeObjectURL).toHaveBeenCalledWith("blob:mock-export");
    await waitFor(() => expect(status()).toHaveAttribute("data-status", "ready"));
  });
});

describe("requestDataExport", () => {
  it("returns the file and filename once the backend responds, calling onPreparing after dispatch", async () => {
    const events: string[] = [];
    const fetchImpl = jest.fn(async () => {
      events.push("fetch");
      return fakeResponse(200, '{"ok":true}', {
        "content-disposition": 'attachment; filename="data-export-GABC-1.json"',
      });
    });
    const file = await requestDataExport({ fetchImpl: fetchImpl as any, onPreparing: () => events.push("preparing") });
    expect(fetchImpl).toHaveBeenCalledWith(DATA_EXPORT_ENDPOINT, expect.objectContaining({ credentials: "include" }));
    expect(events).toEqual(["fetch", "preparing"]);
    expect(file.filename).toBe("data-export-GABC-1.json");
    expect(file.blob.size).toBe('{"ok":true}'.length);
  });

  it("maps 401 and server errors to DataExportError", async () => {
    await expect(
      requestDataExport({ fetchImpl: (async () => fakeResponse(401)) as any })
    ).rejects.toMatchObject({ name: "DataExportError", status: 401 });
    await expect(
      requestDataExport({ fetchImpl: (async () => fakeResponse(500)) as any })
    ).rejects.toMatchObject({ name: "DataExportError", status: 500 });
    await expect(
      requestDataExport({
        fetchImpl: (async () => {
          throw new TypeError("network");
        }) as any,
      })
    ).rejects.toBeInstanceOf(DataExportError);
  });
});

describe("export description matches the backend", () => {
  it("covers every top-level section the backend archive actually contains", () => {
    const source = fs.readFileSync(
      path.resolve(__dirname, "../../backend/src/services/db.ts"),
      "utf8"
    );
    const start = source.indexOf("export async function getUserDataExport");
    const end = source.indexOf("export async function processUserDataDeletion");
    expect(start).toBeGreaterThan(-1);
    expect(end).toBeGreaterThan(start);
    const body = source.slice(start, end);
    const returned = body.slice(body.indexOf("return {"));
    const backendKeys = Array.from(returned.matchAll(/^ {4}(\w+):/gm)).map((m) => m[1]);

    expect(backendKeys.length).toBeGreaterThan(5);
    expect(EXPORT_INCLUDED.map((s) => s.key).sort()).toEqual([...backendKeys].sort());
  });
});
