// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import CoApplicantSection from "../CoApplicantSection";

function mockFetch(handler: (url: string, init?: RequestInit) => { status: number; body?: unknown }) {
  const fn = jest.fn(async (url: string, init?: RequestInit) => {
    const { status, body } = handler(url, init);
    return { ok: status >= 200 && status < 300, status, json: async () => body } as Response;
  });
  global.fetch = fn as unknown as typeof fetch;
  return fn;
}

afterEach(() => jest.restoreAllMocks());

const invitation = { status: "INVITED", primaryApplicantName: "Tunde", section: {} };

it("lets the co-applicant complete their section from the invitation link", async () => {
  const user = userEvent.setup();
  const fetchMock = mockFetch((url, init) =>
    init?.method === "POST" ? { status: 200, body: { status: "COMPLETE" } } : { status: 200, body: invitation }
  );
  render(<CoApplicantSection token="tok-123" />);

  expect(await screen.findByText(/Tunde invited you/)).toBeInTheDocument();
  await user.type(screen.getByLabelText("Your full name"), "Ada Obi");
  await user.type(screen.getByLabelText("Relationship to the applicant"), "Spouse");
  await user.type(screen.getByLabelText("Your monthly income"), "2500");
  await user.click(screen.getByRole("button", { name: "Submit my section" }));

  expect(await screen.findByTestId("co-applicant-complete")).toBeInTheDocument();
  const [loadUrl, loadInit] = fetchMock.mock.calls[0];
  expect(loadUrl).toBe("/api/loan/co-applicant/tok-123");
  expect(loadInit?.credentials).toBe("include");
  const submit = fetchMock.mock.calls.find(([, init]) => init?.method === "POST")!;
  expect(submit[0]).toBe("/api/loan/co-applicant/tok-123/submit");
  expect(JSON.parse(String(submit[1]!.body))).toEqual({
    fullName: "Ada Obi",
    relationship: "Spouse",
    monthlyIncome: "2500",
    employer: "",
  });
  // Only the token endpoints are used: nothing touches the primary's application.
  expect(fetchMock.mock.calls.every(([url]) => String(url).startsWith("/api/loan/co-applicant/tok-123"))).toBe(true);
});

it("resumes saved progress and saves again without submitting", async () => {
  const user = userEvent.setup();
  const fetchMock = mockFetch((_url, init) =>
    init?.method === "PUT"
      ? { status: 200 }
      : { status: 200, body: { status: "IN_PROGRESS", section: { fullName: "Ada Obi" } } }
  );
  render(<CoApplicantSection token="tok-123" />);
  expect(await screen.findByLabelText("Your full name")).toHaveValue("Ada Obi");
  await user.click(screen.getByRole("button", { name: "Save and finish later" }));
  expect(await screen.findByText("Your progress is saved.")).toBeInTheDocument();
  const put = fetchMock.mock.calls.find(([, init]) => init?.method === "PUT")!;
  expect(put[0]).toBe("/api/loan/co-applicant/tok-123/section");
});

it("does not submit an incomplete section", async () => {
  const user = userEvent.setup();
  const fetchMock = mockFetch(() => ({ status: 200, body: invitation }));
  render(<CoApplicantSection token="tok-123" />);
  await user.click(await screen.findByRole("button", { name: "Submit my section" }));
  expect(screen.getByText("Enter your full name.")).toBeInTheDocument();
  expect(fetchMock.mock.calls.some(([, init]) => init?.method === "POST")).toBe(false);
});

it("explains when the link is not valid for this session", async () => {
  mockFetch(() => ({ status: 403 }));
  render(<CoApplicantSection token="tok-123" />);
  expect(await screen.findByTestId("co-applicant-invalid")).toHaveTextContent("not valid for the connected wallet");
});
