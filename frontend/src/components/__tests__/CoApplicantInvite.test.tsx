// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import CoApplicantInvite from "../CoApplicantInvite";

function mockFetch(handler: (url: string, init?: RequestInit) => { status: number; body?: unknown }) {
  const fn = jest.fn(async (url: string, init?: RequestInit) => {
    const { status, body } = handler(url, init);
    return { ok: status >= 200 && status < 300, status, json: async () => body } as Response;
  });
  global.fetch = fn as unknown as typeof fetch;
  return fn;
}

afterEach(() => {
  jest.useRealTimers();
  jest.restoreAllMocks();
});

it("starts as not invited and sends an email invitation", async () => {
  const user = userEvent.setup();
  const fetchMock = mockFetch((_url, init) =>
    init?.method === "POST" ? { status: 201, body: { status: "INVITED", contact: "a***@example.com" } } : { status: 404 }
  );
  render(<CoApplicantInvite applicationId="app-1" />);

  expect(await screen.findByTestId("co-applicant-status")).toHaveAttribute("data-status", "not_invited");
  await user.type(screen.getByLabelText("Co-applicant email"), "ada@example.com");
  await user.click(screen.getByRole("button", { name: "Send invitation" }));

  expect(await screen.findByText("Invited")).toHaveAttribute("data-status", "invited");
  expect(screen.getByText(/sent to a\*\*\*@example.com/)).toBeInTheDocument();
  const post = fetchMock.mock.calls.find(([, init]) => init?.method === "POST")!;
  expect(post[0]).toBe("/api/loan/app-1/co-applicant/invite");
  expect(JSON.parse(String(post[1]!.body))).toEqual({ email: "ada@example.com" });
});

it("can invite by phone and validates the contact first", async () => {
  const user = userEvent.setup();
  const fetchMock = mockFetch((_url, init) =>
    init?.method === "POST" ? { status: 201, body: { status: "INVITED" } } : { status: 404 }
  );
  render(<CoApplicantInvite applicationId="app-1" />);
  await screen.findByTestId("co-applicant-status");

  await user.click(screen.getByLabelText("Phone"));
  await user.type(screen.getByLabelText("Co-applicant phone"), "abc");
  await user.click(screen.getByRole("button", { name: "Send invitation" }));
  expect(screen.getByText("Enter a valid phone number.")).toBeInTheDocument();
  expect(fetchMock.mock.calls.some(([, init]) => init?.method === "POST")).toBe(false);

  await user.clear(screen.getByLabelText("Co-applicant phone"));
  await user.type(screen.getByLabelText("Co-applicant phone"), "+234 801 234 5678");
  await user.click(screen.getByRole("button", { name: "Send invitation" }));
  await screen.findByText("Invited");
  const post = fetchMock.mock.calls.find(([, init]) => init?.method === "POST")!;
  expect(JSON.parse(String(post[1]!.body))).toEqual({ phone: "+234 801 234 5678" });
});

it("updates the status as the co-applicant progresses", async () => {
  jest.useFakeTimers();
  const statuses = ["INVITED", "IN_PROGRESS", "COMPLETE"];
  let call = 0;
  mockFetch(() => ({ status: 200, body: { status: statuses[Math.min(call++, statuses.length - 1)] } }));
  render(<CoApplicantInvite applicationId="app-1" pollIntervalMs={1000} />);

  await waitFor(() => expect(screen.getByTestId("co-applicant-status")).toHaveAttribute("data-status", "invited"));
  await act(async () => {
    jest.advanceTimersByTime(1000);
  });
  await waitFor(() => expect(screen.getByTestId("co-applicant-status")).toHaveAttribute("data-status", "in_progress"));
  await act(async () => {
    jest.advanceTimersByTime(1000);
  });
  await waitFor(() => expect(screen.getByTestId("co-applicant-status")).toHaveAttribute("data-status", "complete"));
  expect(screen.queryByRole("button", { name: /invitation/ })).not.toBeInTheDocument();
});

it("shows an error when the invitation cannot be sent", async () => {
  const user = userEvent.setup();
  mockFetch((_url, init) => (init?.method === "POST" ? { status: 500 } : { status: 404 }));
  render(<CoApplicantInvite applicationId="app-1" />);
  await screen.findByTestId("co-applicant-status");
  await user.type(screen.getByLabelText("Co-applicant email"), "ada@example.com");
  await user.click(screen.getByRole("button", { name: "Send invitation" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("could not send the invitation");
  expect(screen.getByTestId("co-applicant-status")).toHaveAttribute("data-status", "not_invited");
});
