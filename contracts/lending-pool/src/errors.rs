// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum PoolError {
    // Soroban caps a contract error enum at 50 variants. Discriminants 11, 15,
    // 18, 19, 21, 23, 42 and 27-31 belonged to variants nothing returned and are retired;
    // don't reuse them.
    /// Contract has already been initialized.
    AlreadyInitialized = 1,
    /// Contract has not been initialized yet.
    NotInitialized = 2,
    /// Amount must be greater than zero.
    InvalidAmount = 3,
    /// Only the admin can perform this action.
    Unauthorized = 4,
    /// Investor has insufficient balance to withdraw.
    InsufficientBalance = 5,
    /// Loan with this ID already exists.
    LoanAlreadyExists = 6,
    /// Loan not found.
    LoanNotFound = 7,
    /// Loan is not in the correct state for this operation.
    InvalidLoanState = 8,
    /// Insufficient pool liquidity for the requested disbursement.
    InsufficientLiquidity = 9,
    /// Repayment exceeds remaining loan balance.
    OverPayment = 10,
    /// Operation rejected because the contract is paused.
    ContractPaused = 13,
    /// Proposed new admin is not the caller or no transfer is pending.
    NotPendingAdmin = 14,
    /// A timelocked change (upgrade, haircut, deposit cap, ...) was proposed but its delay has not elapsed yet.
    TimelockActive = 16,
    /// Investor cannot change tranche after the initial deposit.
    TrancheMismatch = 17,
    /// The pool-wide daily borrow limit has been exceeded, or (from `repay`
    /// and `payoff_with_quote`) the repayment would push the borrower past the
    /// admin-set per-borrower daily repayment cap. The repayment is rejected
    /// outright, never partially applied. (The error enum is at Soroban's
    /// 50-variant ceiling, so both daily limits share this code.)
    DailyBorrowLimitExceeded = 20,
    /// Disbursement recipient is not a whitelisted contractor.
    UnauthorizedContractor = 22,
    /// Interest rate for refinancing is below the allowed floor.
    InterestRateTooLow = 24,
    /// Loan cannot be refinanced (no schedule, a missed payment, or fewer
    /// than 3 successful payments).
    RefinanceNotEligible = 25,
    /// Loan is not yet overdue, so it cannot be marked as defaulted.
    LoanNotOverdue = 26,
    /// Loan maturity rebate has already been claimed.
    RebateAlreadyClaimed = 32,
    /// Loan has missed payments, so is ineligible for the maturity rebate or an extension.
    LoanNotGoodStanding = 33,
    /// Loan must be in Approved state for this operation.
    LoanNotActive = 37,
    /// A restructure proposal already exists for this loan.
    RestructureProposalExists = 38,
    /// No pending restructure proposal for this loan.
    NoRestructureProposal = 34,
    /// MultisigValidator contract address has not been configured.
    MultisigValidatorNotSet = 35,
    /// Investor withdrawal is blocked because the lockup period has not elapsed.
    LockupPeriodActive = 36,
    /// Deposit is below the pool's configured minimum deposit amount.
    DepositBelowMinimum = 40,
    /// Collateral release would breach the minimum collateralization ratio, or
    /// a loan's principal exceeds the pool's maximum loan-to-value ratio at
    /// origination. (The error enum is at Soroban's 50-variant ceiling, so
    /// both share this code.)
    CollateralRatioBreached = 41,
    /// Invalid collateral ratio configuration, or the price oracle could not
    /// value the collateral for the loan-to-value check at origination: it is
    /// not configured, has no price, or its price is stale. (Shares a code
    /// for the same reason as `CollateralRatioBreached`.)
    InvalidCollateralRatio = 44,
    /// A fee (origination, application or protocol fee switch) exceeds its ceiling.
    FeeTooHigh = 45,
    /// Borrower already holds the maximum number of active loans permitted by
    /// `max_active_loans_per_borrower`, or the loan would push their aggregate
    /// outstanding principal past the configured exposure cap. (The error enum
    /// is at Soroban's 50-variant ceiling, so both limits share this code.)
    BorrowerLoanCapExceeded = 46,
    /// Refinancing request was submitted before the cooldown window elapsed.
    RefinanceCooldownActive = 47,
    /// Withdrawal amount exceeds the pool's configured per-transaction limit.
    WithdrawalExceedsMaxSingleLimit = 50,
    /// No payoff quote exists for this loan.
    PayoffQuoteNotFound = 51,
    /// The payoff quote has expired; request a fresh quote.
    PayoffQuoteExpired = 52,
    /// Deposit attempted before the configured per-investor cooldown has elapsed.
    DepositCooldownActive = 54,
    /// Refinance execution attempted after the rate-lock window has expired.
    /// The borrower must call `request_refinance` again to obtain a fresh quote.
    RefinanceRateLockExpired = 55,
    /// Emergency liquidity injection requires an InsurancePool to be configured.
    InsurancePoolNotSet = 57,
    /// Emergency liquidity injection requires a GovernanceContract to be configured.
    GovernanceContractNotSet = 58,
    /// The referenced governance proposal has not reached `Passed` status.
    GovernanceProposalNotPassed = 59,
    /// Injection amount exceeds the configured percentage cap of insurance reserves.
    EmergencyInjectionCapExceeded = 60,
    /// A credit line already exists for this borrower.
    CreditLineAlreadyExists = 61,
    /// No credit line exists for this borrower.
    CreditLineNotFound = 62,
    /// Draw would exceed the approved credit limit minus the outstanding
    /// drawn balance.
    CreditLimitExceeded = 63,
    /// Loan extension exceeds the permitted count or term.
    ExtensionCapExceeded = 64,
    /// Deposit would push the tranche's total past its admin-set cap.
    TrancheCapExceeded = 65,
    /// Deposit would push the investor's position past the admin-set
    /// per-investor cap, or push their share of the tranche above the
    /// admin-set maximum per-investor tranche share. (The error enum is at
    /// Soroban's 50-variant ceiling, so both per-investor limits share this
    /// code.)
    InvestorCapExceeded = 66,
    /// The requested loan term is longer than the admin-set maximum for the
    /// borrower's risk tier.
    LoanTermExceedsCap = 67,
    /// The borrower's last loan request was rejected or cancelled, and the
    /// admin-set cooldown has not elapsed. The end of the cooldown is
    /// available from `get_loan_request_cooldown_end`.
    LoanRequestCooldownActive = 68,
    /// A cross-contract dependency's reported `version()` is outside the
    /// admin's configured compatible range, or it didn't respond with a
    /// version at all. Checked when the dependency's address is configured
    /// (`set_price_oracle`, `set_verification_registry`).
    DependencyVersionIncompatible = 69,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum LoanAssumptionError {
    ContractPaused = 1,
    LoanNotFound = 2,
    LoanNotActive = 3,
    AssumptionNotAuthorized = 4,
    ApplicantNotVerified = 5,
    AssumptionNotFound = 6,
    AssumptionAlreadyRequested = 7,
    /// The requested loan assumption fee is above the hard on-chain cap.
    AssumptionFeeCapExceeded = 8,
    /// The pool has not been initialized.
    NotInitialized = 9,
    /// An admin must call `approve_loan_assumption` before this request can
    /// be finalized with `assume_loan`.
    NotApproved = 10,
}

