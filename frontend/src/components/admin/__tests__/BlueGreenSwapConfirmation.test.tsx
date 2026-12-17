import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import BlueGreenSwapConfirmation from "../BlueGreenSwapConfirmation";

const MATCH = { key: "DATABASE_POOL_SIZE", blue: "20", green: "20", status: "MATCH" };
const BLOCKING = { key: "SOROBAN_RPC_URL", blue: "https://rpc-a", green: "https://rpc-b", status: "BLOCKING" };
const OVERRIDE = {
  key: "LOG_LEVEL",
  blue: "info",
  green: "debug",
  status: "APPROVED_OVERRIDE",
  override: { approvedBy: "ops-lead", reason: "Debug logging for release verification", reference: "CHG-118" },
};

function report(overrides: Record<string, unknown>) {
  return { reportId: "rpt-1", checkedAt: "2026-12-17T10:00:00Z", swapAllowed: true, keys: [MATCH], ...overrides };
}

function mockBackend(diff: unknown, swap: { status: number; body?: unknown } = { status: 200, body: {} }) {
  const fn = jest.fn(async (url: string) => {
    const isSwap = String(url).endsWith("/swap");
    const status = isSwap ? swap.status : 200;
    const body = isSwap ? swap.body : diff;
    return { ok: status >= 200 && status < 300, status, json: async () => body } as Response;
  });
  global.fetch = fn as unknown as typeof fetch;
  return fn;
}

const swapCalls = (fn: jest.Mock) => fn.mock.calls.filter(([url]) => String(url).endsWith("/swap"));

afterEach(() => jest.restoreAllMocks());

it("lists every key the backend compared, exactly as reported", async () => {
  mockBackend(report({ keys: [MATCH, BLOCKING, OVERRIDE], swapAllowed: false }));
  render(<BlueGreenSwapConfirmation />);

  const table = await screen.findByTestId("config-diff-table");
  const rows = within(table).getAllByRole("row").filter((r) => r.hasAttribute("data-key"));
  expect(rows.map((r) => [r.getAttribute("data-key"), r.getAttribute("data-status")])).toEqual([
    ["DATABASE_POOL_SIZE", "match"],
    ["SOROBAN_RPC_URL", "blocking"],
    ["LOG_LEVEL", "approved_override"],
  ]);
  expect(rows[1]).toHaveTextContent("https://rpc-a");
  expect(rows[1]).toHaveTextContent("https://rpc-b");
  expect(rows[1]).toHaveTextContent("Blocking difference");
});

it("visually distinguishes an approved override from a blocking difference", async () => {
  mockBackend(report({ keys: [BLOCKING, OVERRIDE], swapAllowed: false }));
  render(<BlueGreenSwapConfirmation />);

  const table = await screen.findByTestId("config-diff-table");
  const blockingLabel = within(table).getByText("Blocking difference");
  const overrideLabel = within(table).getByText("Approved override");
  expect(blockingLabel.className).not.toEqual(overrideLabel.className);
  expect(within(table).getByTestId("override-detail")).toHaveTextContent(
    "Approved by ops-lead: Debug logging for release verification (CHG-118)"
  );
});

it("blocks the swap when the backend blocks it, even if every key matches", async () => {
  const fetchMock = mockBackend(report({ keys: [MATCH], swapAllowed: false }));
  render(<BlueGreenSwapConfirmation />);

  expect(await screen.findByTestId("swap-blocked")).toBeInTheDocument();
  expect(screen.queryByTestId("swap-ready")).not.toBeInTheDocument();
  expect(screen.getByRole("checkbox")).toBeDisabled();
  expect(screen.getByRole("button", { name: "Swap environments" })).toBeDisabled();
  expect(swapCalls(fetchMock)).toHaveLength(0);
});

it("blocks the swap when a key is blocking even if the backend verdict says allowed", async () => {
  mockBackend(report({ keys: [MATCH, BLOCKING], swapAllowed: true }));
  render(<BlueGreenSwapConfirmation />);
  expect(await screen.findByTestId("swap-blocked")).toHaveTextContent("1 blocking difference");
  expect(screen.getByRole("button", { name: "Swap environments" })).toBeDisabled();
});

it("treats an undocumented override or unknown status as blocking", async () => {
  mockBackend(
    report({
      swapAllowed: true,
      keys: [
        { key: "FEATURE_FLAGS", blue: "a", green: "b", status: "APPROVED_OVERRIDE" },
        { key: "CACHE_TTL", blue: "60", green: "90", status: "SOMETHING_NEW" },
      ],
    })
  );
  render(<BlueGreenSwapConfirmation />);
  const table = await screen.findByTestId("config-diff-table");
  expect(within(table).getAllByText("Blocking difference")).toHaveLength(2);
  expect(screen.getByTestId("swap-blocked")).toBeInTheDocument();
});

it("blocks the swap if the parity check cannot be loaded", async () => {
  mockBackend({ unexpected: true });
  render(<BlueGreenSwapConfirmation />);
  expect(await screen.findByTestId("swap-check-error")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Swap environments" })).not.toBeInTheDocument();
});

it("requires explicit confirmation even when no difference is found", async () => {
  const user = userEvent.setup();
  const onSwapped = jest.fn();
  const fetchMock = mockBackend(report({ keys: [MATCH], swapAllowed: true }));
  render(<BlueGreenSwapConfirmation onSwapped={onSwapped} />);

  expect(await screen.findByTestId("swap-ready")).toHaveTextContent("No configuration differences found.");
  const swap = screen.getByRole("button", { name: "Swap environments" });
  expect(swap).toBeDisabled();
  await user.click(swap);
  expect(swapCalls(fetchMock)).toHaveLength(0);

  await user.click(screen.getByRole("checkbox"));
  await user.click(screen.getByRole("button", { name: "Swap environments" }));

  expect(await screen.findByTestId("swap-triggered")).toBeInTheDocument();
  expect(onSwapped).toHaveBeenCalledTimes(1);
  const [call] = swapCalls(fetchMock);
  expect(JSON.parse(String((call[1] as RequestInit).body))).toEqual({ reportId: "rpt-1", confirmed: true });
});

it("allows a swap with only approved overrides once confirmed, and surfaces a backend refusal", async () => {
  const user = userEvent.setup();
  mockBackend(report({ keys: [MATCH, OVERRIDE], swapAllowed: true }), {
    status: 409,
    body: { message: "Configuration changed since the check ran." },
  });
  render(<BlueGreenSwapConfirmation />);

  expect(await screen.findByTestId("swap-ready")).toHaveTextContent("1 approved override");
  await user.click(screen.getByRole("checkbox"));
  await user.click(screen.getByRole("button", { name: "Swap environments" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Configuration changed since the check ran.");
  expect(screen.queryByTestId("swap-triggered")).not.toBeInTheDocument();
});
