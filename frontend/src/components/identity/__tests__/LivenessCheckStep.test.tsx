import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import LivenessCheckStep from "../LivenessCheckStep";
import { MAX_LIVENESS_ATTEMPTS, RETRY_GUIDANCE } from "@/lib/livenessApi";

type Verdict = { status: string; reason?: string };

function mockBackend(verdicts: Verdict[]) {
  const queue = [...verdicts];
  const fn = jest.fn<Promise<Response>, [string, RequestInit?]>(async (url) => {
    const body = url.endsWith("/challenge")
      ? { challengeId: "ch-1", action: "TURN_HEAD_LEFT" }
      : queue.shift() ?? { status: "RETRY", reason: "UNKNOWN" };
    return { ok: true, status: 200, json: async () => body } as Response;
  });
  global.fetch = fn as unknown as typeof fetch;
  return fn;
}

const stop = jest.fn();
const fakeStream = { getTracks: () => [{ stop }] } as unknown as MediaStream;
const captureClip = jest.fn(async () => new Blob(["clip"], { type: "video/webm" }));

beforeEach(() => {
  stop.mockClear();
  captureClip.mockClear();
  Object.defineProperty(navigator, "mediaDevices", {
    configurable: true,
    value: { getUserMedia: jest.fn(async () => fakeStream) },
  });
  Object.defineProperty(HTMLMediaElement.prototype, "srcObject", { configurable: true, writable: true, value: null });
});

afterEach(() => jest.restoreAllMocks());

async function openCamera(user: ReturnType<typeof userEvent.setup>) {
  await user.click(screen.getByRole("button", { name: "Start camera" }));
  expect(await screen.findByTestId("liveness-prompt")).toHaveTextContent("Slowly turn your head to the left");
}

it("completes a successful capture flow for the prompted action", async () => {
  const user = userEvent.setup();
  const onPassed = jest.fn();
  const fetchMock = mockBackend([{ status: "PASSED" }]);
  render(<LivenessCheckStep applicationId="app-1" captureClip={captureClip} onPassed={onPassed} />);

  await openCamera(user);
  await user.click(screen.getByRole("button", { name: "Start recording" }));

  expect(await screen.findByTestId("liveness-passed")).toBeInTheDocument();
  expect(onPassed).toHaveBeenCalledTimes(1);
  expect(captureClip).toHaveBeenCalledWith(fakeStream);
  expect(stop).toHaveBeenCalled();
  const attempt = fetchMock.mock.calls.find(([url]) => String(url).endsWith("/attempts"))!;
  expect(attempt[0]).toBe("/api/loan/app-1/identity/liveness/attempts");
  expect(JSON.parse(String(attempt[1]!.body))).toMatchObject({ challengeId: "ch-1" });
});

it("shows specific retry guidance on a poor-quality attempt, not a generic failure", async () => {
  const user = userEvent.setup();
  mockBackend([{ status: "RETRY", reason: "POOR_LIGHTING" }, { status: "PASSED" }]);
  render(<LivenessCheckStep applicationId="app-1" captureClip={captureClip} />);

  await openCamera(user);
  await user.click(screen.getByRole("button", { name: "Start recording" }));

  const retry = await screen.findByTestId("liveness-retry");
  expect(retry).toHaveAttribute("role", "alert");
  expect(retry).toHaveAttribute("data-reason", "poor_lighting");
  expect(retry).toHaveTextContent(RETRY_GUIDANCE.POOR_LIGHTING);
  expect(retry).toHaveTextContent(`${MAX_LIVENESS_ATTEMPTS - 1} attempts left`);
  expect(screen.queryByTestId("manual-review-notice")).not.toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: "Try again" }));
  expect(await screen.findByTestId("liveness-passed")).toBeInTheDocument();
});

it("routes to the manual-review message after repeated failures", async () => {
  const user = userEvent.setup();
  const onManualReview = jest.fn();
  mockBackend([
    { status: "RETRY", reason: "ACTION_INCOMPLETE" },
    { status: "RETRY", reason: "BLURRY" },
    { status: "RETRY", reason: "FACE_NOT_VISIBLE" },
  ]);
  render(<LivenessCheckStep applicationId="app-1" captureClip={captureClip} onManualReview={onManualReview} />);

  await openCamera(user);
  await user.click(screen.getByRole("button", { name: "Start recording" }));
  for (let i = 1; i < MAX_LIVENESS_ATTEMPTS; i++) {
    await screen.findByTestId("liveness-retry");
    await user.click(screen.getByRole("button", { name: "Try again" }));
  }

  expect(await screen.findByTestId("manual-review-notice")).toHaveTextContent(
    "We'll verify your identity manually"
  );
  expect(onManualReview).toHaveBeenCalledTimes(1);
  expect(captureClip).toHaveBeenCalledTimes(MAX_LIVENESS_ATTEMPTS);
  expect(screen.queryByRole("button", { name: "Try again" })).not.toBeInTheDocument();
  expect(stop).toHaveBeenCalled();
});

it("treats an unrecognised verdict as a generic retry rather than a dead end", async () => {
  const user = userEvent.setup();
  mockBackend([{ status: "SOMETHING_NEW" }]);
  render(<LivenessCheckStep applicationId="app-1" captureClip={captureClip} />);

  await openCamera(user);
  await user.click(screen.getByRole("button", { name: "Start recording" }));
  expect(await screen.findByTestId("liveness-retry")).toHaveTextContent(RETRY_GUIDANCE.UNKNOWN);
});

it("offers manual review when the camera cannot be opened", async () => {
  const user = userEvent.setup();
  mockBackend([]);
  (navigator.mediaDevices.getUserMedia as jest.Mock).mockRejectedValueOnce(new Error("NotAllowedError"));
  render(<LivenessCheckStep applicationId="app-1" captureClip={captureClip} />);

  await user.click(screen.getByRole("button", { name: "Start camera" }));
  expect(await screen.findByTestId("liveness-camera-error")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Continue with manual review" }));
  expect(screen.getByTestId("manual-review-notice")).toBeInTheDocument();
});