/// Errors returned by `repay_batch`. Kept apart from [`PoolError`] because
/// that enum is at Soroban's 50-variant ceiling.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum BatchRepayError {
    /// The pool has not been initialized.
    NotInitialized = 1,
    /// Repayments are paused.
    ContractPaused = 2,
    /// The batch has no entries.
    EmptyBatch = 3,
    /// The batch has more entries than `MAX_REPAY_BATCH_SIZE`.
    BatchTooLarge = 4,
    /// The same loan id appears more than once in the batch.
    DuplicateLoan = 5,
    /// An entry's amount is not positive.
    InvalidAmount = 6,
    /// An entry names a loan that does not exist.
    LoanNotFound = 7,
    /// An entry names a loan that is not active.
    InvalidLoanState = 8,
    /// An entry pays more than the loan owes.
    OverPayment = 9,
    /// An entry was refused for another reason, such as a late-payment
    /// penalty it does not cover or the daily repayment cap.
    EntryRejected = 10,
}

/// Errors returned by the withdrawal exit queue (`request_withdrawal`,
/// `claim_queued_withdrawal`, `cancel_withdrawal_request`). Kept apart from
/// [`PoolError`] because that enum is at Soroban's 50-variant ceiling.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum WithdrawalQueueError {
    /// Amount must be greater than zero.
    InvalidAmount = 1,
    /// This investor already has a request in the queue.
    AlreadyQueued = 2,
    /// This investor has no request in the queue.
    NotQueued = 3,
    /// Another request is ahead of this one; it must be served first.
    NotAtFrontOfQueue = 4,
    /// Liquidity is still insufficient to serve the request at the front of the queue.
    InsufficientLiquidity = 5,
    /// The underlying `withdraw` call failed (eligibility, lockup, fee or another check).
    WithdrawFailed = 6,
}

