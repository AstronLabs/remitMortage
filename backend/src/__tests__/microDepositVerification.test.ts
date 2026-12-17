import {
  confirmMicroDeposits,
  createPendingBankAccount,
  MAX_CONFIRMATION_ATTEMPTS,
  resendMicroDeposits,
} from "../services/microDepositVerification";

describe("microDepositVerification (#1280)", () => {
  it("keeps newly linked account disabled until exact micro-deposit amounts are confirmed", () => {
    const account = createPendingBankAccount("acct_1", [15, 42]);
    expect(account.enabledForPayments).toBe(false);

    const res = confirmMicroDeposits(account, [15, 42]);
    expect(res.verified).toBe(true);
    expect(res.enabledForPayments).toBe(true);
    expect(account.status).toBe("verified");
  });

  it("rejects incorrect amounts and requires resend after exceeding attempt limit", () => {
    const account = createPendingBankAccount("acct_2", [11, 22]);

    for (let i = 1; i < MAX_CONFIRMATION_ATTEMPTS; i++) {
      const fail = confirmMicroDeposits(account, [99, 99]);
      expect(fail.verified).toBe(false);
      expect(fail.enabledForPayments).toBe(false);
      expect(fail.status).toBe("pending_verification");
    }

    const locked = confirmMicroDeposits(account, [99, 99]);
    expect(locked.verified).toBe(false);
    expect(locked.status).toBe("resend_required");
    expect(locked.remainingAttempts).toBe(0);

    // Even a valid guess is blocked until deposits are resent
    const blocked = confirmMicroDeposits(account, [11, 22]);
    expect(blocked.verified).toBe(false);
    expect(blocked.status).toBe("resend_required");

    resendMicroDeposits(account, [18, 29]);
    expect(confirmMicroDeposits(account, [18, 29]).enabledForPayments).toBe(true);
  });
});
