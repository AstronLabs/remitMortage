"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { useCallback, useEffect, useId, useRef, useState } from "react";
import { Camera, CheckCircle2, RotateCcw, ScanFace } from "lucide-react";
import {
  ACTION_INSTRUCTIONS,
  MAX_LIVENESS_ATTEMPTS,
  RETRY_GUIDANCE,
  requestLivenessChallenge,
  submitLivenessCapture,
  type LivenessChallenge,
  type LivenessRetryReason,
} from "@/lib/livenessApi";
import ManualReviewNotice from "./ManualReviewNotice";

/** Records a short clip from the live camera stream. */
export type CaptureClip = (stream: MediaStream) => Promise<Blob>;

const CLIP_MS = 4_000;

/** Default recorder: a few seconds of video via MediaRecorder. */
export const recordClip: CaptureClip = (stream) =>
  new Promise((resolve, reject) => {
    if (typeof MediaRecorder === "undefined") {
      reject(new Error("recording_unsupported"));
      return;
    }
    const chunks: Blob[] = [];
    const recorder = new MediaRecorder(stream);
    recorder.ondataavailable = (e) => e.data.size > 0 && chunks.push(e.data);
    recorder.onstop = () => resolve(new Blob(chunks, { type: recorder.mimeType || "video/webm" }));
    recorder.onerror = () => reject(new Error("recording_failed"));
    recorder.start();
    setTimeout(() => recorder.state !== "inactive" && recorder.stop(), CLIP_MS);
  });

type Phase = "intro" | "starting" | "ready" | "recording" | "checking" | "passed" | "manual_review" | "camera_error";

interface LivenessCheckStepProps {
  applicationId: string;
  onPassed?: () => void;
  onManualReview?: () => void;
  /** Injectable for tests and unsupported browsers. */
  captureClip?: CaptureClip;
}

/**
 * Identity liveness step. Guides the applicant through the one action the
 * backend's challenge asks for, gives specific guidance when an attempt needs
 * retrying, and after MAX_LIVENESS_ATTEMPTS failures (or if the camera can't
 * be used) hands over to the manual-review message instead of a dead end.
 */