/// Errors returned by `adjust_loan_rate`. Kept apart from [`PoolError`]
/// because that enum is at Soroban's 50-variant ceiling.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum RateAdjustmentError {
    /// The pool has not been initialized.
    NotInitialized = 1,
    /// Loan not found.
    LoanNotFound = 2,
    /// Only an active (approved) loan's rate can be adjusted.
    LoanNotActive = 3,
    /// The new rate is zero or unchanged from the loan's current rate.
    InvalidRate = 4,
    /// The adjustment moves the rate by more than the admin-set maximum
    /// change per adjustment.
    PeriodicCapExceeded = 5,
    /// The adjustment would move the rate further from the loan's own
    /// starting rate than the admin-set lifetime cap allows.
    LifetimeCapExceeded = 6,
}

/// Errors returned by `batch_pay_yield`. Kept apart from [`PoolError`]
/// because that enum is at Soroban's 50-variant ceiling.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum BatchYieldPayoutError {
    /// The pool has not been initialized.
    NotInitialized = 1,
    /// Yield payouts are paused.
    ContractPaused = 2,
    /// The batch has no entries.
    EmptyBatch = 3,
    /// The batch has more entries than `MAX_YIELD_PAYOUT_BATCH_SIZE`.
    BatchTooLarge = 4,
}

/// Errors returned by the emergency-withdrawal functions. Kept apart from
/// [`PoolError`] because that enum is at Soroban's 50-variant ceiling.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum EmergencyWithdrawError {
    /// The pool has not been initialized.
    NotInitialized = 1,
    /// The amount is zero or negative.
    InvalidAmount = 2,
    /// No per-call cap is configured, so emergency withdrawals are disabled.
    CapNotSet = 3,
    /// The amount exceeds the configured per-call cap.
    ExceedsCap = 4,
    /// The pool does not hold enough liquidity to cover the amount.
    InsufficientLiquidity = 5,
}

/// Errors returned by the term-based yield tiers (#1174). Kept apart from
/// [`PoolError`] because that enum is at Soroban's 50-variant ceiling.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum TermYieldError {
    /// The pool has not been initialized.
    NotInitialized = 101,
    /// More tiers than `MAX_TERM_TIERS`.
    TooManyTiers = 102,
    /// A tier has a zero term.
    InvalidTier = 103,
    /// Tier terms are not strictly ascending, or a longer term pays a lower
    /// rate than a shorter one.
    TiersNotOrdered = 104,
    /// A tier's rate is above `MAX_TERM_RATE_BPS`.
    RateTooHigh = 105,
    /// The chosen term does not match any configured tier.
    UnknownTerm = 106,
    /// No early-exit fee is configured, so a commitment would not be enforced.
    EarlyExitFeeNotSet = 107,
}

/// Errors returned by the batched storage migration helper
/// (`start_batched_migration`, `migration_step`). Kept apart from
/// [`PoolError`] because that enum is at Soroban's 50-variant ceiling.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum MigrationError {
    /// The pool has not been initialized.
    NotInitialized = 1,
    /// A migration is already running; let it finish first.
    AlreadyInProgress = 2,
    /// No migration is running, so there is nothing to step.
    NotInProgress = 3,
    /// The batch size is zero or above `MAX_MIGRATION_BATCH_SIZE`.
    InvalidBatchSize = 4,
}

/// Errors returned by `batch_add_to_whitelist` and
/// `batch_remove_from_whitelist`. Kept apart from [`PoolError`] because that
/// enum is at Soroban's 50-variant ceiling.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum BatchWhitelistError {
    /// The pool has not been initialized.
    NotInitialized = 1,
    /// The batch has no entries.
    EmptyBatch = 2,
    /// The batch has more entries than `MAX_WHITELIST_BATCH_SIZE`.
    BatchTooLarge = 3,
    /// The same address appears more than once in the batch.
    DuplicateAddress = 4,
    /// A removal names an address that is not on the whitelist.
    NotWhitelisted = 5,
}
