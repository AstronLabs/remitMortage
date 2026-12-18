export const REQUIRED_ONBOARDING_STEPS = [
  "contracts",
  "compliance_checks",
  "api_integration_test",
  "go_live",
] as const;

export type OnboardingStep = (typeof REQUIRED_ONBOARDING_STEPS)[number];

export interface OnboardingStepState {
  step: OnboardingStep;
  completed: boolean;
  updatedAt: string | null;
  updatedBy: string | null;
}

export interface ServicerOnboardingChecklist {
  servicer: string;
  eligible: boolean;
  steps: OnboardingStepState[];
}

const checklists = new Map<string, Map<OnboardingStep, OnboardingStepState>>();

function getOrCreateSteps(servicer: string): Map<OnboardingStep, OnboardingStepState> {
  let map = checklists.get(servicer);
  if (!map) {
    map = new Map();
    for (const step of REQUIRED_ONBOARDING_STEPS) {
      map.set(step, { step, completed: false, updatedAt: null, updatedBy: null });
    }
    checklists.set(servicer, map);
  }
  return map;
}

export function isServicerOnboardingComplete(servicer: string): boolean {
  const map = checklists.get(servicer);
  if (!map) return false;
  return REQUIRED_ONBOARDING_STEPS.every((step) => map.get(step)?.completed === true);
}

export function getServicerChecklist(servicer: string): ServicerOnboardingChecklist {
  const map = getOrCreateSteps(servicer);
  return {
    servicer,
    eligible: isServicerOnboardingComplete(servicer),
    steps: REQUIRED_ONBOARDING_STEPS.map((step) => map.get(step)!),
  };
}

export function updateServicerChecklistStep(
  servicer: string,
  step: OnboardingStep,
  completed: boolean,
  actor = "admin",
): ServicerOnboardingChecklist {
  const map = getOrCreateSteps(servicer);
  map.set(step, {
    step,
    completed,
    updatedAt: new Date().toISOString(),
    updatedBy: actor,
  });
  return getServicerChecklist(servicer);
}