export default function LivenessCheckStep({
  applicationId,
  onPassed,
  onManualReview,
  captureClip = recordClip,
}: LivenessCheckStepProps) {
  const id = useId();
  const videoRef = useRef<HTMLVideoElement>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const [phase, setPhase] = useState<Phase>("intro");
  const [challenge, setChallenge] = useState<LivenessChallenge | null>(null);
  const [failures, setFailures] = useState(0);
  const [retryReason, setRetryReason] = useState<LivenessRetryReason | null>(null);

  const stopCamera = useCallback(() => {
    streamRef.current?.getTracks().forEach((t) => t.stop());
    streamRef.current = null;
  }, []);

  useEffect(() => stopCamera, [stopCamera]);

  useEffect(() => {
    if (videoRef.current && streamRef.current && phase === "ready") {
      videoRef.current.srcObject = streamRef.current;
    }
  }, [phase]);

  const toManualReview = useCallback(() => {
    stopCamera();
    setPhase("manual_review");
    onManualReview?.();
  }, [onManualReview, stopCamera]);

  async function start() {
    setPhase("starting");
    try {
      if (!streamRef.current) {
        if (!navigator.mediaDevices?.getUserMedia) throw new Error("camera_unsupported");
        streamRef.current = await navigator.mediaDevices.getUserMedia({
          video: { facingMode: "user" },
          audio: false,
        });
      }
    } catch {
      setPhase("camera_error");
      return;
    }
    const next = await requestLivenessChallenge(applicationId);
    setChallenge(next);
    setPhase("ready");
  }

  async function capture() {
    if (!challenge || !streamRef.current) return;
    setRetryReason(null);
    setPhase("recording");
    let clip: Blob;
    try {
      clip = await captureClip(streamRef.current);
    } catch {
      registerFailure("UNKNOWN");
      return;
    }
    setPhase("checking");
    const result = await submitLivenessCapture(applicationId, challenge.challengeId, clip);
    if (result.status === "PASSED") {
      stopCamera();
      setPhase("passed");
      onPassed?.();
    } else if (result.status === "MANUAL_REVIEW") {
      toManualReview();
    } else {
      registerFailure(result.reason);
    }
  }

  function registerFailure(reason: LivenessRetryReason) {
    const count = failures + 1;
    setFailures(count);
    if (count >= MAX_LIVENESS_ATTEMPTS) {
      toManualReview();
      return;
    }
    setRetryReason(reason);
    setPhase("ready");
  }

  const attemptsLeft = MAX_LIVENESS_ATTEMPTS - failures;

  return (
    <section data-testid="liveness-check-step" aria-labelledby={`${id}-title`} className="rm-workflow-panel">
      <div className="rm-panel-heading">
        <ScanFace size={20} aria-hidden="true" />
        <div>
          <h2 id={`${id}-title`}>Liveness check</h2>
          <p>
            We&apos;ll ask you to do one simple action on camera to confirm you&apos;re a real person. The
            recording is only used for this check.
          </p>
        </div>
      </div>

      {phase === "passed" ? (
        <p role="status" data-testid="liveness-passed">
          <CheckCircle2 size={18} aria-hidden="true" /> Liveness check complete. You can continue.
        </p>
      ) : phase === "manual_review" ? (
        <ManualReviewNotice
          reason={
            failures >= MAX_LIVENESS_ATTEMPTS
              ? "We couldn't complete the camera check after several tries, so a person will check your identity instead."
              : "The automated camera check couldn't confirm your identity, so a person will check it instead."
          }
        />
      ) : phase === "camera_error" ? (
        <div role="alert" data-testid="liveness-camera-error">
          <p>
            We couldn&apos;t open your camera. Allow camera access in your browser settings and try again, or
            continue with manual review instead.
          </p>
          <div className="flex flex-wrap gap-3">
            <button type="button" className="rm-action-button" onClick={start}>
              Try camera again
            </button>
            <button type="button" className="rm-action-button" onClick={toManualReview}>
              Continue with manual review
            </button>
          </div>
        </div>
      ) : phase === "intro" || phase === "starting" ? (
        <div className="rm-form-stack">
          <ul className="list-disc pl-5 text-sm">
            <li>Find a well-lit spot, facing the light.</li>
            <li>Remove sunglasses, hats or anything covering your face.</li>
            <li>Hold your device at eye level.</li>
          </ul>
          <button type="button" className="rm-action-button" onClick={start} disabled={phase === "starting"}>
            <Camera size={18} aria-hidden="true" />
            {phase === "starting" ? "Opening camera…" : "Start camera"}
          </button>
        </div>
      ) : (
        <div className="rm-form-stack">
          <div className="relative mx-auto w-full max-w-sm overflow-hidden rounded-xl bg-black">
            <video
              ref={videoRef}
              autoPlay
              playsInline
              muted
              aria-label="Your camera preview"
              className="w-full -scale-x-100"
            />
            <div
              aria-hidden="true"
              className="pointer-events-none absolute inset-[12%] rounded-[50%] border-4 border-white/70"
            />
          </div>

          {challenge && (
            <p data-testid="liveness-prompt" aria-live="polite" className="text-base font-semibold">
              {ACTION_INSTRUCTIONS[challenge.action]}
            </p>
          )}

          {retryReason && (
            <div role="alert" data-testid="liveness-retry" data-reason={retryReason.toLowerCase()}>
              <p>{RETRY_GUIDANCE[retryReason]}</p>
              <p className="text-xs">
                {attemptsLeft} {attemptsLeft === 1 ? "attempt" : "attempts"} left before we pass you to manual
                review.
              </p>
            </div>
          )}

          <p role="status" aria-live="polite" className="text-sm">
            {phase === "recording"
              ? "Recording… keep following the prompt."
              : phase === "checking"
                ? "Checking your recording…"
                : ""}
          </p>

          {challenge ? (
            <button
              type="button"
              className="rm-action-button"
              onClick={capture}
              disabled={phase === "recording" || phase === "checking"}
            >
              {retryReason ? <RotateCcw size={18} aria-hidden="true" /> : <Camera size={18} aria-hidden="true" />}
              {retryReason ? "Try again" : "Start recording"}
            </button>
          ) : (
            <>
              <p role="alert">We couldn&apos;t load your prompt. Check your connection and try again.</p>
              <button type="button" className="rm-action-button" onClick={start}>
                <RotateCcw size={18} aria-hidden="true" />
                Get a new prompt
              </button>
            </>
          )}
        </div>
      )}
    </section>
  );
}
