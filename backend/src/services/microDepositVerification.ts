export const MAX_CONFIRMATION_ATTEMPTS = 3;

export type BankAccountStatus =
  | "pending_verification"
  | "verified"
  | "resend_required";

export interface LinkedBankAccountState {
  accountId: string;
  enabledForPayments: boolean;
  status: BankAccountStatus;
  expectedAmounts: [number, number];
  failedAttempts: number;
}

export interface ConfirmationResult {
  verified: boolean;
  status: BankAccountStatus;
  enabledForPayments: boolean;
  remainingAttempts: number;
  error?: string;
}

export function createPendingBankAccount(
  accountId: string,
  amounts: [number, number] = [12, 34],
): LinkedBankAccountState {
  return {
    accountId,
    enabledForPayments: false,
    status: "pending_verification",
    expectedAmounts: amounts,
    failedAttempts: 0,
  };
}

export function confirmMicroDeposits(
  account: LinkedBankAccountState,
  submittedAmounts: [number, number],
): ConfirmationResult {
  if (account.status === "resend_required") {
    return {
      verified: false,
      status: "resend_required",
      enabledForPayments: false,
      remainingAttempts: 0,
      error: "Maximum confirmation attempts exceeded; resend micro-deposits.",
    };
  }

  const [a1, a2] = submittedAmounts;
  const [e1, e2] = account.expectedAmounts;
  const matches =
    (a1 === e1 && a2 === e2) || (a1 === e2 && a2 === e1);

  if (matches) {
    account.status = "verified";
    account.enabledForPayments = true;
    return {
      verified: true,
      status: "verified",
      enabledForPayments: true,
      remainingAttempts: MAX_CONFIRMATION_ATTEMPTS - account.failedAttempts,
    };
  }

  account.failedAttempts += 1;
  if (account.failedAttempts >= MAX_CONFIRMATION_ATTEMPTS) {
    account.status = "resend_required";
    account.enabledForPayments = false;
    return {
      verified: false,
      status: "resend_required",
      enabledForPayments: false,
      remainingAttempts: 0,
      error: "Maximum confirmation attempts exceeded; resend micro-deposits.",
    };
  }

  return {
    verified: false,
    status: "pending_verification",
    enabledForPayments: false,
    remainingAttempts: MAX_CONFIRMATION_ATTEMPTS - account.failedAttempts,
    error: "Micro-deposit amounts do not match.",
  };
}

export function resendMicroDeposits(
  account: LinkedBankAccountState,
  newAmounts: [number, number],
): LinkedBankAccountState {
  account.expectedAmounts = newAmounts;
  account.failedAttempts = 0;
  account.status = "pending_verification";
  account.enabledForPayments = false;
  return account;
}
