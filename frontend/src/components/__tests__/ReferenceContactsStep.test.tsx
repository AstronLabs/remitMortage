import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import ReferenceContactsStep from "../ReferenceContactsStep";

function mockFetch(handler: (url: string, init?: RequestInit) => { status: number; body?: unknown }) {
  const fn = jest.fn(async (url: string, init?: RequestInit) => {
    const { status, body } = handler(url, init);
    return { ok: status >= 200 && status < 300, status, json: async () => body } as Response;
  });
  global.fetch = fn as unknown as typeof fetch;
  return fn;
}

afterEach(() => jest.restoreAllMocks());

it("submits a reference contact and then shows the pending outcome", async () => {
  const user = userEvent.setup();
  const fetchMock = mockFetch((_url, init) => (init?.method === "POST" ? { status: 201 } : { status: 404 }));
  render(<ReferenceContactsStep applicationId="app-1" />);

  await user.type(screen.getByLabelText("Full name"), "Ada Obi");
  await user.type(screen.getByLabelText("How you know them"), "Landlord");
  await user.type(screen.getByLabelText("Email"), "ada@example.com");
  await user.click(screen.getByRole("button", { name: "Submit references" }));

  expect(await screen.findByTestId("reference-outcome")).toHaveAttribute("data-outcome", "pending");
  const post = fetchMock.mock.calls.find(([, init]) => init?.method === "POST")!;
  expect(post[0]).toBe("/api/loan/app-1/reference-contacts");
  expect(JSON.parse(String(post[1]!.body))).toEqual({
    contacts: [{ name: "Ada Obi", relationship: "Landlord", email: "ada@example.com" }],
  });
});

it("does not submit an incomplete contact", async () => {
  const user = userEvent.setup();
  const fetchMock = mockFetch(() => ({ status: 404 }));
  render(<ReferenceContactsStep applicationId="app-1" />);
  await user.click(screen.getByRole("button", { name: "Submit references" }));
  expect(screen.getByText("Enter the reference's full name.")).toBeInTheDocument();
  expect(fetchMock.mock.calls.some(([, init]) => init?.method === "POST")).toBe(false);
});

it("can be skipped without submitting anything", async () => {
  const user = userEvent.setup();
  const onSkip = jest.fn();
  const fetchMock = mockFetch(() => ({ status: 404 }));
  render(<ReferenceContactsStep applicationId="app-1" onSkip={onSkip} />);
  await user.click(screen.getByRole("button", { name: "Skip this step" }));
  expect(onSkip).toHaveBeenCalled();
  expect(screen.getByTestId("reference-skipped")).toHaveTextContent("continues without them");
  expect(fetchMock.mock.calls.some(([, init]) => init?.method === "POST")).toBe(false);
});

it("shows only the verification outcome, never what was discussed", async () => {
  mockFetch(() => ({
    status: 200,
    body: { outcome: "VERIFIED", notes: "Called landlord, confirmed rent history", contactedBy: "underwriter-7" },
  }));
  render(<ReferenceContactsStep applicationId="app-1" />);
  await waitFor(() => expect(screen.getByTestId("reference-outcome")).toHaveAttribute("data-outcome", "verified"));
  expect(screen.getByTestId("reference-contacts-step")).not.toHaveTextContent("Called landlord");
  expect(screen.getByTestId("reference-contacts-step")).not.toHaveTextContent("underwriter-7");
});
