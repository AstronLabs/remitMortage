import { render, screen, within } from "@testing-library/react";
import SyndicateDetailView from "../SyndicateDetailView";
import { computeShareBps } from "@/lib/syndicateApi";

const ALICE = "GALICEAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
const BOB = "GBOBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB";
const CAROL = "GCAROLCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC";
const MALLORY = "GMALLORYMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM";

const SYNDICATE = {
  loanId: "loan-42",
  principalStroops: "30000000000", // 3,000.00
  interestRateBps: 850,
  termMonths: 24,
  status: "ACTIVE",
  participants: [
    { address: ALICE, allocatedStroops: "15000000000", shareBps: 9_999 }, // stale precomputed share is ignored
    { address: BOB, allocatedStroops: "10000000000" },
    { address: CAROL, allocatedStroops: "5000000000" },
  ],
  repayments: [{ paidAt: "2026-11-01T00:00:00Z", amountStroops: "1500000000", status: "ON_TIME" }],
};

function mockFetch(status: number, body?: unknown) {
  const fn = jest.fn(async () => ({ ok: status >= 200 && status < 300, status, json: async () => body }) as Response);
  global.fetch = fn as unknown as typeof fetch;
  return fn;
}

afterEach(() => jest.restoreAllMocks());

it("shows a participant the full list with shares matching the recorded allocation", async () => {
  const fetchMock = mockFetch(200, SYNDICATE);
  render(<SyndicateDetailView loanId="loan-42" viewerAddress={BOB} />);

  const table = await screen.findByTestId("syndicate-participants");
  const rows = within(table).getAllByRole("row").filter((r) => r.hasAttribute("data-address"));
  expect(rows.map((r) => r.getAttribute("data-address"))).toEqual([ALICE, BOB, CAROL]);
  expect(within(table).getAllByTestId("participant-share").map((c) => c.textContent)).toEqual([
    "50.00%",
    "33.33%",
    "16.67%",
  ]);
  expect(within(rows[1]).getByText("(you)")).toBeInTheDocument();
  expect(within(table).getByText("100.00%")).toBeInTheDocument();

  const terms = screen.getByTestId("syndicate-terms");
  expect(terms).toHaveTextContent("3,000.00");
  expect(terms).toHaveTextContent("8.50%");
  expect(terms).toHaveTextContent("24 months");
  expect(screen.getByTestId("syndicate-repayments")).toHaveTextContent("150.00");
  expect(screen.getByTestId("syndicate-repayments")).toHaveTextContent("On time");

  expect(fetchMock).toHaveBeenCalledWith(
    `/api/loan/syndicates/loan-42?viewer=${BOB}`,
    expect.objectContaining({ credentials: "include" })
  );
});

it("denies a non-participant when the backend refuses access", async () => {
  mockFetch(403, { error: "forbidden" });
  render(<SyndicateDetailView loanId="loan-42" viewerAddress={MALLORY} />);

  expect(await screen.findByTestId("syndicate-denied")).toHaveAttribute("data-reason", "denied");
  expect(screen.queryByTestId("syndicate-participants")).not.toBeInTheDocument();
});

it("never renders the list to a non-participant even if the backend returns it", async () => {
  mockFetch(200, SYNDICATE);
  render(<SyndicateDetailView loanId="loan-42" viewerAddress={MALLORY} />);

  expect(await screen.findByTestId("syndicate-denied")).toHaveAttribute("data-reason", "denied");
  expect(screen.queryByTestId("syndicate-participants")).not.toBeInTheDocument();
  expect(screen.queryByText(/GALICE/)).not.toBeInTheDocument();
});

it("asks for a wallet and fetches nothing when no wallet is connected", () => {
  const fetchMock = mockFetch(200, SYNDICATE);
  render(<SyndicateDetailView loanId="loan-42" viewerAddress={null} />);
  expect(screen.getByTestId("syndicate-connect")).toBeInTheDocument();
  expect(fetchMock).not.toHaveBeenCalled();
});

describe("computeShareBps", () => {
  it("always sums to exactly 100% and follows the allocation", () => {
    const shares = computeShareBps([
      { address: "a", allocatedStroops: "1" },
      { address: "b", allocatedStroops: "1" },
      { address: "c", allocatedStroops: "1" },
    ]);
    expect(shares.reduce((x, y) => x + y, 0)).toBe(10_000);
    expect(shares).toEqual([3334, 3333, 3333]);
  });
});
